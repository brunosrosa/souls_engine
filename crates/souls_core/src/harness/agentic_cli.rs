//! Subprocess harness for running headless external agentic CLIs.
//!
//! Provides automated discovery, parameter negotiation, NDJSON streaming event parsing,
//! timeout containment, and transactional git rollback on failure.

use crate::error::CoreError;
use crate::subprocess_guard::SubprocessConfig;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tracing::{error, info, warn};

/// Canonical classification of supported external agentic CLIs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AgenticCliKind {
    /// Google Antigravity CLI (`agy`).
    Antigravity,
    /// Anthropic Claude Code CLI (`claude`).
    ClaudeCode,
    /// OpenAI Codex CLI (`codex`).
    Codex,
}

impl AgenticCliKind {
    /// Canonical binary executable name.
    #[inline]
    pub fn binary_name(&self) -> &str {
        match self {
            Self::Antigravity => "agy",
            Self::ClaudeCode => "claude",
            Self::Codex => "codex",
        }
    }

    /// Canonical display title.
    #[inline]
    pub fn display_name(&self) -> &str {
        match self {
            Self::Antigravity => "Antigravity CLI (agy)",
            Self::ClaudeCode => "Claude Code (claude)",
            Self::Codex => "Codex CLI (codex)",
        }
    }

    /// Supported operational execution modes.
    pub fn supported_modes(&self) -> Vec<String> {
        match self {
            Self::Antigravity => vec!["accept-edits".to_string(), "plan".to_string()],
            Self::ClaudeCode => vec!["acceptEdits".to_string(), "default".to_string()],
            Self::Codex => vec!["workspace-write".to_string(), "read-only".to_string()],
        }
    }
}

/// Discovered metadata and operational state of an agentic CLI on the host.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AgenticCliInfo {
    pub kind: AgenticCliKind,
    pub binary_name: String,
    pub display_name: String,
    pub resolved_path: Option<PathBuf>,
    pub is_installed: bool,
    pub version: Option<String>,
    pub supported_modes: Vec<String>,
}

/// Invocation parameters for dispatching an agentic task to a headless CLI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgenticCliCommand {
    pub cli: AgenticCliKind,
    pub prompt: String,
    pub working_dir: PathBuf,
    pub model: Option<String>,
    pub reasoning_effort: Option<String>,
    pub timeout_secs: u64,
    pub auto_restore_on_failure: bool,
    pub extra_args: Vec<String>,
    #[serde(default)]
    pub read_only: bool,
    #[serde(default)]
    pub deliver_prompt_via_stdin: bool,
}

impl AgenticCliCommand {
    /// Creates a new default command for the specified CLI and prompt.
    pub fn new(cli: AgenticCliKind, prompt: impl Into<String>, working_dir: PathBuf) -> Self {
        Self {
            cli,
            prompt: prompt.into(),
            working_dir,
            model: None,
            reasoning_effort: None,
            timeout_secs: 300,
            auto_restore_on_failure: true,
            extra_args: Vec::new(),
            read_only: false,
            deliver_prompt_via_stdin: false,
        }
    }

    /// Sets target LLM model identifier.
    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Sets reasoning effort (e.g. "low", "medium", "high").
    pub fn with_reasoning_effort(mut self, effort: impl Into<String>) -> Self {
        self.reasoning_effort = Some(effort.into());
        self
    }

    /// Sets execution timeout in seconds.
    pub fn with_timeout_secs(mut self, timeout_secs: u64) -> Self {
        self.timeout_secs = timeout_secs;
        self
    }

    /// Configures automatic transactional git restore if the subprocess exits with non-zero.
    pub fn with_auto_restore(mut self, auto_restore: bool) -> Self {
        self.auto_restore_on_failure = auto_restore;
        self
    }

    /// Adds extra arguments passed directly to the binary.
    pub fn with_extra_args(mut self, args: Vec<String>) -> Self {
        self.extra_args = args;
        self
    }

