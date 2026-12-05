//! Bounded subprocess execution compliant with `AGENTS.md` §8.4 on Windows NT.
//!
//! Always forces `Stdio::null()` on stdin, drains stdout/stderr on dedicated reader threads
//! to avoid 4 KB Windows pipe deadlocks, enforces an explicit timeout via `try_wait()`,
//! and guarantees `kill() + wait()` on expiration.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use souls_core::{scrub_candidate_environment, WindowsJobGuard};

use crate::error::AnthropophagyError;

const MAX_PIPE_CAPTURE_BYTES: usize = 8 * 1024 * 1024;

/// Deterministically strips Windows UNC extended-path prefixes (`\\?\`, `\?\`, `//?/`)
/// so external static analyzers and `current_dir` never choke on verbatim namespaces.
#[must_use]
pub fn strip_unc_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    let cleaned = raw.as_ref();

    if let Some(stripped) = cleaned.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{stripped}"));
    }
    if let Some(stripped) = cleaned.strip_prefix(r"\?\UNC\") {
        return PathBuf::from(format!(r"\\{stripped}"));
    }
    if let Some(stripped) = cleaned.strip_prefix("//?/UNC/") {
        return PathBuf::from(format!("//{stripped}"));
    }
    if let Some(stripped) = cleaned.strip_prefix("/?/UNC/") {
        return PathBuf::from(format!("//{stripped}"));
    }

    for prefix in [r"\\?\", r"\?\", "//?/", "/?/"] {
        if let Some(stripped) = cleaned.strip_prefix(prefix) {
            return PathBuf::from(stripped);
        }
    }

    path.to_path_buf()
}

/// Result of executing a bounded external command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundedCommandOutput {
    pub status_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

fn read_pipe_bounded<R: Read>(mut reader: R) -> String {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if buf.len() < MAX_PIPE_CAPTURE_BYTES {
                    let remaining = MAX_PIPE_CAPTURE_BYTES - buf.len();
                    let take = n.min(remaining);
                    buf.extend_from_slice(&chunk[..take]);
                }
            }
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&buf).replace("\r\n", "\n")
}

/// Runs an external binary safely inside `spawn_blocking` with pipe draining and timeout.
pub async fn run_bounded_command(
    program: &Path,
    args: &[String],
    cwd: Option<&Path>,
    timeout: Duration,
    scrub_env: bool,
) -> Result<BoundedCommandOutput, AnthropophagyError> {
    let program_buf = strip_unc_prefix(program);
    let args_vec = args.to_vec();
    let cwd_buf = cwd.map(strip_unc_prefix);

    tokio::task::spawn_blocking(move || {
        let mut cmd = Command::new(&program_buf);
        cmd.args(&args_vec)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        if let Some(dir) = cwd_buf {
            cmd.current_dir(dir);
        }

        if scrub_env {
            let mut env_map: BTreeMap<String, String> = std::env::vars().collect();
            scrub_candidate_environment(&mut env_map);
            cmd.env_clear().envs(env_map);
        }

        let exe_stem = program_buf
            .file_stem()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        if exe_stem == "git" {
            cmd.env("GIT_TERMINAL_PROMPT", "0")
                .env("GCM_INTERACTIVE", "never")
                .env("GIT_ASKPASS", "echo");
        }

        let mut child = cmd.spawn().map_err(|e| {
            AnthropophagyError::Subprocess(format!(
                "Failed to spawn '{}': {e}",
                program_buf.display()
            ))
        })?;
        let mut job_guard = WindowsJobGuard::new()
            .ok()
            .and_then(|g| g.assign_std_child(&child).ok().map(|()| g));

        let stdout_handle = child
            .stdout
            .take()
            .map(|r| std::thread::spawn(move || read_pipe_bounded(r)));
        let stderr_handle = child
            .stderr
            .take()
            .map(|r| std::thread::spawn(move || read_pipe_bounded(r)));

        let started = Instant::now();
        let mut timed_out = false;
        let mut exit_status = None;

        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    exit_status = Some(status);
                    break;
                }
                Ok(None) => {
                    if started.elapsed() >= timeout {
                        timed_out = true;
                        drop(job_guard.take());
                        #[cfg(windows)]
                        {
                            let pid = child.id();
                            let _ = Command::new("taskkill")
                                .args(["/F", "/T", "/PID", &pid.to_string()])
                                .stdin(Stdio::null())
                                .stdout(Stdio::null())
                                .stderr(Stdio::null())
                                .status();
                        }
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
                Err(e) => {
                    drop(job_guard.take());
                    #[cfg(windows)]
                    {
                        let pid = child.id();
                        let _ = Command::new("taskkill")
                            .args(["/F", "/T", "/PID", &pid.to_string()])
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .stderr(Stdio::null())
                            .status();
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(AnthropophagyError::Subprocess(format!(
                        "try_wait failed for '{}': {e}",
                        program_buf.display()
                    )));
                }
            }
        }
        drop(job_guard);

        let (stdout, stderr) = if timed_out {
            (
                join_with_short_wait(stdout_handle, Duration::from_millis(500)),
                join_with_short_wait(stderr_handle, Duration::from_millis(500)),
            )
        } else {
            (
                stdout_handle
                    .and_then(|h| h.join().ok())
                    .unwrap_or_default(),
                stderr_handle
                    .and_then(|h| h.join().ok())
                    .unwrap_or_default(),
            )
        };

        Ok(BoundedCommandOutput {
            status_code: exit_status.and_then(|s| s.code()),
            stdout,
            stderr,
            timed_out,
        })
    })
    .await
    .map_err(|e| AnthropophagyError::Subprocess(format!("spawn_blocking join error: {e}")))?
}

fn join_with_short_wait(
    handle: Option<std::thread::JoinHandle<String>>,
    max_wait: Duration,
) -> String {
    let Some(h) = handle else {
        return String::new();
    };
    let start = Instant::now();
    while !h.is_finished() && start.elapsed() < max_wait {
        std::thread::sleep(Duration::from_millis(10));
    }
    if h.is_finished() {
        h.join().unwrap_or_default()
    } else {
        String::new()
    }
}
