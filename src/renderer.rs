use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{anyhow, Context, Result};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use image::RgbaImage;
use wgpu::util::DeviceExt;

use crate::camera::Camera;
use crate::encoder::VideoEncoder;
use crate::forma::compile_forma_to_glb;
use crate::gltf_loader::load_gltf;
use crate::mesh::{
    unit_cube, unit_cylinder, unit_plane, unit_sphere, unit_sprite_quad, MeshData, TextureData,
    Vertex,
};
use crate::overlay::composite_overlays;
use crate::particles::{build_particle_vertices, ParticleVertex};
use crate::scene::{
    srgb_to_linear, CameraProjection, EasingCurve, EnvironmentPreset, ObjectKind, OverlayConfig,
    RenderSettings, ResolvedShot, SceneConfig, ShadingMode, TransitionKind,
};

const SHADOW_MAP_SIZE: u32 = 2048;

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct FrameUniforms {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    light_view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    fog_color: [f32; 4],
    cutaway_plane: [f32; 4],
    cutaway_params: [f32; 4],
    env_params: [f32; 4],
    toon_params: [f32; 4],
    toon_shadow: [f32; 4],
    outline_params: [f32; 4],
    proj_params: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct ObjectUniforms {
    model: [[f32; 4]; 4],
    normal_mat: [[f32; 4]; 4],
    base_color: [f32; 4],
    material: [f32; 4],
    emissive: [f32; 4],
    uv_rect: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct PostUniforms {
    texel_size: [f32; 2],
    bloom_texel_size: [f32; 2],
    bloom_threshold: f32,
    bloom_intensity: f32,
    vignette_strength: f32,
    time_sec: f32,
    speed_lines_color: [f32; 4],
    speed_lines_params: [f32; 4],
}

struct RenderItem {
    vertex_buffer: wgpu::Buffer,
    outline_vertex_buffer: Option<wgpu::Buffer>,
    index_buffer: wgpu::Buffer,
    num_indices: u32,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    object_index: usize,
    base_color_linear: [f32; 3],
    metallic: f32,
    roughness: f32,
    emissive: [f32; 3],
    cutaway_enabled: bool,
    is_sprite: bool,
    unlit: bool,
}

struct ShotRenderState {
    duration: f32,
    transition: TransitionKind,
    transition_duration: f32,
    scene: SceneConfig,
    shot_overlays: Vec<OverlayConfig>,
    render_items: Vec<RenderItem>,
    bg_linear: [f32; 3],
    fog_density: f32,
    env_mode: f32,
    toon_params: [f32; 4],
    toon_shadow: [f32; 4],
    outline_params: [f32; 4],
    outline_enabled: bool,
    outline_width: f32,
    post_uniforms: PostUniforms,
}

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    shadow_pipeline_culled: wgpu::RenderPipeline,
    shadow_pipeline_nocull: wgpu::RenderPipeline,
    sky_pipeline: wgpu::RenderPipeline,
    pipeline_culled: wgpu::RenderPipeline,
    pipeline_nocull: wgpu::RenderPipeline,
    outline_pipeline: wgpu::RenderPipeline,
    sprite_pipeline: wgpu::RenderPipeline,
    particle_pipeline: wgpu::RenderPipeline,
    particle_vertex_buffer: wgpu::Buffer,
    particle_vertex_capacity: usize,
    bloom_extract_pipeline: wgpu::RenderPipeline,
    blur_h_pipeline: wgpu::RenderPipeline,
    blur_v_pipeline: wgpu::RenderPipeline,
    tonemap_bloom_pipeline: wgpu::RenderPipeline,
    fxaa_pipeline: wgpu::RenderPipeline,
    frame_uniform_buffer: wgpu::Buffer,
    post_uniform_buffer: wgpu::Buffer,
    frame_bind_group: wgpu::BindGroup,
    shadow_bind_group: wgpu::BindGroup,
    shadow_texture_view: wgpu::TextureView,
    shots: Vec<ShotRenderState>,
    global_overlays: Vec<OverlayConfig>,
    hdr_texture_view: wgpu::TextureView,
    bloom_a_view: wgpu::TextureView,
    bloom_b_view: wgpu::TextureView,
    ldr_texture_view: wgpu::TextureView,
    bg_extract: wgpu::BindGroup,
    bg_blur_h: wgpu::BindGroup,
    bg_blur_v: wgpu::BindGroup,
    bg_tonemap: wgpu::BindGroup,
    bg_fxaa: wgpu::BindGroup,
    color_texture: wgpu::Texture,
    color_texture_view: wgpu::TextureView,
    depth_texture_view: wgpu::TextureView,
    readback_buffer: wgpu::Buffer,
    width: u32,
    height: u32,
    unpadded_bytes_per_row: u32,
    padded_bytes_per_row: u32,
    camera: Camera,
    light_view_proj: Mat4,
}

fn load_png_texture_data(path: &Path) -> Result<TextureData> {
    let img = image::open(path)
        .with_context(|| format!("Failed to load texture image {}", path.display()))?
        .to_rgba8();
    let (width, height) = img.dimensions();
    Ok(TextureData {
        width,
        height,
        rgba: img.into_raw(),
    })
}

fn create_rgba8_srgb_texture_view(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    tex_data: &TextureData,
) -> wgpu::TextureView {
    let size = wgpu::Extent3d {
        width: tex_data.width.max(1),
        height: tex_data.height.max(1),
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &tex_data.rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * size.width),
            rows_per_image: Some(size.height),
        },
        size,
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn compute_light_view_proj() -> Mat4 {
    let light_dir = Vec3::new(0.55, 0.85, 0.55).normalize();
    let light_pos = light_dir * 12.0;
    let light_view = Mat4::look_at_rh(light_pos, Vec3::ZERO, Vec3::Y);
    let light_proj = Mat4::orthographic_rh(-5.5, 5.5, -5.5, 5.5, 0.5, 30.0);
    light_proj * light_view
}

fn build_shot_render_state(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    object_bind_group_layout: &wgpu::BindGroupLayout,
    fallback_white_view: &wgpu::TextureView,
    tex_sampler: &wgpu::Sampler,
    width: u32,
    height: u32,
    bloom_width: u32,
    bloom_height: u32,
    aspect: f32,
    resolved: ResolvedShot,
) -> Result<ShotRenderState> {
    let scene = resolved.scene;
    let env_mode = match scene.environment {
        EnvironmentPreset::DarkStudio => 0.0,
        EnvironmentPreset::BrightStudio => 1.0,
        EnvironmentPreset::Blueprint => 2.0,
        EnvironmentPreset::AnimeSunset => 3.0,
        EnvironmentPreset::CartoonPastel => 4.0,
    };
    let bg_linear = scene.background_color.map(srgb_to_linear).unwrap_or(match scene.environment {
        EnvironmentPreset::DarkStudio => srgb_to_linear([0.06, 0.07, 0.10]),
        EnvironmentPreset::BrightStudio => [0.68, 0.72, 0.78],
        EnvironmentPreset::Blueprint => [0.022, 0.060, 0.150],
        EnvironmentPreset::AnimeSunset => [0.18, 0.09, 0.18],
        EnvironmentPreset::CartoonPastel => [0.78, 0.88, 0.92],
    });
    let fog_density = scene.fog_density.unwrap_or(match scene.environment {
        EnvironmentPreset::DarkStudio => 0.055,
        EnvironmentPreset::BrightStudio => 0.025,
        EnvironmentPreset::Blueprint => 0.035,
        EnvironmentPreset::AnimeSunset => 0.020,
        EnvironmentPreset::CartoonPastel => 0.015,
    });
    let toon_cfg = scene.resolved_toon();
    let toon_params = [
        match scene.shading {
            ShadingMode::Pbr => 0.0,
            ShadingMode::Toon => 1.0,
        },
        toon_cfg.bands as f32,
        toon_cfg.rim_strength,
        toon_cfg.specular_threshold,
    ];
    let shadow_tint_lin = srgb_to_linear(toon_cfg.shadow_tint);
    let toon_shadow = [
        shadow_tint_lin[0],
        shadow_tint_lin[1],
        shadow_tint_lin[2],
        if toon_cfg.halftone { 1.0 } else { 0.0 },
    ];
    let (outline_enabled, outline_width, outline_color_srgb) = scene.resolved_outline();
    let outline_color_lin = srgb_to_linear(outline_color_srgb);
    let outline_params = [
        outline_color_lin[0],
        outline_color_lin[1],
        outline_color_lin[2],
        outline_width,
    ];
    let cutaway_active = if scene.cutaway.is_some() { 1.0 } else { 0.0 };

    let default_vignette = match scene.environment {
        EnvironmentPreset::BrightStudio => 0.10,
        EnvironmentPreset::AnimeSunset => 0.15,
        EnvironmentPreset::CartoonPastel => 0.06,
        EnvironmentPreset::DarkStudio | EnvironmentPreset::Blueprint => 0.25,
    };
    let (sl_color_lin, sl_density) = match scene.vfx.as_ref().and_then(|v| v.speed_lines.as_ref()) {
        Some(sl) => (srgb_to_linear(sl.color), sl.density.max(8.0)),
        None => ([1.0, 0.91, 0.75], 48.0),
    };
    let post_uniforms = PostUniforms {
        texel_size: [1.0 / width as f32, 1.0 / height as f32],
        bloom_texel_size: [1.0 / bloom_width as f32, 1.0 / bloom_height as f32],
        bloom_threshold: scene.bloom_threshold.unwrap_or(1.0),
        bloom_intensity: scene.bloom_intensity.unwrap_or(0.45),
        vignette_strength: scene.vignette.unwrap_or(default_vignette),
        time_sec: 0.0,
        speed_lines_color: [sl_color_lin[0], sl_color_lin[1], sl_color_lin[2], 0.0],
        speed_lines_params: [sl_density, aspect, 0.0, 0.0],
    };

    let mut render_items = Vec::new();
    for (obj_idx, obj) in scene.objects.iter().enumerate() {
        let obj_override_tex_view = match &obj.texture {
            Some(tex_path) => {
                let tex_data = load_png_texture_data(Path::new(tex_path))?;
                Some(create_rgba8_srgb_texture_view(
                    device,
                    queue,
                    &format!("obj-{obj_idx}-override-tex"),
                    &tex_data,
                ))
            }
            None => None,
        };

        let meshes: Vec<MeshData> = match obj.kind {
            ObjectKind::Cube => vec![unit_cube()],
            ObjectKind::Plane => vec![unit_plane()],
            ObjectKind::Sphere => vec![unit_sphere(32, 48)],
            ObjectKind::Cylinder => vec![unit_cylinder(48)],
            ObjectKind::Sprite => vec![unit_sprite_quad()],
            ObjectKind::Glb => {
                let path_str = obj
                    .path
                    .as_deref()
                    .ok_or_else(|| anyhow!("Object {obj_idx} has kind 'glb' but no 'path'"))?;
                load_gltf(Path::new(path_str), obj.auto_center)?
            }
            ObjectKind::Forma | ObjectKind::Sculta => {
                let path_str = obj.path.as_deref().ok_or_else(|| {
                    anyhow!(
                        "Object {obj_idx} has kind '{}' but no 'path'",
                        obj.kind.as_str()
                    )
                })?;
                let glb_path = compile_forma_to_glb(Path::new(path_str))?;
                load_gltf(&glb_path, obj.auto_center)?
            }
        };

        for (sub_idx, mesh) in meshes.into_iter().enumerate() {
            if mesh.indices.is_empty() || mesh.vertices.is_empty() {
                continue;
            }

            let is_gltf = matches!(
                obj.kind,
                ObjectKind::Glb | ObjectKind::Forma | ObjectKind::Sculta
            );
            let gltf_has_defaults = (mesh.default_base_color[0] - 1.0).abs() < 1e-4
                && (mesh.default_base_color[1] - 1.0).abs() < 1e-4
                && (mesh.default_base_color[2] - 1.0).abs() < 1e-4
                && (mesh.default_metallic - 1.0).abs() < 1e-4
                && (mesh.default_roughness - 1.0).abs() < 1e-4
                && mesh.default_emissive == [0.0, 0.0, 0.0];

            let has_texture =
                obj_override_tex_view.is_some() || mesh.base_color_texture.is_some();

            let (base_color_linear, metallic, roughness, emissive) =
                if is_gltf && !gltf_has_defaults {
                    (
                        mesh.default_base_color,
                        mesh.default_metallic,
                        mesh.default_roughness,
                        mesh.default_emissive,
                    )
                } else {
                    let default_color = if has_texture {
                        [1.0, 1.0, 1.0]
                    } else {
                        mesh.default_base_color
                    };
                    (
                        obj.color.map(srgb_to_linear).unwrap_or(default_color),
                        obj.metallic.unwrap_or(mesh.default_metallic),
                        obj.roughness.unwrap_or(mesh.default_roughness),
                        obj.emissive.unwrap_or(mesh.default_emissive),
                    )
                };

            let mesh_tex_view = if obj_override_tex_view.is_none() {
                mesh.base_color_texture.as_ref().map(|tex_data| {
                    create_rgba8_srgb_texture_view(
                        device,
                        queue,
                        &format!("obj-{obj_idx}-sub-{sub_idx}-tex"),
                        tex_data,
                    )
                })
            } else {
                None
            };
            let bound_tex_view = obj_override_tex_view
                .as_ref()
                .or(mesh_tex_view.as_ref())
                .unwrap_or(fallback_white_view);

            let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("obj-{obj_idx}-sub-{sub_idx}-vb")),
                contents: bytemuck::cast_slice(&mesh.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
            let is_sprite = obj.kind == ObjectKind::Sprite;
            let outline_vertex_buffer = if outline_enabled && outline_width > 0.0 && !is_sprite {
                let outline_verts = compute_smooth_outline_vertices(&mesh.vertices);
                Some(device.create_buffer_init(
                    &wgpu::util::BufferInitDescriptor {
                        label: Some(&format!("obj-{obj_idx}-sub-{sub_idx}-outline-vb")),
                        contents: bytemuck::cast_slice(&outline_verts),
                        usage: wgpu::BufferUsages::VERTEX,
                    },
                ))
            } else {
                None
            };
            let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("obj-{obj_idx}-sub-{sub_idx}-ib")),
                contents: bytemuck::cast_slice(&mesh.indices),
                usage: wgpu::BufferUsages::INDEX,
            });

            let initial_obj_uniforms = ObjectUniforms {
                model: Mat4::IDENTITY.to_cols_array_2d(),
                normal_mat: Mat4::IDENTITY.to_cols_array_2d(),
                base_color: [
                    base_color_linear[0],
                    base_color_linear[1],
                    base_color_linear[2],
                    1.0,
                ],
                material: [
                    metallic,
                    roughness,
                    if cutaway_active > 0.5 && obj.cutaway {
                        1.0
                    } else {
                        0.0
                    },
                    if is_sprite && obj.unlit { 1.0 } else { 0.0 },
                ],
                emissive: [emissive[0], emissive[1], emissive[2], 1.0],
                uv_rect: [0.0, 0.0, 1.0, 1.0],
            };
            let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(&format!("obj-{obj_idx}-sub-{sub_idx}-ub")),
                contents: bytemuck::bytes_of(&initial_obj_uniforms),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("obj-{obj_idx}-sub-{sub_idx}-bg")),
                layout: object_bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(bound_tex_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(tex_sampler),
                    },
                ],
            });

            render_items.push(RenderItem {
                vertex_buffer,
                outline_vertex_buffer,
                index_buffer,
                num_indices: mesh.indices.len() as u32,
                uniform_buffer,
                bind_group,
                object_index: obj_idx,
                base_color_linear,
                metallic,
                roughness,
                emissive,
                cutaway_enabled: obj.cutaway,
                is_sprite,
                unlit: obj.unlit,
            });
        }
    }

    Ok(ShotRenderState {
        duration: resolved.duration,
        transition: resolved.transition,
        transition_duration: resolved.transition_duration,
        scene,
        shot_overlays: resolved.shot_overlays,
        render_items,
        bg_linear,
        fog_density,
        env_mode,
        toon_params,
        toon_shadow,
        outline_params,
        outline_enabled,
        outline_width,
        post_uniforms,
    })
}

