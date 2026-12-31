//! Bare-metal filesystem primitives and adaptive Windows ReFS/NTFS support.
//!
//! Provides zero-copy copy-on-write cloning on Windows 11 ReFS volumes using
//! `FSCTL_DUPLICATE_EXTENTS_TO_FILE` via `windows-sys 0.61`, with automatic NTFS
//! volume detection and canonical workspace/data-dir path confinement (`ADR-038`).

use std::path::{Path, PathBuf};
use crate::error::CoreError;

#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
#[cfg(windows)]
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
};
#[cfg(windows)]
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetDiskFreeSpaceW, GetFileInformationByHandle, GetFileSizeEx,
    GetVolumeInformationW, SetEndOfFile, SetFilePointerEx, BY_HANDLE_FILE_INFORMATION,
    CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_REPARSE_POINT, FILE_BEGIN,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
#[cfg(windows)]
use windows_sys::Win32::System::IO::DeviceIoControl;
#[cfg(windows)]
use windows_sys::Win32::System::Ioctl::{
    DUPLICATE_EXTENTS_DATA, FSCTL_DUPLICATE_EXTENTS_TO_FILE,
};

/// Returns the configured or detected Souls Engine workspace root (`crate::paths::workspace_root`).
pub fn get_workspace_root() -> PathBuf {
    crate::paths::workspace_root()
}

#[derive(Debug, Clone)]
struct LexicalPath {
    prefix_upper: String,
    has_root: bool,
    segments: Vec<String>,
    normalized: PathBuf,
}

fn check_forbidden_path_tokens(raw: &str) -> Result<(), CoreError> {
    if raw.is_empty() {
        return Err(CoreError::RefsPathLeakViolation("Empty path provided".to_string()));
    }
    if raw.contains('\0') {
        return Err(CoreError::RefsPathLeakViolation(
            "Null byte detected in path".to_string(),
        ));
    }
    let lower = raw.to_ascii_lowercase();
    if lower.contains("%appdata%")
        || lower.contains("%localappdata%")
        || lower.contains("/temp/")
        || lower.contains("\\temp\\")
    {
        return Err(CoreError::RefsPathLeakViolation(format!(
            "Forbidden environment/temp path sequence detected: '{raw}'"
        )));
    }
    Ok(())
}

fn normalize_lexical_path(path: &Path) -> Result<LexicalPath, CoreError> {
    let raw = path.to_string_lossy();
    let trimmed = raw.trim();
    check_forbidden_path_tokens(trimmed)?;

    let unified = trimmed.replace('/', "\\");
    let stripped = unified.strip_prefix("\\\\?\\").unwrap_or(&unified);

    let mut prefix_upper = String::new();
    let mut has_root = false;
    let mut segments: Vec<String> = Vec::new();

    for comp in Path::new(stripped).components() {
        match comp {
            std::path::Component::Prefix(p) => {
                prefix_upper = p.as_os_str().to_string_lossy().to_uppercase();
            }
            std::path::Component::RootDir => {
                has_root = true;
            }
            std::path::Component::CurDir => {}
            std::path::Component::Normal(seg) => {
                let s = seg.to_string_lossy().into_owned();
                if !s.is_empty() {
                    segments.push(s);
                }
            }
            std::path::Component::ParentDir => {
                if segments.pop().is_none() {
                    return Err(CoreError::RefsPathLeakViolation(format!(
                        "Path traversal escapes root boundary: '{trimmed}'"
                    )));
                }
            }
        }
    }

    let mut normalized = PathBuf::new();
    if !prefix_upper.is_empty() {
        if has_root {
            normalized.push(format!("{prefix_upper}\\"));
        } else {
            normalized.push(&prefix_upper);
        }
    } else if has_root {
        normalized.push("\\");
    }
    for seg in &segments {
        normalized.push(seg);
    }

    Ok(LexicalPath {
        prefix_upper,
        has_root,
        segments,
        normalized,
    })
}

