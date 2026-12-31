//! Managed `llama.cpp` Runtime Installer & Updater (`v0.9.7` / `ADR-038`).
//!
//! Queries GitHub Releases (`/repos/ggml-org/llama.cpp/releases?per_page=10`,
//! accepting `prerelease: true` since official `b*` builds are pre-releases),
//! caches `ETag`, selects Windows x64 assets by `ComputeBackend` (`CUDA 12.4`,
//! `Vulkan`, `CPU AVX2`), caches `cudart` DLLs by SHA-256, verifies asset digests,
//! extracts safely against Zip Slip, runs a bounded smoke test with fallback
//! (`Cuda -> Vulkan -> CpuAvx2`), and activates `<runtime_dir>/active_runtime.json`.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use reqwest::header::{ETAG, IF_NONE_MATCH, RANGE, USER_AGENT};
use serde::{Deserialize, Serialize};
use souls_protocol::{ComputeBackend, RuntimeInstallStatusDto};
use tracing::{info, warn};

use crate::checksum::verify_file_sha256;
use crate::error::InventoryError;

const GITHUB_RELEASES_URL: &str =
    "https://api.github.com/repos/ggml-org/llama.cpp/releases?per_page=10";
const USER_AGENT_STR: &str = "SoulsEngine/0.9.7";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitHubReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitHubReleaseEntry {
    pub tag_name: String,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub assets: Vec<GitHubReleaseAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SelectedRuntimeAsset {
    pub name: String,
    pub download_url: String,
    pub size_bytes: u64,
    pub expected_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LlamaCppReleasePlan {
    pub tag_name: String,
    pub backend: ComputeBackend,
    pub primary_asset: SelectedRuntimeAsset,
    pub cudart_asset: Option<SelectedRuntimeAsset>,
    pub total_download_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ReleaseCacheFile {
    #[serde(default)]
    etag: Option<String>,
    releases: Vec<GitHubReleaseEntry>,
    cached_at_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ActiveRuntimeManifest {
    tag: String,
    backend: String,
    dir: String,
    installed_at_unix: u64,
    #[serde(default)]
    sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CudartCacheMeta {
    sha256: String,
    asset_name: String,
}

fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn parse_digest_sha256(digest: Option<&str>) -> Option<String> {
    let raw = digest?.trim();
    let hex = raw.strip_prefix("sha256:").unwrap_or(raw).trim();
    if hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(hex.to_ascii_lowercase())
    } else {
        None
    }
}

fn parse_build_tag_number(tag: &str) -> u64 {
    tag.trim()
        .strip_prefix('b')
        .unwrap_or(tag.trim())
        .parse::<u64>()
        .unwrap_or(0)
}

/// Selects Windows x64 `llama.cpp` assets for `backend` from a GitHub Releases slice.
#[must_use]
pub fn select_release_assets_for_backend(
    releases: &[GitHubReleaseEntry],
    backend: ComputeBackend,
) -> Option<LlamaCppReleasePlan> {
    let mut eligible: Vec<&GitHubReleaseEntry> = releases
        .iter()
        .filter(|r| !r.draft && parse_build_tag_number(&r.tag_name) > 0)
        .collect();
    eligible.sort_by_key(|r| std::cmp::Reverse(parse_build_tag_number(&r.tag_name)));

    for rel in eligible {
        let primary = match backend {
            ComputeBackend::Cuda => rel
                .assets
                .iter()
                .find(|a| {
                    let l = a.name.to_ascii_lowercase();
                    l.starts_with("llama-") && l.ends_with("-bin-win-cuda-12.4-x64.zip")
                })
                .or_else(|| {
                    rel.assets.iter().find(|a| {
                        let l = a.name.to_ascii_lowercase();
                        l.starts_with("llama-") && l.contains("-bin-win-cuda-12.") && l.ends_with("-x64.zip")
                    })
                }),
            ComputeBackend::Vulkan => rel.assets.iter().find(|a| {
                let l = a.name.to_ascii_lowercase();
                l.starts_with("llama-") && l.ends_with("-bin-win-vulkan-x64.zip")
            }),
            ComputeBackend::CpuAvx2 | ComputeBackend::CpuScalar => rel.assets.iter().find(|a| {
                let l = a.name.to_ascii_lowercase();
                l.starts_with("llama-") && l.ends_with("-bin-win-cpu-x64.zip")
            }),
            ComputeBackend::Rocm | ComputeBackend::OpenVino | ComputeBackend::Sycl => None,
        };

        let Some(prim) = primary else {
            continue;
        };

        let cudart = if backend == ComputeBackend::Cuda {
            rel.assets
                .iter()
                .find(|a| {
                    let l = a.name.to_ascii_lowercase();
                    l.starts_with("cudart-llama-bin-win-cuda-12.4-x64.zip")
                })
                .or_else(|| {
                    rel.assets.iter().find(|a| {
                        let l = a.name.to_ascii_lowercase();
                        l.starts_with("cudart-llama-bin-win-cuda-12.") && l.ends_with("-x64.zip")
                    })
                })
                .map(|c| SelectedRuntimeAsset {
                    name: c.name.clone(),
                    download_url: c.browser_download_url.clone(),
                    size_bytes: c.size,
                    expected_sha256: parse_digest_sha256(c.digest.as_deref()),
                })
        } else {
            None
        };

        let primary_asset = SelectedRuntimeAsset {
            name: prim.name.clone(),
            download_url: prim.browser_download_url.clone(),
            size_bytes: prim.size,
            expected_sha256: parse_digest_sha256(prim.digest.as_deref()),
        };
        let total_download_bytes =
            primary_asset.size_bytes + cudart.as_ref().map(|c| c.size_bytes).unwrap_or(0);

        return Some(LlamaCppReleasePlan {
            tag_name: rel.tag_name.clone(),
            backend,
            primary_asset,
            cudart_asset: cudart,
            total_download_bytes,
        });
    }

    None
}

/// Default hard ceiling for a single extracted ZIP entry (1 GiB).
/// Calibrated above real `llama.cpp` CUDA DLL sizes (e.g., `cublasLt64_*.dll` ~480 MiB).
const MAX_ZIP_ENTRY_BYTES: u64 = 1024 * 1024 * 1024;
/// Default hard ceiling for total extracted bytes across an entire archive (3 GiB).
const MAX_ZIP_TOTAL_BYTES: u64 = 3 * 1024 * 1024 * 1024;
/// Default maximum number of entries permitted in a single runtime archive.
const MAX_ZIP_ENTRIES: usize = 512;
/// Default maximum decompression ratio allowed for entries above `ZIP_RATIO_CHECK_MIN_BYTES`.
const MAX_ZIP_COMPRESSION_RATIO: u64 = 100;
/// Minimum extracted size before compression-ratio enforcement activates (64 KiB),
/// avoiding false positives on tiny text/metadata files.
const ZIP_RATIO_CHECK_MIN_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy)]
struct ZipExtractionLimits {
    max_entry_bytes: u64,
    max_total_bytes: u64,
    max_entries: usize,
    max_compression_ratio: u64,
    ratio_check_min_bytes: u64,
}

impl Default for ZipExtractionLimits {
    fn default() -> Self {
        Self {
            max_entry_bytes: MAX_ZIP_ENTRY_BYTES,
            max_total_bytes: MAX_ZIP_TOTAL_BYTES,
            max_entries: MAX_ZIP_ENTRIES,
            max_compression_ratio: MAX_ZIP_COMPRESSION_RATIO,
            ratio_check_min_bytes: ZIP_RATIO_CHECK_MIN_BYTES,
        }
    }
}

fn rollback_extracted_artifacts(created_files: &[PathBuf], created_dirs: &[PathBuf]) {
    for path in created_files.iter().rev() {
        let _ = fs::remove_file(path);
    }
    for dir in created_dirs.iter().rev() {
        let _ = fs::remove_dir(dir);
    }
}

fn create_dirs_tracked(path: &Path, created_dirs: &mut Vec<PathBuf>) -> Result<(), InventoryError> {
    if path.exists() {
        return Ok(());
    }
    let mut missing = Vec::new();
    let mut cur = Some(path);
    while let Some(p) = cur {
        if p.exists() {
            break;
        }
        missing.push(p.to_path_buf());
        cur = p.parent();
    }
    fs::create_dir_all(path).map_err(|e| {
        InventoryError::CatalogIoError(path.display().to_string(), e.to_string())
    })?;
    for dir in missing.into_iter().rev() {
        created_dirs.push(dir);
    }
    Ok(())
}

/// Safely extracts a ZIP archive into `dest_dir`, blocking Zip Slip path traversal
/// and ZIP bombs via streaming ceilings (per-entry, total, entry count, compression ratio),
/// rolling back only files/directories created during the failed extraction.
pub fn extract_zip_safe(zip_path: &Path, dest_dir: &Path) -> Result<usize, InventoryError> {
    extract_zip_safe_with_limits(zip_path, dest_dir, ZipExtractionLimits::default())
}

fn extract_zip_safe_with_limits(
    zip_path: &Path,
    dest_dir: &Path,
    limits: ZipExtractionLimits,
) -> Result<usize, InventoryError> {
    let mut created_files: Vec<PathBuf> = Vec::new();
    let mut created_dirs: Vec<PathBuf> = Vec::new();

    create_dirs_tracked(dest_dir, &mut created_dirs)?;

    let result = (|| -> Result<usize, InventoryError> {
        let file = File::open(zip_path).map_err(|e| {
            InventoryError::CatalogIoError(zip_path.display().to_string(), e.to_string())
        })?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| {
            InventoryError::DownloadError(
                zip_path.display().to_string(),
                format!("Invalid ZIP archive: {e}"),
            )
        })?;

        if archive.len() > limits.max_entries {
            return Err(InventoryError::DownloadError(
                zip_path.display().to_string(),
                format!(
                    "Blocked ZIP archive with {} entries (ceiling {})",
                    archive.len(),
                    limits.max_entries
                ),
            ));
        }

        let mut extracted = 0usize;
        let mut total_bytes: u64 = 0;
        let mut buf = vec![0u8; 64 * 1024];

        for idx in 0..archive.len() {
            let mut entry = archive.by_index(idx).map_err(|e| {
                InventoryError::DownloadError(
                    zip_path.display().to_string(),
                    format!("ZIP entry error: {e}"),
                )
            })?;
            let Some(rel_path) = entry.enclosed_name() else {
                return Err(InventoryError::DownloadError(
                    entry.name().to_string(),
                    "Blocked unsafe ZIP entry path traversal (Zip Slip)".to_string(),
                ));
            };
            let entry_name = entry.name().to_string();
            let compressed_size = entry.compressed_size();
            let out_path = dest_dir.join(&rel_path);

            if entry.is_dir() {
                create_dirs_tracked(&out_path, &mut created_dirs)?;
                continue;
            }
            if let Some(parent) = out_path.parent() {
                create_dirs_tracked(parent, &mut created_dirs)?;
            }

            let mut out_file = File::create(&out_path).map_err(|e| {
                InventoryError::CatalogIoError(out_path.display().to_string(), e.to_string())
            })?;
            created_files.push(out_path.clone());

            let mut entry_bytes: u64 = 0;
            loop {
                let n = entry.read(&mut buf).map_err(|e| {
                    InventoryError::CatalogIoError(out_path.display().to_string(), e.to_string())
                })?;
                if n == 0 {
                    break;
                }
                entry_bytes = entry_bytes.saturating_add(n as u64);
                total_bytes = total_bytes.saturating_add(n as u64);

                if entry_bytes > limits.max_entry_bytes {
                    return Err(InventoryError::DownloadError(
                        entry_name,
                        format!(
                            "Blocked ZIP entry exceeding per-file limit ({} > {} bytes)",
                            entry_bytes, limits.max_entry_bytes
                        ),
                    ));
                }
                if total_bytes > limits.max_total_bytes {
                    return Err(InventoryError::DownloadError(
                        zip_path.display().to_string(),
                        format!(
                            "Blocked ZIP archive exceeding total uncompressed limit ({} > {} bytes)",
                            total_bytes, limits.max_total_bytes
                        ),
                    ));
                }
                if entry_bytes > limits.ratio_check_min_bytes {
                    let ratio_exceeded = entry_bytes
                        .checked_div(compressed_size)
                        .is_none_or(|ratio| ratio > limits.max_compression_ratio);
                    if ratio_exceeded {
                        return Err(InventoryError::DownloadError(
                            entry_name,
                            format!(
                                "Blocked suspected ZIP bomb: compression ratio exceeded ceiling {}:1 (extracted {} bytes from {} compressed bytes)",
                                limits.max_compression_ratio, entry_bytes, compressed_size
                            ),
                        ));
                    }
                }

                out_file.write_all(&buf[..n]).map_err(|e| {
                    InventoryError::CatalogIoError(out_path.display().to_string(), e.to_string())
                })?;
            }

            extracted += 1;
        }

        Ok(extracted)
    })();

    if result.is_err() {
        rollback_extracted_artifacts(&created_files, &created_dirs);
    }
    result
}

/// Inspects current `llama.cpp` runtime installation status inside `runtime_dir`.
#[must_use]
pub fn get_runtime_status(
    runtime_dir: &Path,
    recommended_backend: ComputeBackend,
) -> RuntimeInstallStatusDto {
    let cudart_cached = runtime_dir
        .join("cudart-cuda-12.4")
        .join("cudart_meta.json")
        .is_file();

    let manifest_path = runtime_dir.join("active_runtime.json");
    if let Ok(raw) = fs::read_to_string(&manifest_path) {
        if let Ok(m) = serde_json::from_str::<ActiveRuntimeManifest>(&raw) {
            let bin = PathBuf::from(&m.dir).join("llama-server.exe");
            let bin_alt = PathBuf::from(&m.dir).join("llama-server");
            let found_bin = if bin.is_file() {
                Some(bin)
            } else if bin_alt.is_file() {
                Some(bin_alt)
            } else {
                None
            };
            if let Some(b) = found_bin {
                return RuntimeInstallStatusDto {
                    installed: true,
                    active_backend: ComputeBackend::parse(&m.backend),
                    recommended_backend,
                    installed_tag: Some(m.tag),
                    binary_path: Some(b.to_string_lossy().to_string()),
                    source: "managed_runtime".to_string(),
                    update_available: None,
                    latest_tag: read_cached_latest_tag(runtime_dir),
                    cudart_cached,
                };
            }
        }
    }

    if let Some(resolved) = souls_inference_runtime::resolve_llama_server_binary() {
        let resolved_str = resolved.to_string_lossy().to_string();
        let lower = resolved_str.to_ascii_lowercase();
        let source = if std::env::var("SOULS_LLAMACPP_BIN_DIR").is_ok() {
            "env_override"
        } else if lower.contains("hermes") {
            "hermes_fallback"
        } else if lower.contains("runtime") {
            "managed_runtime"
        } else {
            "system_path"
        };
        let active_backend = if lower.contains("vulkan") {
            Some(ComputeBackend::Vulkan)
        } else if lower.contains("cpu") {
            Some(ComputeBackend::CpuAvx2)
        } else {
            Some(ComputeBackend::Cuda)
        };
        let installed_tag = resolved
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .and_then(|name| {
                name.split('-').find(|seg| {
                    seg.starts_with('b')
                        && seg[1..].bytes().all(|b| b.is_ascii_digit())
                        && seg.len() > 1
                })
            })
            .map(ToOwned::to_owned);

        return RuntimeInstallStatusDto {
            installed: true,
            active_backend,
            recommended_backend,
            installed_tag,
            binary_path: Some(resolved_str),
            source: source.to_string(),
            update_available: None,
            latest_tag: read_cached_latest_tag(runtime_dir),
            cudart_cached,
        };
    }

    RuntimeInstallStatusDto {
        installed: false,
        active_backend: None,
        recommended_backend,
        installed_tag: None,
        binary_path: None,
        source: "missing".to_string(),
        update_available: None,
        latest_tag: read_cached_latest_tag(runtime_dir),
        cudart_cached,
    }
}

fn read_cached_latest_tag(runtime_dir: &Path) -> Option<String> {
    let cache_path = runtime_dir.join("github_release_cache.json");
    let raw = fs::read_to_string(cache_path).ok()?;
    let cache = serde_json::from_str::<ReleaseCacheFile>(&raw).ok()?;
    cache
        .releases
        .into_iter()
        .filter(|r| !r.draft && parse_build_tag_number(&r.tag_name) > 0)
        .max_by_key(|r| parse_build_tag_number(&r.tag_name))
        .map(|r| r.tag_name)
}

/// Queries GitHub Releases (`/releases?per_page=10`) with ETag cache and builds a release plan.
pub async fn check_latest_runtime_release(
    client: &reqwest::Client,
    runtime_dir: &Path,
    backend: ComputeBackend,
) -> Result<LlamaCppReleasePlan, InventoryError> {
    fs::create_dir_all(runtime_dir).map_err(|e| {
        InventoryError::CatalogIoError(runtime_dir.display().to_string(), e.to_string())
    })?;

    let cache_path = runtime_dir.join("github_release_cache.json");
    let existing_cache = fs::read_to_string(&cache_path)
        .ok()
        .and_then(|s| serde_json::from_str::<ReleaseCacheFile>(&s).ok());

    let mut req = client
        .get(GITHUB_RELEASES_URL)
        .header(USER_AGENT, USER_AGENT_STR);
    if let Some(ref cache) = existing_cache {
        if let Some(ref etag) = cache.etag {
            req = req.header(IF_NONE_MATCH, etag.as_str());
        }
    }

    let releases: Vec<GitHubReleaseEntry> = match req.send().await {
        Ok(resp) if resp.status() == reqwest::StatusCode::NOT_MODIFIED => existing_cache
            .map(|c| c.releases)
            .unwrap_or_default(),
        Ok(resp) if resp.status().is_success() => {
            let etag = resp
                .headers()
                .get(ETAG)
                .and_then(|v| v.to_str().ok())
                .map(ToOwned::to_owned);
            let parsed = resp.json::<Vec<GitHubReleaseEntry>>().await.map_err(|e| {
                InventoryError::DownloadError(
                    "llama.cpp".to_string(),
                    format!("Failed parsing llama.cpp releases JSON: {e}"),
                )
            })?;
            let cache_obj = ReleaseCacheFile {
                etag,
                releases: parsed.clone(),
                cached_at_unix: unix_now_secs(),
            };
            if let Ok(json_str) = serde_json::to_string_pretty(&cache_obj) {
                let _ = fs::write(&cache_path, json_str.replace("\r\n", "\n"));
            }
            parsed
        }
        Ok(resp) => {
            let status = resp.status();
            if let Some(cache) = existing_cache {
                warn!("GitHub API returned {status}; using cached llama.cpp release metadata");
                cache.releases
            } else {
                return Err(InventoryError::DownloadError(
                    "llama.cpp".to_string(),
                    format!("GitHub Releases API returned HTTP {status}"),
                ));
            }
        }
        Err(e) => {
            if let Some(cache) = existing_cache {
                warn!("GitHub API request failed ({e}); using cached llama.cpp release metadata");
                cache.releases
            } else {
                return Err(InventoryError::DownloadError(
                    "llama.cpp".to_string(),
                    format!("Failed querying llama.cpp releases: {e}"),
                ));
            }
        }
    };

    select_release_assets_for_backend(&releases, backend).ok_or_else(|| {
        InventoryError::DownloadError(
            "llama.cpp".to_string(),
            format!("No Windows x64 llama.cpp release asset found for backend {backend}"),
        )
    })
}

/// Downloads a file with HTTP Range `.part` resume and strict SHA-256 verification.
async fn download_and_verify_asset(
    client: &reqwest::Client,
    asset: &SelectedRuntimeAsset,
    dest_file: &Path,
) -> Result<(), InventoryError> {
    let part_path = dest_file.with_extension("zip.part");
    if let Some(parent) = dest_file.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            InventoryError::CatalogIoError(parent.display().to_string(), e.to_string())
        })?;
    }

    if dest_file.is_file() {
        if let Some(ref expected) = asset.expected_sha256 {
            if verify_file_sha256(dest_file, expected).is_ok() {
                return Ok(());
            }
            let _ = fs::remove_file(dest_file);
        }
    }

    let existing_bytes = fs::metadata(&part_path).map(|m| m.len()).unwrap_or(0);
    let mut req = client
        .get(&asset.download_url)
        .header(USER_AGENT, USER_AGENT_STR);
    if existing_bytes > 0 {
        req = req.header(RANGE, format!("bytes={existing_bytes}-"));
    }

    let mut resp = req.send().await.map_err(|e| {
        InventoryError::DownloadError(asset.name.clone(), format!("HTTP error: {e}"))
    })?;
    let status = resp.status();
    let is_partial = status == reqwest::StatusCode::PARTIAL_CONTENT;
    if !is_partial && !status.is_success() {
        return Err(InventoryError::DownloadError(
            asset.name.clone(),
            format!("Server returned HTTP {status}"),
        ));
    }

    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(is_partial)
        .truncate(!is_partial)
        .write(true)
        .open(&part_path)
        .map_err(|e| {
            InventoryError::CatalogIoError(part_path.display().to_string(), e.to_string())
        })?;

    while let Some(chunk) = resp.chunk().await.map_err(|e| {
        InventoryError::DownloadError(asset.name.clone(), format!("Stream read error: {e}"))
    })? {
        file.write_all(&chunk).map_err(|e| {
            InventoryError::CatalogIoError(part_path.display().to_string(), e.to_string())
        })?;
    }
    file.flush().map_err(|e| {
        InventoryError::CatalogIoError(part_path.display().to_string(), e.to_string())
    })?;
    drop(file);

    if let Some(ref expected) = asset.expected_sha256 {
        verify_file_sha256(&part_path, expected)?;
    }

    if dest_file.exists() {
        let _ = fs::remove_file(dest_file);
    }
    fs::rename(&part_path, dest_file).map_err(|e| {
        InventoryError::CatalogIoError(dest_file.display().to_string(), e.to_string())
    })?;

    Ok(())
}

