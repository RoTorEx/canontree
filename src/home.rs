use flate2::read::GzDecoder;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const MARKER_FILE: &str = ".canontree-install";
pub const DEFAULT_REPO: &str = "RoTorEx/canontree";

/// Resolves active CanonTree home following `personal-cli-distribution`:
/// 1. Nonempty `CANONTREE_HOME` override.
/// 2. Running executable under `<home>/bin/canontree` when `<home>` is `~/.canontree` or carries `.canontree-install`.
/// 3. Fallback to `~/.canontree`.
pub fn resolve_home(exe_override: Option<&Path>) -> PathBuf {
    if let Ok(val) = env::var("CANONTREE_HOME")
        && !val.trim().is_empty()
    {
        return PathBuf::from(val);
    }

    let default_home = user_home().join(".canontree");
    let exe = exe_override
        .map(Path::to_path_buf)
        .or_else(|| env::current_exe().ok())
        .and_then(|p| fs::canonicalize(&p).ok().or(Some(p)));

    if let Some(exe_path) = exe
        && let Some(bin_dir) = exe_path.parent()
        && bin_dir.file_name().and_then(|s| s.to_str()) == Some("bin")
        && let Some(candidate_home) = bin_dir.parent()
    {
        let canon_default =
            fs::canonicalize(&default_home).unwrap_or_else(|_| default_home.clone());
        let canon_cand =
            fs::canonicalize(candidate_home).unwrap_or_else(|_| candidate_home.to_path_buf());
        let marker = candidate_home.join(MARKER_FILE);
        let has_regular_marker = fs::symlink_metadata(&marker)
            .map(|m| m.file_type().is_file())
            .unwrap_or(false);
        if canon_cand == canon_default || has_regular_marker {
            return candidate_home.to_path_buf();
        }
    }

    default_home
}

fn user_home() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

#[derive(Debug, Deserialize)]
struct ReleaseRecord {
    tag_name: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
}

pub fn platform_asset_name() -> Result<&'static str, String> {
    match (env::consts::OS, env::consts::ARCH) {
        ("macos", "aarch64") => Ok("canontree-macos-aarch64.tar.gz"),
        ("macos", "x86_64") => Ok("canontree-macos-x86_64.tar.gz"),
        ("linux", "x86_64") => Ok("canontree-linux-x86_64.tar.gz"),
        ("linux", "aarch64") => Ok("canontree-linux-aarch64.tar.gz"),
        (os, arch) => Err(format!("unsupported platform {os}/{arch}")),
    }
}

