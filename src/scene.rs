use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};
use glam::{EulerRot, Mat4, Vec3, Vec4};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvironmentPreset {
    #[default]
    DarkStudio,
    BrightStudio,
    Blueprint,
    AnimeSunset,
    CartoonPastel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ShadingMode {
    #[default]
    Pbr,
    Toon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CameraProjection {
    #[default]
    Perspective,
    Orthographic,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CameraSettings {
    pub projection: Option<CameraProjection>,
    pub ortho_height: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EasingCurve {
    Linear,
    #[default]
    EaseInOutCubic,
    EaseOutBack,
    EaseOutElastic,
    EaseOutBounce,
    Step,
}

impl EasingCurve {
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EaseInOutCubic => ease_in_out_cubic(t),
            Self::EaseOutBack => {
                let c1 = 1.70158;
                let c3 = c1 + 1.0;
                1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
            }
            Self::EaseOutElastic => {
                if t <= 0.0 {
                    0.0
                } else if t >= 1.0 {
                    1.0
                } else {
                    let c4 = std::f32::consts::TAU / 3.0;
                    2.0_f32.powf(-10.0 * t) * ((t * 10.0 - 0.75) * c4).sin() + 1.0
                }
            }
            Self::EaseOutBounce => {
                let n1 = 7.5625;
                let d1 = 2.75;
                if t < 1.0 / d1 {
                    n1 * t * t
                } else if t < 2.0 / d1 {
                    let u = t - 1.5 / d1;
                    n1 * u * u + 0.75
                } else if t < 2.5 / d1 {
                    let u = t - 2.25 / d1;
                    n1 * u * u + 0.9375
                } else {
                    let u = t - 2.625 / d1;
                    n1 * u * u + 0.984375
                }
            }
            Self::Step => {
                if t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct IntensityKeyframe {
    pub time: f32,
    pub intensity: f32,
    pub easing: Option<EasingCurve>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SpeedLinesConfig {
    pub intensity: Option<f32>,
    #[serde(default = "default_speed_lines_color")]
    pub color: [f32; 3],
    #[serde(default = "default_speed_lines_density")]
    pub density: f32,
    #[serde(default)]
    pub intensity_keyframes: Vec<IntensityKeyframe>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImpactMode {
    #[default]
    Flash,
    HighContrast,
    Invert,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ImpactFrameConfig {
    pub time: f32,
    pub duration: f32,
    #[serde(default)]
    pub mode: ImpactMode,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CameraShakeConfig {
    pub time: f32,
    pub duration: f32,
    pub amplitude: f32,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct VfxConfig {
    pub speed_lines: Option<SpeedLinesConfig>,
    #[serde(default)]
    pub impact_frames: Vec<ImpactFrameConfig>,
    #[serde(default)]
    pub camera_shake: Vec<CameraShakeConfig>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayKind {
    #[default]
    Caption,
    SpeechBubble,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OverlayConfig {
    #[serde(default)]
    pub kind: OverlayKind,
    pub text: String,
    #[serde(default)]
    pub start: f32,
    pub end: Option<f32>,
    #[serde(default = "default_overlay_pos")]
    pub position: [f32; 2],
    #[serde(default = "default_overlay_scale")]
    pub scale: f32,
    pub color: Option<[f32; 3]>,
    pub bg_color: Option<[f32; 3]>,
    pub outline_color: Option<[f32; 3]>,
    #[serde(default = "default_pop_in")]
    pub pop_in: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKind {
    #[default]
    Cut,
    FadeBlack,
    FlashWhite,
    WipeLeft,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ShotCameraConfig {
    pub projection: Option<CameraProjection>,
    pub ortho_height: Option<f32>,
    pub position: Option<[f32; 3]>,
    pub target: Option<[f32; 3]>,
    pub fov_deg: Option<f32>,
    #[serde(default)]
    pub keyframes: Vec<CameraKeyframe>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticlePreset {
    Sakura,
    Sparkles,
    Smoke,
    Sparks,
    Confetti,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ParticleEmitterConfig {
    pub preset: ParticlePreset,
    #[serde(default)]
    pub origin: [f32; 3],
    #[serde(default = "default_particle_spread")]
    pub spread: [f32; 3],
    #[serde(default = "default_particle_count")]
    pub count: u32,
    pub size: Option<f32>,
    #[serde(default = "default_particle_speed")]
    pub speed: f32,
    #[serde(default)]
    pub start: f32,
    pub end: Option<f32>,
    pub color: Option<[f32; 3]>,
    #[serde(default = "default_particle_seed")]
    pub seed: u32,
    pub step_fps: Option<f32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SpriteSheetConfig {
    pub cols: u32,
    pub rows: u32,
    pub fps: f32,
    #[serde(rename = "loop", default = "default_spritesheet_loop")]
    pub loop_anim: bool,
    pub start_frame: Option<u32>,
    pub end_frame: Option<u32>,
}

impl SpriteSheetConfig {
    pub fn sample_uv_rect(&self, time_sec: f32, step_fps: Option<f32>) -> [f32; 4] {
        let cols = self.cols.max(1);
        let rows = self.rows.max(1);
        let total_cells = cols.saturating_mul(rows).max(1);
        let start = self.start_frame.unwrap_or(0).min(total_cells - 1);
        let end = self
            .end_frame
            .unwrap_or(total_cells - 1)
            .min(total_cells - 1)
            .max(start);
        let span = end - start + 1;

        let t = quantize_step_time(time_sec, step_fps).max(0.0);
        let frame_offset = if self.fps <= 0.0 || span <= 1 {
            0
        } else {
            let raw = (t * self.fps + 1e-5).floor() as u32;
            if self.loop_anim {
                raw % span
            } else {
                raw.min(span - 1)
            }
        };
        let frame_idx = start + frame_offset;
        let col = frame_idx % cols;
        let row = frame_idx / cols;

        let u_scale = 1.0 / cols as f32;
        let v_scale = 1.0 / rows as f32;
        [col as f32 * u_scale, row as f32 * v_scale, u_scale, v_scale]
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ShotConfig {
    pub duration: f32,
    #[serde(default)]
    pub transition: TransitionKind,
    #[serde(default = "default_transition_duration")]
    pub transition_duration: f32,
    pub environment: Option<EnvironmentPreset>,
    pub shading: Option<ShadingMode>,
    pub projection: Option<CameraProjection>,
    pub ortho_height: Option<f32>,
    pub step_fps: Option<f32>,
    pub bloom_threshold: Option<f32>,
    pub bloom_intensity: Option<f32>,
    pub vignette: Option<f32>,
    pub fog_density: Option<f32>,
    pub background_color: Option<[f32; 3]>,
    pub toon: Option<ToonConfig>,
    pub outline: Option<OutlineConfig>,
    pub camera: Option<ShotCameraConfig>,
    pub camera_keyframes: Option<Vec<CameraKeyframe>>,
    pub vfx: Option<VfxConfig>,
    pub cutaway: Option<CutawayConfig>,
    pub objects: Option<Vec<SceneObject>>,
    pub overlays: Option<Vec<OverlayConfig>>,
    pub particles: Option<Vec<ParticleEmitterConfig>>,
}

#[derive(Debug, Clone)]
pub struct ResolvedShot {
    pub duration: f32,
    pub transition: TransitionKind,
    pub transition_duration: f32,
    pub scene: SceneConfig,
    pub shot_overlays: Vec<OverlayConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ToonConfig {
    #[serde(default = "default_toon_bands")]
    pub bands: u32,
    #[serde(default = "default_toon_shadow_tint")]
    pub shadow_tint: [f32; 3],
    #[serde(default = "default_toon_rim_strength")]
    pub rim_strength: f32,
    #[serde(default = "default_toon_specular_threshold")]
    pub specular_threshold: f32,
    #[serde(default)]
    pub halftone: bool,
}

impl Default for ToonConfig {
    fn default() -> Self {
        Self {
            bands: default_toon_bands(),
            shadow_tint: default_toon_shadow_tint(),
            rim_strength: default_toon_rim_strength(),
            specular_threshold: default_toon_specular_threshold(),
            halftone: false,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OutlineConfig {
    pub enabled: Option<bool>,
    #[serde(default = "default_outline_width")]
    pub width: f32,
    #[serde(default = "default_outline_color")]
    pub color: [f32; 3],
}

impl Default for OutlineConfig {
    fn default() -> Self {
        Self {
            enabled: None,
            width: default_outline_width(),
            color: default_outline_color(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CutawayKeyframe {
    pub time: f32,
    pub offset: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CutawayConfig {
    #[serde(default = "default_cutaway_normal")]
    pub normal: [f32; 3],
    pub offset: Option<f32>,
    #[serde(default)]
    pub offset_keyframes: Vec<CutawayKeyframe>,
    #[serde(default = "default_rim_width")]
    pub rim_width: f32,
    #[serde(default = "default_rim_color")]
    pub rim_color: [f32; 3],
}

#[derive(Debug, Clone, Deserialize)]
pub struct SceneConfig {
    pub preset: Option<String>,
    #[serde(default)]
    pub environment: EnvironmentPreset,
    #[serde(default)]
    pub shading: ShadingMode,
    #[serde(default)]
    pub projection: CameraProjection,
    pub ortho_height: Option<f32>,
    pub camera: Option<CameraSettings>,
    pub toon: Option<ToonConfig>,
    pub outline: Option<OutlineConfig>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<u32>,
    pub duration: Option<f32>,
    pub audio: Option<String>,
    pub bloom_threshold: Option<f32>,
    pub bloom_intensity: Option<f32>,
    pub vignette: Option<f32>,
    pub fog_density: Option<f32>,
    pub background_color: Option<[f32; 3]>,
    pub step_fps: Option<f32>,
    pub cutaway: Option<CutawayConfig>,
    pub vfx: Option<VfxConfig>,
    #[serde(default)]
    pub particles: Vec<ParticleEmitterConfig>,
    #[serde(default)]
    pub overlays: Vec<OverlayConfig>,
    #[serde(default)]
    pub shots: Vec<ShotConfig>,
    #[serde(default)]
    pub objects: Vec<SceneObject>,
    #[serde(default)]
    pub camera_keyframes: Vec<CameraKeyframe>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ObjectKind {
    Cube,
    Plane,
    Sphere,
    Cylinder,
    Sprite,
    Glb,
    Forma,
    Sculta,
}

impl ObjectKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Cube => "cube",
            Self::Plane => "plane",
            Self::Sphere => "sphere",
            Self::Cylinder => "cylinder",
            Self::Sprite => "sprite",
            Self::Glb => "glb",
            Self::Forma => "forma",
            Self::Sculta => "sculta",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RenderSettings {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub duration: f32,
    pub total_frames: u32,
    pub audio_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SceneValidationSummary {
    pub valid: bool,
    pub scene_path: String,
    pub environment: EnvironmentPreset,
    pub shading: ShadingMode,
    pub projection: CameraProjection,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub duration: f32,
    pub total_frames: u32,
    pub object_count: usize,
    pub camera_keyframe_count: usize,
    pub shot_count: usize,
    pub model_paths: Vec<String>,
    pub texture_paths: Vec<String>,
    pub audio_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ObjectKeyframe {
    pub time: f32,
    pub position: Option<[f32; 3]>,
    pub rotation_deg: Option<[f32; 3]>,
    pub scale: Option<[f32; 3]>,
    pub easing: Option<EasingCurve>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OrbitConfig {
    pub radius: f32,
    pub speed_deg_per_sec: f32,
    #[serde(default)]
    pub phase_deg: f32,
    #[serde(default)]
    pub inclination_deg: f32,
    #[serde(default)]
    pub center: [f32; 3],
}

#[derive(Debug, Clone, Deserialize)]
pub struct SceneObject {
    pub kind: ObjectKind,
    pub path: Option<String>,
    pub texture: Option<String>,
    pub size: Option<[f32; 2]>,
    pub spritesheet: Option<SpriteSheetConfig>,
    #[serde(default)]
    pub billboard: bool,
    #[serde(default = "default_sprite_unlit")]
    pub unlit: bool,
    #[serde(default = "default_auto_center")]
    pub auto_center: bool,
    #[serde(default = "default_cutaway_enabled")]
    pub cutaway: bool,
    #[serde(default)]
    pub position: [f32; 3],
    #[serde(default)]
    pub rotation_deg: [f32; 3],
    #[serde(default = "default_scale")]
    pub scale: [f32; 3],
    pub color: Option<[f32; 3]>,
    pub metallic: Option<f32>,
    pub roughness: Option<f32>,
    pub emissive: Option<[f32; 3]>,
    pub spin_deg_per_sec: Option<f32>,
    pub step_fps: Option<f32>,
    pub orbit: Option<OrbitConfig>,
    #[serde(default)]
    pub keyframes: Vec<ObjectKeyframe>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CameraKeyframe {
    pub time: f32,
    pub position: [f32; 3],
    pub target: [f32; 3],
    #[serde(default = "default_fov_deg")]
    pub fov_deg: f32,
    pub ortho_height: Option<f32>,
    pub easing: Option<EasingCurve>,
}

fn default_sprite_unlit() -> bool {
    true
}

fn default_auto_center() -> bool {
    true
}

fn default_cutaway_enabled() -> bool {
    true
}

fn default_cutaway_normal() -> [f32; 3] {
    [1.0, 0.0, 0.0]
}

fn default_rim_width() -> f32 {
    0.03
}

fn default_rim_color() -> [f32; 3] {
    [1.0, 0.35, 0.08]
}

fn default_scale() -> [f32; 3] {
    [1.0, 1.0, 1.0]
}

fn default_fov_deg() -> f32 {
    45.0
}

fn default_toon_bands() -> u32 {
    3
}

fn default_toon_shadow_tint() -> [f32; 3] {
    [0.22, 0.24, 0.42]
}

fn default_toon_rim_strength() -> f32 {
    0.75
}

fn default_toon_specular_threshold() -> f32 {
    0.85
}

fn default_outline_width() -> f32 {
    0.025
}

fn default_outline_color() -> [f32; 3] {
    [0.06, 0.05, 0.09]
}

fn default_speed_lines_color() -> [f32; 3] {
    [1.0, 0.96, 0.88]
}

fn default_speed_lines_density() -> f32 {
    48.0
}

fn default_overlay_pos() -> [f32; 2] {
    [0.5, 0.82]
}

fn default_overlay_scale() -> f32 {
    1.0
}

fn default_pop_in() -> bool {
    true
}

fn default_transition_duration() -> f32 {
    0.25
}

fn default_spritesheet_loop() -> bool {
    true
}

fn default_particle_spread() -> [f32; 3] {
    [2.0, 2.0, 2.0]
}

fn default_particle_count() -> u32 {
    40
}

fn default_particle_speed() -> f32 {
    1.0
}

fn default_particle_seed() -> u32 {
    1
}

pub fn quantize_step_time(time_sec: f32, step_fps: Option<f32>) -> f32 {
    match step_fps {
        Some(fps) if fps.is_finite() && fps > 0.0 => (time_sec * fps).floor() / fps,
        _ => time_sec,
    }
}

fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// Converts an sRGB `[0..1]` color channel to linear space.
pub fn srgb_to_linear_channel(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn srgb_to_linear(rgb: [f32; 3]) -> [f32; 3] {
    [
        srgb_to_linear_channel(rgb[0]),
        srgb_to_linear_channel(rgb[1]),
        srgb_to_linear_channel(rgb[2]),
    ]
}

impl SceneObject {
    fn sample_keyframes(&self, time_sec: f32) -> (Vec3, Vec3, Vec3) {
        let base_pos = Vec3::from(self.position);
        let base_rot = Vec3::from(self.rotation_deg);
        let base_scale = Vec3::from(self.scale);

        let keys = &self.keyframes;
        if keys.is_empty() {
            return (base_pos, base_rot, base_scale);
        }

        let key_vals = |k: &ObjectKeyframe| {
            (
                k.position.map(Vec3::from).unwrap_or(base_pos),
                k.rotation_deg.map(Vec3::from).unwrap_or(base_rot),
                k.scale.map(Vec3::from).unwrap_or(base_scale),
            )
        };

        if keys.len() == 1 || time_sec <= keys[0].time {
            return key_vals(&keys[0]);
        }
        let last = &keys[keys.len() - 1];
        if time_sec >= last.time {
            return key_vals(last);
        }

        for pair in keys.windows(2) {
            let k0 = &pair[0];
            let k1 = &pair[1];
            if time_sec >= k0.time && time_sec <= k1.time {
                let span = (k1.time - k0.time).max(1e-6);
                let u = ((time_sec - k0.time) / span).clamp(0.0, 1.0);
                let e = k1.easing.or(k0.easing).unwrap_or_default().apply(u);

                let (p0, r0, s0) = key_vals(k0);
                let (p1, r1, s1) = key_vals(k1);
                return (p0.lerp(p1, e), r0.lerp(r1, e), s0.lerp(s1, e));
            }
        }

        key_vals(last)
    }

    fn compute_model_matrix_at(&self, t: f32) -> Mat4 {
        let (mut pos, rot_deg, scale_vec) = self.sample_keyframes(t);
        if let Some(orb) = &self.orbit {
            let angle = (orb.phase_deg + orb.speed_deg_per_sec * t).to_radians();
            let inc = orb.inclination_deg.to_radians();
            let x = orb.radius * angle.cos();
            let z_flat = -orb.radius * angle.sin();
            let y = z_flat * inc.sin();
            let z = z_flat * inc.cos();
            pos = Vec3::from(orb.center) + Vec3::new(x, y, z);
        }
        let sprite_size = if self.kind == ObjectKind::Sprite {
            self.size.unwrap_or([1.0, 1.0])
        } else {
            [1.0, 1.0]
        };
        let final_scale = Vec3::new(
            scale_vec.x * sprite_size[0],
            scale_vec.y * sprite_size[1],
            scale_vec.z,
        );
        let translation = Mat4::from_translation(pos);
        let rx = rot_deg.x.to_radians();
        let ry = (rot_deg.y + self.spin_deg_per_sec.unwrap_or(0.0) * t).to_radians();
        let rz = rot_deg.z.to_radians();
        let rotation = Mat4::from_euler(EulerRot::YXZ, ry, rx, rz);
        let scale = Mat4::from_scale(final_scale);
        translation * rotation * scale
    }

    pub fn model_matrix_for_camera(
        &self,
        time_sec: f32,
        global_step_fps: Option<f32>,
        cam_pos: Vec3,
        cam_target: Vec3,
        is_ortho: bool,
    ) -> Mat4 {
        let t = quantize_step_time(time_sec, self.step_fps.or(global_step_fps));
        if self.kind != ObjectKind::Sprite || !self.billboard {
            return self.compute_model_matrix_at(t);
        }
        let (mut pos, rot_deg, scale_vec) = self.sample_keyframes(t);
        if let Some(orb) = &self.orbit {
            let angle = (orb.phase_deg + orb.speed_deg_per_sec * t).to_radians();
            let inc = orb.inclination_deg.to_radians();
            let x = orb.radius * angle.cos();
            let z_flat = -orb.radius * angle.sin();
            let y = z_flat * inc.sin();
            let z = z_flat * inc.cos();
            pos = Vec3::from(orb.center) + Vec3::new(x, y, z);
        }

        let forward = if is_ortho {
            (cam_pos - cam_target).normalize_or(Vec3::Z)
        } else {
            (cam_pos - pos).normalize_or(Vec3::Z)
        };
        let up_hint = if forward.y.abs() > 0.999 {
            Vec3::NEG_Z
        } else {
            Vec3::Y
        };
        let right = up_hint.cross(forward).normalize_or(Vec3::X);
        let up = forward.cross(right).normalize_or(Vec3::Y);
        let bb_rot = Mat4::from_cols(
            right.extend(0.0),
            up.extend(0.0),
            forward.extend(0.0),
            Vec4::W,
        );
        let rz = (rot_deg.z + self.spin_deg_per_sec.unwrap_or(0.0) * t).to_radians();
        let roll = Mat4::from_rotation_z(rz);

        let sprite_size = self.size.unwrap_or([1.0, 1.0]);
        let final_scale = Vec3::new(
            scale_vec.x * sprite_size[0],
            scale_vec.y * sprite_size[1],
            scale_vec.z,
        );
        Mat4::from_translation(pos) * bb_rot * roll * Mat4::from_scale(final_scale)
    }
}

impl SpeedLinesConfig {
    pub fn sample_intensity(&self, time_sec: f32) -> f32 {
        let keys = &self.intensity_keyframes;
        if keys.is_empty() {
            return self.intensity.unwrap_or(0.85).max(0.0);
        }
        if keys.len() == 1 || time_sec <= keys[0].time {
            return keys[0].intensity.max(0.0);
        }
        let last = &keys[keys.len() - 1];
        if time_sec >= last.time {
            return last.intensity.max(0.0);
        }
        for pair in keys.windows(2) {
            let k0 = &pair[0];
            let k1 = &pair[1];
            if time_sec >= k0.time && time_sec <= k1.time {
                let span = (k1.time - k0.time).max(1e-6);
                let u = ((time_sec - k0.time) / span).clamp(0.0, 1.0);
                let e = k1.easing.or(k0.easing).unwrap_or_default().apply(u);
                return (k0.intensity + (k1.intensity - k0.intensity) * e).max(0.0);
            }
        }
        last.intensity.max(0.0)
    }
}

impl VfxConfig {
    /// Returns `(mode_id, strength)` where `mode_id`: `0 = none, 1 = flash, 2 = high_contrast, 3 = invert`.
    pub fn sample_impact(&self, time_sec: f32) -> (f32, f32) {
        for imp in &self.impact_frames {
            if imp.duration > 0.0 && time_sec >= imp.time && time_sec < imp.time + imp.duration {
                let mode_id = match imp.mode {
                    ImpactMode::Flash => 1.0,
                    ImpactMode::HighContrast => 2.0,
                    ImpactMode::Invert => 3.0,
                };
                let u = ((time_sec - imp.time) / imp.duration).clamp(0.0, 1.0);
                let strength = 1.0 - 0.15 * u;
                return (mode_id, strength);
            }
        }
        (0.0, 0.0)
    }

    /// Returns deterministic `(dx, dy)` screen-plane shake offset in world units at `time_sec`.
    pub fn sample_shake_2d(&self, time_sec: f32) -> (f32, f32) {
        let mut dx = 0.0f32;
        let mut dy = 0.0f32;
        for s in &self.camera_shake {
            if s.duration > 0.0 && s.amplitude > 0.0 && time_sec >= s.time && time_sec < s.time + s.duration {
                let u = ((time_sec - s.time) / s.duration).clamp(0.0, 1.0);
                let decay = (1.0 - u).powi(2);
                let t = time_sec - s.time;
                let sx = (t * 97.3).sin() * 0.60 + (t * 173.1).sin() * 0.40;
                let sy = (t * 113.7).cos() * 0.60 + (t * 199.9).cos() * 0.40;
                dx += sx * s.amplitude * decay;
                dy += sy * s.amplitude * decay;
            }
        }
        (dx, dy)
    }
}

impl CutawayConfig {
    pub fn normalized_normal(&self) -> Vec3 {
        Vec3::from(self.normal).normalize_or(Vec3::X)
    }

    pub fn sample_offset(&self, time_sec: f32) -> f32 {
        let keys = &self.offset_keyframes;
        if keys.is_empty() {
            return self.offset.unwrap_or(0.0);
        }
        if keys.len() == 1 || time_sec <= keys[0].time {
            return keys[0].offset;
        }
        let last = &keys[keys.len() - 1];
        if time_sec >= last.time {
            return last.offset;
        }
        for pair in keys.windows(2) {
            let k0 = &pair[0];
            let k1 = &pair[1];
            if time_sec >= k0.time && time_sec <= k1.time {
                let span = (k1.time - k0.time).max(1e-6);
                let u = ((time_sec - k0.time) / span).clamp(0.0, 1.0);
                let e = ease_in_out_cubic(u);
                return k0.offset + (k1.offset - k0.offset) * e;
            }
        }
        last.offset
    }
}

fn sort_scene_timelines(scene: &mut SceneConfig) {
    scene
        .camera_keyframes
        .sort_by(|a, b| a.time.total_cmp(&b.time));
    for obj in &mut scene.objects {
        obj.keyframes.sort_by(|a, b| a.time.total_cmp(&b.time));
    }
    if let Some(cutaway) = &mut scene.cutaway {
        cutaway
            .offset_keyframes
            .sort_by(|a, b| a.time.total_cmp(&b.time));
    }
    if let Some(vfx) = &mut scene.vfx {
        if let Some(sl) = &mut vfx.speed_lines {
            sl.intensity_keyframes
                .sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        vfx.impact_frames
            .sort_by(|a, b| a.time.total_cmp(&b.time));
        vfx.camera_shake
            .sort_by(|a, b| a.time.total_cmp(&b.time));
    }
}

impl SceneConfig {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path)
            .with_context(|| format!("Failed to read scene file {}", path.display()))?;
        let mut scene: SceneConfig = serde_json::from_str(&raw)
            .with_context(|| format!("Failed to parse scene JSON {}", path.display()))?;
        sort_scene_timelines(&mut scene);
        for shot in &mut scene.shots {
            if let Some(kfs) = &mut shot.camera_keyframes {
                kfs.sort_by(|a, b| a.time.total_cmp(&b.time));
            }
            if let Some(cam) = &mut shot.camera {
                cam.keyframes.sort_by(|a, b| a.time.total_cmp(&b.time));
            }
            if let Some(objs) = &mut shot.objects {
                for obj in objs {
                    obj.keyframes.sort_by(|a, b| a.time.total_cmp(&b.time));
                }
            }
            if let Some(cutaway) = &mut shot.cutaway {
                cutaway
                    .offset_keyframes
                    .sort_by(|a, b| a.time.total_cmp(&b.time));
            }
            if let Some(vfx) = &mut shot.vfx {
                if let Some(sl) = &mut vfx.speed_lines {
                    sl.intensity_keyframes
                        .sort_by(|a, b| a.time.total_cmp(&b.time));
                }
                vfx.impact_frames
                    .sort_by(|a, b| a.time.total_cmp(&b.time));
                vfx.camera_shake
                    .sort_by(|a, b| a.time.total_cmp(&b.time));
            }
        }
        Ok(scene)
    }

    /// Fallback scene used when `--scene` is not specified.
    pub fn default_fallback() -> Self {
        Self {
            preset: None,
            environment: EnvironmentPreset::DarkStudio,
            shading: ShadingMode::Pbr,
            projection: CameraProjection::Perspective,
            ortho_height: None,
            camera: None,
            toon: None,
            outline: None,
            width: None,
            height: None,
            fps: None,
            duration: None,
            audio: None,
            bloom_threshold: None,
            bloom_intensity: None,
            vignette: None,
            fog_density: None,
            background_color: None,
            step_fps: None,
            cutaway: None,
            vfx: None,
            particles: Vec::new(),
            overlays: Vec::new(),
            shots: Vec::new(),
            objects: vec![SceneObject {
                kind: ObjectKind::Cube,
                path: None,
                texture: None,
                size: None,
                spritesheet: None,
                billboard: false,
                unlit: true,
                auto_center: true,
                cutaway: true,
                position: [0.0, 0.0, 0.0],
                rotation_deg: [15.0, 0.0, 0.0],
                scale: [1.0, 1.0, 1.0],
                color: Some([0.85, 0.55, 0.25]),
                metallic: Some(0.85),
                roughness: Some(0.25),
                emissive: None,
                spin_deg_per_sec: Some(80.0),
                step_fps: None,
                orbit: None,
                keyframes: Vec::new(),
            }],
            camera_keyframes: vec![CameraKeyframe {
                time: 0.0,
                position: [2.0, 1.5, 2.5],
                target: [0.0, 0.0, 0.0],
                fov_deg: 45.0,
                ortho_height: None,
                easing: None,
            }],
        }
    }

    pub fn resolved_projection(&self) -> CameraProjection {
        self.camera
            .as_ref()
            .and_then(|c| c.projection)
            .unwrap_or(self.projection)
    }

    pub fn resolved_base_ortho_height(&self) -> f32 {
        self.camera
            .as_ref()
            .and_then(|c| c.ortho_height)
            .or(self.ortho_height)
            .unwrap_or(6.0)
    }

    /// Evaluates the interpolated camera `(position, target, fov_deg, ortho_height)` at `time_sec`,
    /// including deterministic decaying `vfx.camera_shake` offsets when active.
    pub fn sample_camera(&self, time_sec: f32) -> (Vec3, Vec3, f32, f32) {
        let base_ortho = self.resolved_base_ortho_height();
        let keys = &self.camera_keyframes;
        let (mut pos, mut target, fov, ortho_h) = if keys.is_empty() {
            (Vec3::new(2.0, 1.5, 2.5), Vec3::ZERO, 45.0, base_ortho)
        } else if keys.len() == 1 || time_sec <= keys[0].time {
            let k = &keys[0];
            (
                Vec3::from(k.position),
                Vec3::from(k.target),
                k.fov_deg,
                k.ortho_height.unwrap_or(base_ortho),
            )
        } else {
            let last = &keys[keys.len() - 1];
            if time_sec >= last.time {
                (
                    Vec3::from(last.position),
                    Vec3::from(last.target),
                    last.fov_deg,
                    last.ortho_height.unwrap_or(base_ortho),
                )
            } else {
                let mut sampled = (
                    Vec3::from(last.position),
                    Vec3::from(last.target),
                    last.fov_deg,
                    last.ortho_height.unwrap_or(base_ortho),
                );
                for pair in keys.windows(2) {
                    let k0 = &pair[0];
                    let k1 = &pair[1];
                    if time_sec >= k0.time && time_sec <= k1.time {
                        let span = (k1.time - k0.time).max(1e-6);
                        let u = ((time_sec - k0.time) / span).clamp(0.0, 1.0);
                        let e = k1.easing.or(k0.easing).unwrap_or_default().apply(u);

                        let p = Vec3::from(k0.position).lerp(Vec3::from(k1.position), e);
                        let t = Vec3::from(k0.target).lerp(Vec3::from(k1.target), e);
                        let f = k0.fov_deg + (k1.fov_deg - k0.fov_deg) * e;
                        let oh0 = k0.ortho_height.unwrap_or(base_ortho);
                        let oh1 = k1.ortho_height.unwrap_or(base_ortho);
                        let oh = oh0 + (oh1 - oh0) * e;
                        sampled = (p, t, f, oh);
                        break;
                    }
                }
                sampled
            }
        };

        if let Some(vfx) = &self.vfx {
            let (dx, dy) = vfx.sample_shake_2d(time_sec);
            if dx != 0.0 || dy != 0.0 {
                let forward = (target - pos).normalize_or(Vec3::NEG_Z);
                let up_hint = if forward.y.abs() > 0.999 {
                    Vec3::Z
                } else {
                    Vec3::Y
                };
                let right = forward.cross(up_hint).normalize_or(Vec3::X);
                let up = right.cross(forward).normalize_or(Vec3::Y);
                let offset = right * dx + up * dy;
                pos += offset;
                target += offset;
            }
        }

        (pos, target, fov, ortho_h)
    }

    pub fn resolve_settings(
        &self,
        width_override: Option<u32>,
        height_override: Option<u32>,
        fps_override: Option<u32>,
        duration_override: Option<f32>,
    ) -> Result<RenderSettings> {
        let (preset_w, preset_h) = match self.preset.as_deref() {
            Some("16:9") => (Some(1920), Some(1080)),
            Some("9:16") => (Some(1080), Some(1920)),
            Some(other) => {
                return Err(anyhow!(
                    "Unknown scene preset '{}'; expected '16:9' or '9:16'",
                    other
                ));
            }
            None => (None, None),
        };

        let width = width_override.or(self.width).or(preset_w).unwrap_or(1280);
        let height = height_override.or(self.height).or(preset_h).unwrap_or(720);
        let fps = fps_override.or(self.fps).unwrap_or(30);
        let shots_total_duration = if self.shots.is_empty() {
            None
        } else {
            Some(self.shots.iter().map(|s| s.duration).sum::<f32>())
        };
        let duration = duration_override
            .or(shots_total_duration)
            .or(self.duration)
            .unwrap_or(3.0);

        if width == 0 || height == 0 {
            return Err(anyhow!("width and height must be greater than 0"));
        }
        if fps == 0 {
            return Err(anyhow!("fps must be greater than 0"));
        }
        if !duration.is_finite() || duration <= 0.0 {
            return Err(anyhow!("duration must be a positive finite number"));
        }

        let total_frames = (duration * fps as f32).round().max(1.0) as u32;
        let audio_path = self.audio.clone().map(PathBuf::from);

        Ok(RenderSettings {
            width,
            height,
            fps,
            duration,
            total_frames,
            audio_path,
        })
    }

    /// Resolves GIF render settings with optional width/height proportional scaling and capped default fps.
    pub fn resolve_gif_settings(
        &self,
        width_override: Option<u32>,
        height_override: Option<u32>,
        fps_override: Option<u32>,
        duration_override: Option<f32>,
    ) -> Result<RenderSettings> {
        let base = self.resolve_settings(None, None, None, duration_override)?;
        let target_fps = fps_override
            .unwrap_or_else(|| base.fps.min(15).max(1))
            .max(1);
        let (target_w, target_h) = match (width_override, height_override) {
            (Some(w), Some(h)) => (Some(w.max(2)), Some(h.max(2))),
            (Some(w), None) => {
                let scaled_h = ((base.height as f32
                    * (w as f32 / base.width.max(1) as f32))
                    .round() as u32)
                    .max(2);
                (Some(w.max(2)), Some(scaled_h))
            }
            (None, Some(h)) => {
                let scaled_w = ((base.width as f32
                    * (h as f32 / base.height.max(1) as f32))
                    .round() as u32)
                    .max(2);
                (Some(scaled_w), Some(h.max(2)))
            }
            (None, None) => (None, None),
        };
        self.resolve_settings(target_w, target_h, Some(target_fps), duration_override)
    }

    pub fn resolved_toon(&self) -> ToonConfig {
        let mut cfg = self.toon.clone().unwrap_or_default();
        cfg.bands = cfg.bands.clamp(2, 4);
        cfg.rim_strength = cfg.rim_strength.max(0.0);
        cfg.specular_threshold = cfg.specular_threshold.clamp(0.0, 1.0);
        cfg
    }

    pub fn resolved_outline(&self) -> (bool, f32, [f32; 3]) {
        let default_enabled = self.shading == ShadingMode::Toon;
        match &self.outline {
            Some(o) => (
                o.enabled.unwrap_or(default_enabled),
                o.width.max(0.0),
                o.color,
            ),
            None => (
                default_enabled,
                default_outline_width(),
                default_outline_color(),
            ),
        }
    }

    pub fn resolve_shots(&self) -> Vec<ResolvedShot> {
        if self.shots.is_empty() {
            let mut single = self.clone();
            single.shots.clear();
            return vec![ResolvedShot {
                duration: self.duration.unwrap_or(3.0),
                transition: TransitionKind::Cut,
                transition_duration: 0.0,
                shot_overlays: self.overlays.clone(),
                scene: single,
            }];
        }

        self.shots
            .iter()
            .map(|shot| {
                let mut s = self.clone();
                s.shots.clear();
                s.overlays.clear();
                s.duration = Some(shot.duration);
                if let Some(env) = shot.environment {
                    s.environment = env;
                }
                if let Some(sh) = shot.shading {
                    s.shading = sh;
                }
                if let Some(proj) = shot.projection {
                    s.projection = proj;
                }
                if let Some(oh) = shot.ortho_height {
                    s.ortho_height = Some(oh);
                }
                if let Some(step) = shot.step_fps {
                    s.step_fps = Some(step);
                }
                if let Some(bt) = shot.bloom_threshold {
                    s.bloom_threshold = Some(bt);
                }
                if let Some(bi) = shot.bloom_intensity {
                    s.bloom_intensity = Some(bi);
                }
                if let Some(v) = shot.vignette {
                    s.vignette = Some(v);
                }
                if let Some(fd) = shot.fog_density {
                    s.fog_density = Some(fd);
                }
                if let Some(bg) = shot.background_color {
                    s.background_color = Some(bg);
                }
                if let Some(t) = &shot.toon {
                    s.toon = Some(t.clone());
                }
                if let Some(o) = &shot.outline {
                    s.outline = Some(o.clone());
                }
                if let Some(vfx) = &shot.vfx {
                    s.vfx = Some(vfx.clone());
                }
                if let Some(cutaway) = &shot.cutaway {
                    s.cutaway = Some(cutaway.clone());
                }
                if let Some(objs) = &shot.objects {
                    s.objects = objs.clone();
                }
                if let Some(particles) = &shot.particles {
                    s.particles = particles.clone();
                }
                if let Some(cam) = &shot.camera {
                    let existing_cam = s.camera.get_or_insert_with(CameraSettings::default);
                    if let Some(p) = cam.projection {
                        existing_cam.projection = Some(p);
                    }
                    if let Some(oh) = cam.ortho_height {
                        existing_cam.ortho_height = Some(oh);
                    }
                    if !cam.keyframes.is_empty() {
                        s.camera_keyframes = cam.keyframes.clone();
                    } else if cam.position.is_some() || cam.target.is_some() {
                        s.camera_keyframes = vec![CameraKeyframe {
                            time: 0.0,
                            position: cam.position.unwrap_or([2.0, 1.5, 2.5]),
                            target: cam.target.unwrap_or([0.0, 0.0, 0.0]),
                            fov_deg: cam.fov_deg.unwrap_or(45.0),
                            ortho_height: cam.ortho_height,
                            easing: None,
                        }];
                    }
                }
                if let Some(kfs) = &shot.camera_keyframes {
                    s.camera_keyframes = kfs.clone();
                }
                sort_scene_timelines(&mut s);

                ResolvedShot {
                    duration: shot.duration,
                    transition: shot.transition,
                    transition_duration: shot.transition_duration.max(0.0),
                    shot_overlays: shot.overlays.clone().unwrap_or_default(),
                    scene: s,
                }
            })
            .collect()
    }

    fn validate_single_scene(
        &self,
        model_paths: &mut Vec<String>,
        texture_paths: &mut Vec<String>,
        overlays: &[OverlayConfig],
    ) -> Result<()> {
        let base_ortho = self.resolved_base_ortho_height();
        if !base_ortho.is_finite() || base_ortho <= 0.0 {
            return Err(anyhow!("ortho_height must be a positive finite number"));
        }
        for (kf_idx, kf) in self.camera_keyframes.iter().enumerate() {
            if let Some(oh) = kf.ortho_height {
                if !oh.is_finite() || oh <= 0.0 {
                    return Err(anyhow!(
                        "camera_keyframes[{kf_idx}].ortho_height must be a positive finite number"
                    ));
                }
            }
        }

        if let Some(step) = self.step_fps {
            if !step.is_finite() || step <= 0.0 {
                return Err(anyhow!("step_fps must be a positive finite number"));
            }
        }

        if let Some(vfx) = &self.vfx {
            if let Some(sl) = &vfx.speed_lines {
                if !sl.density.is_finite() || sl.density <= 0.0 {
                    return Err(anyhow!("vfx.speed_lines.density must be a positive finite number"));
                }
                if let Some(intensity) = sl.intensity {
                    if !intensity.is_finite() || intensity < 0.0 {
                        return Err(anyhow!("vfx.speed_lines.intensity must be a non-negative finite number"));
                    }
                }
            }
            for (idx, imp) in vfx.impact_frames.iter().enumerate() {
                if !imp.duration.is_finite() || imp.duration <= 0.0 {
                    return Err(anyhow!("vfx.impact_frames[{idx}].duration must be a positive finite number"));
                }
            }
            for (idx, sh) in vfx.camera_shake.iter().enumerate() {
                if !sh.duration.is_finite() || sh.duration <= 0.0 {
                    return Err(anyhow!("vfx.camera_shake[{idx}].duration must be a positive finite number"));
                }
                if !sh.amplitude.is_finite() || sh.amplitude < 0.0 {
                    return Err(anyhow!("vfx.camera_shake[{idx}].amplitude must be a non-negative finite number"));
                }
            }
        }

        if let Some(toon) = &self.toon {
            if !toon.rim_strength.is_finite() || toon.rim_strength < 0.0 {
                return Err(anyhow!("toon.rim_strength must be a non-negative finite number"));
            }
            if !toon.specular_threshold.is_finite()
                || !(0.0..=1.0).contains(&toon.specular_threshold)
            {
                return Err(anyhow!("toon.specular_threshold must be a finite number in [0.0, 1.0]"));
            }
        }

        if let Some(outline) = &self.outline {
            if !outline.width.is_finite() || outline.width < 0.0 {
                return Err(anyhow!("outline.width must be a non-negative finite number"));
            }
        }

        if let Some(cutaway) = &self.cutaway {
            if Vec3::from(cutaway.normal).length_squared() <= 1e-8 {
                return Err(anyhow!("cutaway.normal must be a non-zero vector"));
            }
            if !cutaway.rim_width.is_finite() || cutaway.rim_width < 0.0 {
                return Err(anyhow!("cutaway.rim_width must be a non-negative finite number"));
            }
        }

        for (ov_idx, ov) in overlays.iter().enumerate() {
            if !ov.scale.is_finite() || ov.scale <= 0.0 {
                return Err(anyhow!("overlays[{ov_idx}].scale must be a positive finite number"));
            }
            if !ov.start.is_finite() {
                return Err(anyhow!("overlays[{ov_idx}].start must be a finite number"));
            }
            if let Some(end) = ov.end {
                if !end.is_finite() || end < ov.start {
                    return Err(anyhow!("overlays[{ov_idx}].end must be >= start"));
                }
            }
        }

        for (p_idx, p) in self.particles.iter().enumerate() {
            if p.spread.iter().any(|v| !v.is_finite() || *v < 0.0) {
                return Err(anyhow!(
                    "particles[{p_idx}].spread components must be non-negative finite numbers"
                ));
            }
            if let Some(sz) = p.size {
                if !sz.is_finite() || sz <= 0.0 {
                    return Err(anyhow!(
                        "particles[{p_idx}].size must be a positive finite number"
                    ));
                }
            }
            if !p.speed.is_finite() || p.speed < 0.0 {
                return Err(anyhow!(
                    "particles[{p_idx}].speed must be a non-negative finite number"
                ));
            }
            if !p.start.is_finite() {
                return Err(anyhow!("particles[{p_idx}].start must be finite"));
            }
            if let Some(end) = p.end {
                if !end.is_finite() || end < p.start {
                    return Err(anyhow!("particles[{p_idx}].end must be >= start"));
                }
            }
            if let Some(step) = p.step_fps {
                if !step.is_finite() || step <= 0.0 {
                    return Err(anyhow!(
                        "particles[{p_idx}].step_fps must be a positive finite number"
                    ));
                }
            }
        }

        for (obj_idx, obj) in self.objects.iter().enumerate() {
            if let Some(step) = obj.step_fps {
                if !step.is_finite() || step <= 0.0 {
                    return Err(anyhow!(
                        "Object {obj_idx} ('{}') step_fps must be a positive finite number",
                        obj.kind.as_str()
                    ));
                }
            }
            if matches!(obj.kind, ObjectKind::Glb | ObjectKind::Forma | ObjectKind::Sculta) {
                let path_str = obj.path.as_deref().ok_or_else(|| {
                    anyhow!(
                        "Object {obj_idx} has kind '{}' but no 'path'",
                        obj.kind.as_str()
                    )
                })?;
                let model_path = Path::new(path_str);
                if !model_path.exists() {
                    return Err(anyhow!(
                        "Object {obj_idx} ('{}') references missing model file: {}",
                        obj.kind.as_str(),
                        model_path.display()
                    ));
                }
                if !model_paths.iter().any(|p| p == path_str) {
                    model_paths.push(path_str.to_string());
                }
            }

            if obj.kind == ObjectKind::Sprite {
                if obj.texture.is_none() {
                    return Err(anyhow!("Object {obj_idx} has kind 'sprite' but no 'texture'"));
                }
                if let Some([w, h]) = obj.size {
                    if !w.is_finite() || w <= 0.0 || !h.is_finite() || h <= 0.0 {
                        return Err(anyhow!(
                            "Object {obj_idx} ('sprite') 'size' dimensions must be positive finite numbers"
                        ));
                    }
                }
                if let Some(ss) = &obj.spritesheet {
                    if ss.cols == 0 || ss.rows == 0 {
                        return Err(anyhow!(
                            "Object {obj_idx} ('sprite') spritesheet cols and rows must be >= 1"
                        ));
                    }
                    if !ss.fps.is_finite() || ss.fps < 0.0 {
                        return Err(anyhow!(
                            "Object {obj_idx} ('sprite') spritesheet fps must be a non-negative finite number"
                        ));
                    }
                    let total_cells = ss.cols.saturating_mul(ss.rows);
                    let start = ss.start_frame.unwrap_or(0);
                    let end = ss.end_frame.unwrap_or(total_cells - 1);
                    if start >= total_cells || end >= total_cells || end < start {
                        return Err(anyhow!(
                            "Object {obj_idx} ('sprite') spritesheet start_frame/end_frame out of range for {}x{} sheet",
                            ss.cols,
                            ss.rows
                        ));
                    }
                }
            } else if obj.spritesheet.is_some() {
                return Err(anyhow!(
                    "Object {obj_idx} ('{}') has 'spritesheet', which is only valid for kind 'sprite'",
                    obj.kind.as_str()
                ));
            }

            if let Some(tex_path_str) = &obj.texture {
                let tex_path = Path::new(tex_path_str);
                if !tex_path.exists() {
                    return Err(anyhow!(
                        "Object {obj_idx} ('{}') references missing texture file: {}",
                        obj.kind.as_str(),
                        tex_path.display()
                    ));
                }
                if !texture_paths.iter().any(|p| p == tex_path_str) {
                    texture_paths.push(tex_path_str.to_string());
                }
            }
        }
        Ok(())
    }

    pub fn validate(&self, scene_path: &Path) -> Result<SceneValidationSummary> {
        let settings = self.resolve_settings(None, None, None, None)?;
        let mut model_paths = Vec::new();
        let mut texture_paths = Vec::new();

        if self.shots.is_empty() {
            self.validate_single_scene(&mut model_paths, &mut texture_paths, &self.overlays)?;
        } else {
            for (shot_idx, shot) in self.shots.iter().enumerate() {
                if !shot.duration.is_finite() || shot.duration <= 0.0 {
                    return Err(anyhow!(
                        "shots[{shot_idx}].duration must be a positive finite number"
                    ));
                }
                if !shot.transition_duration.is_finite() || shot.transition_duration < 0.0 {
                    return Err(anyhow!(
                        "shots[{shot_idx}].transition_duration must be a non-negative finite number"
                    ));
                }
            }
            for ov in &self.overlays {
                if !ov.scale.is_finite() || ov.scale <= 0.0 {
                    return Err(anyhow!("overlays[].scale must be a positive finite number"));
                }
            }
            for resolved in self.resolve_shots() {
                resolved.scene.validate_single_scene(
                    &mut model_paths,
                    &mut texture_paths,
                    &resolved.shot_overlays,
                )?;
            }
        }

        if let Some(audio) = &settings.audio_path {
            if !audio.exists() {
                return Err(anyhow!("Audio file not found: {}", audio.display()));
            }
        }

        Ok(SceneValidationSummary {
            valid: true,
            scene_path: scene_path.display().to_string(),
            environment: self.environment,
            shading: self.shading,
            projection: self.resolved_projection(),
            width: settings.width,
            height: settings.height,
            fps: settings.fps,
            duration: settings.duration,
            total_frames: settings.total_frames,
            object_count: self.objects.len(),
            camera_keyframe_count: self.camera_keyframes.len(),
            shot_count: self.shots.len(),
            model_paths,
            texture_paths,
            audio_path: self.audio.clone(),
        })
    }
}

/// Resolves `(shot_index, local_time_sec)` for a sequence of shot durations at `time_sec`.
pub fn lookup_shot_at(durations: &[f32], time_sec: f32) -> Option<(usize, f32)> {
    if durations.is_empty() {
        return None;
    }
    let mut shot_idx = durations.len() - 1;
    let mut shot_start = 0.0f32;
    for (idx, &dur) in durations.iter().enumerate() {
        let end = shot_start + dur;
        if time_sec < end || idx + 1 == durations.len() {
            shot_idx = idx;
            break;
        }
        shot_start = end;
    }
    let local_t = (time_sec - shot_start).clamp(0.0, durations[shot_idx]);
    Some((shot_idx, local_t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_curves_endpoints_and_characteristics() {
        for curve in [
            EasingCurve::Linear,
            EasingCurve::EaseInOutCubic,
            EasingCurve::EaseOutBack,
            EasingCurve::EaseOutElastic,
            EasingCurve::EaseOutBounce,
        ] {
            assert!((curve.apply(0.0) - 0.0).abs() < 1e-4, "{curve:?} at 0");
            assert!((curve.apply(1.0) - 1.0).abs() < 1e-4, "{curve:?} at 1");
        }
        // ease_out_back overshoots above 1.0 before settling
        assert!(EasingCurve::EaseOutBack.apply(0.65) > 1.0);
        // ease_out_elastic overshoots above 1.0 then undershoots before settling at 1.0
        assert!(EasingCurve::EaseOutElastic.apply(0.15) > 1.0);
        assert!(EasingCurve::EaseOutElastic.apply(0.35) < 1.0);
        // ease_out_bounce stays bounded in [0, 1] and hits bounce peaks cleanly
        for step in 1..10 {
            let v = EasingCurve::EaseOutBounce.apply(step as f32 / 10.0);
            assert!((0.0..=1.0).contains(&v));
        }
        // step stays 0 until t == 1.0
        assert_eq!(EasingCurve::Step.apply(0.0), 0.0);
        assert_eq!(EasingCurve::Step.apply(0.99), 0.0);
        assert_eq!(EasingCurve::Step.apply(1.0), 1.0);
    }

    #[test]
    fn step_fps_quantization() {
        assert!((quantize_step_time(0.27, None) - 0.27).abs() < 1e-6);
        let q0 = quantize_step_time(0.05, Some(12.0));
        let q1 = quantize_step_time(0.09, Some(12.0));
        assert!((q0 - 0.0).abs() < 1e-6);
        assert!((q1 - (1.0 / 12.0)).abs() < 1e-5);
    }

    #[test]
    fn multishot_duration_and_lookup() {
        let json = r#"{
            "preset": "9:16",
            "fps": 30,
            "shots": [
                { "duration": 2.0, "transition": "wipe_left", "environment": "cartoon_pastel" },
                { "duration": 1.5, "transition": "flash_white", "environment": "anime_sunset" },
                { "duration": 2.5, "transition": "cut", "environment": "bright_studio" }
            ]
        }"#;
        let scene: SceneConfig = serde_json::from_str(json).expect("valid multi-shot json");
        let settings = scene.resolve_settings(None, None, None, None).unwrap();
        assert_eq!(settings.width, 1080);
        assert_eq!(settings.height, 1920);
        assert!((settings.duration - 6.0).abs() < 1e-5);
        assert_eq!(settings.total_frames, 180);

        let durations: Vec<f32> = scene.shots.iter().map(|s| s.duration).collect();
        let (idx0, t0) = lookup_shot_at(&durations, 0.5).unwrap();
        assert_eq!(idx0, 0);
        assert!((t0 - 0.5).abs() < 1e-5);

        let (idx1, t1) = lookup_shot_at(&durations, 2.25).unwrap();
        assert_eq!(idx1, 1);
        assert!((t1 - 0.25).abs() < 1e-5);

        let (idx2, t2) = lookup_shot_at(&durations, 5.9).unwrap();
        assert_eq!(idx2, 2);
        assert!((t2 - 2.4).abs() < 1e-5);
    }

    #[test]
    fn scene_json_parsing_particles_and_spritesheet() {
        let json = r#"{
            "shading": "toon",
            "environment": "anime_sunset",
            "particles": [
                { "preset": "sakura", "count": 25, "speed": 0.9, "seed": 7 }
            ],
            "objects": [
                {
                    "kind": "cube",
                    "scale": [1.2, 0.8, 1.0],
                    "keyframes": [
                        { "time": 0.0, "position": [0.0, 0.0, 0.0], "easing": "ease_out_back" }
                    ]
                }
            ]
        }"#;
        let scene: SceneConfig = serde_json::from_str(json).unwrap();
        assert_eq!(scene.shading, ShadingMode::Toon);
        assert_eq!(scene.environment, EnvironmentPreset::AnimeSunset);
        assert_eq!(scene.particles.len(), 1);
        assert_eq!(scene.particles[0].preset, ParticlePreset::Sakura);
        assert_eq!(scene.particles[0].count, 25);

        let ss = SpriteSheetConfig {
            cols: 4,
            rows: 2,
            fps: 8.0,
            loop_anim: true,
            start_frame: None,
            end_frame: None,
        };
        let uv = ss.sample_uv_rect(0.625, None); // frame 5 -> row 1, col 1
        assert!((uv[0] - 0.25).abs() < 1e-5);
        assert!((uv[1] - 0.5).abs() < 1e-5);
        assert!((uv[2] - 0.25).abs() < 1e-5);
        assert!((uv[3] - 0.5).abs() < 1e-5);
    }
}