/// Runs a bounded `llama-server.exe --version` smoke test (`Stdio::null()`, 10s timeout).
pub fn run_runtime_smoke_test(install_dir: &Path) -> Result<String, InventoryError> {
    let server_bin = install_dir.join("llama-server.exe");
    if !server_bin.is_file() {
        return Err(InventoryError::DownloadError(
            install_dir.display().to_string(),
            "llama-server.exe missing after extraction".to_string(),
        ));
    }

    let mut cmd = Command::new(&server_bin);
    cmd.arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }

    let mut child = cmd.spawn().map_err(|e| {
        InventoryError::DownloadError(
            server_bin.display().to_string(),
            format!("Failed spawning llama-server smoke test: {e}"),
        )
    })?;

    let out_handle = child.stdout.take().map(|mut out| {
        std::thread::spawn(move || {
            let mut s = String::new();
            let _ = out.read_to_string(&mut s);
            s
        })
    });
    let err_handle = child.stderr.take().map(|mut err| {
        std::thread::spawn(move || {
            let mut s = String::new();
            let _ = err.read_to_string(&mut s);
            s
        })
    });

    let deadline = Duration::from_secs(10);
    let started = Instant::now();
    let mut exited = None;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                exited = Some(status);
                break;
            }
            Ok(None) => {
                if started.elapsed() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }

    let stdout = out_handle.and_then(|h| h.join().ok()).unwrap_or_default();
    let stderr = err_handle.and_then(|h| h.join().ok()).unwrap_or_default();

    match exited {
        Some(st) if st.success() => Ok(format!("{stdout} {stderr}").trim().to_string()),
        Some(st) => Err(InventoryError::DownloadError(
            server_bin.display().to_string(),
            format!("llama-server --version failed ({st}): {}", stderr.trim()),
        )),
        None => Err(InventoryError::DownloadError(
            server_bin.display().to_string(),
            "llama-server --version timed out after 10s".to_string(),
        )),
    }
}