fn is_component_contained(candidate: &LexicalPath, root: &LexicalPath) -> bool {
    if candidate.prefix_upper != root.prefix_upper || candidate.has_root != root.has_root {
        return false;
    }
    if candidate.segments.len() < root.segments.len() {
        return false;
    }
    candidate.segments[..root.segments.len()]
        .iter()
        .zip(root.segments.iter())
        .all(|(a, b)| a.eq_ignore_ascii_case(b))
}

/// Resolve e normaliza um caminho fornecido para um caminho absoluto dentro dos limites do workspace.
///
/// - Se o caminho for relativo (ex: `"Cargo.toml"` ou `"crates/souls_protocol/src/dto.rs"`),
///   ele é ancorado automaticamente no `get_workspace_root()`.
/// - Aplica normalização léxica estrita de componentes (`ParentDir`, separadores mistos `/` e `\`)
///   e exige contenção por componentes dentro de `get_workspace_root()`.
/// - Garante conformidade de segurança via `validate_refs_path`.
pub fn resolve_workspace_path<P: AsRef<Path>>(candidate: P) -> Result<PathBuf, CoreError> {
    let p_str = candidate.as_ref().to_string_lossy();
    let trimmed = p_str.trim();
    check_forbidden_path_tokens(trimmed)?;

    let unified = trimmed.replace('/', "\\");
    let stripped = unified.strip_prefix("\\\\?\\").unwrap_or(&unified);
    let candidate_path = Path::new(stripped);

    let ws_root_lex = normalize_lexical_path(&get_workspace_root())?;
    let raw_joined = if candidate_path.is_absolute() {
        PathBuf::from(stripped)
    } else {
        ws_root_lex.normalized.join(stripped)
    };

    let resolved_lex = normalize_lexical_path(&raw_joined)?;
    if !is_component_contained(&resolved_lex, &ws_root_lex) {
        return Err(CoreError::RefsPathLeakViolation(format!(
            "Workspace confinement violation: '{}' escapes '{}'",
            resolved_lex.normalized.display(),
            ws_root_lex.normalized.display()
        )));
    }

    validate_refs_path(&resolved_lex.normalized)?;
    Ok(resolved_lex.normalized)
}

fn validate_against_canonical_roots(
    path: &Path,
    workspace_root: &Path,
    data_dir: &Path,
) -> Result<(), CoreError> {
    let lex = normalize_lexical_path(path)?;
    let ws_root_lex = normalize_lexical_path(workspace_root)?;
    if is_component_contained(&lex, &ws_root_lex) {
        return Ok(());
    }

    let data_dir_lex = normalize_lexical_path(data_dir)?;
    if is_component_contained(&lex, &data_dir_lex) {
        return Ok(());
    }

    Err(CoreError::RefsPathLeakViolation(format!(
        "Access violation: path '{}' escapes canonical workspace ('{}') and data ('{}') boundaries",
        path.display(),
        ws_root_lex.normalized.display(),
        data_dir_lex.normalized.display()
    )))
}

/// Validates that a path is contained component-wise within the active workspace root
/// or canonical Souls Engine data directory (`ADR-038`).
pub fn validate_canonical_path(path: &Path) -> Result<(), CoreError> {
    validate_against_canonical_roots(path, &crate::paths::workspace_root(), &crate::paths::data_dir())
}

/// Validates that a path stays within the canonical workspace root or data directory boundary.
/// Prevents path leaks outside controlled storage and traversal escapes.
pub fn validate_refs_path(path: &Path) -> Result<(), CoreError> {
    validate_canonical_path(path)
}

/// Ensures a directory exists within the ReFS Dev Drive partition.
pub fn ensure_refs_directory(path: &Path) -> Result<(), CoreError> {
    validate_refs_path(path)?;
    if !path.exists() {
        std::fs::create_dir_all(path)?;
    }
    Ok(())
}

/// Helper struct to ensure Win32 HANDLEs are safely closed when dropped.
#[cfg(windows)]
struct AutoHandle(HANDLE);

