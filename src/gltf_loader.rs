use std::path::Path;

use anyhow::{anyhow, Context, Result};
use glam::{Mat3, Mat4, Vec3};

use crate::mesh::{MeshData, TextureData, Vertex};

/// Loads a `.glb` or `.gltf` file into one `MeshData` per primitive, preserving
/// node hierarchy transforms and PBR material factors.
///
/// When `auto_center` is `true`, the combined model is uniformly normalized so its
/// largest dimension is `2.0` units, centered on `X = 0, Z = 0`, and grounded at `Y = 0`.
pub fn load_gltf(path: &Path, auto_center: bool) -> Result<Vec<MeshData>> {
    let (document, buffers, images) =
        gltf::import(path).with_context(|| format!("Failed to import glTF/GLB from {}", path.display()))?;

    let mut meshes = Vec::new();
    let scene = document
        .default_scene()
        .or_else(|| document.scenes().next())
        .ok_or_else(|| anyhow!("glTF file {} contains no scenes", path.display()))?;

    for node in scene.nodes() {
        visit_node(&node, Mat4::IDENTITY, &buffers, &images, &mut meshes);
    }

    if meshes.is_empty() {
        return Err(anyhow!("No triangle meshes found in {}", path.display()));
    }

    if auto_center {
        normalize_and_center(&mut meshes);
    }

    Ok(meshes)
}

fn gltf_image_to_rgba8(img: &gltf::image::Data) -> Option<TextureData> {
    let width = img.width;
    let height = img.height;
    let expected_pixels = (width as usize).checked_mul(height as usize)?;
    if expected_pixels == 0 {
        return None;
    }

    let rgba = match img.format {
        gltf::image::Format::R8G8B8A8 => {
            if img.pixels.len() < expected_pixels * 4 {
                return None;
            }
            img.pixels[..expected_pixels * 4].to_vec()
        }
        gltf::image::Format::R8G8B8 => {
            if img.pixels.len() < expected_pixels * 3 {
                return None;
            }
            let mut out = Vec::with_capacity(expected_pixels * 4);
            for rgb in img.pixels[..expected_pixels * 3].chunks_exact(3) {
                out.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
            out
        }
        gltf::image::Format::R8G8 => {
            if img.pixels.len() < expected_pixels * 2 {
                return None;
            }
            let mut out = Vec::with_capacity(expected_pixels * 4);
            for rg in img.pixels[..expected_pixels * 2].chunks_exact(2) {
                out.extend_from_slice(&[rg[0], rg[0], rg[0], rg[1]]);
            }
            out
        }
        gltf::image::Format::R8 => {
            if img.pixels.len() < expected_pixels {
                return None;
            }
            let mut out = Vec::with_capacity(expected_pixels * 4);
            for &r in &img.pixels[..expected_pixels] {
                out.extend_from_slice(&[r, r, r, 255]);
            }
            out
        }
        gltf::image::Format::R16G16B16A16 => {
            if img.pixels.len() < expected_pixels * 8 {
                return None;
            }
            let mut out = Vec::with_capacity(expected_pixels * 4);
            for px in img.pixels[..expected_pixels * 8].chunks_exact(8) {
                for ch in px.chunks_exact(2) {
                    let val = u16::from_ne_bytes([ch[0], ch[1]]);
                    out.push((val >> 8) as u8);
                }
            }
            out
        }
        gltf::image::Format::R16G16B16 => {
            if img.pixels.len() < expected_pixels * 6 {
                return None;
            }
            let mut out = Vec::with_capacity(expected_pixels * 4);
            for px in img.pixels[..expected_pixels * 6].chunks_exact(6) {
                for ch in px.chunks_exact(2) {
                    let val = u16::from_ne_bytes([ch[0], ch[1]]);
                    out.push((val >> 8) as u8);
                }
                out.push(255);
            }
            out
        }
        gltf::image::Format::R16G16 => {
            if img.pixels.len() < expected_pixels * 4 {
                return None;
            }
            let mut out = Vec::with_capacity(expected_pixels * 4);
            for px in img.pixels[..expected_pixels * 4].chunks_exact(4) {
                let r = (u16::from_ne_bytes([px[0], px[1]]) >> 8) as u8;
                let a = (u16::from_ne_bytes([px[2], px[3]]) >> 8) as u8;
                out.extend_from_slice(&[r, r, r, a]);
            }
            out
        }
        gltf::image::Format::R16 => {
            if img.pixels.len() < expected_pixels * 2 {
                return None;
            }
            let mut out = Vec::with_capacity(expected_pixels * 4);
            for ch in img.pixels[..expected_pixels * 2].chunks_exact(2) {
                let r = (u16::from_ne_bytes([ch[0], ch[1]]) >> 8) as u8;
                out.extend_from_slice(&[r, r, r, 255]);
            }
            out
        }
        gltf::image::Format::R32G32B32FLOAT => {
            if img.pixels.len() < expected_pixels * 12 {
                return None;
            }
            let mut out = Vec::with_capacity(expected_pixels * 4);
            for px in img.pixels[..expected_pixels * 12].chunks_exact(12) {
                for ch in px.chunks_exact(4) {
                    let f = f32::from_ne_bytes([ch[0], ch[1], ch[2], ch[3]]);
                    out.push((f.clamp(0.0, 1.0) * 255.0).round() as u8);
                }
                out.push(255);
            }
            out
        }
        gltf::image::Format::R32G32B32A32FLOAT => {
            if img.pixels.len() < expected_pixels * 16 {
                return None;
            }
            let mut out = Vec::with_capacity(expected_pixels * 4);
            for px in img.pixels[..expected_pixels * 16].chunks_exact(16) {
                for ch in px.chunks_exact(4) {
                    let f = f32::from_ne_bytes([ch[0], ch[1], ch[2], ch[3]]);
                    out.push((f.clamp(0.0, 1.0) * 255.0).round() as u8);
                }
            }
            out
        }
    };

    Some(TextureData {
        width,
        height,
        rgba,
    })
}

fn visit_node(
    node: &gltf::Node,
    parent_transform: Mat4,
    buffers: &[gltf::buffer::Data],
    images: &[gltf::image::Data],
    out_meshes: &mut Vec<MeshData>,
) {
    let local_transform = Mat4::from_cols_array_2d(&node.transform().matrix());
    let world_transform = parent_transform * local_transform;

    if let Some(mesh) = node.mesh() {
        let normal_mat = Mat3::from_mat4(world_transform.inverse().transpose());

        for primitive in mesh.primitives() {
            if primitive.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }

            let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
            let Some(positions_iter) = reader.read_positions() else {
                continue;
            };

            let positions: Vec<Vec3> = positions_iter
                .map(|p| world_transform.transform_point3(Vec3::from(p)))
                .collect();

            if positions.is_empty() {
                continue;
            }

            let raw_indices: Vec<u32> = match reader.read_indices() {
                Some(idx) => idx.into_u32().collect(),
                None => (0..positions.len() as u32).collect(),
            };

            let colors: Vec<[f32; 3]> = match reader.read_colors(0) {
                Some(col) => col.into_rgb_f32().collect(),
                None => vec![[1.0, 1.0, 1.0]; positions.len()],
            };

            let uvs: Vec<[f32; 2]> = match reader.read_tex_coords(0) {
                Some(tc) => tc.into_f32().collect(),
                None => vec![[0.0, 0.0]; positions.len()],
            };

            let (vertices, indices) = match reader.read_normals() {
                Some(norm_iter) => {
                    let normals: Vec<[f32; 3]> = norm_iter
                        .map(|n| (normal_mat * Vec3::from(n)).normalize_or_zero().to_array())
                        .collect();

                    let verts = positions
                        .iter()
                        .enumerate()
                        .map(|(i, pos)| Vertex {
                            position: pos.to_array(),
                            normal: normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]),
                            color: colors.get(i).copied().unwrap_or([1.0, 1.0, 1.0]),
                            uv: uvs.get(i).copied().unwrap_or([0.0, 0.0]),
                        })
                        .collect();

                    (verts, raw_indices)
                }
                None => build_flat_normal_mesh(&positions, &colors, &uvs, &raw_indices),
            };

            let material = primitive.material();
            let pbr = material.pbr_metallic_roughness();
            let base_color = pbr.base_color_factor();
            let emissive = material.emissive_factor();
            let base_color_texture = pbr
                .base_color_texture()
                .and_then(|info| images.get(info.texture().source().index()))
                .and_then(gltf_image_to_rgba8);

            out_meshes.push(MeshData {
                vertices,
                indices,
                default_base_color: [base_color[0], base_color[1], base_color[2]],
                default_metallic: pbr.metallic_factor(),
                default_roughness: pbr.roughness_factor(),
                default_emissive: emissive,
                base_color_texture,
            });
        }
    }

    for child in node.children() {
        visit_node(&child, world_transform, buffers, images, out_meshes);
    }
}

