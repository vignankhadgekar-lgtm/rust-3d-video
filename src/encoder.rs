use std::io::{BufWriter, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};

use anyhow::{anyhow, Context, Result};

pub struct VideoEncoder {
    child: Child,
    stdin: Option<BufWriter<ChildStdin>>,
}

impl VideoEncoder {
    pub fn new(
        width: u32,
        height: u32,
        fps: u32,
        output_path: &Path,
        audio_path: Option<&Path>,
    ) -> Result<Self> {
        let size_arg = format!("{width}x{height}");
        let fps_arg = fps.to_string();

        if let Some(audio) = audio_path {
            if !audio.exists() {
                return Err(anyhow!("Audio file not found: {}", audio.display()));
            }
        }

        let mut cmd = Command::new("ffmpeg");
        cmd.arg("-y")
            .args(["-f", "rawvideo"])
            .args(["-pix_fmt", "rgba"])
            .args(["-s", &size_arg])
            .args(["-r", &fps_arg])
            .args(["-i", "-"]);

        if let Some(audio) = audio_path {
            cmd.arg("-i").arg(audio.as_os_str());
        }

        cmd.args(["-c:v", "libx264"])
            .args(["-pix_fmt", "yuv420p"]);

        if audio_path.is_some() {
            cmd.args(["-c:a", "aac"]).arg("-shortest");
        }

        let mut child = cmd
            .args(["-movflags", "+faststart"])
            .arg(output_path.as_os_str())
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .context("Failed to spawn ffmpeg process")?;

        let stdin = child
            .stdin
            .take()
            .context("Failed to open ffmpeg stdin pipe")?;

        Ok(Self {
            child,
            stdin: Some(BufWriter::new(stdin)),
        })
    }

    pub fn new_gif(width: u32, height: u32, fps: u32, output_path: &Path) -> Result<Self> {
        let size_arg = format!("{width}x{height}");
        let fps_arg = fps.to_string();

        let mut child = Command::new("ffmpeg")
            .arg("-y")
            .args(["-f", "rawvideo"])
            .args(["-pix_fmt", "rgba"])
            .args(["-s", &size_arg])
            .args(["-r", &fps_arg])
            .args(["-i", "-"])
            .args([
                "-filter_complex",
                "[0:v]split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle",
            ])
            .arg(output_path.as_os_str())
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .context("Failed to spawn ffmpeg process for GIF encoding")?;

        let stdin = child
            .stdin
            .take()
            .context("Failed to open ffmpeg stdin pipe for GIF")?;

        Ok(Self {
            child,
            stdin: Some(BufWriter::new(stdin)),
        })
    }

    pub fn write_frame(&mut self, rgba: &[u8]) -> Result<()> {
        let stdin = self
            .stdin
            .as_mut()
            .context("ffmpeg stdin is already closed")?;
        stdin
            .write_all(rgba)
            .context("Failed to write raw RGBA frame to ffmpeg stdin")
    }

    pub fn finish(mut self) -> Result<()> {
        if let Some(mut stdin) = self.stdin.take() {
            stdin.flush().context("Failed to flush ffmpeg stdin")?;
        }

        let status = self.child.wait().context("Failed to wait for ffmpeg")?;
        if !status.success() {
            return Err(anyhow!("ffmpeg exited with non-zero status: {status}"));
        }
        Ok(())
    }
}
