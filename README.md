# rust-3d-video

A lightweight, headless 3D video rendering engine in Rust powered by `wgpu` and WGSL. Renders offscreen frames without a windowing system and pipes raw RGBA pixels directly to `ffmpeg` to produce MP4 videos. Includes a zero-dependency stdio MCP server (`--mcp`) for AI agent integration.

| Living Anime (`spritesheet` + `particles`) | 9:16 Multi-Shot Short (`shots` + `overlays`) | Anime Action VFX (`step_fps` + `vfx`) |
| :---: | :---: | :---: |
| ![Living Anime Preview](docs/preview_particles.png) | ![9:16 Multi-Shot Short Preview](docs/preview_short.png) | ![Anime Action Preview](docs/preview_action.png) |

| 2.5D Hybrid Parallax (`cartoon_pastel`) | Anime / Toon (`anime_sunset`) | Bright Studio Cutaway (`bright_studio`) |
| :---: | :---: | :---: |
| ![2.5D Hybrid Preview](docs/preview_25d.png) | ![Anime Toon Preview](docs/preview_anime.png) | ![Cutaway Studio Preview](docs/preview_cutaway.png) |

> Plus PBR Dark Studio (`dark_studio`): ![Dark Studio PBR Preview](docs/preview_final.png)

## Features

- **Headless `wgpu` Rendering**: Offscreen `Rgba8UnormSrgb` color + `Depth32Float` depth targets with automatic software adapter fallback when no hardware GPU is available.
- **2D Sprite-Sheet Flipbooks (`spritesheet`)**: Optional grid flipbook animation (`cols`, `rows`, `fps`, `loop`, `start_frame?`, `end_frame?`) on `"kind": "sprite"` objects, respecting `step_fps` for frame-by-frame 2D character/FX animation in 2D or 2.5D/3D space.
- **Deterministic Stylized Particle Emitters (`particles`)**: Time-based `f(seed, t)` billboard SDF particle emitters (global or per-shot) supporting `"sakura"`, `"sparkles"`, `"smoke"` (with crisp dark ink outlines), `"sparks"`, and `"confetti"` with `origin`, `spread`, `count`, `size`, `speed`, `start`/`end`, `color`, and `seed`.
- **Multi-Shot Timelines & Transitions (`shots`)**: Optional `"shots"` array with per-shot `duration`, `transition` (`"cut"`, `"fade_black"`, `"flash_white"`, `"wipe_left"`), `transition_duration`, and per-shot overrides for `environment`, `shading`, `camera`, `vfx`, `cutaway`, `objects`, and `overlays`.
- **Zero-Dependency 2D Speech Bubbles & Kinetic Captions (`overlays`)**: Pure-Rust SDF bold comic glyph renderer (`src/overlay.rs`) supporting `"caption"` and `"speech_bubble"` overlays with thick ink outlines, drop shadows, and `ease_out_back` pop-in animation — works identically in PNG previews and MP4/GIF renders with no system font dependencies.
- **Cartoon Easing, Squash-and-Stretch & "Animate on Twos"**: Per-keyframe `"easing"` (`linear`, `ease_in_out_cubic`, `ease_out_back`, `ease_out_elastic`, `ease_out_bounce`, `step`), non-uniform 3-axis `scale: [sx, sy, sz]` on 3D meshes and 2D sprites, and optional `"step_fps"` (e.g. `12.0`) on objects or globally so objects animate on twos while the camera stays smooth at full fps.
- **Anime Action VFX (`vfx`)**: Procedural radial `"speed_lines"` around screen edges (keeping the center clear), 1-3 frame `"impact_frames"` (`flash`, `high_contrast`, `invert`), and deterministic decaying `"camera_shake"`.
- **2D Orthographic Camera & Transparent 2D Sprites**: Optional `"projection": "orthographic"` with keyframeable `"ortho_height"` for 2D/2.5D parallax scenes, plus `"kind": "sprite"` RGBA PNG cutout cards (`size`, `billboard`, `unlit`) sorted back-to-front with alpha blending.
- **PBR & Toon / Anime Cel-Shading**: WGSL physically based shading (`"shading": "pbr"`, default) or stylized cel-shading (`"shading": "toon"`) with stepped diffuse bands (`2..=4`), colored anime `shadow_tint`, sharp stepped `rim_strength`, crisp `specular_threshold`, optional comic-book `halftone` dots, and a cutaway-aware inverted-hull 3D ink `outline` pass.
- **UV Image Textures & Post-Processing**: `TEXCOORD_0` UV mapping, glTF/GLB `base_color_texture` loading, per-object `"texture"` PNG overrides, and post-processing (`shaders/post.wgsl`) with configurable bloom, vignette, FXAA, and fog.
- **Environment Skybox Presets**: Optional `"environment"` preset in `scene.json`: `"dark_studio"` (default), `"bright_studio"` (gradient studio backdrop with bright 3-point lighting), `"blueprint"` (technical dark-blue backdrop with subtle grid), `"anime_sunset"` (Makoto-Shinkai-inspired deep indigo to coral-orange and golden horizon glow with warm key and cool violet fill), and `"cartoon_pastel"` (vibrant sky-cyan to warm cream explainer sky with bright clean shadows).
- **Animated Cutaway Clipping Planes**: Optional `"cutaway"` plane in `scene.json` with `normal`, static `offset` or cubic ease-in-out `offset_keyframes`, configurable highlight `rim_width` and `rim_color`, and matching shadow-pass clipping so light enters the cut-open interior.
- **Declarative `scene.json` Timelines**:
  - Built-in primitives (`cube`, `plane`, `sphere`, `cylinder`, `sprite`), `.glb` models, and `.sculta` / `.forma` procedural models (`"kind": "sculta"` or `"kind": "forma"`).
  - Camera and object keyframes with cubic ease-in-out interpolation, continuous spin, and orbital motion.
  - Aspect presets (`"16:9"` for 1920x1080, `"9:16"` for 1080x1920) and optional audio track muxing.
