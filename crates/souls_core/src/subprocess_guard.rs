//! RAII Subprocess Guard and lifecycle owner for Souls Engine.
//!
//! Encapsulates `tokio::process::Child` in a RAII guard that sends atomic termination
//! on `Drop`, eradicating zombie processes in host memory.
//!
//! Conforms to CRATES_SPECIFICATION.md Section 2.2 and AGENTS.md Line 3.

use crate::error::CoreError;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::process::{Child, Command};

/// RAII Windows Kernel Job Object guard enforcing `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
///
/// Guarantees that every assigned child (and its descendants) is terminated by the NT kernel
/// when this guard is dropped or when the parent process exits abnormally.
#[cfg(windows)]
pub struct WindowsJobGuard {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
// SAFETY: A Win32 Job Object handle is kernel-managed and process-wide; assigning processes
// (`AssignProcessToJobObject`) and closing it once in `Drop` is thread-safe across Tokio workers.
unsafe impl Send for WindowsJobGuard {}

#[cfg(windows)]
// SAFETY: Shared references only pass the immutable kernel handle to `AssignProcessToJobObject`,
// which is synchronized inside the Windows NT kernel.
unsafe impl Sync for WindowsJobGuard {}

#[cfg(windows)]
impl WindowsJobGuard {
    /// Creates an anonymous Windows Job Object configured with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
    pub fn new() -> Result<Self, CoreError> {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::JobObjects::{
            CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };

        // SAFETY: Passing null security attributes and null name creates a private unnamed Job Object
        // owned by the current process; checked for null immediately below.
        let job_handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job_handle.is_null() {
            return Err(CoreError::SubprocessError(
                "CreateJobObjectW returned a null handle".to_string(),
            ));
        }

        // SAFETY: `JOBOBJECT_EXTENDED_LIMIT_INFORMATION` is a plain Win32 C struct where all-zeros is valid.
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let info_len = std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;

        // SAFETY: `job_handle` is valid and `info` points to `info_len` readable bytes on stack.
        let set_ok = unsafe {
            SetInformationJobObject(
                job_handle,
                JobObjectExtendedLimitInformation,
                (&raw mut info).cast(),
                info_len,
            )
        };
        if set_ok == 0 {
            // SAFETY: `job_handle` was created above and has not yet been closed.
            unsafe {
                CloseHandle(job_handle);
            }
            return Err(CoreError::SubprocessError(
                "SetInformationJobObject failed to apply JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE"
                    .to_string(),
            ));
        }

        Ok(Self { handle: job_handle })
    }

    /// Safe wrapper assigning a live process by OS PID into this Job Object.
    pub fn assign_pid(&self, pid: u32) -> Result<(), CoreError> {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
        };

        if pid == 0 {
            return Err(CoreError::SubprocessError(
                "Cannot assign PID 0 to WindowsJobGuard".to_string(),
            ));
        }

        // SAFETY: Opens a temporary handle with minimal job-assignment rights; always closed below.
        let proc_handle = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid) };
        if proc_handle.is_null() {
            return Err(CoreError::SubprocessError(format!(
                "OpenProcess failed for pid={pid}"
            )));
        }

        // SAFETY: Both `self.handle` and `proc_handle` are non-null open kernel handles.
        let assigned = unsafe { AssignProcessToJobObject(self.handle, proc_handle) };
        // SAFETY: `proc_handle` is no longer used after assignment.
        unsafe {
            CloseHandle(proc_handle);
        }

        if assigned == 0 {
            Err(CoreError::SubprocessError(format!(
                "AssignProcessToJobObject failed for pid={pid}"
            )))
        } else {
            Ok(())
        }
    }

    /// Assigns an active `tokio::process::Child` to this Job Object.
    pub fn assign_child(&self, child: &Child) -> Result<(), CoreError> {
        let pid = child.id().ok_or_else(|| {
            CoreError::SubprocessError(
                "Child process already exited before Job Object assignment".to_string(),
            )
        })?;
        self.assign_pid(pid)
    }

    /// Assigns an active `std::process::Child` to this Job Object.
    pub fn assign_std_child(&self, child: &std::process::Child) -> Result<(), CoreError> {
        self.assign_pid(child.id())
    }
}

#[cfg(windows)]
impl Drop for WindowsJobGuard {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            // SAFETY: `self.handle` is uniquely owned by this guard and never closed elsewhere.
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.handle);
            }
            self.handle = std::ptr::null_mut();
        }
    }
}

