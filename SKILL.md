---
name: rust-3d-video
description: Render headless 3D MP4 videos and preview PNG frames from declarative scene.json timelines, .glb models, and .sculta / .forma scripts using the rust-3d-video wgpu engine or its stdio MCP server.
---

# rust-3d-video Skill

Use this skill when creating, modifying, validating, or rendering 3D scenes and MP4 videos with `rust-3d-video`.

## Workflow

1. **Verify Environment**:
   - Ensure `cargo` is on `PATH` (run `source "$HOME/.cargo/env"` if needed).
   - Ensure `ffmpeg` is installed and on `PATH` before rendering MP4s.
   - For `.sculta` / `.forma` models, `rust-3d-video` auto-detects the CLI in order: `SCULTA_BIN`, `FORMA_BIN`, `sculta` on `PATH`, `forma` on `PATH`, `~/.cargo/bin/sculta`, `~/.cargo/bin/forma`.
   - Run `cargo check` before full builds after code changes.

2. **Author or Edit a Scene (`scenes/<name>.json`)**:
   - Top-level fields: `preset` (`"16:9"` or `"9:16"`), `environment` (`"dark_studio"`, `"bright_studio"`, `"blueprint"`, `"anime_sunset"`, or `"cartoon_pastel"`), `shading` (`"pbr"` default or `"toon"`), `projection` (`"perspective"` default or `"orthographic"`), `ortho_height` (default `6.0`), `step_fps`, `toon`, `outline`, `vfx`, `particles`, `overlays`, `shots`, `width`, `height`, `fps`, `duration`, `audio`, `bloom_threshold`, `bloom_intensity`, `vignette`, `fog_density`, `background_color`, `cutaway`, `objects`, `camera_keyframes`.
   - Multi-shot timelines (`shots`): array of `{ duration, transition ("cut" | "fade_black" | "flash_white" | "wipe_left"), transition_duration (default 0.25), environment?, shading?, camera?, camera_keyframes?, vfx?, particles?, cutaway?, objects?, overlays? }`.
   - Deterministic stylized particles (`particles`, global or per-shot): array of `{ preset ("sakura" | "sparkles" | "smoke" | "sparks" | "confetti"), origin?, spread?, count (default 40), size?, speed (default 1.0), start?, end?, color?, seed? }`. Evaluated deterministically as `f(seed, t)` and rendered as sorted alpha-blended SDF billboard quads (`shaders/particles.wgsl`).
   - 2D Cartoon Overlays (`overlays`, global or per-shot): `{ kind ("caption" | "speech_bubble"), text, start, end?, position ([x, y] in 0..1), scale (default 1.0), color?, bg_color?, outline_color?, pop_in (default true) }`. Rendered via pure-Rust SDF glyphs (`src/overlay.rs`) after post-processing.
   - Cartoon easing & squash-and-stretch: `keyframes` and `camera_keyframes` accept `"easing"` (`"ease_in_out_cubic"` default, `"linear"`, `"ease_out_back"`, `"ease_out_elastic"`, `"ease_out_bounce"`, `"step"`) and non-uniform 3-axis `scale: [sx, sy, sz]`.
   - "Animate on twos" (`step_fps`): optional `step_fps` (e.g. `12.0`) globally or per object quantizes object transforms to `floor(t * step_fps) / step_fps` while the camera stays smooth at full `fps`.
   - Anime Action VFX (`vfx`): `speed_lines` (`intensity` or `intensity_keyframes`, `color`, `density`), `impact_frames` (`[{ "time", "duration", "mode": "flash" | "high_contrast" | "invert" }]`), and `camera_shake` (`[{ "time", "duration", "amplitude" }]`).
   - Orthographic camera (`"projection": "orthographic"`): uses `ortho_height` (default `6.0` world units; width computed from aspect ratio) and supports per-keyframe `ortho_height` in `camera_keyframes` for smooth 2D zoom-in/out.
   - Toon / Anime cel-shading (`"shading": "toon"`): optional `"toon"` object with `bands` (`2..=4`, default `3`), `shadow_tint` (default `[0.22, 0.24, 0.42]`), `rim_strength` (default `0.75`), `specular_threshold` (default `0.85`), and `halftone` (default `false`).
   - Ink outlines (`"outline"`): inverted-hull 3D outline pass with `enabled` (defaults to `true` for `"toon"`, `false` for `"pbr"`), `width` (default `0.025`), and `color` (default `[0.06, 0.05, 0.09]`).
   - Supported `objects[].kind`: `"cube"`, `"plane"`, `"sphere"`, `"cylinder"`, `"sprite"`, `"glb"`, `"sculta"`, `"forma"`.
   - 2D Sprite / Cutout Cards (`"kind": "sprite"`): requires `"texture"` (RGBA PNG), optional `"size": [w, h]` (default `[1.0, 1.0]`), `"billboard"` (default `false`), `"unlit"` (default `true`), and optional `"spritesheet": { "cols": u32, "rows": u32, "fps": f32, "loop": bool, "start_frame"?: u32, "end_frame"?: u32 }` (respects `step_fps`). Rendered back-to-front after opaque geometry with alpha blending and no 3D ink outline pass.
   - Object textures: optional `"texture": "path/to/image.png"` on any object (glTF/GLB `base_color_texture` images are also loaded automatically via `TEXCOORD_0`).
   - Object animation supports `keyframes` (`time`, `position`, `rotation_deg`, `scale`), `spin_deg_per_sec`, and `orbit` (`radius`, `speed_deg_per_sec`, `phase_deg`, `inclination_deg`, `center`).
   - Animated cutaway clipping plane (`cutaway`): `normal` (`[x, y, z]`), static `offset` or cubic ease-in-out `offset_keyframes` (`[{ "time", "offset" }]`), `rim_width` (default `0.03`), and `rim_color` (default `[1.0, 0.35, 0.08]`). Set `"cutaway": false` on an object (e.g. a studio floor plane) to exempt it from clipping.
   - Example v0.4.0 anime/toon config snippet:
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
         { "kind": "forma", "path": "models/mecha_core.forma", "spin_deg_per_sec": 30.0 }
       ]
     }
     ```

3. **Quick Start With Starter Templates & CLI Preview/GIF/MP4**:
   Scaffold a self-contained starter scene without requiring external `.forma`/`.glb` files:
   ```bash
   rust-3d-video --list-templates
   rust-3d-video --init anime-short --out scene.json
   ```
   Always inspect a representative frame first with `--preview-frame <N>`, or export a shareable GIF with `--gif`:
   ```bash
   cargo run --release -- --scene scenes/my_scene.json --preview-frame 30 --out preview.png
   cargo run --release -- --scene scenes/my_scene.json --gif --gif-width 480 --gif-fps 15 --out demo.gif
   ```

4. **Render Final MP4**:
   ```bash
   cargo run --release -- --scene scenes/my_scene.json --out out.mp4
   ```

## MCP Server Mode (`--mcp`)

`rust-3d-video --mcp` exposes a newline-delimited JSON-RPC 2.0 MCP server over stdin/stdout (all diagnostics go to stderr).

### MCP Client Config Example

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

### Exposed MCP Tools

- `validate_scene(scene_path)` — Parses `scene.json` and checks that all referenced model/audio paths exist.
- `render_preview(scene_path, out_path, frame?)` — Renders a single PNG preview frame (defaults to `0`).
- `render_video(scene_path, out_path)` — Renders the full MP4 video.
- `render_gif(scene_path, out_path, fps?, width?)` — Renders a compact animated GIF using `ffmpeg` `palettegen`/`paletteuse`.

## Conventions

- Right-handed, Y-up, -Z forward coordinate system.
- `.sculta` / `.forma` assets are compiled externally via `eval --strict --scene --out <cache>.glb` and cached under `target/forma_cache/`.
- Never commit `/target/`, `*.mp4`, `*.wav`, or `*.png` (except `docs/preview_final.png`, `docs/preview_cutaway.png`, `docs/preview_anime.png`, `docs/preview_25d.png`, `docs/preview_action.png`, `docs/preview_short.png`, `docs/preview_particles.png`, `docs/*.gif`, and `assets/sprites/*.png`).