- **Sculta & Forma CLI Integration**: External CLI invocation (`eval --strict --scene --out <cache>.glb`) cached under `target/forma_cache/`. Auto-detects the binary in order: `SCULTA_BIN`, `FORMA_BIN`, `sculta` on `PATH`, `forma` on `PATH`, `~/.cargo/bin/sculta`, `~/.cargo/bin/forma`.
- **Direct `ffmpeg` Streaming**: Pipes raw RGBA frames to `ffmpeg` (`libx264`, `yuv420p`, `+faststart`, optional AAC audio) with no intermediate image sequences on disk.
- **Zero-Dependency Stdio MCP Server (`--mcp`)**: Exposes `validate_scene`, `render_preview`, `render_video`, and `render_gif` over newline-delimited JSON-RPC 2.0.
- **Fast Frame Previews**: `--preview-frame <N>` renders a single frame to PNG for rapid iteration.

## Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (2021 edition)
- `ffmpeg` on `PATH` (for MP4 encoding)
- Optional: `sculta` or `forma` CLI (for compiling `.sculta` / `.forma` models into cached `.glb` files under `target/forma_cache/`)

## Quick Start

```bash
# Check compilation
cargo check

# Render a single preview frame to PNG
cargo run --release -- --scene scenes/final_showcase.json --preview-frame 45 --out preview.png

# Render the full MP4 video
cargo run --release -- --scene scenes/final_showcase.json --out final_showcase.mp4
```

### Example Scenes

- `scenes/anime_living_showcase.json` — Living anime scene combining a 4-frame animated 2D mascot sprite sheet (`assets/sprites/chibi_bot_sheet.png`), drifting `"sakura"` petals, `"sparkles"`, a pop-in `"speech_bubble"`, and cel-shaded `models/mecha_core.forma`
- `scenes/cartoon_short_demo.json` — 3-shot `9:16` cartoon Short (`cartoon_pastel` 2.5D + speech bubble -> `wipe_left` -> `anime_sunset` action + caption -> `flash_white` -> `bright_studio` cutaway + caption)
- `scenes/anime_action_showcase.json` — Anime action showcase with `"step_fps": 12.0`, squash-and-stretch (`ease_out_bounce` / `ease_out_back`), radial `speed_lines`, `impact_frames`, and `camera_shake`
- `scenes/hybrid_25d_showcase.json` — 2.5D orthographic parallax combining multiplane RGBA sprites (`assets/sprites/*.png`) with cel-shaded 3D `models/mecha_core.forma` in `"cartoon_pastel"`
- `scenes/anime_showcase.json` — Anime / toon cel-shaded `models/mecha_core.forma` in `"anime_sunset"` with 3D ink outlines
- `scenes/cutaway_studio.json` — Bright studio gradient + animated cutaway slicing through `models/turbine_hub.forma`
- `scenes/final_showcase.json` — Cyber core showcase with bloom and keyframed camera
- `scenes/solar_system.json` — Multi-planet orbital simulation
- `scenes/forma_showcase.json` — Procedural `.forma` turbine hub showcase
- `scenes/studio_demo.json` — Studio lighting demo

