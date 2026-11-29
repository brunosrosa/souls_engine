//! Living Constitution compiler (`blob_10_souls_canon_context`) anchored in
//! Souls Engine v0.9.5 reality, Double Helix principles, and operator strategic focus.

use std::path::Path;

use souls_protocol::{CanonPreviewDto, StrategicFocusConfigDto};

use crate::blob_quality::sha256_hex;

const BUILTIN_DOUBLE_HELIX_CORE: &str = r#"# SOULS ENGINE CANONICAL CONTEXT (v0.9.5)

## 1. Identity & The Double Helix Principle
The **Souls Engine** is an executive-function cognitive exoskeleton and bare-metal infrastructure built for neurodivergent operators (ADHD / Twice-Exceptional 2e) to eradicate **Flow-Debt**.
Every absorbed feature must deliver tangible human value in daily life (personal routines, inbox/calendar/documents, finances, decision-making, zero-friction UX) grounded on bare-metal engineering rigor (zero VRAM spillover under WDDM, FinOps discipline, `#![forbid(unsafe_code)]`, NT kernel safety).

## 2. The Six Architectural Red Lines (Non-Negotiable)
1. **Zero Local Desktop UI / Systray in `souls_server.exe`:** 100% headless Rust/Tokio daemon serving the SPA and REST/MCP endpoints at `127.0.0.1:9123`.
2. **No L7 Proxy Intercepting Master Chat:** Hermes Agent calls cloud LLMs directly to preserve >95% prefix caching.
3. **No Intradialogue Model Switching:** ParetoBandit routes subagents (`delegate_task`) and auxiliary tasks only.
4. **Canonical Data Isolation:** All state, DBs, vectors, and workspaces stay confined under `.souls_data/`.
5. **11 Canonical Crates Topology:** No extra crates, no collapsing crates (`souls_protocol`, `souls_core`, `souls_ast`, `souls_memory`, `souls_inference_runtime`, `souls_model_router`, `souls_llm_local_arena`, `souls_llm_cloud_arena`, `souls_llm_inventory`, `souls_anthropophagy`, `souls_server`).
6. **Zero Arbitrary `unsafe`:** `#![forbid(unsafe_code)]` everywhere except formally justified FFI/mmap boundaries in `souls_inference_runtime` and `souls_memory`.
7. **Zero Node.js / Electron / JVM Runtime Daemons:** Pure Rust bare-metal + ephemeral isolated sidecars only."#;

