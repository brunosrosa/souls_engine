//! Native 0–100 quality evaluator for the 11 canonical Harvester blobs.
//!
//! Replaces the legacy `audit_blob_quality.py` script in pure safe Rust (`#![forbid(unsafe_code)]`)
//! with UTF-8 boundary-safe sampling and pre-compiled `OnceLock` regexes.

use std::sync::OnceLock;

use regex::Regex;
use sha2::{Digest, Sha256};
use souls_protocol::{BlobQualityDimensionDto, BlobQualityScoreDto};

/// Canonical ordered list of the 11 Harvester artifacts.
pub const CANONICAL_BLOB_TYPES: [&str; 11] = [
    "blob_01_promessa_readme",
    "blob_02_dependency_manifest",
    "blob_03_test_intent",
    "blob_04_repo_outline",
    "blob_05_architecture_map",
    "blob_06_unsafe_hotspots",
    "blob_07_ops_blueprint",
    "blob_08_health_report",
    "blob_09_community_meta",
    "blob_10_souls_canon_context",
    "blob_11_ux_contracts",
];

const SAMPLE_HEAD_BYTES: usize = 2_000;
const SAMPLE_MID_BYTES: usize = 2_000;
const SAMPLE_TAIL_BYTES: usize = 2_000;
const SAMPLE_THRESHOLD_BYTES: usize = 6_000;

struct SizeHeuristic {
    placeholder: usize,
    min: usize,
    max: usize,
}

fn size_heuristic_for(blob: &str) -> Option<SizeHeuristic> {
    Some(match blob {
        "blob_01_promessa_readme" => SizeHeuristic {
            placeholder: 200,
            min: 1_000,
            max: 100_000,
        },
        "blob_02_dependency_manifest" => SizeHeuristic {
            placeholder: 200,
            min: 1_000,
            max: 200_000,
        },
        "blob_03_test_intent" => SizeHeuristic {
            placeholder: 200,
            min: 5_000,
            max: 500_000,
        },
        "blob_04_repo_outline" => SizeHeuristic {
            placeholder: 200,
            min: 10_000,
            max: 1_000_000,
        },
        "blob_05_architecture_map" => SizeHeuristic {
            placeholder: 200,
            min: 1_000,
            max: 200_000,
        },
        "blob_06_unsafe_hotspots" => SizeHeuristic {
            placeholder: 50,
            min: 100,
            max: 50_000,
        },
        "blob_07_ops_blueprint" => SizeHeuristic {
            placeholder: 200,
            min: 1_000,
            max: 100_000,
        },
        "blob_08_health_report" => SizeHeuristic {
            placeholder: 200,
            min: 1_000,
            max: 2_000_000,
        },
        "blob_09_community_meta" => SizeHeuristic {
            placeholder: 200,
            min: 1_000,
            max: 50_000,
        },
        "blob_10_souls_canon_context" => SizeHeuristic {
            placeholder: 1_000,
            min: 4_000,
            max: 50_000,
        },
        "blob_11_ux_contracts" => SizeHeuristic {
            placeholder: 0,
            min: 1_000,
            max: 200_000,
        },
        _ => return None,
    })
}

