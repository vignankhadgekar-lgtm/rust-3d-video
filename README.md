# rust-3d-video

A lightweight, headless 3D video rendering engine in Rust powered by `wgpu` and WGSL. Renders offscreen frames without a windowing system and pipes raw RGBA pixels directly to `ffmpeg` to produce MP4 videos.

![Render Preview](docs/preview_final.png)

## Features

- **Headless `wgpu` Rendering**: Offscreen `Rgba8UnormSrgb` color + `Depth32Float` depth targets with automatic software adapter fallback when no hardware GPU is available.
- **PBR & Post-Processing**: WGSL physically based shading (`shaders/pbr.wgsl`) and post-processing (`shaders/post.wgsl`) with configurable bloom, vignette, and fog.
- **Declarative `scene.json` Timelines**:
  - Built-in primitives (`cube`, `plane`, `sphere`, `cylinder`), `.glb` models, and `.forma` procedural models.
  - Camera and object keyframes with cubic ease-in-out interpolation, continuous spin, and orbital motion.
  - Aspect presets (`"16:9"` for 1920x1080, `"9:16"` for 1080x1920) and optional audio track muxing.
- **Direct `ffmpeg` Streaming**: Pipes raw RGBA frames to `ffmpeg` (`libx264`, `yuv420p`, `+faststart`, optional AAC audio) with no intermediate image sequences on disk.
- **Fast Frame Previews**: `--preview-frame <N>` renders a single frame to PNG for rapid iteration.

## Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (2021 edition)
- `ffmpeg` on `PATH` (for MP4 encoding)
- Optional: `forma` CLI on `PATH` (for compiling `.forma` models into cached `.glb` files under `target/forma_cache/`)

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

- `scenes/final_showcase.json` — Cyber core showcase with bloom and keyframed camera
- `scenes/solar_system.json` — Multi-planet orbital simulation
- `scenes/forma_showcase.json` — Procedural `.forma` turbine hub showcase
- `scenes/studio_demo.json` — Studio lighting demo

## CLI Options

| Flag | Description |
| --- | --- |
| `--scene <PATH>` | Path to a JSON scene file |
| `--width <N>` | Output width in pixels (overrides scene config) |
| `--height <N>` | Output height in pixels (overrides scene config) |
| `--fps <N>` | Frames per second (overrides scene config) |
| `--duration <SEC>` | Video duration in seconds (overrides scene config) |
| `--out <PATH>` | Output path (`out.mp4` for video, `preview.png` with `--preview-frame`) |
| `--preview-frame <N>` | Render only frame `N` to PNG and exit |

## Project Structure

```text
├── src/
│   ├── main.rs         # CLI entry point & render loop
│   ├── renderer.rs     # Headless wgpu pipeline & post-processing
│   ├── scene.rs        # scene.json schema & keyframe/orbit evaluation
│   ├── camera.rs       # Right-handed Y-up perspective camera
│   ├── mesh.rs         # Procedural primitives & GPU vertex/index buffers
│   ├── gltf_loader.rs  # .glb model loading
│   ├── forma.rs        # .forma compilation & target/forma_cache/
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
