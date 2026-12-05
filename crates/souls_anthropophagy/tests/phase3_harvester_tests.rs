use std::path::Path;
use std::time::Duration;

use souls_anthropophagy::harvester::process::run_bounded_command;
use souls_anthropophagy::{
    check_sidecars_health, classify_spdx_license, cleanup_orphaned_workspaces,
    compile_living_canon, normalize_repo_url, parse_legacy_csv, parse_legacy_json,
    parse_raw_urls_text, AnthropophagyStore, HarvesterConfig, HarvesterEngine, CANONICAL_BLOB_TYPES,
};
use souls_protocol::{
    LicensePolicyStatus, PipelineStatus, RepoKind, ScoringWeightsDto, StrategicFocusConfigDto,
};
use tempfile::tempdir;

#[test]
fn radar_url_normalization_and_bulk_parsing() {
    let c1 = normalize_repo_url("https://github.com/Tokio-RS/Tokio.git").unwrap();
    assert_eq!(c1.project_name, "tokio-rs/tokio");
    assert_eq!(c1.repo_url, "https://github.com/tokio-rs/tokio");

    let c2 = normalize_repo_url("http://www.github.com/tokio-rs/tokio/tree/master?tab=readme#top")
        .unwrap();
    assert_eq!(c2.project_name, "tokio-rs/tokio");

    let c3 = normalize_repo_url("serde-rs/serde").unwrap();
    assert_eq!(c3.repo_url, "https://github.com/serde-rs/serde");

    assert!(normalize_repo_url("https://gitlab.com/foo/bar").is_err());
    assert!(normalize_repo_url("not_a_repo").is_err());

    let bulk = "# comment\nhttps://github.com/Acme/One\nacme/one.git, acme/two\nbad_entry\n";
    let (valid, invalid) = parse_raw_urls_text(bulk);
    assert_eq!(valid.len(), 2);
    assert_eq!(valid[0].project_name, "acme/one");
    assert_eq!(valid[1].project_name, "acme/two");
    assert_eq!(invalid, vec!["bad_entry"]);
}

#[test]
fn spdx_license_classifier_enforces_firewall() {
    assert_eq!(classify_spdx_license("MIT"), LicensePolicyStatus::Permissive);
    assert_eq!(
        classify_spdx_license("MIT OR Apache-2.0"),
        LicensePolicyStatus::Permissive
    );
    assert_eq!(
        classify_spdx_license("Apache-2.0"),
        LicensePolicyStatus::Permissive
    );
    assert_eq!(
        classify_spdx_license("AGPL-3.0-only"),
        LicensePolicyStatus::CopyleftViral
    );
    assert_eq!(
        classify_spdx_license("GPL-3.0"),
        LicensePolicyStatus::CopyleftViral
    );
    assert_eq!(
        classify_spdx_license("BUSL-1.1"),
        LicensePolicyStatus::Restrictive
    );
    assert_eq!(
        classify_spdx_license("NOASSERTION"),
        LicensePolicyStatus::Unknown
    );
    assert_eq!(
        classify_spdx_license("UNLICENSED"),
        LicensePolicyStatus::Restrictive
    );
    assert_eq!(
        classify_spdx_license("Unlicense"),
        LicensePolicyStatus::Permissive
    );
    assert_eq!(
        classify_spdx_license("LIMITED"),
        LicensePolicyStatus::Unknown
    );
    assert_eq!(
        classify_spdx_license("PERMITTED"),
        LicensePolicyStatus::Unknown
    );
    assert_eq!(
        classify_spdx_license("GPL-3.0-only AND (MIT OR Apache-2.0)"),
        LicensePolicyStatus::CopyleftViral
    );
    assert_eq!(
        classify_spdx_license("(MIT OR Apache-2.0) AND GPL-3.0-only"),
        LicensePolicyStatus::CopyleftViral
    );
    assert_eq!(
        classify_spdx_license("(GPL-3.0-only AND MIT) OR Apache-2.0"),
        LicensePolicyStatus::Permissive
    );
    assert_eq!(
        classify_spdx_license("Apache-2.0 WITH LLVM-exception"),
        LicensePolicyStatus::Permissive
    );
}

#[test]
fn legacy_csv_and_json_importers_parse_tags_and_notes() {
    let csv = "repo_url,tags,notes\n\"https://github.com/acme/one\",\"#audio;pt-br\",\"Check VAD\"\nacme/two,#ast,\n";
    let parsed_csv = parse_legacy_csv(csv);
    assert_eq!(parsed_csv.len(), 2);
    assert_eq!(parsed_csv[0].user_tags, vec!["#audio", "pt-br"]);
    assert_eq!(
        parsed_csv[0].intake_context_note.as_deref(),
        Some("Check VAD")
    );

    let json = r##"[
        {"repo_url": "https://github.com/acme/three", "tags": ["#memory"], "notes": "RRF check"},
        "acme/four"
    ]"##;
    let parsed_json = parse_legacy_json(json).unwrap();
    assert_eq!(parsed_json.len(), 2);
    assert_eq!(parsed_json[0].user_tags, vec!["#memory"]);
    assert_eq!(parsed_json[1].repo_url, "acme/four");
}