/// Computes position-welded smooth normals on a copy of `vertices` so inverted-hull
/// outlines extrude seamlessly across hard edges without corner gaps.
fn compute_smooth_outline_vertices(vertices: &[Vertex]) -> Vec<Vertex> {
    let mut dirs_by_pos: HashMap<[i32; 3], Vec<Vec3>> = HashMap::new();
    let quantize = |p: [f32; 3]| -> [i32; 3] {
        [
            (p[0] * 10_000.0).round() as i32,
            (p[1] * 10_000.0).round() as i32,
            (p[2] * 10_000.0).round() as i32,
        ]
    };

    for v in vertices {
        let n = Vec3::from(v.normal).normalize_or_zero();
        if n.length_squared() < 1e-6 {
            continue;
        }
        let key = quantize(v.position);
        let list = dirs_by_pos.entry(key).or_default();
        if !list.iter().any(|existing| existing.dot(n) > 0.999) {
            list.push(n);
        }
    }

    let smooth_by_pos: HashMap<[i32; 3], Vec3> = dirs_by_pos
        .into_iter()
        .map(|(k, dirs)| {
            let sum = dirs.into_iter().fold(Vec3::ZERO, |acc, d| acc + d);
            (k, sum.normalize_or_zero())
        })
        .collect();

    vertices
        .iter()
        .map(|v| {
            let key = quantize(v.position);
            let smooth_n = smooth_by_pos
                .get(&key)
                .copied()
                .filter(|n| n.length_squared() > 1e-6)
                .unwrap_or_else(|| Vec3::from(v.normal).normalize_or(Vec3::Y));
            Vertex {
                normal: smooth_n.to_array(),
                ..*v
            }
        })
        .collect()
}

