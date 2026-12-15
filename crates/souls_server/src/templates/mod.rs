//! Modular Template Assembly Engine for Souls Engine Headless Dashboard.
//!
//! Stitched at compile-time via `concat!` and `include_str!` for zero runtime disk I/O,
//! zero parsing overhead, and single-binary portability.

/// Static compile-time stitched Single Page Application (SPA) HTML.
pub const DASHBOARD_HTML: &str = concat!(
    include_str!("base_head.html"),
    "  <style>\n",
    include_str!("styles.css"),
    include_str!("base_body_start.html"),
    include_str!("components/icons.svg"),
    include_str!("components/topbar.html"),
    include_str!("components/navigation.html"),
    include_str!("tabs/overview.html"),
    include_str!("tabs/google_hub.html"),
    include_str!("tabs/agent_inbox.html"),
    include_str!("tabs/multimodal_hub.html"),
    include_str!("tabs/personas_hub.html"),
    include_str!("tabs/evolutive_harness.html"),
    include_str!("tabs/subagents.html"),
    include_str!("tabs/skills_hub.html"),
    include_str!("tabs/research_hub.html"),
    include_str!("tabs/gemini_notebooks.html"),
    include_str!("tabs/anthropophagy.html"),
    include_str!("tabs/local_models.html"),
    include_str!("tabs/cloud_arena.html"),
    include_str!("tabs/connections.html"),
    include_str!("settings/layout_start.html"),
    include_str!("settings/sidebar.html"),
    include_str!("settings/content_start.html"),
    include_str!("settings/subtab_brain.html"),
    include_str!("settings/subtab_tools.html"),
    include_str!("settings/subtab_reasoning.html"),
    include_str!("settings/subtab_finops.html"),
    include_str!("settings/subtab_router.html"),
    include_str!("settings/subtab_memory.html"),
    include_str!("settings/subtab_sandbox.html"),
    include_str!("settings/subtab_obsidian.html"),
    include_str!("settings/subtab_raw.html"),
    include_str!("settings/layout_end.html"),
    "  <script>\n",
    include_str!("scripts/i18n.js"),
    "\n",
    include_str!("scripts/core_nav.js"),
    "\n",
    include_str!("scripts/telemetry.js"),
    "\n",
    include_str!("scripts/home.js"),
    "\n",
    include_str!("scripts/dashboard.js"),
    "\n",
    include_str!("scripts/local_models.js"),
    "\n",
    include_str!("scripts/fleet_strategy.js"),
    "\n",
    include_str!("scripts/cloud_arena.js"),
    "\n",
    include_str!("scripts/settings.js"),
    "\n",
    include_str!("scripts/subagents.js"),
    "\n",
    include_str!("scripts/skills_hub.js"),
    "\n",
    include_str!("scripts/personas_hub.js"),
    "\n",
    include_str!("scripts/research_hub.js"),
    "\n",
    include_str!("scripts/connections.js"),
    "\n",
    include_str!("scripts/google_hub.js"),
    "\n",
    include_str!("scripts/multimodal_hub.js"),
    "\n",
    include_str!("scripts/evolutive_harness.js"),
    "\n",
    include_str!("scripts/anthropophagy.js"),
    "  </script>\n",
    include_str!("components/modals.html"),
    include_str!("base_body_end.html")
);

/// Returns the stitched SPA dashboard HTML with the active Cargo package version injected.
pub fn dashboard_html() -> &'static str {
    static RENDERED: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    RENDERED
        .get_or_init(|| DASHBOARD_HTML.replace("{{SOULS_ENGINE_VERSION}}", env!("CARGO_PKG_VERSION")))
        .as_str()
}

#[cfg(test)]
mod tests {
    use super::dashboard_html;

    #[test]
    fn test_dashboard_html_includes_modular_etapa0_scripts_without_dev_studio() {
        let html = dashboard_html();
        assert!(html.contains("window.SOULS_I18N"));
        assert!(html.contains("getSoulsUiMode"));
        assert!(html.contains("formatResourceGovernorHuman"));
        assert!(html.contains("function switchTab("));
        assert!(html.contains("function updateDashboardMetrics("));
        assert!(!html.contains("SOULS_DEV_STUDIO_OVERLAY"));
    }