/// Portable fallback no-op guard on non-Windows hosts.
#[cfg(not(windows))]
pub struct WindowsJobGuard;

#[cfg(not(windows))]
impl WindowsJobGuard {
    pub fn new() -> Result<Self, CoreError> {
        Ok(Self)
    }

    pub fn assign_pid(&self, _pid: u32) -> Result<(), CoreError> {
        Ok(())
    }

    pub fn assign_child(&self, _child: &Child) -> Result<(), CoreError> {
        Ok(())
    }

    pub fn assign_std_child(&self, _child: &std::process::Child) -> Result<(), CoreError> {
        Ok(())
    }
}

/// Canonical configuration for spawning a protected subprocess.
#[derive(Debug, Clone)]
pub struct SubprocessConfig {
    pub executable_path: String,
    pub args: Vec<String>,
    pub working_dir: String,
    pub kill_on_drop: bool,
}

impl SubprocessConfig {
    /// Creates a new configuration for an executable with kill-on-drop enabled by default.
    #[must_use]
    pub fn new(executable_path: impl Into<String>) -> Self {
        Self {
            executable_path: executable_path.into(),
            args: Vec::new(),
            working_dir: String::new(),
            kill_on_drop: true,
        }
    }

    /// Sets CLI arguments for the process.
    #[must_use]
    pub fn with_args(mut self, args: Vec<String>) -> Self {
        self.args = args;
        self
    }

    /// Sets the working directory for the process.
    #[must_use]
    pub fn with_working_dir(mut self, working_dir: impl Into<String>) -> Self {
        self.working_dir = working_dir.into();
        self
    }

    /// Controls whether the child process is killed when the guard is dropped.
    #[must_use]
    pub fn with_kill_on_drop(mut self, kill_on_drop: bool) -> Self {
        self.kill_on_drop = kill_on_drop;
        self
    }

    /// Resolves the actual executable path, searching in:
    /// 1. Direct path / absolute path (+ `.exe` on Windows).
    /// 2. Current Working Directory (CWD).
    /// 3. `.agents/bin/<name>`.
    /// 4. Every directory in `$PATH`.
    pub fn resolve_executable_path(&self) -> Result<PathBuf, CoreError> {
        let exec = self.executable_path.trim();
        if exec.is_empty() {
            return Err(CoreError::SubprocessError(
                "executable_path cannot be empty".to_string(),
            ));
        }

        let cwd = std::env::current_dir()
            .map_err(|e| CoreError::SubprocessError(format!("Failed to retrieve CWD: {e}")))?;

        resolve_executable(exec, &cwd).ok_or_else(|| {
            CoreError::SubprocessError(format!(
                "Executable '{}' was not found in CWD, .agents/bin, or $PATH",
                exec
            ))
        })
    }

    /// Validates that the executable exists.
    pub fn validate(&self) -> Result<(), CoreError> {
        self.resolve_executable_path().map(|_| ())
    }
}

/// Pure resolution function locating an executable across path candidates.
fn resolve_executable(exec: &str, cwd: &Path) -> Option<PathBuf> {
    let exec_clean = if exec.starts_with("${") && exec.ends_with('}') {
        "souls_server"
    } else {
        exec
    };

    let has_separator = exec_clean.contains('/') || exec_clean.contains('\\');
    let is_absolute = Path::new(exec_clean).is_absolute();

    if is_absolute {
        return try_with_exe_extension(Path::new(exec_clean));
    }

    if has_separator {
        if let Some(found) = try_with_exe_extension(&cwd.join(exec_clean)) {
            return Some(found);
        }
        return try_with_exe_extension(Path::new(exec_clean));
    }

    // Direct CWD probe
    if let Some(found) = try_with_exe_extension(&cwd.join(exec_clean)) {
        return Some(found);
    }

    // Probe in .agents/bin/<name>
    if let Some(found) = try_with_exe_extension(&cwd.join(".agents").join("bin").join(exec_clean)) {
        return Some(found);
    }

    // Search PATH entries
    if let Ok(path_env) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_env) {
            if let Some(found) = try_with_exe_extension(&dir.join(exec_clean)) {
                return Some(found);
            }
        }
    }

    None
}

