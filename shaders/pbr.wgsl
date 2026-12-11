struct FrameUniforms {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    fog_color: vec4<f32>,
    cutaway_plane: vec4<f32>,
    cutaway_params: vec4<f32>,
    env_params: vec4<f32>,
    toon_params: vec4<f32>,
    toon_shadow: vec4<f32>,
    outline_params: vec4<f32>,
    proj_params: vec4<f32>,
}

struct ObjectUniforms {
    model: mat4x4<f32>,
    normal_mat: mat4x4<f32>,
    base_color: vec4<f32>,
    material: vec4<f32>,
    emissive: vec4<f32>,
    uv_rect: vec4<f32>,
}

@group(0) @binding(0)
var<uniform> frame: FrameUniforms;

@group(1) @binding(0)
var<uniform> object: ObjectUniforms;

@group(1) @binding(1)
var base_color_tex: texture_2d<f32>;

@group(1) @binding(2)
var base_color_sampler: sampler;

@group(2) @binding(0)
var shadow_map: texture_depth_2d;

@group(2) @binding(1)
var shadow_sampler: sampler_comparison;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) uv: vec2<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) shadow_pos: vec4<f32>,
    @location(4) uv: vec2<f32>,
}

struct ShadowVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
}

struct SkyVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

struct OutlineVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
}

const PI: f32 = 3.14159265359;

fn cutaway_signed_distance(world_pos: vec3<f32>) -> f32 {
    return dot(world_pos, frame.cutaway_plane.xyz) - frame.cutaway_plane.w;
}

fn is_cutaway_clipped(world_pos: vec3<f32>) -> bool {
    return frame.env_params.y >= 0.5
        && object.material.z >= 0.5
        && cutaway_signed_distance(world_pos) > 0.0;
}

@vertex
fn vs_shadow(in: VertexInput) -> ShadowVertexOutput {
    var out: ShadowVertexOutput;
    let world_pos = object.model * vec4<f32>(in.position, 1.0);
    out.clip_position = frame.light_view_proj * world_pos;
    out.world_pos = world_pos.xyz;
    return out;
}

@fragment
fn fs_shadow(in: ShadowVertexOutput) {
    if is_cutaway_clipped(in.world_pos) {
        discard;
    }
}

