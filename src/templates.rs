use std::fs;
use std::path::Path;

use anyhow::{anyhow, Context, Result};

pub struct StarterTemplate {
    pub name: &'static str,
    pub description: &'static str,
    pub json: &'static str,
}

const TEMPLATE_ANIME_SHORT: &str = r#"{
  "preset": "9:16",
  "fps": 30,
  "environment": "anime_sunset",
  "shading": "toon",
  "toon": {
    "bands": 3,
    "shadow_tint": [0.22, 0.24, 0.42],
    "rim_strength": 0.80,
    "specular_threshold": 0.86,
    "halftone": false
  },
  "outline": {
    "enabled": true,
    "width": 0.024,
    "color": [0.06, 0.05, 0.09]
  },
  "shots": [
    {
      "duration": 2.0,
      "transition": "wipe_left",
      "transition_duration": 0.28,
      "environment": "anime_sunset",
      "objects": [
        {
          "kind": "cylinder",
          "position": [0.0, 0.55, 0.0],
          "scale": [0.72, 1.30, 0.72],
          "color": [0.95, 0.96, 1.0],
          "metallic": 0.1,
          "roughness": 0.35,
          "keyframes": [
            { "time": 0.0, "position": [0.0, 0.45, 0.0], "scale": [0.72, 1.30, 0.72] },
            { "time": 1.0, "position": [0.0, 0.65, 0.0], "scale": [0.70, 1.36, 0.70], "easing": "ease_out_back" },
            { "time": 2.0, "position": [0.0, 0.45, 0.0], "scale": [0.72, 1.30, 0.72] }
          ]
        },
        {
          "kind": "sphere",
          "position": [0.0, 1.32, 0.0],
          "scale": [0.84, 0.84, 0.84],
          "color": [0.98, 0.28, 0.36],
          "metallic": 0.1,
          "roughness": 0.25,
          "emissive": [0.35, 0.06, 0.10]
        },
        {
          "kind": "cube",
          "position": [1.15, 0.90, 0.0],
          "scale": [0.22, 0.22, 0.22],
          "color": [0.24, 0.88, 1.0],
          "emissive": [0.25, 1.4, 2.2],
          "spin_deg_per_sec": 120.0,
          "orbit": {
            "radius": 1.25,
            "speed_deg_per_sec": 135.0,
            "phase_deg": 20.0,
            "inclination_deg": 18.0,
            "center": [0.0, 0.90, 0.0]
          }
        }
      ],
      "particles": [
        { "preset": "sakura", "origin": [0.0, 0.95, 0.2], "spread": [4.2, 4.2, 2.2], "count": 40, "size": 0.11, "speed": 0.9, "seed": 7 },
        { "preset": "sparkles", "origin": [0.0, 0.95, 0.1], "spread": [2.2, 2.2, 1.4], "count": 20, "size": 0.14, "speed": 1.1, "seed": 19 }
      ],
      "overlays": [
        { "kind": "speech_bubble", "text": "Sakura Launch!", "start": 0.2, "end": 1.85, "position": [0.5, 0.20], "scale": 0.95, "pop_in": true }
      ],
      "camera_keyframes": [
        { "time": 0.0, "position": [0.0, 1.15, 5.2], "target": [0.0, 0.85, 0.0], "fov_deg": 42.0 },
        { "time": 2.0, "position": [0.65, 1.25, 4.85], "target": [0.0, 0.88, 0.0], "fov_deg": 40.0 }
      ]
    },
    {
      "duration": 2.0,
      "transition": "cut",
      "environment": "cartoon_pastel",
      "step_fps": 12.0,
      "objects": [
        {
          "kind": "cylinder",
          "position": [0.0, 0.60, 0.0],
          "scale": [0.80, 1.25, 0.80],
          "color": [0.96, 0.97, 1.0],
          "metallic": 0.1,
          "roughness": 0.30,
          "spin_deg_per_sec": 180.0,
          "keyframes": [
            { "time": 0.0, "position": [0.0, 0.0, 0.0], "scale": [1.18, 0.85, 1.18] },
            { "time": 0.45, "position": [0.0, 1.05, 0.0], "scale": [0.72, 1.48, 0.72], "easing": "ease_out_back" },
            { "time": 1.35, "position": [0.0, 0.78, 0.0], "scale": [0.84, 1.25, 0.84], "easing": "ease_out_bounce" },
            { "time": 2.0, "position": [0.0, 0.82, 0.0], "scale": [0.80, 1.25, 0.80] }
          ]
        },
        {
          "kind": "sphere",
          "position": [0.0, 1.55, 0.0],
          "scale": [0.55, 0.55, 0.55],
          "color": [1.0, 0.78, 0.20],
          "emissive": [1.2, 0.75, 0.15]
        }
      ],
      "particles": [
        { "preset": "smoke", "origin": [0.0, -0.1, 0.0], "spread": [1.4, 1.1, 1.0], "count": 24, "size": 0.34, "speed": 1.2, "start": 0.05, "end": 1.2, "seed": 31 },
        { "preset": "sparks", "origin": [0.0, 0.5, 0.0], "spread": [2.2, 2.2, 1.4], "count": 32, "size": 0.22, "speed": 1.5, "start": 0.15, "end": 1.1, "seed": 45 }
      ],
      "vfx": {
        "speed_lines": {
          "color": [1.0, 0.96, 0.88],
          "density": 48.0,
          "intensity_keyframes": [
            { "time": 0.0, "intensity": 0.85 },
            { "time": 0.7, "intensity": 0.55 },
            { "time": 2.0, "intensity": 0.20 }
          ]
        },
        "impact_frames": [
          { "time": 0.25, "duration": 0.07, "mode": "high_contrast" }
        ],
        "camera_shake": [
          { "time": 0.25, "duration": 0.45, "amplitude": 0.15 }
        ]
      },
      "overlays": [
        { "kind": "caption", "text": "TURBO BOOST!", "start": 0.25, "end": 1.85, "position": [0.5, 0.82], "scale": 1.15, "pop_in": true }
      ],
      "camera_keyframes": [
        { "time": 0.0, "position": [1.4, 1.25, 4.9], "target": [0.0, 0.85, 0.0], "fov_deg": 42.0 },
        { "time": 2.0, "position": [-1.2, 1.40, 4.6], "target": [0.0, 0.88, 0.0], "fov_deg": 39.0 }
      ]
    }
  ]
}
"#;