#[cfg(windows)]
impl Drop for AutoHandle {
    fn drop(&mut self) {
        if self.0 != INVALID_HANDLE_VALUE && !self.0.is_null() {
            // SAFETY: Closing valid Win32 handle on scope exit.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn extract_drive_root(path: &Path) -> Option<String> {
    let raw = path.to_string_lossy();
    let unified = raw.replace('/', "\\");
    let stripped = unified.strip_prefix("\\\\?\\").unwrap_or(&unified);
    if let Some(std::path::Component::Prefix(p)) = Path::new(stripped).components().next() {
        let prefix = p.as_os_str().to_string_lossy();
        if !prefix.is_empty() {
            return Some(format!("{prefix}\\"));
        }
    }
    if let Ok(canon) = std::fs::canonicalize(path) {
        let c_raw = canon.to_string_lossy();
        let c_stripped = c_raw.strip_prefix("\\\\?\\").unwrap_or(&c_raw);
        if let Some(std::path::Component::Prefix(p)) = Path::new(c_stripped).components().next() {
            let prefix = p.as_os_str().to_string_lossy();
            if !prefix.is_empty() {
                return Some(format!("{prefix}\\"));
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        if let Some(std::path::Component::Prefix(p)) = cwd.components().next() {
            let prefix = p.as_os_str().to_string_lossy();
            if !prefix.is_empty() {
                return Some(format!("{prefix}\\"));
            }
        }
    }
    None
}

/// Detects whether the volume hosting `path` uses ReFS (supporting `FSCTL_DUPLICATE_EXTENTS_TO_FILE`).
#[cfg(windows)]
pub fn is_refs_volume(path: &Path) -> bool {
    let Some(root) = extract_drive_root(path) else {
        return false;
    };
    let root_wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
    let mut fs_name = [0u16; 64];

    // SAFETY: `root_wide` is a valid null-terminated UTF-16 drive root string and `fs_name`
    // is a writable stack buffer whose capacity is passed via `fs_name.len() as u32`.
    let ok = unsafe {
        GetVolumeInformationW(
            root_wide.as_ptr(),
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            fs_name.as_mut_ptr(),
            fs_name.len() as u32,
        )
    };
    if ok == 0 {
        return false;
    }

    let nul_pos = fs_name
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(fs_name.len());
    let fs_str = String::from_utf16_lossy(&fs_name[..nul_pos]);
    fs_str.eq_ignore_ascii_case("ReFS")
}

/// Detects whether the volume hosting `path` uses ReFS.
#[cfg(not(windows))]
pub fn is_refs_volume(_path: &Path) -> bool {
    false
}

/// Rejects symlinks, Windows reparse points (`FILE_ATTRIBUTE_REPARSE_POINT`), and files with
/// more than one hard link (`nlink > 1`). Returns `Ok(())` when `path` does not exist yet.
pub fn reject_symlink_reparse_or_hardlink(path: &Path) -> Result<(), CoreError> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(CoreError::Io(e)),
    };

    if meta.file_type().is_symlink() {
        return Err(CoreError::Io(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!("Refused symlink path: {}", path.display()),
        )));
    }

    #[cfg(windows)]
    {
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: `wide` is a valid null-terminated UTF-16 path. `FILE_FLAG_OPEN_REPARSE_POINT`
        // prevents following reparse points while requesting only attribute read access.
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                FILE_READ_ATTRIBUTES,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS,
                std::ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            let err = std::io::Error::last_os_error();
            if err.kind() == std::io::ErrorKind::NotFound {
                return Ok(());
            }
            return Err(CoreError::Io(err));
        }

        // SAFETY: `BY_HANDLE_FILE_INFORMATION` is a plain-old-data Win32 struct of integers
        // and `FILETIME` fields; all-zero bits are valid prior to `GetFileInformationByHandle`.
        let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: `handle` is an open valid file handle and `info` is a valid writable pointer.
        let ok = unsafe { GetFileInformationByHandle(handle, &mut info) };
        let last_err = if ok == 0 {
            Some(std::io::Error::last_os_error())
        } else {
            None
        };
        // SAFETY: `handle` was returned by `CreateFileW` and is closed exactly once here.
        unsafe { CloseHandle(handle) };

        if let Some(err) = last_err {
            return Err(CoreError::Io(err));
        }
        if (info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return Err(CoreError::Io(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                format!("Refused Windows reparse point: {}", path.display()),
            )));
        }
        if info.nNumberOfLinks > 1 {
            return Err(CoreError::Io(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                format!(
                    "Refused hard-linked file ({} links): {}",
                    info.nNumberOfLinks,
                    path.display()
                ),
            )));
        }
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() > 1 {
            return Err(CoreError::Io(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                format!(
                    "Refused hard-linked file ({} links): {}",
                    meta.nlink(),
                    path.display()
                ),
            )));
        }
    }

    Ok(())
}