    /// Configures strictly read-only execution (disables edit/write permissions and git auto-restore).
    pub fn with_read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        if read_only {
            self.auto_restore_on_failure = false;
        }
        self
    }

    /// Forces prompt delivery via stdin pipe rather than CLI argv (avoids Windows 32 KB limit).
    pub fn with_stdin_prompt(mut self, via_stdin: bool) -> Self {
        self.deliver_prompt_via_stdin = via_stdin;
        self
    }
}

/// Parsed NDJSON stream event emitted during CLI execution.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HarnessEvent {
    pub event_type: String,
    pub raw_json: Option<serde_json::Value>,
    pub text_snippet: Option<String>,
    pub timestamp_ms: i64,
}

/// Comprehensive outcome of a headless agentic CLI run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarnessOutput {
    pub cli: AgenticCliKind,
    pub exit_code: i32,
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u64,
    pub events: Vec<HarnessEvent>,
    pub restored_files: Vec<String>,
}

fn extract_content_blocks_text(val: &serde_json::Value) -> Option<String> {
    if let Some(s) = val.as_str() {
        let trimmed = s.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
        return None;
    }
    if let Some(arr) = val.as_array() {
        let parts: Vec<String> = arr
            .iter()
            .filter_map(|item| {
                let kind = item.get("type").and_then(|t| t.as_str());
                if matches!(kind, None | Some("text") | Some("output_text")) {
                    item.get("text")
                        .and_then(|t| t.as_str())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                } else {
                    None
                }
            })
            .collect();
        if !parts.is_empty() {
            return Some(parts.join("\n"));
        }
    }
    None
}

impl HarnessOutput {
    /// Extracts the final natural-language or JSON assistant payload from captured NDJSON events,
    /// falling back to raw stdout when the CLI emitted plain text.
    #[must_use]
    pub fn extract_final_text(&self) -> String {
        for ev in self.events.iter().rev() {
            if ev.event_type == "result" {
                if let Some(val) = ev.raw_json.as_ref() {
                    for key in ["result", "text", "content"] {
                        if let Some(s) = val
                            .get(key)
                            .and_then(|v| v.as_str())
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        {
                            return s.to_string();
                        }
                    }
                }
            }
        }

        let mut chunks = Vec::new();
        for ev in &self.events {
            if let Some(val) = ev.raw_json.as_ref() {
                match ev.event_type.as_str() {
                    "assistant" => {
                        if let Some(text) = val
                            .get("message")
                            .and_then(|m| m.get("content"))
                            .and_then(extract_content_blocks_text)
                            .or_else(|| val.get("content").and_then(extract_content_blocks_text))
                        {
                            chunks.push(text);
                        }
                    }
                    "item.completed" => {
                        if let Some(item) = val.get("item") {
                            let item_type = item.get("type").and_then(|t| t.as_str()).unwrap_or("");
                            if matches!(
                                item_type,
                                "" | "agent_message" | "assistant_message" | "message"
                            ) {
                                if let Some(text) = item
                                    .get("text")
                                    .and_then(|t| t.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_string)
                                    .or_else(|| {
                                        item.get("content").and_then(extract_content_blocks_text)
                                    })
                                {
                                    chunks.push(text);
                                }
                            }
                        }
                    }
                    "message" => {
                        if let Some(text) = val.get("content").and_then(extract_content_blocks_text)
                        {
                            chunks.push(text);
                        }
                    }
                    "text" => {
                        if let Some(text) = val
                            .get("text")
                            .and_then(|t| t.as_str())
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_string)
                        {
                            chunks.push(text);
                        }
                    }
                    _ => {}
                }
            } else if ev.event_type == "text" {
                if let Some(snippet) = ev.text_snippet.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    chunks.push(snippet.to_string());
                }
            }
        }

        if !chunks.is_empty() {
            chunks.join("\n")
        } else {
            self.stdout.trim().to_string()
        }
    }
}