impl Renderer {
    pub fn new(width: u32, height: u32, scene: SceneConfig) -> Result<Self> {
        if width == 0 || height == 0 {
            return Err(anyhow!("width and height must be non-zero"));
        }

        pollster::block_on(Self::new_async(width, height, scene))
    }

    async fn new_async(width: u32, height: u32, scene: SceneConfig) -> Result<Self> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());

        let adapter = match instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            })
            .await
        {
            Some(adapter) => adapter,
            None => instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::LowPower,
                    compatible_surface: None,
                    force_fallback_adapter: true,
                })
                .await
                .context("Failed to find any hardware or software wgpu adapter")?,
        };

        let adapter_info = adapter.get_info();
        eprintln!(
            "wgpu adapter: {} ({:?}, {:?})",
            adapter_info.name, adapter_info.device_type, adapter_info.backend
        );

        let rgba16f_features =
            adapter.get_texture_format_features(wgpu::TextureFormat::Rgba16Float);
        let rgba16f_renderable = rgba16f_features
            .allowed_usages
            .contains(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
        let rgba16f_filterable = rgba16f_features
            .flags
            .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE);
        eprintln!(
            "Rgba16Float features: renderable={rgba16f_renderable}, filterable={rgba16f_filterable}"
        );

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("headless-device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                    memory_hints: wgpu::MemoryHints::default(),
                },
                None,
            )
            .await
            .context("Failed to create wgpu device")?;

        device.on_uncaptured_error(Box::new(|err| {
            eprintln!("wgpu uncaptured error: {err}");
        }));

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pbr-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/pbr.wgsl").into()),
        });

        let camera = Camera::new(width, height);
        let light_view_proj = compute_light_view_proj();
        let view_proj = camera.view_proj();
        let inv_view_proj = view_proj.inverse();

        let initial_frame_uniforms = FrameUniforms {
            view_proj: view_proj.to_cols_array_2d(),
            inv_view_proj: inv_view_proj.to_cols_array_2d(),
            light_view_proj: light_view_proj.to_cols_array_2d(),
            camera_pos: [camera.eye.x, camera.eye.y, camera.eye.z, 1.0],
            fog_color: [0.0, 0.0, 0.0, 0.0],
            cutaway_plane: [1.0, 0.0, 0.0, 0.0],
            cutaway_params: [1.0, 0.1, 0.01, 0.03],
            env_params: [0.0, 0.0, width as f32, height as f32],
            toon_params: [0.0, 3.0, 0.75, 0.85],
            toon_shadow: [0.04, 0.047, 0.147, 0.0],
            outline_params: [0.005, 0.004, 0.009, 0.025],
            proj_params: [0.0, 6.0, camera.aspect, 0.0],
        };

        let frame_uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("frame-uniform-buffer"),
            contents: bytemuck::bytes_of(&initial_frame_uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let frame_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("frame-bind-group-layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let frame_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame-bind-group"),
            layout: &frame_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame_uniform_buffer.as_entire_binding(),
            }],
        });

        let object_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("object-bind-group-layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let fallback_white_view = create_rgba8_srgb_texture_view(
            &device,
            &queue,
            "fallback-white-texture",
            &TextureData {
                width: 1,
                height: 1,
                rgba: vec![255, 255, 255, 255],
            },
        );
        let tex_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("material-linear-sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let hdr_format = if rgba16f_renderable {
            wgpu::TextureFormat::Rgba16Float
        } else {
            wgpu::TextureFormat::Rgba8UnormSrgb
        };
        let hdr_filterable = if rgba16f_renderable {
            rgba16f_filterable
        } else {
            true
        };
        let color_format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let depth_format = wgpu::TextureFormat::Depth32Float;

        let shadow_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("directional-shadow-map"),
            size: wgpu::Extent3d {
                width: SHADOW_MAP_SIZE,
                height: SHADOW_MAP_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: depth_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_texture_view =
            shadow_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow-comparison-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });

        let shadow_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("shadow-bind-group-layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Depth,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                        count: None,
                    },
                ],
            });

        let shadow_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow-bind-group"),
            layout: &shadow_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&shadow_texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });

        let shadow_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("shadow-pipeline-layout"),
                bind_group_layouts: &[&frame_bind_group_layout, &object_bind_group_layout],
                push_constant_ranges: &[],
            });

        let create_shadow_pipeline = |label: &str, cull_mode: Option<wgpu::Face>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&shadow_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_shadow"),
                    buffers: &[Vertex::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_shadow"),
                    targets: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: depth_format,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: 0.0,
                    },
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        let shadow_pipeline_culled =
            create_shadow_pipeline("shadow-render-pipeline-culled", Some(wgpu::Face::Back));
        let shadow_pipeline_nocull = create_shadow_pipeline("shadow-render-pipeline-nocull", None);

        let sky_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("sky-pipeline-layout"),
                bind_group_layouts: &[&frame_bind_group_layout],
                push_constant_ranges: &[],
            });

        let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky-render-pipeline"),
            layout: Some(&sky_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_sky"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_sky"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pbr-pipeline-layout"),
            bind_group_layouts: &[
                &frame_bind_group_layout,
                &object_bind_group_layout,
                &shadow_bind_group_layout,
            ],
            push_constant_ranges: &[],
        });

        let create_mesh_pipeline = |label: &str, cull_mode: Option<wgpu::Face>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Vertex::desc()],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: hdr_format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: depth_format,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        let pipeline_culled =
            create_mesh_pipeline("pbr-render-pipeline-culled", Some(wgpu::Face::Back));
        let pipeline_nocull = create_mesh_pipeline("pbr-render-pipeline-nocull", None);

        let outline_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("outline-pipeline-layout"),
                bind_group_layouts: &[&frame_bind_group_layout, &object_bind_group_layout],
                push_constant_ranges: &[],
            });

        let outline_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("outline-render-pipeline"),
            layout: Some(&outline_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_outline"),
                buffers: &[Vertex::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_outline"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Front),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let sprite_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sprite-render-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_sprite"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let particle_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("particles-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/particles.wgsl").into()),
        });
        let particle_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("particle-pipeline-layout"),
                bind_group_layouts: &[&frame_bind_group_layout],
                push_constant_ranges: &[],
            });
        let particle_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("particle-render-pipeline"),
            layout: Some(&particle_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &particle_shader,
                entry_point: Some("vs_particle"),
                buffers: &[ParticleVertex::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &particle_shader,
                entry_point: Some("fs_particle"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let particle_vertex_capacity = 256usize;
        let particle_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("particle-vertex-buffer"),
            size: (particle_vertex_capacity * std::mem::size_of::<ParticleVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let texture_size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let bloom_width = (width / 2).max(1);
        let bloom_height = (height / 2).max(1);
        let bloom_size = wgpu::Extent3d {
            width: bloom_width,
            height: bloom_height,
            depth_or_array_layers: 1,
        };

        let global_overlays = if scene.shots.is_empty() {
            Vec::new()
        } else {
            scene.overlays.clone()
        };
        let resolved_shots = scene.resolve_shots();
        let mut shots = Vec::with_capacity(resolved_shots.len());
        for resolved in resolved_shots {
            shots.push(build_shot_render_state(
                &device,
                &queue,
                &object_bind_group_layout,
                &fallback_white_view,
                &tex_sampler,
                width,
                height,
                bloom_width,
                bloom_height,
                camera.aspect,
                resolved,
            )?);
        }

        let create_2d_tex = |label: &str, size: wgpu::Extent3d, format: wgpu::TextureFormat, usage: wgpu::TextureUsages| {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            (tex, view)
        };

        let (_hdr_texture, hdr_texture_view) = create_2d_tex(
            "offscreen-hdr-texture",
            texture_size,
            hdr_format,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let (_bloom_a_tex, bloom_a_view) = create_2d_tex(
            "bloom-a-texture",
            bloom_size,
            hdr_format,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let (_bloom_b_tex, bloom_b_view) = create_2d_tex(
            "bloom-b-texture",
            bloom_size,
            hdr_format,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let (_ldr_texture, ldr_texture_view) = create_2d_tex(
            "offscreen-ldr-texture",
            texture_size,
            color_format,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let (color_texture, color_texture_view) = create_2d_tex(
            "offscreen-color-texture",
            texture_size,
            color_format,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );

        let depth_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen-depth-texture"),
            size: texture_size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: depth_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let depth_texture_view = depth_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let post_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/post.wgsl").into()),
        });

        let initial_post_uniforms = shots
            .first()
            .map(|s| s.post_uniforms)
            .unwrap_or(PostUniforms {
                texel_size: [1.0 / width as f32, 1.0 / height as f32],
                bloom_texel_size: [1.0 / bloom_width as f32, 1.0 / bloom_height as f32],
                bloom_threshold: 1.0,
                bloom_intensity: 0.45,
                vignette_strength: 0.25,
                time_sec: 0.0,
                speed_lines_color: [1.0, 0.91, 0.75, 0.0],
                speed_lines_params: [48.0, camera.aspect, 0.0, 0.0],
            });
        let post_uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("post-uniform-buffer"),
            contents: bytemuck::bytes_of(&initial_post_uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let filter_mode = if hdr_filterable {
            wgpu::FilterMode::Linear
        } else {
            wgpu::FilterMode::Nearest
        };
        let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post-linear-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: filter_mode,
            min_filter: filter_mode,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let post_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("post-bind-group-layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(if hdr_filterable {
                            wgpu::SamplerBindingType::Filtering
                        } else {
                            wgpu::SamplerBindingType::NonFiltering
                        }),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float {
                                filterable: hdr_filterable,
                            },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float {
                                filterable: hdr_filterable,
                            },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                ],
            });

        let post_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("post-pipeline-layout"),
                bind_group_layouts: &[&post_bind_group_layout],
                push_constant_ranges: &[],
            });

        let create_post_pipeline = |label: &str, entry_point: &str, target_format: wgpu::TextureFormat| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&post_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &post_shader,
                    entry_point: Some("vs_fullscreen"),
                    buffers: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &post_shader,
                    entry_point: Some(entry_point),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target_format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };

        let bloom_extract_pipeline = create_post_pipeline("bloom-extract-pipeline", "fs_bloom_extract", hdr_format);
        let blur_h_pipeline = create_post_pipeline("bloom-blur-h-pipeline", "fs_blur_h", hdr_format);
        let blur_v_pipeline = create_post_pipeline("bloom-blur-v-pipeline", "fs_blur_v", hdr_format);
        let tonemap_bloom_pipeline = create_post_pipeline("tonemap-bloom-pipeline", "fs_tonemap_bloom", color_format);
        let fxaa_pipeline = create_post_pipeline("fxaa-pipeline", "fs_fxaa", color_format);

        let create_post_bg = |label: &str, view_a: &wgpu::TextureView, view_b: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &post_bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: post_uniform_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&linear_sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(view_a),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(view_b),
                    },
                ],
            })
        };

        let bg_extract = create_post_bg("post-bg-extract", &hdr_texture_view, &hdr_texture_view);
        let bg_blur_h = create_post_bg("post-bg-blur-h", &bloom_a_view, &bloom_a_view);
        let bg_blur_v = create_post_bg("post-bg-blur-v", &bloom_b_view, &bloom_b_view);
        let bg_tonemap = create_post_bg("post-bg-tonemap", &hdr_texture_view, &bloom_a_view);
        let bg_fxaa = create_post_bg("post-bg-fxaa", &ldr_texture_view, &ldr_texture_view);

        let unpadded_bytes_per_row = width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;

        let readback_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback-buffer"),
            size: (padded_bytes_per_row * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        Ok(Self {
            device,
            queue,
            shadow_pipeline_culled,
            shadow_pipeline_nocull,
            sky_pipeline,
            pipeline_culled,
            pipeline_nocull,
            outline_pipeline,
            sprite_pipeline,
            particle_pipeline,
            particle_vertex_buffer,
            particle_vertex_capacity,
            bloom_extract_pipeline,
            blur_h_pipeline,
            blur_v_pipeline,
            tonemap_bloom_pipeline,
            fxaa_pipeline,
            frame_uniform_buffer,
            post_uniform_buffer,
            frame_bind_group,
            shadow_bind_group,
            shadow_texture_view,
            shots,
            global_overlays,
            hdr_texture_view,
            bloom_a_view,
            bloom_b_view,
            ldr_texture_view,
            bg_extract,
            bg_blur_h,
            bg_blur_v,
            bg_tonemap,
            bg_fxaa,
            color_texture,
            color_texture_view,
            depth_texture_view,
            readback_buffer,
            width,
            height,
            unpadded_bytes_per_row,
            padded_bytes_per_row,
            camera,
            light_view_proj,
        })
    }

    fn render_shot_frame(&mut self, shot_idx: usize, time_sec: f32) -> Result<Vec<u8>> {
        let shot = &self.shots[shot_idx];
        let (cam_pos, cam_target, fov_deg, ortho_height) = shot.scene.sample_camera(time_sec);
        self.camera.eye = cam_pos;
        self.camera.target = cam_target;
        self.camera.fov_y_radians = fov_deg.to_radians();
        self.camera.projection = shot.scene.resolved_projection();
        self.camera.ortho_height = ortho_height;
        let is_ortho = self.camera.projection == CameraProjection::Orthographic;
        let cam_forward = (cam_target - cam_pos).normalize_or(Vec3::NEG_Z);

        let view_proj = self.camera.view_proj();
        let inv_view_proj = view_proj.inverse();
        let (cutaway_active, cutaway_plane, cutaway_params) = match &shot.scene.cutaway {
            Some(c) => {
                let n = c.normalized_normal();
                let off = c.sample_offset(time_sec);
                let rim = srgb_to_linear(c.rim_color);
                (
                    1.0,
                    [n.x, n.y, n.z, off],
                    [rim[0], rim[1], rim[2], c.rim_width.max(0.0)],
                )
            }
            None => (0.0, [1.0, 0.0, 0.0, 0.0], [1.0, 0.1, 0.01, 0.03]),
        };

        let frame_uniforms = FrameUniforms {
            view_proj: view_proj.to_cols_array_2d(),
            inv_view_proj: inv_view_proj.to_cols_array_2d(),
            light_view_proj: self.light_view_proj.to_cols_array_2d(),
            camera_pos: [self.camera.eye.x, self.camera.eye.y, self.camera.eye.z, 1.0],
            fog_color: [
                shot.bg_linear[0],
                shot.bg_linear[1],
                shot.bg_linear[2],
                shot.fog_density,
            ],
            cutaway_plane,
            cutaway_params,
            env_params: [
                shot.env_mode,
                cutaway_active,
                self.width as f32,
                self.height as f32,
            ],
            toon_params: shot.toon_params,
            toon_shadow: shot.toon_shadow,
            outline_params: shot.outline_params,
            proj_params: [
                if is_ortho { 1.0 } else { 0.0 },
                ortho_height,
                self.camera.aspect,
                0.0,
            ],
        };
        self.queue.write_buffer(
            &self.frame_uniform_buffer,
            0,
            bytemuck::bytes_of(&frame_uniforms),
        );

        let mut post_uniforms = shot.post_uniforms;
        post_uniforms.time_sec = time_sec;
        if let Some(vfx) = &shot.scene.vfx {
            if let Some(sl) = &vfx.speed_lines {
                post_uniforms.speed_lines_color[3] = sl.sample_intensity(time_sec);
            } else {
                post_uniforms.speed_lines_color[3] = 0.0;
            }
            let (imp_mode, imp_strength) = vfx.sample_impact(time_sec);
            post_uniforms.speed_lines_params[2] = imp_mode;
            post_uniforms.speed_lines_params[3] = imp_strength;
        }
        self.queue.write_buffer(
            &self.post_uniform_buffer,
            0,
            bytemuck::bytes_of(&post_uniforms),
        );

        let mut sprite_draw_order: Vec<(usize, f32)> = Vec::new();
        for (idx, item) in shot.render_items.iter().enumerate() {
            let obj_cfg = &shot.scene.objects[item.object_index];
            let model = obj_cfg.model_matrix_for_camera(
                time_sec,
                shot.scene.step_fps,
                cam_pos,
                cam_target,
                is_ortho,
            );
            if item.is_sprite {
                let world_center = model.w_axis.truncate();
                let view_depth = (world_center - cam_pos).dot(cam_forward);
                sprite_draw_order.push((idx, view_depth));
            }
            let obj_step_fps = obj_cfg.step_fps.or(shot.scene.step_fps);
            let uv_rect = obj_cfg
                .spritesheet
                .as_ref()
                .map(|ss| ss.sample_uv_rect(time_sec, obj_step_fps))
                .unwrap_or([0.0, 0.0, 1.0, 1.0]);
            let normal_mat = model.inverse().transpose();
            let obj_uniforms = ObjectUniforms {
                model: model.to_cols_array_2d(),
                normal_mat: normal_mat.to_cols_array_2d(),
                base_color: [
                    item.base_color_linear[0],
                    item.base_color_linear[1],
                    item.base_color_linear[2],
                    1.0,
                ],
                material: [
                    item.metallic,
                    item.roughness,
                    if cutaway_active > 0.5 && item.cutaway_enabled {
                        1.0
                    } else {
                        0.0
                    },
                    if item.is_sprite && item.unlit {
                        1.0
                    } else {
                        0.0
                    },
                ],
                emissive: [item.emissive[0], item.emissive[1], item.emissive[2], 1.0],
                uv_rect,
            };
            self.queue
                .write_buffer(&item.uniform_buffer, 0, bytemuck::bytes_of(&obj_uniforms));
        }
        sprite_draw_order.sort_by(|a, b| b.1.total_cmp(&a.1));

        let particle_vertices = build_particle_vertices(
            &shot.scene.particles,
            time_sec,
            cam_pos,
            cam_target,
        );
        let num_particle_verts = particle_vertices.len() as u32;
        if !particle_vertices.is_empty() {
            let needed = particle_vertices.len();
            if needed > self.particle_vertex_capacity {
                let new_cap = needed.next_power_of_two();
                self.particle_vertex_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("particle-vertex-buffer"),
                    size: (new_cap * std::mem::size_of::<ParticleVertex>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.particle_vertex_capacity = new_cap;
            }
            self.queue.write_buffer(
                &self.particle_vertex_buffer,
                0,
                bytemuck::cast_slice(&particle_vertices),
            );
        }
        let shot = &self.shots[shot_idx];

        let shadow_pipeline = if shot.scene.cutaway.is_some() {
            &self.shadow_pipeline_nocull
        } else {
            &self.shadow_pipeline_culled
        };
        let main_pipeline = if shot.scene.cutaway.is_some() {
            &self.pipeline_nocull
        } else {
            &self.pipeline_culled
        };

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame-encoder"),
            });

        {
            let mut shadow_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow-render-pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_texture_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            shadow_pass.set_pipeline(shadow_pipeline);
            shadow_pass.set_bind_group(0, &self.frame_bind_group, &[]);
            for item in &shot.render_items {
                if item.is_sprite {
                    continue;
                }
                shadow_pass.set_bind_group(1, &item.bind_group, &[]);
                shadow_pass.set_vertex_buffer(0, item.vertex_buffer.slice(..));
                shadow_pass.set_index_buffer(item.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                shadow_pass.draw_indexed(0..item.num_indices, 0, 0..1);
            }
        }

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pbr-render-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.hdr_texture_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: shot.bg_linear[0] as f64,
                            g: shot.bg_linear[1] as f64,
                            b: shot.bg_linear[2] as f64,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_texture_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            if shot.scene.environment != EnvironmentPreset::DarkStudio {
                render_pass.set_pipeline(&self.sky_pipeline);
                render_pass.set_bind_group(0, &self.frame_bind_group, &[]);
                render_pass.draw(0..3, 0..1);
            }

            render_pass.set_pipeline(main_pipeline);
            render_pass.set_bind_group(0, &self.frame_bind_group, &[]);
            render_pass.set_bind_group(2, &self.shadow_bind_group, &[]);
            for item in &shot.render_items {
                if item.is_sprite {
                    continue;
                }
                render_pass.set_bind_group(1, &item.bind_group, &[]);
                render_pass.set_vertex_buffer(0, item.vertex_buffer.slice(..));
                render_pass.set_index_buffer(item.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                render_pass.draw_indexed(0..item.num_indices, 0, 0..1);
            }

            if shot.outline_enabled && shot.outline_width > 0.0 {
                render_pass.set_pipeline(&self.outline_pipeline);
                render_pass.set_bind_group(0, &self.frame_bind_group, &[]);
                for item in &shot.render_items {
                    if item.is_sprite {
                        continue;
                    }
                    if let Some(outline_vb) = &item.outline_vertex_buffer {
                        render_pass.set_bind_group(1, &item.bind_group, &[]);
                        render_pass.set_vertex_buffer(0, outline_vb.slice(..));
                        render_pass.set_index_buffer(
                            item.index_buffer.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        render_pass.draw_indexed(0..item.num_indices, 0, 0..1);
                    }
                }
            }

            if !sprite_draw_order.is_empty() {
                render_pass.set_pipeline(&self.sprite_pipeline);
                render_pass.set_bind_group(0, &self.frame_bind_group, &[]);
                render_pass.set_bind_group(2, &self.shadow_bind_group, &[]);
                for (item_idx, _) in sprite_draw_order {
                    let item = &shot.render_items[item_idx];
                    render_pass.set_bind_group(1, &item.bind_group, &[]);
                    render_pass.set_vertex_buffer(0, item.vertex_buffer.slice(..));
                    render_pass.set_index_buffer(
                        item.index_buffer.slice(..),
                        wgpu::IndexFormat::Uint32,
                    );
                    render_pass.draw_indexed(0..item.num_indices, 0, 0..1);
                }
            }

            if num_particle_verts > 0 {
                render_pass.set_pipeline(&self.particle_pipeline);
                render_pass.set_bind_group(0, &self.frame_bind_group, &[]);
                render_pass.set_vertex_buffer(0, self.particle_vertex_buffer.slice(..));
                render_pass.draw(0..num_particle_verts, 0..1);
            }
        }

        let run_fullscreen_pass = |encoder: &mut wgpu::CommandEncoder,
                                   label: &str,
                                   target: &wgpu::TextureView,
                                   pipeline: &wgpu::RenderPipeline,
                                   bind_group: &wgpu::BindGroup| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bind_group, &[]);
            pass.draw(0..3, 0..1);
        };

        run_fullscreen_pass(
            &mut encoder,
            "bloom-extract-pass",
            &self.bloom_a_view,
            &self.bloom_extract_pipeline,
            &self.bg_extract,
        );
        for _ in 0..2 {
            run_fullscreen_pass(
                &mut encoder,
                "bloom-blur-h-pass",
                &self.bloom_b_view,
                &self.blur_h_pipeline,
                &self.bg_blur_h,
            );
            run_fullscreen_pass(
                &mut encoder,
                "bloom-blur-v-pass",
                &self.bloom_a_view,
                &self.blur_v_pipeline,
                &self.bg_blur_v,
            );
        }
        run_fullscreen_pass(
            &mut encoder,
            "tonemap-bloom-pass",
            &self.ldr_texture_view,
            &self.tonemap_bloom_pipeline,
            &self.bg_tonemap,
        );
        run_fullscreen_pass(
            &mut encoder,
            "fxaa-pass",
            &self.color_texture_view,
            &self.fxaa_pipeline,
            &self.bg_fxaa,
        );

        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.color_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_bytes_per_row),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );

        self.queue.submit(std::iter::once(encoder.finish()));

        let buffer_slice = self.readback_buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        buffer_slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .context("Failed to receive map_async result")?
            .context("Failed to map readback buffer")?;

        let mapped = buffer_slice.get_mapped_range();
        let row_bytes = self.unpadded_bytes_per_row as usize;
        let padded_row_bytes = self.padded_bytes_per_row as usize;
        let mut pixels = Vec::with_capacity(row_bytes * self.height as usize);

        for row in 0..self.height as usize {
            let start = row * padded_row_bytes;
            let end = start + row_bytes;
            pixels.extend_from_slice(&mapped[start..end]);
        }

        drop(mapped);
        self.readback_buffer.unmap();

        composite_overlays(
            &mut pixels,
            self.width,
            self.height,
            time_sec,
            &shot.shot_overlays,
        );

        Ok(pixels)
    }

    /// Renders a single frame at `time_sec` (handling multi-shot timelines, transitions, and overlays)
    /// and returns tightly packed RGBA8 bytes (`width * height * 4`).
    pub fn render_frame(&mut self, time_sec: f32) -> Result<Vec<u8>> {
        if self.shots.is_empty() {
            return Err(anyhow!("Scene contains no renderable shots"));
        }

        let mut shot_idx = self.shots.len() - 1;
        let mut shot_start = 0.0f32;
        for (idx, s) in self.shots.iter().enumerate() {
            let end = shot_start + s.duration;
            if time_sec < end || idx + 1 == self.shots.len() {
                shot_idx = idx;
                break;
            }
            shot_start = end;
        }

        let shot_dur = self.shots[shot_idx].duration;
        let local_t = (time_sec - shot_start).clamp(0.0, shot_dur);
        let outgoing_trans = self.shots[shot_idx].transition;
        let outgoing_td = self.shots[shot_idx].transition_duration;

        let mut rgba = self.render_shot_frame(shot_idx, local_t)?;

        // Outgoing transition into next shot
        if shot_idx + 1 < self.shots.len() {
            let next_dur = self.shots[shot_idx + 1].duration;
            let td = outgoing_td.min(shot_dur * 0.8).min(next_dur * 0.8);
            if td > 1e-4 {
                match outgoing_trans {
                    TransitionKind::Cut => {}
                    TransitionKind::FadeBlack | TransitionKind::FlashWhite => {
                        let half_td = td * 0.5;
                        if local_t >= shot_dur - half_td {
                            let alpha = ((local_t - (shot_dur - half_td)) / half_td).clamp(0.0, 1.0);
                            let target = if outgoing_trans == TransitionKind::FadeBlack {
                                0.0f32
                            } else {
                                255.0f32
                            };
                            blend_uniform_color(&mut rgba, target, alpha);
                        }
                    }
                    TransitionKind::WipeLeft => {
                        if local_t >= shot_dur - td {
                            let u = ((local_t - (shot_dur - td)) / td).clamp(0.0, 1.0);
                            let eased = EasingCurve::EaseInOutCubic.apply(u);
                            let next_rgba = self.render_shot_frame(shot_idx + 1, 0.0)?;
                            apply_wipe_left(&mut rgba, &next_rgba, self.width, self.height, eased);
                        }
                    }
                }
            }
        }

        // Incoming half of fade_black / flash_white from previous shot
        if shot_idx > 0 {
            let prev_trans = self.shots[shot_idx - 1].transition;
            if matches!(
                prev_trans,
                TransitionKind::FadeBlack | TransitionKind::FlashWhite
            ) {
                let prev_dur = self.shots[shot_idx - 1].duration;
                let td = self.shots[shot_idx - 1]
                    .transition_duration
                    .min(prev_dur * 0.8)
                    .min(shot_dur * 0.8);
                let half_td = td * 0.5;
                if half_td > 1e-4 && local_t < half_td {
                    let alpha = (1.0 - local_t / half_td).clamp(0.0, 1.0);
                    let target = if prev_trans == TransitionKind::FadeBlack {
                        0.0f32
                    } else {
                        255.0f32
                    };
                    blend_uniform_color(&mut rgba, target, alpha);
                }
            }
        }

        composite_overlays(
            &mut rgba,
            self.width,
            self.height,
            time_sec,
            &self.global_overlays,
        );

        Ok(rgba)
    }
}

