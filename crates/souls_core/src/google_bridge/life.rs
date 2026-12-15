//! Life Hub personal productivity integrations:
//! - Google Tasks API + Obsidian Quick Capture (replacing Keep for personal `@gmail.com`)
//! - Google People/Contacts search + deterministic upcoming birthday detector
//! - Google Maps Routes API v2 (`TRAFFIC_AWARE` + `X-Goog-FieldMask`) + commute departure alerts
//! - YouTube Innertube transcript extraction + pure-Rust XML/SRV3 parser + disk cache

use super::oauth::{find_binary_on_path, percent_encode};
use super::security::sanitize_for_external_llm;
use super::session::{generate_entropy_bytes, write_bytes_atomic, write_json_atomic_lf};
use super::workspace::parse_json_response;
use crate::error::CoreError;
use chrono::{Datelike, DateTime, Duration as ChronoDuration, NaiveDate, Utc};
use dashmap::DashMap;
use serde_json::{json, Value};
use souls_protocol::google::{
    CommuteCheckRequestDto, CommuteCheckResponseDto, CommuteProviderKind, CommuteRouteAlertDto,
    ContactCardDto, GoogleAccountKind, GoogleTaskDto, YouTubeSearchItemDto,
    YouTubeVideoSummaryDto,
};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

// ============================================================================
// 1. Google Tasks + Obsidian Quick Capture + Keep Enterprise Eligibility
// ============================================================================

/// REST client for Google Tasks API v1.
#[derive(Debug, Clone)]
pub struct GoogleTasksClient {
    http: reqwest::Client,
    base_url: String,
}

impl Default for GoogleTasksClient {
    fn default() -> Self {
        Self::new()
    }
}

impl GoogleTasksClient {
    /// Creates a Google Tasks client targeting production endpoints.
    pub fn new() -> Self {
        Self::with_base_url("https://tasks.googleapis.com/tasks/v1")
    }

    /// Creates a Google Tasks client with a custom base URL for mock testing.
    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        Self {
            http,
            base_url: base_url.into().trim_end_matches('/').to_string(),
        }
    }

    /// Lists tasks in `tasklist_id` (defaults to `@default` when empty).
    pub async fn list_tasks(
        &self,
        access_token: &str,
        tasklist_id: &str,
        show_completed: bool,
    ) -> Result<Vec<GoogleTaskDto>, CoreError> {
        let list_id = if tasklist_id.trim().is_empty() {
            "@default"
        } else {
            tasklist_id.trim()
        };
        let url = format!(
            "{}/lists/{}/tasks?showCompleted={}",
            self.base_url,
            percent_encode(list_id),
            show_completed
        );

        let resp = self
            .http
            .get(&url)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| CoreError::SubprocessError(format!("Tasks list failed: {e}")))?;
        let val = parse_json_response(resp, &url).await?;
        let items = val
            .get("items")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        Ok(items
            .iter()
            .map(|item| parse_task_dto(list_id, item))
            .collect())
    }

    /// Creates a new task in `tasklist_id` (`Tier1SafeReversible`).
    pub async fn create_task(
        &self,
        access_token: &str,
        tasklist_id: &str,
        title: &str,
        notes: Option<&str>,
        due_rfc3339: Option<&str>,
    ) -> Result<GoogleTaskDto, CoreError> {
        let list_id = if tasklist_id.trim().is_empty() {
            "@default"
        } else {
            tasklist_id.trim()
        };
        let url = format!("{}/lists/{}/tasks", self.base_url, percent_encode(list_id));

        let mut payload = json!({ "title": title });
        if let Some(n) = notes.filter(|s| !s.trim().is_empty()) {
            payload["notes"] = json!(n);
        }
        if let Some(d) = due_rfc3339.filter(|s| !s.trim().is_empty()) {
            payload["due"] = json!(d);
        }

        let resp = self
            .http
            .post(&url)
            .bearer_auth(access_token)
            .json(&payload)
            .send()
            .await
            .map_err(|e| CoreError::SubprocessError(format!("Tasks create failed: {e}")))?;
        let val = parse_json_response(resp, &url).await?;
        Ok(parse_task_dto(list_id, &val))
    }

    /// Marks an existing task as `"completed"` (`Tier1SafeReversible`).
    pub async fn complete_task(
        &self,
        access_token: &str,
        tasklist_id: &str,
        task_id: &str,
    ) -> Result<GoogleTaskDto, CoreError> {
        let list_id = if tasklist_id.trim().is_empty() {
            "@default"
        } else {
            tasklist_id.trim()
        };
        let url = format!(
            "{}/lists/{}/tasks/{}",
            self.base_url,
            percent_encode(list_id),
            percent_encode(task_id)
        );

        let resp = self
            .http
            .patch(&url)
            .bearer_auth(access_token)
            .json(&json!({ "status": "completed" }))
            .send()
            .await
            .map_err(|e| CoreError::SubprocessError(format!("Tasks complete failed: {e}")))?;
        let val = parse_json_response(resp, &url).await?;
        Ok(parse_task_dto(list_id, &val))
    }
}

/// Writes a PII-redacted, pure-LF Markdown quick-capture note with YAML frontmatter
/// into `staging_inbox_dir` (Obsidian vault `staging/inbox/` fallback for Google Keep).
/// Rejects any target path inside immutable `raw/` per vault governance (`BUG-002`).
pub fn quick_capture_to_obsidian(
    staging_inbox_dir: &Path,
    title: &str,
    body: &str,
    tags: &[String],
) -> Result<PathBuf, CoreError> {
    if staging_inbox_dir.components().any(|comp| {
        matches!(
            comp,
            std::path::Component::Normal(seg) if seg.to_string_lossy().eq_ignore_ascii_case("raw")
        )
    }) {
        return Err(CoreError::SubprocessError(format!(
            "Refusing quick capture into immutable raw/ directory '{}'; use staging/inbox/ instead.",
            staging_inbox_dir.display()
        )));
    }

    let clean_title = sanitize_for_external_llm(title).replace("\r\n", "\n");
    let clean_body = sanitize_for_external_llm(body).replace("\r\n", "\n");

    let slug = sanitize_slug(&clean_title);
    let now = Utc::now();
    let suffix_bytes: [u8; 3] = generate_entropy_bytes();
    let suffix = format!("{:02x}{:02x}{:02x}", suffix_bytes[0], suffix_bytes[1], suffix_bytes[2]);
    let filename = format!("{}_{}_{}.md", now.format("%Y%m%d_%H%M%S"), slug, suffix);

    fs::create_dir_all(staging_inbox_dir).map_err(|e| {
        CoreError::SubprocessError(format!(
            "Failed to create Obsidian quick capture directory '{}': {e}",
            staging_inbox_dir.display()
        ))
    })?;

    let target_path = staging_inbox_dir.join(&filename);
    let mut clean_tags: Vec<String> = tags
        .iter()
        .map(|t| t.trim().trim_start_matches('#').to_string())
        .filter(|t| !t.is_empty())
        .collect();
    if !clean_tags.iter().any(|t| t == "quick-capture") {
        clean_tags.push("quick-capture".to_string());
    }

    let yaml_title = clean_title.replace('"', "'").replace('\n', " ");
    let yaml_tags = clean_tags
        .iter()
        .map(|t| format!("  - {}", t.replace(['\r', '\n'], " ")))
        .collect::<Vec<_>>()
        .join("\n");

    let markdown = format!(
        "---\ntitle: \"{yaml_title}\"\ncreated_at: \"{}\"\nsource: \"google_quick_capture\"\ntags:\n{yaml_tags}\n---\n\n# {yaml_title}\n\n{clean_body}\n",
        now.to_rfc3339()
    );

    write_bytes_atomic(&target_path, markdown.as_bytes())?;
    Ok(target_path)
}

