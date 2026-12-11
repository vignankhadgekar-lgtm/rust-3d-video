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

@group(0) @binding(0)
var<uniform> frame: FrameUniforms;

struct ParticleVertexInput {
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) params: vec4<f32>,
}

struct ParticleVertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) params: vec4<f32>,
}

@vertex
fn vs_particle(in: ParticleVertexInput) -> ParticleVertexOutput {
    var out: ParticleVertexOutput;
    out.world_pos = in.position;
    out.clip_position = frame.view_proj * vec4<f32>(in.position, 1.0);
    out.uv = in.uv;
    out.color = in.color;
    out.params = in.params;
    return out;
}

@fragment
fn fs_particle(in: ParticleVertexOutput) -> @location(0) vec4<f32> {
    let aa = clamp(length(fwidth(in.uv)) * 0.65, 0.014, 0.09);
    let preset = i32(round(in.params.x));
    let p = in.uv;

    var rgb = in.color.rgb;
    var alpha = 0.0;

    if preset == 0 {
        // sakura: anime cherry blossom petal with V-notch tip and subtle 2-tone cel shading
        let q = vec2<f32>(abs(p.x) * 1.25, p.y);
        let notch = 0.25 * exp(-q.x * q.x * 18.0);
        let tip_y = q.y + notch;
        let half_w = mix(0.08, 0.64, smoothstep(-0.82, 0.22, q.y))
            * (1.0 - 0.56 * smoothstep(0.18, 0.78, tip_y));
        let dx = q.x - half_w;
        let dy = max(-0.82 - q.y, tip_y - 0.74);
        let d = length(max(vec2<f32>(dx, dy), vec2<f32>(0.0))) + min(max(dx, dy), 0.0);

        let fill_mask = 1.0 - smoothstep(-aa, aa, d);
        let inner_mask = 1.0 - smoothstep(-aa, aa, d + 0.055);
        let shade = select(0.80, 1.0, (p.y - p.x * 0.35) > -0.12);
        let base_col = rgb * shade;
        let edge_col = rgb * 0.42;
        rgb = mix(edge_col, base_col, inner_mask);
        alpha = fill_mask * in.color.a;
    } else if preset == 1 {
        // sparkles: crisp 4-point concave anime star twinkle
        let ap = abs(p);
        let d_h = ap.x * 1.05 + ap.y * 4.4 - 0.92;
        let d_v = ap.y * 1.05 + ap.x * 4.4 - 0.92;
        let d_c = length(ap) * 3.1 - 0.85;
        let d = min(min(d_h, d_v), d_c);

        let star_mask = 1.0 - smoothstep(-aa * 1.4, aa * 1.4, d);
        let core_mask = 1.0 - smoothstep(-aa * 1.4, aa * 1.4, d + 0.30);
        rgb = mix(rgb, vec3<f32>(1.9, 1.85, 1.75), core_mask);
        alpha = star_mask * in.color.a;
    } else if preset == 2 {
        // smoke: multi-lobe cartoon puff with bold ink outline and 2-tone cel shadow
        let c0 = length(p - vec2<f32>(0.0, -0.04)) - 0.44;
        let c1 = length(p - vec2<f32>(-0.32, -0.14)) - 0.30;
        let c2 = length(p - vec2<f32>(0.32, -0.10)) - 0.28;
        let c3 = length(p - vec2<f32>(0.06, 0.24)) - 0.28;
        let d = min(min(c0, c1), min(c2, c3));

        let fill_mask = 1.0 - smoothstep(-aa, aa, d);
        let inner_mask = 1.0 - smoothstep(-aa, aa, d + 0.065);
        let ink = vec3<f32>(0.005, 0.004, 0.009);
        let cel_band = select(0.72, 1.0, (p.y * 0.85 + p.x * 0.30) > -0.12);
        rgb = mix(ink, rgb * cel_band, inner_mask);
        alpha = fill_mask * in.color.a;
    } else if preset == 3 {
        // sparks: tapered anime action streak aligned along uv.x
        let taper = max(0.0, 1.0 - abs(p.x));
        let half_thick = 0.84 * pow(taper, 0.72);
        let d_y = abs(p.y) - half_thick;
        let d_x = abs(p.x) - 0.96;
        let d = max(d_y, d_x);

        let streak_mask = 1.0 - smoothstep(-aa * 1.5, aa * 1.5, d);
        let core_mask = 1.0 - smoothstep(-aa * 1.5, aa * 1.5, d + 0.32);
        rgb = mix(rgb, vec3<f32>(1.95, 1.88, 1.55), core_mask);
        alpha = streak_mask * in.color.a;
    } else {
        // confetti: rounded cartoon square with dark comic border
        let q = abs(p) - vec2<f32>(0.68, 0.54);
        let d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - 0.08;
        let fill_mask = 1.0 - smoothstep(-aa, aa, d);
        let inner_mask = 1.0 - smoothstep(-aa, aa, d + 0.075);
        let ink = vec3<f32>(0.005, 0.004, 0.009);
        rgb = mix(ink, rgb, inner_mask);
        alpha = fill_mask * in.color.a;
    }

    if alpha < 0.015 {
        discard;
    }

    let dist = length(frame.camera_pos.xyz - in.world_pos);
    let fog_density = frame.fog_color.w;
    let fog_factor = clamp(1.0 - exp(-pow(dist * fog_density, 2.0)), 0.0, 0.72);
    let final_rgb = mix(rgb, frame.fog_color.rgb, fog_factor);
    return vec4<f32>(final_rgb, alpha);
}