/// Pure helper to resolve CLI binary path including common Windows appdata directories.
pub fn resolve_cli_executable(binary_name: &str) -> Option<PathBuf> {
    // 1. Direct subprocess config probe (handles CWD, .agents/bin, and PATH)
    let cfg = SubprocessConfig::new(binary_name);
    if let Ok(resolved) = cfg.resolve_executable_path() {
        return Some(resolved);
    }

    // 2. Windows specific AppData fallbacks for known CLIs
    #[cfg(windows)]
    {
        if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
            let local_base = PathBuf::from(local_appdata);
            let candidates = match binary_name {
                "agy" => vec![
                    local_base.join("agy").join("bin").join("agy.exe"),
                    local_base.join("Programs").join("agy").join("agy.exe"),
                ],
                "claude" => vec![
                    local_base.join("Programs").join("claude").join("claude.exe"),
                    local_base.join("npm").join("claude.cmd"),
                ],
                "codex" => vec![
                    local_base.join("Programs").join("codex").join("codex.exe"),
                    local_base.join("npm").join("codex.cmd"),
                ],
                _ => Vec::new(),
            };

            for cand in candidates {
                if cand.exists() {
                    return Some(cand);
                }
            }
        }

        if let Ok(appdata) = std::env::var("APPDATA") {
            let roaming_base = PathBuf::from(appdata);
            let npm_cand = roaming_base.join("npm").join(format!("{binary_name}.cmd"));
            if npm_cand.exists() {
                return Some(npm_cand);
            }
        }
    }

    None
}

/// Headless git/credential environment overrides preventing GUI/TTY hangs in background CLIs (`BUG-003`).
pub const HEADLESS_GIT_ENV_VARS: [(&str, &str); 2] = [
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GCM_INTERACTIVE", "never"),
];

/// Applies non-interactive git/credential environment variables to a Tokio command.
#[inline]
pub fn apply_headless_git_env(cmd: &mut Command) {
    for (key, val) in HEADLESS_GIT_ENV_VARS {
        cmd.env(key, val);
    }
}

/// Probes an agentic CLI on the host, capturing version if available.
pub async fn probe_agentic_cli(kind: AgenticCliKind) -> AgenticCliInfo {
    let binary = kind.binary_name().to_string();
    let display = kind.display_name().to_string();
    let modes = kind.supported_modes();
    let resolved = resolve_cli_executable(&binary);

    let is_installed = resolved.is_some();
    let mut version = None;

    if let Some(ref path) = resolved {
        // Attempt quick non-blocking version check guarded by WindowsJobGuard
        let mut cmd = Command::new(path);
        cmd.arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        apply_headless_git_env(&mut cmd);

        if let Ok(mut child) = cmd.spawn() {
            let _job_guard = crate::subprocess_guard::WindowsJobGuard::new()
                .ok()
                .and_then(|g| g.assign_child(&child).ok().map(|()| g));
            if let Ok(Ok(status)) = tokio::time::timeout(Duration::from_secs(3), child.wait()).await {
                if status.success() {
                    if let Some(mut stdout) = child.stdout.take() {
                        use tokio::io::AsyncReadExt;
                        let mut buf = Vec::new();
                        if tokio::time::timeout(Duration::from_millis(500), stdout.read_to_end(&mut buf))
                            .await
                            .is_ok()
                        {
                            let v = String::from_utf8_lossy(&buf).trim().to_string();
                            if !v.is_empty() {
                                version = Some(v);
                            }
                        }
                    }
                }
            } else {
                let _ = child.start_kill();
                let _ = child.wait().await;
            }
        }
    }

    AgenticCliInfo {
        kind,
        binary_name: binary,
        display_name: display,
        resolved_path: resolved,
        is_installed,
        version,
        supported_modes: modes,
    }
}

/// Discovers all canonical agentic CLIs installed on the host machine.
pub async fn detect_installed_clis() -> Vec<AgenticCliInfo> {
    let targets = vec![
        AgenticCliKind::Antigravity,
        AgenticCliKind::ClaudeCode,
        AgenticCliKind::Codex,
    ];

    let mut results = Vec::with_capacity(targets.len());
    for target in targets {
        results.push(probe_agentic_cli(target).await);
    }
    results
}

/// Core harness dispatcher executing external agentic CLIs in headless mode.
pub struct AgenticHarnessDispatcher;