/// Validates whether a Google account kind can call the enterprise Google Keep API.
/// Returns a clear actionable error for `@gmail.com` personal accounts directing to
/// Google Tasks + Obsidian Quick Capture.
pub fn check_keep_eligibility(kind: GoogleAccountKind) -> Result<(), CoreError> {
    match kind {
        GoogleAccountKind::WorkspaceEnterprise => Ok(()),
        GoogleAccountKind::PersonalGmail | GoogleAccountKind::SecondarySandbox => {
            Err(CoreError::SubprocessError(
                "Google Keep API is restricted to Google Workspace Enterprise accounts with Domain-Wide Delegation. For personal @gmail.com or sandbox accounts, use Google Tasks (`google_tasks`) and Obsidian Quick Capture (`quick_capture_to_obsidian`) instead."
                    .to_string(),
            ))
        }
    }
}

fn sanitize_slug(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= 48 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "capture-note".to_string()
    } else {
        trimmed
    }
}

fn parse_task_dto(list_id: &str, val: &Value) -> GoogleTaskDto {
    GoogleTaskDto {
        id: val
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        tasklist_id: list_id.to_string(),
        title: val
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        notes: val
            .get("notes")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        due_rfc3339: val
            .get("due")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
        status: val
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("needsAction")
            .to_string(),
        updated_at: val
            .get("updated")
            .and_then(|v| v.as_str())
            .map(ToString::to_string),
    }
}

// ============================================================================
// 2. Google Contacts (People API)
// ============================================================================

/// REST client for Google People (Contacts) API v1.
#[derive(Debug, Clone)]
pub struct PeopleClient {
    http: reqwest::Client,
    base_url: String,
}

impl Default for PeopleClient {
    fn default() -> Self {
        Self::new()
    }
}

impl PeopleClient {
    /// Creates a People client targeting production endpoints.
    pub fn new() -> Self {
        Self::with_base_url("https://people.googleapis.com/v1")
    }

    /// Creates a People client with a custom base URL for mock testing.
    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        Self {
            http,
            base_url: base_url.into().trim_end_matches('/').to_string(),
        }
    }

    /// Searches contacts matching `query` via `people:searchContacts`.
    pub async fn search_contacts(
        &self,
        access_token: &str,
        query: &str,
        page_size: usize,
    ) -> Result<Vec<ContactCardDto>, CoreError> {
        let limit = page_size.clamp(1, 30);
        let url = format!(
            "{}/people:searchContacts?query={}&pageSize={}&readMask=names,emailAddresses,phoneNumbers,organizations,birthdays",
            self.base_url,
            percent_encode(query),
            limit
        );

        let resp = self
            .http
            .get(&url)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| CoreError::SubprocessError(format!("People searchContacts failed: {e}")))?;
        let val = parse_json_response(resp, &url).await?;

        let results = val
            .get("results")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        Ok(results
            .iter()
            .filter_map(|item| item.get("person").map(parse_contact_card))
            .collect())
    }

    /// Filters contacts whose birthday falls within `0..=within_days` from `(today_month, today_day)`.
    pub fn upcoming_birthdays(
        contacts: &[ContactCardDto],
        today_month: u32,
        today_day: u32,
        within_days: u32,
    ) -> Vec<ContactCardDto> {
        upcoming_birthdays(contacts, today_month, today_day, within_days)
    }
}

/// Filters contacts whose birthday falls within `0..=within_days` from `(today_month, today_day)`.
pub fn upcoming_birthdays(
    contacts: &[ContactCardDto],
    today_month: u32,
    today_day: u32,
    within_days: u32,
) -> Vec<ContactCardDto> {
    let Some(today) = NaiveDate::from_ymd_opt(2026, today_month, today_day)
        .or_else(|| NaiveDate::from_ymd_opt(2024, today_month, today_day))
    else {
        return Vec::new();
    };

    let mut matched: Vec<(i64, ContactCardDto)> = Vec::new();
    for contact in contacts {
        let Some(ref bday) = contact.birthday else {
            continue;
        };
        let Some((bm, bd)) = parse_birthday_month_day(bday) else {
            continue;
        };

        let same_year = NaiveDate::from_ymd_opt(today.year(), bm, bd).or_else(|| {
            if bm == 2 && bd == 29 {
                NaiveDate::from_ymd_opt(today.year(), 2, 28)
            } else {
                None
            }
        });
        let Some(mut target) = same_year else {
            continue;
        };
        if target < today {
            let next_yr = today.year() + 1;
            target = NaiveDate::from_ymd_opt(next_yr, bm, bd).unwrap_or_else(|| {
                NaiveDate::from_ymd_opt(next_yr, 2, 28).unwrap_or(target)
            });
        }

        let delta = (target - today).num_days();
        if delta >= 0 && delta <= within_days as i64 {
            matched.push((delta, contact.clone()));
        }
    }

    matched.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.display_name.cmp(&b.1.display_name)));
    matched.into_iter().map(|(_, c)| c).collect()
}

fn parse_birthday_month_day(raw: &str) -> Option<(u32, u32)> {
    let clean = raw.trim().trim_start_matches("--");
    let parts: Vec<&str> = clean.split('-').collect();
    match parts.as_slice() {
        [_year, m, d] => Some((m.parse().ok()?, d.parse().ok()?)),
        [m, d] => Some((m.parse().ok()?, d.parse().ok()?)),
        _ => None,
    }
}

fn parse_contact_card(person: &Value) -> ContactCardDto {
    let resource_name = person
        .get("resourceName")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();

    let display_name = person
        .pointer("/names/0/displayName")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown Contact")
        .to_string();

    let emails = person
        .get("emailAddresses")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|e| e.get("value").and_then(|v| v.as_str()).map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();

    let phones = person
        .get("phoneNumbers")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|p| p.get("value").and_then(|v| v.as_str()).map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();

    let organization = person
        .pointer("/organizations/0/name")
        .and_then(|v| v.as_str())
        .map(ToString::to_string);

    let birthday = person.pointer("/birthdays/0/date").and_then(|d| {
        let m = d.get("month").and_then(|v| v.as_u64())?;
        let day = d.get("day").and_then(|v| v.as_u64())?;
        if let Some(y) = d.get("year").and_then(|v| v.as_u64()) {
            Some(format!("{y:04}-{m:02}-{day:02}"))
        } else {
            Some(format!("--{m:02}-{day:02}"))
        }
    });

    ContactCardDto {
        resource_name,
        display_name,
        emails,
        phones,
        organization,
        birthday,
    }
}

// ============================================================================
// 3. Google Maps Routes API v2
// ============================================================================

/// Result of a Maps Routes API v2 `computeRoutes` calculation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteComputation {
    pub duration_seconds: u64,
    pub static_duration_seconds: u64,
    pub distance_meters: u64,
    pub localized_duration: Option<String>,
    pub localized_distance: Option<String>,
}