fn copy_dir_files_flat(src: &Path, dst: &Path) -> Result<(), InventoryError> {
    let entries = fs::read_dir(src).map_err(|e| {
        InventoryError::CatalogIoError(src.display().to_string(), e.to_string())
    })?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if let Some(name) = p.file_name() {
                let target = dst.join(name);
                if !target.exists() {
                    fs::copy(&p, &target).map_err(|e| {
                        InventoryError::CatalogIoError(target.display().to_string(), e.to_string())
                    })?;
                }
            }
        }
    }
    Ok(())
}

/// Installs `llama.cpp` for `preferred_backend` into `runtime_dir` with SHA-256 verification,
/// `cudart` caching, Zip Slip protection, and automatic fallback (`Cuda -> Vulkan -> CpuAvx2`).
pub async fn install_runtime_with_fallback(
    client: &reqwest::Client,
    runtime_dir: &Path,
    preferred_backend: ComputeBackend,
) -> Result<RuntimeInstallStatusDto, InventoryError> {
    let fallback_chain: Vec<ComputeBackend> = match preferred_backend {
        ComputeBackend::Cuda => vec![
            ComputeBackend::Cuda,
            ComputeBackend::Vulkan,
            ComputeBackend::CpuAvx2,
        ],
        ComputeBackend::Vulkan => vec![ComputeBackend::Vulkan, ComputeBackend::CpuAvx2],
        _ => vec![ComputeBackend::CpuAvx2],
    };

    let mut last_err = None;
    for backend in fallback_chain {
        match install_single_backend(client, runtime_dir, backend).await {
            Ok(status) => return Ok(status),
            Err(err) => {
                warn!("llama.cpp install/smoke test failed for {backend}: {err}");
                last_err = Some(err);
            }
        }
    }

    Err(last_err.unwrap_or_else(|| {
        InventoryError::DownloadError(
            "llama.cpp".to_string(),
            "All backend installation attempts failed".to_string(),
        )
    }))
}