struct CompiledPatterns {
    fail_patterns: Vec<(&'static str, Regex)>,
    slop_patterns: Vec<Regex>,
    rebrand_forbidden: Vec<(&'static str, Regex)>,
    source_markers: Vec<(&'static str, Regex)>,
    refs_pattern: Option<Regex>,
    report_line_pattern: Option<Regex>,
}

fn compile_named_regexes(entries: &[(&'static str, &str)]) -> Vec<(&'static str, Regex)> {
    entries
        .iter()
        .filter_map(|(name, pat)| Regex::new(pat).ok().map(|re| (*name, re)))
        .collect()
}

fn compile_regexes(pats: &[&str]) -> Vec<Regex> {
    pats.iter().filter_map(|pat| Regex::new(pat).ok()).collect()
}

fn patterns() -> &'static CompiledPatterns {
    static PATTERNS: OnceLock<CompiledPatterns> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        CompiledPatterns {
            fail_patterns: compile_named_regexes(&[
                ("Warning: Timeout", r"(?i)Warning:\s*Timeout"),
                ("Erro: 0 matches", r"(?i)Erro:\s*0 matches"),
                ("ERROR: Timeout", r"(?i)ERROR:\s*Timeout"),
                ("Failed: timeout", r"(?i)Failed:\s*timeout"),
            ]),
            slop_patterns: compile_regexes(&[
                r"\bTODO\b",
                r"\bFIXME\b",
                r"\bPLACEHOLDER\b",
                r"\bXXX\b",
                r"<empty>",
                r"\bHACK\b",
                r"\bWIP\b",
            ]),
            rebrand_forbidden: compile_named_regexes(&[
                ("genesis_mc", r"\bgenesis_mc\b"),
                ("genesis-mc", r"\bgenesis-mc\b"),
                ("Genesis MC", r"Genesis\s+MC\b"),
                ("GenesisMC", r"GenesisMC\b"),
            ]),
            source_markers: compile_named_regexes(&[
                ("opengrep", r"(?i)\bopengrep\b"),
                ("govulncheck", r"(?i)\bgovulncheck\b"),
                ("clippy", r"(?i)\bclippy\b"),
                ("biome", r"(?i)\bbiome\b"),
                ("oxc", r"(?i)\boxc\b"),
                ("oxlint", r"(?i)\boxlint\b"),
                ("rustc", r"(?i)\brustc\b"),
                ("eslint", r"(?i)\beslint\b"),
                ("tsc", r"(?i)\btsc\b"),
                ("mypy", r"(?i)\bmypy\b"),
                ("ruff", r"(?i)\bruff\b"),
                ("gopls", r"(?i)\bgopls\b"),
                ("golangci", r"(?i)\bgolangci\b"),
                ("reqwest", r"(?i)\breqwest\b"),
                ("github", r"(?i)\bgithub\b"),
            ]),
            refs_pattern: Regex::new(r"(?:\w[\w./_-]+\.\w+)\s*::\s*L?\d+|\b\w+\.\w+:\d+").ok(),
            report_line_pattern: Regex::new(r"(?im)^\s*-\s*\[(?:info|warning|error)").ok(),
        }
    })
}

fn structure_regexes_for(blob: &str) -> &'static [Regex] {
    match blob {
        "blob_01_promessa_readme" => {
            static RE: OnceLock<Vec<Regex>> = OnceLock::new();
            RE.get_or_init(|| compile_regexes(&[r"(?m)^#\s+\S", r"```", r"\n##\s+"]))
        }
        "blob_02_dependency_manifest" => {
            static RE: OnceLock<Vec<Regex>> = OnceLock::new();
            RE.get_or_init(|| {
                compile_regexes(&[
                    r#"(?:\[(?:dependencies|dev-dependencies|package)\]|"(?:dependencies|devDependencies|name)"|(?m)^\s*module\s+\S)"#,
                    r#"(?:=\s*["\d]|:\s*"[^"]+"|(?:==|>=|~=)\s*\d)"#,
                    r"(?m)(?:^\s*\[|^\s*\{|^\s*require\s*\(|^\s*module\s+)",
                    r#"(?:version\s*=|"version"\s*:|(?m)^\s*go\s+\d)"#,
                ])
            })
        }
        "blob_03_test_intent" => {
            static RE: OnceLock<Vec<Regex>> = OnceLock::new();
            RE.get_or_init(|| {
                compile_regexes(&[
                    r"#\[(?:test|case)\]",
                    r"fn\s+\w+",
                    r"async\s+fn",
                    r"describe\(|it\(",
                ])
            })
        }
        "blob_04_repo_outline" => {
            static RE: OnceLock<Vec<Regex>> = OnceLock::new();
            RE.get_or_init(|| {
                compile_regexes(&[
                    r"(?m)^\s*(?:pub\s+)?(?:fn|struct|enum|trait|impl|class|def|interface)\s+\w+",
                    r"(?m)^\s*pub\s+(?:use|mod|fn|struct|enum)",
                ])
            })
        }
        "blob_05_architecture_map" => {
            static RE: OnceLock<Vec<Regex>> = OnceLock::new();
            RE.get_or_init(|| compile_regexes(&[r"->|=>|import|require|from|use\s+"]))
        }
        "blob_06_unsafe_hotspots" => {
            static RE: OnceLock<Vec<Regex>> = OnceLock::new();
            RE.get_or_init(|| {
                compile_regexes(&[
                    r"\[DOMAIN:\s*[^\]]+\]",
                    r"::\s*L?\d+",
                    r"(?i)(?:unsafe|eval|exec|hardcoded|key|injection)",
                ])
            })
        }
        "blob_07_ops_blueprint" => {
            static RE: OnceLock<Vec<Regex>> = OnceLock::new();
            RE.get_or_init(|| {
                compile_regexes(&[
                    r"(?i)(?:FROM|RUN|COPY|WORKDIR|ENTRYPOINT|CMD|name:|on:|jobs:|steps:)",
                    r"Dockerfile|Makefile|workflow",
                ])
            })
        }
        "blob_08_health_report" => {
            static RE: OnceLock<Vec<Regex>> = OnceLock::new();
            RE.get_or_init(|| {
                compile_regexes(&[
                    r"\[DOMAIN:\s*[^\]]+\]",
                    r"::\s*L?\d+",
                    r"(?i)(?:WARNING|ERROR|INFO|complexity|cyclomatic|dead)",
                ])
            })
        }
        "blob_09_community_meta" => {
            static RE: OnceLock<Vec<Regex>> = OnceLock::new();
            RE.get_or_init(|| {
                compile_regexes(&[
                    r#""(?:stargazers_count|forks_count|open_issues_count|pushed_at|updated_at|html_url|stars|forks|watchers)"\s*:\s*"#,
                ])
            })
        }
        "blob_10_souls_canon_context" => {
            static RE: OnceLock<Vec<Regex>> = OnceLock::new();
            RE.get_or_init(|| compile_regexes(&[r"(?m)^#\s+\S", r"(?m)^##\s+", r"SOULS|Souls"]))
        }
        "blob_11_ux_contracts" => {
            static RE: OnceLock<Vec<Regex>> = OnceLock::new();
            RE.get_or_init(|| {
                compile_regexes(&[
                    r"(?i)(?:Props|Events|Dispatch|emits|defineProps|defineEmits|interface\s+\w+Props|component\s+|export\s+(?:function|const)|use\w+|\$props|backend_only_blob)",
                ])
            })
        }
        _ => &[],
    }
}

/// Computes lowercase hex SHA-256 digest of a UTF-8 string.
pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

#[inline]
fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

#[inline]
fn ceil_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx < s.len() && !s.is_char_boundary(idx) {
        idx += 1;
    }
    idx
}