/// Validates a SQLite database path and its companion sidecar files
/// (`-wal`, `-shm`, `-journal`) fail-closed against symlinks, reparse points, and hard links.
pub fn validate_sqlite_path_and_sidecars(db_path: &Path) -> Result<(), CoreError> {
    reject_symlink_reparse_or_hardlink(db_path)?;
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut sidecar = db_path.as_os_str().to_os_string();
        sidecar.push(suffix);
        reject_symlink_reparse_or_hardlink(Path::new(&sidecar))?;
    }
    Ok(())
}

/// Queries the filesystem cluster size in bytes for the given drive path.
#[cfg(windows)]
fn get_cluster_size(path: &Path) -> u32 {
    let Some(root) = extract_drive_root(path) else {
        return 4096;
    };

    let root_wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();

    let mut sectors_per_cluster: u32 = 0;
    let mut bytes_per_sector: u32 = 0;
    let mut number_of_free_clusters: u32 = 0;
    let mut total_number_of_clusters: u32 = 0;

    // SAFETY: Calling GetDiskFreeSpaceW with valid wide string and pointers.
    let ok = unsafe {
        GetDiskFreeSpaceW(
            root_wide.as_ptr(),
            &mut sectors_per_cluster,
            &mut bytes_per_sector,
            &mut number_of_free_clusters,
            &mut total_number_of_clusters,
        )
    };

    if ok != 0 && sectors_per_cluster > 0 && bytes_per_sector > 0 {
        sectors_per_cluster * bytes_per_sector
    } else {
        4096 // Canonical ReFS Dev Drive 4KB cluster fallback
    }
}

#[cfg(windows)]
fn paths_refer_to_same_target(src: &Path, dest: &Path) -> bool {
    if let (Ok(c_src), Ok(c_dest)) = (std::fs::canonicalize(src), std::fs::canonicalize(dest)) {
        return c_src
            .to_string_lossy()
            .eq_ignore_ascii_case(&c_dest.to_string_lossy());
    }
    let norm_src = src.to_string_lossy().replace('/', "\\");
    let norm_dest = dest.to_string_lossy().replace('/', "\\");
    norm_src.eq_ignore_ascii_case(&norm_dest)
}

