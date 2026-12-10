use std::path::Path;

use anyhow::{anyhow, Context, Result};
use glam::{Mat3, Mat4, Vec3};

use crate::mesh::{MeshData, Vertex};

/// Loads a `.glb` or `.gltf` file into one `MeshData` per primitive, preserving
/// node hierarchy transforms and PBR material factors.
///
/// When `auto_center` is `true`, the combined model is uniformly normalized so its
/// largest dimension is `2.0` units, centered on `X = 0, Z = 0`, and grounded at `Y = 0`.
pub fn load_gltf(path: &Path, auto_center: bool) -> Result<Vec<MeshData>> {
    let (document, buffers, _images) =
        gltf::import(path).with_context(|| format!("Failed to import glTF/GLB from {}", path.display()))?;

    let mut meshes = Vec::new();
    let scene = document
        .default_scene()
        .or_else(|| document.scenes().next())
        .ok_or_else(|| anyhow!("glTF file {} contains no scenes", path.display()))?;

    for node in scene.nodes() {
        visit_node(&node, Mat4::IDENTITY, &buffers, &mut meshes);
    }

    if meshes.is_empty() {
        return Err(anyhow!("No triangle meshes found in {}", path.display()));
    }

    if auto_center {
        normalize_and_center(&mut meshes);
    }

    Ok(meshes)
}

fn visit_node(
    node: &gltf::Node,
    parent_transform: Mat4,
    buffers: &[gltf::buffer::Data],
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
                        })
                        .collect();

                    (verts, raw_indices)
                }
                None => build_flat_normal_mesh(&positions, &colors, &raw_indices),
            };

            let material = primitive.material();
            let pbr = material.pbr_metallic_roughness();
            let base_color = pbr.base_color_factor();
            let emissive = material.emissive_factor();

            out_meshes.push(MeshData {
                vertices,
                indices,
                default_base_color: [base_color[0], base_color[1], base_color[2]],
                default_metallic: pbr.metallic_factor(),
                default_roughness: pbr.roughness_factor(),
                default_emissive: emissive,
            });
        }
    }

    for child in node.children() {
        visit_node(&child, world_transform, buffers, out_meshes);
    }
}

fn build_flat_normal_mesh(
    positions: &[Vec3],
    colors: &[[f32; 3]],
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