fn blend_uniform_color(rgba: &mut [u8], target: f32, alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    let add = target * a;
    for px in rgba.chunks_exact_mut(4) {
        px[0] = (px[0] as f32 * inv + add).round() as u8;
        px[1] = (px[1] as f32 * inv + add).round() as u8;
        px[2] = (px[2] as f32 * inv + add).round() as u8;
    }
}

fn apply_wipe_left(
    dst: &mut [u8],
    next: &[u8],
    width: u32,
    height: u32,
    progress: f32,
) {
    let w = width as usize;
    let split_x = ((1.0 - progress.clamp(0.0, 1.0)) * width as f32).round() as i32;
    let bar_half = 2i32;

    for y in 0..height as usize {
        let row_off = y * w * 4;
        for x in 0..w {
            let xi = x as i32;
            let idx = row_off + x * 4;
            if (xi - split_x).abs() <= bar_half {
                dst[idx] = 15;
                dst[idx + 1] = 13;
                dst[idx + 2] = 23;
                dst[idx + 3] = 255;
            } else if xi > split_x {
                dst[idx..idx + 4].copy_from_slice(&next[idx..idx + 4]);
            }
        }
    }
}

fn ensure_parent_dir(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create output directory {}", parent.display())
            })?;
        }
    }
    Ok(())
}

