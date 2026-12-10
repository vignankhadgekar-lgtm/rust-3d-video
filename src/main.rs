mod camera;
mod encoder;
mod forma;
mod gltf_loader;
mod mesh;
mod renderer;
mod scene;

use std::path::PathBuf;

use anyhow::{anyhow, Context, Result};
use clap::Parser;
use image::RgbaImage;

use crate::encoder::VideoEncoder;
use crate::renderer::Renderer;
use crate::scene::SceneConfig;

#[derive(Parser, Debug)]
#[command(name = "rust-3d-video", about = "Headless wgpu 3D video renderer")]
struct Args {
    /// Path to a JSON scene file
    #[arg(long)]
    scene: Option<PathBuf>,

    /// Output width in pixels (overrides scene.json)
    #[arg(long)]
    width: Option<u32>,

    /// Output height in pixels (overrides scene.json)
    #[arg(long)]
    height: Option<u32>,

    /// Frames per second (overrides scene.json)
    #[arg(long)]
    fps: Option<u32>,

    /// Video duration in seconds (overrides scene.json)
    #[arg(long)]
    duration: Option<f32>,

    /// Output path (defaults to out.mp4 for video, or preview.png with --preview-frame)
    #[arg(long)]
    out: Option<PathBuf>,

    /// Render only frame N to PNG and exit
    #[arg(long)]
    preview_frame: Option<u32>,
}

fn main() -> Result<()> {
    let args = Args::parse();

    let scene = match &args.scene {
        Some(path) => SceneConfig::load(path)?,
        None => SceneConfig::default_fallback(),
    };

    let (preset_w, preset_h) = match scene.preset.as_deref() {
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

    let width = args.width.or(scene.width).or(preset_w).unwrap_or(1280);
    let height = args.height.or(scene.height).or(preset_h).unwrap_or(720);
    let fps = args.fps.or(scene.fps).unwrap_or(30);
    let duration = args.duration.or(scene.duration).unwrap_or(3.0);
    let audio_path = scene.audio.clone().map(PathBuf::from);

    if fps == 0 {
        return Err(anyhow!("--fps must be greater than 0"));
    }

    let mut renderer = Renderer::new(width, height, scene)?;

    if let Some(frame_idx) = args.preview_frame {
        let preview_path = args.out.unwrap_or_else(|| PathBuf::from("preview.png"));
        let time_sec = frame_idx as f32 / fps as f32;
        let rgba = renderer.render_frame(time_sec)?;
        let img = RgbaImage::from_raw(width, height, rgba)
            .context("Failed to construct RGBA image from rendered buffer")?;
        img.save(&preview_path)
            .with_context(|| format!("Failed to save {}", preview_path.display()))?;
        println!(
            "Saved frame {frame_idx} ({width}x{height}) to {}",
            preview_path.display()
        );
        return Ok(());
    }

    let out_path = args.out.unwrap_or_else(|| PathBuf::from("out.mp4"));
    let total_frames = (duration * fps as f32).round().max(1.0) as u32;
    let mut encoder = VideoEncoder::new(width, height, fps, &out_path, audio_path.as_deref())?;

    for frame_idx in 0..total_frames {
        let time_sec = frame_idx as f32 / fps as f32;
        let rgba = renderer.render_frame(time_sec)?;
        encoder.write_frame(&rgba)?;
    }

    encoder.finish()?;
    println!(
        "Rendered {total_frames} frames ({width}x{height} @ {fps} fps) to {}",
        out_path.display()
    );

    Ok(())
}
