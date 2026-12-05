//! Stage 1: Canonical URL normalization, SPDX license firewall, CSV/JSON legacy import,
//! and $0.00 GitHub ETag Radar with graceful `git ls-remote` rate-limit fallback.

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use serde_json::Value;
use souls_protocol::{
    AnthropophagyStage, EnqueueRepoItemDto, GitHubRateLimitDto, LicensePolicyStatus,
    PipelineStatus,
};

use crate::error::AnthropophagyError;
use crate::harvester::process::run_bounded_command;
use crate::store::AnthropophagyStore;

/// Normalized GitHub repository identity (`owner/repo` lowercase).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalRepoRef {
    pub project_name: String,
    pub repo_url: String,
    pub owner: String,
    pub repo: String,
}

/// Normalizes URLs (`https://github.com/Owner/Repo.git`, `/tree/main`, `?tab=readme`, `owner/repo`)
/// into canonical lowercase `owner/repo` and `https://github.com/owner/repo`.
pub fn normalize_repo_url(raw: &str) -> Result<CanonicalRepoRef, AnthropophagyError> {
    let mut trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AnthropophagyError::InvalidInput(
            "Empty repository URL".to_string(),
        ));
    }

    // Strip query and fragment
    if let Some((before, _)) = trimmed.split_once('?') {
        trimmed = before;
    }
    if let Some((before, _)) = trimmed.split_once('#') {
        trimmed = before;
    }
    trimmed = trimmed.trim().trim_end_matches('/');

    let path_part = if let Some(rest) = trimmed.strip_prefix("git@github.com:") {
        rest
    } else if let Some(rest) = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
    {
        let lower_host = rest.to_ascii_lowercase();
        if let Some(after) = lower_host.strip_prefix("github.com/") {
            &rest["github.com/".len()..("github.com/".len() + after.len())]
        } else if let Some(after) = lower_host.strip_prefix("www.github.com/") {
            &rest["www.github.com/".len()..("www.github.com/".len() + after.len())]
        } else {
            return Err(AnthropophagyError::InvalidInput(format!(
                "Only GitHub repositories are supported currently: '{raw}'"
            )));
        }
    } else if trimmed.to_ascii_lowercase().starts_with("github.com/") {
        &trimmed["github.com/".len()..]
    } else if trimmed.to_ascii_lowercase().starts_with("www.github.com/") {
        &trimmed["www.github.com/".len()..]
    } else {
        trimmed
    };

    let segments: Vec<&str> = path_part
        .split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if segments.len() < 2 {
        return Err(AnthropophagyError::InvalidInput(format!(
            "Could not extract owner/repo from '{raw}'"
        )));
    }

    let owner = segments[0].to_ascii_lowercase();
    let repo = segments[1]
        .strip_suffix(".git")
        .unwrap_or(segments[1])
        .to_ascii_lowercase();

    if owner.is_empty()
        || repo.is_empty()
        || owner.contains("..")
        || repo.contains("..")
        || !owner
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        || !repo
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
        return Err(AnthropophagyError::InvalidInput(format!(
            "Invalid GitHub owner/repo characters in '{raw}'"
        )));
    }

    let project_name = format!("{owner}/{repo}");
    let repo_url = format!("https://github.com/{project_name}");
    Ok(CanonicalRepoRef {
        project_name,
        repo_url,
        owner,
        repo,
    })
}

/// Parses bulk newline/comma-separated URLs or `owner/repo` strings, deduplicating entries.
pub fn parse_raw_urls_text(raw: &str) -> (Vec<CanonicalRepoRef>, Vec<String>) {
    let mut seen = HashSet::new();
    let mut valid = Vec::new();
    let mut invalid = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        for part in trimmed.split([',', ';']) {
            let token = part.trim();
            if token.is_empty() {
                continue;
            }
            match normalize_repo_url(token) {
                Ok(canon) => {
                    if seen.insert(canon.project_name.clone()) {
                        valid.push(canon);
                    }
                }
                Err(_) => invalid.push(token.to_string()),
            }
        }
    }

    (valid, invalid)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SpdxTok {
    LParen,
    RParen,
    And,
    Or,
    With,
    Id(String),
}

