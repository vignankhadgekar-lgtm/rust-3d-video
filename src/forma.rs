use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{anyhow, Context, Result};

/// Evaluates a `.forma` script into a cached `.glb` under `target/forma_cache/<name>.glb`.
///
/// Re-runs `forma eval --strict` only when the cached `.glb` is missing or older than
/// the source `.forma` file.
pub fn compile_forma_to_glb(forma_path: &Path) -> Result<PathBuf> {
    let source_meta = fs::metadata(forma_path).with_context(|| {
        format!(
            "Forma source file not found: {}",
            forma_path.display()
        )
    })?;
    let source_mtime = source_meta.modified().ok();

    let stem = forma_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("forma_part");

    let cache_dir = Path::new("target").join("forma_cache");
    let cached_glb = cache_dir.join(format!("{stem}.glb"));

    if let Ok(cache_meta) = fs::metadata(&cached_glb) {
        if let (Some(src_t), Ok(cache_t)) = (source_mtime, cache_meta.modified()) {
            if cache_t >= src_t {
                return Ok(cached_glb);
            }
        }
    }

    fs::create_dir_all(&cache_dir).with_context(|| {
        format!(
            "Failed to create Forma cache directory {}",
            cache_dir.display()
        )
    })?;

    let mut output = Command::new("forma")
        .arg("eval")
        .arg("--strict")
        .arg("--scene")
        .arg("--out")
        .arg(&cached_glb)
        .arg(forma_path)
        .output()
        .map_err(|err| {
            if err.kind() == ErrorKind::NotFound {
                anyhow!(
                    "Failed to run `forma`: executable not found on PATH. \
                     Ensure `forma` is installed and on PATH (e.g., `source \"$HOME/.cargo/env\"`)."
                )
            } else {
                anyhow!("Failed to spawn `forma` for {}: {err}", forma_path.display())
            }
        })?;

    // Fallback for older `forma` versions that do not support `--scene`
    if !output.status.success() && output.status.code() == Some(2) {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("--scene") {
            output = Command::new("forma")
                .arg("eval")
                .arg("--strict")
                .arg("--out")
                .arg(&cached_glb)
                .arg(forma_path)
                .output()
                .map_err(|err| anyhow!("Failed to spawn `forma` for {}: {err}", forma_path.display()))?;
        }
    }

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(anyhow!(
            "`forma eval --strict` failed for {} (status: {}):\n{}{}",
            forma_path.display(),
            output.status,
            stderr,
            if stdout.is_empty() {
                String::new()
            } else {
                format!("\nstdout:\n{stdout}")
            }
        ));
    }

    Ok(cached_glb)
}
