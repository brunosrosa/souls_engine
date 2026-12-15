//! Open-standard personal calendar and mail connectors (Route C):
//! - Pure-Rust RFC 5545 iCalendar (`.ics`) unfolding, VEVENT parsing, and SSRF-safe feed fetching.
//! - CalDAV (iCloud, Nextcloud, Fastmail) and IMAP/SMTP App Password connection specs & validators.

use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use souls_protocol::google::UnifiedCalendarEventDto;
use std::net::IpAddr;
use std::time::Duration;

const MAX_ICS_BYTES: usize = 2 * 1024 * 1024;

/// Unfolds RFC 5545 lines (CRLF/LF followed by a single SPACE or TAB) and parses `VEVENT` blocks.
pub fn parse_ics_events(ics_text: &str) -> Vec<UnifiedCalendarEventDto> {
    let unfolded = unfold_ics_lines(ics_text);
    let mut events = Vec::new();
    let mut in_event = false;
    let mut uid: Option<String> = None;
    let mut summary: Option<String> = None;
    let mut dtstart: Option<(String, bool)> = None;
    let mut dtend: Option<String> = None;
    let mut location: Option<String> = None;

    for line in unfolded {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("BEGIN:VEVENT") {
            in_event = true;
            uid = None;
            summary = None;
            dtstart = None;
            dtend = None;
            location = None;
            continue;
        }
        if trimmed.eq_ignore_ascii_case("END:VEVENT") {
            if in_event {
                if let Some((start_iso, all_day)) = dtstart.take() {
                    let title = summary
                        .take()
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "Compromisso".to_string());
                    let id = uid.take().filter(|s| !s.is_empty()).unwrap_or_else(|| {
                        format!("ics_{}_{}", start_iso, title.chars().take(16).collect::<String>())
                    });
                    events.push(UnifiedCalendarEventDto {
                        id,
                        title,
                        start_iso,
                        end_iso: dtend.take(),
                        location: location.take().filter(|s| !s.is_empty()),
                        source: "ics".to_string(),
                        source_label_pt: "Agenda iCal".to_string(),
                        all_day,
                    });
                }
            }
            in_event = false;
            continue;
        }
        if !in_event {
            continue;
        }

        let Some((raw_prop, raw_val)) = trimmed.split_once(':') else {
            continue;
        };
        let prop_upper = raw_prop
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase();
        let params_upper = raw_prop.to_ascii_uppercase();

        match prop_upper.as_str() {
            "UID" => uid = Some(unescape_ics_text(raw_val.trim())),
            "SUMMARY" => summary = Some(unescape_ics_text(raw_val.trim())),
            "LOCATION" => location = Some(unescape_ics_text(raw_val.trim())),
            "DTSTART" => {
                if let Some((iso, is_all_day)) = normalize_ics_datetime(raw_val.trim(), &params_upper) {
                    dtstart = Some((iso, is_all_day));
                }
            }
            "DTEND" => {
                if let Some((iso, _)) = normalize_ics_datetime(raw_val.trim(), &params_upper) {
                    dtend = Some(iso);
                }
            }
            _ => {}
        }
    }

    events.sort_by(|a, b| a.start_iso.cmp(&b.start_iso));
    events
}

fn unfold_ics_lines(raw: &str) -> Vec<String> {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut unfolded: Vec<String> = Vec::new();
    for line in normalized.split('\n') {
        if let Some(rest) = line.strip_prefix(' ').or_else(|| line.strip_prefix('\t')) {
            if let Some(last) = unfolded.last_mut() {
                last.push_str(rest);
                continue;
            }
        }
        unfolded.push(line.to_string());
    }
    unfolded
}