/// REST client for Google Maps Routes API v2 (`TRAFFIC_AWARE`).
#[derive(Debug, Clone)]
pub struct RoutesV2Client {
    http: reqwest::Client,
    base_url: String,
}

impl Default for RoutesV2Client {
    fn default() -> Self {
        Self::new()
    }
}

impl RoutesV2Client {
    /// Creates a Routes v2 client targeting `https://routes.googleapis.com`.
    pub fn new() -> Self {
        Self::with_base_url("https://routes.googleapis.com")
    }

    /// Creates a Routes v2 client with an overridden base URL for mock testing.
    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        Self {
            http,
            base_url: base_url.into().trim_end_matches('/').to_string(),
        }
    }

    /// Computes a traffic-aware driving route using Google Routes API v2 and `X-Goog-FieldMask`.
    pub async fn compute_route(
        &self,
        api_key: &str,
        origin: &str,
        destination: &str,
    ) -> Result<RouteComputation, CoreError> {
        let url = format!("{}/directions/v2:computeRoutes", self.base_url);
        let body = json!({
            "origin": { "address": origin },
            "destination": { "address": destination },
            "travelMode": "DRIVE",
            "routingPreference": "TRAFFIC_AWARE"
        });

        let resp = self
            .http
            .post(&url)
            .header("X-Goog-Api-Key", api_key)
            .header(
                "X-Goog-FieldMask",
                "routes.duration,routes.staticDuration,routes.distanceMeters,routes.localizedValues",
            )
            .json(&body)
            .send()
            .await
            .map_err(|e| CoreError::SubprocessError(format!("Routes v2 request failed: {e}")))?;

        let val = parse_json_response(resp, &url).await?;
        let route = val
            .pointer("/routes/0")
            .ok_or_else(|| CoreError::SubprocessError("Routes v2 returned no routes".to_string()))?;

        let duration_seconds = route
            .get("duration")
            .and_then(|v| v.as_str())
            .and_then(parse_google_duration_secs)
            .ok_or_else(|| {
                CoreError::SubprocessError("Routes v2 missing valid routes[0].duration".to_string())
            })?;

        let static_duration_seconds = route
            .get("staticDuration")
            .and_then(|v| v.as_str())
            .and_then(parse_google_duration_secs)
            .unwrap_or(duration_seconds);

        let distance_meters = route
            .get("distanceMeters")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);

        let localized_duration = route
            .pointer("/localizedValues/duration/text")
            .and_then(|v| v.as_str())
            .map(ToString::to_string);
        let localized_distance = route
            .pointer("/localizedValues/distance/text")
            .and_then(|v| v.as_str())
            .map(ToString::to_string);

        Ok(RouteComputation {
            duration_seconds,
            static_duration_seconds,
            distance_meters,
            localized_duration,
            localized_distance,
        })
    }

    /// Computes a proactive departure alert for an upcoming calendar event.
    #[allow(clippy::too_many_arguments)]
    pub fn compute_commute_alert(
        event_id: &str,
        event_title: &str,
        event_start_rfc3339: &str,
        destination: &str,
        duration_secs: u64,
        static_duration_secs: u64,
        distance_meters: u64,
        buffer_mins: u32,
    ) -> Result<CommuteRouteAlertDto, CoreError> {
        compute_commute_alert(
            event_id,
            event_title,
            event_start_rfc3339,
            destination,
            duration_secs,
            static_duration_secs,
            distance_meters,
            buffer_mins,
        )
    }
}

/// Computes a proactive departure alert (`CommuteRouteAlertDto`) for a geolocated event.
#[allow(clippy::too_many_arguments)]
pub fn compute_commute_alert(
    event_id: &str,
    event_title: &str,
    event_start_rfc3339: &str,
    destination: &str,
    duration_secs: u64,
    static_duration_secs: u64,
    distance_meters: u64,
    buffer_mins: u32,
) -> Result<CommuteRouteAlertDto, CoreError> {
    let start_dt = DateTime::parse_from_rfc3339(event_start_rfc3339).map_err(|e| {
        CoreError::SubprocessError(format!(
            "Invalid event_start_rfc3339 '{event_start_rfc3339}': {e}"
        ))
    })?;

    let lead_secs = duration_secs.saturating_add((buffer_mins as u64).saturating_mul(60));
    let suggested_departure = start_dt - ChronoDuration::seconds(lead_secs as i64);
    let traffic_delay_seconds = duration_secs as i64 - static_duration_secs as i64;
    let eta_mins = duration_secs.div_ceil(60);
    let delay_mins = (traffic_delay_seconds.max(0) as u64).div_ceil(60);

    let advisory = if traffic_delay_seconds > 180 {
        format!(
            "Traffic delay +{delay_mins}m (ETA {eta_mins}m + {buffer_mins}m buffer): leave by {}.",
            suggested_departure.to_rfc3339()
        )
    } else {
        format!(
            "Normal traffic (ETA {eta_mins}m + {buffer_mins}m buffer): leave by {}.",
            suggested_departure.to_rfc3339()
        )
    };

    Ok(CommuteRouteAlertDto {
        event_id: event_id.to_string(),
        event_title: event_title.to_string(),
        event_start_rfc3339: event_start_rfc3339.to_string(),
        destination: destination.to_string(),
        duration_seconds: duration_secs,
        static_duration_seconds: static_duration_secs,
        traffic_delay_seconds,
        distance_meters,
        suggested_departure_rfc3339: suggested_departure.to_rfc3339(),
        advisory,
    })
}

fn parse_google_duration_secs(raw: &str) -> Option<u64> {
    let trimmed = raw.trim().trim_end_matches('s');
    trimmed
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .map(|v| v.round() as u64)
}

// ============================================================================
// 4. YouTube Transcript Extractor + Cache
// ============================================================================

/// Zero-dependency YouTube Innertube transcript fetcher with local disk cache.
#[derive(Debug, Clone)]
pub struct YouTubeClient {
    http: reqwest::Client,
    base_url: String,
}

impl Default for YouTubeClient {
    fn default() -> Self {
        Self::new()
    }
}

impl YouTubeClient {
    /// Creates a YouTube client targeting `https://www.youtube.com`.
    pub fn new() -> Self {
        Self::with_base_url("https://www.youtube.com")
    }