impl AgenticHarnessDispatcher {
    /// Returns `true` when the prompt should be streamed over stdin rather than passed on argv.
    #[must_use]
    pub fn should_use_stdin(cmd: &AgenticCliCommand) -> bool {
        cmd.deliver_prompt_via_stdin || cmd.prompt.len() > 24_000
    }

    /// Builds canonical command-line arguments for a given CLI and parameters.
    pub fn build_arguments(cmd: &AgenticCliCommand) -> Vec<String> {
        let mut args = Vec::new();
        let use_stdin = Self::should_use_stdin(cmd);

        match &cmd.cli {
            AgenticCliKind::Antigravity => {
                args.push("-p".to_string());
                if use_stdin {
                    args.push("-".to_string());
                } else {
                    args.push(cmd.prompt.clone());
                }
                if cmd.read_only {
                    args.push("--mode=plan".to_string());
                } else {
                    args.push("--mode=accept-edits".to_string());
                }
                args.push("--output-format=stream-json".to_string());
                if !cmd.read_only {
                    args.push("--dangerously-skip-permissions".to_string());
                }

                if let Some(ref model) = cmd.model {
                    args.push("--model".to_string());
                    args.push(model.clone());
                }
                if let Some(ref effort) = cmd.reasoning_effort {
                    args.push("--effort".to_string());
                    args.push(effort.clone());
                }
            }
            AgenticCliKind::ClaudeCode => {
                args.push("-p".to_string());
                if !use_stdin {
                    args.push(cmd.prompt.clone());
                }
                args.push("--bare".to_string());
                args.push("--permission-mode".to_string());
                args.push(if cmd.read_only { "plan" } else { "acceptEdits" }.to_string());
                args.push("--output-format".to_string());
                args.push("stream-json".to_string());
                if cmd.read_only {
                    args.push("--max-turns".to_string());
                    args.push("1".to_string());
                }

                if let Some(ref model) = cmd.model {
                    args.push("--model".to_string());
                    args.push(model.clone());
                }
            }
            AgenticCliKind::Codex => {
                args.push("exec".to_string());
                if use_stdin {
                    args.push("-".to_string());
                } else {
                    args.push(cmd.prompt.clone());
                }
                args.push("--sandbox".to_string());
                args.push(if cmd.read_only { "read-only" } else { "workspace-write" }.to_string());
                args.push("--ephemeral".to_string());
                args.push("--json".to_string());

                if let Some(ref model) = cmd.model {
                    args.push("--model".to_string());
                    args.push(model.clone());
                }
            }
        }

        args.extend(cmd.extra_args.clone());
        args
    }