fn unescape_ics_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n' | 'N') => out.push('\n'),
                Some('\\') => out.push('\\'),
                Some(',') => out.push(','),
                Some(';') => out.push(';'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn normalize_ics_datetime(raw: &str, params_upper: &str) -> Option<(String, bool)> {
    let v = raw.trim();
    if v.len() == 8 && v.bytes().all(|b| b.is_ascii_digit()) {
        let iso = format!("{}-{}-{}", &v[0..4], &v[4..6], &v[6..8]);
        return Some((iso, true));
    }
    let force_date = params_upper.contains("VALUE=DATE") && !params_upper.contains("VALUE=DATE-TIME");
    if force_date && v.len() >= 8 {
        let d = &v[0..8];
        if d.bytes().all(|b| b.is_ascii_digit()) {
            return Some((format!("{}-{}-{}", &d[0..4], &d[4..6], &d[6..8]), true));
        }
    }

    // Standard RFC 5545 basic datetime: YYYYMMDDTHHMMSS[Z]
    if v.len() >= 15 && v.as_bytes().get(8) == Some(&b'T') {
        let date_part = &v[0..8];
        let time_part = &v[9..15];
        if date_part.bytes().all(|b| b.is_ascii_digit())
            && time_part.bytes().all(|b| b.is_ascii_digit())
        {
            let suffix = if v.ends_with('Z') { "Z" } else { "" };
            let iso = format!(
                "{}-{}-{}T{}:{}:{}{}",
                &date_part[0..4],
                &date_part[4..6],
                &date_part[6..8],
                &time_part[0..2],
                &time_part[2..4],
                &time_part[4..6],
                suffix
            );
            return Some((iso, false));
        }
    }

    if !v.is_empty() {
        Some((v.to_string(), false))
    } else {
        None
    }
}

/// Validates an external `.ics` feed URL (converting `webcal://` to `https://` and blocking SSRF targets).
pub fn validate_ics_feed_url(raw_url: &str) -> Result<String, CoreError> {
    let trimmed = raw_url.trim();
    let normalized = if let Some(rest) = trimmed.strip_prefix("webcal://") {
        format!("https://{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("WEBCAL://") {
        format!("https://{rest}")
    } else {
        trimmed.to_string()
    };

    let parsed = reqwest::Url::parse(&normalized)
        .map_err(|e| CoreError::SubprocessError(format!("URL .ics invalida: {e}")))?;

    let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
    #[cfg(test)]
    if parsed.scheme() == "http" && (host == "127.0.0.1" || host == "localhost") {
        return Ok(parsed.to_string());
    }

    if parsed.scheme() != "https" {
        return Err(CoreError::SubprocessError(
            "Feeds .ics externos devem usar https:// ou webcal://.".to_string(),
        ));
    }
    if host.is_empty() || host == "localhost" || host.ends_with(".local") {
        return Err(CoreError::SubprocessError(
            "Host local bloqueado para feeds .ics externos.".to_string(),
        ));
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        let forbidden = match ip {
            IpAddr::V4(v4) => {
                v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    || v4.is_unspecified()
                    || v4.octets()[0] == 169 && v4.octets()[1] == 254
            }
            IpAddr::V6(v6) => v6.is_loopback() || v6.is_unspecified() || v6.is_unique_local(),
        };
        if forbidden {
            return Err(CoreError::SubprocessError(
                "Endereco IP privado ou loopback bloqueado para feeds .ics.".to_string(),
            ));
        }
    }

    Ok(parsed.to_string())
}

/// Redacts sensitive query tokens / private secrets from `.ics` URLs for UI display.
pub fn redact_feed_url_for_display(raw_url: &str) -> String {
    if let Ok(parsed) = reqwest::Url::parse(raw_url.trim()) {
        let host = parsed.host_str().unwrap_or("ics");
        let last_seg = parsed
            .path_segments()
            .and_then(|mut s| s.next_back())
            .filter(|s| !s.is_empty())
            .unwrap_or("agenda.ics");
        format!("https://{host}/.../{last_seg}")
    } else {
        "https://.../agenda.ics".to_string()
    }
}

/// Fetches and parses a remote `.ics` feed with strict timeout, size cap, and SSRF protection.
pub async fn fetch_ics_feed(raw_url: &str) -> Result<Vec<UnifiedCalendarEventDto>, CoreError> {
    let validated = validate_ics_feed_url(raw_url)?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::limited(3))
        .user_agent("SoulsEngine/0.9 (iCalendar Sync)")
        .build()
        .map_err(|e| CoreError::WebExtractionError(format!("ICS HTTP client failed: {e}")))?;

    let resp = client
        .get(&validated)
        .send()
        .await
        .map_err(|e| CoreError::WebExtractionError(format!("Falha ao baixar feed .ics: {e}")))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(CoreError::WebExtractionError(format!(
            "Feed .ics retornou HTTP {status}"
        )));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| CoreError::WebExtractionError(format!("Falha ao ler feed .ics: {e}")))?;
    if bytes.len() > MAX_ICS_BYTES {
        return Err(CoreError::WebExtractionError(
            "Feed .ics excede o limite seguro de 2 MiB.".to_string(),
        ));
    }
    let text = String::from_utf8_lossy(&bytes);
    if !text.contains("BEGIN:VCALENDAR") {
        return Err(CoreError::WebExtractionError(
            "O link informado nao retornou um calendario iCalendar (.ics) valido.".to_string(),
        ));
    }
    Ok(parse_ics_events(&text))
}

/// CalDAV connection specification for open calendars (iCloud, Nextcloud, Fastmail).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalDavConnectionSpec {
    pub provider_label: String,
    pub server_url: String,
    pub username: String,
}

impl CalDavConnectionSpec {
    /// Validates a CalDAV endpoint, warning clearly that Google CalDAV rejects App Passwords with HTTP 401.
    pub fn validate(&self) -> Result<(), CoreError> {
        let url_trimmed = self.server_url.trim();
        let parsed = reqwest::Url::parse(url_trimmed)
            .map_err(|e| CoreError::SubprocessError(format!("URL CalDAV invalida: {e}")))?;
        if parsed.scheme() != "https" {
            return Err(CoreError::SubprocessError(
                "CalDAV requer conexao segura HTTPS.".to_string(),
            ));
        }
        let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
        if host.contains("google.com")
            || host.contains("googleapis.com")
            || host.contains("googleusercontent.com")
        {
            return Err(CoreError::SubprocessError(
                "O Google CalDAV rejeita senhas de app (HTTP 401). Para Google Agenda use 'Conectar em 1 Clique', 'Ponte Pessoal 60s' ou o link .ics secreto.".to_string(),
            ));
        }
        if self.username.trim().is_empty() {
            return Err(CoreError::SubprocessError(
                "Informe o usuario CalDAV.".to_string(),
            ));
        }
        Ok(())
    }
}

