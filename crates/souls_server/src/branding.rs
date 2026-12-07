//! Embedded branding assets and MCP icon data URI helpers (`ADR-038`).
//!
//! All PNG/ICO assets are compiled directly into the binary via `include_bytes!`
//! so web favicons, dashboard status badges, and MCP `serverInfo.icons` work
//! offline across any Windows 11 installation path.

use std::sync::OnceLock;

const ICON_CYAN_48: &[u8] = include_bytes!("../../../assets/branding/souls_icon_cyan_48.png");
const ICON_CYAN_ICO: &[u8] = include_bytes!("../../../assets/branding/souls_icon_cyan.ico");

const ICON_CYAN_128: &[u8] = include_bytes!("../../../assets/branding/souls_icon_cyan_128.png");
const ICON_GREEN_128: &[u8] = include_bytes!("../../../assets/branding/souls_icon_green_128.png");
const ICON_AMBER_128: &[u8] = include_bytes!("../../../assets/branding/souls_icon_amber_128.png");
const ICON_RED_128: &[u8] = include_bytes!("../../../assets/branding/souls_icon_red_128.png");
const ICON_PURPLE_128: &[u8] = include_bytes!("../../../assets/branding/souls_icon_purple_128.png");
const ICON_GRAY_128: &[u8] = include_bytes!("../../../assets/branding/souls_icon_gray_128.png");

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn encode_base64(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };
        let triple = ((b0 as u32) << 16) | ((b1 as u32) << 8) | (b2 as u32);

        out.push(BASE64_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
        out.push(BASE64_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(BASE64_ALPHABET[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(BASE64_ALPHABET[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Returns the embedded 48x48 PNG icon as a `data:image/png;base64,...` URI
/// compliant with MCP `2025-11-25` `serverInfo.icons` rules (no `http://` loopback dependency).
pub fn mcp_icon_data_uri() -> &'static str {
    static DATA_URI: OnceLock<String> = OnceLock::new();
    DATA_URI
        .get_or_init(|| format!("data:image/png;base64,{}", encode_base64(ICON_CYAN_48)))
        .as_str()
}

/// Returns the embedded 128x128 reactive PNG icon bytes for the requested semantic color.
pub fn icon_png_bytes(color: &str) -> &'static [u8] {
    match color {
        "green" => ICON_GREEN_128,
        "amber" => ICON_AMBER_128,
        "red" => ICON_RED_128,
        "purple" => ICON_PURPLE_128,
        "gray" => ICON_GRAY_128,
        _ => ICON_CYAN_128,
    }
}

/// Returns the embedded multi-resolution `.ico` bytes for `/favicon.ico`.
pub fn favicon_ico_bytes() -> &'static [u8] {
    ICON_CYAN_ICO
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_base64_for_test(encoded: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity((encoded.len() * 3) / 4);
        let bytes = encoded.as_bytes();
        for chunk in bytes.chunks(4) {
            assert_eq!(chunk.len(), 4);
            let val = |b: u8| -> Option<u32> {
                match b {
                    b'A'..=b'Z' => Some((b - b'A') as u32),
                    b'a'..=b'z' => Some((b - b'a' + 26) as u32),
                    b'0'..=b'9' => Some((b - b'0' + 52) as u32),
                    b'+' => Some(62),
                    b'/' => Some(63),
                    b'=' => None,
                    other => panic!("unexpected base64 byte: {other}"),
                }
            };
            let v0 = val(chunk[0]).unwrap();
            let v1 = val(chunk[1]).unwrap();
            let v2 = val(chunk[2]);
            let v3 = val(chunk[3]);
            let triple = (v0 << 18) | (v1 << 12) | (v2.unwrap_or(0) << 6) | v3.unwrap_or(0);
            out.push(((triple >> 16) & 0xFF) as u8);
            if v2.is_some() {
                out.push(((triple >> 8) & 0xFF) as u8);
            }
            if v3.is_some() {
                out.push((triple & 0xFF) as u8);
            }
        }
        out
    }

    #[test]
    fn test_mcp_icon_data_uri_and_embedded_png_ico_signatures() {
        let uri = mcp_icon_data_uri();
        assert!(uri.starts_with("data:image/png;base64,"));
        let b64 = uri.trim_start_matches("data:image/png;base64,");
        let decoded = decode_base64_for_test(b64);
        assert_eq!(decoded, ICON_CYAN_48);
        assert_eq!(&decoded[..4], &[0x89, b'P', b'N', b'G']);

        for color in ["cyan", "green", "amber", "red", "purple", "gray", "unknown"] {
            let png = icon_png_bytes(color);
            assert!(png.len() > 100);
            assert_eq!(&png[..4], &[0x89, b'P', b'N', b'G']);
        }

        let ico = favicon_ico_bytes();
        assert!(ico.len() > 100);
        assert_eq!(&ico[..4], &[0x00, 0x00, 0x01, 0x00]);
    }
}