### v0.8.0 `scene.json` Features (`spritesheet`, `particles`)

```json
{
  "objects": [
    {
      "kind": "sprite",
      "texture": "assets/sprites/chibi_bot_sheet.png",
      "size": [1.38, 1.38],
      "billboard": true,
      "spritesheet": { "cols": 4, "rows": 1, "fps": 6.0, "loop": true }
    }
  ],
  "particles": [
    {
      "preset": "sakura",
      "origin": [0.0, 1.05, 0.35],
      "spread": [6.2, 3.6, 3.0],
      "count": 48,
      "size": 0.11,
      "speed": 0.85,
      "seed": 7
    },
    {
      "preset": "sparkles",
      "origin": [0.68, 0.92, -0.05],
      "spread": [2.25, 1.75, 1.4],
      "count": 28,
      "size": 0.22,
      "seed": 42
    }
  ]
}
```

- `spritesheet` (on `"kind": "sprite"`): `{ "cols": u32, "rows": u32, "fps": f32, "loop": bool, "start_frame"?: u32, "end_frame"?: u32 }`. Computes deterministic UV frame offsets (respecting `step_fps`) so 2D sprite sheets animate frame-by-frame in 2D/2.5D/3D scenes.
- `particles` (global or per-shot): Deterministic `f(seed, t)` procedural SDF billboard quads supporting `"sakura"`, `"sparkles"`, `"smoke"` (cartoon puffs with dark ink outlines), `"sparks"`, and `"confetti"`, with configurable `origin`, `spread`, `count` (default `40`), `size`, `speed`, `start`/`end`, `color`, and `seed`.

### v0.7.0 `scene.json` Features (`shots`, `overlays`, `render_gif`)

```json
{
  "preset": "9:16",
  "shots": [
    {
      "duration": 2.0,
      "transition": "wipe_left",
      "transition_duration": 0.30,
      "environment": "cartoon_pastel",
      "shading": "toon",
      "overlays": [
        {
          "kind": "speech_bubble",
          "text": "Ready to launch!",
          "start": 0.15,
          "end": 1.95,
          "position": [0.42, 0.25],
          "scale": 0.95,
          "pop_in": true
        }
      ]
    }
  ]
}
```

- `shots`: Optional array of shots rendered into one continuous video. Each shot takes `duration`, `transition` (`"cut"` default, `"fade_black"`, `"flash_white"`, `"wipe_left"`), `transition_duration` (default `0.25`), and optional overrides for `environment`, `shading`, `camera`, `camera_keyframes`, `vfx`, `cutaway`, `objects`, and `overlays`.
- `overlays` (global or per-shot): `"kind": "caption"` or `"speech_bubble"`, `text`, `start`, `end`, `position` (`[x, y]` in `0.0..1.0`), `scale` (default `1.0`), optional `color` / `bg_color` / `outline_color`, and `pop_in` (default `true`, `ease_out_back`).

### v0.6.0 `scene.json` Features (`easing`, `step_fps`, `vfx`)

```json
{
  "environment": "anime_sunset",
  "shading": "toon",
  "step_fps": 12.0,
  "vfx": {
    "speed_lines": {
      "color": [1.0, 0.96, 0.86],
      "density": 54.0,
      "intensity_keyframes": [
        { "time": 0.0, "intensity": 0.15, "easing": "linear" },
        { "time": 1.6, "intensity": 0.95, "easing": "ease_out_back" }
      ]
    },
    "impact_frames": [
      { "time": 1.23, "duration": 0.07, "mode": "high_contrast" },
      { "time": 1.30, "duration": 0.05, "mode": "flash" }
    ],
    "camera_shake": [
      { "time": 1.23, "duration": 0.45, "amplitude": 0.16 }
    ]
  }
}
```

