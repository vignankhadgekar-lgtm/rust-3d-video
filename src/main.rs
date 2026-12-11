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
mod templates;

use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;

use crate::renderer::{render_gif_file, render_preview_file, render_video_file};
use crate::scene::SceneConfig;
use crate::templates::{write_starter_template, STARTER_TEMPLATES};

#[derive(Parser, Debug)]
#[command(
    name = "rust-3d-video",
    version,
    about = "Headless wgpu 2D/2.5D/3D & anime video renderer"
)]
struct Args {
    /// Run as a newline-delimited JSON-RPC 2.0 MCP server over stdin/stdout
    #[arg(long)]
    mcp: bool,

    /// List built-in starter scene templates and exit
    #[arg(long)]
    list_templates: bool,

    /// Write a self-contained starter scene template (anime-short, cartoon-25d, action-loop, cutaway) to --out (default scene.json)
    #[arg(long, value_name = "TEMPLATE")]
    init: Option<String>,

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

    /// Output path (defaults to out.mp4, out.gif with --gif, preview.png with --preview-frame, or scene.json with --init)
    #[arg(long)]
    out: Option<PathBuf>,

    /// Render only frame N to PNG and exit
    #[arg(long)]
    preview_frame: Option<u32>,

    /// Render an animated GIF using FFmpeg palettegen/paletteuse
    #[arg(long)]
    gif: bool,

    /// Output width in pixels when rendering with --gif
    #[arg(long, default_value_t = 480)]
    gif_width: u32,

    /// Frames per second when rendering with --gif
    #[arg(long, default_value_t = 15)]
    gif_fps: u32,
}

fn main() -> Result<()> {
    let args = Args::parse();

    if args.mcp {
        return mcp::run_stdio_server();
    }

    if args.list_templates {
        println!("Available starter templates:");
        for tpl in STARTER_TEMPLATES {
            println!("  {:<13} - {}", tpl.name, tpl.description);
        }
        return Ok(());
    }

    if let Some(template_name) = &args.init {
        let init_path = args.out.unwrap_or_else(|| PathBuf::from("scene.json"));
        write_starter_template(template_name, &init_path)?;
        println!(
            "Created starter scene '{}' at {}",
            template_name,
            init_path.display()
        );
        return Ok(());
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

    if args.gif {
        let gif_w = args.width.unwrap_or(args.gif_width);
        let gif_fps = args.fps.unwrap_or(args.gif_fps);
        let gif_settings =
            scene.resolve_gif_settings(Some(gif_w), args.height, Some(gif_fps), args.duration)?;
        let out_path = args.out.unwrap_or_else(|| PathBuf::from("out.gif"));
        render_gif_file(scene, &gif_settings, &out_path)?;
        println!(
            "Rendered {} frames ({}x{} @ {} fps) to {}",
            gif_settings.total_frames,
            gif_settings.width,
            gif_settings.height,
            gif_settings.fps,
            out_path.display()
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