#[test]
fn living_canon_compiler_includes_inventory_and_reacts_to_focus_changes() {
    let focus_a = StrategicFocusConfigDto {
        priorities_markdown: "Focus A: Audio PT-BR".to_string(),
        deprioritize_markdown: "Avoid Electron".to_string(),
        updated_at: 1,
    };
    let focus_b = StrategicFocusConfigDto {
        priorities_markdown: "Focus B: AST Refactoring".to_string(),
        deprioritize_markdown: "Avoid Electron".to_string(),
        updated_at: 2,
    };

    let canon_a = compile_living_canon(None, &focus_a);
    let canon_b = compile_living_canon(None, &focus_b);

    assert_ne!(canon_a.sha256, canon_b.sha256);
    assert!(canon_a.compiled_markdown.contains("souls_memory"));
    assert!(canon_a.compiled_markdown.contains("Focus A: Audio PT-BR"));
    assert!(canon_a.estimated_tokens > 100);
}

#[tokio::test]
async fn sidecars_health_detects_bundled_windows_binaries() {
    let health = check_sidecars_health(None).await;
    assert_eq!(health.len(), 4);
    for h in &health {
        assert!(
            h.available,
            "Expected bundled sidecar '{}' to be available (resolved={:?})",
            h.name, h.resolved_path
        );
    }
}

#[tokio::test]
async fn harvester_local_directory_e2e_produces_all_11_blobs_and_ast_outline() {
    let tmp = tempdir().unwrap();
    let repo_dir = tmp.path().join("sample_rust_repo");
    std::fs::create_dir_all(repo_dir.join("src")).unwrap();

    std::fs::write(
        repo_dir.join("README.md"),
        "# Sample Rust Engine\n\n## Overview\nDeterministic fast index.\n\n```rust\nlet x = 1;\n```\n",
    )
    .unwrap();
    std::fs::write(
        repo_dir.join("Cargo.toml"),
        "[package]\nname = \"sample_rust_engine\"\nversion = \"0.1.0\"\nlicense = \"MIT\"\n\n[dependencies]\nserde = \"1.0\"\n",
    )
    .unwrap();
    std::fs::write(
        repo_dir.join("Dockerfile"),
        "FROM rust:1.82-slim\nWORKDIR /app\nCOPY . .\nRUN cargo build --release\n",
    )
    .unwrap();
    std::fs::write(
        repo_dir.join("src").join("lib.rs"),
        "pub struct SlabIndex {\n    pub capacity: usize,\n}\n\npub fn compute_offset(slot: usize) -> usize {\n    slot * 64\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn test_offset_math() {\n        assert_eq!(super::compute_offset(2), 128);\n    }\n}\n",
    )
    .unwrap();

    let db_path = tmp.path().join("anthro.db");
    let store = AnthropophagyStore::open(&db_path).await.unwrap();
    store
        .upsert_repo_intake(
            "acme/sample-rust",
            "https://github.com/acme/sample-rust",
            "batch_e2e",
            &["#rust".to_string()],
            None,
        )
        .await
        .unwrap();

    let cfg = HarvesterConfig::new(tmp.path().join("workspaces"));
    let engine = HarvesterEngine::new(cfg);
    let focus = StrategicFocusConfigDto::default();

    let summary = engine
        .harvest_local_directory(
            &store,
            "acme/sample-rust",
            "https://github.com/acme/sample-rust",
            &repo_dir,
            "v0.1.0",
            &focus,
            None,
        )
        .await
        .unwrap();

    assert_eq!(summary.repo_kind, RepoKind::CodeRepo);
    assert!(summary.stack_base.iter().any(|s| s == "Rust"));
    assert_eq!(summary.blobs.len(), CANONICAL_BLOB_TYPES.len());

    let blobs = store.list_blobs("acme/sample-rust").await.unwrap();
    assert_eq!(blobs.len(), 11);
    for b in &blobs {
        assert!(
            b.quality.total_score > 0.0,
            "Blob {} unexpectedly had 0 quality",
            b.artifact_type
        );
    }

    let b04 = blobs
        .iter()
        .find(|b| b.artifact_type == "blob_04_repo_outline")
        .unwrap();
    assert!(b04.payload_text.contains("compute_offset"));

    let b11 = blobs
        .iter()
        .find(|b| b.artifact_type == "blob_11_ux_contracts")
        .unwrap();
    assert_eq!(b11.payload_text, "backend_only_blob");

    let dossier = store
        .get_dossier("acme/sample-rust", &ScoringWeightsDto::default())
        .await
        .unwrap();
    assert_eq!(dossier.solution.pipeline_status, PipelineStatus::Harvested);
    assert_eq!(dossier.solution.spdx_license, "MIT");
    assert_eq!(
        dossier.solution.license_policy_status,
        LicensePolicyStatus::Permissive
    );
}