fn tokenize_spdx(expr: &str) -> Vec<SpdxTok> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = expr.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if ch == '(' {
            tokens.push(SpdxTok::LParen);
            i += 1;
            continue;
        }
        if ch == ')' {
            tokens.push(SpdxTok::RParen);
            i += 1;
            continue;
        }
        if ch == '/' {
            tokens.push(SpdxTok::Or);
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len()
            && !chars[i].is_ascii_whitespace()
            && !matches!(chars[i], '(' | ')' | '/')
        {
            i += 1;
        }
        let word: String = chars[start..i].iter().collect();
        match word.as_str() {
            "AND" => tokens.push(SpdxTok::And),
            "OR" => tokens.push(SpdxTok::Or),
            "WITH" => tokens.push(SpdxTok::With),
            _ => tokens.push(SpdxTok::Id(word)),
        }
    }
    tokens
}

const fn spdx_policy_rank(status: LicensePolicyStatus) -> u8 {
    match status {
        LicensePolicyStatus::Permissive => 0,
        LicensePolicyStatus::Unknown => 1,
        LicensePolicyStatus::Restrictive => 2,
        LicensePolicyStatus::CopyleftViral => 3,
    }
}

fn combine_spdx_and(a: LicensePolicyStatus, b: LicensePolicyStatus) -> LicensePolicyStatus {
    if spdx_policy_rank(a) >= spdx_policy_rank(b) {
        a
    } else {
        b
    }
}

fn combine_spdx_or(a: LicensePolicyStatus, b: LicensePolicyStatus) -> LicensePolicyStatus {
    if spdx_policy_rank(a) <= spdx_policy_rank(b) {
        a
    } else {
        b
    }
}

fn classify_spdx_id(tok: &str) -> LicensePolicyStatus {
    if is_viral_spdx_token(tok) {
        LicensePolicyStatus::CopyleftViral
    } else if is_restrictive_spdx_token(tok) {
        LicensePolicyStatus::Restrictive
    } else if is_permissive_spdx_token(tok) {
        LicensePolicyStatus::Permissive
    } else {
        LicensePolicyStatus::Unknown
    }
}

const MAX_SPDX_DEPTH: usize = 64;

struct SpdxParser<'a> {
    tokens: &'a [SpdxTok],
    pos: usize,
    depth: usize,
}

impl<'a> SpdxParser<'a> {
    fn parse_or(&mut self) -> Option<LicensePolicyStatus> {
        let mut lhs = self.parse_and()?;
        while matches!(self.tokens.get(self.pos), Some(SpdxTok::Or)) {
            self.pos += 1;
            if let Some(rhs) = self.parse_and() {
                lhs = combine_spdx_or(lhs, rhs);
            }
        }
        Some(lhs)
    }

    fn parse_and(&mut self) -> Option<LicensePolicyStatus> {
        let mut lhs = self.parse_atom()?;
        while matches!(self.tokens.get(self.pos), Some(SpdxTok::And)) {
            self.pos += 1;
            if let Some(rhs) = self.parse_atom() {
                lhs = combine_spdx_and(lhs, rhs);
            }
        }
        Some(lhs)
    }

    fn parse_atom(&mut self) -> Option<LicensePolicyStatus> {
        match self.tokens.get(self.pos)? {
            SpdxTok::LParen => {
                if self.depth >= MAX_SPDX_DEPTH {
                    return None;
                }
                self.pos += 1;
                self.depth += 1;
                let inner = self.parse_or();
                self.depth -= 1;
                if matches!(self.tokens.get(self.pos), Some(SpdxTok::RParen)) {
                    self.pos += 1;
                }
                inner
            }
            SpdxTok::Id(id) => {
                let mut status = classify_spdx_id(id);
                self.pos += 1;
                while matches!(self.tokens.get(self.pos), Some(SpdxTok::With)) {
                    self.pos += 1;
                    if let Some(SpdxTok::Id(exc_id)) = self.tokens.get(self.pos) {
                        if is_viral_spdx_token(exc_id) {
                            status = combine_spdx_and(status, LicensePolicyStatus::CopyleftViral);
                        } else if is_restrictive_spdx_token(exc_id) {
                            status = combine_spdx_and(status, LicensePolicyStatus::Restrictive);
                        }
                        self.pos += 1;
                    }
                }
                Some(status)
            }
            SpdxTok::RParen | SpdxTok::And | SpdxTok::Or | SpdxTok::With => None,
        }
    }
}

