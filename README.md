# rust-3d-video

[![Release](https://img.shields.io/badge/release-v1.0.0-ff5c8a?style=flat-square)](https://github.com/vignankhadgekar-lgtm/rust-3d-video/releases/tag/v1.0.0)
[![License: MIT](https://img.shields.io/badge/license-MIT-3b82f6?style=flat-square)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-2021-f97316?style=flat-square)](Cargo.toml)
[![MCP Ready](https://img.shields.io/badge/MCP-stdio%20JSON--RPC%202.0-10b981?style=flat-square)](#mcp-agent-setup)

A lightweight, headless **2D, 2.5D, and 3D cartoon & anime video rendering engine** in Rust (`wgpu` + WGSL + FFmpeg). Renders offscreen frames without any windowing system, composites comic overlays, and streams raw RGBA directly to `ffmpeg` for MP4 and palette-optimized GIF export — with zero-config starter templates and a built-in stdio MCP server (`--mcp`) for AI agents.

## Live Showcase

| Living Anime (`spritesheet` + `particles`) | Anime Action VFX (`step_fps` + `speed_lines`) |
| :---: | :---: |
| ![Living Anime Demo](docs/demo_anime_living.gif) | ![Anime Action Demo](docs/demo_action.gif) |

### Static Preview Gallery

| Anime / Toon (`anime_sunset`) | 2.5D Parallax (`cartoon_pastel`) | Particles & Flipbooks (`sakura` + `sparkles`) | 9:16 Multi-Shot Short (`shots` + `overlays`) | Studio Cutaway (`bright_studio`) |
| :---: | :---: | :---: | :---: | :---: |
| ![Anime Toon](docs/preview_anime.png) | ![2.5D Hybrid](docs/preview_25d.png) | ![Living Particles](docs/preview_particles.png) | ![Multi-Shot Short](docs/preview_short.png) | ![Studio Cutaway](docs/preview_cutaway.png) |

> Plus PBR Dark Studio (`dark_studio`): [preview_final.png](docs/preview_final.png)

## 30-Second Quick Start

```bash
# 1. Build the binary
cargo build --release

# 2. Scaffold a self-contained starter scene (no external .forma/.glb files required)
./target/release/rust-3d-video --list-templates
./target/release/rust-3d-video --init anime-short --out scene.json

# 3. Preview a single PNG frame, export a compact GIF, or render full MP4
./target/release/rust-3d-video --scene scene.json --preview-frame 30 --out preview.png
./target/release/rust-3d-video --scene scene.json --gif --out demo.gif
./target/release/rust-3d-video --scene scene.json --out video.mp4
```

### Starter Templates (`--init <template>`)

- `anime-short` — 2-shot `9:16` anime Short (`anime_sunset` -> `wipe_left` -> `cartoon_pastel` action, `sakura` + `sparkles` + `smoke` + `sparks`, and comic overlays)
- `cartoon-25d` — Orthographic pastel 2.5D cartoon character built from ink-outlined primitives with `confetti` and a pop-in `"speech_bubble"`
- `action-loop` — Seamless `3.0`s `step_fps: 12.0` anime impact loop with squash-and-stretch, halftone cel shading, `speed_lines`, `impact_frames`, and `camera_shake`
- `cutaway` — Bright studio mechanical cross-section with animated `cutaway` plane slicing concentric rotating cores

### Example Scenes in `scenes/`

- [scenes/anime_living_showcase.json](scenes/anime_living_showcase.json) — 4-frame animated 2D mascot sprite sheet (`chibi_bot_sheet.png`), drifting `sakura` + `sparkles`, `mecha_core.forma`, and a pop-in `"speech_bubble"`
- [scenes/cartoon_short_demo.json](scenes/cartoon_short_demo.json) — 3-shot `9:16` vertical Short with `"wipe_left"` & `"flash_white"` transitions and SDF captions
- [scenes/anime_action_showcase.json](scenes/anime_action_showcase.json) — `"step_fps": 12.0`, `ease_out_bounce` / `ease_out_back` squash-and-stretch, `speed_lines`, `impact_frames`, and `camera_shake`
- [scenes/hybrid_25d_showcase.json](scenes/hybrid_25d_showcase.json) — Orthographic 2.5D multiplane RGBA sprites (`assets/sprites/*.png`) + cel-shaded 3D `mecha_core.forma`
- [scenes/anime_showcase.json](scenes/anime_showcase.json) — Pure `anime_sunset` toon cel-shaded `mecha_core.forma` with ink outlines
- [scenes/cutaway_studio.json](scenes/cutaway_studio.json) — Bright studio animated cutaway slicing `turbine_hub.forma`
- [scenes/final_showcase.json](scenes/final_showcase.json) — Dark studio PBR metallic showcase with bloom and keyframed camera

## Feature Highlights (2D / 2.5D / 3D)

- **Headless `wgpu` Rendering**: Offscreen `Rgba8UnormSrgb` color + `Depth32Float` depth targets (`HDR -> Bloom -> ACES Tonemap -> FXAA -> 2D SDF Overlays`) with automatic software adapter fallback when no GPU is present.
- **Stylized Toon Cel-Shading & 3D Ink Outlines**: Stepped diffuse bands (`2..=4`), colored anime `shadow_tint`, crisp `rim_strength`, `specular_threshold`, optional comic `halftone` dots, and cutaway-aware inverted-hull ink outlines.
- **2D Orthographic Camera, Sprites & Flipbooks**: `"projection": "orthographic"` with keyframeable `ortho_height`, alpha-blended `"kind": "sprite"` PNG cards (`billboard`, `unlit`), and grid flipbook animation via `"spritesheet": { "cols", "rows", "fps", "loop", "start_frame?", "end_frame?" }`.
- **Cartoon Easing, Squash-and-Stretch & Animate on Twos**: Keyframe `"easing"` (`linear`, `ease_in_out_cubic`, `ease_out_back`, `ease_out_elastic`, `ease_out_bounce`, `step`), non-uniform 3-axis `scale: [sx, sy, sz]`, and `"step_fps"` (e.g. `12.0`) to step object/flipbook motion while keeping camera pans smooth.
- **Anime Action VFX (`vfx`) & Deterministic Particles (`particles`)**: Procedural radial `speed_lines`, timed `impact_frames` (`flash`, `high_contrast`, `invert`), deterministic `camera_shake`, and `f(seed, t)` billboard SDF particle emitters (`sakura`, `sparkles`, `smoke`, `sparks`, `confetti`).
- **Multi-Shot Timelines & Pure-Rust Comic Overlays**: `"shots"` array with `"cut"`, `"fade_black"`, `"flash_white"`, and `"wipe_left"` transitions, plus zero-dependency 2D SDF `"caption"` and `"speech_bubble"` overlays (`src/overlay.rs`) rendered identically across PNG, GIF, and MP4.
- **5 Stylized Environments**: `"dark_studio"`, `"bright_studio"`, `"blueprint"`, `"anime_sunset"`, and `"cartoon_pastel"`.
- **Direct FFmpeg MP4 & GIF Export**: Streams raw RGBA directly to `ffmpeg` (`--out out.mp4` or `--gif --gif-width 480 --gif-fps 15 --out demo.gif`) with no temp frame files on disk.

## Compact `scene.json` Reference

| Section | Key Fields |
| --- | --- |
| **Root / Timeline** | `preset` (`"16:9"`, `"9:16"`), `width`, `height`, `fps`, `duration`, `audio`, `step_fps`, `shots` (`duration`, `transition`, `transition_duration`, per-shot overrides) |
| **Style & Sky** | `environment` (`dark_studio`, `bright_studio`, `blueprint`, `anime_sunset`, `cartoon_pastel`), `shading` (`pbr`, `toon`), `toon` (`bands`, `shadow_tint`, `rim_strength`, `specular_threshold`, `halftone`), `outline` (`enabled`, `width`, `color`) |
| **Camera** | `projection` (`perspective`, `orthographic`), `ortho_height`, `camera_keyframes` (`time`, `position`, `target`, `fov_deg`, `ortho_height`, `easing`) |
| **Objects** | `kind` (`cube`, `plane`, `sphere`, `cylinder`, `sprite`, `glb`, `sculta`, `forma`), `path`, `texture`, `size`, `spritesheet` (`cols`, `rows`, `fps`, `loop`, `start_frame?`, `end_frame?`), `billboard`, `unlit`, `cutaway`, `spin_deg_per_sec`, `step_fps`, `orbit`, `keyframes` (`scale`, `easing`) |
| **Particles** | `particles`: `[{ preset ("sakura" \| "sparkles" \| "smoke" \| "sparks" \| "confetti"), origin, spread, count, size, speed, start, end, color, seed, step_fps }]` |
| **VFX & Cutaway** | `vfx`: `speed_lines` (`intensity` / `intensity_keyframes`, `color`, `density`), `impact_frames` (`time`, `duration`, `mode`), `camera_shake` (`time`, `duration`, `amplitude`); `cutaway`: `normal`, `offset` / `offset_keyframes`, `rim_width`, `rim_color` |
| **2D Overlays** | `overlays`: `[{ kind ("caption" \| "speech_bubble"), text, start, end, position ([0..1, 0..1]), scale, color, bg_color, outline_color, pop_in }]` |

## CLI Options

| Flag | Description |
| --- | --- |
| `--init <TEMPLATE>` | Write a self-contained starter `scene.json` (`anime-short`, `cartoon-25d`, `action-loop`, `cutaway`) to `--out` |
| `--list-templates` | Print available starter templates and exit |
| `--scene <PATH>` | Path to a `scene.json` timeline |
| `--preview-frame <N>` | Render only frame `N` to PNG (`--out preview.png`) and exit |
| `--gif` | Render animated GIF via FFmpeg `palettegen`/`paletteuse` (`--out out.gif`) |
| `--gif-width <N>` | Output width in pixels when using `--gif` (default `480`) |
| `--gif-fps <N>` | Frames per second when using `--gif` (default `15`) |
| `--width <N>` / `--height <N>` | Override output dimensions |
| `--fps <N>` / `--duration <SEC>` | Override frame rate or duration |
| `--out <PATH>` | Output path (`out.mp4`, `out.gif`, `preview.png`, or `scene.json`) |
| `--mcp` | Run as a stdio JSON-RPC 2.0 MCP server |

## MCP Agent Setup

Start the server with `rust-3d-video --mcp` (protocol version `2024-11-05`). Example client config:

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

- `validate_scene(scene_path)` — Parses `scene.json`, verifies referenced models/textures/audio exist, and returns a JSON summary.
- `render_preview(scene_path, out_path, frame?)` — Renders a single PNG preview frame (defaults to frame `0`).
- `render_video(scene_path, out_path)` — Renders the full MP4 video.
- `render_gif(scene_path, out_path, fps?, width?)` — Renders a compact animated GIF via FFmpeg `palettegen`/`paletteuse`.

## Prerequisites & Project Structure

- **Prerequisites**: [Rust](https://www.rust-lang.org/tools/install) (2021 edition), `ffmpeg` on `PATH` for MP4/GIF output, and optionally `sculta` / `forma` on `PATH` (or `SCULTA_BIN` / `FORMA_BIN`) for `.sculta` / `.forma` procedural models.

```text
├── src/
│   ├── main.rs         # CLI entry point (--init, --gif, --preview-frame, --mcp)
│   ├── templates.rs    # Self-contained starter scene templates
│   ├── mcp.rs          # Zero-dependency stdio JSON-RPC 2.0 MCP server
│   ├── overlay.rs      # Pure-Rust 2D SDF comic speech bubbles & kinetic captions
│   ├── particles.rs    # Deterministic stylized cartoon/anime particle emitters
│   ├── renderer.rs     # Headless wgpu pipeline & post-processing
│   ├── scene.rs        # scene.json schema, validation, easing & multi-shot timelines
│   ├── camera.rs       # Right-handed Y-up perspective & orthographic camera
│   ├── mesh.rs         # Procedural primitives & GPU vertex/index buffers
│   ├── gltf_loader.rs  # .glb model loading
│   ├── forma.rs        # Sculta/Forma CLI auto-detection & target/forma_cache/
│   └── encoder.rs      # Raw RGBA pipe to ffmpeg (MP4 & GIF)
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