#[tokio::test]
async fn cleanup_orphaned_workspaces_and_bounded_timeout() {
    let tmp = tempdir().unwrap();
    let ws_root = tmp.path().join("workspaces");
    std::fs::create_dir_all(ws_root.join("orphan_1")).unwrap();
    std::fs::create_dir_all(ws_root.join("orphan_2")).unwrap();
    let cleaned = cleanup_orphaned_workspaces(&ws_root);
    assert_eq!(cleaned, 2);

    // Timeout test using Windows ping sleep
    let args = vec![
        "-n".to_string(),
        "6".to_string(),
        "127.0.0.1".to_string(),
    ];
    let out = run_bounded_command(
        Path::new("ping"),
        &args,
        None,
        Duration::from_millis(120),
        false,
    )
    .await
    .unwrap();
    assert!(out.timed_out);
}

#[tokio::test]
async fn harvester_clears_readonly_pack_files_detects_copying_agpl_and_hydrates_radar_stars() {
    use souls_anthropophagy::harvester::workspace::remove_dir_all_force_writable;

    let tmp = tempdir().unwrap();

    // 1. Readonly file cleanup (mimics Windows git .pack/.idx lock attributes)
    let ro_dir = tmp.path().join("ws_readonly");
    let pack_dir = ro_dir.join(".git").join("objects").join("pack");
    std::fs::create_dir_all(&pack_dir).unwrap();
    let idx_file = pack_dir.join("pack-test.idx");
    std::fs::write(&idx_file, b"packdata").unwrap();
    let mut perms = std::fs::metadata(&idx_file).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&idx_file, perms).unwrap();

    remove_dir_all_force_writable(&ro_dir).unwrap();
    assert!(!ro_dir.exists());

    // 2. COPYING AGPL detection + DB radar hydration into blob_09 + sgr_checkpoint_block reset
    let repo_dir = tmp.path().join("agpl_repo");
    std::fs::create_dir_all(repo_dir.join("src")).unwrap();
    std::fs::write(repo_dir.join("README.md"), "# AGPL App\n\n## Core\nTest.\n").unwrap();
    std::fs::write(
        repo_dir.join("COPYING"),
        "                    GNU AFFERO GENERAL PUBLIC LICENSE\n                       Version 3, 19 November 2007\n",
    )
    .unwrap();
    std::fs::write(repo_dir.join("src").join("lib.rs"), "pub fn ping() -> u8 { 1 }\n").unwrap();

    let db_path = tmp.path().join("anthro.db");
    let store = AnthropophagyStore::open(&db_path).await.unwrap();
    store
        .upsert_repo_intake(
            "acme/agpl-demo",
            "https://github.com/acme/agpl-demo",
            "batch_radar",
            &[],
            None,
        )
        .await
        .unwrap();
    store
        .update_repo_radar_meta(
            "acme/agpl-demo",
            Some("\"etag-123\""),
            Some("v3.1.4"),
            false,
            4_321,
            "",
            LicensePolicyStatus::Unknown,
        )
        .await
        .unwrap();
    store
        .upsert_solution(&souls_protocol::AnthropophagySolutionDto {
            project_name: "acme/agpl-demo".to_string(),
            repo_url: "https://github.com/acme/agpl-demo".to_string(),
            batch_id: "batch_radar".to_string(),
            sgr_checkpoint_block: 5,
            analyzed_at: Some(1_700_000_000),
            ..Default::default()
        })
        .await
        .unwrap();

    let engine = HarvesterEngine::new(HarvesterConfig::new(tmp.path().join("workspaces")));
    let _summary = engine
        .harvest_local_directory(
            &store,
            "acme/agpl-demo",
            "https://github.com/acme/agpl-demo",
            &repo_dir,
            "v3.1.4",
            &StrategicFocusConfigDto::default(),
            None,
        )
        .await
        .unwrap();

    let dossier = store
        .get_dossier("acme/agpl-demo", &ScoringWeightsDto::default())
        .await
        .unwrap();
    assert_eq!(dossier.solution.spdx_license, "AGPL-3.0");
    assert_eq!(
        dossier.solution.license_policy_status,
        LicensePolicyStatus::CopyleftViral
    );
    assert_eq!(dossier.solution.sgr_checkpoint_block, 0);

    let b09 = dossier
        .blobs
        .iter()
        .find(|b| b.artifact_type == "blob_09_community_meta")
        .unwrap();
    assert!(
        b09.payload_text.contains("\"stargazers_count\": 4321"),
        "Expected hydrated stars in blob_09, got: {}",
        b09.payload_text
    );
}