fn build_flat_normal_mesh(
    positions: &[Vec3],
    colors: &[[f32; 3]],
    uvs: &[[f32; 2]],
    raw_indices: &[u32],
) -> (Vec<Vertex>, Vec<u32>) {
    let mut vertices = Vec::with_capacity(raw_indices.len());
    let mut indices = Vec::with_capacity(raw_indices.len());

    for tri in raw_indices.chunks_exact(3) {
        let i0 = tri[0] as usize;
        let i1 = tri[1] as usize;
        let i2 = tri[2] as usize;
        if i0 >= positions.len() || i1 >= positions.len() || i2 >= positions.len() {
            continue;
        }

        let p0 = positions[i0];
        let p1 = positions[i1];
        let p2 = positions[i2];
        let normal = (p1 - p0)
            .cross(p2 - p0)
            .normalize_or_zero();
        let normal_arr = if normal.length_squared() > 0.0 {
            normal.to_array()
        } else {
            [0.0, 1.0, 0.0]
        };

        let base = vertices.len() as u32;
        for &idx in &[i0, i1, i2] {
            vertices.push(Vertex {
                position: positions[idx].to_array(),
                normal: normal_arr,
                color: colors.get(idx).copied().unwrap_or([1.0, 1.0, 1.0]),
                uv: uvs.get(idx).copied().unwrap_or([0.0, 0.0]),
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    (vertices, indices)
}

fn normalize_and_center(meshes: &mut [MeshData]) {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);

    for mesh in meshes.iter() {
        for v in &mesh.vertices {
            let p = Vec3::from(v.position);
            min = min.min(p);
            max = max.max(p);
        }
    }

    if !min.is_finite() || !max.is_finite() {
        return;
    }

    let extent = max - min;
    let max_extent = extent.x.max(extent.y).max(extent.z);
    let scale = if max_extent > 1e-6 { 2.0 / max_extent } else { 1.0 };
    let anchor = Vec3::new((min.x + max.x) * 0.5, min.y, (min.z + max.z) * 0.5);

    for mesh in meshes.iter_mut() {
        for v in &mut mesh.vertices {
            let p = (Vec3::from(v.position) - anchor) * scale;
            v.position = p.to_array();
        }
    }
}