/// Standard IMAP/SMTP connection specification using App Passwords (Gmail, iCloud, Fastmail, Yahoo, Proton Bridge).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImapSmtpConnectionSpec {
    pub email: String,
    pub imap_host: String,
    pub imap_port: u16,
    pub smtp_host: String,
    pub smtp_port: u16,
}

impl ImapSmtpConnectionSpec {
    /// Validates IMAP/SMTP parameters and rejects obsolete Basic Auth for Outlook.com.
    pub fn validate(&self) -> Result<(), CoreError> {
        let email = self.email.trim().to_ascii_lowercase();
        if !email.contains('@') {
            return Err(CoreError::SubprocessError(
                "Endereco de e-mail invalido para IMAP/SMTP.".to_string(),
            ));
        }
        let imap = self.imap_host.trim().to_ascii_lowercase();
        let smtp = self.smtp_host.trim().to_ascii_lowercase();
        if imap.is_empty() || smtp.is_empty() {
            return Err(CoreError::SubprocessError(
                "Informe os servidores IMAP e SMTP.".to_string(),
            ));
        }
        if imap.contains("office365.com")
            || imap.contains("outlook.com")
            || email.ends_with("@outlook.com")
            || email.ends_with("@hotmail.com")
            || email.ends_with("@live.com")
        {
            return Err(CoreError::SubprocessError(
                "Contas Outlook.com/Hotmail encerraram senha de app (Basic Auth) em set/2024; conecte via Microsoft Graph OAuth2 gratuito.".to_string(),
            ));
        }
        if !matches!(self.imap_port, 143 | 993) || !matches!(self.smtp_port, 465 | 587) {
            return Err(CoreError::SubprocessError(
                "Use portas TLS padrao: IMAP (993 ou 143) e SMTP (465 ou 587).".to_string(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_ics_events_folded_lines_and_all_day() {
        let ics = concat!(
            "BEGIN:VCALENDAR\r\n",
            "VERSION:2.0\r\n",
            "BEGIN:VEVENT\r\n",
            "UID:evt-100@souls\r\n",
            "DTSTART;TZID=America/Sao_Paulo:20261215T143000\r\n",
            "DTEND;TZID=America/Sao_Paulo:20261215T153000\r\n",
            "SUMMARY:Reuniao de Arquitetura\\, Projeto\r\n",
            "  Souls Engine\\; Etapa Final\r\n",
            "LOCATION:Av. Paulista\\, 1000\r\n",
            "END:VEVENT\r\n",
            "BEGIN:VEVENT\r\n",
            "UID:evt-200@souls\r\n",
            "DTSTART;VALUE=DATE:20261225\r\n",
            "SUMMARY:Natal\\nFeriado\r\n",
            "END:VEVENT\r\n",
            "END:VCALENDAR\r\n"
        );

        let events = parse_ics_events(ics);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].id, "evt-100@souls");
        assert_eq!(events[0].start_iso, "2026-12-15T14:30:00");
        assert_eq!(events[0].end_iso.as_deref(), Some("2026-12-15T15:30:00"));
        assert_eq!(
            events[0].title,
            "Reuniao de Arquitetura, Projeto Souls Engine; Etapa Final"
        );
        assert_eq!(events[0].location.as_deref(), Some("Av. Paulista, 1000"));
        assert!(!events[0].all_day);

        assert_eq!(events[1].id, "evt-200@souls");
        assert_eq!(events[1].start_iso, "2026-12-25");
        assert_eq!(events[1].title, "Natal\nFeriado");
        assert!(events[1].all_day);
    }

    #[test]
    fn test_caldav_and_imap_specs_validation() {
        let g_caldav = CalDavConnectionSpec {
            provider_label: "Google".to_string(),
            server_url: "https://apidata.googleusercontent.com/caldav/v2/".to_string(),
            username: "user@gmail.com".to_string(),
        };
        assert!(g_caldav.validate().is_err());

        let icloud_caldav = CalDavConnectionSpec {
            provider_label: "iCloud".to_string(),
            server_url: "https://caldav.icloud.com".to_string(),
            username: "user@icloud.com".to_string(),
        };
        assert!(icloud_caldav.validate().is_ok());

        let outlook_imap = ImapSmtpConnectionSpec {
            email: "person@outlook.com".to_string(),
            imap_host: "outlook.office365.com".to_string(),
            imap_port: 993,
            smtp_host: "smtp.office365.com".to_string(),
            smtp_port: 587,
        };
        assert!(outlook_imap.validate().is_err());

        let gmail_imap = ImapSmtpConnectionSpec {
            email: "person@gmail.com".to_string(),
            imap_host: "imap.gmail.com".to_string(),
            imap_port: 993,
            smtp_host: "smtp.gmail.com".to_string(),
            smtp_port: 465,
        };
        assert!(gmail_imap.validate().is_ok());
    }
}