    /// Dispatches an agentic task to the requested CLI with streaming NDJSON capture and timeout.
    pub async fn dispatch(cmd: &AgenticCliCommand) -> Result<HarnessOutput, CoreError> {
        let binary_name = cmd.cli.binary_name();
        let executable_path = resolve_cli_executable(binary_name).ok_or_else(|| {
            CoreError::SubprocessError(format!(
                "Agentic CLI executable '{}' was not found on the host machine",
                binary_name
            ))
        })?;

        let use_stdin = Self::should_use_stdin(cmd);
        let args = Self::build_arguments(cmd);
        let start_time = Instant::now();

        info!(
            target: "souls_core::harness",
            "Dispatching agentic CLI task: exe={} argc={} prompt_bytes={} use_stdin={} read_only={} cwd={}",
            executable_path.display(),
            args.len(),
            cmd.prompt.len(),
            use_stdin,
            cmd.read_only,
            cmd.working_dir.display()
        );

        let mut process = Command::new(&executable_path);
        process
            .args(&args)
            .current_dir(&cmd.working_dir)
            .stdin(if use_stdin {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        apply_headless_git_env(&mut process);

        let mut child = process.spawn().map_err(|e| {
            CoreError::SubprocessError(format!(
                "Failed to spawn agentic CLI '{}': {e}",
                executable_path.display()
            ))
        })?;
        let _job_guard = crate::subprocess_guard::WindowsJobGuard::new()
            .ok()
            .and_then(|g| g.assign_child(&child).ok().map(|()| g));

        let stdin_writer_task = if use_stdin {
            child.stdin.take().map(|mut stdin| {
                let prompt_bytes = cmd.prompt.as_bytes().to_vec();
                tokio::spawn(async move {
                    let _ = stdin.write_all(&prompt_bytes).await;
                    let _ = stdin.shutdown().await;
                })
            })
        } else {
            None
        };

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| CoreError::SubprocessError("Failed to capture stdout pipe".to_string()))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| CoreError::SubprocessError("Failed to capture stderr pipe".to_string()))?;

        let mut stdout_reader = BufReader::new(stdout).lines();
        let mut stderr_reader = BufReader::new(stderr).lines();

        let mut stdout_accum = String::new();
        let mut stderr_accum = String::new();
        let mut events = Vec::new();

        let timeout_duration = Duration::from_secs(cmd.timeout_secs);
        let timeout_future = tokio::time::sleep(timeout_duration);
        tokio::pin!(timeout_future);

        let mut child_exited = false;
        let mut stdout_eof = false;
        let mut stderr_eof = false;
        let mut exit_status = None;

        loop {
            if child_exited && stdout_eof && stderr_eof {
                break;
            }
            tokio::select! {
                _ = &mut timeout_future => {
                    if let Some(handle) = stdin_writer_task {
                        handle.abort();
                    }
                    let _ = child.start_kill();
                    let _ = tokio::time::timeout(Duration::from_secs(2), child.wait()).await;
                    error!(
                        target: "souls_core::harness",
                        "Agentic CLI execution timed out after {} seconds: killed pid {:?}",
                        cmd.timeout_secs,
                        child.id()
                    );
                    return Err(CoreError::SubprocessError(format!(
                        "Agentic CLI '{}' timed out after {} seconds",
                        binary_name,
                        cmd.timeout_secs
                    )));
                }
                line_res = stdout_reader.next_line(), if !stdout_eof => {
                    match line_res {
                        Ok(Some(line)) => {
                            let now_ms = Utc::now().timestamp_millis();
                            stdout_accum.push_str(&line);
                            stdout_accum.push('\n');

                            // Parse NDJSON event if valid
                            if let Ok(json_val) = serde_json::from_str::<serde_json::Value>(&line) {
                                let event_type = json_val.get("type")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("event")
                                    .to_string();
                                events.push(HarnessEvent {
                                    event_type,
                                    raw_json: Some(json_val),
                                    text_snippet: None,
                                    timestamp_ms: now_ms,
                                });
                            } else {
                                events.push(HarnessEvent {
                                    event_type: "text".to_string(),
                                    raw_json: None,
                                    text_snippet: Some(line),
                                    timestamp_ms: now_ms,
                                });
                            }
                        }
                        Ok(None) => {
                            stdout_eof = true;
                        }
                        Err(e) => {
                            warn!(target: "souls_core::harness", "Error reading stdout line: {e}");
                            stdout_eof = true;
                        }
                    }
                }
                err_line_res = stderr_reader.next_line(), if !stderr_eof => {
                    match err_line_res {
                        Ok(Some(line)) => {
                            if stderr_accum.len() < 65_536 {
                                stderr_accum.push_str(&line);
                                stderr_accum.push('\n');
                            }
                        }
                        Ok(None) | Err(_) => {
                            stderr_eof = true;
                        }
                    }
                }
                status_res = child.wait(), if !child_exited => {
                    match status_res {
                        Ok(status) => {
                            exit_status = Some(status);
                            child_exited = true;
                        }
                        Err(e) => {
                            if let Some(handle) = stdin_writer_task {
                                handle.abort();
                            }
                            return Err(CoreError::SubprocessError(format!("Error waiting for CLI child: {e}")));
                        }
                    }
                }
            }
        }

        if let Some(handle) = stdin_writer_task {
            let _ = tokio::time::timeout(Duration::from_millis(250), handle).await;
        }

        let duration_ms = start_time.elapsed().as_millis() as u64;
        let status = exit_status.ok_or_else(|| CoreError::SubprocessError("Child process exited without status".to_string()))?;
        let exit_code = status.code().unwrap_or(-1);
        let success = status.success();

        let mut restored_files = Vec::new();
        if !success && cmd.auto_restore_on_failure {
            warn!(
                target: "souls_core::harness",
                "Agentic CLI exited with error code {}. Triggering transactional git restore in {}",
                exit_code,
                cmd.working_dir.display()
            );
            restored_files = Self::git_restore_dirty_files(&cmd.working_dir).await;
        }

        info!(
            target: "souls_core::harness",
            "Agentic CLI finished: exit_code={} success={} duration_ms={} events={} restored={}",
            exit_code,
            success,
            duration_ms,
            events.len(),
            restored_files.len()
        );

        Ok(HarnessOutput {
            cli: cmd.cli.clone(),
            exit_code,
            success,
            stdout: stdout_accum,
            stderr: stderr_accum,
            duration_ms,
            events,
            restored_files,
        })
    }