async fn install_single_backend(
    client: &reqwest::Client,
    runtime_dir: &Path,
    backend: ComputeBackend,
) -> Result<RuntimeInstallStatusDto, InventoryError> {
    let plan = check_latest_runtime_release(client, runtime_dir, backend).await?;
    let install_dir = runtime_dir.join(format!("llamacpp-{}-{}", backend.as_str(), plan.tag_name));
    let archives_dir = runtime_dir.join("archives");

    let primary_zip = archives_dir.join(&plan.primary_asset.name);
    download_and_verify_asset(client, &plan.primary_asset, &primary_zip).await?;
    extract_zip_safe(&primary_zip, &install_dir)?;

    if let Some(ref cudart) = plan.cudart_asset {
        let cudart_cache_dir = runtime_dir.join("cudart-cuda-12.4");
        let meta_path = cudart_cache_dir.join("cudart_meta.json");
        let cached_matches = fs::read_to_string(&meta_path)
            .ok()
            .and_then(|s| serde_json::from_str::<CudartCacheMeta>(&s).ok())
            .is_some_and(|meta| {
                cudart
                    .expected_sha256
                    .as_ref()
                    .is_some_and(|exp| meta.sha256.eq_ignore_ascii_case(exp))
            });

        if !cached_matches {
            let cudart_zip = archives_dir.join(&cudart.name);
            download_and_verify_asset(client, cudart, &cudart_zip).await?;
            extract_zip_safe(&cudart_zip, &cudart_cache_dir)?;
            if let Some(ref sha) = cudart.expected_sha256 {
                let meta = CudartCacheMeta {
                    sha256: sha.clone(),
                    asset_name: cudart.name.clone(),
                };
                if let Ok(json_str) = serde_json::to_string_pretty(&meta) {
                    let _ = fs::write(&meta_path, json_str.replace("\r\n", "\n"));
                }
            }
            let _ = fs::remove_file(&cudart_zip);
        } else {
            info!("Reusing cached CUDA runtime DLLs (SHA-256 unchanged)");
        }
        copy_dir_files_flat(&cudart_cache_dir, &install_dir)?;
    }

    let _ = fs::remove_file(&primary_zip);
    run_runtime_smoke_test(&install_dir)?;

    let active_manifest = ActiveRuntimeManifest {
        tag: plan.tag_name.clone(),
        backend: backend.as_str().to_string(),
        dir: install_dir.to_string_lossy().to_string(),
        installed_at_unix: unix_now_secs(),
        sha256: plan.primary_asset.expected_sha256.clone(),
    };
    let active_path = runtime_dir.join("active_runtime.json");
    let tmp_path = runtime_dir.join("active_runtime.json.tmp");
    let json_str = serde_json::to_string_pretty(&active_manifest)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    fs::write(&tmp_path, json_str.as_bytes()).map_err(|e| {
        InventoryError::CatalogIoError(tmp_path.display().to_string(), e.to_string())
    })?;
    if active_path.exists() {
        let _ = fs::remove_file(&active_path);
    }
    fs::rename(&tmp_path, &active_path).map_err(|e| {
        InventoryError::CatalogIoError(active_path.display().to_string(), e.to_string())
    })?;

    Ok(get_runtime_status(runtime_dir, backend))
}