/// Renders a single frame from `scene` to a PNG image at `out_path`.
pub fn render_preview_file(
    scene: SceneConfig,
    settings: &RenderSettings,
    frame_idx: u32,
    out_path: &Path,
) -> Result<()> {
    ensure_parent_dir(out_path)?;
    let mut renderer = Renderer::new(settings.width, settings.height, scene)?;
    let time_sec = frame_idx as f32 / settings.fps as f32;
    let rgba = renderer.render_frame(time_sec)?;
    let img = RgbaImage::from_raw(settings.width, settings.height, rgba)
        .context("Failed to construct RGBA image from rendered buffer")?;
    img.save(out_path)
        .with_context(|| format!("Failed to save {}", out_path.display()))?;
    Ok(())
}

/// Renders all frames of `scene` to an MP4 video at `out_path` via `ffmpeg`.
pub fn render_video_file(
    scene: SceneConfig,
    settings: &RenderSettings,
    out_path: &Path,
) -> Result<()> {
    ensure_parent_dir(out_path)?;
    let mut renderer = Renderer::new(settings.width, settings.height, scene)?;
    let mut encoder = VideoEncoder::new(
        settings.width,
        settings.height,
        settings.fps,
        out_path,
        settings.audio_path.as_deref(),
    )?;

    for frame_idx in 0..settings.total_frames {
        let time_sec = frame_idx as f32 / settings.fps as f32;
        let rgba = renderer.render_frame(time_sec)?;
        encoder.write_frame(&rgba)?;
    }

    encoder.finish()?;
    Ok(())
}

/// Renders all frames of `scene` to an animated GIF at `out_path` via `ffmpeg` palettegen/paletteuse.
pub fn render_gif_file(
    scene: SceneConfig,
    settings: &RenderSettings,
    out_path: &Path,
) -> Result<()> {
    ensure_parent_dir(out_path)?;
    let mut renderer = Renderer::new(settings.width, settings.height, scene)?;
    let mut encoder = VideoEncoder::new_gif(settings.width, settings.height, settings.fps, out_path)?;

    for frame_idx in 0..settings.total_frames {
        let time_sec = frame_idx as f32 / settings.fps as f32;
        let rgba = renderer.render_frame(time_sec)?;
        encoder.write_frame(&rgba)?;
    }

    encoder.finish()?;
    Ok(())
}