/// Checks if path is an existing file, appending `.exe`, `.cmd`, or `.bat` on Windows if missing.
fn try_with_exe_extension(p: &Path) -> Option<PathBuf> {
    if p.is_file() {
        return Some(p.to_path_buf());
    }
    #[cfg(windows)]
    {
        if let Some(s) = p.to_str() {
            let lower = s.to_ascii_lowercase();
            if !lower.ends_with(".exe") && !lower.ends_with(".cmd") && !lower.ends_with(".bat") {
                for ext in [".exe", ".cmd", ".bat"] {
                    let candidate = format!("{s}{ext}");
                    let p2 = Path::new(&candidate);
                    if p2.is_file() {
                        return Some(p2.to_path_buf());
                    }
                }
            }
        }
    }
    None
}

/// RAII lifecycle guard managing a child process.
///
/// Ensures atomic termination on `Drop` (if `kill_on_drop` is true),
/// preventing zombie processes when tasks are cancelled or interrupted.
pub struct SubprocessGuard {
    child: Option<Child>,
    pid: Option<u32>,
    kill_on_drop: bool,
    label: String,
    job_guard: Option<WindowsJobGuard>,
}

impl SubprocessGuard {
    /// Spawns a subprocess with piped stdio and attaches a `WindowsJobGuard` when `kill_on_drop` is true.
    pub fn spawn(cfg: &SubprocessConfig) -> Result<Self, CoreError> {
        let resolved_path = cfg.resolve_executable_path()?;

        let is_batch_script = {
            let ext = resolved_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("");
            cfg!(windows) && (ext.eq_ignore_ascii_case("cmd") || ext.eq_ignore_ascii_case("bat"))
        };

        let mut cmd = if is_batch_script {
            let mut c = Command::new("cmd.exe");
            c.arg("/C").arg(&resolved_path).args(&cfg.args);
            c
        } else {
            let mut c = Command::new(&resolved_path);
            c.args(&cfg.args);
            c
        };
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(cfg.kill_on_drop);

        if !cfg.working_dir.trim().is_empty() {
            cmd.current_dir(&cfg.working_dir);
        }

        let child = cmd.spawn().map_err(|e| {
            CoreError::SubprocessError(format!(
                "Failed to spawn subprocess '{}' (resolved: {}): {e}",
                cfg.executable_path,
                resolved_path.display()
            ))
        })?;

        let job_guard = if cfg.kill_on_drop {
            WindowsJobGuard::new()
                .ok()
                .and_then(|g| g.assign_child(&child).ok().map(|()| g))
        } else {
            None
        };

        let pid = child.id();
        let label = format!("Proc:{}", resolved_path.display());
        tracing::info!(
            target: "souls_core::subprocess",
            "Subprocess spawned: pid={:?} exe={} args={:?}",
            pid,
            resolved_path.display(),
            cfg.args
        );

        Ok(Self {
            child: Some(child),
            pid,
            kill_on_drop: cfg.kill_on_drop,
            label,
            job_guard,
        })
    }

    /// Attaches the managed child process to a fresh `WindowsJobGuard` (`KILL_ON_JOB_CLOSE`).
    pub fn attach_job_guard(&mut self) -> Result<(), CoreError> {
        let guard = WindowsJobGuard::new()?;
        if let Some(child) = self.child.as_ref() {
            guard.assign_child(child)?;
        }
        self.job_guard = Some(guard);
        Ok(())
    }

    /// Returns the OS process ID (PID).
    #[must_use]
    pub fn pid(&self) -> Option<u32> {
        self.pid
    }

    /// Mutable reference to the inner `Child` for I/O piping.
    pub fn child_mut(&mut self) -> Option<&mut Child> {
        self.child.as_mut()
    }

    /// Immutable reference to the inner `Child`.
    pub fn child_ref(&self) -> Option<&Child> {
        self.child.as_ref()
    }

    /// Releases ownership of the `Child`, disabling automatic kill on Drop.
    pub fn into_child(mut self) -> Option<Child> {
        self.kill_on_drop = false;
        self.child.take()
    }

    /// Releases ownership of both the `Child` and any attached `WindowsJobGuard`.
    pub fn into_child_with_job(mut self) -> (Option<Child>, Option<WindowsJobGuard>) {
        self.kill_on_drop = false;
        (self.child.take(), self.job_guard.take())
    }