const TEMPLATE_CARTOON_25D: &str = r#"{
  "width": 1280,
  "height": 720,
  "fps": 30,
  "duration": 3.5,
  "environment": "cartoon_pastel",
  "shading": "toon",
  "projection": "orthographic",
  "ortho_height": 5.4,
  "toon": {
    "bands": 3,
    "shadow_tint": [0.24, 0.28, 0.48],
    "rim_strength": 0.70,
    "specular_threshold": 0.88,
    "halftone": false
  },
  "outline": {
    "enabled": true,
    "width": 0.024,
    "color": [0.06, 0.05, 0.09]
  },
  "objects": [
    {
      "kind": "cube",
      "position": [0.0, 0.45, 0.0],
      "scale": [1.35, 1.05, 1.0],
      "color": [0.96, 0.98, 1.0],
      "metallic": 0.05,
      "roughness": 0.45,
      "keyframes": [
        { "time": 0.0, "position": [0.0, 0.35, 0.0], "scale": [1.42, 0.96, 1.0] },
        { "time": 1.1, "position": [0.0, 0.62, 0.0], "scale": [1.32, 1.10, 1.0], "easing": "ease_out_back" },
        { "time": 2.4, "position": [0.0, 0.35, 0.0], "scale": [1.38, 1.02, 1.0], "easing": "ease_out_bounce" },
        { "time": 3.5, "position": [0.0, 0.35, 0.0], "scale": [1.42, 0.96, 1.0] }
      ]
    },
    {
      "kind": "cube",
      "position": [0.0, 0.45, 0.52],
      "scale": [0.95, 0.62, 0.14],
      "color": [0.14, 0.17, 0.28],
      "metallic": 0.1,
      "roughness": 0.3
    },
    {
      "kind": "sphere",
      "position": [0.0, 1.38, 0.0],
      "scale": [0.26, 0.26, 0.26],
      "color": [1.0, 0.35, 0.28],
      "emissive": [0.8, 0.18, 0.12]
    },
    {
      "kind": "cylinder",
      "position": [0.0, -0.50, 0.0],
      "scale": [0.82, 0.70, 0.82],
      "color": [0.25, 0.82, 0.98],
      "metallic": 0.1,
      "roughness": 0.35
    },
    {
      "kind": "cube",
      "position": [1.9, 0.2, 0.3],
      "scale": [0.28, 0.28, 0.28],
      "color": [1.0, 0.78, 0.18],
      "spin_deg_per_sec": 95.0,
      "orbit": {
        "radius": 2.1,
        "speed_deg_per_sec": 65.0,
        "phase_deg": 0.0,
        "inclination_deg": 12.0,
        "center": [0.0, 0.2, 0.0]
      }
    }
  ],
  "particles": [
    { "preset": "sparkles", "origin": [0.0, 0.5, 0.6], "spread": [4.0, 2.8, 1.5], "count": 26, "size": 0.15, "speed": 1.1, "seed": 12 },
    { "preset": "confetti", "origin": [0.0, 0.8, -0.4], "spread": [6.5, 3.8, 1.8], "count": 32, "size": 0.12, "speed": 0.85, "seed": 28 }
  ],
  "overlays": [
    { "kind": "speech_bubble", "text": "Hello 2.5D!", "start": 0.2, "end": 3.3, "position": [0.30, 0.22], "scale": 1.0, "pop_in": true }
  ],
  "camera_keyframes": [
    { "time": 0.0, "position": [-0.8, 0.55, 8.0], "target": [0.0, 0.30, 0.0], "ortho_height": 5.8 },
    { "time": 1.8, "position": [0.6, 0.60, 8.0], "target": [0.0, 0.32, 0.0], "ortho_height": 5.1 },
    { "time": 3.5, "position": [-0.8, 0.55, 8.0], "target": [0.0, 0.30, 0.0], "ortho_height": 5.8 }
  ]
}
"#;