    /// Creates a YouTube client with an overridden base URL for mock testing.
    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        Self {
            http,
            base_url: base_url.into().trim_end_matches('/').to_string(),
        }
    }

    /// Extracts and validates an 11-character YouTube video ID from a URL or raw ID.
    pub fn extract_video_id(url_or_id: &str) -> Result<String, CoreError> {
        extract_video_id(url_or_id)
    }

    /// Parses YouTube timedtext XML or SRV3 captions into plain text and segment count.
    pub fn parse_captions_xml(xml_or_srv3: &str) -> Result<(String, usize), CoreError> {
        parse_captions_xml(xml_or_srv3)
    }

    /// Fetches a YouTube transcript via Innertube (`ANDROID` client) and caches it under
    /// `<data_dir>/youtube_cache/{video_id}.json`.
    pub async fn fetch_transcript_with_cache(
        &self,
        data_dir: &Path,
        url_or_id: &str,
        preferred_lang: &str,
    ) -> Result<YouTubeVideoSummaryDto, CoreError> {
        let video_id = extract_video_id(url_or_id)?;
        let cache_dir = data_dir.join("youtube_cache");
        let cache_path = cache_dir.join(format!("{video_id}.json"));

        if cache_path.exists() {
            if let Ok(raw) = fs::read_to_string(&cache_path) {
                if let Ok(mut cached_dto) = serde_json::from_str::<YouTubeVideoSummaryDto>(&raw) {
                    cached_dto.cached = true;
                    return Ok(cached_dto);
                }
            }
        }

        let player_url = format!("{}/youtubei/v1/player?prettyPrint=false", self.base_url);
        let player_req = json!({
            "context": {
                "client": {
                    "clientName": "ANDROID",
                    "clientVersion": "20.10.38"
                }
            },
            "videoId": video_id
        });

        let resp = self
            .http
            .post(&player_url)
            .header("Content-Type", "application/json")
            .json(&player_req)
            .send()
            .await
            .map_err(|e| CoreError::WebExtractionError(format!("Innertube player failed: {e}")))?;

        let player_val = parse_json_response(resp, &player_url).await?;
        let title = player_val
            .pointer("/videoDetails/title")
            .and_then(|v| v.as_str())
            .map(ToString::to_string);
        let channel = player_val
            .pointer("/videoDetails/author")
            .and_then(|v| v.as_str())
            .map(ToString::to_string);

        let tracks = player_val
            .pointer("/captions/playerCaptionsTracklistRenderer/captionTracks")
            .and_then(|v| v.as_array())
            .ok_or_else(|| {
                CoreError::WebExtractionError(format!(
                    "No captionTracks returned by Innertube for video '{video_id}'"
                ))
            })?;

        let selected_track = select_caption_track(tracks, preferred_lang).ok_or_else(|| {
            CoreError::WebExtractionError(format!(
                "Empty captionTracks list for video '{video_id}'"
            ))
        })?;

        let track_lang = selected_track
            .get("languageCode")
            .and_then(|v| v.as_str())
            .unwrap_or(preferred_lang)
            .to_string();

        let raw_base_url = selected_track
            .get("baseUrl")
            .and_then(|v| v.as_str())
            .ok_or_else(|| {
                CoreError::WebExtractionError("Caption track missing baseUrl".to_string())
            })?;

        let captions_url = if raw_base_url.starts_with('/') {
            format!("{}{}", self.base_url, raw_base_url)
        } else {
            raw_base_url.to_string()
        };

        let xml_resp = self
            .http
            .get(&captions_url)
            .send()
            .await
            .map_err(|e| {
                CoreError::WebExtractionError(format!("Failed fetching caption track: {e}"))
            })?;
        let xml_status = xml_resp.status();
        let xml_body = xml_resp.text().await.map_err(|e| {
            CoreError::WebExtractionError(format!("Failed reading caption XML: {e}"))
        })?;
        if !xml_status.is_success() {
            return Err(CoreError::WebExtractionError(format!(
                "Caption endpoint returned HTTP {xml_status}: {xml_body}"
            )));
        }

        let (transcript_text, segment_count) = parse_captions_xml(&xml_body)?;
        let summary = YouTubeVideoSummaryDto {
            video_id: video_id.clone(),
            url: format!("https://www.youtube.com/watch?v={video_id}"),
            title,
            channel,
            language: track_lang,
            transcript_text,
            segment_count,
            cached: false,
        };

        fs::create_dir_all(&cache_dir).map_err(CoreError::Io)?;
        write_json_atomic_lf(&cache_path, &summary)?;
        Ok(summary)
    }
}

/// Extracts and validates an 11-character YouTube video ID from a URL or raw ID.
pub fn extract_video_id(url_or_id: &str) -> Result<String, CoreError> {
    let input = url_or_id.trim();
    if is_valid_yt_id(input) {
        return Ok(input.to_string());
    }

    if let Some(idx) = input.find("v=") {
        let rest = &input[idx + 2..];
        let candidate: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        if is_valid_yt_id(&candidate) {
            return Ok(candidate);
        }
    }

    for marker in ["youtu.be/", "/shorts/", "/embed/", "/live/", "/v/"] {
        if let Some(idx) = input.find(marker) {
            let rest = &input[idx + marker.len()..];
            let candidate: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .collect();
            if is_valid_yt_id(&candidate) {
                return Ok(candidate);
            }
        }
    }

    Err(CoreError::WebExtractionError(format!(
        "Could not extract a valid 11-char YouTube video ID from '{url_or_id}'"
    )))
}

fn is_valid_yt_id(s: &str) -> bool {
    s.len() == 11
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn select_caption_track<'a>(tracks: &'a [Value], preferred_lang: &str) -> Option<&'a Value> {
    let pref = preferred_lang.trim().to_ascii_lowercase();
    if !pref.is_empty() {
        if let Some(exact) = tracks.iter().find(|t| {
            t.get("languageCode")
                .and_then(|v| v.as_str())
                .is_some_and(|l| l.eq_ignore_ascii_case(&pref))
        }) {
            return Some(exact);
        }
        let base_pref = pref.split('-').next().unwrap_or(&pref);
        if let Some(prefix) = tracks.iter().find(|t| {
            t.get("languageCode")
                .and_then(|v| v.as_str())
                .is_some_and(|l| l.to_ascii_lowercase().starts_with(base_pref))
        }) {
            return Some(prefix);
        }
    }

    tracks
        .iter()
        .find(|t| {
            t.get("languageCode")
                .and_then(|v| v.as_str())
                .is_some_and(|l| l.to_ascii_lowercase().starts_with("en"))
        })
        .or_else(|| tracks.first())
}

/// Pure-Rust zero-dependency parser for YouTube timedtext XML (`<text>`) and SRV3 (`<p>` / `<s>`).
pub fn parse_captions_xml(xml_or_srv3: &str) -> Result<(String, usize), CoreError> {
    let mut segments = Vec::new();

    // Try SRV3 <p ...>...</p> first if present, otherwise <text ...>...</text>
    let tag_pairs = if xml_or_srv3.contains("<p ") || xml_or_srv3.contains("<p>") {
        extract_xml_tag_bodies(xml_or_srv3, "p")
    } else {
        extract_xml_tag_bodies(xml_or_srv3, "text")
    };

    for raw_inner in tag_pairs {
        let stripped = strip_inner_xml_tags(&raw_inner);
        let decoded = decode_xml_entities(&stripped);
        let collapsed: String = decoded.split_whitespace().collect::<Vec<_>>().join(" ");
        if !collapsed.is_empty() {
            segments.push(collapsed);
        }
    }

    if segments.is_empty() {
        return Err(CoreError::WebExtractionError(
            "No caption segments found in YouTube XML/SRV3 payload".to_string(),
        ));
    }

    let count = segments.len();
    Ok((segments.join("\n"), count))
}