const LIVING_ENGINE_INVENTORY_V095: &str = r#"## 3. Living Engine Inventory (Already Implemented in v0.9.5 — Evaluate Novelty Delta Against This!)
Do NOT award high `novelty_delta` for capabilities we already have unless the candidate repo offers a demonstrably superior mathematical heuristic, lower latency, or missing workflow:
- **`souls_protocol`:** Pure DTOs, MCP JSON-RPC 2.0 envelopes, LEAN notation, Multimodal & Evolutive Harness contracts, Anthropophagy V7 contracts.
- **`souls_core`:** ReFS Block Cloning, `PiiRedactor` (Aho-Corasick), `SubprocessGuard`, `SCRUB_ENV`, LEAN compression, DuckDuckGo Lite zero-dep web scraper, Tier 0 HTML->MD + sliding chunker + SipHash dedup + Okapi BM25, Google Bridge (OAuth2 PKCE GV2, Workspace REST, 22+ NotebookLM Wiz RPCs, Routes v2, Apps Script 24/7, Forms, Proactive Pulse), Cognitive Vision O(1) via Windows UIA AXTree LEAN + SoM snapshot, Sovereign PT-BR CPU Audio (`0 MB VRAM` Silero/PCOMP/SenseVoice/Kokoro/faster-whisper), Evolutive Harness (SHA-256 `c1` pins, Cordis LIFO microkernel, Catnap idle scheduler `<1ms` preemption, `agentic_cli` dispatcher).
- **`souls_ast`:** Native/Wasmtime Tree-sitter outlines (70-85% token savings), `CallGraphStore`, Myers Diff, `gitoxide` Frecency Heatmap & Blast Radius.
- **`souls_memory`:** FrankenSQLite STRICT WAL (20+ tables + FTS5), LanceDB Arrow vectors (`0 MB VRAM` mmap), LadybugDB ontological graph (`petgraph`), RRF Hybrid Fusion, Chyros Langevin Decay, JIT Tombstones, WeEvolve Bradley-Terry ELO/EMA, Polyvagal Rapport EMA, `organ_vault`.
- **`souls_inference_runtime`:** NVML thermal/VRAM watchdog (dynamic WDDM ceiling), ASUS ATKACPI fan sensors, O(1) `memmap2` GGUF reader, ONNX CPU Tier 0, `llama.cpp` server/completion/logit-prober, `MinionBatchOrchestrator`, `EphemeralVisionRunner`, `heal_json_response`.
- **`souls_model_router` & Arenas:** `ParetoBanditRouter` (Thompson Sampling + E^3), 17 canonical cloud providers, sub-150ms fallback chains, Circuit Breaker, Cloud Arena (9 cognitive profiles, Nous/OpenRouter sync, Hermes usage ledger), Local Silicon Arena (5 benchmark batteries), Model Hub (`souls_llm_inventory` HF + Range SHA-256 downloader).
- **`souls_server`:** Headless Axum `:9123`, Two-Stage Semantic Switchboard (97+ MCP tools, 18+ skills), OpenAI `/v1/chat/completions` & `/v1/audio/*`, BMAD Agent Inbox (Myers Diff + Gravity Lock), Deep Research STORM Hub, Skills Hub & Forge, Personas Hub, Multi-Pillar SPA Dashboard."#;

/// Compiles the living constitution (`blob_10_souls_canon_context`) with SHA-256 fingerprint.
pub fn compile_living_canon(
    workspace_root: Option<&Path>,
    focus: &StrategicFocusConfigDto,
) -> CanonPreviewDto {
    let mut sections_included = vec![
        "double_helix_manifest".to_string(),
        "six_red_lines".to_string(),
        "living_inventory_v095".to_string(),
        "operator_strategic_focus".to_string(),
    ];

    let mut manifest_excerpt = String::new();
    if let Some(root) = workspace_root {
        let canon_path = root.join("docs").join("planning").join("SOULS_CANON_MANIFEST.md");
        if let Ok(raw) = std::fs::read_to_string(&canon_path) {
            let clean = raw.replace("\r\n", "\n");
            let trimmed: String = clean.chars().take(2_800).collect();
            if !trimmed.trim().is_empty() {
                manifest_excerpt = format!(
                    "\n## Excerpt from Live SOULS_CANON_MANIFEST.md\n{}\n",
                    trimmed.trim()
                );
                sections_included.push("workspace_canon_file".to_string());
            }
        }
    }

    let priorities = if focus.priorities_markdown.trim().is_empty() {
        "- Practical human routines & anti-Flow-Debt workflows\n- Pure Rust bare-metal algorithms (0 MB VRAM)"
    } else {
        focus.priorities_markdown.trim()
    };
    let deprioritize = if focus.deprioritize_markdown.trim().is_empty() {
        "- Bloated UI monoliths (Electron/Node/JVM) with no extractable core"
    } else {
        focus.deprioritize_markdown.trim()
    };

    let compiled_markdown = format!(
        "{BUILTIN_DOUBLE_HELIX_CORE}\n{manifest_excerpt}\n{LIVING_ENGINE_INVENTORY_V095}\n\n## 4. Operator Current Strategic Focus\n### Priorities\n{priorities}\n\n### Deprioritize / Avoid\n{deprioritize}\n"
    )
    .replace("\r\n", "\n");

    let sha256 = sha256_hex(&compiled_markdown);
    let char_count = compiled_markdown.len();
    let estimated_tokens = (char_count / 4).max(1);

    CanonPreviewDto {
        sha256,
        estimated_tokens,
        char_count,
        compiled_markdown,
        sections_included,
    }
}
