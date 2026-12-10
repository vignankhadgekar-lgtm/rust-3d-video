# AGENTS.md — Lightweight Headless Rust 3D Video Engine

## Goal
Build a lightweight, headless 3D video rendering engine in Rust (`wgpu` + WGSL) that renders offscreen frames and streams raw RGBA pixels directly to `ffmpeg` to produce MP4 videos. Later phases will load `.glb` models (including from Forma) and declarative `scene.json` timelines.

## Pinned Dependencies (Do Not Upgrade Major Versions)
- `wgpu = "24"` (headless offscreen rendering; no windowing/winit)
- `glam = "0.29"` (3D math)
- `bytemuck = { version = "1", features = ["derive"] }`
- `pollster = "0.4"`
- `image = { version = "0.25", default-features = false, features = ["png"] }`
- `clap = { version = "4", features = ["derive"] }`
- `anyhow = "1"`

## 3D & GPU Conventions
- Right-handed, Y-up, -Z forward (`glam::Mat4::perspective_rh`).
- Uniform buffers must be 16-byte aligned (`#[repr(C)]` + `Pod` + `Zeroable`).
- Color target: `TextureFormat::Rgba8UnormSrgb` (`RENDER_ATTACHMENT | COPY_SRC`); Depth target: `Depth32Float`.
- Handle `wgpu::COPY_BYTES_PER_ROW_ALIGNMENT` (256-byte row padding) and strip padding before writing scanlines to `ffmpeg` or PNG.

## Rules
- Modular files: `src/main.rs`, `src/renderer.rs`, `src/camera.rs`, `src/mesh.rs`, `src/encoder.rs`, `shaders/basic.wgsl`.
- No GUI or `winit`.
- Always support `--preview-frame <N>` for quick PNG checks.
- Run `source "$HOME/.cargo/env"` if `cargo` is not on PATH.
- Run `cargo check` first before full builds; fall back to a software `wgpu` adapter if no hardware GPU is found.

## Git Workflow
- Never commit `/target/` or large `.mp4` outputs.
- After any verified change (`cargo check` passes), run `git status`, commit with a clear message, and push to `origin main`.