fn is_viral_spdx_token(tok: &str) -> bool {
    let base = tok.trim_end_matches('+');
    matches!(
        base,
        "AGPL"
            | "GPL"
            | "LGPL"
            | "SSPL"
            | "EUPL"
            | "COMMONS-CLAUSE"
            | "CPAL"
            | "OSL"
            | "CDDL"
            | "EPL"
            | "CC-BY-SA"
    ) || base.starts_with("AGPL-")
        || base.starts_with("GPL-")
        || base.starts_with("LGPL-")
        || base.starts_with("SSPL-")
        || base.starts_with("EUPL-")
        || base.starts_with("COMMONS-CLAUSE-")
        || base.starts_with("CPAL-")
        || base.starts_with("OSL-")
        || base.starts_with("CDDL-")
        || base.starts_with("EPL-")
        || base.starts_with("CC-BY-SA-")
}

fn is_restrictive_spdx_token(tok: &str) -> bool {
    let base = tok.trim_end_matches('+');
    matches!(
        base,
        "UNLICENSED"
            | "BUSL"
            | "ELASTIC"
            | "PROPRIETARY"
            | "SOURCE-AVAILABLE"
            | "FSL"
            | "POLYFORM"
            | "CC-BY-NC"
            | "CC-BY-NC-SA"
            | "CC-BY-NC-ND"
            | "CC-BY-ND"
    ) || base.starts_with("BUSL-")
        || base.starts_with("ELASTIC-")
        || base.starts_with("FSL-")
        || base.starts_with("POLYFORM-")
        || base.starts_with("CC-BY-NC-")
        || base.starts_with("CC-BY-ND-")
}

fn is_permissive_spdx_token(tok: &str) -> bool {
    let base = tok.trim_end_matches('+');
    matches!(
        base,
        "MIT"
            | "MIT-0"
            | "APACHE-2.0"
            | "APACHE"
            | "BSD-2-CLAUSE"
            | "BSD-3-CLAUSE"
            | "BSD"
            | "ISC"
            | "UNLICENSE"
            | "0BSD"
            | "ZLIB"
            | "BSL-1.0"
            | "CC0-1.0"
            | "MPL-2.0"
            | "WTFPL"
    ) || base.starts_with("MIT-")
        || base.starts_with("APACHE-")
        || base.starts_with("BSD-")
}

/// Evaluates an SPDX license expression against the Souls Engine firewall policy,
/// honoring parentheses and `AND` > `OR` operator precedence plus `WITH` exceptions.
pub fn classify_spdx_license(spdx: &str) -> LicensePolicyStatus {
    let normalized = spdx.trim().to_ascii_uppercase();
    if normalized.is_empty()
        || normalized == "NOASSERTION"
        || normalized == "NONE"
        || normalized == "UNKNOWN"
    {
        return LicensePolicyStatus::Unknown;
    }

    let tokens = tokenize_spdx(&normalized);
    if !tokens.is_empty() {
        let mut parser = SpdxParser {
            tokens: &tokens,
            pos: 0,
            depth: 0,
        };
        if let Some(mut parsed) = parser.parse_or() {
            // Fail-safe: if malformed input left trailing non-grammar tokens (e.g. "Foo GPL-3.0"),
            // upgrade conservatively if any trailing identifier is viral or restrictive.
            for tok in &tokens[parser.pos..] {
                if let SpdxTok::Id(id) = tok {
                    let tail_status = classify_spdx_id(id);
                    if matches!(
                        tail_status,
                        LicensePolicyStatus::CopyleftViral | LicensePolicyStatus::Restrictive
                    ) {
                        parsed = combine_spdx_and(parsed, tail_status);
                    }
                }
            }
            return parsed;
        }
    }

    LicensePolicyStatus::Unknown
}

