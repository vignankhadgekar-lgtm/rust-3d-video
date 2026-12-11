# rust-3d-video

A lightweight, headless 3D video rendering engine in Rust powered by `wgpu` and WGSL. Renders offscreen frames without a windowing system and pipes raw RGBA pixels directly to `ffmpeg` to produce MP4 videos. Includes a zero-dependency stdio MCP server (`--mcp`) for AI agent integration.

| Anime / Toon (`anime_sunset`) | Bright Studio Cutaway (`bright_studio`) | Dark Studio PBR (`dark_studio`) |
| :---: | :---: | :---: |
| ![Anime Toon Preview](docs/preview_anime.png) | ![Cutaway Studio Preview](docs/preview_cutaway.png) | ![Dark Studio PBR Preview](docs/preview_final.png) |

## Features

- **Headless `wgpu` Rendering**: Offscreen `Rgba8UnormSrgb` color + `Depth32Float` depth targets with automatic software adapter fallback when no hardware GPU is available.
- **PBR & Toon / Anime Cel-Shading**: WGSL physically based shading (`"shading": "pbr"`, default) or stylized cel-shading (`"shading": "toon"`) with stepped diffuse bands (`2..=4`), colored anime `shadow_tint`, sharp stepped `rim_strength`, crisp `specular_threshold`, optional comic-book `halftone` dots, and a cutaway-aware inverted-hull 3D ink `outline` pass.
- **UV Image Textures & Post-Processing**: `TEXCOORD_0` UV mapping, glTF/GLB `base_color_texture` loading, per-object `"texture"` PNG overrides, and post-processing (`shaders/post.wgsl`) with configurable bloom, vignette, FXAA, and fog.
- **Environment Skybox Presets**: Optional `"environment"` preset in `scene.json`: `"dark_studio"` (default), `"bright_studio"` (gradient studio backdrop with bright 3-point lighting), `"blueprint"` (technical dark-blue backdrop with subtle grid), `"anime_sunset"` (Makoto-Shinkai-inspired deep indigo to coral-orange and golden horizon glow with warm key and cool violet fill), and `"cartoon_pastel"` (vibrant sky-cyan to warm cream explainer sky with bright clean shadows).
- **Animated Cutaway Clipping Planes**: Optional `"cutaway"` plane in `scene.json` with `normal`, static `offset` or cubic ease-in-out `offset_keyframes`, configurable highlight `rim_width` and `rim_color`, and matching shadow-pass clipping so light enters the cut-open interior.
- **Declarative `scene.json` Timelines**:
  - Built-in primitives (`cube`, `plane`, `sphere`, `cylinder`), `.glb` models, and `.sculta` / `.forma` procedural models (`"kind": "sculta"` or `"kind": "forma"`).
  - Camera and object keyframes with cubic ease-in-out interpolation, continuous spin, and orbital motion.
  - Aspect presets (`"16:9"` for 1920x1080, `"9:16"` for 1080x1920) and optional audio track muxing.
- **Sculta & Forma CLI Integration**: External CLI invocation (`eval --strict --scene --out <cache>.glb`) cached under `target/forma_cache/`. Auto-detects the binary in order: `SCULTA_BIN`, `FORMA_BIN`, `sculta` on `PATH`, `forma` on `PATH`, `~/.cargo/bin/sculta`, `~/.cargo/bin/forma`.
- **Direct `ffmpeg` Streaming**: Pipes raw RGBA frames to `ffmpeg` (`libx264`, `yuv420p`, `+faststart`, optional AAC audio) with no intermediate image sequences on disk.
- **Zero-Dependency Stdio MCP Server (`--mcp`)**: Exposes `validate_scene`, `render_preview`, and `render_video` over newline-delimited JSON-RPC 2.0.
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

- `scenes/anime_showcase.json` — Anime / toon cel-shaded `models/mecha_core.forma` in `"anime_sunset"` with 3D ink outlines
- `scenes/cutaway_studio.json` — Bright studio gradient + animated cutaway slicing through `models/turbine_hub.forma`
- `scenes/final_showcase.json` — Cyber core showcase with bloom and keyframed camera
- `scenes/solar_system.json` — Multi-planet orbital simulation
- `scenes/forma_showcase.json` — Procedural `.forma` turbine hub showcase
- `scenes/studio_demo.json` — Studio lighting demo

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

## Project Structure

```text
├── src/
│   ├── main.rs         # CLI entry point & render loop
│   ├── mcp.rs          # Zero-dependency stdio JSON-RPC 2.0 MCP server
│   ├── renderer.rs     # Headless wgpu pipeline & post-processing
│   ├── scene.rs        # scene.json schema, validation & keyframe/orbit evaluation
│   ├── camera.rs       # Right-handed Y-up perspective camera
│   ├── mesh.rs         # Procedural primitives & GPU vertex/index buffers
│   ├── gltf_loader.rs  # .glb model loading
│   ├── forma.rs        # Sculta/Forma CLI auto-detection & target/forma_cache/
│   └── encoder.rs      # Raw RGBA pipe to ffmpeg
├── shaders/
│   ├── basic.wgsl
│   ├── pbr.wgsl
│   └── post.wgsl
├── scenes/             # Example scene.json timelines
└── models/             # Example .forma procedural models
```

## License

MIT — see [LICENSE](LICENSE).