/// Throughput measurement captured during a bracketed `llama-bench` A/B run.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RuntimeAbMeasurement {
    /// Median prompt-processing throughput in tokens/sec.
    pub prefill_tps: f64,
    /// Median token-generation throughput in tokens/sec.
    pub decode_tps: f64,
}

/// Thresholds governing deterministic A/B qualification of a candidate `llama.cpp` runtime.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RuntimeAbQualificationConfig {
    /// Maximum allowed drift (%) between control runs before/after the candidate run.
    pub max_control_drift_pct: f64,
    /// Maximum allowed decode (`tg`) regression (%) against the mean control baseline.
    pub max_decode_regression_pct: f64,
    /// Maximum allowed prefill (`pp`) regression (%) against the mean control baseline.
    pub max_prefill_regression_pct: f64,
}

impl Default for RuntimeAbQualificationConfig {
    fn default() -> Self {
        Self {
            max_control_drift_pct: 5.0,
            max_decode_regression_pct: 3.0,
            max_prefill_regression_pct: 3.0,
        }
    }
}

/// Deterministic qualification verdict for a candidate `llama.cpp` build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuntimeAbVerdict {
    Qualified,
    RejectedPrefillRegression,
    RejectedDecodeRegression,
    InvalidControlDrift,
    InvalidMeasurement,
}