fn extract_xml_tag_bodies(xml: &str, tag: &str) -> Vec<String> {
    let mut bodies = Vec::new();
    let open_prefix = format!("<{tag}");
    let close_tag = format!("</{tag}>");
    let mut cursor = 0usize;

    while let Some(rel_start) = xml[cursor..].find(&open_prefix) {
        let abs_start = cursor + rel_start;
        let after_prefix = abs_start + open_prefix.len();
        let Some(next_byte) = xml.as_bytes().get(after_prefix).copied() else {
            break;
        };
        if next_byte != b'>' && !next_byte.is_ascii_whitespace() {
            cursor = after_prefix;
            continue;
        }

        let Some(rel_gt) = xml[after_prefix..].find('>') else {
            break;
        };
        let gt_pos = after_prefix + rel_gt;
        if gt_pos > 0 && xml.as_bytes()[gt_pos - 1] == b'/' {
            cursor = gt_pos + 1;
            continue;
        }

        let body_start = gt_pos + 1;
        let Some(rel_end) = xml[body_start..].find(&close_tag) else {
            break;
        };
        let body_end = body_start + rel_end;
        bodies.push(xml[body_start..body_end].to_string());
        cursor = body_end + close_tag.len();
    }

    bodies
}

fn strip_inner_xml_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

/// Decodes standard XML entities (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&#39;`, `&apos;`,
/// plus decimal `&#NNN;` and hex `&#xHHH;` character references).
pub fn decode_xml_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let bytes = input.as_bytes();

    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(rel_semi) = input[i..].find(';') {
                if rel_semi <= 12 {
                    let entity = &input[i + 1..i + rel_semi];
                    let decoded = match entity {
                        "amp" => Some('&'),
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "quot" => Some('"'),
                        "apos" => Some('\''),
                        _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                            u32::from_str_radix(&entity[2..], 16)
                                .ok()
                                .and_then(char::from_u32)
                        }
                        _ if entity.starts_with('#') => entity[1..]
                            .parse::<u32>()
                            .ok()
                            .and_then(char::from_u32),
                        _ => None,
                    };
                    if let Some(ch) = decoded {
                        out.push(ch);
                        i += rel_semi + 1;
                        continue;
                    }
                }
            }
        }
        let ch_len = input[i..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&input[i..i + ch_len]);
        i += ch_len;
    }

    out
}

// ============================================================================
// 5. Tráfego em 2 Camadas (Day-0 Free + TomTom Live RAM-Only) & YouTube $0
// ============================================================================

#[derive(Debug, Clone, Copy)]
struct CachedGeoPoint {
    lat: f64,
    lon: f64,
    cached_at: Instant,
}

/// Builds 1-click navigation deep links for Waze and Google Maps without requiring API keys.
pub fn build_navigation_deep_links(origin: &str, destination: &str) -> (String, String) {
    let dest_enc = percent_encode(destination.trim());
    let orig_trimmed = origin.trim();
    let waze_url = format!("https://waze.com/ul?q={dest_enc}&navigate=yes");
    let google_maps_url = if orig_trimmed.is_empty() {
        format!("https://www.google.com/maps/dir/?api=1&destination={dest_enc}&travelmode=driving")
    } else {
        format!(
            "https://www.google.com/maps/dir/?api=1&origin={}&destination={dest_enc}&travelmode=driving",
            percent_encode(orig_trimmed)
        )
    };
    (waze_url, google_maps_url)
}

/// Unified 2-layer commute estimator:
/// - Layer 1 (Day-0 zero-key, always available): Waze/Maps 1-click links + Photon/ORS + Haversine.
/// - Layer 2 (Optional $0 live traffic via TomTom): strict RAM-only TTL geocoding cache (zero SQLite persistence per TomTom ToS).
/// - Layer 3 (Legacy Advanced): Google Routes API v2 fallback when `ROUTES_API_KEY` is provided.
#[derive(Debug, Clone)]
pub struct UnifiedCommuteClient {
    http: reqwest::Client,
    photon_base_url: String,
    tomtom_base_url: String,
    ors_base_url: String,
    google_routes_base_url: Option<String>,
    /// Transient RAM-only cache (never written to disk/SQLite to respect TomTom ToS).
    ram_geo_cache: Arc<DashMap<String, CachedGeoPoint>>,
}

impl Default for UnifiedCommuteClient {
    fn default() -> Self {
        Self::new()
    }
}

