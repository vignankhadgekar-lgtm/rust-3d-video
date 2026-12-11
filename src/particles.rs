use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

use crate::scene::{quantize_step_time, srgb_to_linear_channel, ParticleEmitterConfig, ParticlePreset};

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct ParticleVertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
    pub params: [f32; 4],
}

impl ParticleVertex {
    const ATTRS: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x2,
        2 => Float32x4,
        3 => Float32x4
    ];

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRS,
        }
    }
}

struct ParticleQuad {
    center: Vec3,
    half_w: f32,
    half_h: f32,
    angle: f32,
    depth: f32,
    color: [f32; 4],
    params: [f32; 4],
}

fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

fn rand01(seed: u32, idx: u32, channel: u32) -> f32 {
    let h = hash_u32(seed ^ idx.wrapping_mul(0x9e37_79b9) ^ channel.wrapping_mul(0x85eb_ca6b));
    (h & 0x00ff_ffff) as f32 / 16_777_216.0
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn srgb_to_linear3(c: [f32; 3]) -> [f32; 3] {
    [
        srgb_to_linear_channel(c[0]),
        srgb_to_linear_channel(c[1]),
        srgb_to_linear_channel(c[2]),
    ]
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn default_preset_size(preset: ParticlePreset) -> f32 {
    match preset {
        ParticlePreset::Sakura => 0.11,
        ParticlePreset::Sparkles => 0.22,
        ParticlePreset::Smoke => 0.36,
        ParticlePreset::Sparks => 0.24,
        ParticlePreset::Confetti => 0.12,
    }
}

fn confetti_palette_srgb(idx: u32) -> [f32; 3] {
    const PALETTE: [[f32; 3]; 5] = [
        [1.0, 0.33, 0.48], // coral pink
        [1.0, 0.85, 0.20], // sunny yellow
        [0.24, 0.82, 0.98], // sky cyan
        [0.36, 0.92, 0.58], // mint green
        [0.72, 0.44, 0.98], // pop violet
    ];
    PALETTE[(idx as usize) % PALETTE.len()]
}

fn eval_emitter_quads(
    emitter: &ParticleEmitterConfig,
    time_sec: f32,
    cam_pos: Vec3,
    cam_forward: Vec3,
    cam_right: Vec3,
    cam_up: Vec3,
    out: &mut Vec<ParticleQuad>,
) {
    let t_eval = quantize_step_time(time_sec, emitter.step_fps);
    if t_eval < emitter.start {
        return;
    }
    if let Some(end) = emitter.end {
        if t_eval > end {
            return;
        }
    }

    let count = emitter.count;
    if count == 0 {
        return;
    }

    let local_t = t_eval - emitter.start;
    let fade_in = if emitter.start > 0.0 {
        smoothstep(0.0, 0.10, local_t)
    } else {
        1.0
    };
    let fade_out = match emitter.end {
        Some(end) => 1.0 - smoothstep((end - 0.15).max(emitter.start), end, t_eval),
        None => 1.0,
    };
    let window_alpha = (fade_in * fade_out).clamp(0.0, 1.0);
    if window_alpha <= 0.001 {
        return;
    }

    let origin = Vec3::from(emitter.origin);
    let spread = Vec3::from(emitter.spread);
    let base_size = emitter.size.unwrap_or_else(|| default_preset_size(emitter.preset));
    let speed = emitter.speed.max(0.0);
    let seed = emitter.seed;

    for idx in 0..count {
        let r0 = rand01(seed, idx, 0);
        let r1 = rand01(seed, idx, 1);
        let r2 = rand01(seed, idx, 2);
        let r3 = rand01(seed, idx, 3);
        let r4 = rand01(seed, idx, 4);
        let r5 = rand01(seed, idx, 5);
        let r6 = rand01(seed, idx, 6);

        let quad = match emitter.preset {
            ParticlePreset::Sakura => {
                let x_span = spread.x.max(2.0);
                let y_span = spread.y.max(2.0);
                let fall_rate = speed * (0.55 + 0.55 * r3);
                let y_prog = (r2 + (local_t * fall_rate) / y_span).fract();
                let x_prog = (r0
                    + (local_t * speed * 0.24) / x_span
                    + (local_t * (1.1 + r4) + r5 * TAU).sin() * 0.07)
                    .fract();
                let center = Vec3::new(
                    origin.x + (x_prog - 0.5) * x_span,
                    origin.y + (0.5 - y_prog) * y_span,
                    origin.z + (r1 - 0.5) * spread.z + (local_t * (0.9 + r6) + r2 * TAU).cos() * 0.22,
                );
                let edge_fade = smoothstep(0.0, 0.10, y_prog) * (1.0 - smoothstep(0.88, 1.0, y_prog));
                let alpha = window_alpha * edge_fade * 0.96;
                if alpha <= 0.005 {
                    continue;
                }
                let flutter = 0.42 + 0.58 * (local_t * (2.5 + 2.0 * r3) + r0 * TAU).cos().abs();
                let s = base_size * (0.75 + 0.50 * r6);
                let angle = r5 * TAU + (local_t * (1.3 + r4) + r6 * TAU).sin() * 1.15;

                let default_srgb = lerp3([1.0, 0.62, 0.78], [1.0, 0.90, 0.94], r4);
                let rgb = emitter
                    .color
                    .map(|c| {
                        let gain = 0.85 + 0.20 * r4;
                        srgb_to_linear3([c[0] * gain, c[1] * gain, c[2] * gain])
                    })
                    .unwrap_or_else(|| srgb_to_linear3(default_srgb));

                ParticleQuad {
                    center,
                    half_w: s * flutter,
                    half_h: s * 1.18,
                    angle,
                    depth: (center - cam_pos).dot(cam_forward),
                    color: [rgb[0], rgb[1], rgb[2], alpha],
                    params: [0.0, y_prog, r4, 0.0],
                }
            }
            ParticlePreset::Sparkles => {
                let cycle_dur = (1.15 / speed.max(0.1)).clamp(0.35, 3.0);
                let life = (local_t / cycle_dur + r0).fract();
                let twinkle = (life * PI).sin().clamp(0.0, 1.0).powf(0.75);
                let alpha = window_alpha * smoothstep(0.0, 0.15, twinkle);
                if twinkle <= 0.02 || alpha <= 0.005 {
                    continue;
                }
                let drift = Vec3::new(
                    0.0,
                    (life - 0.5) * 0.25 * speed.min(2.0),
                    0.0,
                );
                let center = origin
                    + Vec3::new(
                        (r1 - 0.5) * spread.x,
                        (r2 - 0.5) * spread.y,
                        (r3 - 0.5) * spread.z,
                    )
                    + drift;
                let s = base_size * (0.55 + 0.65 * r4) * (0.25 + 0.75 * twinkle);
                let angle = (r5 - 0.5) * 0.55 + (local_t * 0.6 + r6 * TAU).sin() * 0.15;

                let default_srgb = lerp3([1.0, 0.88, 0.45], [0.85, 0.96, 1.0], r6);
                let lin = emitter
                    .color
                    .map(srgb_to_linear3)
                    .unwrap_or_else(|| srgb_to_linear3(default_srgb));
                let boost = 1.65;

                ParticleQuad {
                    center,
                    half_w: s,
                    half_h: s,
                    angle,
                    depth: (center - cam_pos).dot(cam_forward),
                    color: [lin[0] * boost, lin[1] * boost, lin[2] * boost, alpha],
                    params: [1.0, life, twinkle, 0.0],
                }
            }
            ParticlePreset::Smoke => {
                let cycle_dur = (1.25 / speed.max(0.1)).clamp(0.40, 3.0);
                let life = if emitter.start > 0.0 {
                    let spawn_delay = r0 * 0.40 * cycle_dur;
                    if local_t < spawn_delay {
                        continue;
                    }
                    ((local_t - spawn_delay) / cycle_dur).fract()
                } else {
                    (local_t / cycle_dur + r0).fract()
                };

                let eased = 1.0 - (1.0 - life).powi(2);
                let life_fade = 1.0 - smoothstep(0.62, 1.0, life);
                let alpha = window_alpha * life_fade * 0.92;
                if alpha <= 0.005 {
                    continue;
                }

                let offset = Vec3::new(
                    (r1 - 0.5) * spread.x,
                    (0.15 + 0.85 * r2) * spread.y * 0.85,
                    (r3 - 0.5) * spread.z,
                ) * eased;
                let center = origin + offset;
                let s = base_size * (0.45 + 0.95 * eased) * (0.75 + 0.45 * r4);
                let angle = r5 * TAU + (r6 - 0.5) * 1.4 * life;

                let lin = emitter
                    .color
                    .map(srgb_to_linear3)
                    .unwrap_or_else(|| srgb_to_linear3([0.96, 0.95, 0.93]));

                ParticleQuad {
                    center,
                    half_w: s,
                    half_h: s,
                    angle,
                    depth: (center - cam_pos).dot(cam_forward),
                    color: [lin[0], lin[1], lin[2], alpha],
                    params: [2.0, life, r4, 0.0],
                }
            }
            ParticlePreset::Sparks => {
                let cycle_dur = (0.55 / speed.max(0.1)).clamp(0.20, 1.6);
                let life = if emitter.start > 0.0 {
                    let spawn_delay = r0 * 0.25 * cycle_dur;
                    if local_t < spawn_delay {
                        continue;
                    }
                    ((local_t - spawn_delay) / cycle_dur).fract()
                } else {
                    (local_t / cycle_dur + r0).fract()
                };

                let eased = 1.0 - (1.0 - life).powi(3);
                let life_fade = 1.0 - smoothstep(0.55, 1.0, life);
                let alpha = window_alpha * life_fade;
                if alpha <= 0.005 {
                    continue;
                }

                let raw_dir = Vec3::new(
                    (r1 - 0.5) * spread.x.max(0.2),
                    (r2 - 0.35) * spread.y.max(0.2),
                    (r3 - 0.5) * spread.z.max(0.2),
                );
                let dir = raw_dir.normalize_or(Vec3::Y);
                let travel = speed.max(0.2) * (1.2 + 1.4 * r4) * eased;
                let center = origin + dir * travel;

                let screen_dir = Vec2::new(dir.dot(cam_right), dir.dot(cam_up));
                let angle = if screen_dir.length_squared() > 1e-6 {
                    screen_dir.y.atan2(screen_dir.x)
                } else {
                    r5 * TAU
                };

                let s = base_size * (0.75 + 0.5 * r6);
                let half_w = s * (1.75 - 0.95 * life);
                let half_h = s * 0.24 * (1.0 - 0.4 * life);

                let default_srgb = lerp3([1.0, 0.55, 0.14], [1.0, 0.92, 0.42], r5);
                let lin = emitter
                    .color
                    .map(srgb_to_linear3)
                    .unwrap_or_else(|| srgb_to_linear3(default_srgb));
                let boost = 1.85;

                ParticleQuad {
                    center,
                    half_w,
                    half_h,
                    angle,
                    depth: (center - cam_pos).dot(cam_forward),
                    color: [lin[0] * boost, lin[1] * boost, lin[2] * boost, alpha],
                    params: [3.0, life, 0.0, 0.0],
                }
            }
            ParticlePreset::Confetti => {
                let x_span = spread.x.max(2.0);
                let y_span = spread.y.max(2.0);
                let fall_rate = speed * (0.70 + 0.65 * r3);
                let y_prog = (r2 + (local_t * fall_rate) / y_span).fract();
                let x_prog = (r0 + (local_t * (1.6 + r4) + r5 * TAU).sin() * 0.06).fract();
                let center = Vec3::new(
                    origin.x + (x_prog - 0.5) * x_span,
                    origin.y + (0.5 - y_prog) * y_span,
                    origin.z + (r1 - 0.5) * spread.z + (local_t * (1.2 + r6) + r2 * TAU).cos() * 0.16,
                );
                let edge_fade = smoothstep(0.0, 0.08, y_prog) * (1.0 - smoothstep(0.90, 1.0, y_prog));
                let alpha = window_alpha * edge_fade * 0.98;
                if alpha <= 0.005 {
                    continue;
                }

                let tumble = 0.28 + 0.72 * (local_t * (4.5 + 3.5 * r6) + r1 * TAU).cos().abs();
                let s = base_size * (0.80 + 0.45 * r4);
                let angle = r5 * TAU + local_t * (2.6 + 2.5 * r4) * speed.max(0.25);

                let srgb = emitter.color.unwrap_or_else(|| confetti_palette_srgb(idx ^ seed));
                let lin = srgb_to_linear3(srgb);

                ParticleQuad {
                    center,
                    half_w: s * tumble,
                    half_h: s * 0.85,
                    angle,
                    depth: (center - cam_pos).dot(cam_forward),
                    color: [lin[0], lin[1], lin[2], alpha],
                    params: [4.0, y_prog, 0.0, 0.0],
                }
            }
        };

        out.push(quad);
    }
}

pub fn build_particle_vertices(
    emitters: &[ParticleEmitterConfig],
    time_sec: f32,
    cam_pos: Vec3,
    cam_target: Vec3,
) -> Vec<ParticleVertex> {
    if emitters.is_empty() {
        return Vec::new();
    }

    let cam_forward = (cam_target - cam_pos).normalize_or(Vec3::NEG_Z);
    let up_hint = if cam_forward.y.abs() > 0.99 {
        Vec3::NEG_Z
    } else {
        Vec3::Y
    };
    let cam_right = cam_forward.cross(up_hint).normalize_or(Vec3::X);
    let cam_up = cam_right.cross(cam_forward).normalize_or(Vec3::Y);

    let total_cap: usize = emitters.iter().map(|e| e.count as usize).sum();
    let mut quads = Vec::with_capacity(total_cap);
    for emitter in emitters {
        eval_emitter_quads(
            emitter,
            time_sec,
            cam_pos,
            cam_forward,
            cam_right,
            cam_up,
            &mut quads,
        );
    }

    if quads.is_empty() {
        return Vec::new();
    }

    // Sort back-to-front by view depth so overlapping translucent particles blend cleanly.
    quads.sort_by(|a, b| b.depth.total_cmp(&a.depth));

    let mut vertices = Vec::with_capacity(quads.len() * 6);
    for q in quads {
        let (sin_a, cos_a) = q.angle.sin_cos();
        let axis_x = (cam_right * cos_a + cam_up * sin_a) * q.half_w;
        let axis_y = (-cam_right * sin_a + cam_up * cos_a) * q.half_h;

        let p0 = (q.center - axis_x - axis_y).to_array();
        let p1 = (q.center + axis_x - axis_y).to_array();
        let p2 = (q.center + axis_x + axis_y).to_array();
        let p3 = (q.center - axis_x + axis_y).to_array();

        let v0 = ParticleVertex {
            position: p0,
            uv: [-1.0, -1.0],
            color: q.color,
            params: q.params,
        };
        let v1 = ParticleVertex {
            position: p1,
            uv: [1.0, -1.0],
            color: q.color,
            params: q.params,
        };
        let v2 = ParticleVertex {
            position: p2,
            uv: [1.0, 1.0],
            color: q.color,
            params: q.params,
        };
        let v3 = ParticleVertex {
            position: p3,
            uv: [-1.0, 1.0],
            color: q.color,
            params: q.params,
        };

        vertices.push(v0);
        vertices.push(v1);
        vertices.push(v2);
        vertices.push(v0);
        vertices.push(v2);
        vertices.push(v3);
    }

    vertices
}