@vertex
fn vs_sky(@builtin(vertex_index) idx: u32) -> SkyVertexOutput {
    let x = f32((idx << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(idx & 2u) * 2.0 - 1.0;
    var out: SkyVertexOutput;
    out.clip_position = vec4<f32>(x, y, 0.9999, 1.0);
    out.ndc = vec2<f32>(x, y);
    return out;
}

@fragment
fn fs_sky(in: SkyVertexOutput) -> @location(0) vec4<f32> {
    let near_h = frame.inv_view_proj * vec4<f32>(in.ndc, 0.0, 1.0);
    let far_h = frame.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let near_p = near_h.xyz / near_h.w;
    let far_p = far_h.xyz / far_h.w;
    var ray_dir = normalize(far_p - near_p);
    if frame.proj_params.x >= 0.5 {
        let cam_forward = ray_dir;
        let up_hint = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, -1.0), abs(cam_forward.y) > 0.999);
        let cam_right = normalize(cross(cam_forward, up_hint));
        let cam_up = normalize(cross(cam_right, cam_forward));
        ray_dir = normalize(
            cam_forward
                + cam_right * (in.ndc.x * frame.proj_params.z * 0.42)
                + cam_up * (in.ndc.y * 0.42),
        );
    }

    let env_mode = i32(round(frame.env_params.x));
    if env_mode == 1 {
        let up = ray_dir.y;
        let t_sky = smoothstep(-0.05, 0.55, up);
        let t_ground = smoothstep(-0.45, -0.02, up);
        let nadir = vec3<f32>(0.52, 0.56, 0.62);
        let horizon = vec3<f32>(0.68, 0.72, 0.78);
        let zenith = vec3<f32>(0.93, 0.95, 0.98);
        var sky = mix(nadir, horizon, t_ground);
        sky = mix(sky, zenith, t_sky);
        return vec4<f32>(sky, 1.0);
    }
    if env_mode == 2 {
        let t_sky = smoothstep(-0.25, 0.70, ray_dir.y);
        let horizon = vec3<f32>(0.022, 0.060, 0.150);
        let zenith = vec3<f32>(0.010, 0.026, 0.075);
        var sky = mix(horizon, zenith, t_sky);

        let px = in.clip_position.xy;
        let minor_step = 32.0;
        let major_step = 160.0;
        let minor_cell = fract(px / minor_step);
        let major_cell = fract(px / major_step);
        let minor_d = min(
            min(minor_cell.x, 1.0 - minor_cell.x),
            min(minor_cell.y, 1.0 - minor_cell.y),
        ) * minor_step;
        let major_d = min(
            min(major_cell.x, 1.0 - major_cell.x),
            min(major_cell.y, 1.0 - major_cell.y),
        ) * major_step;
        let minor_line = 1.0 - smoothstep(0.0, 1.25, minor_d);
        let major_line = 1.0 - smoothstep(0.0, 1.75, major_d);
        let grid_color = vec3<f32>(0.09, 0.28, 0.56);
        sky += grid_color * (minor_line * 0.14 + major_line * 0.34);
        return vec4<f32>(sky, 1.0);
    }
    if env_mode == 3 {
        // anime_sunset: Makoto-Shinkai-inspired deep indigo zenith -> twilight violet -> coral-orange horizon -> golden glow
        let up = ray_dir.y;
        let nadir = vec3<f32>(0.045, 0.032, 0.115);
        let horizon_coral = vec3<f32>(1.18, 0.34, 0.15);
        let mid_violet = vec3<f32>(0.34, 0.11, 0.38);
        let zenith_indigo = vec3<f32>(0.020, 0.028, 0.125);

        let t_ground = smoothstep(-0.28, 0.01, up);
        let t_mid = smoothstep(0.01, 0.18, up);
        let t_zenith = smoothstep(0.14, 0.44, up);

        var sky = mix(nadir, horizon_coral, t_ground);
        sky = mix(sky, mid_violet, t_mid);
        sky = mix(sky, zenith_indigo, t_zenith);

        // Warm golden sunset horizon glow
        let sun_dir = normalize(vec3<f32>(0.42, 0.11, -0.90));
        let sun_dot = max(dot(ray_dir, sun_dir), 0.0);
        let horizon_band = exp(-abs(up - 0.03) * 9.5);
        sky += vec3<f32>(1.45, 0.62, 0.18) * pow(sun_dot, 5.0) * (0.45 + 0.55 * horizon_band);
        sky += vec3<f32>(2.10, 1.15, 0.42) * pow(sun_dot, 36.0) * 0.65;

        return vec4<f32>(sky, 1.0);
    }
    if env_mode == 4 {
        // cartoon_pastel: crisp modern cartoon explainer sky (vibrant sky-cyan to warm cream)
        let up = ray_dir.y;
        let nadir = vec3<f32>(0.76, 0.72, 0.63);
        let horizon = vec3<f32>(1.04, 0.94, 0.76);
        let mid_aqua = vec3<f32>(0.48, 0.84, 0.94);
        let zenith = vec3<f32>(0.18, 0.66, 0.96);

        let t_ground = smoothstep(-0.42, -0.10, up);
        let t_mid = smoothstep(-0.10, 0.14, up);
        let t_zenith = smoothstep(0.10, 0.48, up);

        var sky = mix(nadir, horizon, t_ground);
        sky = mix(sky, mid_aqua, t_mid);
        sky = mix(sky, zenith, t_zenith);
        return vec4<f32>(sky, 1.0);
    }

    return vec4<f32>(frame.fog_color.rgb, 1.0);
}

