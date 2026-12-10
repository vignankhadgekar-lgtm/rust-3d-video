use std::env;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{anyhow, Context, Result};

fn is_executable_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(path) {
            return meta.permissions().mode() & 0o111 != 0;
        }
        false
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn find_on_path(bin_name: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(bin_name);
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
        #[cfg(windows)]
        {
            let exe_candidate = dir.join(format!("{bin_name}.exe"));
            if is_executable_file(&exe_candidate) {
                return Some(exe_candidate);
            }
        }
    }
    None
}

fn find_in_cargo_bin(bin_name: &str) -> Option<PathBuf> {
    let home = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE"))?;
    let cargo_bin = PathBuf::from(home).join(".cargo").join("bin");
    let candidate = cargo_bin.join(bin_name);
    if is_executable_file(&candidate) {
        return Some(candidate);
    }
    #[cfg(windows)]
    {
        let exe_candidate = cargo_bin.join(format!("{bin_name}.exe"));
        if is_executable_file(&exe_candidate) {
            return Some(exe_candidate);
        }
    }
    None
}

/// Auto-detects the Sculta/Forma CLI binary in priority order:
/// 1. `SCULTA_BIN` environment variable
/// 2. `FORMA_BIN` environment variable
/// 3. `sculta` on `PATH`
/// 4. `forma` on `PATH`
/// 5. `~/.cargo/bin/sculta`
/// 6. `~/.cargo/bin/forma`
pub fn detect_sculta_or_forma_cli() -> Result<PathBuf> {
    for env_key in ["SCULTA_BIN", "FORMA_BIN"] {
        if let Some(val) = env::var_os(env_key) {
            if !val.is_empty() {
                return Ok(PathBuf::from(val));
            }
        }
    }

    if let Some(path) = find_on_path("sculta") {
        return Ok(path);
    }
    if let Some(path) = find_on_path("forma") {
        return Ok(path);
    }
    if let Some(path) = find_in_cargo_bin("sculta") {
        return Ok(path);
    }
    if let Some(path) = find_in_cargo_bin("forma") {
        return Ok(path);
    }

    Err(anyhow!(
        "Neither `sculta` nor `forma` CLI was found. Checked SCULTA_BIN, FORMA_BIN, PATH, \
         ~/.cargo/bin/sculta, and ~/.cargo/bin/forma."
    ))
}

/// Evaluates a `.sculta` or `.forma` script into a cached `.glb` under `target/forma_cache/<name>.glb`.
///
/// Invokes the detected CLI strictly as an external process (`eval --strict --scene --out <cache>.glb`),
/// re-running only when the cached `.glb` is missing or older than the source file.
pub fn compile_forma_to_glb(source_path: &Path) -> Result<PathBuf> {
    let source_meta = fs::metadata(source_path).with_context(|| {
        format!(
            "Sculta/Forma source file not found: {}",
            source_path.display()
        )
    })?;
    let source_mtime = source_meta.modified().ok();

    let stem = source_path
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
            "Failed to create Forma/Sculta cache directory {}",
            cache_dir.display()
        )
    })?;

    let cli_bin = detect_sculta_or_forma_cli()?;
    let cli_display = cli_bin.display().to_string();

    let mut output = Command::new(&cli_bin)
        .arg("eval")
        .arg("--strict")
        .arg("--scene")
        .arg("--out")
        .arg(&cached_glb)
        .arg(source_path)
        .output()
        .map_err(|err| {
            if err.kind() == ErrorKind::NotFound {
                anyhow!(
                    "Failed to run `{cli_display}`: executable not found. \
                     Set SCULTA_BIN/FORMA_BIN or ensure `sculta`/`forma` is on PATH."
                )
            } else {
                anyhow!(
                    "Failed to spawn `{cli_display}` for {}: {err}",
                    source_path.display()
                )
            }
        })?;

    // Fallback for older CLI versions that do not support `--scene`
    if !output.status.success() && output.status.code() == Some(2) {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("--scene") {
            output = Command::new(&cli_bin)
                .arg("eval")
                .arg("--strict")
                .arg("--out")
                .arg(&cached_glb)
                .arg(source_path)
                .output()
                .map_err(|err| {
                    anyhow!(
                        "Failed to spawn `{cli_display}` for {}: {err}",
                        source_path.display()
                    )
                })?;
        }
    }

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(anyhow!(
            "`{cli_display} eval --strict` failed for {} (status: {}):\n{}{}",
            source_path.display(),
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