fn split_csv_row(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    let mut in_quotes = false;

    while let Some(c) = chars.next() {
        match c {
            '"' => {
                if in_quotes && chars.peek() == Some(&'"') {
                    current.push('"');
                    chars.next();
                } else {
                    in_quotes = !in_quotes;
                }
            }
            ',' if !in_quotes => {
                fields.push(current.trim().to_string());
                current.clear();
            }
            _ => current.push(c),
        }
    }
    fields.push(current.trim().to_string());
    fields
}

/// Parses CSV text (header-aware, quoted strings supported) into enqueue items.
pub fn parse_legacy_csv(csv_text: &str) -> Vec<EnqueueRepoItemDto> {
    let lines: Vec<&str> = csv_text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.is_empty() {
        return Vec::new();
    }

    let first_cols: Vec<String> = split_csv_row(lines[0])
        .into_iter()
        .map(|c| c.to_ascii_lowercase())
        .collect();

    let url_col = first_cols
        .iter()
        .position(|h| matches!(h.as_str(), "repo_url" | "url" | "project_name" | "repo"));
    let tags_col = first_cols
        .iter()
        .position(|h| matches!(h.as_str(), "tags" | "user_tags" | "batch_tags"));
    let note_col = first_cols
        .iter()
        .position(|h| matches!(h.as_str(), "notes" | "note" | "intake_context_note" | "context"));

    let start_idx = if url_col.is_some() { 1 } else { 0 };
    let url_idx = url_col.unwrap_or(0);
    let mut items = Vec::new();

    for line in &lines[start_idx..] {
        let cols = split_csv_row(line);
        let Some(raw_url) = cols.get(url_idx).map(|s| s.trim()).filter(|s| !s.is_empty()) else {
            continue;
        };
        let user_tags = tags_col
            .and_then(|i| cols.get(i))
            .map(|t| {
                t.split([';', '|', ' '])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let intake_context_note = note_col
            .and_then(|i| cols.get(i))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        items.push(EnqueueRepoItemDto {
            repo_url: raw_url.to_string(),
            user_tags,
            intake_context_note,
        });
    }

    items
}

/// Parses JSON array payload into enqueue items (`EnqueueRepoItemDto[]` or object list with `repo_url`/`project_name`).
pub fn parse_legacy_json(json_text: &str) -> Result<Vec<EnqueueRepoItemDto>, AnthropophagyError> {
    let val: Value = serde_json::from_str(json_text)?;
    let arr = val.as_array().ok_or_else(|| {
        AnthropophagyError::InvalidInput("Legacy JSON import must be a JSON array".to_string())
    })?;

    let mut out = Vec::new();
    for entry in arr {
        if let Some(s) = entry.as_str() {
            out.push(EnqueueRepoItemDto {
                repo_url: s.to_string(),
                user_tags: Vec::new(),
                intake_context_note: None,
            });
            continue;
        }
        if let Some(obj) = entry.as_object() {
            let repo_url = obj
                .get("repo_url")
                .or_else(|| obj.get("url"))
                .or_else(|| obj.get("project_name"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if repo_url.is_empty() {
                continue;
            }
            let user_tags = obj
                .get("user_tags")
                .or_else(|| obj.get("tags"))
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let intake_context_note = obj
                .get("intake_context_note")
                .or_else(|| obj.get("notes"))
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            out.push(EnqueueRepoItemDto {
                repo_url: repo_url.to_string(),
                user_tags,
                intake_context_note,
            });
        }
    }
    Ok(out)
}

/// Metadata snapshot gathered at $0.00 via GitHub API / `git ls-remote`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GitHubRadarSnapshot {
    pub canonical_project_name: String,
    pub etag: Option<String>,
    pub not_modified: bool,
    pub latest_online_version: Option<String>,
    pub version_drift_detected: bool,
    pub stars_count: u64,
    pub forks_count: u64,
    pub open_issues_count: u64,
    pub description: String,
    pub default_branch: String,
    pub spdx_license: String,
    pub license_policy: LicensePolicyStatus,
    pub archived: bool,
    pub pushed_at: String,
    pub raw_community_json: String,
}

/// Zero-LLM GitHub Radar client supporting ETag caching and `git ls-remote` rate-limit fallback.
#[derive(Clone)]
pub struct GitHubRadarClient {
    http: reqwest::Client,
    token: Option<String>,
    last_rate_limit: Arc<RwLock<GitHubRateLimitDto>>,
}

impl GitHubRadarClient {
    /// Creates a new GitHub Radar client using an optional Personal Access Token.
    pub fn new(token: Option<String>) -> Self {
        let clean_token = token
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty());
        let token_configured = clean_token.is_some();
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_default();
        Self {
            http,
            token: clean_token,
            last_rate_limit: Arc::new(RwLock::new(GitHubRateLimitDto {
                token_configured,
                ..Default::default()
            })),
        }
    }

    /// Returns the most recently observed GitHub API rate-limit telemetry.
    pub fn rate_limit(&self) -> GitHubRateLimitDto {
        self.last_rate_limit
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| GitHubRateLimitDto {
                token_configured: self.token.is_some(),
                ..Default::default()
            })
    }

    fn update_rate_limit_headers(&self, headers: &reqwest::header::HeaderMap) {
        let remaining = headers
            .get("x-ratelimit-remaining")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u32>().ok());
        let limit = headers
            .get("x-ratelimit-limit")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u32>().ok());
        let reset_epoch = headers
            .get("x-ratelimit-reset")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<i64>().ok());

        if let Ok(mut guard) = self.last_rate_limit.write() {
            guard.token_configured = self.token.is_some();
            if remaining.is_some() {
                guard.remaining = remaining;
            }
            if limit.is_some() {
                guard.limit = limit;
            }
            if reset_epoch.is_some() {
                guard.reset_epoch = reset_epoch;
            }
        }
    }

    fn apply_auth_headers(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        let mut builder = req
            .header("User-Agent", "souls-engine-anthropophagy/0.9.5")
            .header("Accept", "application/vnd.github+json");
        if let Some(tok) = &self.token {
            builder = builder.bearer_auth(tok);
        }
        builder
    }

    /// Queries GitHub metadata with ETag conditional caching and `git ls-remote` fallback on rate limit.
    pub async fn fetch_repo_radar(
        &self,
        owner: &str,
        repo: &str,
        prev_etag: Option<&str>,
        analyzed_version: &str,
    ) -> Result<GitHubRadarSnapshot, AnthropophagyError> {
        let api_url = format!("https://api.github.com/repos/{owner}/{repo}");
        let mut req = self.apply_auth_headers(self.http.get(&api_url));
        if let Some(etag) = prev_etag.filter(|s| !s.trim().is_empty()) {
            req = req.header("If-None-Match", etag);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| AnthropophagyError::Http(format!("GitHub API request failed: {e}")))?;
        self.update_rate_limit_headers(resp.headers());

        let new_etag = resp
            .headers()
            .get(reqwest::header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);

        let status = resp.status();
        if status == reqwest::StatusCode::NOT_MODIFIED {
            return Ok(GitHubRadarSnapshot {
                canonical_project_name: format!("{owner}/{repo}").to_ascii_lowercase(),
                etag: new_etag.or_else(|| prev_etag.map(str::to_string)),
                not_modified: true,
                ..Default::default()
            });
        }

        if status == reqwest::StatusCode::FORBIDDEN || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            // Graceful fallback via `git ls-remote` (no API quota needed)
            let repo_url = format!("https://github.com/{owner}/{repo}.git");
            if let Some(sha) = ls_remote_head_sha(&repo_url).await {
                let trimmed_analyzed = analyzed_version.trim();
                let (latest_online_version, drift) = if !trimmed_analyzed.is_empty()
                    && is_hex_commit_sha(trimmed_analyzed)
                {
                    let a = trimmed_analyzed.to_ascii_lowercase();
                    let b = sha.trim().to_ascii_lowercase();
                    let same = a.starts_with(&b) || b.starts_with(&a);
                    (Some(sha), !same)
                } else {
                    // Do not compare release tags (e.g. "v1.2.3") against raw commit SHAs
                    (None, false)
                };
                return Ok(GitHubRadarSnapshot {
                    canonical_project_name: format!("{owner}/{repo}").to_ascii_lowercase(),
                    etag: new_etag,
                    latest_online_version,
                    version_drift_detected: drift,
                    ..Default::default()
                });
            }
            return Err(AnthropophagyError::Http(format!(
                "GitHub API rate-limited ({status}) and git ls-remote failed for {owner}/{repo}"
            )));
        }

        if !status.is_success() {
            return Err(AnthropophagyError::Http(format!(
                "GitHub API returned {status} for {owner}/{repo}"
            )));
        }

        let body_text = resp
            .text()
            .await
            .map_err(|e| AnthropophagyError::Http(format!("Failed reading GitHub response: {e}")))?;
        let json: Value = serde_json::from_str(&body_text)?;

        let canonical_project_name = json
            .get("full_name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_else(|| format!("{owner}/{repo}").to_ascii_lowercase());
        let stars_count = json
            .get("stargazers_count")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let forks_count = json
            .get("forks_count")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let open_issues_count = json
            .get("open_issues_count")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let description = json
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let default_branch = json
            .get("default_branch")
            .and_then(|v| v.as_str())
            .unwrap_or("main")
            .to_string();
        let spdx_license = json
            .get("license")
            .and_then(|l| l.get("spdx_id"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let archived = json
            .get("archived")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let pushed_at = json
            .get("pushed_at")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        let latest_online_version = self
            .resolve_latest_online_version(owner, repo, &default_branch)
            .await;
        let version_drift_detected = match (&latest_online_version, analyzed_version.trim()) {
            (Some(online), analyzed) if !analyzed.is_empty() => online != analyzed,
            _ => false,
        };

        Ok(GitHubRadarSnapshot {
            canonical_project_name,
            etag: new_etag,
            not_modified: false,
            latest_online_version,
            version_drift_detected,
            stars_count,
            forks_count,
            open_issues_count,
            description,
            default_branch,
            license_policy: classify_spdx_license(&spdx_license),
            spdx_license,
            archived,
            pushed_at,
            raw_community_json: body_text,
        })
    }

    async fn resolve_latest_online_version(
        &self,
        owner: &str,
        repo: &str,
        default_branch: &str,
    ) -> Option<String> {
        let rel_url = format!("https://api.github.com/repos/{owner}/{repo}/releases/latest");
        if let Ok(resp) = self.apply_auth_headers(self.http.get(&rel_url)).send().await {
            self.update_rate_limit_headers(resp.headers());
            let st = resp.status();
            if st == reqwest::StatusCode::FORBIDDEN || st == reqwest::StatusCode::TOO_MANY_REQUESTS {
                return None;
            }
            if st.is_success() {
                if let Ok(v) = resp.json::<Value>().await {
                    if let Some(tag) = v.get("tag_name").and_then(|t| t.as_str()) {
                        if !tag.trim().is_empty() {
                            return Some(tag.trim().to_string());
                        }
                    }
                }
            }
        }

        let tags_url = format!("https://api.github.com/repos/{owner}/{repo}/tags?per_page=1");
        if let Ok(resp) = self.apply_auth_headers(self.http.get(&tags_url)).send().await {
            self.update_rate_limit_headers(resp.headers());
            let st = resp.status();
            if st == reqwest::StatusCode::FORBIDDEN || st == reqwest::StatusCode::TOO_MANY_REQUESTS {
                return None;
            }
            if st.is_success() {
                if let Ok(v) = resp.json::<Value>().await {
                    if let Some(tag) = v
                        .as_array()
                        .and_then(|arr| arr.first())
                        .and_then(|item| item.get("name"))
                        .and_then(|n| n.as_str())
                    {
                        if !tag.trim().is_empty() {
                            return Some(tag.trim().to_string());
                        }
                    }
                }
            }
        }

        let commit_url =
            format!("https://api.github.com/repos/{owner}/{repo}/commits/{default_branch}");
        if let Ok(resp) = self.apply_auth_headers(self.http.get(&commit_url)).send().await {
            self.update_rate_limit_headers(resp.headers());
            let st = resp.status();
            if st == reqwest::StatusCode::FORBIDDEN || st == reqwest::StatusCode::TOO_MANY_REQUESTS {
                return None;
            }
            if st.is_success() {
                if let Ok(v) = resp.json::<Value>().await {
                    if let Some(sha) = v.get("sha").and_then(|s| s.as_str()) {
                        let short: String = sha.chars().take(10).collect();
                        if !short.is_empty() {
                            return Some(short);
                        }
                    }
                }
            }
        }

        None
    }

    /// Executes Stage 1 Intake Radar for an existing repository in `AnthropophagyStore`.
    pub async fn run_intake_radar_for_repo(
        &self,
        store: &AnthropophagyStore,
        project_name: &str,
    ) -> Result<PipelineStatus, AnthropophagyError> {
        let row = sqlx::query(
            "SELECT repo_url, etag, analyzed_version FROM anthropophagy_repos WHERE project_name = ?",
        )
        .bind(project_name)
        .fetch_optional(store.pool())
        .await?;

        let Some(row) = row else {
            return Err(AnthropophagyError::NotFound(format!(
                "Repository '{project_name}' not found"
            )));
        };

        use sqlx::Row as _;
        let repo_url: String = row.try_get("repo_url")?;
        let etag: Option<String> = row.try_get("etag")?;
        let analyzed_version: String = row.try_get("analyzed_version")?;
        let canon = normalize_repo_url(&repo_url)?;

        let snap = self
            .fetch_repo_radar(
                &canon.owner,
                &canon.repo,
                etag.as_deref(),
                &analyzed_version,
            )
            .await?;

        if !snap.not_modified {
            store
                .update_repo_radar_meta(
                    project_name,
                    snap.etag.as_deref(),
                    snap.latest_online_version.as_deref(),
                    snap.version_drift_detected,
                    snap.stars_count,
                    &snap.spdx_license,
                    snap.license_policy,
                )
                .await?;
        }

        let next_status = if snap.archived {
            PipelineStatus::ShortCircuited
        } else {
            PipelineStatus::QueuedForTriage
        };

        store
            .update_repo_status(
                project_name,
                next_status,
                Some(AnthropophagyStage::IntakeRadar),
                if snap.archived {
                    Some("Repository is archived on GitHub")
                } else {
                    None
                },
                false,
            )
            .await?;

        Ok(next_status)
    }
}

fn is_hex_commit_sha(raw: &str) -> bool {
    let trimmed = raw.trim();
    (7..=40).contains(&trimmed.len()) && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
}

async fn ls_remote_head_sha(repo_url: &str) -> Option<String> {
    let trimmed = repo_url.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') {
        return None;
    }
    let args = vec![
        "-c".to_string(),
        "protocol.ext.allow=never".to_string(),
        "ls-remote".to_string(),
        "--".to_string(),
        trimmed.to_string(),
        "HEAD".to_string(),
    ];
    let out = run_bounded_command(
        Path::new("git"),
        &args,
        None,
        Duration::from_secs(15),
        false,
    )
    .await
    .ok()?;
    if out.timed_out || out.status_code != Some(0) {
        return None;
    }
    let first_tok = out.stdout.split_whitespace().next()?;
    let short: String = first_tok.chars().take(10).collect();
    if short.is_empty() {
        None
    } else {
        Some(short)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spdx_with_exceptions_expanded_ids_and_depth_cap() {
        assert_eq!(
            classify_spdx_license("Apache-2.0 WITH Commons-Clause"),
            LicensePolicyStatus::CopyleftViral
        );
        assert_eq!(
            classify_spdx_license("MIT WITH Commons-Clause-1.0"),
            LicensePolicyStatus::CopyleftViral
        );
        assert_eq!(
            classify_spdx_license("Apache-2.0 WITH LLVM-exception"),
            LicensePolicyStatus::Permissive
        );

        for restrictive in ["CC-BY-NC-4.0", "FSL-1.1-MIT", "PolyForm-Noncommercial-1.0.0"] {
            assert_eq!(
                classify_spdx_license(restrictive),
                LicensePolicyStatus::Restrictive,
                "Expected Restrictive for {restrictive}"
            );
        }

        for viral in ["CC-BY-SA-4.0", "CPAL-1.0", "OSL-3.0", "CDDL-1.0", "EPL-2.0"] {
            assert_eq!(
                classify_spdx_license(viral),
                LicensePolicyStatus::CopyleftViral,
                "Expected CopyleftViral for {viral}"
            );
        }

        let deep_expr = format!("{}MIT{}", "(".repeat(100), ")".repeat(100));
        assert_eq!(classify_spdx_license(&deep_expr), LicensePolicyStatus::Unknown);
    }
}