const TEMPLATE_ACTION_LOOP: &str = r#"{
  "width": 1280,
  "height": 720,
  "fps": 30,
  "duration": 3.0,
  "environment": "anime_sunset",
  "shading": "toon",
  "step_fps": 12.0,
  "toon": {
    "bands": 3,
    "shadow_tint": [0.22, 0.24, 0.42],
    "rim_strength": 0.85,
    "specular_threshold": 0.82,
    "halftone": true
  },
  "outline": {
    "enabled": true,
    "width": 0.025,
    "color": [0.06, 0.05, 0.09]
  },
  "objects": [
    {
      "kind": "cube",
      "position": [0.0, 0.6, 0.0],
      "scale": [0.95, 0.95, 0.95],
      "color": [0.98, 0.28, 0.24],
      "metallic": 0.15,
      "roughness": 0.3,
      "keyframes": [
        { "time": 0.0, "position": [0.0, 1.4, 0.0], "rotation_deg": [0.0, 0.0, 0.0], "scale": [0.75, 1.38, 0.75] },
        { "time": 0.45, "position": [0.0, 0.0, 0.0], "rotation_deg": [0.0, 45.0, 0.0], "scale": [1.45, 0.62, 1.45], "easing": "ease_out_bounce" },
        { "time": 1.30, "position": [0.0, 0.72, 0.0], "rotation_deg": [12.0, 180.0, -8.0], "scale": [1.0, 1.0, 1.0], "easing": "ease_out_back" },
        { "time": 3.0, "position": [0.0, 1.4, 0.0], "rotation_deg": [0.0, 360.0, 0.0], "scale": [0.75, 1.38, 0.75] }
      ]
    },
    {
      "kind": "sphere",
      "position": [0.0, 0.6, 0.0],
      "scale": [0.42, 0.42, 0.42],
      "color": [0.22, 0.92, 1.0],
      "emissive": [0.35, 1.8, 3.0],
      "orbit": {
        "radius": 1.65,
        "speed_deg_per_sec": 240.0,
        "phase_deg": 0.0,
        "inclination_deg": 24.0,
        "center": [0.0, 0.65, 0.0]
      }
    }
  ],
  "particles": [
    { "preset": "smoke", "origin": [0.0, -0.35, 0.0], "spread": [1.6, 0.85, 1.2], "count": 28, "size": 0.36, "speed": 1.2, "start": 0.40, "end": 1.75, "seed": 5 },
    { "preset": "sparks", "origin": [0.0, 0.0, 0.0], "spread": [2.6, 2.0, 1.6], "count": 36, "size": 0.24, "speed": 1.6, "start": 0.40, "end": 1.45, "seed": 17 }
  ],
  "vfx": {
    "speed_lines": {
      "color": [1.0, 0.96, 0.88],
      "density": 52.0,
      "intensity_keyframes": [
        { "time": 0.0, "intensity": 0.35 },
        { "time": 0.45, "intensity": 0.95 },
        { "time": 1.6, "intensity": 0.25 },
        { "time": 3.0, "intensity": 0.35 }
      ]
    },
    "impact_frames": [
      { "time": 0.44, "duration": 0.07, "mode": "high_contrast" },
      { "time": 0.51, "duration": 0.04, "mode": "flash" }
    ],
    "camera_shake": [
      { "time": 0.44, "duration": 0.45, "amplitude": 0.16 }
    ]
  },
  "overlays": [
    { "kind": "caption", "text": "IMPACT!", "start": 0.45, "end": 1.9, "position": [0.5, 0.82], "scale": 1.15, "pop_in": true }
  ],
  "camera_keyframes": [
    { "time": 0.0, "position": [2.9, 1.35, 3.9], "target": [0.0, 0.55, 0.0], "fov_deg": 42.0 },
    { "time": 1.5, "position": [3.2, 1.15, 3.6], "target": [0.0, 0.55, 0.0], "fov_deg": 39.0 },
    { "time": 3.0, "position": [2.9, 1.35, 3.9], "target": [0.0, 0.55, 0.0], "fov_deg": 42.0 }
  ]
}
"#;

