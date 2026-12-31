//! Property-based tests for `souls_ast` outline dehydration, symbol slicing, and Myers diff.

use proptest::prelude::*;
use souls_ast::{compute_safe_myers_diff, dehydrate_outline, extract_symbol_slice, sanitize_lf};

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
    fn prop_sanitize_lf_idempotent_and_cr_free(s in ".*") {
        let once = sanitize_lf(&s);
        let twice = sanitize_lf(&once);
        prop_assert!(!once.contains('\r'));
        prop_assert_eq!(once, twice);
    }

    #[test]
    fn prop_dehydrate_outline_never_panics_and_metrics_finite(
        code in ".*",
        include_private in any::<bool>(),
    ) {
        let res = dehydrate_outline(&code, "rust", include_private);
        prop_assert!(res.saved_tokens_pct.is_finite());
        prop_assert!(res.saved_tokens_pct >= 0.0 && res.saved_tokens_pct <= 100.0);
    }

    #[test]
    fn prop_extract_symbol_slice_never_panics(
        code in ".*",
        sym in "[a-zA-Z_][a-zA-Z0-9_]{0,16}",
    ) {
        if let Some(slice) = extract_symbol_slice(&code, &sym) {
            prop_assert!(slice.line_count >= 1);
            prop_assert!(std::str::from_utf8(slice.content.as_bytes()).is_ok());
        }
    }

    #[test]
    fn prop_myers_diff_never_panics_and_identity_has_no_changes(
        a in ".*",
        b in ".*",
    ) {
        let same = compute_safe_myers_diff(&a, &a);
        prop_assert!(same.is_ok());
        let patch_same = same.unwrap();
        prop_assert_eq!(patch_same.stats.additions, 0);
        prop_assert_eq!(patch_same.stats.deletions, 0);
        prop_assert!(patch_same.stats.unchanged);

        let diff = compute_safe_myers_diff(&a, &b);
        prop_assert!(diff.is_ok());
    }
}