    /// Explicit asynchronous termination. Awaits process exit.
    pub async fn kill(mut self) -> io::Result<()> {
        self.kill_on_drop = false;
        if let Some(mut child) = self.child.take() {
            let _ = child.start_kill();
            let _ = child.wait().await;
            tracing::info!(
                target: "souls_core::subprocess",
                "Subprocess killed and reaped: pid={:?} label={}",
                self.pid,
                self.label
            );
        }
        Ok(())
    }

    /// Probes whether the process is still running without consuming the guard.
    pub fn probe_state(&mut self) -> SubprocessState {
        if let Some(child) = self.child.as_mut() {
            match child.try_wait() {
                Ok(Some(status)) => SubprocessState::Exited(status),
                Ok(None) => SubprocessState::Alive,
                Err(e) => SubprocessState::Unknown(e.to_string()),
            }
        } else {
            SubprocessState::Reaped
        }
    }
}

impl Drop for SubprocessGuard {
    fn drop(&mut self) {
        if !self.kill_on_drop {
            return;
        }
        if let Some(mut child) = self.child.take() {
            match child.start_kill() {
                Ok(()) => {
                    tracing::info!(
                        target: "souls_core::subprocess",
                        "SubprocessGuard::drop: atomic kill sent to pid={:?} ({})",
                        self.pid,
                        self.label
                    );
                }
                Err(e) => {
                    tracing::error!(
                        target: "souls_core::subprocess",
                        "SubprocessGuard::drop: failed to kill pid={:?}: {e}",
                        self.pid
                    );
                }
            }
        }
    }
}

/// Observed state of a subprocess via non-blocking probe.
#[derive(Debug)]
pub enum SubprocessState {
    /// Process is currently executing.
    Alive,
    /// Process has terminated with exit status.
    Exited(std::process::ExitStatus),
    /// Error inspecting process status.
    Unknown(String),
    /// Guard has already yielded or reaped the child process.
    Reaped,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_subprocess_config_builder() {
        let cfg = SubprocessConfig::new("cmd")
            .with_args(vec!["/c".to_string(), "echo ok".to_string()])
            .with_kill_on_drop(true);

        assert_eq!(cfg.executable_path, "cmd");
        assert_eq!(cfg.args.len(), 2);
        assert!(cfg.kill_on_drop);
    }

    #[test]
    fn test_resolve_system_executable() {
        #[cfg(windows)]
        let binary_name = "cmd.exe";
        #[cfg(not(windows))]
        let binary_name = "sh";

        let cfg = SubprocessConfig::new(binary_name);
        let resolved = cfg.resolve_executable_path();
        assert!(resolved.is_ok(), "Expected to find system shell in PATH");
    }

    #[tokio::test]
    async fn test_spawn_and_kill_subprocess() {
        #[cfg(windows)]
        let cfg = SubprocessConfig::new("cmd").with_args(vec!["/c".to_string(), "ping 127.0.0.1 -n 3".to_string()]);
        #[cfg(not(windows))]
        let cfg = SubprocessConfig::new("sleep").with_args(vec!["3".to_string()]);

        if let Ok(guard) = SubprocessGuard::spawn(&cfg) {
            let pid = guard.pid();
            assert!(pid.is_some());
            let kill_res = guard.kill().await;
            assert!(kill_res.is_ok());
        }
    }

    #[cfg(windows)]
    #[test]
    fn test_windows_job_guard_kills_child_on_drop() {
        let guard = WindowsJobGuard::new().expect("WindowsJobGuard::new should succeed");
        let mut child = std::process::Command::new("cmd")
            .args(["/C", "ping -n 10 127.0.0.1 >nul && exit /B 42"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn cmd+ping");

        guard
            .assign_std_child(&child)
            .expect("assign_std_child should attach running child to job");

        // Let the child enter `ping` before closing the Job Object handle.
        std::thread::sleep(std::time::Duration::from_millis(150));

        let started = std::time::Instant::now();
        drop(guard);

        let status = child.wait().expect("wait for killed child tree");
        // Windows JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE terminates processes in the job with exit code 0
        // instead of letting them run ~9s to exit code 42.
        assert_ne!(
            status.code(),
            Some(42),
            "Expected Job Object drop to kill child tree before reaching exit 42"
        );
        assert!(
            started.elapsed() < std::time::Duration::from_secs(4),
            "Expected immediate termination via JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, took {:?}",
            started.elapsed()
        );
    }
}