fn sample_payload_utf8_safe(payload: &str) -> String {
    if payload.len() <= SAMPLE_THRESHOLD_BYTES {
        return payload.to_string();
    }
    let head_end = floor_char_boundary(payload, SAMPLE_HEAD_BYTES);
    let mid_raw_start = payload.len().saturating_sub(SAMPLE_MID_BYTES) / 2;
    let mid_start = ceil_char_boundary(payload, mid_raw_start);
    let mid_end = floor_char_boundary(payload, mid_start + SAMPLE_MID_BYTES).max(mid_start);
    let tail_start = ceil_char_boundary(payload, payload.len().saturating_sub(SAMPLE_TAIL_BYTES));

    format!(
        "{}\n... [MIDDLE TRUNCATED] ...\n{}\n... [CONTINUES] ...\n{}",
        &payload[..head_end],
        &payload[mid_start..mid_end],
        &payload[tail_start..]
    )
}

fn score_healthy_size(size: usize, blob: &str) -> (f64, String) {
    let Some(h) = size_heuristic_for(blob) else {
        return (50.0, "no_heuristic".to_string());
    };
    if size == 0 {
        return (0.0, "empty".to_string());
    }
    if size < h.placeholder {
        return (10.0, format!("placeholder({size}<{})", h.placeholder));
    }
    if size < h.min {
        return (50.0, format!("below_min({size}<{})", h.min));
    }
    if size > h.max.saturating_mul(5) {
        return (20.0, format!("bloated({size}>{})", h.max.saturating_mul(5)));
    }
    if size > h.max {
        return (60.0, format!("above_max({size}>{})", h.max));
    }
    (100.0, format!("healthy({size})"))
}