    /// Transactionally rolls back any unstaged/staged dirty git files caused by a failed execution.
    pub async fn git_restore_dirty_files(working_dir: &Path) -> Vec<String> {
        let mut status_cmd = Command::new("git");
        status_cmd
            .arg("status")
            .arg("--porcelain")
            .current_dir(working_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        apply_headless_git_env(&mut status_cmd);
        let status_child = match status_cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                warn!("git status failed in git_restore_dirty_files: {e}");
                return Vec::new();
            }
        };
        let _status_job = crate::subprocess_guard::WindowsJobGuard::new()
            .ok()
            .and_then(|g| g.assign_child(&status_child).ok().map(|()| g));
        let status_output = match tokio::time::timeout(Duration::from_secs(15), status_child.wait_with_output()).await {
            Ok(Ok(out)) if out.status.success() => String::from_utf8_lossy(&out.stdout).to_string(),
            Ok(Ok(_)) => return Vec::new(),
            Ok(Err(e)) => {
                warn!("git status failed in git_restore_dirty_files: {e}");
                return Vec::new();
            }
            Err(_) => {
                warn!("git status timed out after 15s in git_restore_dirty_files");
                return Vec::new();
            }
        };

        let mut dirty_files = Vec::new();
        for line in status_output.lines() {
            if line.len() >= 4 {
                // git status --porcelain outputs "XY filename" (2 chars status + 1 char space + filename)
                let file_path = line[3..].trim().to_string();
                if !file_path.is_empty() {
                    dirty_files.push(file_path);
                }
            }
        }

        if dirty_files.is_empty() {
            return Vec::new();
        }