/// Evaluates a bracketed (`ctl_before -> candidate -> ctl_after`) `llama.cpp` runtime A/B run.
#[must_use]
pub fn evaluate_runtime_ab_qualification(
    ctl_before: &RuntimeAbMeasurement,
    candidate: &RuntimeAbMeasurement,
    ctl_after: &RuntimeAbMeasurement,
    cfg: &RuntimeAbQualificationConfig,
) -> RuntimeAbVerdict {
    let valid = |m: &RuntimeAbMeasurement| {
        m.prefill_tps.is_finite()
            && m.decode_tps.is_finite()
            && m.prefill_tps > 0.0
            && m.decode_tps > 0.0
    };
    if !valid(ctl_before) || !valid(candidate) || !valid(ctl_after) {
        return RuntimeAbVerdict::InvalidMeasurement;
    }

    let pp_drift_pct =
        ((ctl_after.prefill_tps - ctl_before.prefill_tps).abs() / ctl_before.prefill_tps) * 100.0;
    let tg_drift_pct =
        ((ctl_after.decode_tps - ctl_before.decode_tps).abs() / ctl_before.decode_tps) * 100.0;
    if pp_drift_pct > cfg.max_control_drift_pct || tg_drift_pct > cfg.max_control_drift_pct {
        return RuntimeAbVerdict::InvalidControlDrift;
    }

    let mean_pp = (ctl_before.prefill_tps + ctl_after.prefill_tps) * 0.5;
    let mean_tg = (ctl_before.decode_tps + ctl_after.decode_tps) * 0.5;
    let pp_regression_pct = ((mean_pp - candidate.prefill_tps) / mean_pp) * 100.0;
    let tg_regression_pct = ((mean_tg - candidate.decode_tps) / mean_tg) * 100.0;

    if tg_regression_pct > cfg.max_decode_regression_pct {
        return RuntimeAbVerdict::RejectedDecodeRegression;
    }
    if pp_regression_pct > cfg.max_prefill_regression_pct {
        return RuntimeAbVerdict::RejectedPrefillRegression;
    }

    RuntimeAbVerdict::Qualified
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;

    #[test]
    fn test_select_release_assets_handles_prerelease_b_tags_and_cudart() {
        let fixture = r#"[
          {
            "tag_name": "v1.1.1",
            "prerelease": false,
            "draft": false,
            "assets": []
          },
          {
            "tag_name": "b13047",
            "prerelease": true,
            "draft": false,
            "assets": [
              {
                "name": "cudart-llama-bin-win-cuda-12.4-x64.zip",
                "browser_download_url": "https://example.invalid/cudart.zip",
                "size": 391443627,
                "digest": "sha256:8c79a9b226de4b3cacfd1f83d24f962d0773be79f1e7b75c6af4ded700000001"
              },
              {
                "name": "llama-b13047-bin-win-cuda-12.4-x64.zip",
                "browser_download_url": "https://example.invalid/cuda.zip",
                "size": 376891814,
                "digest": "sha256:db6731b74988a9ad8259bcbd330654349f04fe8a554e173f9e2311ad00000002"
              },
              {
                "name": "llama-b13047-bin-win-vulkan-x64.zip",
                "browser_download_url": "https://example.invalid/vulkan.zip",
                "size": 38685366,
                "digest": "sha256:c9612fcf6c8ef4f7c641c3c4a1da34e0b96291f1c90bd972e61b312e00000003"
              },
              {
                "name": "llama-b13047-bin-win-cpu-x64.zip",
                "browser_download_url": "https://example.invalid/cpu.zip",
                "size": 25634510,
                "digest": "sha256:587b1503d51207a9f211cba303e28edb8aaa95b22dff1e48e3a7a94000000004"
              }
            ]
          }
        ]"#;

        let releases: Vec<GitHubReleaseEntry> = serde_json::from_str(fixture).expect("parse fixture");

        let cuda = select_release_assets_for_backend(&releases, ComputeBackend::Cuda).expect("cuda plan");
        assert_eq!(cuda.tag_name, "b13047");
        assert!(cuda.cudart_asset.is_some());
        assert_eq!(cuda.primary_asset.expected_sha256.as_deref(), Some("db6731b74988a9ad8259bcbd330654349f04fe8a554e173f9e2311ad00000002"));

        let vulkan = select_release_assets_for_backend(&releases, ComputeBackend::Vulkan).expect("vulkan plan");
        assert_eq!(vulkan.tag_name, "b13047");
        assert!(vulkan.cudart_asset.is_none());
        assert_eq!(vulkan.primary_asset.name, "llama-b13047-bin-win-vulkan-x64.zip");

        let cpu = select_release_assets_for_backend(&releases, ComputeBackend::CpuAvx2).expect("cpu plan");
        assert_eq!(cpu.primary_asset.name, "llama-b13047-bin-win-cpu-x64.zip");
    }

    #[test]
    fn test_extract_zip_safe_blocks_zip_slip_and_extracts_valid() {
        let dir = tempdir().expect("tempdir");

        // 1. Valid ZIP extraction
        let valid_zip_path = dir.path().join("valid.zip");
        {
            let f = File::create(&valid_zip_path).expect("create valid zip");
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("llama-server.exe", opts).expect("start entry");
            zw.write_all(b"MZ-stub").expect("write entry");
            zw.finish().expect("finish zip");
        }
        let out_valid = dir.path().join("out_valid");
        let count = extract_zip_safe(&valid_zip_path, &out_valid).expect("extract valid");
        assert_eq!(count, 1);
        assert!(out_valid.join("llama-server.exe").is_file());

        // 2. Malicious Zip Slip entry must fail closed
        let evil_zip_path = dir.path().join("evil.zip");
        {
            let f = File::create(&evil_zip_path).expect("create evil zip");
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("../escape.txt", opts).expect("start evil entry");
            zw.write_all(b"pwn").expect("write evil");
            zw.finish().expect("finish evil");
        }
        let out_evil = dir.path().join("out_evil");
        assert!(extract_zip_safe(&evil_zip_path, &out_evil).is_err());
        assert!(!dir.path().join("escape.txt").exists());
    }

    #[test]
    fn test_extract_zip_safe_blocks_bombs_and_rolls_back_created_files() {
        let dir = tempdir().expect("tempdir");

        // 1. Entry count exceeded must fail closed without creating files
        let many_zip = dir.path().join("many.zip");
        {
            let f = File::create(&many_zip).expect("create many zip");
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            for i in 0..3 {
                zw.start_file(format!("f{i}.bin"), opts).expect("start entry");
                zw.write_all(b"ok").expect("write entry");
            }
            zw.finish().expect("finish many zip");
        }
        let out_many = dir.path().join("out_many");
        fs::create_dir_all(&out_many).expect("precreate dir");
        let keep_marker = out_many.join("keep.txt");
        fs::write(&keep_marker, b"preexisting").expect("write marker");
        let res = extract_zip_safe_with_limits(
            &many_zip,
            &out_many,
            ZipExtractionLimits {
                max_entries: 2,
                ..ZipExtractionLimits::default()
            },
        );
        assert!(res.is_err());
        assert!(keep_marker.is_file(), "pre-existing file must not be removed");

        // 2. Per-entry size exceeded rolls back earlier extracted files
        let entry_zip = dir.path().join("entry_big.zip");
        {
            let f = File::create(&entry_zip).expect("create entry_big zip");
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            zw.start_file("first.bin", opts).expect("start first");
            zw.write_all(b"small").expect("write first");
            zw.start_file("second.bin", opts).expect("start second");
            zw.write_all(&vec![b'A'; 4096]).expect("write second");
            zw.finish().expect("finish entry_big zip");
        }
        let out_entry = dir.path().join("out_entry");
        let res = extract_zip_safe_with_limits(
            &entry_zip,
            &out_entry,
            ZipExtractionLimits {
                max_entry_bytes: 1024,
                ..ZipExtractionLimits::default()
            },
        );
        assert!(res.is_err());
        assert!(!out_entry.join("first.bin").exists());
        assert!(!out_entry.join("second.bin").exists());

        // 3. Total uncompressed size exceeded rolls back earlier extracted files
        let total_zip = dir.path().join("total_big.zip");
        {
            let f = File::create(&total_zip).expect("create total_big zip");
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            zw.start_file("a.bin", opts).expect("start a");
            zw.write_all(&vec![b'X'; 600]).expect("write a");
            zw.start_file("b.bin", opts).expect("start b");
            zw.write_all(&vec![b'Y'; 600]).expect("write b");
            zw.finish().expect("finish total_big zip");
        }
        let out_total = dir.path().join("out_total");
        let res = extract_zip_safe_with_limits(
            &total_zip,
            &out_total,
            ZipExtractionLimits {
                max_entry_bytes: 1024,
                max_total_bytes: 1000,
                ..ZipExtractionLimits::default()
            },
        );
        assert!(res.is_err());
        assert!(!out_total.join("a.bin").exists());
        assert!(!out_total.join("b.bin").exists());

        // 4. Compression ratio bomb (zeros compressed with Deflate) must fail closed
        let bomb_zip = dir.path().join("bomb.zip");
        {
            let f = File::create(&bomb_zip).expect("create bomb zip");
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zw.start_file("zeros.bin", opts).expect("start zeros");
            zw.write_all(&vec![0u8; 256 * 1024]).expect("write zeros");
            zw.finish().expect("finish bomb zip");
        }
        let out_bomb = dir.path().join("out_bomb");
        let res = extract_zip_safe(&bomb_zip, &out_bomb);
        assert!(res.is_err(), "high-ratio deflate bomb must be rejected");
        assert!(!out_bomb.join("zeros.bin").exists());
    }

    #[test]
    fn test_runtime_ab_qualification_verdicts() {
        let cfg = RuntimeAbQualificationConfig::default();
        let ctl_before = RuntimeAbMeasurement {
            prefill_tps: 4042.58,
            decode_tps: 135.33,
        };
        let ctl_after = RuntimeAbMeasurement {
            prefill_tps: 4085.44,
            decode_tps: 132.68,
        };

        // 1. Qualified b12969 build
        let cand_ok = RuntimeAbMeasurement {
            prefill_tps: 4037.80,
            decode_tps: 136.66,
        };
        assert_eq!(
            evaluate_runtime_ab_qualification(&ctl_before, &cand_ok, &ctl_after, &cfg),
            RuntimeAbVerdict::Qualified
        );

        // 2. Rejected decode regression (> 3%)
        let cand_slow_decode = RuntimeAbMeasurement {
            prefill_tps: 4050.0,
            decode_tps: 120.0,
        };
        assert_eq!(
            evaluate_runtime_ab_qualification(&ctl_before, &cand_slow_decode, &ctl_after, &cfg),
            RuntimeAbVerdict::RejectedDecodeRegression
        );

        // 3. Rejected prefill regression (> 3%, e.g. b13269 -44% LFM3 prefill)
        let cand_slow_prefill = RuntimeAbMeasurement {
            prefill_tps: 2257.99,
            decode_tps: 132.12,
        };
        assert_eq!(
            evaluate_runtime_ab_qualification(&ctl_before, &cand_slow_prefill, &ctl_after, &cfg),
            RuntimeAbVerdict::RejectedPrefillRegression
        );

        // 4. Invalid control drift (> 5%) and invalid measurement
        let noisy_after = RuntimeAbMeasurement {
            prefill_tps: 3500.0,
            decode_tps: 110.0,
        };
        assert_eq!(
            evaluate_runtime_ab_qualification(&ctl_before, &cand_ok, &noisy_after, &cfg),
            RuntimeAbVerdict::InvalidControlDrift
        );
        let invalid = RuntimeAbMeasurement {
            prefill_tps: 0.0,
            decode_tps: 130.0,
        };
        assert_eq!(
            evaluate_runtime_ab_qualification(&ctl_before, &invalid, &ctl_after, &cfg),
            RuntimeAbVerdict::InvalidMeasurement
        );
    }
}