fn score_canonical_structure(sample: &str, blob: &str) -> (f64, String) {
    let regexes = structure_regexes_for(blob);
    if regexes.is_empty() {
        return (50.0, "no_markers".to_string());
    }
    let hits = regexes.iter().filter(|re| re.is_match(sample)).count();
    let score = (hits as f64 / regexes.len() as f64) * 100.0;
    (score, format!("{hits}/{} markers", regexes.len()))
}

fn score_lei_iv_compliance(sample: &str) -> (f64, String, bool) {
    let clean_text: String = sample
        .lines()
        .filter(|line| {
            let trimmed = line.trim();
            !(trimmed.starts_with('[')
                && (trimmed.contains("DIAGNÓSTICO") || trimmed.contains("FALHA_NORMALIZACAO")))
        })
        .collect::<Vec<_>>()
        .join("\n");

    for (label, re) in &patterns().fail_patterns {
        if re.is_match(&clean_text) {
            return (0.0, format!("violation: {label}"), false);
        }
    }
    (100.0, "clean".to_string(), true)
}

fn score_source_diversity(sample: &str) -> (f64, String) {
    let mut found = Vec::new();
    for (name, re) in &patterns().source_markers {
        if re.is_match(sample) {
            found.push(*name);
        }
    }
    match found.len() {
        0 => (50.0, "no_tool_markers".to_string()),
        1 => (30.0, format!("monoculture({})", found[0])),
        2 => (60.0, format!("duo({})", found.join(","))),
        n => (100.0, format!("diverse({n})")),
    }
}

fn score_refs_file_line(sample: &str) -> (f64, String) {
    let n = patterns()
        .refs_pattern
        .as_ref()
        .map_or(0, |r| r.find_iter(sample).count());
    if n == 0 {
        (30.0, "no_refs".to_string())
    } else if n < 5 {
        (50.0, format!("few_refs({n})"))
    } else if n < 50 {
        (75.0, format!("some_refs({n})"))
    } else {
        (100.0, format!("rich_refs({n})"))
    }
}

fn score_no_slop(sample: &str) -> (f64, String) {
    let total: usize = patterns()
        .slop_patterns
        .iter()
        .map(|re| re.find_iter(sample).count())
        .sum();
    if total == 0 {
        (100.0, "clean".to_string())
    } else if total <= 3 {
        (80.0, format!("minor({total})"))
    } else if total <= 10 {
        (50.0, format!("moderate({total})"))
    } else {
        (0.0, format!("slop({total})"))
    }
}

fn score_rebrand_clean(sample: &str) -> (f64, String) {
    for (label, re) in &patterns().rebrand_forbidden {
        if re.is_match(sample) {
            return (0.0, format!("violation: {label}"));
        }
    }
    (100.0, "clean".to_string())
}

fn score_retrocompat_schema(sample: &str, full_payload: &str, blob: &str) -> (f64, String) {
    if blob == "blob_09_community_meta" {
        return if serde_json::from_str::<serde_json::Value>(full_payload).is_ok() {
            (100.0, "json_parseable".to_string())
        } else {
            (0.0, "not_json".to_string())
        };
    }
    if blob == "blob_06_unsafe_hotspots" || blob == "blob_08_health_report" {
        if sample.contains("[DOMAIN:")
            || sample.contains("summary: findings=0")
            || patterns()
                .report_line_pattern
                .as_ref()
                .is_some_and(|r| r.is_match(sample))
        {
            return (100.0, "report_format".to_string());
        }
        return (30.0, "unknown_format".to_string());
    }
    (100.0, "text".to_string())
}