        let mut restore_cmd = Command::new("git");
        restore_cmd
            .arg("restore")
            .arg("--staged")
            .arg("--worktree")
            .arg(".")
            .current_dir(working_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        apply_headless_git_env(&mut restore_cmd);
        if let Ok(restore_child) = restore_cmd.spawn() {
            let _restore_job = crate::subprocess_guard::WindowsJobGuard::new()
                .ok()
                .and_then(|g| g.assign_child(&restore_child).ok().map(|()| g));
            match tokio::time::timeout(Duration::from_secs(15), restore_child.wait_with_output()).await {
                Ok(Ok(out)) if !out.status.success() => {
                    warn!(
                        "git restore exited with {:?} in git_restore_dirty_files",
                        out.status.code()
                    );
                }
                Ok(Err(e)) => {
                    warn!("git restore failed in git_restore_dirty_files: {e}");
                }
                Err(_) => {
                    warn!("git restore timed out after 15s in git_restore_dirty_files");
                }
                Ok(Ok(_)) => {}
            }
        } else {
            warn!("git restore failed to spawn in git_restore_dirty_files");
        }

        dirty_files
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bug003_headless_git_env_constants() {
        assert!(HEADLESS_GIT_ENV_VARS.contains(&("GIT_TERMINAL_PROMPT", "0")));
        assert!(HEADLESS_GIT_ENV_VARS.contains(&("GCM_INTERACTIVE", "never")));

        let mut cmd = Command::new("git");
        apply_headless_git_env(&mut cmd);
        let envs: std::collections::HashMap<_, _> = cmd
            .as_std()
            .get_envs()
            .filter_map(|(k, v)| Some((k.to_str()?.to_string(), v?.to_str()?.to_string())))
            .collect();
        assert_eq!(envs.get("GIT_TERMINAL_PROMPT").map(String::as_str), Some("0"));
        assert_eq!(envs.get("GCM_INTERACTIVE").map(String::as_str), Some("never"));
    }

    #[test]
    fn test_build_arguments_read_only_and_stdin_modes() {
        let large_prompt = "X".repeat(25_000);
        for cli in [
            AgenticCliKind::Antigravity,
            AgenticCliKind::ClaudeCode,
            AgenticCliKind::Codex,
        ] {
            let cmd_ro = AgenticCliCommand::new(cli.clone(), "audit only", PathBuf::from("."))
                .with_read_only(true);
            assert!(!cmd_ro.auto_restore_on_failure);
            let args_ro = AgenticHarnessDispatcher::build_arguments(&cmd_ro);
            assert!(!args_ro.iter().any(|a| {
                a.contains("dangerously-skip-permissions")
                    || a.contains("accept-edits")
                    || a == "acceptEdits"
                    || a == "workspace-write"
            }));

            let cmd_stdin = AgenticCliCommand::new(cli.clone(), &large_prompt, PathBuf::from("."))
                .with_read_only(true)
                .with_stdin_prompt(true);
            assert!(AgenticHarnessDispatcher::should_use_stdin(&cmd_stdin));
            let args_stdin = AgenticHarnessDispatcher::build_arguments(&cmd_stdin);
            assert!(!args_stdin.iter().any(|a| a.len() > 1024));
        }
    }

    #[test]
    fn test_extract_final_text_from_ndjson_events() {
        let claude_out = HarnessOutput {
            cli: AgenticCliKind::ClaudeCode,
            exit_code: 0,
            success: true,
            stdout: String::new(),
            stderr: String::new(),
            duration_ms: 10,
            events: vec![
                HarnessEvent {
                    event_type: "system".to_string(),
                    raw_json: Some(serde_json::json!({"type": "system", "subtype": "init"})),
                    text_snippet: None,
                    timestamp_ms: 1,
                },
                HarnessEvent {
                    event_type: "assistant".to_string(),
                    raw_json: Some(serde_json::json!({
                        "type": "assistant",
                        "message": {"content": [{"type": "text", "text": "{\"draft\":true}"}]}
                    })),
                    text_snippet: None,
                    timestamp_ms: 2,
                },
                HarnessEvent {
                    event_type: "result".to_string(),
                    raw_json: Some(serde_json::json!({"type": "result", "result": "{\"ok\":1}"})),
                    text_snippet: None,
                    timestamp_ms: 3,
                },
            ],
            restored_files: Vec::new(),
        };
        assert_eq!(claude_out.extract_final_text(), "{\"ok\":1}");

        let codex_out = HarnessOutput {
            cli: AgenticCliKind::Codex,
            exit_code: 0,
            success: true,
            stdout: String::new(),
            stderr: String::new(),
            duration_ms: 10,
            events: vec![
                HarnessEvent {
                    event_type: "thread.started".to_string(),
                    raw_json: Some(serde_json::json!({"type": "thread.started"})),
                    text_snippet: None,
                    timestamp_ms: 1,
                },
                HarnessEvent {
                    event_type: "item.completed".to_string(),
                    raw_json: Some(serde_json::json!({
                        "type": "item.completed",
                        "item": {"type": "agent_message", "text": "{\"codex\":true}"}
                    })),
                    text_snippet: None,
                    timestamp_ms: 2,
                },
            ],
            restored_files: Vec::new(),
        };
        assert_eq!(codex_out.extract_final_text(), "{\"codex\":true}");

        let plain_out = HarnessOutput {
            cli: AgenticCliKind::Antigravity,
            exit_code: 0,
            success: true,
            stdout: "  {\"plain\":1} \n".to_string(),
            stderr: String::new(),
            duration_ms: 1,
            events: Vec::new(),
            restored_files: Vec::new(),
        };
        assert_eq!(plain_out.extract_final_text(), "{\"plain\":1}");
    }
}