const TEMPLATE_CUTAWAY: &str = r#"{
  "width": 1280,
  "height": 720,
  "fps": 30,
  "duration": 3.5,
  "environment": "bright_studio",
  "shading": "pbr",
  "cutaway": {
    "normal": [1.0, 0.0, 0.25],
    "rim_width": 0.035,
    "rim_color": [1.0, 0.38, 0.08],
    "offset_keyframes": [
      { "time": 0.0, "offset": 1.25 },
      { "time": 1.75, "offset": 0.02 },
      { "time": 3.5, "offset": 0.65 }
    ]
  },
  "objects": [
    {
      "kind": "plane",
      "cutaway": false,
      "position": [0.0, -1.0, 0.0],
      "scale": [30.0, 1.0, 30.0],
      "color": [0.84, 0.86, 0.90],
      "metallic": 0.05,
      "roughness": 0.80
    },
    {
      "kind": "cylinder",
      "position": [0.0, 0.15, 0.0],
      "scale": [2.1, 1.85, 2.1],
      "color": [0.22, 0.26, 0.34],
      "metallic": 0.78,
      "roughness": 0.28
    },
    {
      "kind": "cylinder",
      "position": [0.0, 0.15, 0.0],
      "scale": [1.35, 1.45, 1.35],
      "color": [0.92, 0.64, 0.20],
      "metallic": 0.92,
      "roughness": 0.18,
      "spin_deg_per_sec": 90.0
    },
    {
      "kind": "sphere",
      "position": [0.0, 0.15, 0.0],
      "scale": [0.68, 0.68, 0.68],
      "color": [0.20, 0.86, 1.0],
      "metallic": 0.15,
      "roughness": 0.20,
      "emissive": [0.25, 1.4, 2.2]
    }
  ],
  "camera_keyframes": [
    { "time": 0.0, "position": [3.3, 1.85, 3.6], "target": [0.0, 0.10, 0.0], "fov_deg": 42.0 },
    { "time": 3.5, "position": [2.2, 1.65, 4.1], "target": [0.0, 0.10, 0.0], "fov_deg": 40.0 }
  ]
}
"#;

pub const STARTER_TEMPLATES: &[StarterTemplate] = &[
    StarterTemplate {
        name: "anime-short",
        description: "2-shot 9:16 anime short with toon shading, sakura/sparkles, wipe transition, and speed lines",
        json: TEMPLATE_ANIME_SHORT,
    },
    StarterTemplate {
        name: "cartoon-25d",
        description: "Orthographic pastel 2.5D cartoon character with ink outlines, confetti, and speech bubble",
        json: TEMPLATE_CARTOON_25D,
    },
    StarterTemplate {
        name: "action-loop",
        description: "Seamless 3s 12fps anime action loop with squash-and-stretch, smoke/sparks, and impact flash",
        json: TEMPLATE_ACTION_LOOP,
    },
    StarterTemplate {
        name: "cutaway",
        description: "Bright studio mechanical cross-section with animated cutaway slicing through concentric cores",
        json: TEMPLATE_CUTAWAY,
    },
];

pub fn write_starter_template(name: &str, out_path: &Path) -> Result<()> {
    let tpl = STARTER_TEMPLATES
        .iter()
        .find(|t| t.name == name)
        .ok_or_else(|| {
            let names: Vec<&str> = STARTER_TEMPLATES.iter().map(|t| t.name).collect();
            anyhow!(
                "Unknown template '{}'. Available templates: {}",
                name,
                names.join(", ")
            )
        })?;

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create directory {}", parent.display())
            })?;
        }
    }

    fs::write(out_path, tpl.json)
        .with_context(|| format!("Failed to write starter scene to {}", out_path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::SceneConfig;

    #[test]
    fn starter_templates_are_self_contained_and_valid() {
        for tpl in STARTER_TEMPLATES {
            let scene: SceneConfig = serde_json::from_str(tpl.json)
                .unwrap_or_else(|e| panic!("Template '{}' failed to parse: {e}", tpl.name));
            let summary = scene
                .validate(Path::new(&format!("{}.json", tpl.name)))
                .unwrap_or_else(|e| panic!("Template '{}' failed validation: {e}", tpl.name));
            assert!(summary.valid);
            assert!(
                summary.model_paths.is_empty(),
                "Template '{}' should not depend on external model files",
                tpl.name
            );
            assert!(
                summary.texture_paths.is_empty(),
                "Template '{}' should not depend on external texture files",
                tpl.name
            );
            assert!(summary.audio_path.is_none());
        }
    }
}