pub fn run_update(include_prerelease: bool, verbose: bool) -> Result<String, String> {
    let home = resolve_home(None);
    let repo = env::var("CANONTREE_REPO").unwrap_or_else(|_| DEFAULT_REPO.to_string());
    let asset_name = platform_asset_name()?;

    let release = fetch_target_release(&repo, include_prerelease)?;
    let target_ver = release.tag_name.trim_start_matches('v');
    let bin_path = home.join("bin").join("canontree");

    if verbose {
        eprintln!(
            "canontree update: home={} release={} asset={asset_name}",
            home.display(),
            release.tag_name
        );
    }

    let asset = release
        .assets
        .iter()
        .find(|a| a.name == asset_name)
        .ok_or_else(|| format!("release {} has no asset {asset_name}", release.tag_name))?;

    let tmp = tempfile::tempdir().map_err(|e| format!("tempdir failed: {e}"))?;
    let archive_path = tmp.path().join(asset_name);
    download_url(&asset.browser_download_url, &archive_path)?;

    // Verify SHA-256 against checksums.txt / SHA256SUMS when present in release assets
    if let Some(sum_asset) = release
        .assets
        .iter()
        .find(|a| matches!(a.name.as_str(), "SHA256SUMS" | "checksums.txt"))
    {
        let sum_path = tmp.path().join("SHA256SUMS");
        download_url(&sum_asset.browser_download_url, &sum_path)?;
        verify_sha256(&archive_path, asset_name, &sum_path)?;
    }

    let extracted_bin = extract_binary_from_tar_gz(&archive_path, tmp.path())?;
    fs::create_dir_all(home.join("bin")).map_err(|e| format!("mkdir bin failed: {e}"))?;
    let staged = home.join("bin").join(".canontree.new");
    fs::copy(&extracted_bin, &staged).map_err(|e| format!("stage binary failed: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&staged, fs::Permissions::from_mode(0o755));
    }
    fs::rename(&staged, &bin_path).map_err(|e| format!("replace binary failed: {e}"))?;

    Ok(format!(
        "Updated canontree to {target_ver} at {}",
        bin_path.display()
    ))
}

fn fetch_target_release(repo: &str, include_prerelease: bool) -> Result<ReleaseRecord, String> {
    if let Ok(fixture) = env::var("CANONTREE_RELEASES_JSON") {
        let raw = fs::read_to_string(&fixture)
            .map_err(|e| format!("failed to read fixture {fixture}: {e}"))?;
        let list: Vec<ReleaseRecord> =
            serde_json::from_str(&raw).map_err(|e| format!("invalid fixture JSON: {e}"))?;
        return select_release(list, include_prerelease);
    }

    let url = if include_prerelease {
        format!("https://api.github.com/repos/{repo}/releases")
    } else {
        format!("https://api.github.com/repos/{repo}/releases/latest")
    };
    let tmp = tempfile::NamedTempFile::new().map_err(|e| e.to_string())?;
    download_url(&url, tmp.path())?;
    let raw = fs::read_to_string(tmp.path()).map_err(|e| e.to_string())?;
    if include_prerelease {
        let list: Vec<ReleaseRecord> =
            serde_json::from_str(&raw).map_err(|e| format!("invalid GitHub releases JSON: {e}"))?;
        select_release(list, true)
    } else {
        serde_json::from_str::<ReleaseRecord>(&raw)
            .map_err(|e| format!("no stable GitHub release found ({e})"))
    }
}

fn select_release(
    list: Vec<ReleaseRecord>,
    include_prerelease: bool,
) -> Result<ReleaseRecord, String> {
    list.into_iter()
        .find(|r| !r.draft && (include_prerelease || !r.prerelease))
        .ok_or_else(|| "no matching release available".to_string())
}

fn download_url(url: &str, dest: &Path) -> Result<(), String> {
    if let Some(local) = url.strip_prefix("file://") {
        fs::copy(local, dest).map_err(|e| format!("failed to copy {local}: {e}"))?;
        return Ok(());
    }
    let out = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--max-time",
            "60",
            "-H",
            "User-Agent: canontree-updater",
            "-o",
        ])
        .arg(dest)
        .arg(url)
        .output()
        .map_err(|e| format!("failed to invoke curl: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "download failed for {url}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

fn verify_sha256(file: &Path, asset_name: &str, sums_file: &Path) -> Result<(), String> {
    let sums = fs::read_to_string(sums_file).map_err(|e| e.to_string())?;
    let expected = sums
        .lines()
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            let digest = parts.next()?;
            let name = parts.next()?.trim_start_matches('*');
            let base = Path::new(name).file_name()?.to_str()?;
            (base == asset_name).then(|| digest.to_ascii_lowercase())
        })
        .ok_or_else(|| format!("no checksum entry for {asset_name}"))?;

    let bytes = fs::read(file).map_err(|e| e.to_string())?;
    let actual = format!("{:x}", Sha256::digest(&bytes));
    if actual != expected {
        return Err(format!(
            "SHA-256 mismatch for {asset_name}: expected {expected}, got {actual}"
        ));
    }
    Ok(())
}

fn extract_binary_from_tar_gz(archive: &Path, out_dir: &Path) -> Result<PathBuf, String> {
    // Use system tar after verifying gzip header via flate2 so tar handles entries cleanly without unsafe crates
    let f = fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut gz = GzDecoder::new(f);
    let mut probe = [0u8; 64];
    let _ = gz
        .read(&mut probe)
        .map_err(|e| format!("invalid gzip archive {}: {e}", archive.display()))?;

    let status = Command::new("tar")
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(out_dir)
        .status()
        .map_err(|e| format!("failed to invoke tar: {e}"))?;
    if !status.success() {
        return Err("tar failed extracting release archive".to_string());
    }
    for candidate in [
        out_dir.join("canontree"),
        out_dir.join("bin").join("canontree"),
    ] {
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err("release archive did not contain 'canontree' executable".to_string())
}