/// Performs a synchronous zero-copy ReFS Block Cloning operation on Windows NT.
#[cfg(windows)]
fn clone_file_refs_sync(src: &Path, dest: &Path) -> Result<(), CoreError> {
    if paths_refer_to_same_target(src, dest) {
        return Ok(());
    }
    let src_wide: Vec<u16> = src.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let dest_wide: Vec<u16> = dest.as_os_str().encode_wide().chain(std::iter::once(0)).collect();

    // SAFETY: Opening source handle with Win32 CreateFileW using shared read/write/delete semantics.
    let src_raw = unsafe {
        CreateFileW(
            src_wide.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        )
    };

    if src_raw == INVALID_HANDLE_VALUE {
        // SAFETY: GetLastError reads thread-local Win32 error code immediately after failed CreateFileW.
        let err = unsafe { GetLastError() };
        return Err(CoreError::RefsBlockCloningFailed(format!(
            "Failed to open source file for ReFS cloning: Win32 error {err}"
        )));
    }
    let src_handle = AutoHandle(src_raw);

    let mut file_size: i64 = 0;
    // SAFETY: Querying file size of open handle with GetFileSizeEx.
    let ok_size = unsafe { GetFileSizeEx(src_handle.0, &mut file_size) };
    if ok_size == 0 {
        // SAFETY: GetLastError reads thread-local Win32 error code immediately after failed GetFileSizeEx.
        let err = unsafe { GetLastError() };
        return Err(CoreError::RefsBlockCloningFailed(format!(
            "Failed to read source file size: Win32 error {err}"
        )));
    }

    // SAFETY: Creating destination file with shared read/write/delete semantics.
    let dest_raw = unsafe {
        CreateFileW(
            dest_wide.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            CREATE_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        )
    };

    if dest_raw == INVALID_HANDLE_VALUE {
        // SAFETY: GetLastError reads thread-local Win32 error code immediately after failed CreateFileW.
        let err = unsafe { GetLastError() };
        return Err(CoreError::RefsBlockCloningFailed(format!(
            "Failed to create target file for ReFS cloning: Win32 error {err}"
        )));
    }
    let dest_handle = AutoHandle(dest_raw);

    // If source file is empty (0 bytes), an empty file was created; no extents to duplicate.
    if file_size == 0 {
        return Ok(());
    }

    // ReFS Block Cloning requires ByteCount to be aligned to cluster boundary.
    let cluster_size = get_cluster_size(src) as i64;
    let aligned_byte_count = ((file_size + cluster_size - 1) / cluster_size) * cluster_size;

    // Extend destination file to hold extents before cloning
    let mut new_pos: i64 = 0;
    // SAFETY: Setting file pointer to file_size on destination handle.
    let ok_pos = unsafe { SetFilePointerEx(dest_handle.0, file_size, &mut new_pos, FILE_BEGIN) };
    if ok_pos == 0 {
        // SAFETY: GetLastError reads thread-local Win32 error code immediately after failed SetFilePointerEx.
        let err = unsafe { GetLastError() };
        return Err(CoreError::RefsBlockCloningFailed(format!(
            "SetFilePointerEx failed: Win32 error {err}"
        )));
    }

    // SAFETY: Setting end of file on destination handle.
    let ok_eof = unsafe { SetEndOfFile(dest_handle.0) };
    if ok_eof == 0 {
        // SAFETY: GetLastError reads thread-local Win32 error code immediately after failed SetEndOfFile.
        let err = unsafe { GetLastError() };
        return Err(CoreError::RefsBlockCloningFailed(format!(
            "SetEndOfFile failed: Win32 error {err}"
        )));
    }

    let dup_data = DUPLICATE_EXTENTS_DATA {
        FileHandle: src_handle.0,
        SourceFileOffset: 0,
        TargetFileOffset: 0,
        ByteCount: aligned_byte_count,
    };

    let mut bytes_returned: u32 = 0;
    // SAFETY: Calling DeviceIoControl with FSCTL_DUPLICATE_EXTENTS_TO_FILE to trigger
    // atomic zero-copy copy-on-write extent duplication in the NT ReFS driver.
    let ioctl_ok = unsafe {
        DeviceIoControl(
            dest_handle.0,
            FSCTL_DUPLICATE_EXTENTS_TO_FILE,
            &dup_data as *const _ as *const _,
            std::mem::size_of::<DUPLICATE_EXTENTS_DATA>() as u32,
            std::ptr::null_mut(),
            0,
            &mut bytes_returned,
            std::ptr::null_mut(),
        )
    };

    if ioctl_ok == 0 {
        // SAFETY: GetLastError reads thread-local Win32 error code immediately after failed DeviceIoControl.
        let err = unsafe { GetLastError() };
        return Err(CoreError::RefsBlockCloningFailed(format!(
            "FSCTL_DUPLICATE_EXTENTS_TO_FILE failed: Win32 error {err}"
        )));
    }

    // Ensure the final visible file size matches the original file exactly.
    // SAFETY: Resetting end of file to exact source file_size after extent duplication.
    unsafe {
        SetFilePointerEx(dest_handle.0, file_size, std::ptr::null_mut(), FILE_BEGIN);
        SetEndOfFile(dest_handle.0);
    }

    Ok(())
}

/// Fallback for non-Windows platforms delegating asynchronously to tokio::fs::copy.
#[cfg(not(windows))]
pub async fn clone_file_refs(src: &Path, dest: &Path) -> Result<(), CoreError> {
    tokio::fs::copy(src, dest).await.map_err(CoreError::Io)?;
    Ok(())
}