- `easing` (on `keyframes` and `camera_keyframes`): `"ease_in_out_cubic"` (default), `"linear"`, `"ease_out_back"`, `"ease_out_elastic"`, `"ease_out_bounce"`, or `"step"`. Non-uniform 3-axis `scale: [sx, sy, sz]` enables squash-and-stretch on both 3D meshes and 2D sprites.
- `step_fps`: Optional frame-rate quantization (e.g. `12.0` for "animate on twos") globally or per object; quantizes object transforms (`floor(t * step_fps) / step_fps`) while the camera runs smoothly at full `fps`.
- `vfx.speed_lines`: Procedural animated radial action lines around screen edges (`intensity` or `intensity_keyframes`, `color`, `density`).
- `vfx.impact_frames`: Timed hit-flash beats (`time`, `duration`, `mode`: `"flash"`, `"high_contrast"`, or `"invert"`).
- `vfx.camera_shake`: Deterministic decaying screen-plane impact shake (`time`, `duration`, `amplitude`).

### v0.5.0 `scene.json` Features (`projection: "orthographic"`, `kind: "sprite"`)

```json
{
  "environment": "cartoon_pastel",
  "shading": "toon",
  "projection": "orthographic",
  "ortho_height": 5.6,
  "objects": [
    {
      "kind": "sprite",
      "texture": "assets/sprites/mascot_bot.png",
      "size": [1.75, 1.75],
      "billboard": true,
      "unlit": true,
      "position": [-2.25, 0.65, 1.5]
    }
  ],
  "camera_keyframes": [
    { "time": 0.0, "position": [-1.85, 1.05, 10.0], "target": [-0.3, 0.88, 0.0], "ortho_height": 6.1 },
    { "time": 2.0, "position": [0.35, 0.98, 10.0], "target": [0.05, 0.88, 0.0], "ortho_height": 5.4 }
  ]
}
```

- `projection`: `"perspective"` (default) or `"orthographic"` (also accepted inside `"camera": { "projection": ..., "ortho_height": ... }`).
- `ortho_height`: Vertical world-unit span in orthographic mode (default `6.0`; horizontal span derives from aspect ratio). Can also be keyframed per entry in `camera_keyframes` for smooth 2D zoom-in/out.
- `"kind": "sprite"`: Renders an RGBA PNG quad (`"texture"` required) with `"size": [width, height]` (default `[1.0, 1.0]`), `"billboard"` (`false` default; `true` faces the camera), and `"unlit"` (`true` default to preserve exact hand-drawn colors; `false` uses scene lighting). Sprites skip the 3D ink outline pass and are sorted back-to-front with alpha blending.

### v0.4.0 `scene.json` Features (`shading`, `toon`, `outline`, stylized skies)

```json
{
  "environment": "anime_sunset",
  "shading": "toon",
  "toon": {
    "bands": 3,
    "shadow_tint": [0.22, 0.24, 0.42],
    "rim_strength": 0.75,
    "specular_threshold": 0.85,
    "halftone": false
  },
  "outline": {
    "enabled": true,
    "width": 0.022,
    "color": [0.06, 0.05, 0.09]
  },
  "objects": [
    {
      "kind": "forma",
      "path": "models/mecha_core.forma",
      "spin_deg_per_sec": 30.0
    }
  ]
}
```

- `shading`: `"pbr"` (default, preserves physically based shading) or `"toon"` (stepped cel-shading).
- `toon`: Optional cel-shading settings — `bands` (`2..=4`, default `3`), `shadow_tint` (default `[0.22, 0.24, 0.42]`), `rim_strength` (default `0.75`), `specular_threshold` (default `0.85`), and `halftone` (default `false`, comic-book halftone dots inside the shadow band).
- `outline`: Optional inverted-hull 3D ink outline pass — `enabled` (defaults to `true` when `"shading": "toon"`, `false` for `"pbr"`), `width` (default `0.025`), and `color` (default `[0.06, 0.05, 0.09]`), distance-scaled and cutaway-aware.
- `environment`: `"dark_studio"` (default), `"bright_studio"`, `"blueprint"`, `"anime_sunset"`, or `"cartoon_pastel"`.