    #[test]
    fn test_etapa1_sovereign_warm_slate_shell_and_dual_mode_integrity() {
        let html = dashboard_html();
        for required in [
            r#"id="souls-app-shell""#,
            r#"id="souls-sidebar""#,
            r#"id="btn-sidebar-toggle""#,
            r#"id="topbar-area-title""#,
            r#"id="btn-ui-mode-toggle""#,
            r#"id="btn-open-external""#,
            "--hermes-wco-right",
            r#"id="btn-pc-health-pill""#,
            r#"id="pc-health-popover""#,
            r#"id="pill-agent-inbox""#,
            r#"data-advanced-only="true""#,
            r#"id="home-command-deck""#,
            r#"id="home-day-card""#,
            r#"id="home-model-picker-modal""#,
            r#"id="shared-info-popover""#,
            r#"id="home-free-tab-count""#,
            r#"id="home-deals-free-strip""#,
            r#"id="cloud-score-xray-modal""#,
            r#"id="cloud-policy-filter-pills""#,
            "applySoulsI18n",
            "loadHomeDailySurface",
            "#070709",
            "#FAFAFA",
            "#22D3EE",
        ] {
            assert!(
                html.contains(required),
                "Expected '{required}' in Monolith Noir DASHBOARD_HTML"
            );
        }

        let topbar_html = include_str!("components/topbar.html");
        let nav_html = include_str!("components/navigation.html");
        let overview_html = include_str!("tabs/overview.html");
        assert!(
            !topbar_html.contains("style=\""),
            "topbar.html must not contain inline style=\"...\""
        );
        assert!(
            !nav_html.contains("style=\""),
            "navigation.html must not contain inline style=\"...\""
        );
        assert!(
            !overview_html.contains("style=\""),
            "overview.html must not contain inline style=\"...\""
        );

        let studio_js = include_str!("scripts/studio_overlay.js");
        assert!(studio_js.contains("souls-studio-copy-btn"));
        assert!(studio_js.contains("rel_x"));
        assert!(studio_js.contains("resolveStudioContext"));
        assert!(studio_js.contains("souls.studio_draft_v2"));
        assert!(html.contains("function renderCloudRankedTable("));
        assert!(html.contains("function fetchLocalModels("));
        assert!(html.contains("function switchSettingsSubtab("));
        assert!(html.contains("function fetchSubAgentSessions("));
    }

    #[test]
    fn test_zero_inline_onclick_template_interpolation() {
        let scripts_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join("templates")
            .join("scripts");
        let entries = std::fs::read_dir(&scripts_dir)
            .expect("scripts directory must exist under templates/");

        let mut violations: Vec<String> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("js") {
                continue;
            }
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown.js")
                .to_string();
            let content = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("failed to read {file_name}: {e}"));
            let bytes = content.as_bytes();
            let len = bytes.len();
            let mut i = 0usize;

            while i + 4 < len {
                if bytes[i] == b'o'
                    && bytes[i + 1] == b'n'
                    && (i == 0 || bytes[i - 1].is_ascii_whitespace())
                {
                    let mut j = i + 2;
                    while j < len && bytes[j].is_ascii_alphabetic() {
                        j += 1;
                    }
                    if j > i + 2 {
                        let mut k = j;
                        while k < len && bytes[k].is_ascii_whitespace() {
                            k += 1;
                        }
                        if k < len && bytes[k] == b'=' {
                            k += 1;
                            while k < len && bytes[k].is_ascii_whitespace() {
                                k += 1;
                            }
                            if k < len && (bytes[k] == b'"' || bytes[k] == b'\'') {
                                let quote = bytes[k];
                                let val_start = k + 1;
                                let mut m = val_start;
                                while m < len && bytes[m] != quote {
                                    m += 1;
                                }
                                let attr_val = &content[val_start..m.min(len)];
                                if attr_val.contains("${") {
                                    let line_num =
                                        content[..i].bytes().filter(|&b| b == b'\n').count() + 1;
                                    let ev_name = &content[i..j];
                                    violations.push(format!("{file_name}:{line_num} ({ev_name})"));
                                }
                                i = m.saturating_add(1);
                                continue;
                            }
                        }
                    }
                }
                i += 1;
            }
        }

        assert!(
            violations.is_empty(),
            "Found inline HTML event handler(s) using template interpolation `${{...}}` (migrate to delegated data-* attributes):\n{}",
            violations.join("\n")
        );
    }
}