/// Asynchronously clones a file using Windows 11 ReFS Block Cloning (Copy-on-Write).
///
/// Dispatches the synchronous NT kernel call `DeviceIoControl` with `FSCTL_DUPLICATE_EXTENTS_TO_FILE`
/// to `tokio::task::spawn_blocking` to prevent async worker thread starvation, achieving O(1)
/// constant-time extent duplication with zero physical NVMe write amplification.
///
/// If ReFS Block Cloning is unsupported, unaligned, or fails with Win32 error 87 (ERROR_INVALID_PARAMETER),
/// transparently falls back to `tokio::fs::copy` to ensure seamless bare-metal reliability.
#[cfg(windows)]
pub async fn clone_file_refs(src: &Path, dest: &Path) -> Result<(), CoreError> {
    if paths_refer_to_same_target(src, dest) {
        return Ok(());
    }
    if !is_refs_volume(src) || !is_refs_volume(dest) {
        tokio::fs::copy(src, dest).await.map_err(CoreError::Io)?;
        return Ok(());
    }

    let src_buf = src.to_path_buf();
    let dest_buf = dest.to_path_buf();
    let clone_result = tokio::task::spawn_blocking(move || clone_file_refs_sync(&src_buf, &dest_buf))
        .await
        .map_err(|e| CoreError::TaskJoinError(e.to_string()))?;

    match clone_result {
        Ok(()) => Ok(()),
        Err(CoreError::RefsBlockCloningFailed(msg)) => {
            tracing::warn!(
                "ReFS block cloning failed ({msg}); activating transparent fallback to tokio::fs::copy"
            );
            tokio::fs::copy(src, dest).await.map_err(CoreError::Io)?;
            Ok(())
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::Instant;

    #[test]
    fn test_validate_refs_path() {
        assert!(validate_refs_path(Path::new("Z:\\souls_engine\\.souls_data\\db")).is_ok());
        assert!(validate_refs_path(Path::new("z:\\souls_engine\\crates")).is_ok());
        assert!(validate_refs_path(Path::new("C:\\Users\\malicious")).is_err());
        assert!(validate_refs_path(Path::new("D:\\other_drive")).is_err());
    }

    #[tokio::test]
    async fn test_refs_block_cloning_50mb_instantaneous() {
        // Perform test on Dev Drive Z:\ to exercise true ReFS copy-on-write
        let test_dir = Path::new("Z:\\souls_engine\\.souls_data\\spool\\test_refs");
        std::fs::create_dir_all(test_dir).expect("Failed to create test directory");

        let src_file = test_dir.join("src_50mb.bin");
        let dest_file = test_dir.join("dest_50mb_clone.bin");

        // 1. Generate 50MB of binary test data
        let size_50mb = 50 * 1024 * 1024; // 52,428,800 bytes
        {
            let mut file = std::fs::File::create(&src_file).expect("Failed to create 50MB src file");
            let chunk = vec![0xABu8; 1024 * 1024]; // 1MB chunks
            for _ in 0..50 {
                file.write_all(&chunk).expect("Write failed");
            }
            file.flush().expect("Flush failed");
        }

        // 2. Measure clone_file_refs execution time
        let start = Instant::now();
        clone_file_refs(&src_file, &dest_file)
            .await
            .expect("ReFS Block Cloning failed");
        let elapsed = start.elapsed();

        // 3. Verify destination integrity and size
        let dest_meta = std::fs::metadata(&dest_file).expect("Failed to stat dest file");
        assert_eq!(
            dest_meta.len(),
            size_50mb as u64,
            "Destination size must be exact 50MB"
        );

        // 4. Assert instantaneous operation: ReFS CoW extent cloning for 50MB takes < 100ms,
        // whereas a physical byte copy would take significantly longer.
        println!("ReFS Block Cloning 50MB took: {:?}", elapsed);
        assert!(
            elapsed.as_millis() < 500,
            "ReFS Block Cloning should be virtually instantaneous (took {:?})",
            elapsed
        );

        // Cleanup
        let _ = std::fs::remove_file(&src_file);
        let _ = std::fs::remove_file(&dest_file);
        let _ = std::fs::remove_dir(test_dir);
    }

    #[tokio::test]
    async fn test_refs_block_cloning_fallback_on_unaligned_512_bytes() {
        let test_dir = Path::new("Z:\\souls_engine\\.souls_data\\spool\\test_refs_unaligned");
        let _ = std::fs::remove_dir_all(test_dir);
        std::fs::create_dir_all(test_dir).expect("Failed to create test directory");

        let src_file = test_dir.join("src_512b.bin");
        let dest_file = test_dir.join("dest_512b_clone.bin");

        // 512 bytes payload (deliberately unaligned to 4KB ReFS cluster boundary)
        let unaligned_size = 512;
        let test_payload: Vec<u8> = (0..unaligned_size).map(|i| (i % 256) as u8).collect();
        {
            let mut file = std::fs::File::create(&src_file).expect("Failed to create 512B src file");
            file.write_all(&test_payload).expect("Write failed");
            file.flush().expect("Flush failed");
        }

        // clone_file_refs must catch error 87 / non-alignment and fallback cleanly to tokio::fs::copy
        clone_file_refs(&src_file, &dest_file)
            .await
            .expect("clone_file_refs should succeed via transparent fallback");

        assert!(dest_file.exists(), "Destination file must exist");
        let dest_meta = std::fs::metadata(&dest_file).expect("Stat dest file");
        assert_eq!(
            dest_meta.len(),
            unaligned_size as u64,
            "Destination size must be exact 512 bytes"
        );

        let dest_content = std::fs::read(&dest_file).expect("Read dest file");
        assert_eq!(
            dest_content, test_payload,
            "Destination content must match source payload exactly"
        );

        // Cleanup
        let _ = std::fs::remove_file(&src_file);
        let _ = std::fs::remove_file(&dest_file);
        let _ = std::fs::remove_dir(test_dir);
    }

    #[test]
    fn test_workspace_resolution_relative_path() {
        let resolved = resolve_workspace_path("Cargo.toml").expect("Should resolve relative Cargo.toml");
        assert!(resolved.is_absolute());
        let s = resolved.to_string_lossy().to_uppercase();
        assert!(s.starts_with("Z:") || s.contains("CARGO.TOML"));
    }

    #[test]
    fn test_workspace_resolution_rejects_path_traversal() {
        let res = resolve_workspace_path("../../windows/system32/cmd.exe");
        assert!(res.is_err(), "Must reject path traversal");
        assert!(resolve_workspace_path("../outro_dir").is_err(), "Must reject single ParentDir escape");
        assert!(resolve_workspace_path("../..\\Windows\\System32").is_err(), "Must reject mixed slash traversal");
        assert!(resolve_workspace_path("Z:\\souls_engine_evil\\file.txt").is_err(), "Must reject sibling folder on Z:");
        let normalized = resolve_workspace_path("crates/souls_core/src/../src/fs.rs")
            .expect("Internal ParentDir staying inside workspace should resolve cleanly");
        assert!(normalized.ends_with("crates\\souls_core\\src\\fs.rs"));
        let root_ok = resolve_workspace_path("Z:/souls_engine")
            .expect("Workspace root itself should resolve cleanly even from member crate tests");
        assert!(root_ok.join("Cargo.toml").exists());
    }

    #[test]
    fn test_validate_refs_path_accepts_canonical_drive() {
        assert!(validate_refs_path(Path::new("Z:\\souls_engine\\test.txt")).is_ok());
        assert!(validate_refs_path(Path::new("z:/souls_engine/test.txt")).is_ok());
        assert!(validate_refs_path(Path::new("\\\\?\\Z:\\souls_engine\\test.txt")).is_ok());
    }

    #[test]
    fn test_validate_refs_path_rejects_host_c_drive() {
        let res = validate_refs_path(Path::new("C:\\Windows\\notepad.exe"));
        assert!(res.is_err(), "Must strictly reject host C: partition access");
        assert!(
            validate_refs_path(Path::new("C:\\ws\\../..\\Windows\\System32")).is_err(),
            "Must reject lexical ParentDir underflow on non-Z root"
        );
    }

    #[tokio::test]
    async fn test_clone_file_refs_same_path_does_not_truncate() {
        let test_dir = Path::new("Z:\\souls_engine\\.souls_data\\spool\\test_refs_same_path");
        let _ = std::fs::remove_dir_all(test_dir);
        std::fs::create_dir_all(test_dir).expect("Failed to create test directory");

        let file_path = test_dir.join("preserve_me.txt");
        let payload = b"CRITICAL_DATA_MUST_NOT_TRUNCATE";
        std::fs::write(&file_path, payload).expect("Write failed");

        clone_file_refs(&file_path, &file_path)
            .await
            .expect("Same-path clone_file_refs should succeed safely");

        let read_back = std::fs::read(&file_path).expect("Read failed");
        assert_eq!(read_back, payload);

        let _ = std::fs::remove_file(&file_path);
        let _ = std::fs::remove_dir(test_dir);
    }

    #[test]
    fn test_validate_against_canonical_roots_allows_ntfs_data_dir_and_blocks_escapes() {
        let ws = Path::new("C:\\Users\\Alice\\Proj");
        let data = Path::new("C:\\SoulsTest");

        assert!(validate_against_canonical_roots(
            Path::new("C:\\SoulsTest\\db\\souls_memory.db"),
            ws,
            data,
        )
        .is_ok());
        assert!(validate_against_canonical_roots(
            Path::new("C:\\Users\\Alice\\Proj\\Cargo.toml"),
            ws,
            data,
        )
        .is_ok());
        assert!(validate_against_canonical_roots(
            Path::new("C:\\SoulsTest_evil\\secret.db"),
            ws,
            data,
        )
        .is_err());
        assert!(validate_against_canonical_roots(
            Path::new("C:\\Windows\\notepad.exe"),
            ws,
            data,
        )
        .is_err());
        assert!(
            validate_against_canonical_roots(Path::new("D:\\other\\file.txt"), ws, data).is_err()
        );
    }

    #[tokio::test]
    async fn test_clone_file_refs_works_on_ntfs_tempdir() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let src = tmp.path().join("ntfs_src.bin");
        let dest = tmp.path().join("ntfs_dest.bin");
        let payload = b"NTFS_ADAPTIVE_COPY_PAYLOAD_123456";
        std::fs::write(&src, payload).expect("write src");

        clone_file_refs(&src, &dest)
            .await
            .expect("clone_file_refs must work seamlessly on NTFS tempdir");

        let copied = std::fs::read(&dest).expect("read dest");
        assert_eq!(copied, payload);
    }

    #[test]
    fn test_validate_sqlite_path_and_sidecars_rejects_hardlinks() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let db = tmp.path().join("state.db");

        // Missing db and sidecars are permitted before initial creation.
        validate_sqlite_path_and_sidecars(&db).expect("missing files allowed");

        // Regular single-link db passes.
        std::fs::write(&db, b"sqlite-stub").expect("write db");
        validate_sqlite_path_and_sidecars(&db).expect("single-link db allowed");

        // Hard-linked db must fail closed.
        let alias = tmp.path().join("alias.db");
        std::fs::hard_link(&db, &alias).expect("hard link db");
        assert!(
            validate_sqlite_path_and_sidecars(&db).is_err(),
            "hard-linked db must be rejected"
        );
        std::fs::remove_file(&alias).expect("remove db alias");
        validate_sqlite_path_and_sidecars(&db).expect("single-link db allowed again");

        // Hard-linked sidecars (-wal, -shm, -journal) must each fail closed.
        for suffix in ["-wal", "-shm", "-journal"] {
            let mut sidecar_os = db.as_os_str().to_os_string();
            sidecar_os.push(suffix);
            let sidecar = PathBuf::from(sidecar_os);
            std::fs::write(&sidecar, b"sidecar").expect("write sidecar");
            let sc_alias = tmp.path().join(format!("alias{suffix}"));
            std::fs::hard_link(&sidecar, &sc_alias).expect("hard link sidecar");
            assert!(
                validate_sqlite_path_and_sidecars(&db).is_err(),
                "hard-linked {suffix} sidecar must be rejected"
            );
            std::fs::remove_file(&sc_alias).expect("remove sidecar alias");
            std::fs::remove_file(&sidecar).expect("remove sidecar");
        }
    }
}