impl UnifiedCommuteClient {
    /// Creates a production 2-layer commute client.
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(12))
            .user_agent("SoulsEngine/0.9 (Personal Assistant)")
            .build()
            .unwrap_or_default();
        Self {
            http,
            photon_base_url: "https://photon.komoot.io".to_string(),
            tomtom_base_url: "https://api.tomtom.com".to_string(),
            ors_base_url: "https://api.openrouteservice.org".to_string(),
            google_routes_base_url: None,
            ram_geo_cache: Arc::new(DashMap::new()),
        }
    }

    /// Creates a commute client pointing to local mock endpoints for deterministic tests.
    pub fn with_endpoints(
        photon_base_url: impl Into<String>,
        tomtom_base_url: impl Into<String>,
        ors_base_url: impl Into<String>,
    ) -> Self {
        let mut client = Self::new();
        client.photon_base_url = photon_base_url.into().trim_end_matches('/').to_string();
        client.tomtom_base_url = tomtom_base_url.into().trim_end_matches('/').to_string();
        client.ors_base_url = ors_base_url.into().trim_end_matches('/').to_string();
        client
    }

    /// Overrides the Google Routes API v2 base URL (legacy Layer 3 mock support).
    pub fn with_google_routes_base_url(mut self, base_url: impl Into<String>) -> Self {
        self.google_routes_base_url = Some(base_url.into().trim_end_matches('/').to_string());
        self
    }

    /// Computes a commute estimate with automatic graceful degradation to Day-0 deep links.
    pub async fn check_commute(
        &self,
        req: &CommuteCheckRequestDto,
        tomtom_api_key: Option<&str>,
        ors_api_key: Option<&str>,
        google_routes_api_key: Option<&str>,
    ) -> CommuteCheckResponseDto {
        let (waze_url, google_maps_url) = build_navigation_deep_links(&req.origin, &req.destination);
        let origin_clean = req.origin.trim().to_string();
        let dest_clean = req.destination.trim().to_string();

        if origin_clean.is_empty() || dest_clean.is_empty() {
            return CommuteCheckResponseDto {
                provider: CommuteProviderKind::Day0Estimate,
                provider_label_pt: "Links diretos (Waze / Maps)".to_string(),
                origin: origin_clean,
                destination: dest_clean,
                distance_km: None,
                duration_minutes: None,
                duration_in_traffic_minutes: None,
                traffic_delay_minutes: None,
                waze_url,
                google_maps_url,
                advisory_pt: "Informe origem e destino para estimar o tempo; os links ao vivo já estão prontos.".to_string(),
                live_traffic: false,
            };
        }

        // Layer 2: Optional $0 Live Traffic via TomTom (triggered < 90 min before event or force_live)
        let within_live_window = req.force_live || req.minutes_until_event.is_none_or(|m| m <= 90);
        if within_live_window {
            if let Some(tt_key) = tomtom_api_key.map(str::trim).filter(|k| !k.is_empty()) {
                if let Ok(live) = self
                    .try_tomtom_live(
                        tt_key,
                        &origin_clean,
                        &dest_clean,
                        &waze_url,
                        &google_maps_url,
                    )
                    .await
                {
                    return live;
                }
            }
        }

        // Layer 3 (Legacy): Google Routes API v2 if explicitly configured
        if let Some(g_key) = google_routes_api_key.map(str::trim).filter(|k| !k.is_empty()) {
            let client = match &self.google_routes_base_url {
                Some(base) => RoutesV2Client::with_base_url(base.clone()),
                None => RoutesV2Client::new(),
            };
            if let Ok(route) = client
                .compute_route(g_key, &origin_clean, &dest_clean)
                .await
            {
                let base_mins = (route.static_duration_seconds as f64 / 60.0).ceil() as u32;
                let traffic_mins = (route.duration_seconds as f64 / 60.0).ceil() as u32;
                let delay_mins = traffic_mins.saturating_sub(base_mins);
                let dist_km = ((route.distance_meters as f64 / 100.0).round()) / 10.0;
                return CommuteCheckResponseDto {
                    provider: CommuteProviderKind::GoogleRoutesV2,
                    provider_label_pt: "Trânsito ao vivo (Google Maps)".to_string(),
                    origin: origin_clean,
                    destination: dest_clean,
                    distance_km: Some(dist_km),
                    duration_minutes: Some(base_mins),
                    duration_in_traffic_minutes: Some(traffic_mins),
                    traffic_delay_minutes: Some(delay_mins),
                    waze_url,
                    google_maps_url,
                    advisory_pt: format!(
                        "Estimativa com trânsito: ~{} min ({:.1} km). Confira a rota ao vivo no Waze ou Maps.",
                        traffic_mins, dist_km
                    ),
                    live_traffic: true,
                };
            }
        }

        // Layer 1B: Optional OpenRouteService (free OSM key, CC-BY-SA)
        if let Some(ors_key) = ors_api_key.map(str::trim).filter(|k| !k.is_empty()) {
            if let Ok(ors_res) = self
                .try_ors_route(
                    ors_key,
                    &origin_clean,
                    &dest_clean,
                    &waze_url,
                    &google_maps_url,
                )
                .await
            {
                return ors_res;
            }
        }

        // Layer 1A: Day-0 Zero-Key Photon/OSM + Haversine urban estimate
        if let (Some(orig_pt), Some(dest_pt)) = (
            self.geocode_photon_ram(&origin_clean).await,
            self.geocode_photon_ram(&dest_clean).await,
        ) {
            let straight_km = haversine_km(orig_pt.0, orig_pt.1, dest_pt.0, dest_pt.1);
            let road_km = (straight_km * 1.32).max(0.5);
            let est_minutes = ((road_km / 28.0) * 60.0).ceil().clamp(5.0, 480.0) as u32;
            let rounded_km = (road_km * 10.0).round() / 10.0;
            return CommuteCheckResponseDto {
                provider: CommuteProviderKind::Day0Estimate,
                provider_label_pt: "Estimativa local (gratuita)".to_string(),
                origin: origin_clean,
                destination: dest_clean,
                distance_km: Some(rounded_km),
                duration_minutes: Some(est_minutes),
                duration_in_traffic_minutes: None,
                traffic_delay_minutes: None,
                waze_url,
                google_maps_url,
                advisory_pt: format!(
                    "Trajeto estimado em ~{} min ({:.1} km sem dados de trânsito em tempo real). Abra no Waze para ver o trânsito agora.",
                    est_minutes, rounded_km
                ),
                live_traffic: false,
            };
        }

        // Offline / Geocoding fallback: still deliver ready-to-tap 1-click navigation links
        CommuteCheckResponseDto {
            provider: CommuteProviderKind::Day0Estimate,
            provider_label_pt: "Rotas rápidas (Waze / Maps)".to_string(),
            origin: origin_clean,
            destination: dest_clean,
            distance_km: None,
            duration_minutes: None,
            duration_in_traffic_minutes: None,
            traffic_delay_minutes: None,
            waze_url,
            google_maps_url,
            advisory_pt: "Não foi possível estimar a distância agora. Use os botões Waze ou Google Maps para ver a rota ao vivo.".to_string(),
            live_traffic: false,
        }
    }

    fn cache_get_ram(&self, cache_key: &str) -> Option<(f64, f64)> {
        let entry = self.ram_geo_cache.get(cache_key)?;
        if entry.cached_at.elapsed() <= Duration::from_secs(15 * 60) {
            Some((entry.lat, entry.lon))
        } else {
            drop(entry);
            self.ram_geo_cache.remove(cache_key);
            None
        }
    }

    fn cache_put_ram(&self, cache_key: String, lat: f64, lon: f64) {
        self.ram_geo_cache.insert(
            cache_key,
            CachedGeoPoint {
                lat,
                lon,
                cached_at: Instant::now(),
            },
        );
    }

    async fn geocode_photon_ram(&self, query: &str) -> Option<(f64, f64)> {
        let key = format!("photon:{}", query.trim().to_ascii_lowercase());
        if let Some(hit) = self.cache_get_ram(&key) {
            return Some(hit);
        }
        let url = format!("{}/api/?q={}&limit=1", self.photon_base_url, percent_encode(query));
        let resp = self.http.get(&url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let val: Value = resp.json().await.ok()?;
        let coords = val
            .pointer("/features/0/geometry/coordinates")
            .and_then(|v| v.as_array())?;
        let lon = coords.first()?.as_f64()?;
        let lat = coords.get(1)?.as_f64()?;
        self.cache_put_ram(key, lat, lon);
        Some((lat, lon))
    }

    async fn geocode_tomtom_ram_only(&self, api_key: &str, query: &str) -> Option<(f64, f64)> {
        let key = format!("tomtom_ram:{}", query.trim().to_ascii_lowercase());
        if let Some(hit) = self.cache_get_ram(&key) {
            return Some(hit);
        }
        let url = format!(
            "{}/search/2/geocode/{}.json?limit=1&key={}",
            self.tomtom_base_url,
            percent_encode(query),
            percent_encode(api_key)
        );
        let resp = self.http.get(&url).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let val: Value = resp.json().await.ok()?;
        let pos = val.pointer("/results/0/position")?;
        let lat = pos.get("lat")?.as_f64()?;
        let lon = pos.get("lon")?.as_f64()?;
        // Transient RAM cache only (15m TTL) — never persisted to SQLite/disk per TomTom ToS.
        self.cache_put_ram(key, lat, lon);
        Some((lat, lon))
    }

    async fn try_tomtom_live(
        &self,
        api_key: &str,
        origin: &str,
        destination: &str,
        waze_url: &str,
        google_maps_url: &str,
    ) -> Result<CommuteCheckResponseDto, CoreError> {
        let (orig_lat, orig_lon) = self
            .geocode_tomtom_ram_only(api_key, origin)
            .await
            .ok_or_else(|| CoreError::WebExtractionError("TomTom origin geocode miss".to_string()))?;
        let (dest_lat, dest_lon) = self
            .geocode_tomtom_ram_only(api_key, destination)
            .await
            .ok_or_else(|| CoreError::WebExtractionError("TomTom destination geocode miss".to_string()))?;

        let url = format!(
            "{}/routing/1/calculateRoute/{orig_lat},{orig_lon}:{dest_lat},{dest_lon}/json?traffic=true&travelMode=car&key={}",
            self.tomtom_base_url,
            percent_encode(api_key)
        );
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| CoreError::WebExtractionError(format!("TomTom route failed: {e}")))?;
        let val = parse_json_response(resp, &url).await?;
        let summary = val.pointer("/routes/0/summary").ok_or_else(|| {
            CoreError::WebExtractionError("TomTom missing routes[0].summary".to_string())
        })?;

        let traffic_secs = summary
            .get("travelTimeInSeconds")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let no_traffic_secs = summary
            .get("noTrafficTravelTimeInSeconds")
            .and_then(|v| v.as_u64())
            .unwrap_or(traffic_secs);
        let delay_secs = summary
            .get("trafficDelayInSeconds")
            .and_then(|v| v.as_u64())
            .unwrap_or_else(|| traffic_secs.saturating_sub(no_traffic_secs));
        let length_meters = summary
            .get("lengthInMeters")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);

        let base_mins = ((no_traffic_secs as f64) / 60.0).ceil() as u32;
        let traffic_mins = ((traffic_secs as f64) / 60.0).ceil() as u32;
        let delay_mins = ((delay_secs as f64) / 60.0).round() as u32;
        let dist_km = ((length_meters as f64 / 100.0).round()) / 10.0;

        let advisory_pt = if delay_mins >= 10 {
            format!(
                "Trânsito pesado (+{} min): previsão de {} min ({:.1} km). Recomendado sair antes.",
                delay_mins, traffic_mins, dist_km
            )
        } else if delay_mins >= 3 {
            format!(
                "Trânsito moderado (+{} min): cerca de {} min ({:.1} km).",
                delay_mins, traffic_mins, dist_km
            )
        } else {
            format!(
                "Via livre no momento: cerca de {} min ({:.1} km).",
                traffic_mins, dist_km
            )
        };

        Ok(CommuteCheckResponseDto {
            provider: CommuteProviderKind::TomTomLive,
            provider_label_pt: "Trânsito ao vivo (TomTom)".to_string(),
            origin: origin.to_string(),
            destination: destination.to_string(),
            distance_km: Some(dist_km),
            duration_minutes: Some(base_mins),
            duration_in_traffic_minutes: Some(traffic_mins),
            traffic_delay_minutes: Some(delay_mins),
            waze_url: waze_url.to_string(),
            google_maps_url: google_maps_url.to_string(),
            advisory_pt,
            live_traffic: true,
        })
    }

    async fn try_ors_route(
        &self,
        ors_key: &str,
        origin: &str,
        destination: &str,
        waze_url: &str,
        google_maps_url: &str,
    ) -> Result<CommuteCheckResponseDto, CoreError> {
        let (orig_lat, orig_lon) = self
            .geocode_photon_ram(origin)
            .await
            .ok_or_else(|| CoreError::WebExtractionError("Photon miss for ORS origin".to_string()))?;
        let (dest_lat, dest_lon) = self
            .geocode_photon_ram(destination)
            .await
            .ok_or_else(|| CoreError::WebExtractionError("Photon miss for ORS destination".to_string()))?;

        let url = format!("{}/v2/directions/driving-car", self.ors_base_url);
        let resp = self
            .http
            .post(&url)
            .header("Authorization", ors_key)
            .json(&json!({
                "coordinates": [[orig_lon, orig_lat], [dest_lon, dest_lat]]
            }))
            .send()
            .await
            .map_err(|e| CoreError::WebExtractionError(format!("ORS route failed: {e}")))?;
        let val = parse_json_response(resp, &url).await?;
        let summary = val.pointer("/routes/0/summary").ok_or_else(|| {
            CoreError::WebExtractionError("ORS missing routes[0].summary".to_string())
        })?;
        let duration_secs = summary
            .get("duration")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let distance_m = summary
            .get("distance")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let mins = (duration_secs / 60.0).ceil().max(1.0) as u32;
        let dist_km = ((distance_m / 100.0).round()) / 10.0;

        Ok(CommuteCheckResponseDto {
            provider: CommuteProviderKind::OpenRouteService,
            provider_label_pt: "Rota viária gratuita (OpenRouteService)".to_string(),
            origin: origin.to_string(),
            destination: destination.to_string(),
            distance_km: Some(dist_km),
            duration_minutes: Some(mins),
            duration_in_traffic_minutes: None,
            traffic_delay_minutes: None,
            waze_url: waze_url.to_string(),
            google_maps_url: google_maps_url.to_string(),
            advisory_pt: format!(
                "Rota calculada pelas vias: ~{} min ({:.1} km). Confira ao vivo no Waze ou Maps.",
                mins, dist_km
            ),
            live_traffic: false,
        })
    }
}

