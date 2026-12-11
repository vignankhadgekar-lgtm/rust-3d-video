use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub uv: [f32; 2],
}

impl Vertex {
    const ATTRIBS: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x3,
        3 => Float32x2,
    ];

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBS,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TextureData {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub default_base_color: [f32; 3],
    pub default_metallic: f32,
    pub default_roughness: f32,
    pub default_emissive: [f32; 3],
    pub base_color_texture: Option<TextureData>,
}

impl MeshData {
    pub fn from_geometry(vertices: Vec<Vertex>, indices: Vec<u32>) -> Self {
        Self {
            vertices,
            indices,
            default_base_color: [0.8, 0.8, 0.8],
            default_metallic: 0.0,
            default_roughness: 0.5,
            default_emissive: [0.0, 0.0, 0.0],
            base_color_texture: None,
        }
    }
}

/// Generates a unit cube centered at the origin (`[-0.5, 0.5]^3`) with outward-facing
/// normals and counter-clockwise triangle winding.
pub fn unit_cube() -> MeshData {
    let h = 0.5;
    let white = [1.0, 1.0, 1.0];

    let faces: [([[f32; 3]; 4], [f32; 3]); 6] = [
        // +Z (Front)
        ([[-h, -h, h], [h, -h, h], [h, h, h], [-h, h, h]], [0.0, 0.0, 1.0]),
        // -Z (Back)
        ([[h, -h, -h], [-h, -h, -h], [-h, h, -h], [h, h, -h]], [0.0, 0.0, -1.0]),
        // +X (Right)
        ([[h, -h, h], [h, -h, -h], [h, h, -h], [h, h, h]], [1.0, 0.0, 0.0]),
        // -X (Left)
        ([[-h, -h, -h], [-h, -h, h], [-h, h, h], [-h, h, -h]], [-1.0, 0.0, 0.0]),
        // +Y (Top)
        ([[-h, h, h], [h, h, h], [h, h, -h], [-h, h, -h]], [0.0, 1.0, 0.0]),
        // -Y (Bottom)
        ([[-h, -h, -h], [h, -h, -h], [h, -h, h], [-h, -h, h]], [0.0, -1.0, 0.0]),
    ];

    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    let face_uvs = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];

    for (face_idx, (positions, normal)) in faces.into_iter().enumerate() {
        let base = (face_idx * 4) as u32;
        for (corner_idx, position) in positions.into_iter().enumerate() {
            vertices.push(Vertex {
                position,
                normal,
                color: white,
                uv: face_uvs[corner_idx],
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    MeshData::from_geometry(vertices, indices)
}

/// Generates a 1x1 unit quad on `z = 0` (`[-0.5, 0.5]` in X and Y) facing `+Z` for 2D sprites.
pub fn unit_sprite_quad() -> MeshData {
    let h = 0.5;
    let normal = [0.0, 0.0, 1.0];
    let color = [1.0, 1.0, 1.0];

    let vertices = vec![
        Vertex { position: [-h, -h, 0.0], normal, color, uv: [0.0, 1.0] },
        Vertex { position: [h, -h, 0.0], normal, color, uv: [1.0, 1.0] },
        Vertex { position: [h, h, 0.0], normal, color, uv: [1.0, 0.0] },
        Vertex { position: [-h, h, 0.0], normal, color, uv: [0.0, 0.0] },
    ];
    let indices = vec![0, 1, 2, 0, 2, 3];

    let mut mesh = MeshData::from_geometry(vertices, indices);
    mesh.default_base_color = [1.0, 1.0, 1.0];
    mesh.default_metallic = 0.0;
    mesh.default_roughness = 0.85;
    mesh
}

/// Generates a 1x1 unit plane on `y = 0` (`[-0.5, 0.5]` in X and Z) facing `+Y`.
pub fn unit_plane() -> MeshData {
    let h = 0.5;
    let normal = [0.0, 1.0, 0.0];
    let color = [1.0, 1.0, 1.0];

    let vertices = vec![
        Vertex { position: [-h, 0.0, h], normal, color, uv: [0.0, 1.0] },
        Vertex { position: [h, 0.0, h], normal, color, uv: [1.0, 1.0] },
        Vertex { position: [h, 0.0, -h], normal, color, uv: [1.0, 0.0] },
        Vertex { position: [-h, 0.0, -h], normal, color, uv: [0.0, 0.0] },
    ];
    let indices = vec![0, 1, 2, 0, 2, 3];

    MeshData::from_geometry(vertices, indices)
}

/// Generates a unit cylinder (radius `0.5`, height `1.0`, centered at origin).
pub fn unit_cylinder(segments: u32) -> MeshData {
    let segs = segments.max(3);
    let radius = 0.5;
    let half_h = 0.5;
    let color = [1.0, 1.0, 1.0];

    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    // Side wall
    let side_base = 0u32;
    for i in 0..=segs {
        let u = i as f32 / segs as f32;
        let theta = u * std::f32::consts::TAU;
        let nx = theta.cos();
        let nz = -theta.sin();
        let x = radius * nx;
        let z = radius * nz;

        vertices.push(Vertex {
            position: [x, -half_h, z],
            normal: [nx, 0.0, nz],
            color,
            uv: [u, 1.0],
        });
        vertices.push(Vertex {
            position: [x, half_h, z],
            normal: [nx, 0.0, nz],
            color,
            uv: [u, 0.0],
        });
    }

    for i in 0..segs {
        let i0 = side_base + i * 2;
        let i1 = i0 + 1;
        let i2 = i0 + 2;
        let i3 = i0 + 3;
        indices.extend_from_slice(&[i0, i2, i3, i0, i3, i1]);
    }

    // Top cap (+Y)
    let top_center_idx = vertices.len() as u32;
    vertices.push(Vertex {
        position: [0.0, half_h, 0.0],
        normal: [0.0, 1.0, 0.0],
        color,
        uv: [0.5, 0.5],
    });
    let top_ring_start = vertices.len() as u32;
    for i in 0..=segs {
        let theta = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let c = theta.cos();
        let s = theta.sin();
        vertices.push(Vertex {
            position: [radius * c, half_h, -radius * s],
            normal: [0.0, 1.0, 0.0],
            color,
            uv: [0.5 + 0.5 * c, 0.5 - 0.5 * s],
        });
    }
    for i in 0..segs {
        indices.extend_from_slice(&[
            top_center_idx,
            top_ring_start + i,
            top_ring_start + i + 1,
        ]);
    }

    // Bottom cap (-Y)
    let bot_center_idx = vertices.len() as u32;
    vertices.push(Vertex {
        position: [0.0, -half_h, 0.0],
        normal: [0.0, -1.0, 0.0],
        color,
        uv: [0.5, 0.5],
    });
    let bot_ring_start = vertices.len() as u32;
    for i in 0..=segs {
        let theta = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let c = theta.cos();
        let s = theta.sin();
        vertices.push(Vertex {
            position: [radius * c, -half_h, -radius * s],
            normal: [0.0, -1.0, 0.0],
            color,
            uv: [0.5 + 0.5 * c, 0.5 + 0.5 * s],
        });
    }
    for i in 0..segs {
        indices.extend_from_slice(&[
            bot_center_idx,
            bot_ring_start + i + 1,
            bot_ring_start + i,
        ]);
    }

    MeshData::from_geometry(vertices, indices)
}

/// Generates a UV sphere (radius `0.5`, centered at origin).
pub fn unit_sphere(stacks: u32, slices: u32) -> MeshData {
    let stacks = stacks.max(4);
    let slices = slices.max(6);
    let radius = 0.5;
    let color = [1.0, 1.0, 1.0];

    let mut vertices = Vec::with_capacity(((stacks + 1) * (slices + 1)) as usize);
    let mut indices = Vec::with_capacity((stacks * slices * 6) as usize);

    for r in 0..=stacks {
        let v = r as f32 / stacks as f32;
        let phi = v * std::f32::consts::PI;
        let sin_phi = phi.sin();
        let cos_phi = phi.cos();

        for c in 0..=slices {
            let u = c as f32 / slices as f32;
            let theta = u * std::f32::consts::TAU;
            let nx = sin_phi * theta.cos();
            let ny = cos_phi;
            let nz = -sin_phi * theta.sin();

            vertices.push(Vertex {
                position: [radius * nx, radius * ny, radius * nz],
                normal: [nx, ny, nz],
                color,
                uv: [u, v],
            });
        }
    }

    let stride = slices + 1;
    for r in 0..stacks {
        for c in 0..slices {
            let r0c0 = r * stride + c;
            let r1c0 = (r + 1) * stride + c;
            let r1c1 = r1c0 + 1;
            let r0c1 = r0c0 + 1;

            indices.extend_from_slice(&[r0c0, r1c0, r1c1, r0c0, r1c1, r0c1]);
        }
    }

    MeshData::from_geometry(vertices, indices)
}
