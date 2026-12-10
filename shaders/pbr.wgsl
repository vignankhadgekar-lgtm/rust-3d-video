struct FrameUniforms {
    view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    fog_color: vec4<f32>,
}

struct ObjectUniforms {
    model: mat4x4<f32>,
    normal_mat: mat4x4<f32>,
    base_color: vec4<f32>,
    material: vec4<f32>,
    emissive: vec4<f32>,
}

@group(0) @binding(0)
var<uniform> frame: FrameUniforms;

@group(1) @binding(0)
var<uniform> object: ObjectUniforms;

@group(2) @binding(0)
var shadow_map: texture_depth_2d;

@group(2) @binding(1)
var shadow_sampler: sampler_comparison;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) shadow_pos: vec4<f32>,
}

const PI: f32 = 3.14159265359;

@vertex
fn vs_shadow(in: VertexInput) -> @builtin(position) vec4<f32> {
    let world_pos = object.model * vec4<f32>(in.position, 1.0);
    return frame.light_view_proj * world_pos;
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

fn aces_filmic(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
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

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let v = normalize(frame.camera_pos.xyz - in.world_pos);

    let albedo = object.base_color.rgb * in.color;
    let metallic = clamp(object.material.x, 0.0, 1.0);
    let roughness = clamp(object.material.y, 0.04, 1.0);

    let f0 = mix(vec3<f32>(0.04), albedo, metallic);

    // Studio 3-point lighting
    // 1. Warm key light
    let key_dir = vec3<f32>(0.55, 0.85, 0.55);
    let key_color = vec3<f32>(1.0, 0.94, 0.86) * 3.2;

    // 2. Cool fill light
    let fill_dir = vec3<f32>(-0.75, 0.35, 0.45);
    let fill_color = vec3<f32>(0.62, 0.78, 1.0) * 1.15;

    // 3. Subtle rim light
    let rim_dir = vec3<f32>(-0.20, 0.55, -0.85);
    let rim_color = vec3<f32>(0.88, 0.94, 1.0) * 1.50;

    let key_shadow = sample_shadow_pcf(in.shadow_pos, n, normalize(key_dir));

    var lo = vec3<f32>(0.0);
    lo += eval_directional_light(key_dir, key_color, n, v, albedo, metallic, roughness, f0) * key_shadow;
    lo += eval_directional_light(fill_dir, fill_color, n, v, albedo, metallic, roughness, f0);
    lo += eval_directional_light(rim_dir, rim_color, n, v, albedo, metallic, roughness, f0);

    // Hemisphere sky/ground ambient + studio reflection approximation
    let sky_color = vec3<f32>(0.24, 0.28, 0.36);
    let ground_color = vec3<f32>(0.05, 0.05, 0.06);
    let hemi_factor = n.y * 0.5 + 0.5;
    let ambient_irradiance = mix(ground_color, sky_color, hemi_factor);

    let f_ambient = fresnel_schlick_roughness(max(dot(n, v), 0.0), f0, roughness);
    let kd_ambient = (vec3<f32>(1.0) - f_ambient) * (1.0 - metallic);
    let diffuse_ambient = kd_ambient * albedo * ambient_irradiance;

    let r = reflect(-v, n);
    let env_horizon = mix(ground_color * 0.5, sky_color * 1.45, smoothstep(-0.25, 0.65, r.y));
    let softbox_dir = normalize(vec3<f32>(0.55, 0.85, 0.55));
    let softbox_glow = pow(max(dot(r, softbox_dir), 0.0), mix(32.0, 2.0, roughness)) * 0.75;
    let spec_ambient = f_ambient * (env_horizon + vec3<f32>(1.0, 0.95, 0.88) * softbox_glow) * (1.0 - roughness * 0.7);

    let lit_color = lo + diffuse_ambient + spec_ambient + object.emissive.rgb;

    // Blend linear HDR color into linear background fog; ACES tone mapping + bloom
    // happen in the post-processing pass.
    let dist = length(frame.camera_pos.xyz - in.world_pos);
    let fog_density = frame.fog_color.w;
    let fog_factor = clamp(1.0 - exp(-pow(dist * fog_density, 2.0)), 0.0, 1.0);
    let final_color = mix(lit_color, frame.fog_color.rgb, fog_factor);

    return vec4<f32>(final_color, 1.0);
}