/// Computes the 8-dimension 0–100 quality score for a harvested blob.
pub fn evaluate_blob_quality(artifact_type: &str, payload: &str) -> BlobQualityScoreDto {
    let size = payload.len();
    let sample = sample_payload_utf8_safe(payload);

    let is_healthy_report = artifact_type == "blob_08_health_report"
        && (sample.contains("summary: findings=0") || sample.contains("Sem divida tecnica"));
    let is_healthy_security = artifact_type == "blob_06_unsafe_hotspots"
        && (sample.contains("summary: hotspots=0") || sample.contains("No critical unsafe"));
    let is_clean_audit = is_healthy_report || is_healthy_security;
    let is_json_community = artifact_type == "blob_09_community_meta"
        && serde_json::from_str::<serde_json::Value>(payload).is_ok();
    let is_valid_ux = artifact_type == "blob_11_ux_contracts"
        && (sample.contains("backend_only_blob")
            || sample.contains("component ")
            || sample.contains("props ")
            || sample.contains("Props")
            || sample.contains("defineProps")
            || sample.contains("defineEmits")
            || sample.contains("export function ")
            || sample.contains("export const ")
            || sample.contains("interface ")
            || sample.contains("$props"));

    let dim_size = if is_clean_audit {
        (100.0, "healthy(clean=0)".to_string())
    } else if is_valid_ux {
        (100.0, "valid_ux".to_string())
    } else {
        score_healthy_size(size, artifact_type)
    };

    let dim_structure = if is_clean_audit {
        (100.0, "clean(findings=0)".to_string())
    } else {
        score_canonical_structure(&sample, artifact_type)
    };

    let (lei_score, lei_detail, lei_compliant) = score_lei_iv_compliance(payload);

    let dim_diversity = if is_clean_audit {
        (100.0, "clean(findings=0)".to_string())
    } else if is_json_community {
        (100.0, "github_api".to_string())
    } else {
        score_source_diversity(&sample)
    };

    let dim_refs = if is_clean_audit {
        (100.0, "clean(findings=0)".to_string())
    } else if is_json_community {
        (100.0, "github_api".to_string())
    } else if is_valid_ux {
        (100.0, "ux_inventory".to_string())
    } else {
        score_refs_file_line(&sample)
    };

    let dim_slop = score_no_slop(&sample);
    let dim_rebrand = score_rebrand_clean(payload);
    let dim_schema = score_retrocompat_schema(&sample, payload, artifact_type);

    let weighted_dims: [(&str, f64, &(f64, String)); 8] = [
        ("healthy_size", 20.0, &dim_size),
        ("canonical_structure", 20.0, &dim_structure),
        ("lei_iv_compliance", 20.0, &(lei_score, lei_detail.clone())),
        ("source_diversity", 10.0, &dim_diversity),
        ("file_line_refs", 10.0, &dim_refs),
        ("no_slop", 10.0, &dim_slop),
        ("rebrand_clean", 5.0, &dim_rebrand),
        ("schema_compat", 5.0, &dim_schema),
    ];

    let mut total: f64 = weighted_dims
        .iter()
        .map(|(_, weight, (sc, _))| sc * weight / 100.0)
        .sum();
    if !lei_compliant {
        total = total.min(50.0);
    }

    let dimensions = weighted_dims
        .into_iter()
        .map(|(name, _, (sc, detail))| BlobQualityDimensionDto {
            dimension: name.to_string(),
            score: *sc,
            detail: detail.clone(),
        })
        .collect();

    BlobQualityScoreDto {
        total_score: (total * 100.0).round() / 100.0,
        lei_iv_compliant: lei_compliant,
        dimensions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_evaluate_blob_quality_scans_full_payload_beyond_head_sample() {
        let clean_line = "pub fn safe_helper() -> usize { 1 }\n";
        // head = 0..2000, mid = ~7100..9100, tail = ~14200..16200.
        // Inject violations around offset 3600 (completely outside the truncated sample).
        let mut payload = clean_line.repeat(100);
        payload.push_str("\nERROR: Timeout running step\ngenesis_mc\n");
        payload.push_str(&clean_line.repeat(350));

        let score = evaluate_blob_quality("blob_04_repo_outline", &payload);
        assert!(
            !score.lei_iv_compliant,
            "Lei IV violation past SAMPLE_HEAD_BYTES must be detected on full payload"
        );
        let rebrand_dim = score
            .dimensions
            .iter()
            .find(|d| d.dimension == "rebrand_clean")
            .expect("rebrand_clean dimension");
        assert_eq!(rebrand_dim.score, 0.0);
    }
}