@vertex
fn vs_outline(in: VertexInput) -> OutlineVertexOutput {
    var out: OutlineVertexOutput;
    let world_pos = (object.model * vec4<f32>(in.position, 1.0)).xyz;
    let normal_3x3 = mat3x3<f32>(
        object.normal_mat[0].xyz,
        object.normal_mat[1].xyz,
        object.normal_mat[2].xyz,
    );
    let world_normal = normalize(normal_3x3 * in.normal);
    let cam_dist = length(frame.camera_pos.xyz - world_pos);
    let dist_scale = select(
        clamp(0.45 + 0.16 * cam_dist, 0.5, 2.5),
        clamp(frame.proj_params.y / 6.0, 0.4, 2.5),
        frame.proj_params.x >= 0.5,
    );
    let extruded_world = world_pos + world_normal * (frame.outline_params.w * dist_scale);
    out.world_pos = extruded_world;
    out.clip_position = frame.view_proj * vec4<f32>(extruded_world, 1.0);
    return out;
}

@fragment
fn fs_outline(in: OutlineVertexOutput) -> @location(0) vec4<f32> {
    if is_cutaway_clipped(in.world_pos) {
        discard;
    }
    let dist = length(frame.camera_pos.xyz - in.world_pos);
    let fog_density = frame.fog_color.w;
    let fog_factor = clamp(1.0 - exp(-pow(dist * fog_density, 2.0)), 0.0, 1.0);
    let final_color = mix(frame.outline_params.rgb, frame.fog_color.rgb, fog_factor);
    return vec4<f32>(final_color, 1.0);
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    let world_pos = object.model * vec4<f32>(in.position, 1.0);
    out.world_pos = world_pos.xyz;
    out.clip_position = frame.view_proj * world_pos;
    out.shadow_pos = frame.light_view_proj * world_pos;

    let normal_3x3 = mat3x3<f32>(
        object.normal_mat[0].xyz,
        object.normal_mat[1].xyz,
        object.normal_mat[2].xyz,
    );
    out.world_normal = normalize(normal_3x3 * in.normal);
    out.color = in.color;
    out.uv = in.uv * object.uv_rect.zw + object.uv_rect.xy;
    return out;
}

fn distribution_ggx(n: vec3<f32>, h: vec3<f32>, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let n_dot_h = max(dot(n, h), 0.0);
    let n_dot_h2 = n_dot_h * n_dot_h;

    let denom = n_dot_h2 * (a2 - 1.0) + 1.0;
    return a2 / max(PI * denom * denom, 0.00001);
}

fn geometry_schlick_ggx(n_dot_v: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;
    return n_dot_v / max(n_dot_v * (1.0 - k) + k, 0.00001);
}

fn geometry_smith(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, roughness: f32) -> f32 {
    let n_dot_v = max(dot(n, v), 0.0);
    let n_dot_l = max(dot(n, l), 0.0);
    return geometry_schlick_ggx(n_dot_v, roughness) * geometry_schlick_ggx(n_dot_l, roughness);
}

fn fresnel_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(clamp(1.0 - cos_theta, 0.0, 1.0), 5.0);
}

fn fresnel_schlick_roughness(cos_theta: f32, f0: vec3<f32>, roughness: f32) -> vec3<f32> {
    return f0 + (max(vec3<f32>(1.0 - roughness), f0) - f0) * pow(clamp(1.0 - cos_theta, 0.0, 1.0), 5.0);
}

fn eval_directional_light(
    l_dir: vec3<f32>,
    radiance: vec3<f32>,
    n: vec3<f32>,
    v: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    f0: vec3<f32>,
) -> vec3<f32> {
    let l = normalize(l_dir);
    let h = normalize(v + l);
    let n_dot_l = max(dot(n, l), 0.0);
    if n_dot_l <= 0.0 {
        return vec3<f32>(0.0);
    }

    let ndf = distribution_ggx(n, h, roughness);
    let g = geometry_smith(n, v, l, roughness);
    let f = fresnel_schlick(max(dot(h, v), 0.0), f0);

    let numerator = ndf * g * f;
    let denominator = max(4.0 * max(dot(n, v), 0.0) * n_dot_l, 0.0001);
    let specular = numerator / denominator;

    let ks = f;
    let kd = (vec3<f32>(1.0) - ks) * (1.0 - metallic);

    return (kd * albedo / PI + specular) * radiance * n_dot_l;
}