fn haversine_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6371.0_f64;
    let d_lat = (lat2 - lat1).to_radians();
    let d_lon = (lon2 - lon1).to_radians();
    let a = (d_lat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (d_lon / 2.0).sin().powi(2);
    let c = 2.0 * a.sqrt().atan2((1.0 - a).sqrt());
    r * c
}

impl YouTubeClient {
    /// Parses a public YouTube Atom RSS feed XML (`https://www.youtube.com/feeds/videos.xml?channel_id=...`).
    pub fn parse_youtube_rss_xml(xml: &str) -> Vec<YouTubeSearchItemDto> {
        let mut out = Vec::new();
        let channel_author = extract_xml_tag_bodies(xml, "name")
            .into_iter()
            .next()
            .map(|s| decode_xml_entities(s.trim()));

        for entry in extract_xml_tag_bodies(xml, "entry") {
            let video_id = extract_xml_tag_bodies(&entry, "yt:videoId")
                .into_iter()
                .next()
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            if video_id.is_empty() {
                continue;
            }
            let title = extract_xml_tag_bodies(&entry, "title")
                .into_iter()
                .next()
                .map(|s| decode_xml_entities(s.trim()))
                .unwrap_or_else(|| format!("Video {video_id}"));
            let author = extract_xml_tag_bodies(&entry, "name")
                .into_iter()
                .next()
                .map(|s| decode_xml_entities(s.trim()))
                .or_else(|| channel_author.clone());
            let published_at = extract_xml_tag_bodies(&entry, "published")
                .into_iter()
                .next()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            out.push(YouTubeSearchItemDto {
                url: format!("https://www.youtube.com/watch?v={video_id}"),
                video_id,
                title,
                channel: author,
                published_at,
                duration_seconds: None,
                source: "rss".to_string(),
            });
        }
        out
    }

