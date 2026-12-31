//! Property-based tests for `souls_core` parsers, chunking, tokenization, and CCR dedup.

use std::sync::RwLock;

use proptest::prelude::*;
use souls_core::{
    chunk_document, clean_html_to_markdown, count_tokens, dedup_text, rehydrate_text,
    ChunkerOptions, DedupCache, HtmlCleanOptions, PiiRedactor,
};

fn cfg(cases: u32) -> ProptestConfig {
    ProptestConfig {
        cases,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

proptest! {
    #![proptest_config(cfg(128))]

    #[test]
    fn prop_count_tokens_deterministic_and_non_empty_for_non_ws(s in ".*") {
        let a = count_tokens(&s);
        let b = count_tokens(&s);
        prop_assert_eq!(a, b);
        if s.trim().is_empty() {
            prop_assert!(a <= s.len());
        } else {
            prop_assert!(a >= 1, "non-empty trimmed text must yield >= 1 token");
        }
    }

    #[test]
    fn prop_chunk_document_never_panics_and_keeps_valid_bounds(
        words in prop::collection::vec("[a-zA-Z0-9]{1,12}", 0..120),
        target_words in 5usize..60,
        overlap_ratio in 0usize..50,
    ) {
        let text = words.join(" ");
        let overlap_words = (target_words * overlap_ratio) / 100;
        let opts = ChunkerOptions {
            target_words,
            overlap_words,
            min_chunk_words: 1,
        };
        let chunks = chunk_document(&text, &opts);
        if words.is_empty() {
            prop_assert!(chunks.is_empty());
        } else {
            prop_assert!(!chunks.is_empty());
            for (idx, chunk) in chunks.iter().enumerate() {
                prop_assert_eq!(chunk.index, idx);
                prop_assert!(!chunk.text.trim().is_empty());
                prop_assert!(chunk.start_char <= chunk.end_char);
            }
        }
    }

    #[test]
    fn prop_html_cleaner_never_panics_and_returns_valid_utf8(html in ".*") {
        let opts = HtmlCleanOptions::default();
        let cleaned = clean_html_to_markdown(&html, &opts);
        prop_assert!(std::str::from_utf8(cleaned.as_bytes()).is_ok());
    }

    #[test]
    fn prop_pii_redactor_never_panics_and_preserves_clean_text_when_disabled(s in ".*") {
        let enabled = PiiRedactor::new(true);
        let out_enabled = enabled.redact(s.as_bytes());
        prop_assert!(out_enabled.len() <= s.len().saturating_mul(4).saturating_add(128));

        let disabled = PiiRedactor::new(false);
        let out_disabled = disabled.redact(s.as_bytes());
        prop_assert_eq!(out_disabled, s.as_bytes());
    }

    #[test]
    fn prop_dedup_rehydrate_roundtrip_is_lossless(
        lines in prop::collection::vec("[a-zA-Z0-9 _-]{1,24}", 0..24),
        min_lines in 2usize..5,
    ) {
        let doc = lines.join("\n");
        let cache = RwLock::new(DedupCache::new(64));
        let deduped = dedup_text(&doc, min_lines, &cache);
        let (rehydrated, _) = rehydrate_text(&deduped.deduplicated_text, &cache);
        prop_assert_eq!(rehydrated, doc);
    }
}

#[test]
fn test_html_cleaner_regression_multibyte_after_ampersand() {
    let opts = HtmlCleanOptions::default();
    let out = clean_html_to_markdown("&0aaa\u{10000}\u{10000}", &opts);
    assert!(out.contains("0aaa"));
}
