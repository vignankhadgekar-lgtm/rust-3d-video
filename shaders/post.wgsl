struct PostUniforms {
    texel_size: vec2<f32>,
    bloom_texel_size: vec2<f32>,
    bloom_threshold: f32,
    bloom_intensity: f32,
    vignette_strength: f32,
    time_sec: f32,
    speed_lines_color: vec4<f32>,
    speed_lines_params: vec4<f32>,
}

@group(0) @binding(0)
var<uniform> post: PostUniforms;

@group(0) @binding(1)
var linear_sampler: sampler;

@group(0) @binding(2)
var tex_a: texture_2d<f32>;

@group(0) @binding(3)
var tex_b: texture_2d<f32>;

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_fullscreen(@builtin(vertex_index) idx: u32) -> VertexOutput {
    let x = f32((idx << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(idx & 2u) * 2.0 - 1.0;
    var out: VertexOutput;
    out.clip_position = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return out;
}

fn aces_filmic(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_bloom_extract(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(tex_a, linear_sampler, in.uv).rgb;
    let brightness = max(color.r, max(color.g, color.b));
    let threshold = post.bloom_threshold;
    let knee = threshold * 0.5 + 0.0001;
    let soft = clamp(brightness - threshold + knee, 0.0, 2.0 * knee);
    let contribution = (soft * soft) / (4.0 * knee + 0.00001);
    let weight = max(brightness - threshold, contribution) / max(brightness, 0.00001);
    return vec4<f32>(color * max(weight, 0.0), 1.0);
}

fn blur_separable(uv: vec2<f32>, dir: vec2<f32>) -> vec3<f32> {
    var weights = array<f32, 5>(0.227027, 0.1945946, 0.1216216, 0.054054, 0.016216);
    let step_uv = dir * post.bloom_texel_size * 1.75;
    var acc = textureSample(tex_a, linear_sampler, uv).rgb * weights[0];
    for (var i = 1; i < 5; i = i + 1) {
        let offset = step_uv * f32(i);
        acc += textureSample(tex_a, linear_sampler, uv + offset).rgb * weights[i];
        acc += textureSample(tex_a, linear_sampler, uv - offset).rgb * weights[i];
    }
    return acc;
}

@fragment
fn fs_blur_h(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(blur_separable(in.uv, vec2<f32>(1.0, 0.0)), 1.0);
}

@fragment
fn fs_blur_v(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(blur_separable(in.uv, vec2<f32>(0.0, 1.0)), 1.0);
}

@fragment
fn fs_tonemap_bloom(in: VertexOutput) -> @location(0) vec4<f32> {
    let hdr = textureSample(tex_a, linear_sampler, in.uv).rgb;
    let bloom = textureSample(tex_b, linear_sampler, in.uv).rgb;
    let combined = hdr + bloom * post.bloom_intensity;
    let mapped = aces_filmic(combined);

    let centered = in.uv - vec2<f32>(0.5, 0.5);
    let dist_sq = dot(centered, centered);
    let vignette = clamp(1.0 - dist_sq * post.vignette_strength * 2.2, 0.0, 1.0);
    var out_color = mapped * vignette;

    // Procedural radial anime speed lines around screen edges, keeping center clear
    let speed_intensity = post.speed_lines_color.a;
    if speed_intensity > 0.001 {
        let aspect = max(post.speed_lines_params.y, 0.1);
        let delta = centered * vec2<f32>(aspect, 1.0);
        let radius = length(delta);
        let angle = atan2(delta.y, delta.x);
        let sectors = max(round(post.speed_lines_params.x), 8.0);
        let sector_pos = (angle / 6.2831853 + 0.5) * sectors;
        let raw_id = floor(sector_pos);
        let sector_id = raw_id - floor(raw_id / sectors) * sectors;
        let sector_f = fract(sector_pos);

        let t_tick = floor(post.time_sec * 18.0);
        let h1 = fract(sin(sector_id * 127.1 + t_tick * 31.7) * 43758.5453);
        let h2 = fract(sin(sector_id * 269.5 + t_tick * 59.3) * 19341.231);

        let line_center = 0.22 + 0.56 * h1;
        let half_width = mix(0.08, 0.24, h2);
        let radial_start = mix(0.28, 0.48, h2);
        let radial_t = smoothstep(radial_start, radial_start + 0.22, radius);
        let width_scale = mix(0.12, 1.0, radial_t);
        let dist_to_line = abs(sector_f - line_center);
        let streak = (1.0 - smoothstep(half_width * width_scale * 0.28, half_width * width_scale, dist_to_line)) * radial_t;
        let active_mask = step(0.30, h1);
        let line_alpha = clamp(streak * active_mask * speed_intensity, 0.0, 1.0);
        out_color = mix(out_color, post.speed_lines_color.rgb, line_alpha);
    }

    // Impact frames (flash, high_contrast, invert)
    let impact_mode = i32(round(post.speed_lines_params.z));
    let impact_strength = clamp(post.speed_lines_params.w, 0.0, 1.0);
    if impact_mode == 1 {
        out_color = mix(out_color, vec3<f32>(1.0), 0.90 * impact_strength);
    } else if impact_mode == 2 {
        let luma = dot(out_color, vec3<f32>(0.2126, 0.7152, 0.0722));
        let bw = vec3<f32>(smoothstep(0.28, 0.34, luma));
        out_color = mix(out_color, bw, impact_strength);
    } else if impact_mode == 3 {
        let inv = clamp(vec3<f32>(1.0) - out_color, vec3<f32>(0.0), vec3<f32>(1.0));
        out_color = mix(out_color, inv, impact_strength);
    }

    return vec4<f32>(out_color, 1.0);
}

fn perceptual_luma(c: vec3<f32>) -> f32 {
    let linear_luma = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    return sqrt(max(linear_luma, 0.0));
}

@fragment
fn fs_fxaa(in: VertexOutput) -> @location(0) vec4<f32> {
    let ts = post.texel_size;
    let rgb_m = textureSample(tex_a, linear_sampler, in.uv).rgb;
    let rgb_nw = textureSample(tex_a, linear_sampler, in.uv + vec2<f32>(-1.0, -1.0) * ts).rgb;
    let rgb_ne = textureSample(tex_a, linear_sampler, in.uv + vec2<f32>( 1.0, -1.0) * ts).rgb;
    let rgb_sw = textureSample(tex_a, linear_sampler, in.uv + vec2<f32>(-1.0,  1.0) * ts).rgb;
    let rgb_se = textureSample(tex_a, linear_sampler, in.uv + vec2<f32>( 1.0,  1.0) * ts).rgb;

    let luma_m = perceptual_luma(rgb_m);
    let luma_nw = perceptual_luma(rgb_nw);
    let luma_ne = perceptual_luma(rgb_ne);
    let luma_sw = perceptual_luma(rgb_sw);
    let luma_se = perceptual_luma(rgb_se);

    let luma_min = min(luma_m, min(min(luma_nw, luma_ne), min(luma_sw, luma_se)));
    let luma_max = max(luma_m, max(max(luma_nw, luma_ne), max(luma_sw, luma_se)));
    let luma_range = luma_max - luma_min;

    if luma_range < max(0.0312, luma_max * 0.125) {
        return vec4<f32>(rgb_m, 1.0);
    }

    var dir = vec2<f32>(
        -((luma_nw + luma_ne) - (luma_sw + luma_se)),
        (luma_nw + luma_sw) - (luma_ne + luma_se),
    );

    let dir_reduce = max((luma_nw + luma_ne + luma_sw + luma_se) * (0.25 * (1.0 / 8.0)), 1.0 / 128.0);
    let rcp_dir_min = 1.0 / (min(abs(dir.x), abs(dir.y)) + dir_reduce);
    dir = clamp(dir * rcp_dir_min, vec2<f32>(-8.0), vec2<f32>(8.0)) * ts;

    let rgb_a = 0.5 * (
        textureSample(tex_a, linear_sampler, in.uv + dir * (1.0 / 3.0 - 0.5)).rgb +
        textureSample(tex_a, linear_sampler, in.uv + dir * (2.0 / 3.0 - 0.5)).rgb
    );
    let rgb_b = rgb_a * 0.5 + 0.25 * (
        textureSample(tex_a, linear_sampler, in.uv + dir * -0.5).rgb +
        textureSample(tex_a, linear_sampler, in.uv + dir *  0.5).rgb
    );

    let luma_b = perceptual_luma(rgb_b);
    let out_rgb = select(rgb_b, rgb_a, luma_b < luma_min || luma_b > luma_max);
    return vec4<f32>(out_rgb, 1.0);
}