### v0.3.0 `scene.json` Features (`environment`, `texture`, `cutaway`)

```json
{
  "environment": "bright_studio",
  "cutaway": {
    "normal": [0.82, 0.22, 0.52],
    "rim_width": 0.032,
    "rim_color": [1.0, 0.35, 0.08],
    "offset_keyframes": [
      { "time": 0.0, "offset": 1.25 },
      { "time": 2.2, "offset": 0.02 }
    ]
  },
  "objects": [
    {
      "kind": "plane",
      "cutaway": false,
      "scale": [80.0, 1.0, 80.0],
      "texture": "textures/studio_grid.png"
    }
  ]
}
```

- `texture`: Optional PNG path on any object (or auto-loaded from glTF/GLB `base_color_texture`).
- `cutaway`: Optional clipping plane with `normal`, static `offset` or `offset_keyframes`, `rim_width` (default `0.03`), and `rim_color` (default `[1.0, 0.35, 0.08]`); set `"cutaway": false` on individual objects (such as a floor plane) to keep them unclipped.

## CLI Options

| Flag | Description |
| --- | --- |
| `--mcp` | Run as a newline-delimited JSON-RPC 2.0 MCP server over stdin/stdout |
| `--scene <PATH>` | Path to a JSON scene file |
| `--width <N>` | Output width in pixels (overrides scene config) |
| `--height <N>` | Output height in pixels (overrides scene config) |
| `--fps <N>` | Frames per second (overrides scene config) |
| `--duration <SEC>` | Video duration in seconds (overrides scene config) |
| `--out <PATH>` | Output path (`out.mp4` for video, `preview.png` with `--preview-frame`) |
| `--preview-frame <N>` | Render only frame `N` to PNG and exit |

## MCP Server Configuration

Run `rust-3d-video --mcp` to start the stdio MCP server (protocol version `2024-11-05`). Example MCP client configuration:

```json
{
  "mcpServers": {
    "rust-3d-video": {
      "command": "/path/to/rust-3d-video",
      "args": ["--mcp"],
      "env": {
        "SCULTA_BIN": "/path/to/sculta"
      }
    }
  }
}
```

### Available MCP Tools

- `validate_scene(scene_path)` — Parses `scene.json`, verifies referenced model and audio files exist, and returns a JSON summary.
- `render_preview(scene_path, out_path, frame?)` — Renders a single PNG preview frame (defaults to frame `0`).
- `render_video(scene_path, out_path)` — Renders the full MP4 video.
- `render_gif(scene_path, out_path, fps?, width?)` — Renders a crisp animated GIF via FFmpeg `palettegen`/`paletteuse`.

## Project Structure

```text
├── src/
│   ├── main.rs         # CLI entry point & render loop
│   ├── mcp.rs          # Zero-dependency stdio JSON-RPC 2.0 MCP server
│   ├── overlay.rs      # Pure-Rust 2D SDF comic speech bubbles & kinetic captions
│   ├── particles.rs    # Deterministic stylized cartoon/anime particle emitters
│   ├── renderer.rs     # Headless wgpu pipeline & post-processing
│   ├── scene.rs        # scene.json schema, validation & keyframe/orbit evaluation
│   ├── camera.rs       # Right-handed Y-up perspective camera
│   ├── mesh.rs         # Procedural primitives & GPU vertex/index buffers
│   ├── gltf_loader.rs  # .glb model loading
│   ├── forma.rs        # Sculta/Forma CLI auto-detection & target/forma_cache/
│   └── encoder.rs      # Raw RGBA pipe to ffmpeg
├── shaders/
│   ├── basic.wgsl
│   ├── particles.wgsl
│   ├── pbr.wgsl
│   └── post.wgsl
├── scenes/             # Example scene.json timelines
└── models/             # Example .forma procedural models
```

## License

MIT — see [LICENSE](LICENSE).