    /// Fetches recent videos from a public YouTube channel RSS feed ($0, zero API key required).
    pub async fn fetch_channel_rss_feed(
        &self,
        channel_id: &str,
    ) -> Result<Vec<YouTubeSearchItemDto>, CoreError> {
        let clean = channel_id.trim();
        if clean.is_empty()
            || !clean
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(CoreError::WebExtractionError(
                "channel_id do YouTube invalido.".to_string(),
            ));
        }
        let url = format!("{}/feeds/videos.xml?channel_id={clean}", self.base_url);
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| CoreError::WebExtractionError(format!("YouTube RSS failed: {e}")))?;
        let status = resp.status();
        let xml = resp
            .text()
            .await
            .map_err(|e| CoreError::WebExtractionError(format!("YouTube RSS read failed: {e}")))?;
        if !status.is_success() {
            return Err(CoreError::WebExtractionError(format!(
                "YouTube RSS returned HTTP {status}"
            )));
        }
        Ok(Self::parse_youtube_rss_xml(&xml))
    }

    /// Searches public YouTube videos via `yt-dlp` without consuming Google API quota.
    ///
    /// Follows `AGENTS.md §8.4`: `Stdio::null()` on stdin, background stdout/stderr drain threads,
    /// bounded `try_wait()` timeout, and explicit `kill()` + `wait()` on expiration.
    pub async fn search_public_yt_dlp(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<YouTubeSearchItemDto>, CoreError> {
        let clean_query = query.trim();
        if clean_query.is_empty() {
            return Ok(Vec::new());
        }
        let capped = limit.clamp(1, 15);
        let Some(bin) = find_binary_on_path("yt-dlp") else {
            return Err(CoreError::SubprocessError(
                "yt-dlp nao encontrado no PATH para busca publica gratuita.".to_string(),
            ));
        };
        let search_arg = format!("ytsearch{capped}:{clean_query}");
        let query_owned = search_arg;

        tokio::task::spawn_blocking(move || {
            let mut child = Command::new(bin)
                .args([
                    "--skip-download",
                    "--flat-playlist",
                    "--dump-json",
                    "--no-warnings",
                    &query_owned,
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(CoreError::Io)?;

            let mut stdout_pipe = child.stdout.take();
            let mut stderr_pipe = child.stderr.take();
            let out_handle = std::thread::spawn(move || {
                let mut buf = Vec::new();
                if let Some(ref mut p) = stdout_pipe {
                    let _ = p.read_to_end(&mut buf);
                }
                String::from_utf8_lossy(&buf).into_owned()
            });
            let err_handle = std::thread::spawn(move || {
                let mut buf = Vec::new();
                if let Some(ref mut p) = stderr_pipe {
                    let _ = p.read_to_end(&mut buf);
                }
                String::from_utf8_lossy(&buf).into_owned()
            });

            let deadline = Instant::now() + Duration::from_secs(20);
            let exited_ok = loop {
                match child.try_wait() {
                    Ok(Some(status)) => break status.success(),
                    Ok(None) => {
                        if Instant::now() >= deadline {
                            let _ = child.kill();
                            let _ = child.wait();
                            let _ = out_handle.join();
                            let _ = err_handle.join();
                            return Err(CoreError::ExecutionTimeout(20_000));
                        }
                        std::thread::sleep(Duration::from_millis(25));
                    }
                    Err(e) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        let _ = out_handle.join();
                        let _ = err_handle.join();
                        return Err(CoreError::Io(e));
                    }
                }
            };

            let stdout = out_handle.join().unwrap_or_default();
            let stderr = err_handle.join().unwrap_or_default();
            if !exited_ok && stdout.trim().is_empty() {
                return Err(CoreError::SubprocessError(format!(
                    "yt-dlp falhou: {}",
                    stderr.trim()
                )));
            }

            let mut items = Vec::new();
            for line in stdout.lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                    let video_id = val
                        .get("id")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string();
                    if video_id.is_empty() {
                        continue;
                    }
                    let title = val
                        .get("title")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Video sem titulo")
                        .to_string();
                    let channel = val
                        .get("channel")
                        .or_else(|| val.get("uploader"))
                        .and_then(|v| v.as_str())
                        .map(ToString::to_string);
                    let duration_seconds = val.get("duration").and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.round() as u64)));
                    let url = val
                        .get("webpage_url")
                        .or_else(|| val.get("url"))
                        .and_then(|v| v.as_str())
                        .map(ToString::to_string)
                        .unwrap_or_else(|| format!("https://www.youtube.com/watch?v={video_id}"));
                    items.push(YouTubeSearchItemDto {
                        video_id,
                        title,
                        channel,
                        published_at: None,
                        duration_seconds,
                        url,
                        source: "yt_dlp".to_string(),
                    });
                }
            }
            Ok(items)
        })
        .await
        .map_err(|e| CoreError::TaskJoinError(format!("yt-dlp task join failed: {e}")))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn test_unified_commute_day0_and_tomtom_ram_only() {
        let (waze, gmaps) = build_navigation_deep_links("Av Paulista, 1000", "Aeroporto Congonhas");
        assert!(waze.contains("waze.com/ul?q=Aeroporto%20Congonhas"));
        assert!(gmaps.contains("google.com/maps/dir/?api=1"));

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let base = format!("http://{addr}");

        let srv = tokio::spawn(async move {
            loop {
                let (mut sock, _) = match listener.accept().await {
                    Ok(v) => v,
                    Err(_) => break,
                };
                let mut buf = vec![0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let body = if req.contains("/api/?q=Origem") {
                    json!({ "features": [{ "geometry": { "coordinates": [-46.656, -23.561] } }] })
                        .to_string()
                } else if req.contains("/api/?q=Destino") {
                    json!({ "features": [{ "geometry": { "coordinates": [-46.656, -23.626] } }] })
                        .to_string()
                } else if req.contains("/search/2/geocode/") {
                    json!({ "results": [{ "position": { "lat": -23.56, "lon": -46.65 } }] })
                        .to_string()
                } else if req.contains("/routing/1/calculateRoute/") {
                    json!({
                        "routes": [{
                            "summary": {
                                "travelTimeInSeconds": 1860,
                                "noTrafficTravelTimeInSeconds": 1200,
                                "trafficDelayInSeconds": 660,
                                "lengthInMeters": 9400
                            }
                        }]
                    })
                    .to_string()
                } else {
                    "{}".to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        });

        let client = UnifiedCommuteClient::with_endpoints(&base, &base, &base);
        let req = CommuteCheckRequestDto {
            origin: "Origem".to_string(),
            destination: "Destino".to_string(),
            minutes_until_event: Some(30),
            force_live: false,
        };

        // 1. Day-0 without any key
        let day0 = client.check_commute(&req, None, None, None).await;
        assert_eq!(day0.provider, CommuteProviderKind::Day0Estimate);
        assert!(!day0.live_traffic);
        assert!(day0.distance_km.unwrap() > 5.0);
        assert!(day0.duration_minutes.unwrap() >= 10);

        // 2. Layer 2 TomTom Live (RAM cache only, zero disk persistence)
        let live = client.check_commute(&req, Some("tt_free_key"), None, None).await;
        assert_eq!(live.provider, CommuteProviderKind::TomTomLive);
        assert!(live.live_traffic);
        assert_eq!(live.duration_minutes, Some(20));
        assert_eq!(live.duration_in_traffic_minutes, Some(31));
        assert_eq!(live.traffic_delay_minutes, Some(11));
        assert_eq!(live.distance_km, Some(9.4));

        srv.abort();
    }

    #[test]
    fn test_parse_youtube_rss_xml_fixture() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns:yt="http://www.youtube.com/xml/schemas/2015">
  <author><name>Systems Channel</name></author>
  <entry>
    <yt:videoId>dQw4w9WgXcQ</yt:videoId>
    <title>Bare-Metal Rust &amp; WDDM</title>
    <author><name>Systems Channel</name></author>
    <published>2026-12-10T18:00:00+00:00</published>
  </entry>
</feed>"#;
        let items = YouTubeClient::parse_youtube_rss_xml(xml);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].video_id, "dQw4w9WgXcQ");
        assert_eq!(items[0].title, "Bare-Metal Rust & WDDM");
        assert_eq!(items[0].source, "rss");
    }
}