#[tokio::test]
async fn alfandega_b_noassertion_unc_skill_library_and_sast_rule_packs() {
    use souls_anthropophagy::harvester::detect::{scan_repository, StackKind};
    use souls_anthropophagy::harvester::process::strip_unc_prefix;
    use souls_anthropophagy::harvester::sast::collect_security_rule_configs;
    use souls_anthropophagy::GitHubRadarSnapshot;

    // 1. strip_unc_prefix
    assert_eq!(
        strip_unc_prefix(Path::new(r"\\?\Z:\souls_engine")),
        Path::new(r"Z:\souls_engine")
    );
    assert_eq!(
        strip_unc_prefix(Path::new(r"\?\UNC\srv\share\repo")),
        Path::new(r"\\srv\share\repo")
    );
    assert_eq!(
        strip_unc_prefix(Path::new("//?/C:/temp/repo")),
        Path::new("C:/temp/repo")
    );

    // 2. collect_security_rule_configs picks up custom + official rules without _manifest.json
    let crate_assets = Path::new(env!("CARGO_MANIFEST_DIR"));
    let rust_configs = collect_security_rule_configs(crate_assets, &[StackKind::Rust]);
    let joined: Vec<String> = rust_configs
        .iter()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .collect();
    assert!(joined.iter().any(|p| p.ends_with("semgrep/blob_06_security.yml")));
    assert!(joined.iter().any(|p| p.ends_with("semgrep/rules/soda-golden-patterns.yaml")));
    assert!(joined.iter().any(|p| p.ends_with("semgrep/rules/soda-toxic-transmutation.yaml")));
    assert!(joined.iter().any(|p| p.ends_with("official-semgrep-rules/generic")));
    assert!(joined.iter().any(|p| p.ends_with("official-semgrep-rules/rust")));
    assert!(!joined.iter().any(|p| p.contains("_manifest.json")));

    // 3. NOASSERTION from GitHub must NOT shadow local AGPL-3.0-only manifest license
    let tmp = tempdir().unwrap();
    let repo_dir = tmp.path().join("noassertion_agpl");
    std::fs::create_dir_all(repo_dir.join("src")).unwrap();
    std::fs::write(
        repo_dir.join("Cargo.toml"),
        "[package]\nname = \"viral\"\nversion = \"0.1.0\"\nlicense = \"AGPL-3.0-only\"\n",
    )
    .unwrap();
    std::fs::write(repo_dir.join("src/lib.rs"), "pub fn ping() -> u8 { 1 }\n").unwrap();

    let store = AnthropophagyStore::open(&tmp.path().join("anthro.db"))
        .await
        .unwrap();
    store
        .upsert_repo_intake(
            "acme/noassertion-agpl",
            "https://github.com/acme/noassertion-agpl",
            "batch_rad",
            &[],
            None,
        )
        .await
        .unwrap();
    let engine = HarvesterEngine::new(HarvesterConfig::new(tmp.path().join("workspaces")));
    let noassert_snap = GitHubRadarSnapshot {
        canonical_project_name: "acme/noassertion-agpl".to_string(),
        spdx_license: "NOASSERTION".to_string(),
        license_policy: LicensePolicyStatus::Unknown,
        ..Default::default()
    };
    engine
        .harvest_local_directory(
            &store,
            "acme/noassertion-agpl",
            "https://github.com/acme/noassertion-agpl",
            &repo_dir,
            "v0.1.0",
            &StrategicFocusConfigDto::default(),
            Some(&noassert_snap),
        )
        .await
        .unwrap();
    let d = store
        .get_dossier("acme/noassertion-agpl", &ScoringWeightsDto::default())
        .await
        .unwrap();
    assert_eq!(d.solution.spdx_license, "AGPL-3.0-only");
    assert_eq!(d.solution.license_policy_status, LicensePolicyStatus::CopyleftViral);

    // 4. 2-layer SkillLibrary detection without literal SKILL.md
    let skill_dir = tmp.path().join("prompt_pack");
    std::fs::create_dir_all(skill_dir.join("prompts")).unwrap();
    std::fs::create_dir_all(skill_dir.join("skills")).unwrap();
    std::fs::write(
        skill_dir.join("README.md"),
        "# Curated Skills for AI\nReusable prompts for coding agents.\n",
    )
    .unwrap();
    std::fs::write(skill_dir.join("prompts/triage.md"), "# Triage Prompt\n").unwrap();
    std::fs::write(skill_dir.join("skills/review.md"), "# Review Skill\n").unwrap();
    let scanned_skill = scan_repository(&skill_dir).unwrap();
    assert_eq!(scanned_skill.repo_kind, RepoKind::SkillLibrary);
}
