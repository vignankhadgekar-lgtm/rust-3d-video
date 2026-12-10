---
name: rust-3d-video
description: Render headless 3D MP4 videos and preview PNG frames from declarative scene.json timelines, .glb models, and .forma scripts using the rust-3d-video wgpu engine.
---

# rust-3d-video Skill

Use this skill when creating, modifying, or rendering 3D scenes and MP4 videos with `rust-3d-video`.

## Workflow

1. **Verify Environment**:
   - Ensure `cargo` is on `PATH` (run `source "$HOME/.cargo/env"` if needed).
   - Ensure `ffmpeg` is installed and on `PATH` before rendering MP4s.
   - Run `cargo check` before full builds after code changes.

2. **Author or Edit a Scene (`scenes/<name>.json`)**:
   - Top-level fields: `preset` (`"16:9"` or `"9:16"`), `width`, `height`, `fps`, `duration`, `audio`, `bloom_threshold`, `bloom_intensity`, `vignette`, `fog_density`, `background_color`, `objects`, `camera_keyframes`.
   - Supported `objects[].kind`: `"cube"`, `"plane"`, `"sphere"`, `"cylinder"`, `"glb"`, `"forma"`.
   - Object animation supports `keyframes` (`time`, `position`, `rotation_deg`, `scale`), `spin_deg_per_sec`, and `orbit` (`radius`, `speed_deg_per_sec`, `phase_deg`, `inclination_deg`, `center`).

3. **Preview Before Full Render**:
   Always inspect a representative frame first with `--preview-frame <N>`:
   ```bash
   cargo run --release -- --scene scenes/my_scene.json --preview-frame 30 --out preview.png
   ```

4. **Render Final MP4**:
   ```bash
   cargo run --release -- --scene scenes/my_scene.json --out out.mp4
   ```

## Conventions

- Right-handed, Y-up, -Z forward coordinate system.
- `.forma` assets are compiled and cached automatically under `target/forma_cache/`.
- Never commit `/target/`, `*.mp4`, `*.wav`, or `*.png` (except `docs/preview_final.png`).
