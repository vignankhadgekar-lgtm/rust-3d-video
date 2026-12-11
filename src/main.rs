mod camera;
mod encoder;
mod forma;
mod gltf_loader;
mod mcp;
mod mesh;
mod overlay;
mod particles;
mod renderer;
mod scene;

use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;

use crate::renderer::{render_preview_file, render_video_file};
use crate::scene::SceneConfig;

#[derive(Parser, Debug)]
#[command(
    name = "rust-3d-video",
    version,
    about = "Headless wgpu 3D video renderer"
)]
struct Args {
    /// Run as a newline-delimited JSON-RPC 2.0 MCP server over stdin/stdout
    #[arg(long)]
    mcp: bool,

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

    if args.mcp {
        return mcp::run_stdio_server();
    }

    let scene = match &args.scene {
        Some(path) => SceneConfig::load(path)?,
        None => SceneConfig::default_fallback(),
    };

    let settings = scene.resolve_settings(args.width, args.height, args.fps, args.duration)?;

    if let Some(frame_idx) = args.preview_frame {
        let preview_path = args.out.unwrap_or_else(|| PathBuf::from("preview.png"));
        render_preview_file(scene, &settings, frame_idx, &preview_path)?;
        println!(
            "Saved frame {frame_idx} ({}x{}) to {}",
            settings.width,
            settings.height,
            preview_path.display()
        );
        return Ok(());
    }

    let out_path = args.out.unwrap_or_else(|| PathBuf::from("out.mp4"));
    render_video_file(scene, &settings, &out_path)?;
    println!(
        "Rendered {} frames ({}x{} @ {} fps) to {}",
        settings.total_frames,
        settings.width,
        settings.height,
        settings.fps,
        out_path.display()
    );

    Ok(())
}