fn sample_shadow_pcf(shadow_pos: vec4<f32>, n: vec3<f32>, l: vec3<f32>) -> f32 {
    let proj = shadow_pos.xyz / shadow_pos.w;
    let uv = vec2<f32>(proj.x * 0.5 + 0.5, -proj.y * 0.5 + 0.5);
    let depth = proj.z;

    let in_bounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0 && depth >= 0.0 && depth <= 1.0;

    let texel_size = 1.0 / 2048.0;
    let bias = max(0.0018 * (1.0 - max(dot(n, l), 0.0)), 0.0005);
    var shadow = 0.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let offset = vec2<f32>(f32(x), f32(y)) * texel_size;
            shadow += textureSampleCompare(
                shadow_map,
                shadow_sampler,
                uv + offset,
                depth - bias,
            );
        }
    }
    return select(1.0, shadow / 9.0, in_bounds);
}

fn evaluate_lit_surface(in: VertexOutput, is_front: bool, albedo: vec3<f32>) -> vec3<f32> {
    let raw_n = normalize(in.world_normal);
    let n = select(-raw_n, raw_n, is_front);
    let v = normalize(frame.camera_pos.xyz - in.world_pos);

    let metallic = clamp(object.material.x, 0.0, 1.0);
    let roughness = clamp(object.material.y, 0.04, 1.0);

    let f0 = mix(vec3<f32>(0.04), albedo, metallic);

    let env_mode = i32(round(frame.env_params.x));

    // Studio 3-point lighting tuned per environment preset
    let key_dir = vec3<f32>(0.55, 0.85, 0.55);
    let fill_dir = vec3<f32>(-0.75, 0.35, 0.45);
    let rim_dir = vec3<f32>(-0.20, 0.55, -0.85);

    var key_color = vec3<f32>(1.0, 0.94, 0.86) * 3.2;
    var fill_color = vec3<f32>(0.62, 0.78, 1.0) * 1.15;
    var rim_color = vec3<f32>(0.88, 0.94, 1.0) * 1.50;
    var sky_color = vec3<f32>(0.24, 0.28, 0.36);
    var ground_color = vec3<f32>(0.05, 0.05, 0.06);
    var softbox_strength = 0.75;

    if env_mode == 1 {
        // Bright studio: crisp 3-point lighting + bright hemisphere ambient
        key_color = vec3<f32>(1.0, 0.97, 0.92) * 4.4;
        fill_color = vec3<f32>(0.76, 0.85, 1.0) * 1.15;
        rim_color = vec3<f32>(1.0, 0.99, 0.96) * 1.95;
        sky_color = vec3<f32>(0.62, 0.67, 0.76);
        ground_color = vec3<f32>(0.26, 0.29, 0.34);
        softbox_strength = 1.20;
    } else if env_mode == 2 {
        // Blueprint: technical cool-white key + cyan/blue fill & rim
        key_color = vec3<f32>(0.95, 0.98, 1.0) * 3.25;
        fill_color = vec3<f32>(0.42, 0.72, 1.0) * 1.45;
        rim_color = vec3<f32>(0.55, 0.85, 1.0) * 1.90;
        sky_color = vec3<f32>(0.26, 0.38, 0.58);
        ground_color = vec3<f32>(0.06, 0.10, 0.18);
        softbox_strength = 0.90;
    } else if env_mode == 3 {
        // anime_sunset: warm golden-amber key, cool violet fill, warm coral rim
        key_color = vec3<f32>(1.0, 0.76, 0.50) * 3.80;
        fill_color = vec3<f32>(0.52, 0.42, 0.96) * 1.45;
        rim_color = vec3<f32>(1.0, 0.62, 0.35) * 2.15;
        sky_color = vec3<f32>(0.36, 0.22, 0.52);
        ground_color = vec3<f32>(0.10, 0.07, 0.18);
        softbox_strength = 0.85;
    } else if env_mode == 4 {
        // cartoon_pastel: crisp bright key, sky-cyan fill, clean warm ambient
        key_color = vec3<f32>(1.0, 0.98, 0.92) * 4.00;
        fill_color = vec3<f32>(0.68, 0.90, 1.0) * 1.55;
        rim_color = vec3<f32>(1.0, 0.97, 0.88) * 1.85;
        sky_color = vec3<f32>(0.56, 0.84, 0.98);
        ground_color = vec3<f32>(0.50, 0.46, 0.40);
        softbox_strength = 0.95;
    }

    let key_l = normalize(key_dir);
    let key_shadow = sample_shadow_pcf(in.shadow_pos, n, key_l);
    let interior_scale = select(0.75, 1.0, is_front);
    var shaded_color = vec3<f32>(0.0);

    if frame.toon_params.x >= 0.5 {
        // Toon / Anime cel-shading mode
        let band_count = clamp(round(frame.toon_params.y), 2.0, 4.0);
        let ndl_raw = max(dot(n, key_l), 0.0);
        let ndl = ndl_raw * mix(0.26, 1.0, key_shadow);
        let ndl_shifted = clamp(ndl * 1.15 + 0.05, 0.0, 0.9999);

        let scaled = ndl_shifted * band_count;
        let band_idx = floor(scaled);
        let band_frac = fract(scaled);
        let aa_step = smoothstep(0.0, 0.05, band_frac);
        let quantized = clamp((band_idx - 1.0 + aa_step) / (band_count - 1.0), 0.0, 1.0);

        let key_max = max(max(key_color.r, key_color.g), max(key_color.b, 0.001));
        let key_tint = key_color / key_max;
        let lit_brightness = clamp(length(key_color) * 0.28, 0.90, 1.35);
        let lit_color = albedo * mix(vec3<f32>(1.0), key_tint, 0.50) * lit_brightness + albedo * sky_color * 0.20;

        let albedo_luma = dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722));
        let shadow_tint = frame.toon_shadow.rgb;
        var shadow_color = mix(albedo * 0.24, shadow_tint * (0.55 + 0.65 * albedo_luma), 0.55);
        if env_mode == 4 {
            // Bright clean cartoon shadows
            shadow_color = mix(shadow_color, albedo * 0.52 + sky_color * 0.08, 0.42);
        }

        var toon_diffuse = mix(shadow_color, lit_color, quantized);

        // Optional comic-book halftone dots inside the shadow band
        if frame.toon_shadow.w >= 0.5 && quantized < 0.45 {
            let angle = 0.523599;
            let ca = cos(angle);
            let sa = sin(angle);
            let p = in.clip_position.xy;
            let rot_p = vec2<f32>(p.x * ca - p.y * sa, p.x * sa + p.y * ca);
            let cell = fract(rot_p / 8.0) - vec2<f32>(0.5);
            let d = length(cell);
            let dot_radius = mix(0.32, 0.12, quantized / 0.45);
            let dot_mask = 1.0 - smoothstep(dot_radius - 0.08, dot_radius + 0.08, d);
            toon_diffuse = mix(toon_diffuse, toon_diffuse * 0.52, dot_mask * 0.78);
        }

        // Crisp cartoon specular highlight spot
        let h = normalize(v + key_l);
        let n_dot_h = max(dot(n, h), 0.0);
        let spec_thresh = clamp(frame.toon_params.w, 0.0, 0.995);
        let spec_spot = smoothstep(spec_thresh - 0.012, spec_thresh + 0.012, n_dot_h);
        let spec_strength = mix(0.25, 1.10, 1.0 - roughness) * mix(1.0, 1.35, metallic);
        let toon_spec = key_tint * spec_spot * spec_strength * step(0.15, ndl);

        // Sharp stepped anime rim highlight
        let rim_max = max(max(rim_color.r, rim_color.g), max(rim_color.b, 0.001));
        let rim_tint = rim_color / rim_max;
        let fresnel = 1.0 - max(dot(n, v), 0.0);
        let rim_gate = smoothstep(-0.15, 0.25, dot(n, key_l) * 0.5 + 0.5);
        let rim_mask = smoothstep(0.62, 0.66, fresnel) * rim_gate;
        let toon_rim = rim_tint * rim_mask * frame.toon_params.z * 0.85;

        shaded_color = (toon_diffuse + toon_spec + toon_rim) * interior_scale + object.emissive.rgb;
    } else {
        var lo = vec3<f32>(0.0);
        lo += eval_directional_light(key_dir, key_color, n, v, albedo, metallic, roughness, f0) * key_shadow;
        lo += eval_directional_light(fill_dir, fill_color, n, v, albedo, metallic, roughness, f0);
        lo += eval_directional_light(rim_dir, rim_color, n, v, albedo, metallic, roughness, f0);

        // Hemisphere sky/ground ambient + studio reflection approximation
        let hemi_factor = n.y * 0.5 + 0.5;
        let ambient_irradiance = mix(ground_color, sky_color, hemi_factor);

        let f_ambient = fresnel_schlick_roughness(max(dot(n, v), 0.0), f0, roughness);
        let kd_ambient = (vec3<f32>(1.0) - f_ambient) * (1.0 - metallic);
        let diffuse_ambient = kd_ambient * albedo * ambient_irradiance;

        let r = reflect(-v, n);
        let env_horizon = mix(ground_color * 0.5, sky_color * 1.45, smoothstep(-0.25, 0.65, r.y));
        let softbox_dir = normalize(vec3<f32>(0.55, 0.85, 0.55));
        let softbox_glow = pow(max(dot(r, softbox_dir), 0.0), mix(32.0, 2.0, roughness)) * softbox_strength;
        let spec_ambient = f_ambient * (env_horizon + vec3<f32>(1.0, 0.95, 0.88) * softbox_glow) * (1.0 - roughness * 0.7);

        shaded_color = (lo + diffuse_ambient + spec_ambient) * interior_scale + object.emissive.rgb;
    }

    if frame.env_params.y >= 0.5 && object.material.z >= 0.5 {
        let signed_dist = cutaway_signed_distance(in.world_pos);
        let rim_w = frame.cutaway_params.w;
        if rim_w > 0.0 {
            let cos_angle = abs(dot(raw_n, frame.cutaway_plane.xyz));
            let sin_angle = max(sqrt(max(1.0 - cos_angle * cos_angle, 0.0)), 0.25);
            let surface_dist = -signed_dist / sin_angle;
            if surface_dist < rim_w {
                let rim_t = 1.0 - smoothstep(rim_w * 0.45, rim_w, surface_dist);
                let rim_hdr = frame.cutaway_params.rgb * 2.0;
                shaded_color = mix(shaded_color, rim_hdr, rim_t);
            }
        }
    }

    // Blend linear HDR color into linear background fog; ACES tone mapping + bloom
    // happen in the post-processing pass.
    let dist = length(frame.camera_pos.xyz - in.world_pos);
    let fog_density = frame.fog_color.w;
    let fog_factor = clamp(1.0 - exp(-pow(dist * fog_density, 2.0)), 0.0, 1.0);
    return mix(shaded_color, frame.fog_color.rgb, fog_factor);
}

@fragment
fn fs_main(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let tex_color = textureSample(base_color_tex, base_color_sampler, in.uv);

    if is_cutaway_clipped(in.world_pos) {
        discard;
    }

    let albedo = object.base_color.rgb * in.color * tex_color.rgb;
    let final_color = evaluate_lit_surface(in, is_front, albedo);
    return vec4<f32>(final_color, 1.0);
}

@fragment
fn fs_sprite(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let tex_color = textureSample(base_color_tex, base_color_sampler, in.uv);

    if tex_color.a < 0.02 || is_cutaway_clipped(in.world_pos) {
        discard;
    }

    let albedo = object.base_color.rgb * in.color * tex_color.rgb;
    var final_color = vec3<f32>(0.0);
    if object.material.w >= 0.5 {
        // Unlit 2D cartoon art keeps exact hand-drawn colors
        final_color = albedo + object.emissive.rgb;
    } else {
        final_color = evaluate_lit_surface(in, is_front, albedo);
    }
    return vec4<f32>(final_color, tex_color.a);
}
