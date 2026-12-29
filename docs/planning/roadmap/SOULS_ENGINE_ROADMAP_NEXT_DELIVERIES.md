# SOULS_ENGINE_ROADMAP_NEXT_DELIVERIES.md — Roadmap Canônico de Entregas & Evolução Rumo à v1.0

> **STATUS DO DOCUMENTO:** CANÔNICO & VINCULANTE (DOCS-AS-GUARDRAILS)
> **GUIA DE RETOMADA & PROMPTS:** [CONTINUATION_PLAYBOOK.md](file:///Z:/souls_engine/docs/planning/CONTINUATION_PLAYBOOK.md) *(ordem integrada sem retrabalho `?studio=1` + `v0.9.90` ➔ `v1.0.0` e bases de prompt prontas)*
> **VERSÃO CONSOLIDADA:** v0.9.8+3 (Dezembro/2026 — Estabilização, Hotfix Hermes Desktop, Wave 1A/1B, Frota Unificada, MoA & 109 Tools MCP) ➔ Próxima trilha atômica: **`v0.9.8+4` (`?studio=1` Core) ➔ `v0.9.90` (`ADR-039`) ➔ `v0.9.91` ➔ `v0.9.99` (`+1/+2/...`)** ➔ **`v1.0.0-rc`** ➔ **Meta Final: `v1.0.0 REAL`**
> **ARQUITETURA:** 11 Crates Canônicas Bare-Metal (Rust/Tokio) • Loopback HTTP/SSE `127.0.0.1:9123`  
> **SIMBIOSE:** Hermes Agent Desktop (Python 3.11) + Antigravity CLI + Web Dashboard SPA  
> **SSOT DE DADOS:** Resolvido de forma agnóstica via `souls_core::paths` (`SOULS_DATA_DIR` ➔ dev `Z:\souls_engine\.souls_data\db\` ➔ prod `%LOCALAPPDATA%\SoulsEngine\data\db\`, contendo `souls_memory.db` + `souls_anthropophagy.db` em FrankenSQLite STRICT WAL)

---

## 1. VISÃO GERAL & PRINCÍPIOS ARQUITETURAIS VINCULANTES

O **Souls Engine** opera como uma infraestrutura bare-metal headless (Rust/Tokio) em loopback TCP local `127.0.0.1:9123`. Ele atua como acelerador de silício, motor de AST, hipocampo de memória L3 e orquestrador de subagentes para o **Hermes Agent** e IDEs compatíveis (Antigravity, Cursor).

```mermaid
flowchart TD
    subgraph HermesAgent ["Hermes Agent Desktop (Python 3.11)"]
        MasterChat["Chat Interativo Mestre (Nuvem Direta)"]
        Delegator["Orquestrador de Subagentes (delegate_task)"]
    end

    subgraph SoulsEngineDaemon ["Souls Engine Daemon (:9123 Headless Bare-Metal)"]
        MCPTrans["Transporte MCP (JSON-RPC 2.0 / Streamable HTTP & SSE)"]
        Router["ParetoBandit & model_task_profiles"]
        Sessions["Gerenciador de Sessões L3 (handoff / sub_agent)"]
        Inference["souls_inference_runtime (llama.cpp / NVML Watchdog)"]
        Memory["souls_memory (SQLite STRICT / LanceDB / LadybugDB)"]
        Inventory["souls_llm_inventory (Model Hub / Hardware Profiler)"]
        Core["souls_core (LEAN / CCR / Sandbox / DuckDuckGo Lite)"]
        AST["souls_ast (Tree-sitter / Myers Diff / gitoxide)"]
    end

    subgraph HardwareHost ["Silício Físico (Host Windows 11)"]
        dGPU["NVIDIA GeForce RTX 2060m (6GB VRAM / Teto WDDM 5.2GB)"]
        HostCPU["Intel Core i9 (8C/16T, AVX2, 32GB RAM DDR4)"]
    end

    MasterChat -->|SSE Direto sem Proxy L7| CloudAPI["Anthropic / OpenAI / DeepSeek / Google"]
    Delegator -->|1. Consulta souls_route_subtask| MCPTrans
    MCPTrans --> Router
    Router -->|Retorna Modelo Ótimo & Config| Delegator
    Delegator -->|2. Inicia Subagente com Modelo Prescrito| Sessions
    Delegator -->|3. Inferência Local /v1/chat/completions| Inference
    Sessions --> Memory
    Inference --> dGPU
    Inference --> HostCPU
    MCPTrans --> AST
    MCPTrans --> Core
```

### As 6 Linhas Vermelhas (AGENTS.md)
1. **Zero Desktop UI no Daemon (Companion Desacoplado Permitido — `ADR-038`):** O binário `souls_server.exe` / `souls_engine.exe` é 100% headless. A observabilidade visual pertence ao Web Dashboard SPA servido na porta `9123` e integrado ao Hermes Agent. Por força do `ADR-038`, autoriza-se exclusivamente um **companion de bandeja desacoplado** em processo separado (`souls_launcher`), restrito a indicar status, abrir o painel web e iniciar/parar o daemon.
2. **Nenhum Proxy L7 para o Chat Mestre:** O Hermes Agent resolve suas APIs de nuvem diretamente, preservando o *prefix caching*.
3. **Nenhum Chaveamento Intradiálogo:** O ParetoBandit atua exclusivamente em subagentes (`delegate_task`) e tarefas de suporte (`auxiliary.*`).
4. **Sem Poluição fora do Diretório Canônico de Dados:** No ambiente de desenvolvimento, reside em `Z:\souls_engine\.souls_data\`; em ambientes de produção/distribuição universal, resolve de forma agnóstica via `SOULS_DATA_DIR` (`%LOCALAPPDATA%\SoulsEngine\data\` no Windows, `~/.local/share/souls_engine/` no Linux, `~/Library/Application Support/SoulsEngine/` no macOS), sem nunca espalhar arquivos temporários soltos.
5. **Topologia Controlada:** Workspace estruturado estritamente nas crates canônicas homologadas.
6. **Zero `unsafe` Arbitrário:** Workspace sob `#![forbid(unsafe_code)]`, exceto delimitações auditadas com `// SAFETY:`.

---

## 2. HISTÓRICO CONSOLIDADO DE ENTREGAS (O QUE JÁ FOI REALIZADO)

Até a consolidação da **Milestone v0.6.0**, todo o ciclo fundacional de infraestrutura, inferência, governança comportamental (Skills + Personas) e interface foi construído e homologado:

### 2.1 Tabela Histórica de Sessões e Marcos (v0.1.0 ➔ v0.6.0)

| Sessão / Marco | Escopo Principal | Estado | Principais Entregas |
| :--- | :--- | :---: | :--- |
| **Sessões 1 & 2** | Daemon Base & Cérebro L3 | **100% CONCLUÍDO** | `souls_server` (:9123), Axum HTTP/SSE, FrankenSQLite STRICT WAL, LanceDB e LadybugDB. |
| **Sessão 3** | Conexão Viva Hermes Desktop | **100% CONCLUÍDO** | Configuração do `config.yaml`, junction ReFS de modelos, FinOps guardrails e MCP live. |
| **Sessão 4** | AST Tree-sitter & NVML | **100% CONCLUÍDO** | Transplante `souls_ast` (outlines, slices, callers), watchdog NVML bare-metal e cálculo EWMA. |
| **Sessão 5** | Cloud Arena Benchmarking | **100% CONCLUÍDO** | Crate `souls_llm_cloud_arena`, 9 perfis cognitivos, ingestão Nous/OpenRouter e sync diário. |
| **Sessão 6** | Governança Master Brain | **100% CONCLUÍDO** | Tríade de Líderes na nuvem, cálculo de Fronteira de Pareto e alternância de perfis. |
| **Sessão 7** | Web Dashboard SPA (V1) | **100% CONCLUÍDO** | Interface web inicial servida via Axum com abas de Overview, Arenas e Settings globais. |
| **Sessão 8** | Homologação Clínica E2E | **100% CONCLUÍDO** | 156/156 cenários clínicos aprovados (100%), 52 tools, 15 skills, zero leak de VRAM. |
| **Sessão 9 & 10** | Silício Neural & Des-staging | **100% CONCLUÍDO** | 15 modelos físicos mapeados, sandbox Win32 segura, LEAN compression e dedup SipHash. |
| **Sessão 11** | Skills & Curadoria Obsidian | **100% CONCLUÍDO** | 15 Skills sincronizadas, pipeline de curadoria `raw/` ➔ `wiki/` com Privacy Shield local. |
| **Sessão 12 & 13** | Telemetria SSE & Simbiose | **100% CONCLUÍDO** | Streaming SSE em tempo real, persistência em `souls_config.toml` e integração de plugins Hermes. |
| **Sessão 14 & 15** | Settings UX & Design System | **100% CONCLUÍDO** | Sub-abas com tooltips explicativos, modal de aplicação rápida de modelos e ranking Top 50. |
| **Sessão 16** | Context LEAN & Sandbox | **100% CONCLUÍDO** | Crate `souls_core` (DuckDuckGo Lite na RAM, truncagem head+tail 50/70, 65/65 testes PASS). |
| **Sessão 17** | Model Hub & Profiler | **100% CONCLUÍDO** | Crate `souls_llm_inventory` (RFC-007), download sequencial com HTTP Range e verificação SHA-256. |
| **Sessão 18** | Local Silicon Arena | **100% CONCLUÍDO** | Crate `souls_llm_local_arena`, 5 baterias empíricas ADR-007 no silício real (32/32 testes PASS). |
| **Sessão 19** | Two-Stage Switchboard | **100% CONCLUÍDO** | Switchboard em 2 estágios (<1.7ms na CPU AVX2), projeção dinâmica no `tools/list` (33/33 PASS). |
| **Milestone v0.5.0** | **Modularização UI & SSOT Rust** | **100% CONCLUÍDO** | **ADR-012:** Monólito de 15k linhas decomposto em 25 componentes em `templates/` via `concat!(include_str!(...))` em `.rodata`. Unificação de dependências no root `Cargo.toml`. Teto de contexto dGPU dinâmico baseado em VRAM real. Revisão total das sub-abas de Settings (zero mocks). |
| **Milestone v0.6.0** | **Skills Hub & Hermes Personas** | **100% CONCLUÍDO** | **Skills Hub:** Catálogo multi-ambiente, índice RAM 101k+, quarentena Zero-Trust, Auto-Fix seguro (`body_preserved_exact`) e Estúdio Forge. **Hermes Personas:** Aba dedicada `🎭 Personas`, Guardião de Privacidade & Coerência em 1 clique, cirurgia hierárquica YAML, Bancada Dupla (`Painel Rápido` + `SOUL.md`), Estúdio Criar/Clonar, Arquivamento e Comparador Myers Diff (48/48 testes PASS). |
| **Milestone v0.7.0** | **Deep Research Hub & SSOT Control Plane** | **100% CONCLUÍDO** | **Deep Research Hub:** Aba `🔬 Pesquisa Profunda` (5 sub-abas: Nova Missão STORM, Missões Ativas SSE, Biblioteca viva/Myers Diff/Obsidian, Scorecard E³ + Domain Trust, Doctor & 1-Click Provisioning), SSOT ReFS puro, 4 tools MCP `research.*` (59 tools canônicas), 53/53 testes PASS. |
| **Milestone v0.7.1** | **Tier 0 Determinístico Zero-LLM** | **100% CONCLUÍDO** | **souls_core::research:** Conversor streaming HTML->MD zero-allocation com blindagem UTF-8, chunker deslizante (~500-600 palavras c/ overlap de 80), normalizador de URLs e dedup SipHash 2-4, ranqueador lexical BM25 e esteira integrada de compressão (47/47 testes PASS). |
| **Milestone v0.7.2** | **Tier 1 Operário Local & Protocolo MinionS** | **100% CONCLUÍDO** | **souls_inference_runtime::minions:** Protocolo MinionS para extração de claims epistêmicos, estatísticas e síntese atômica, saídas estruturadas com auto-cura JSON (`heal_json_response`) e orquestrador de lote com FinOps WDDM (fallback CPU AVX2 com zero spillover PCIe a 0 MB VRAM extra, 52/52 testes PASS). |
| **Milestone v0.7.3** | **Universal Cloud Dispatch Gateway & Fallback Chains** | **100% CONCLUÍDO** | **souls_model_router + souls_llm_cloud_arena + souls_server:** Resolução de contingência em sub-150ms (`resolve_fallback_chain`), Circuit Breaker & Quarentena sob HTTP 429/500/timeout com auto-recuperação, FinOps Prompt Cache (DeepSeek, Groq, Cerebras, Together, Bedrock, Azure), catálogo multi-cloud canônico expandido e sub-aba visual `🛡️ Provedores & Fallback` no Dashboard (56/56 testes PASS). |
| **Alfândega v0.7.x** | **Revisão Ampla, Hardening & Release Oficial** | **100% CONCLUÍDO** | **Inspeção de Alfândega:** 193/193 testes PASS no workspace, isolamento Axum de RNG thread-safety (`std::thread::spawn`), MCP `route_subtask` enriquecido com `fallback_chain`/`cached_tokens`/`max_budget_usd`, compilação Release MSVC LTO (114.4 MB), live smoke test sub-5ms e instalação operacional em `%LOCALAPPDATA%\SoulsEngine` via `tools/install_souls.ps1`. |
| **Milestones v0.8.0 ➔ v0.8.3** | **Streaming PDF, Gateways Globais & Visão Cognitiva O(1)** | **100% CONCLUÍDO** | PDF Streaming nativo em SQLite STRICT WAL, integração de gateways de CLIs agênticas (`agy`, `claude`, `codex`), reverse-engineering do NotebookLM (Google Universe Bridge / GV1), e visão AXTree O(1) sem alocação de VRAM. |
| **Milestone v0.9.0** | **SSOT de Modelos, Cockpit de Evolução, Quarentena & Unificação Multi-Cloud** | **100% CONCLUÍDO** | **v0.9.0 Oficial:** Agnosticismo real de hardware no backend (Dynamic NVML / profiler CPU Brand / zero `%USER%` hardcoded em Rust), parser MoE inteligente (`30B-A3B`, `8x7B`, `8x22B`), ciclo de quarentena de skills com endpoints de descarte/limpeza (`/discard` e `/clear`), Doctor 2.0 com cofre atômico de credenciais persistente (`/credentials/save`), unificação dos 16 provedores canônicos no ParetoBandit/Arena/Subagentes, Cockpit de Evolução Pessoal com 4 KPIs e ações rápidas no Overview, modais nativos `appConfirm`/`appPrompt` e resolução de todos os 175 onclicks (296/296 testes PASS). A purga profunda de inline styles e ícones SVG foi formalmente concluída na Milestone v0.9.1 dedicada de Design System. |
| **Milestone v0.9.1** | **Precision Dark UI, Ícones Vetoriais SVG & Purga de Estilos Inline** | **100% CONCLUÍDO** | **v0.9.1-A..F (76/76 testes PASS em `souls_server`):** Topbar consolidada em 6 Pilares + subnavs contextuais + Settings em 4 categorias + Command Palette (`Ctrl+K`), sprite SVG Duotone (`80` símbolos em `components/icons.svg` + `uiIcon()` sem emojis residuais na UI), purga total de hardcodes de hardware (`RTX`/`9980HK`/`i9`) e caminhos absolutos (`Z:\souls_engine`/`rosas`) por vínculos reativos de telemetria/host, 6 Lab Drawers `<details class="lab-drawer">` colapsáveis, tokens `oklch` + purga dos estilos inline estáticos nos 27 parciais HTML e 5 scripts JS (`styles.css`), estabilização CLS = 0 (`min-height` + `contain: layout style;`), Auto-Save com debounce de 400ms em Settings visuais, alinhamento dos 9 perfis cognitivos ADR-009 e ranking multiobjetivo na Cloud Arena, Trio Recomendado evolutivo + catálogo HF híbrido/trending + estimativa física de TPS e Explorer unificado com autocomplete no Model Hub, auditoria cross-tab zero-mocks/zero-404 nas 8 abas e 6 sub-abas de Settings, e Cockpit Pulse auditável em 4 pilares. |
| **Milestone v0.9.2** | **Google Personal & Life Hub, BMAD Agent Inbox & Multi-Conta OAuth2** | **100% CONCLUÍDO** | **v0.9.2 Oficial (ADR-030):** Cofre encriptado multi-conta **GV2** + OAuth2 PKCE (`RFC 7636 S256`) + importação `gws` + Google Doctor, **Híbrido Seguro** (Workspace REST oficial, **Routes API v2** com `X-Goog-FieldMask`, People/Contacts, YouTube Innertube + parser XML/SRV3, Tasks + Obsidian Quick Capture para `@gmail.com`, 22+ RPCs Wiz corrigidos + `nlm` CLI, Custom Gems via Gemini API oficial com bloqueio de `StreamGenerate` na conta primária), **Governança BMAD** (`BlastRadiusTier` em 3 níveis, 4 políticas multi-conta, `wrap_untrusted_content` com nonce anti-injection, `SessionTaintTracker` 30m e `AgentInboxStore` com Myers Diff + Gravity Lock + `audit_log.jsonl`), 17 novas ferramentas MCP (`14 google.*` + `3 inbox.*` = **80 tools canônicas**), 16ª skill `google-life-hub` no Switchboard, 39 rotas `/api/v1/google/*` + 5 rotas `/api/v1/inbox/*`, e abas SPA `Google Life Hub`, `Gemini Notebooks` (player HTTP Range) e `Agent Inbox` + badge global na Topbar (zero inline styles). |
| **Milestone v0.9.2.1** | **Pulso Proativo Multi-Cadência, Apps Script 24/7, Forms, Chat & MinionS** | **100% CONCLUÍDO** | **v0.9.2.1 Oficial (ADR-031 / `version = "0.9.2+1"`):** Heartbeat multi-cadência (5m `oauth_health`/`commute` 90m, 10m `gmail_vip`, 15m `forms`/`drive_sync`) com backoff isolado por monitor, Quiet Hours configurável/desligável e entrega tripla (SSE `/api/v1/google/events/stream`, `prefetch()` efêmero no `hermes_memory_souls` sem tocar em `system_prompt_block()`, Webhook/Telegram opt-in); **Apps Script 24/7** via `script.googleapis.com/v1` + 5 templates curados + scanner estático (`appsscript.json`, segredos, Cartão de Permissões em Português Humano) + BMAD Myers Diff/Gravity Lock; **Google Forms API v1** (stats + Markdown) e **Google Chat API v1** (exclusivo Workspace corporativo + Webhook); **MinionS Google Deep Analyze** (Tier 0 BM25 + cache SHA-256 em `.souls_data/google/minions_cache/` + guarda GGUF/WDDM/AVX2 + exportação 1-clique Obsidian/NotebookLM); **Auto-Sync Drive ↔ NotebookLM** (`sync_links.json` + gancho pós-push Docs/Sheets); OAuth incremental (`include_granted_scopes=true` + `missing_recommended_scopes`); **5 novas tools MCP** totalizando **85 ferramentas canônicas** (`7` Level 0 + `78` progressivas) e **21 novas rotas REST**. |
| **Milestone v0.9.2.2** | **Alfândega Hermes ↔ Souls, Cloud Arena 2.0 & Ledger FinOps Real** | **100% CONCLUÍDO** | **v0.9.2.2 Oficial (ADR-032 / `version = "0.9.2+2"`):** Normalização estrita de slugs e rotas canônicas do Hermes Desktop (`nous`, `openrouter`, `custom`, `deepseek`, `anthropic`, `openai-api`, `gemini`, `copilot`), limpeza de `context_length` órfão, sincronização multi-perfil (`profiles/*`), destravamento de sessões presas em fallback no `state.db`, toggle `moa.enabled` e sincronia não-destrutiva de `hermes.desktop.favorite-models` (`ui-preferences.json`); ingestão de modelos gratuitos `:free` ($0) + OpenRouter exclusivos sem colisão de variantes (`Pro`/`Flash`/`Flex`); rebalanceamento dinâmico de Pareto (Pódio/Tabela/`.sort()`), filtros **`Nous Portal` (padrão) → `OpenRouter` → Gateways Ativas → `Gratuitos ($0)` → `Todos`**, coluna `Usar` após `Status`, modal de aplicação com pré-voo OAuth/API Key inline 1-clique e simulador mensal; **Ledger FinOps Real (`hermes_usage_ledger`)** via `?mode=ro` sobre `state.db` + 3 novas rotas REST (`/api/v1/hermes/customs`, `/customs/repair`, `/api/v1/cloud/finops`). |
| **Milestone v0.9.2+3** | **Despacho Universal `tool_dispatch`, Inferência Física & Scanner `llama.cpp`** | **100% CONCLUÍDO** | **v0.9.2+3 (`version = "0.9.2+3"`):** Meta-ferramenta `tool_dispatch`/`dispatch` promovida ao Boot Level 0 (**8** tools visíveis no handshake estático de clientes como Hermes + trava `-32602` de recursão, elevando o catálogo para **86** ferramentas canônicas); extirpação total de mocks em `/v1/chat/completions`; scanner numérico dinâmico de builds CUDA `llama.cpp` (`resolve_latest_llamacpp_binary`). |
| **Milestone v0.9.3** | **Percepção Multimodal Híbrida, Áudio Soberano PT-BR & Rapport Polivagal** | **100% CONCLUÍDO** | **v0.9.3 Oficial (ADR-033 / `version = "0.9.3"` — Alfândega Grau S+):** Visão AXTree LEAN Windows UIA (`-STA`) + Diff estrutural + Snapshot On-Demand Set-of-Mark (`vision_snapshot_ledger` SHA-256) + `EphemeralVisionRunner` (`Qwen2.5-VL-3B` priorizando `mmproj` irmão e `Auto` sem prompt a `0 MB VRAM`); Áudio Soberano PT-BR em CPU (`ZERO_AUDIO_VRAM_CONSUMPTION_MB = 0`, Silero VAD + PCOMP, SenseVoice + filtro de alucinação, Camada 3 prosódia), cascatas reais TTS (`Kokoro -> Piper -> Edge Neural PT-BR -> Windows SAPI Maria`) e STT (`SenseVoice -> whisper.cpp -> faster-whisper CPU int8 Systran/faster-whisper-base 1-clique -> Windows Speech estrito sem fallback cross-language`), gateway OpenAI (`/v1/audio/speech`, `/v1/audio/transcriptions` c/ `response_format="text"`), Rapport Polivagal EMA (`user_rapport_profile` + `_fetch_voice_rapport_block` `prefix-cache-safe`), Alfândega de Voz multi-perfil (`config.yaml` + `profiles/*` + `.yaml.bak`), **91** ferramentas MCP / **17** skills Switchboard (`souls-multimodal-perception`), sub-aba **Voz & Visão Híbrida** no Cockpit e homologação E2E ao vivo em PT-BR (`88` core / `61` inference / `92` server PASS). |
| **Milestone v0.9.4** | **Souls Evolutive Harness (Cordis, Catnap, Tombstones & The Ralph Loop)** | **100% CONCLUÍDO** | **v0.9.4+2 Oficial (ADR-034 / `version = "0.9.4+2"` — Auditoria & Hardening Final):** Pinagem SHA-256 LF sobre os 4 arquivos `c1` sob `%LOCALAPPDATA%\hermes` (`AGENTS.md` + `SOUL.md` em `fail_closed`, `MEMORY.md` + `USER.md` em `watch` + botão `POST /api/v1/harness/pins/resign`), normalização estrita POSIX `/` e `SCRUB_ENV`; **Microkernel Reversível DeepSeek Cordis** (`c2`/`c5`/`c7`/`c8` em pilha LIFO `< 1 ms`, reativação 1-clique, `cordis_fibers.json`, coefeitos reativos e guarda Split-Brain em `drift_streak >= 3 || ema < 0.40`) com injeção *prefix-cache-safe* **contextual à intenção** via `/api/v1/harness/cues` em `prefetch()` e `route_subtask`; **Cognitive Catnap Protocol** (loop `45s` round-robin, idle `>= 180s` com `PassiveConnectionGuard` sem auto-contagem, GPU `<= 62.0°C` + histerese `+5.0°C` e `<= 68.0°C` CPU-light, preempção `< 1 ms`, `$0.00` padrão, *Quiet Hours* configurável, backoff isolado e `runmark.fingerprint`); **Tombstones Lógicos JIT** (`action="preview"` somente leitura por padrão, blindagem total de `STABLE` em varreduras automáticas, causalidade temporal anti-ciclo, parser `k: v` sem falsos positivos em `http://`/`2e:`, `LadybugDB` limpo ao restaurar); **Fecho de Loop & DX (`v0.9.4+2`)**: `telemetry_events` no DDL `STRICT`, `sub_agent(complete)` integrando `weevolve_ratings` + `telemetry_events` + `pareto_bandit_priors` (`-32013 ResourceNotFound` sem panic), `route_subtask` diferenciando `-32012 TokenBudgetExceeded` de `-32002 VramThermalThrottled`, **The Ralph Loop -> Quarentena & Chave Top-Level `"quarantine"`**, **96** ferramentas MCP (5 `harness_*` unificadas em `ops`) / **18** skills Switchboard, **19** tabelas `STRICT`, **13** rotas `/api/v1/harness/*`, UI zero-jargão e **Companion Systray Desacoplado** não-bloqueante (`souls_icon_gray.ico` quando parado + *takeover* limpo no atalho). |
| **Milestone v0.9.5** | **Souls Anthropophagy, SAST Estático, Dossiê 360° & Alfândega Geral** | **100% CONCLUÍDO** | **v0.9.5 Oficial ([ADR-036](file:///Z:/souls_engine/docs/decisions/adrs/ADR-036-Souls-Anthropophagy-Motor-Engenharia-Reversa-e-Dossie-360.md)):** Motor nativo `souls_anthropophagy` com banco isolado `souls_anthropophagy.db` (**10** tabelas `STRICT` + FTS5 + **3** views), Radar GitHub ETag (`$0.00`), parser recursivo descendente SPDX bloqueando extração de código para `CopyleftViral` e `Restrictive`, **11** recortes canônicos (`CANONICAL_BLOB_TYPES`) + **4** sidecars SAST (`opengrep`, `biome`, `ruff`, `oxlint` sob `WindowsJobGuard`), Debate 3 Lentes + SGR 5 Blocos + Anti-Homogenização + Embargo, Matriz 7 slots + FinOps pré-voo, Catnap `anthropophagy_drift_check` (`$0.00`), **5** tools MCP (**104** canônicas = **8** Boot Nível 0 + **96** progressivas) / **19** skills Switchboard (`souls-anthropophagy`), **7º Pilar SPA (`Antropofagia Digital`)** com Super-Tabela, Triagem Relâmpago, Comparador e Dossiê 360° (8 abas) e **descomissionamento definitivo do `_donor/`**. |
| **Milestone v0.9.6** | **Fundação Modo Produto, NTFS Agnóstico, LLM Wiki & Branding MCP** | **100% CONCLUÍDO** | **v0.9.6 Oficial ([ADR-038](file:///Z:/souls_engine/docs/decisions/adrs/ADR-038-Modo-Produto-Distribuicao-Universal-v1.md)):** Emendas constitucionais no `AGENTS.md`, `souls_core::paths` + gate 11/11 zero `Z:` em produção (`no_hardcoded_z_drive_gate`), suporte NTFS de primeira classe (`VACUUM INTO` + PRAGMAs adaptativos) e guarda anti-OneDrive para GGUFs; quitação de `BUG-001/002`, `A1–A3`, `A9` + Whisper-Quiet SSE; **LLM Wiki** em `Documentos\Souls Engine\LLM Wiki` (`souls_core::llm_wiki` com `SCHEMA.md`/`index.md`/`log.md` na raiz + Obsidian Bases `.base` + sync L3 `syntheses`/`daily`/`<!-- human-lock -->` + vínculo Hermes `WIKI_PATH` em `/api/v1/llm-wiki/*`); galeria pública com **8 personas** (incluindo **Finanças Pessoais** e **Patrimônio & Investimentos** com privacidade estrita); ícones oficiais embutidos via `include_bytes!` (MCP `serverInfo.icons` em base64, `/favicon.ico`, `/apple-touch-icon.png` e plugin Hermes). |
| **Milestone v0.9.7** | **Silício Universal (`CUDA`/`Vulkan`/`CPU`), `llama.cpp` Auto & `v0.9.7+1`** | **100% CONCLUÍDO** | **v0.9.7 / v0.9.7+1:** Profiler DXGI + NVML + Registro (`CpuOnly` a `DedicatedHigh`), gerenciador automático de `llama.cpp` (CUDA 12 / Vulkan / CPU AVX2 + digest SHA-256 + anti-Zip-Slip + fallback automático), Starter Packs por faixa de hardware, separação `A5`, A/B `A7` (KV `q8_0/q8_0`), encoder PT-BR `A10` (`Qwen3-Embedding-0.6B-Q8_0` 0 MB VRAM), Alfândega de Pseudonimização Reversível (`105` tools MCP), e `HostResourceGovernor` com `0,0938%` CPU em repouso + `607` testes PASS e `0` warnings. |
| **Milestone v0.9.8** | **Cara de Produto ("Monolith Noir"), Redesign Hermes-Native & Wave 1A/1B (`+1/+2`)** | **100% CONCLUÍDO** | **v0.9.8 / v0.9.8+1 / v0.9.8+2:** `DESIGN.md`, `souls-product-craft`, Dual-Mode `Essencial`/`Avançado`, área segura embarcada + hotfix CSS `.codicon-souls-ghost` no plugin Desktop, transparência Cloud Arena (`Gratuitos ($0)`, `Ofertas`, `ZDR`, `Raio-X do Score`, `Novos` e ordenação por uso real via `hermes_usage_ledger`), base `i18n.js` (`130+` chaves), fatiamento inicial JS em 5 módulos, overlay `?studio=1`, paleta semântica Wave 1A e Google 3-rotas Plug-and-Play sem CASA + tráfego 2 camadas Wave 1B (**109** ferramentas MCP), plano multi-gateway (`HERMES_GATEWAY_UNIFICATION_PLAN.md`) e quitação empírica `A4`/`A8`/`A6`. |

### 2.2 Inventário de Ativos Consolidados na `v0.9.8+2`
* **Topologia de Crates:** 11 Crates canônicas estritamente sincronizadas via `[workspace.dependencies]` (`_donor/` removido permanentemente).
* **Catálogo MCP:** **109** Ferramentas canônicas (**8** Boot Nível 0 com `tool_dispatch` + **101** sob revelação progressiva) divididas nos namespaces (`code.*`, `context.*`, `memory.*`, `think.*`, `ops.*`, `sys.*`, `research.*`, `google.*`, `inbox.*`, `ui.*`, `harness_*`, `anthropophagy.*`).
* **Persistência, Silício & UI:** **20** tabelas `STRICT` em `souls_memory.db` + **10** tabelas `STRICT` em `souls_anthropophagy.db`, **19** skills canônicas no Switchboard (`23` diretórios em `.agents/skills/`), **57** arquivos em `crates/souls_server/src/templates/`, Profiler 2.0 (DXGI + NVML + CPU AVX2 + `llama.cpp` auto), Google 3-rotas sem CASA (Wave 1B), `souls_core::paths` (gate zero `Z:` em Rust), LLM Wiki e sub-perfis Hermes sincronizados em PT-BR (`default`, `financas`, `hiperfocos`, `saude`).
* **Binários de Produção:** `souls_server.exe` / `souls_engine.exe` / `souls_arena.exe` compilados em release MSVC, com gateway OpenAI `/v1/*` + `/mcp` + `/api/v1/harness/*` + `/api/v1/anthropophagy/*` operando em `127.0.0.1:9123` (`Nominal`).

---

## 3. MATRIZ DE DEMANDAS, SCRATCHPAD, AUDITORIA & ANÁLISE DE GAPS

Cruzamento do draft [`docs/reference/lembretes.txt`](file:///Z:/souls_engine/docs/reference/lembretes.txt), dos documentos de pesquisa e da **Auditoria Empírica Pré-v0.9.9x (2026-12-15)** sobre o código real das 11 crates e a instalação viva do Hermes Agent:

| Item do Lembrete / Auditoria | Descrição Sintética | Estado Real no Código (`v0.9.8+2`) | Destino Atômico & Referência |
| :--- | :--- | :---: | :--- |
| **#1 Refatoração de UI** | Quebrar monólito HTML/JS/CSS em módulos para manutenção ágil | **PARCIAL (Fase 1 v0.5.0; nova escala)** | `templates/` tem 57 parciais, mas surgiram novos mini-monólitos (`styles.css` 409 KB, `local_models.js` 215 KB, `google_hub.js` 156 KB, `settings.js` 138 KB, `main.rs` 426 KB) ➔ Fatiamento cirúrgico em **`v0.9.93`**. |
| **#2 Revisão de Deps Rust** | Unificar versões, podar excessos e auditar segurança/tamanho | **PARCIAL (SSOT v0.5.0; falta poda)** | `[workspace.dependencies]` ativo, mas `tiktoken` (ADR-011) segue vivo, `lopdf` duplicado, `tokio/full` global, `Cargo.lock` com múltiplos `hashbrown`/`base64`/`syn`, `strip = "none"` (binário 173 MB) e falta `cargo audit`/`deny` ➔ **`v0.9.93`**. |
| **#3 Skills Hub & Forge** | Visualização, descoberta, busca em APIs e criação agêntica local de skills | **CONCLUÍDO (v0.6.0 / v0.9.4)** | `skills_hub.rs` (165 KB), 101k+ RAM, Quarentena, Ralph Loop e Forge; extensão futura com `hermes skills tap` e Portable Agent Plugins v1. |
| **#4 Perfis Hermes (`SOUL.md` vs `AGENTS.md`)** | Inspecionar/editar identidade e configs dos perfis + contratos de projeto no Dashboard | **PARCIAL (GAP `c1` / `AGENTS.md`)** | `personas_hub.rs` gerencia `SOUL.md`, `config.yaml`, `profile.yaml` e `MEMORY/USER.md` RO. **Falta:** re-assinatura `c1` (`pins/resign`) integrada ao salvar `SOUL.md` + Inspetor/Editor separado de `AGENTS.md` de Workspaces ➔ **`v0.9.92`**. |
| **#5 Deep Research Engine** | Capability/Tool base de pesquisa profunda em árvore com síntese e fontes | **CONCLUÍDO c/ GAP DE PUSH** | `research_hub.rs` + Tier 0 BM25 + Tier 1 MinionS + 5 sub-abas entregues (`v0.7.x`), mas execução ainda é *Pull-only* (`claim_queued_mission`) ➔ Disparador ativo **Push 1-clique** em **`v0.9.95`**. |
| **#6 Gateway Cloud Multi-Provedor** | Universalizar subagentes e Cloud Arena além de Nous/OpenRouter | **PARCIAL (16 ativos; plano p/ 35+)** | Fallback Chains e Cloud Arena 2.0 prontos, mas schema ainda usa colunas rígidas `nous_*`/`or_*` e não lê assinaturas `$0` marginais do Hermes (`openai-codex`, `google` AI Ultra, `xai-oauth`, etc.) ➔ **`v0.9.94`**. |
| **#7 / #12 Google Universe & Life Hub** | Workspace, Gemini Notebooks, Tasks/Obsidian, Routes v2, Apps Script, MinionS & 3 Rotas | **QUASE CONCLUÍDO (Wave 1B)** | 109 MCP tools, Pulse 24/7, BMAD Inbox e 3 Rotas Plug-and-Play sem CASA entregues ➔ Falta validação E2E real com conta Google autenticada nas 3 rotas ➔ **`v0.9.92`**. |
| **#8 / #10 Souls Evolutive Harness** | Google Harness², Cordis Microkernel, `c1`–`c8`, Catnap e Tombstones | **CONCLUÍDO (v0.9.4 — ADR-034)** | Núcleo completo operacional (96+ tools, 19 tabelas `STRICT`, Catnap `<1ms`, Cordis LIFO); itens de 2ª ordem (AutoScientists/ELO Bradley-Terry, Logit Probing `<150µs`, RLM Rust) na trilha `v1.1+`. |
| **#9 Versão Universal, Hardware Adaptável & Instalador** | Piso 16 GB RAM, CUDA/Vulkan/CPU, instalador zero-atrito e onboarding | **EM ANDAMENTO (`v0.9.6–v0.9.8` ok)** | `paths`, NTFS, Profiler DXGI/NVML/llama.cpp e Monolith Noir prontos. **Falta:** `souls_engine_setup.iss` (ainda na `v0.9.5` com `Z:\`), Hermes 1-clique e Onboarding "WOW" ➔ **`v0.9.98`–`v1.0.0`**. |
| **#11 Souls Anthropophagy** | Blobs ➔ Essências ➔ Enxame ➔ Tabela 85+ cols ➔ **Deep Analysis ➔ Evolução Contínua** | **FASE 1 PRONTA; FASE 2 AUSENTE** | `v0.9.5` (`ADR-036`) entregou `souls_anthropophagy.db` (77 cols em `solutions` / 95+ na Super-Tabela), SPDX, 4 SAST, Debate e Dossiê 360°. **Falta:** pipeline **"Deep Analysis de Evolução"** (gerar Pacote SDD / Fibra Cordis / Skill candidata para evoluir o harness) ➔ **`v0.9.96`** (+ SAST 174 MB sob demanda em **`v0.9.93`**). |
| **#13 Precision Dark UI & SVG Icons** | Purga de inline styles, OKLCH, ícones SVG, Dual-Mode & 23 superfícies | **CONCLUÍDO (v0.9.1 / v0.9.8)** | Monolith Noir Vivo consolidado; fechar pinos finais `?studio=1` em `UX_AUDIT_MATRIX.md` ➔ **`v0.9.92`**. |
| **#14 Revisões, Hardening & Pré-RC** | VM limpa Windows 11, Soak Test multi-dia e hotfixes de estabilidade | **PLANEJADO** | Alfândega Geral Pré-RC com trilha `v0.9.99+1/+2/...` antes de `v1.0.0-rc` ➔ **`v0.9.99`**. |
| **#15 Hermes SDK, Limpeza & Plugin Unificado `souls-engine`** | Auditar SDK, criar skill `hermes-sdk`, limpar plugins legados/quebrados e unificar pacote | **GAP IDENTIFICADO** | Limpar `solstice/`, bug do `install_hermes_plugins.ps1` (`Z:\` + `desktop-plugins/hermes_memory_souls/`), branding/copy v2 sem jargão, pacote unificado `plugins/souls-engine/` (`desktop/plugin.js`) e certificação `hermes plugins validate/doctor` ➔ **`v0.9.91`**. |
| **#16 Leitor Visual da LLM Wiki** | Navegador humano das notas `wiki/` no Dashboard (complementar ao `memory-wiki`) | **GAP IDENTIFICADO** | Hoje o Souls só provisiona/sincroniza `Documentos\Souls Engine\LLM Wiki`, sem leitor visual; `memory-wiki` lê sessões `state.db` (complementar) ➔ Sub-aba **"Meu Conhecimento (Wiki)"** em **`v0.9.92`**. |
| **#17 Simbiose Profunda via SDK** | `DelegationProvider` no `delegate_task`, Ponte Mobile e `ContextEngine` spike | **GAP IDENTIFICADO** | Plugue direto do ParetoBandit no `delegate_task`, eventos BMAD/Pulse no `hermes-mobile-app-connector` e spike de `ctx.register_context_engine()` ➔ **`v0.9.95`**. |
| **#18 Ecossistema Catálogo Hermes (3.068 Plugins)** | Triângulo *Adotar / Integrar / Antropofagizar* + recomendação BMAD 1-clique | **GAP IDENTIFICADO** | Índice RAM (Windows + Official-first + `Disclosure` + `removed.yaml`), aprovação BMAD 1-clique c/ `plugins_install_scan` e `requires_env` guiado, + feed no Radar de Antropofagia ➔ **`v0.9.96`**. |
| **#19 Motor de Atuação Real na Tela (OS/GUI)** | Evoluir `ui_interact` de `hit_test` read-only para atuação real segura em apps Windows | **MEIA-VERDADE (Visão OK; Mãos 0%)** | `ui_inspect`/`ui_diff`/`ui_snapshot` estão prontos (`v0.9.3`), mas `ui_interact` hoje só faz `hit_test(x, y)`. Auditar `plugins/computer_use/cua` + UIA Patterns + freio BMAD + `Esc` ➔ **`v0.9.97`**. |
| **#20 Dieta de Distribuição, Backup 1-Clique & Assinatura** | Enxugar instalador (`~350 MB` ➔ `<90 MB`), Backup/Restore `.zip` e SmartScreen | **GAP IDENTIFICADO** | `strip="symbols"` + SAST sob demanda (`v0.9.93`), Backup/Restore `.zip` (`v0.9.98`), assinatura digital SignPath/Azure + submissão ao catálogo oficial (`v1.0.0`). |
| **#21 Taxonomia Semântica, Strata Dual-Engine & `Deep` Híbrido** | Substituir `Tier 0..4` por `Pulse → Utility → Live → Deep → Frontier`, suportar multi-shard/PLE, `Strata` headless em `<data_dir>/runtime/strata` e `Deep` no Catnap/Cerca/MoA | **ESPECIFICADO (`ADR-039` — Validado no Silício)** | `Qwen4-35B-A3B` medido a `25,3 tok/s` no `Strata v0.2.32` (`2,73×` sobre `llama.cpp`). Refatoração em 5 fases atômicas ➔ **`v0.9.90`**. |

### 3.1 Decisões Arquiteturais Consolidadas na Auditoria Pré-v0.9.9x (2026-12-15)

Estas seis decisões passam a vigorar como **Docs-as-Guardrails** para toda a trilha `v0.9.91` ➔ `v1.0.0`:

1. **`memory-wiki` vs. LLM Wiki do Souls Engine (Camadas Complementares):** O plugin oficial `memory-wiki` do Hermes é um *retrovisor determinístico* (read-only sobre `state.db`, agrupando sessões por assunto e diários) e **não conflita** com o cofre destilado em `Documentos\Souls Engine\LLM Wiki`. Portanto, pode ser mantido opcionalmente pelo operador, enquanto o Souls Engine entregará seu próprio **Leitor Visual da LLM Wiki** (`v0.9.92`) para quem não utiliza Obsidian.
2. **Empacotamento Unificado `souls-engine` (Unified Agent + Desktop Package):** O Hermes suporta nativamente pacotes unificados em `<home>/plugins/souls-engine/` contendo `plugin.yaml` v2, `__init__.py` (metade Python: `MemoryProvider`, `DelegationProvider`, hooks, `ctx.register_skill`) e `desktop/plugin.js` (reconciliado automaticamente para `desktop-plugins/souls-engine/` via `desktop_plugin_halves.py` com marcador `.hermes-package.json`). Por força da **Regra #3 do catálogo oficial do Hermes (*No self-updating code*)**, o plugin é uma ponte fina e **jamais contém código de auto-atualização próprio** — todo Auto-Update reside exclusivamente no binário nativo `souls_engine.exe` (`v0.9.98`).
3. **Separação Estrita entre `SOUL.md` (Perfil) e `AGENTS.md` (Workspace):** Conforme o `prompt_builder.py` do Hermes Agent, `SOUL.md` é a identidade do perfil carregada de `HERMES_HOME/SOUL.md` e `profiles/<nome>/SOUL.md`, enquanto `AGENTS.md` (`AGENTS.override.md`) é contrato de projeto carregado dinamicamente da raiz Git até o `cwd` (e **nunca** de pastas de perfil). Assim, perfis de vida (`default`, `financas`, `hiperfocos`, `saude`) usam `SOUL.md` + `config.yaml` + `profile.yaml`; a **evolução contínua** opera nas camadas reversíveis `c2`–`c8` (Fibras Cordis em `prefetch()` preservando >95% de *prefix cache*, e Skills via Ralph Loop), sem mutar `c1` automaticamente.
4. **Integração do Catálogo Hermes (3.068 Plugins) em 3 Camadas (*Triângulo de Decisão Estratégica*):**

```mermaid
flowchart TD
    Cat["Catálogo Hermes (3.068 YAMLs c/ repo + SHA-40 + Disclosure)"]
    Cat --> Radar["1. Feed do Radar da Antropofagia ($0.00)"]
    Cat --> Index["2. Índice Vivo no Souls (Windows + Official-first)"]
    Cat --> Prov["3. Descoberta Passiva de Model-Providers"]

    Radar --> Tri{"Triângulo de Decisão (Dossiê 360° + SPDX)"}
    Tri -->|"Conector periférico / SaaS"| Adopt["VIA A: ADOTAR — Não codar em Rust; indicar via BMAD 1-Clique"]
    Tri -->|"Subsistema central / Auth / Mobile"| Bridge["VIA B: INTEGRAR — Ler credenciais e eventos (AI Ultra, Mobile, CUA)"]
    Tri -->|"Núcleo bare-metal / latência / privacidade"| Cannib["VIA C: ANTROPOFAGIZAR — Deep Analysis SPDX -> Pacote SDD / Cordis"]
```

   * **Zero auto-instalação silenciosa:** por segurança Zero-Trust, agentes **nunca** instalam plugins sem consentimento. Propostas geram um cartão humano no BMAD Inbox (exibindo `tier`, `Disclosure`, `known_issues`, `capabilities` e `requires_env`), executam `hermes plugins install --no-enable` + `plugins_install_scan` + formulário guiado de credenciais e só então habilitam o plugin.
5. **Motor de Atuação Real na Tela (`Olhos AXTree O(1) + Mãos Seguras`):** O `ui_interact` atual realiza apenas `hit_test(x, y)`. Na `v0.9.97`, uniremos os olhos baratos do Souls (`ui_inspect` LEAN + `ui_diff` + `ui_snapshot` SoM) a um atuador real — priorizando Windows UIA Patterns (`InvokePattern`/`ValuePattern`/`TogglePattern`, sem roubar o cursor) e integrando/auditando o driver nativo [`plugins/computer_use/cua`](file:///C:/Users/rosas/AppData/Local/hermes/hermes-agent/plugins/computer_use/cua/plugin.yaml) via `ctx.register_computer_use_provider()`, com trava BMAD em ações destrutivas e botão de pânico `Esc`.
6. **Escala de Versionamento Atômico Pré-v1.0 (`v0.9.91` ➔ `v0.9.99` e `+1/+2/...`):** Mantém estrita precedência crescente em SemVer 2.0 (`AGENTS.md §8.6`), dividindo o que restava em 9 entregas atômicas independentes até `v1.0.0-rc` ➔ `v1.0.0 REAL`.

---

## 4. A TRILHA CANÔNICA RUMO À VERSÃO 1.0 REAL

A jornada da versão 0.5.0 até a 1.0.0 é dividida em **Milestones Sequenciais Atômicas**, integrando os estudos de pesquisa aprofundada e a auditoria pré-v1.0:

```
┌──────────────────────────────────────────────────────────────────────────────────┐
│                     JORNADA DE DESENVOLVIMENTO RUMO À v1.0                       │
├───────────────┬──────────────────────────────────┬───────────────────────────────┤
│ v0.5.0        │ Base Bare-Metal & UI Modular     │ [CONCLUÍDO] 11 Crates, ADR-012│
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.6.0        │ Governança Visual & Skills Hub   │ [CONCLUÍDO] Skills + Personas │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.7.0        │ Deep Research Hub (Dashboard)    │ [CONCLUÍDO] Aba UI + MCP Pull │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.7.1        │ Tier 0 Determinístico Zero-LLM   │ [CONCLUÍDO] BM25 + SipHash    │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.7.2        │ Tier 1 Batch MinionS Silício     │ [CONCLUÍDO] MinionS SLM 0MB   │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.7.3        │ Gateway Cloud & Fallback Chains  │ [CONCLUÍDO] Sub-150ms + Quaran│
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.8.0        │ Streaming PDF & Cache Epistêmico │ [CONCLUÍDO] Strict WAL + L3   │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.8.1        │ Gateways Globais & CLIs Agênticas│ [CONCLUÍDO] agy, claude, codex│
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.8.2        │ Google Universe & NotebookLM     │ [CONCLUÍDO] Wiz RPC + Cofre GV1│
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.8.3        │ Visão Cognitiva O(1) & AXTree    │ [CONCLUÍDO] LEAN 71% + 0MB VRAM│
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.0        │ SSOT Modelos, Pulse & Multi-Cloud│ [CONCLUÍDO] Backend + Cockpit │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.1        │ Precision Dark UI & SVG Icons    │ [CONCLUÍDO] SVG+OKLCH+AutoSave│
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.2        │ Google Personal & Life Hub       │ [CONCLUÍDO] BMAD Inbox+LifeHub│
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.2.1      │ Pulso 24/7, AppsScript, MinionS  │ [CONCLUÍDO] 85 Tools+AutoSync │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.2.2      │ Alfândega Hermes + Cloud Arena 2 │ [CONCLUÍDO] ADR-032 + FinOps  │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.3        │ Percepção Multimodal Híbrida     │ [CONCLUÍDO] ADR-033 + 91Tools │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.4        │ Souls Evolutive Harness (Harness)│ [CONCLUÍDO] ADR-034 + 96Tools │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.4+3..+8  │ Hardening, Wiki L3 & Alfândega   │ [CONCLUÍDO] P0/P1 + 99 Tools  │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.5        │ Souls Anthropophagy & Dossiê 360°│ [CONCLUÍDO] ADR-036 + 104Tools│
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.6        │ Fundação Modo Produto            │ [CONCLUÍDO] ADR-038+Paths+NTFS│
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.7 (+1)   │ Silício Universal & Governor     │ [CONCLUÍDO] CUDA/Vulkan/CPU+A10│
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.8 (+1/+2)│ Cara de Produto, Wave 1A & 1B    │ [CONCLUÍDO] Monolith Noir+109T│
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.90       │ Taxonomia + Strata + Deep Híbrido│ ADR-039: Pulse->Frontier+Lease│
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.91       │ Hermes SDK & Plugin `souls-engine`│ Skill + Limpeza + Pacote Único│
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.92       │ Wiki UI, `c1`/AGENTS.md & QA     │ Leitor Wiki + Google Real E2E │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.93       │ Dieta Rust, Deps & Fatiamento UI │ strip + SAST On-Demand + CSS  │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.94       │ Unificação Multi-Gateway (35+)   │ `gateway_offerings` + Catálogo│
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.95       │ Simbiose SDK & Research Push     │ DelegationProvider + Mobile   │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.96       │ Catálogo 3k + Antropofagia Fase 2│ BMAD 1-Clique + Deep Evolution│
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.97       │ Motor de Atuação Real na Tela    │ Windows UIA Patterns + CUA    │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.98       │ Primeiro Contato ("WOW")         │ .exe Universal + Onboard + Bkp│
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v0.9.99 (+n)  │ Alfândega Pré-RC & VM Limpa      │ Hyper-V Win11 + Soak Test     │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v1.0.0-rc     │ Beta Pública & Assinatura        │ Multi-HW + Relatório Anônimo  │
├───────────────┼──────────────────────────────────┼───────────────────────────────┤
│ v1.0.0 REAL   │ Lançamento Oficial               │ SmartScreen + Catálogo Hermes │
└───────────────┴──────────────────────────────────┴───────────────────────────────┘
```

---

### MILESTONE v0.6.0: GOVERNANÇA VISUAL, SKILLS HUB & HERMES PERSONAS — **[100% CONCLUÍDO]**

O objetivo desta etapa é transformar o Dashboard em uma central completa de gestão comportamental dos agentes e subagentes, sem depender de edição manual de arquivos no terminal.

#### 1. Módulo Skills Hub & Agêntico Forge (`templates/tabs/skills_hub.html`) — **[100% CONCLUÍDO]**
* **Catálogo Visual Multi-Ambiente:** Listagem ordenável e interativa das skills ativas/pausadas com detecção dinâmica de programas instalados no host (`.agents/skills/` ou app local, `%LOCALAPPDATA%\hermes\skills/`, Personas isoladas e `~/.gemini/...`).
* **Editor, Auto-Correção Segura & Governança:** Botão `Corrigir Automaticamente` preservando 100% das instruções do corpo (`body_preserved_exact`), explicação clara dos avisos preventivos/SO, `Pausar` (`SKILL.md.disabled`) e `Excluir` com backup no Histórico.
* **Skills Marketplace & Explorer (101k+):** Busca instantânea em RAM com vitrine personalizada (`Sugeridas para o Seu Ambiente`), filtro por Tema e Origem (`Comunidade` / `Oficial` / `GitHub Live`) e Área de Revisão antes de instalar.
* **Estúdio de Criação & Adaptação (Forge):** Assistente em linguagem natural com motor instantâneo gratuito, modelo local ou nuvem, Myers Diff visual e publicação seletiva multi-ambiente.

#### 2. Hermes Personas & Governance Inspector (`templates/tabs/personas_hub.html`) — **[100% CONCLUÍDO]**
* **Galeria Portátil de Assistentes Hermes:** Descoberta automática da Persona Principal (`default`) e perfis isolados (`%LOCALAPPDATA%\hermes\profiles/*`), com avatares reais (`assets/avatar.png`), status de conexão MCP e resumo de coerência.
* **Guardião de Privacidade & Coerência em 1 Clique:** Diagnóstico cruzando `SOUL.md` vs `config.yaml` vs `profile.yaml` (bloqueio de modelos `:free` em Personas de dados sensíveis, ativação de `mcp_servers.souls_engine` em `:9123/mcp` e higiene textual) com prévia `dry_run` em **Myers Diff** e backup automático antes de gravar.
* **Bancada Dupla (`Painel Rápido` + `SOUL.md`) & Soberania de Memória:** Edição visual sem tocar em YAML bruto via cirurgia hierárquica de blocos (`AGENTS.md` §8.1), checagem de contratos ancorados (`AGENTS.md` / `wiki/` do cofre Obsidian), visualização protegida Read-Only de `MEMORY.md`/`USER.md` (`AGENTS.md` §4) e zero exposição de `.env`/`auth.json`.
* **Estúdio Criar & Clonar + Ciclo de Vida Completo:** Criação guiada ou clonagem de novas Personas prontas para conversar no Hermes (com escolha de Skills iniciais), arquivamento/reativação segura e comparador lado a lado entre Personas com rollback em 1 clique.

---

### MILESTONE v0.7.x: COGNIÇÃO PROFUNDA, DEEP RESEARCH & GATEWAY UNIVERSAL

> **Documento de Referência Arquitetural SSOT:**  
> 📄 [Deep Research para o Ecossistema Hermes Agent e Souls Engine.md](file:///Z:/souls_engine/docs/reference/Deep%20Research%20para%20o%20Ecossistema%20Hermes%20Agent%20e%20Souls%20Engine.md)

Expansão das capacidades analíticas fundamentais combinando cérebro em nuvem, operários locais (SLMs), orquestração via Hermes Agent e eliminação de aprisionamento em provedores proprietários. Para assegurar a **Regra da Crate Única** e commits atômicos de alta previsibilidade, a milestone é dividida em 4 releases canônicas:

```
┌────────────────────────────────────────────────────────────────────────────────────────┐
│                   DECOMPOSIÇÃO CANÔNICA DA MILESTONE v0.7.x                            │
├───────────────┬──────────────────────┬────────────────────────┬────────────────────────┤
│ Versão        │ Escopo de Domínio    │ Crate Única Alvo       │ Entrega Principal      │
├───────────────┼──────────────────────┼────────────────────────┼────────────────────────┤
│ v0.7.0 (HOJE) │ Research ControlHub  │ souls_server           │ Aba UI + MCP + FS SSOT │
├───────────────┼──────────────────────┼────────────────────────┼────────────────────────┤
│ v0.7.1        │ Tier 0 Deterministic │ souls_core             │ BM25 + HTML->MD + SipH │
├───────────────┼──────────────────────┼────────────────────────┼────────────────────────┤
│ v0.7.2        │ Tier 1 Batch MinionS │ souls_inference_runtime│ MinionS SLM + 0MB VRAM │
├───────────────┼──────────────────────┼────────────────────────┼────────────────────────┤
│ v0.7.3        │ Multi-Cloud Gateway  │ souls_llm_cloud_arena &│ DeepSeek/Groq/Bedrock +│
│               │ & Fallback Chain     │ souls_model_router     │ Sub-aba Provedores     │
└───────────────┴──────────────────────┴────────────────────────┴────────────────────────┘
```

#### 1. Versão v0.7.0: Research Hub & Plano de Controle Operacional (`souls_server`) — **[100% CONCLUÍDO]**
* **Aba de Topo `🔬 Pesquisa Profunda`:** Painel de controle no Dashboard SPA modular (ADR-012) dividido em 5 sub-abas:
  - `🚀 Nova Missão`: Scoping interativo com planejador determinístico (STORM), estimativa FinOps antecipada e contrato mestre (`00_research_brief.json`).
  - `📡 Missões Ativas`: Observabilidade em tempo real via SSE (`/api/v1/research/stream`), medidor de turnos (com teto Beast Mode aos 72 turnos) e controle de *steering* em voo (pausar, injetar diretrizes, forçar síntese, cancelar).
  - `📚 Biblioteca`: Acervo de relatórios com leitor epistêmico (chips `[VERIFIED]`, `[SOURCED]`, `[REASONED]`, `[ESTIMATED]`), visualizador de fontes por tier, versões vivas (*deltas* incrementais v2+), ramificação de tópicos em missões filhas autônomas, comparador nativo Myers Diff, exportação de `.md` e promoção soberana para o Cofre Obsidian (`staging/research/` com higienização de PII via Privacy Shield em memória) e Hipocampo L2.
  - `🧪 Qualidade & Reputação`: Scorecard epistêmico consolidado com métrica $E^3$ (Epistemic Efficiency & Evidence), livro-razão dinâmico de reputação de domínios (*allow/block/boost*) com auto-rebaixamento de alucinações recorrentes, formulário de feedback por afirmação e assistente de auto-patch de regras para a skill `deepsoul-research`.
  - `🩺 Motor & Prontidão`: Verificador Doctor de pré-requisitos, formulário de parâmetros globais FinOps (`max_budget_usd`, esforço padrão, timeout de lease) e provisionamento 1-clique com prévia *dry-run* dos perfis (`fast-scout`, `verifier-readonly`) e da skill canônica no Hermes Agent.
* **Persistência Bare-Metal como SSOT no ReFS:** Estado contido em `Z:\souls_engine\.souls_data\research/{run_id}/` (zero DDL neste ciclo), com índice em RAM ultraveloz (`ResearchIndex`) e varredura de leases expirados.
* **Ferramentas MCP de Pull para o Hermes:** Exposição das ferramentas canônicas do namespace `research.*` (`research_claim`, `research_event`, `research_steering`, `research_complete`) expandindo o catálogo oficial para **59 ferramentas canônicas** (53/53 testes unitários e de integração Axum PASS).

#### 2. Versão v0.7.1: Tier 0 Determinístico Zero-LLM (`souls_core::research`) — **[100% CONCLUÍDO]**
* **Conversão HTML para Markdown Zero-Allocation (`html_cleaner.rs`):** Motor de parsing streaming de alta performance em Rust, limpando tags irrelevantes (`<script>`, `<style>`, `<nav>`, `<footer>`, `<header>`, `<iframe>`, etc.) e ruídos de navegação diretamente na memória, com decodificação de entidades HTML e integridade UTF-8 sem mojibake.
* **Segmentação Deslizante (`chunker.rs`):** Divisão de documentos longos em blocos de ~500 a 600 palavras com overlap de ~80 palavras para preservar contexto semântico entre passagens, acompanhado de offsets de caracteres e hash de integridade de 64 bits.
* **Deduplicação Canônica SipHash 2-4 (`dedup.rs`):** Normalização agressiva de URLs (purga de tracking `utm_*`, `fbclid`, âncoras e esquemas) e cálculo de impressões digitais invariantes de conteúdo (`ResearchDedupRegistry`).
* **Ranqueador Lexical Bare-Metal BM25 (`bm25.rs`):** Algoritmo Okapi BM25 rápido na CPU ($k_1 = 1.2$, $b = 0.75$) com tokenização sem stop-words em inglês/português, ranqueando passagens diretamente contra o *Briefing* da missão com 0 custo de tokens.
* **Esteira Determinística Integrada (`process_raw_html_passage`):** Pipeline único conectando limpeza, deduplicação, segmentação e ranking com taxas de compressão de 60% a 90% (47/47 testes unitários PASS).

#### 3. Versão v0.7.2: Tier 1 Operário Local & Protocolo MinionS (`souls_inference_runtime`) — **[100% CONCLUÍDO]**
* **Execução Paralela MinionS em Lote (`src/minions.rs`):** Decomposição de pesquisas e documentos brutos em tarefas atômicas de passo único especializadas (`ExtractClaims`, `VerifyCitation`, `ExtractStatistics`, `DetectContradiction`, `SynthesizeSection`) executadas localmente via `Tier1GenerativeEngine`.
* **Esquema Tipado `StructuredLocalOutput` & Auto-Cura JSON:** Extração determinística de afirmações epistêmicas (`EpistemicClaimOutput`), pontos de dados estatísticos (`StatisticDataPoint`) e sínteses parciais tipadas em Rust com autocorreção resiliente via `heal_json_response`.
* **Conformidade FinOps WDDM & Zero Spillover PCIe:** Orquestrador com seleção de dispositivo em tempo real (`MinionBatchOrchestrator`) monitorando o `HardwareWatchdog`: caso a VRAM ultrapasse $4.800$ MB ou a GPU atinja $\ge 78^\circ\text{C}$, a inferência sofre desvio transparente para CPU com instruções AVX2 (`gpu_layers = 0`), garantindo 0 MB de VRAM adicional e zero estrangulamento PCIe no host (52/52 testes unitários e de integração PASS).

#### 4. Versão v0.7.3: Universal Cloud Dispatch Gateway & Fallback Chains (`souls_llm_cloud_arena` & `souls_model_router` & `souls_server`) — **[100% CONCLUÍDO]**
* **Expansão Multi-Provedor Nativa & Prompt Cache Engine:** Suporte com cálculo de cache hits para DeepSeek API (v3/r1 com 74% de desconto em prompt cache), Groq (LPU a 0.35x de latência), Cerebras (WSE a 0.30x de latência • 420+ TPS), Together AI, Bedrock (Claude 3.5 Sonnet / Nova) e Azure OpenAI (GPT-4o).
* **Fallback Chain Inteligente por Perfil em Sub-150ms:** Roteamento de contingência em sub-150ms (`resolve_fallback_chain`) sob erros HTTP 429 (rate-limit), 500/503 (serviço indisponível) ou timeouts para o próximo modelo na Fronteira de Pareto.
* **Circuit Breaker & Cooldown Manager:** Quarentena automática (60s para 429, 30s para 500/503, 15s para timeout) evitando que subagentes disparem contra provedores em saturação, com auto-recuperação por sucesso verificado ou reset manual via API/UI.
* **Sub-Aba `🛡️ Provedores & Fallback` no Dashboard:** Monitoramento visual de circuit breaker em tempo real, cartões informativos de provedores cloud, tabela de quarentenas ativas com botão 1-clique de liberação e simulador interativo de resolução de cadeia com SLA <150ms (56/56 testes unitários e de integração PASS).

#### 5. Fechamento de Alfândega, Hardening & Instalação Oficial — **[100% CONCLUÍDO]**
* **Auditoria Abrangente do Workspace (193/193 Testes PASS):** Validação estrita de contratos de dados em todas as 9 crates canônicas (`souls_core`, `souls_ast`, `souls_memory`, `souls_inference_runtime`, `souls_llm_inventory`, `souls_llm_local_arena`, `souls_model_router`, `souls_llm_cloud_arena`, `souls_server`). Zero regressões, zero warnings e integridade das 6 Linhas Vermelhas.
* **Hardening de Concorrência Axum (RNG Thread-Safety):** Isolamento do `ThreadRng` do Bandit em `std::thread::spawn` com canal oneshot, garantindo conformidade estrita com o trait `Send` dos handlers do Axum.
* **Enriquecimento MCP & Endpoints REST:**
  - MCP `route_subtask`: inclusão da chave `fallback_chain` e suporte aos campos `cached_tokens` e `max_budget_usd`.
  - Novos endpoints: `GET /api/v1/router/providers`, `GET/POST /api/v1/router/quarantines`, `POST /api/v1/router/fallback/chain` e `POST /api/v1/research/tier0/process`.
  - Dashboard UI/UX: subaba *🛡️ Provedores & Fallback* com badge dinâmica de quarentenas e simulador em tempo real.
* **Compilação Release & Setup Simbiótico:**
  - Binário compilado com MSVC e LTO em 12m 46s (`114.4 MB`).
  - Instalação oficial via `tools/install_souls.ps1` com identidade dupla (`souls_server.exe` e `souls_engine.exe`) em `%LOCALAPPDATA%\SoulsEngine\`.
  - Smoke test ao vivo atestando resolução de fallback em `4.08 ms` e compressão determinística Tier 0 de `55.7%`.

#### 6. Melhorias Mapeadas da Trilha Cognitiva (Backlog Ativo & Matriz de Fases)
Com a entrega da infraestrutura básica do ciclo v0.7.x, as seguintes extensões estratégicas ficam formalmente mapeadas e distribuídas por prudência técnica e impacto imediato:

| Melhoria Mapeada | Fase Canônica | Tipo de Esforço | Justificativa Arquitetural |
|---|:---:|:---:|---|
| **Ingestão Bare-Metal de PDFs (Tier 0)** | **Início da v0.8.0** | Engenharia Direta | Sem incerteza teórica; acelera a ingestão de fontes no Google Drive e curadoria local. |
| **Cache Epistêmico de Passagens (L2/L3)** | **Início da v0.8.0** | Engenharia Direta | LanceDB/LadybugDB já operacionais; evita re-scraping web redundante entre pesquisas. |
| **Quarentena Dinâmica via Headers HTTP** | **Início da v0.8.0** | Refinamento Cirúrgico | Leitura de `retry-after` no Axum/Reqwest substituindo janela fixa de 60s por SLA real. |
| **Streaming SIMD de JSON & Buffer Pool mmap** | **v0.8.0+ / v0.9.0** | Otimização de Performance | Crucial sob alto volume de chamadas MinionS gerado pela automação tátil da v0.8.0. |
| **Pipeline STORM Multi-Agente em DAG** | **Milestone v0.9.0** | Arquitetura de Enxame | Requer o microkernel Cordis e a orquestração de enxame de auto-evolução da v0.9.0. |
| **Telemetria Fechada & Hedging Preemptivo** | **Milestone v0.9.0** | Calibração Estatística | Exige histórico e massa de dados de uso real no Hermes para evitar custos duplicados. |

1. **Evoluções do Deep Research Hub (Trilha Cognitiva & Ingestão):**
   - **Ingestão Bare-Metal de Documentos Ricos (PDF / EPUB / DOCX):** Implementação de parser determinístico no Tier 0 (`souls_core::research::pdf_extractor`) para extração direta de texto estruturado de PDFs locais sem gastar tokens com LLM nem invocar ferramentas externas.
   - **Cache Epistêmico de Passagens no LadybugDB / LanceDB:** Persistência automática de passagens ranqueadas por BM25 no grafo L2/L3 com deduplicação semântica, permitindo que novas pesquisas sobre o mesmo domínio recuperem contextos instantaneamente sem nova raspagem web.
   - **Pipeline STORM Multi-Agente com Debate Concorrente:** Orquestração de subagentes com personas divergentes que debatem hipóteses em grafo DAG antes da consolidação do relatório mestre.

2. **Evoluções do Tier 1 MinionS & Silício Local:**
   - **Streaming Sintático com Validação Incremental (SIMD JSON Parser):** Validação estrutural token-a-token em tempo real de `StructuredLocalOutput`, permitindo abortar prematuramente gerações fora de conformidade antes de consumir a janela máxima de tokens.
   - **Buffer Pool Mapeado (`memmap2`) para Extração em Lote:** Compartilhamento de buffers de tensores mapeados entre tarefas atômicas consecutivas de MinionS, eliminando o overhead de repetidas syscalls Win32 de alocação de memória.

3. **Evoluções do Universal Cloud Dispatch Gateway:**
   - **Telemetria em Malha Fechada (Closed-Loop Feedback):** Captura contínua de latências reais (TTFT / TPS) e taxas de erro reais observadas pelo Hermes Agent, retroalimentando as priors bayesianas do `ParetoBandit` via endpoint REST dedicado.
   - **Hedging Preemptivo (Latency Tail Mitigation):** Disparo assíncrono em background do segundo modelo da cadeia de fallback caso o nó primário não emita o primeiro token (TTFT) dentro de uma janela crítica (ex: 1.200 ms), mitigando picos de latência em tarefas urgentes.
   - **Quarentena Adaptativa com Base em Headers de Rate Limit:** Parsing dinâmico dos headers HTTP `x-ratelimit-reset` e `retry-after` recebidos durante respostas HTTP 429 para programar a janela exata de liberação do Circuit Breaker, substituindo o temporizador fixo de 60 segundos.

---

### MILESTONE v0.8.0: CONECTIVIDADE GOOGLE UNIVERSE, VISÃO COGNITIVA O(1) & CURADORIA CONTÍNUA

> **Documentos de Referência Arquiteturais SSOT:**  
> 📄 [Arquitetura Universal Google e Hermes.md](file:///Z:/souls_engine/docs/reference/Arquitetura%20Universal%20Google%20e%20Hermes.md)  
> 📄 [Arquitetura Agente Rust Bare-Metal (Navegação e Parsing O(1)).md](file:///Z:/souls_engine/docs/reference/%5BUPDATE%5D%20%5BDEPENDENCIES%5D%20Arquitetura%20Agente%20Rust%20Bare-Metal%20(Navega%C3%A7%C3%A3o%20e%20Parsing%20O(1)).md)  
> 📄 [Ideação Curadoria de Contexto Souls MC.md](file:///Z:/souls_engine/docs/reference/%5BRefinamento%5D%20Ideação%20Curadoria%20de%20Contexto%20Souls%20MC.md)  

Abertura do ecossistema para a vida pessoal e profissional do operador através da fusão simbiótica com as superfícies do ecossistema Google, automação tátil de interface e curadoria da base de conhecimento.

#### 1. Google Universe MCP Bridge (`souls_core::google_bridge`)
* **Estratégia de Dupla Camada Workspace:**
  - Multi-conta nativo (`manage_accounts`) suportando simultaneamente contas pessoais `@gmail.com` e corporativas Workspace.
  - Composição via Scratchpad (`manage_scratchpad` com live-sync endereçável por linhas para Docs e Sheets) e operações em lote (`bulk_operations`) para triagem de Gmail e Contatos.
* **Engenharia Reversa Wiz para NotebookLM (22 RPCs Canônicos):**
  - Conexão direta contra `notebook.cloud.google.com/_/.../batchexecute` utilizando cookies `__Secure-1PSID`, `__Secure-1PSIDTS` e `SAPISIDHASH` com extração do token CSRF `SNlM0e`.
  - Operações completas de notebooks: ingestão de fontes (`izAoDd`), verificação de frescura (`yR9Yof`), sincronização forçada com o Google Drive (`FLmJqe`), subagentes nativos de Fast/Deep Research (`Ljjv0c` e `QA9ei`), geração de Audio Overviews/Podcasts (`R7cb6c`) e criação de Mapas Mentais conceituais (`yyryJe`).
* **Gemini Web, Gems & Deep Research via `StreamGenerate`:**
  - Emulação do payload posicional de 69 elementos e cabeçalho JSPB (`x-goog-ext-525001261-jspb`) permitindo que subagentes invoquem Gems personalizadas e o agente de Deep Research do Gemini sem custo de tokens de API.
* **Orquestração de Frotas de Nuvem com Google Jules:**
  - Integração via `@google/jules-sdk` e `SamyRai/Juleson` com suporte a **Sessões Repoless** (máquinas virtuais efémeras na cloud da Google com Rust/Node/Python como ambiente serverless sem consumir recursos do host local) e despacho paralelo de frotas de até 60 sessões para PR reviews e refatorações concorrentes.
* **Google Apps Script Serverless (`@google/clasp`):**
  - Automação via Apps Script Execution API para sintetizar, instalar e invocar triggers orientados a eventos (ao receber email, submeter formulário ou alterar célula de planilha).
* **Automação Furtiva em Rust via `chaser-oxide`:**
  - Cliente CDP em Rust puro (fork especializado de `chromiumoxide`) consumindo apenas **50 a 100 MB de RAM** (contra 500+ MB do Playwright/Node.js), com evasão nativa ao Google SearchGuard, scripts de isolamento injetados antes da primeira navegação e renovação em background do cookie `__Secure-1PSIDTS`.

#### 2. Visão Cognitiva $\mathcal{O}(1)$ & Automação de Interface via AXTree e Formato LEAN (ADR-029)
* **Banimento Definitivo de VLMs e Screenshots Analógicos (0 MB VRAM):**
  - O processamento de imagens e o envio contínuo de capturas de tela (2K/4K) para VLMs (LLaVA, UI-TARS) foi permanentemente expurgado. Alocaria tensores massivos devorando de 1.5 GB a 2.5 GB de VRAM por passagem, violando o teto de 5.294 MB e provocando spillover catastrófico pelo barramento PCIe na RTX 2060m. A percepção do Souls Engine é 100% matemática, semântica e orientada à CPU Host.
* **Extração Nativa da Árvore de Acessibilidade (AXTree):**
  - Em vez de rasterizar pixels, o sistema extrai diretamente a árvore de acessibilidade do sistema operacional (Windows UI Automation API via `windows-sys`) e do navegador (via Chrome DevTools Protocol — `Accessibility.getFullAXTree` na crate Rust `chaser-oxide`).
  - Filtro de ruído extremo: descarta 95% da decoração visual HTML/CSS, capturando estritamente nós com papéis operacionais (`roles`, rótulos acessíveis, botões, campos de texto, menus, estados e caixas delimitadoras/`bounding_boxes`).
* **Mapeamento Geométrico e Controle Vetorial do Mouse:**
  - Ponto de clique determinístico e vetorial calculado na CPU Host pela média geométrica das coordenadas dos pontos diagonais opostos (`DOM.getBoxModel` no CDP ou `RECT` no Win32):
    $$\begin{bmatrix} x_{\text{clique}} \\ y_{\text{clique}} \end{bmatrix} = \begin{bmatrix} \frac{x_0 + x_2}{2} \\ \frac{y_0 + y_2}{2} \end{bmatrix}$$
  - Injeção direta de eventos HID nativos do kernel (`SendInput` via Win32 API e `Input.dispatchMouseEvent` via CDP), proporcionando precisão cirúrgica de clique com latência sub-milissegundo sem qualquer inferência visual de rede neural.
* **Convocação por Apontamento e Spotlight Contextual (`Alt+Space`):**
  - Mapeamento passivo contínuo das coordenadas $(X,Y)$ do mouse e do estado de ociosidade do usuário (`GetLastInputInfo`).
  - Ao convocar o assistente por atalho global (`Alt+Space`) ou pausar o mouse sobre um elemento de interface, o daemon em Rust consulta a coordenada exata contra o Grafo de Acessibilidade ativo na RAM Host e extrai apenas o nó sob o cursor (com seus nós pai/filho imediatos), criando um pacote de contexto cirúrgico e instantâneo.
* **Serialização no Formato LEAN (LLM-Efficient Adaptive Notation):**
  - Abandono de JSON/TOON bruto: a AXTree é serializada pelo parser zero-copy em Rust no formato **LEAN**, aplanando hierarquias profundas via Notação de Ponto (`Dot-Notation`) e compactando estados booleanos (`focused`, `editable`, `ignored`) em literais de caractere único (`T`, `F`, `_`).
  - Redução de **71% no consumo de tokens** em relação ao HTML/JSON tradicional, condensando a estrutura de telas completas em menos de 500 tokens no KV-cache do modelo.

#### 3. Ativação Plena da Esteira de Curadoria Obsidian DB ("The 30-Minute Drip")
* **Orquestração Autônoma em Segundo Plano:** Execução do script `curate_obsidian.ps1` via cron a cada 30 minutos, destilando 2 a 3 notas de `raw/` para `wiki/` com frontmatter YAML e links bidirecionais `[[...]]`.
* **Blindagem `obsidian-privacy-shield`:** Higienização de documentos sensíveis (médicos e financeiros) no silício local antes de qualquer síntese em contexto longo.
* **Monitoramento no Dashboard:** Exibição do backlog restante (dos 498 arquivos) e log de auditoria em tempo real na sub-aba de conhecimento.

---

### MILESTONE v0.9.1: PRECISION DARK DESIGN SYSTEM, ÍCONES VETORIAIS SVG & PURGA DE DÍVIDA DE FRONTEND — [100% CONCLUÍDO — 76/76 TESTES PASS]

A consolidação estética e ergonômica definitiva da interface do usuário (Single Page Application headless servida na porta `:9123`), elevando o acabamento visual do Dashboard para o nível de produtos como Linear, Raycast e Vercel, e liquidando 100% da dívida técnica residual de front-end do `implementation_plan.md`:

```
┌────────────────────────────────────────────────────────────────────────────────────────┐
│                   DECOMPOSIÇÃO CANÔNICA DA MILESTONE v0.9.1 [CONCLUÍDO]                │
├───────────────┬──────────────────────┬────────────────────────┬────────────────────────┤
│ Sub-Fase      │ Escopo de Domínio    │ Componentes Alvo       │ Entrega Principal      │
├───────────────┼──────────────────────┼────────────────────────┼────────────────────────┤
│ v0.9.1-A      │ Navegação & Cmd+K    │ topbar/sidebar/modals  │ 6 Pilares + Ctrl+K     │
├───────────────┼──────────────────────┼────────────────────────┼────────────────────────┤
│ v0.9.1-B      │ Ícones Vetoriais SVG │ icons.svg & scripts/   │ 80 Símbolos Duot+uiIcon│
├───────────────┼──────────────────────┼────────────────────────┼────────────────────────┤
│ v0.9.1-C      │ Limpeza de Hardware  │ templates/ & scripts/  │ 0 RTX/i9/Paths fixos   │
├───────────────┼──────────────────────┼────────────────────────┼────────────────────────┤
│ v0.9.1-D      │ Gavetas de Lab (6)   │ tabs/ & settings/      │ Simuladores em Details │
├───────────────┼──────────────────────┼────────────────────────┼────────────────────────┤
│ v0.9.1-E      │ OKLCH & Inline Purge │ styles.css & templates │ Purga 3k styles -> CSS │
├───────────────┼──────────────────────┼────────────────────────┼────────────────────────┤
│ v0.9.1-F      │ CLS=0, AutoSave & QA │ css/dashboard.js/tests │ Debounce 400ms + 76 ok │
└───────────────┴──────────────────────┴────────────────────────┴────────────────────────┘
```

#### 1. Purga Massiva de 3.070 Atributos `style="..."` Inline (`styles.css` Canônico)
* **Eliminação de CSS Inline:** Mapeamento e substituição integral dos 3.070 atributos `style="..."` espalhados pelas 8 abas e 9 sub-abas de Settings por classes de utilidade e componentes canônicos definidos no `styles.css`.
* **Design Tokens do Precision Dark UI:**
  - Paleta base de alto contraste `oklch`: fundo profundo OLED (`#0a0d14` / `oklch 0.12 0.01 250`), cards neutros com elevação sutil (`#101520` / bordas `rgba(255,255,255,0.07)`), acentos em ciano elétrico (`#00f0ff`), verde esmeralda (`#10b981`), roxo orquídea (`#a855f7`) e âmbar preventivo (`#f59e0b`).
  - Escala rigorosa de espaçamento em base 4px/8px (`gap-1` a `gap-6`, `p-2` a `p-6`).
  - Tipografia unificada em 5 níveis estritos com anti-aliasing subpixel forçado (`Inter` / `JetBrains Mono`).

#### 2. Sistema Canônico de Ícones Vetoriais SVG (Fim dos Emojis de Sistema)
* **Substituição de Emojis Crus:** Eliminação definitiva de emojis do Windows (`🧠`, `🌱`, `📌`, `⚙️`, `📈`, `💰`, `⚡`, `🔬`, `🎭`, `🧩`, `🧪`, `🎮`, `🌡️`, `🔒`, `🔄`) que renderizam de forma discrepante, cortada ou infantil entre navegadores e sistemas operacionais.
* **Sprite Vetorial SVG / Componente Iconográfico:** Biblioteca de ícones SVG monocromáticos e duotone de 16px, 20px e 24px com traço fino (stroke 1.5px/1.75px), integrados ao compilador de templates em Rust via `include_str!("assets/icons.svg")`.

#### 3. Expurgo Definitivo dos 30+ Hardcodings de Hardware e Caminhos Pessoais no Front-end
* **Agnosticismo Total na Apresentação Visual:**
  - Varredura e erradicação de todas as menções estáticas a `"RTX 2060m"`, `"Intel Core i9-9980HK"`, `"5.294 MB"` e `"Dev Drive Z:\"` nos textos descritivos de `local_models.html`, `overview.html`, `subtab_finops.html`, `subtab_router.html` e `dashboard.js`.
  - Toda menção a hardware deve ser vinculada reativamente aos dados reais retornados por `/api/v1/telemetry` e `/api/v1/system/pulse` (exibindo dinamicamente o modelo exato da GPU ou CPU instalada na máquina do usuário, seja uma RTX 4070, Apple Silicon ou CPU host sem dGPU).
  - Remoção de caminhos absolutos pessoais de teste (`%USERPROFILE%\...`), substituídos pela interpolação de diretórios providos dinamicamente pela API de telemetria.

#### 4. Gavetas de Laboratório para os 6 Simuladores Técnicos (`<details class="lab-drawer">`)
* **Isolamento de Jargão Técnico:**
  - Os 6 simuladores de baixo nível:
    1. *Simulador de Carga & Barreira NVML* (`subtab_finops.html`)
    2. *Simulador de Recall Híbrido RRF & Grafo LadybugDB* (`subtab_memory.html`)
    3. *Simulador de Confinamento & Proteção Sandbox* (`subtab_sandbox.html`)
    4. *Simulador de Entropia & Deliberação Socrática* (`subtab_reasoning.html`)
    5. *Simulador de Despacho Pareto em Tempo Real* (`subtab_router.html`)
    6. *Simulador de Contingência & Resolução de Cadeia* (`local_models.html`)
  - Serão recolhidos para dentro do componente de gaveta colapsável `<details class="lab-drawer">` com cabeçalho discreto `🧪 Diagnóstico & Laboratório Avançado` (fechado por padrão).
* **Foco Centrado no Humano:** As telas de primeiro nível ficam 100% limpas para o fluxo de valor do usuário comum (acompanhar evolução pessoal, gerenciar assistentes, disparar pesquisas e conectar ferramentas), sem poluição de testes de estresse físicos ou matemáticos.

#### 5. Ergonomia, A2UI e Zero Layout Shift (CLS = 0)
* **Renderização Sem Saltos Visuais:** Dimensionamento explícito de containers (reservando espaço vertical para cards dinâmicos) para garantir Cumulative Layout Shift nulo durante a conexão SSE de telemetria e o carregamento assíncrono dos modelos.
* **Micro-Interações Táteis de Configuração:**
  - Sincronização em duas vias entre os sliders/toggles das sub-abas de Settings e o arquivo `souls_config.toml`.
  - Salva em background com micro-animação de confirmação visual ("Salvo instantaneamente"), eliminando qualquer lag perceptível ou sensação de controle placebo.

---

### MILESTONE v0.9.2: GOOGLE PERSONAL & LIFE HUB (WORKSPACE, NOTEBOOKLM UI & BMAD AGENT INBOX) — **[100% CONCLUÍDO]**

> **Documentos de Referência Arquiteturais SSOT:**  
> 📄 [ADR-030: Google Personal & Life Hub, Governança BMAD Agent Inbox e Arquitetura Híbrida Segura](file:///Z:/souls_engine/docs/decisions/adrs/ADR-030-Google-Personal-Life-Hub-BMAD-Inbox-e-Hibrido-Seguro.md)  
> 📄 [Skill Canônica: `google-life-hub`](file:///Z:/souls_engine/.agents/skills/google-life-hub/SKILL.md)  
> 📄 `crates/souls_server/src/routes/google.rs`, `crates/souls_server/src/routes/inbox.rs` e `crates/souls_core/src/google_bridge/`

A consagração do Souls Engine como o **cérebro de produtividade e vida pessoal do usuário**, rompendo definitivamente a "miopia de infraestrutura" e entregando valor real e direto na rotina diária (emails, agenda, finanças, documentos, deslocamento, mídias e cadernos NotebookLM) sob governança criptográfica e zero mutações silenciosas.

```mermaid
flowchart TD
    subgraph DashboardSPA ["Dashboard SPA (:9123 — 6 Pilares + Badge Global Inbox)"]
        UI_Notebooks["Sub-aba Gemini Notebooks (Galeria, Sync Drive & Player HTTP Range)"]
        UI_Workspace["Sub-aba Google Life Hub (Briefing, Gmail, Agenda, Scratchpad & Finanças)"]
        UI_Inbox["Sub-aba Agent Inbox (Myers Diff + Gravity Lock HITL)"]
    end

    subgraph SoulsGoogleEngine ["souls_protocol + souls_core + souls_server (Híbrido Seguro)"]
        Vault["Cofre Multi-Conta GV2 & OAuth2 PKCE (S256)"]
        BmadSec["Taint Guard (30m) + Untrusted Framing + Redação PII"]
        WizClient["Wiz RPC Client (22+ RPCs + nlm CLI Bridge)"]
        WorkClient["Workspace REST, Tasks/Obsidian, People, Routes v2 & YouTube"]
        GemsClient["Gems Catalog + Gemini API Oficial (Bloqueio StreamGenerate Primário)"]
    end

    subgraph GoogleServices ["Superfícies Pessoais do Google & Cofre Local"]
        G_NLM["Gemini Notebooks (Podcasts / Mapas / RAG)"]
        G_Work["Docs Scratchpad / Sheets / Slides / Drive"]
        G_Life["Gmail / Calendar / Tasks + Obsidian / Contacts / Routes v2 / YouTube"]
        G_Gems["Custom Gems (Gemini API Oficial / Sandbox Opt-In)"]
    end

    UI_Notebooks --> WizClient
    UI_Workspace --> WorkClient
    UI_Workspace --> GemsClient
    UI_Inbox --> BmadSec
    Vault --> WizClient
    Vault --> WorkClient
    BmadSec --> WorkClient
    WizClient --> G_NLM
    GemsClient --> G_Gems
    WorkClient --> G_Work
    WorkClient --> G_Life
```

#### 1. Google Workspace Sovereign Hub (Gestão Diária de Vida & Trabalho) — **[CONCLUÍDO]**
* **Gmail com Triagem Cognitiva (`google_gmail`):**
  - Triagem determinística (`triage`), leitura encapsulada em delimitação anti-injection `<<<SOULS_UNTRUSTED_DATA:...>>>`, geração de rascunhos (`draft`), rótulos em lote (`bulk`) e envio (`send`) obrigatoriamente auditados via **BMAD Agent Inbox**.
* **Google Calendar Proativo (`google_calendar`):**
  - Inspeção contínua da agenda pessoal, identificação de **Deep Focus Slots** (`focus_slots`) e criação segura com `send_updates: "none"` por padrão (`Tier1SafeReversible` em sessão limpa).
* **Google Docs, Sheets & Slides Operáveis (`google_docs_scratchpad`, `google_sheets`, `google_slides`):**
  - **Sheets:** Extração e análise financeira determinística (`analyze`: totais por coluna, categorias, anomalias `> 2x` média e projeção 30 dias) e escrita via BMAD Inbox.
  - **Docs:** Composição cirúrgica via scratchpad incremental por linhas (`load`, `insert`, `replace`, `delete`, `render`) antes de propor `push` com **Myers Diff** no BMAD Agent Inbox.
  - **Slides:** Planejamento estruturado de 5 a 15 slides (`plan`) com *speaker notes* e criação assistida (`create`).

#### 2. Sub-Aba Visual `Gemini Notebooks` no Dashboard SPA — **[CONCLUÍDO]**
* **Galeria & Explorador de Fontes (`templates/tabs/gemini_notebooks.html`):** Listagem de cadernos, inspeção de fontes, verificação de frescura (`yR9Yof`) e sincronização com o Google Drive (`FLmJqe`) além do mapeamento completo dos **22+ RPCs Wiz** em `wiz_rpc.rs` e ponte `nlm` CLI (`NlmCliBridge`).
* **Estúdio de Criação & Player de Áudio HTTP Range:** Disparo de **Audio Overviews**, consultas RAG (`orqRsd`) e Mapas Mentais (`yyryJe`), com streaming de áudio local via endpoint `/api/v1/google/notebooks/:id/audio/:artifact_id`.

#### 3. Superfícies de Rotina Pessoal (Tasks + Obsidian, Contacts, Routes v2 & YouTube) — **[CONCLUÍDO]**
* **Google Tasks + Obsidian Quick Capture (`google_tasks`):** Como a Google Keep API é restrita a contas Workspace Enterprise com Domain-Wide Delegation (`check_keep_eligibility`), contas pessoais `@gmail.com` operam nativamente via **Google Tasks API** + **Obsidian Quick Capture** (`staging/inbox/` com frontmatter YAML, LF puro e redação PII).
* **Google Contacts (`google_contacts`):** Busca via People API (`people:searchContacts`) e detector determinístico de aniversários próximos (`upcoming_birthdays`).
* **Google Maps Routes API v2 (`google_commute`):** Substituição da Directions Legacy (End of Sale) pela **Routes API v2** (`computeRoutes`, `TRAFFIC_AWARE`, `X-Goog-FieldMask`), cruzando tráfego em tempo real com compromissos do Calendar para alertas proativos de horário de saída.
* **YouTube Transcripts (`google_youtube`):** Extração via Innertube (`ANDROID` client) + parser XML/SRV3 puro em Rust com cache local em `.souls_data/google/youtube_cache/` e framing anti-injection.

#### 4. Conector Seguro de Custom Gems (`google_gems`) — **[CONCLUÍDO]**
* **Padrão via Gemini API Oficial:** Catálogo local persistente (`gems.json`) e despacho oficial via `POST /v1beta/models/{model}:generateContent` (`dispatch_gem_official_api`).
* **Proteção da Conta Primária:** Bloqueio arquitetural estrito (`DangerousCommandBlocked` / `HitlDenied`) contra `StreamGenerate` via cookies em contas primárias (`is_primary == true`) ou sem opt-in explícito em `secondary_sandbox`.

#### 5. Agent Inbox & Paradigma BMAD (Branch, Mutate, Approve, Diff) — **[CONCLUÍDO]**
* **Zero Alterações Silenciosas:** Governança em **3 Tiers** (`Tier0ReadOnly`, `Tier1SafeReversible`, `Tier2ExternalDestructive`), **4 Políticas Multi-Conta** (`ReadOnly`, `DraftsAndTasksOnly`, `BalancedHotlHitl`, `WhitelistWrite`) e **Taint Guard** (`SessionTaintTracker` com TTL de 30 minutos).
* **Aprovação Visual em Myers Diff + Gravity Lock:** Propostas enfileiradas na sub-aba **`Agent Inbox`** (`templates/tabs/agent_inbox.html`) com Badge Global persistente na Topbar (`#top-inbox-count`), exibição de Myers Diff computado via `souls_ast`, confirmação **Gravity Lock** (`glock_*`) e trilha de auditoria redigida em `audit_log.jsonl`.

---

### MILESTONE v0.9.2.1: PULSO PROATIVO, APPS SCRIPT 24/7, FORMS, CHAT WORKSPACE & MINIONS DEEP ANALYZE — **[100% CONCLUÍDO]**

> **Documentos de Referência Arquiteturais SSOT:**  
> 📄 [ADR-031: Google Life Hub v0.9.2.1 — Pulso Proativo, Apps Script 24/7, Forms, Chat Workspace e MinionS](file:///Z:/souls_engine/docs/decisions/adrs/ADR-031-Google-Life-Hub-v0921-Proatividade-Apps-Script-Forms-MinionS.md)  
> 📄 [Skill Canônica: `google-life-hub`](file:///Z:/souls_engine/.agents/skills/google-life-hub/SKILL.md)

Fechamento completo do Google Personal & Life Hub com proatividade contínua zero-cache-break, automações em nuvem governadas, coleta de formulários, leitura econômica MinionS e sincronização automática Drive ↔ NotebookLM (85 ferramentas MCP canônicas):

* **Pulso Proativo Multi-Cadência & Entrega Tripla (`google_pulse`):**
  - Heartbeat base de 5 min (`oauth_health` + `commute` na janela de 90 min), 10 min (`gmail_vip`) e 15 min (`forms` + `drive_sync`), com backoff isolado por monitor (2 ciclos) e **Quiet Hours** configurável/desligável (padrão `22h–08h`).
  - Entrega via SSE (`/api/v1/google/events/stream`) + Web Notifications opt-in, drenagem efêmera em `prefetch()` do `hermes_memory_souls` (100% preservação do *Prefix Caching* sem mutar `system_prompt_block()`), e Webhook/Telegram opcional apenas para `High`/`Critical`.
* **Google Apps Script 24/7 (`google_apps_script`):**
  - Cliente REST nativo (`script.googleapis.com/v1`) + probe `clasp`, 5 templates curados (`gmail_bills_organizer`, `drive_attachments_archiver`, `forms_instant_notifier`, `gmail_promo_cleaner`, `morning_digest_cloud`), scanner estático de manifesto/segredos e **Cartão de Permissões em Português Humano** na Agent Inbox antes do Gravity Lock.
* **Google Forms & Google Chat (`google_forms`, `google_chat`):**
  - Forms API v1 para `@gmail.com` e Workspace com estatísticas determinísticas, `markdown_summary` e botões 1-clique para **Obsidian (`staging/inbox/`)** e **Gemini Notebooks**; Chat API v1 restrito a `WorkspaceEnterprise` (`check_chat_eligibility`) + Webhook validado.
* **Leitura Econômica MinionS (`google_deep_analyze`):**
  - Cascata `auto` / `fast_deterministic` / `force_local_slm` reaproveitando Tier 0 (`pdf_extractor`, `html_cleaner`, `chunker`, `bm25`), cache SHA-256 em `.souls_data/google/minions_cache/`, guarda de modelo `.gguf`/`llama-completion` antes de `MinionBatchOrchestrator` (WDDM 4,8 GB / CPU AVX2) e exportação 1-clique para Obsidian/NotebookLM.
* **Auto-Sync Drive ↔ NotebookLM & OAuth Incremental:**
  - Vínculos vivos em `sync_links.json` com toggle 1-clique em `Gemini Notebooks`, gancho imediato pós-push Docs/Sheets e OAuth incremental (`include_granted_scopes=true` + `missing_recommended_scopes`).
* **Exclusões Mantidas:** Google Jules definitivamente descontinuado (read-only 12/11/2026, desligamento 31/12/2026 ➔ `JulesMigrationRouter` para `agy`) e `chaser-oxide` mantido excluído.

---

### MILESTONE v0.9.2.2: ALFÂNDEGA HERMES ↔ SOULS, CLOUD ARENA 2.0 & LEDGER FINOPS REAL — **[100% CONCLUÍDO]**

> **Documentos de Referência Arquiteturais SSOT:**  
> 📄 [ADR-032: Cloud Arena 2.0, Alfândega Hermes ↔ Souls e Ledger FinOps Real do Hermes](file:///Z:/souls_engine/docs/decisions/adrs/ADR-032-Cloud-Arena-2-Alfandega-Hermes-e-Ledger-FinOps-Real.md)  
> 📄 [Skill Canônica: `souls-cloud-arena-advisor`](file:///Z:/souls_engine/.agents/skills/souls-cloud-arena-advisor/SKILL.md)

Saneamento completo da integração entre **Cloud Arena** e **Hermes Agent Desktop**, eliminando quebras de resolução (`model_resolution_failed`), colisões de variantes e cegueira financeira:

* **Alfândega Hermes ↔ Souls & Auto-Reparo (`profiles.rs`, `/api/v1/hermes/customs`):**
  - Normalização estrita de slugs/rotas oficiais (`nous`, `openrouter`, `custom`, `deepseek`, `anthropic`, `openai-api`, `gemini`, `copilot`, etc.) + remoção de `context_length` órfão e sincronização opcional em `profiles/*/config.yaml` e `ui-preferences.json` (`hermes.desktop.favorite-models`).
  - Inspeção contínua de `auth.json`, `.env`, `moa.enabled`, `fallback_providers` e destravamento de sessões presas em fallback `llamacpp` no `state.db`, com bloqueio preventivo (`strict_auth`) e facilitadores inline 1-clique (`hermes login` ou salvamento instantâneo de API Key).
* **Catálogo & Cloud Arena 2.0 (`souls_llm_cloud_arena`, `cloud.rs`, `local_models.html`, `dashboard.js`):**
  - Preservação de tiers `:free` ($0) e ingestão de modelos generativos exclusivos do OpenRouter sem colapso de variantes (`Pro`/`Flash`/`Flex`/`High`).
  - Gateways em ordem ergonômica (**`Nous Portal` padrão → `OpenRouter` → Gateways Ativas → `Gratuitos ($0)` → `Todos`**), botão **Limpar Filtros**, **`Usar` após `Status`**, rebalanceamento dinâmico de Pódio/Tabela e ordenação unificada sincronizada com `#cloud-sort-select` + Simulador Mensal FinOps no modal.
* **Ledger FinOps Real do Hermes (`hermes_usage_ledger`, `/api/v1/cloud/finops`):**
  - Sincronização somente leitura (`?mode=ro`) do `state.db` raiz e sub-perfis, calculando gastos reais (Hoje, 7d, 30d, Acumulado, Run-Rate Mensal) e economia de Prompt Cache na **Cloud Arena** e na **Visão Geral**.

---

### MILESTONE v0.9.3: PERCEPÇÃO MULTIMODAL HÍBRIDA & GROUNDING DE INTERFACE — **[100% CONCLUÍDO]**

> **Documentos de Referência Arquiteturais SSOT:**  
> 📄 [ADR-033: Percepção Multimodal Híbrida, Áudio Soberano PT-BR e Rapport Polivagal](file:///Z:/souls_engine/docs/decisions/adrs/ADR-033-Percepcao-Multimodal-Hibrida-Audio-Soberano-e-Rapport-Polivagal.md)  
> 📄 [ADR-029: Visão Cognitiva O(1), Banimento Estrito de VLMs na dGPU e Serialização AXTree no Formato LEAN](file:///Z:/souls_engine/docs/decisions/adrs/ADR-029-Cognitive-Vision-O1-e-AXTree-LEAN.md)  
> 📄 [Skill Canônica: `souls-multimodal-perception`](file:///Z:/souls_engine/.agents/skills/souls-multimodal-perception/SKILL.md)  
> 📄 [Arquitetura Agente Rust Bare-Metal (Navegação e Parsing O(1)).md](file:///Z:/souls_engine/docs/reference/%5BUPDATE%5D%20%5BDEPENDENCIES%5D%20Arquitetura%20Agente%20Rust%20Bare-Metal%20(Navega%C3%A7%C3%A3o%20e%20Parsing%20O(1)).md)

Desmistificação técnica definitiva dos domínios de **Visão de Tela** e **Processamento de Áudio**, equilibrando soberania bare-metal, latência e custo financeiro (FinOps).

#### 1. A Realidade da Visão: AXTree O(1) vs On-Demand Screenshots vs Streaming Contínuo
* **O Padrão Soberano — Visão Cognitiva $\mathcal{O}(1)$ via AXTree (95% dos Casos):**
  - Consumo de **0 MB de VRAM** e **0 tokens de imagem**.
  - Latência sub-5ms: lê diretamente a árvore de acessibilidade do Windows (`windows-sys` UIA) e do Chrome/Edge (`Accessibility.getFullAXTree` via CDP).
  - Fornece texto semântico estruturado, rótulos, estados e coordenadas vetoriais exatas de clique $(X, Y)$ serializadas no formato LEAN (redução de 71% de tokens).
* **Quando o AXTree NÃO é Suficiente (Cenários Reais que Exigem Pixels):**
  1. *Superfícies Gráficas / Canvas / WebGL:* Ferramentas visuais (Figma, Canva, Miro, Blender), editores de nós, gráficos renderizados via `<canvas>` (Tableau, Grafana) e PDFs escaneados como imagem, onde o AXTree reporta apenas um bloco genérico vazio sem filhos.
  2. *Auditoria Estética & QA Visual de Layout:* Verificar quebra visual de CSS, contraste de cores, alinhamentos finos e sobreposição de z-index ("o botão está visualmente desalinhado ou feio?"), julgamento impossível via árvore textual.
  3. *Ambientes Remotos / Virtualizados:* Sessões de RDP, VNC, TeamViewer, AnyDesk ou máquinas virtuais onde a acessibilidade local não penetra no sistema operacional convidado.
* **Por que Streaming Contínuo (30 FPS DXGI/WebRTC) é um Anti-Padrão Tóxico:**
  - Enviar 30 quadros por segundo para modelos de visão na nuvem consome gigabytes de banda, aquece a GPU desnecessariamente e custaria centenas de dólares por dia em tokens multimais.
  - **A Solução Canônica: Captura Sob Demanda (*On-Demand Visual Snapshot*):** O agente opera 95% do tempo via AXTree O(1). Quando e apenas quando encontra um elemento Canvas, ou quando o usuário pede explicitamente uma análise estética, ele invoca uma ferramenta de screenshot pontual em sub-50ms via DXGI, analisa a imagem estática e descarta o buffer.

#### 2. Áudio Soberano Local (CPU i9) + Cérebro Plugável vs Gemini Live
* **Pipeline de Áudio 100% Local (Soberania Bare-Metal, 0 MB VRAM, CPU AVX2):**
  - **VAD (Voice Activity Detection):** Silero VAD v5 com latência < 30ms e *barge-in* instantâneo (interrompe a fala do agente no milissegundo em que o usuário começa a falar).
  - **STT (Speech-to-Text):** SenseVoiceSmall rodando localmente na CPU i9 com geração de tags emocionais e de tom (`<HAPPY>`, `<ANGRY>`), convertendo voz em texto em sub-150ms.
  - **TTS (Text-to-Speech):** Kokoro-82M (pt-BR) não-autoregressivo na CPU (< 100ms para sintetizar a resposta) com áudio natural e zero risco de alucinação ou loop.
* **O "Cérebro Complementar" Desacoplado:**
  - A voz do usuário vira texto localmente; esse texto é despachado em streaming para **qualquer modelo LLM** (seja um modelo local no silício ou qualquer LLM de ponta na nuvem como Claude 3.7 Sonnet, DeepSeek V3/R1 ou GPT-4o).
  - A resposta textual gerada em streaming pelo cérebro é convertida em fala pelo Kokoro local em tempo real.
  - **Custo Operacional:** STT e TTS custam **R$ 0,00** (processamento puramente local). O custo de inteligência é apenas o valor padrão de tokens de texto da LLM escolhida (frações de centavos por interação).
* **Comparativo Crítico: Nossa Arquitetura vs Gemini Live:**

| Dimensão de Comparação | Nossa Arquitetura Local + Cérebro Plugável | Gemini Live API (Sessão WebRTC Multimodal) |
| :--- | :--- | :--- |
| **Consumo de VRAM** | **0 MB** (Silero + SenseVoice + Kokoro na CPU AVX2) | **0 MB** (Processamento na nuvem da Google) |
| **Custo por Hora** | **Centavos** (Apenas tokens de texto do cérebro LLM) | **$3,60 a $7,20 / hora** (Cobrado por minuto aberto de áudio/vídeo) |
| **Privacidade da Voz** | **100% Soberana** (Apenas o texto filtrado vai para a nuvem) | **Zero Soberania** (Áudio bruto de microfone transmitido continuamente) |
| **Barge-in / Interrupção** | **Sub-30ms** (Silero VAD local no kernel) | Depende da latência de rede e WebRTC (150–400ms) |
| **Aprisionamento (Lock-in)**| **Zero** (Troca de cérebro a qualquer momento sem mudar áudio) | **Total** (Preso à API e regras de conteúdo da Google) |

#### 3. Entregas Realizadas & Homologadas na v0.9.3 (`ADR-033` + Alfândega Grau S+)
- **Visão Híbrida (`souls_core::vision` + `souls_inference_runtime::vision_ephemeral`):** Captura UIA Windows 11 (`powershell -STA`) em notação LEAN (`ui_inspect`), delta estrutural (`ui_diff`), captura GDI Set-of-Mark sob demanda com deduplicação SHA-256 em `vision_snapshot_ledger` (`ui_snapshot`) e `EphemeralVisionRunner` (`Qwen2.5-VL-3B-Instruct-Q4_K_M`) com trava NVML (`<= 4.200 MB` VRAM, `< 78 °C`), seleção prioritária de diretórios com `mmproj*.gguf` irmão, arquivos transitórios confinados em `Z:\souls_engine\.souls_data\vision_snapshots` e degradação determinística `Auto` sem `prompt` para `DeterministicSomOnly` (`0 MB VRAM`).
- **Áudio Soberano PT-BR (`0 MB VRAM`, `souls_core::audio`) & Gateway OpenAI:** Pipeline vocal completo em CPU (`SILERO_VAD_STANDBY_HYSTERESIS_MS = 8_000`, `BARGE_IN_MIN_SPEECH_MS = 300`, PCOMP para conectivos abertos PT-BR, filtro SenseVoice/Whisper, prosódia Camada 3, RIFF/WAVE 24 kHz mono); cascata TTS (`Kokoro ONNX -> Piper -> Edge Neural PT-BR -> Windows SAPI Maria Desktop -> fallback Rust`) e STT (`SenseVoice ONNX -> whisper.cpp -> faster-whisper CPU int8 Systran/faster-whisper-base -> Windows Speech` sem fallback *cross-language*); gateway OpenAI (`/v1/audio/speech` e `/v1/audio/transcriptions` com suporte a `response_format="text"`) e provisionamento automático (`POST /api/v1/audio/provision` + `tools/install_souls.ps1`).
- **Rapport Polivagal `Prefix-Cache-Safe` & Multi-Perfil Hermes (`souls_memory::rapport`, `adapters/hermes_memory_souls`, `souls_server`):** Tabela `#15 user_rapport_profile` (`EMA alpha = 0.15`, `mirroring_ratio` travado em `0.35`, 5 modos cognitivos + `auto`), `_fetch_voice_rapport_block()` apenas em `prefetch()`, sincronização multi-perfil não-destrutiva da Alfândega de Voz (`config.yaml` raiz + `profiles/*` com `.yaml.bak` e `use_gateway: false`), sub-aba SPA **Voz & Visão Híbrida** sem estilos inline, **91** ferramentas MCP (`8` Boot Level 0) e **17** skills no Switchboard.
- **Evidência Real Verificada:** Testes limpos (`souls_core`: `88 passed`, `souls_inference_runtime`: `61 passed`, `souls_server`: `92 passed`), build release MSVC (`161,94 MB`) ativo em `127.0.0.1:9123`, download real de `Systran/faster-whisper-base` (`141,04 MB`), round-trip PT-BR real na CPU e perfis Hermes (`default`, `financas`, `hiperfocos`, `saude`) sincronizados.

---

### MILESTONE v0.9.4: SOULS EVOLUTIVE HARNESS (AUTO-EVOLUÇÃO CONTÍNUA & CORDIS KERNEL) — **[100% CONCLUÍDO]**

> **Documentos de Referência Arquiteturais SSOT:**  
> 📄 [ADR-034: Souls Evolutive Harness — Cordis, Catnap, Tombstones e Ralph Loop](file:///Z:/souls_engine/docs/decisions/adrs/ADR-034-Souls-Evolutive-Harness-Cordis-Catnap-Tombstone-e-Ralph-Loop.md)  
> 📄 [Skill Canônica: `souls-evolutive-harness`](file:///Z:/souls_engine/.agents/skills/souls-evolutive-harness/SKILL.md)  
> 📄 [Estudo de Fetures para Harnesses Open-Source.md](file:///Z:/souls_engine/docs/reference/Estudo%20de%20Fetures%20para%20Harnesses%20Open-Source.md)

O **Souls Evolutive Harness** é o framework de **auto-avaliação e benchmarking interno** do ecossistema, inspirado no Google Harness² e no microkernel reversível Cordis do DeepSeek. Ele atua sobre os componentes operacionais do próprio Souls Engine e do Hermes Agent.

#### 1. Mapeamento dos 8 Componentes Editáveis (`c1` a `c8`)
Em vez de reescrever ingenuamente o system prompt a cada falha, o sistema particiona sua anatomia operacional em 8 componentes sob governança estrita:
1. **`c1` System Prompt:** Essência e voz da alma (`SOUL.md` / `core.md`). **Camada Constitucional Fixada:** protegida por hash SHA-256 e fail-closed contra edições utilitaristas.
2. **`c2` Guardrails:** Filtros inibitórios e regras negativas ("nunca faça X"). Bipartido: guardrails operacionais contra repetições são auto-otimizáveis; tabus de segurança são imutáveis.
3. **`c3` Memory:** Memória de trabalho e fatos verificados. Higienização por evidência: expurgo de suposições não comprovadas e retenção estrita de fatos.
4. **`c4` Skills:** Procedimentos modulares sob demanda (`SKILL.md`). Alvo primário de auto-expansão.
5. **`c5` Tool Guidance:** Orientações sobre contratos de ferramentas, otimizadas para consolidar chamadas granulares e reduzir taxa de erro.
6. **`c6` Scripts:** Código determinístico auxiliar executável que substitui raciocínio LLM repetitivo, validado por sandbox WASM de 5 fases.
7. **`c7` Subagents:** Orquestração de sub-processos mentais e delegações atômicas.
8. **`c8` Plugins / Hooks:** Middleware de ciclo de vida montado via microkernel reversível.

#### 2. O Ciclo de Cochilo e Consolidação Subconsciente (*The Cognitive Catnap Protocol*)
* **Consolidação em Brechas de Ociosidade (Zero Gargalo Noturno):** Supera o modelo arcaico de rotinas noturnas (que falhariam com o PC desligado). Opera em **Micro-Cochilos Ociosos**: detecta brechas de inatividade (`>= 180s` isolado de polling passivo), CPU `< 15%`, GPU `<= 62.0°C` (com histerese `+5.0°C` em voo e até `68.0°C` para fatias `0 MB VRAM`), e zero prompts ativos no Hermes.
* **Micro-Lotes Atômicos Fatiados:** Audita 1 trajetória de subagente, higieniza 5 nós no LadybugDB ou roda 1 teste Propose-Probe-Compose em sandbox.
* **Preempção Instantânea com Zero-Lag (0 ms):** Ao menor movimento do mouse, teclado ou novo prompt no Hermes, o cochilo é interrompido imediatamente, o cursor é salvo no SQLite STRICT e o silício é liberado para o usuário sem travamentos.
* **Sondagem em Sombra (*Shadow Probing*):** Reexecuta turnos com falha em sandbox comparando o arnês base contra o mutante para comprovar melhoria real antes de aceitar qualquer alteração.

#### 3. Microkernel Reversível de Processos Mentais (DeepSeek Cordis)
* **Efeitos Reversíveis LIFO (`ctx.effect`):** Cada alteração possui operação inversa computável em pilha LIFO. Se a telemetria acusar regressão, o runtime reverte instantaneamente sem reiniciar o daemon (`fiber.dispose()`).
* **Coefeitos Reativos (`inject`):** Serviços externos declarados como coefeitos isolados para falhas parciais graciosas.

#### 4. Invalidação JIT de Conflitos em Tempo Real (TencentDB Tombstone Pattern)
* **Eliminação Imediata de Alucinações Conflitantes:** Ao registrar novas preferências ou fatos que contradizem memórias anteriores no LadybugDB (L2), o fato antigo recebe imediatamente a marcação de **Tombstone (`status = 'superseded'`)**.
* **Zero Espera Noturna:** A contradição é neutralizada no exato turno da conversa, impedindo que o modelo volte a alucinar informações desautorizadas pelo operador.

#### 5. Cristalização Automática de Skills (*The Ralph Loop*)
* **Aprendizado Permanente:** Quando um subagente resolve um problema complexo sob o ciclo *tentativa ➔ erro ➔ traceback ➔ correção* e atinge alta eficiência na métrica $E^3$, o módulo de metacognição sintetiza automaticamente uma nova **Skill Parametrizada (`SKILL.md` + scripts)**.
* **Promoção via Quarentena:** A skill gerada é depositada na Quarentena do **Skills Hub** para aprovação do operador em 1 clique, evitando que o agente reaprenda tarefas difíceis do zero.

#### 6. Backlog Pós-Fechamento `v0.9.4+2` ➔ Entregue na Release de Hardening **`0.9.4+3`** (sem antecipar `v0.9.5` Anthropophagy)

> **Nota de Rotulagem & Política de Versionamento (`0.9.4+3`):** No rascunho inicial, os 9 itens de hardening abaixo estavam marcados com a etiqueta `"v0.9.5"`, colidindo com o **MILESTONE v0.9.5: Souls Anthropophagy** (que permanece **não iniciado** e aguardando revisão de regras pelo Arquiteto) e com o ciclo de revisões `v0.9.6–v0.9.9`. Por decisão explícita do Arquiteto (2026-11-24/25), este pacote de hardening, governança e correção do systray foi consolidado como release intermediária **`engine@0.9.4+3`**, preservando `mcp@7.2.0` (`serverInfo.version = "7.2.0"`, ADR-031), mantendo intactos os milestones `v0.9.5` e `v0.9.6–v0.9.9`, e separando a referência histórica **Base Canon `v7`** (NotebookLM) da versão real do motor (`Cargo.toml` / `/health.version`).

* **[CONCLUÍDO em `0.9.4+3`] Hidratação de `catnap.slices_completed_today` no Cold Boot:** `hydrate_catnap_today_from_db` hidrata `slices_completed_today` e `spent_today_usd` a partir de `catnap_consolidation_ledger` chaveado por data UTC no boot (com rollover diário UTC).
* **[CONCLUÍDO em `0.9.4+3`] Clareza de Nomenclatura em `route_subtask`:** Expostos separadamente no resumo textual e em `structuredContent` os campos `active_context_window_tokens` (`Context Window`) e `thinking_budget_tokens` (`Thinking Budget`), eliminando ambiguidade com `-32012`.
* **[CONCLUÍDO em `0.9.4+3`] Preservação de Diretivas Locais do Hermes no `tools/sync_skills.ps1`:** Modo seguro padrão com `.souls_sync_manifest.json` (SHA-256 LF), preservação de edições locais (`[PRESERVED LOCAL EDIT]`), suporte a `<!-- LOCAL_DIRECTIVES_START/END -->` + `.bak` com `-Force`, sincronização de subpastas `references/`/`scripts/` e isolamento total de `quarantine/`.
* **[ADIADO para `v1.0.0`] Portabilidade de `souls_data_dir` & Migração `ADR-035` (`v1.0.0`):** Mantido explicitamente fora de escopo nesta release (`souls_data_dir` permanece canônico em `Z:\souls_engine\.souls_data\` na série `0.9.x`).
* **[CONCLUÍDO em `0.9.4+3`] Sinalização de `drift` nos pins `watch`:** Expostos `drift_detected`, `resolved_path` e `checked_at` por pin (`MEMORY.md` / `USER.md` em modo `watch`) em `harness_status` e `/api/v1/harness/overview`, sem travar automações.
* **[CONCLUÍDO em `0.9.4+3`] Fibra Cordis efêmera para exercitar o rollback LIFO (`< 1 ms`):** Adicionada a tool `harness_cordis_create` (total: 97 ferramentas MCP) e suporte a `ttl_secs` + `ephemeral: true`, validando `harness_cordis_rollback` sem penalidade ELO e sem reverter proteções persistentes.
* **[CONCLUÍDO em `0.9.4+3`] Validação de `name` em `mem_create_entities`:** Ingresso rejeita prosa longa, URLs, quebras de linha e controles com `-32002 InvalidInputParameters`, além de limpeza idempotente via `cleanup_residue` / `POST /api/v1/memory/ladybug/cleanup-residue`.
* **[CONCLUÍDO em `0.9.4+3`] Proveniência de autorização em relatórios e mutações (`authorization.provenance`):** Validação estrita (`400 Bad Request`) em `/api/v1/harness/pins/resign` (com suporte a `paths` seletivo) e `/api/v1/harness/ralph/approve`, além de trilha de auditoria em `harness_audit_log.jsonl` para Catnap, tombstones e `sub_agent(complete)`.
* **[CONCLUÍDO em `0.9.4+3`] Auditoria de `force_manual` no Catnap:** Gravados `actor`, `trigger_mode` e `authorization_provenance` no `catnap_consolidation_ledger` e em `harness_audit_log.jsonl`.
* **[CONCLUÍDO em `0.9.4+3`] Correção do Systray (`tools/souls_launcher.ps1`) & Varredura `"v7"` / VRAM Dinâmica:** Máquina de estados explícita (`stopped` / `starting` / `error` / `running`) via `/health` @ 1500ms, ícones e tooltip dinâmicos `<= 63` chars sem constantes `"v7"`/`"5.2GB"`, e log rotativo em `.souls_data/logs/souls_launcher.log`.

---

### MILESTONE v0.9.5: SOULS ANTHROPOPHAGY (SAST ESTÁTICO, 3 LENTES & DOSSIÊ 360°) — **[100% CONCLUÍDO (`ADR-036`)]**

> **Nota de Evolução Arquitetural (`v0.9.5` Realizada):** O esboço inicial de "Janela de Vidro no Google Sheets" evoluiu para uma implementação nativa muito superior, soberana e auditável: banco isolado `souls_anthropophagy.db` (**10** tabelas `STRICT` + FTS5 + **3** views), **7º Pilar SPA (`Antropofagia Digital`)** com Super-Tabela (80+ colunas), Triagem Relâmpago, Comparador e Dossiê 360° em 8 abas, parser recursivo SPDX + Firewall em `souls_memory::anthropophagy_bridge`, **4** sidecars SAST sob `WindowsJobGuard` e descomissionamento integral de `_donor/`.

> **Documentos de Referência Arquiteturais SSOT:**  
> 📄 [ADR-036 — Souls Anthropophagy](file:///Z:/souls_engine/docs/decisions/adrs/ADR-036-Souls-Anthropophagy-Motor-Engenharia-Reversa-e-Dossie-360.md)  
> 📄 [Ideação Curadoria de Contexto Souls MC.md](file:///Z:/souls_engine/docs/reference/%5BRefinamento%5D%20Ideação%20Curadoria%20de%20Contexto%20Souls%20MC.md)

O **Souls Anthropophagy** é o radar ativo e esteira industrial de **canibalização inteligente** de código e conceitos de repositórios open-source externos catalogados pelo operador. O objetivo é absorver o estado da arte de projetos externos sem duplicar slop nem reinventar a roda.

```mermaid
flowchart LR
    A["Repositórios Externos (Links / GitHub / Pastas)"] -->|1. Ingestão Mecânica| B["souls_ast (AST / Tree-sitter / Myers)"]
    B -->|2. Heurísticas & Essências| C["Janela de Vidro (Google Sheets 85+ Colunas)"]
    C -->|3. Status de Aprovação & Filtro Humano| D["Fila de Deep Analysis"]
    D -->|4. Síntese de Backlog| E["PRs Cirúrgicos / ADRs para o Souls Engine"]
```

#### 1. A Linhagem das 85+ Colunas e a "Janela de Vidro" (Google Sheets SSOT)
* **Origem Canônica (`ssot_injector.rs`):** A tabela de 85+ colunas (82 canônicas + metadados de ciclo de vida) é a interface de auditoria humana entre o motor Rust e o operador, servindo como uma **"Janela de Vidro" (Glass Window)** em tempo real no Google Workspace.
* **Governança por Gatilhos de Status:** Em vez de executar pipelines cegos e caros, o status de cada repositório na planilha funciona como o orquestrador dos sub-processos de hidratação:
  - `NOVO / CATALOGADO`: Apenas metadados básicos (URL, estrelas, licença).
  - `RAW_INGESTED`: Código baixado e decomposto em AST/blobs pelo `souls_ast`.
  - `ESSENCES_EXTRACTED`: Resumo arquitetural e heurísticas das 85+ colunas preenchidas automaticamente.
  - `APROVADO_PARA_ANALISE`: O operador humano revisa na planilha e altera o status para autorizar o próximo passo. Linhas marcadas como `IGNORAR / DESCARTADO` são puladas permanentemente.
  - `DEEP_ANALYZED`: Dossiê de transplante gerado pelo enxame de agentes com mapeamento de componentes canibalizáveis.
  - `INTEGRADO / FECHADO`: Capacidade absorvida pelo Souls Engine via PR ou Skill.

#### 2. Os 3 Processos Sequenciais de Canibalização
1. **Processo 1: Ingestão Mecânica & Heurísticas (Tier 0 Zero-LLM):**
   - Clonagem leve de repositórios na Dev Drive `Z:\souls_engine\.souls_data\raw_repos\`.
   - Extração via Tree-sitter dos grafos de chamadas, complexidade ciclomática, densidade de testes e dependências.
   - Povoamento automático das 85 colunas na planilha do Google Workspace via API REST / Google Universe Bridge.
2. **Processo 2: Deep Analysis & Dossiê de Canibalização:**
   - Para os itens com status aprovado pelo operador na planilha, subagentes especializados analisam as camadas internas do projeto-alvo, identificando padrões de design, algoritmos e armadilhas documentadas.
   - Geração de um dossiê técnico estruturado (`CANIBALIZATION_BRIEF.md`) com árvore de dependências e estimativa de esforço.
3. **Processo 3: Backlog de Tarefas & Transplante Cirúrgico:**
   - Criação automática de tarefas atômicas e planos de implementação (`implementation_plan.md`) na fila de trabalho dos agentes.
   - Os agentes de codificação recebem o plano fatiado e executam a absorção da funcionalidade para dentro do Souls Engine seguindo estritamente a Regra da Crate Única e TDD.

#### 3. Calm Mode & Proteção de Foco Neuro-Inclusivo (TDAH / 2e)
* **Silêncio Operacional:** Subagentes de pesquisa pesada não disparam notificações incessantes nem popups que fragmentem o foco do usuário.
* **Relatório Central em Evolução (`01_evolving_report.md`):** O progresso é escrito continuamente em disco e refletido no Dashboard via pulso discreto. O agente só notifica nos marcos de entrega ou quando exige decisão humana irreversível.

---

### MILESTONE v0.9.6: FUNDAÇÃO MODO PRODUTO (`ADR-038`) — **[100% CONCLUÍDO]**

**Meta para o usuário:** *"O Souls funciona em qualquer pasta e disco NTFS, sem nada preso à máquina do criador."*

1. **Governança & Emendas Constitucionais (`ADR-038`):**
   * Oficialização do companion de bandeja desacoplado (`LV1`), diretório canônico de dados agnóstico (`LV4`), exceção controlada **Onda Transversal** (`§2.1`), NTFS cidadão de primeira classe (`§3`), piso mínimo de **16 GB RAM** com RTX 2060m como máquina de referência homologada (`§5`) e separação estrita de conteúdo pessoal.
2. **Resolvedor Único de Pastas & Pastas Humanas (Onda Transversal 1):**
   * Criação de `souls_core::paths` (`data_dir()`, `config_path()`, `db_dir()`, `logs_dir()`, `models_dir()`, `runtime_dir()`, `google_dir()`, `workspace_root()`, além das pastas visíveis `user_documents_dir()`, `user_workspace_dir()`, `user_notes_dir()`, `user_research_dir()`, `recommended_user_models_dir()` e guarda `is_path_inside_onedrive()`).
   * Confinamento de `validate_refs_path` (`souls_core/src/fs.rs`) em dois domínios válidos (`data_dir()` OU `workspace_root()`), removendo privilégio especial de `Z:`.
   * Substituição de todos os caminhos `Z:` hardcoded em produção nas 11 crates (`souls_core` ➔ `souls_memory` ➔ `souls_inference_runtime` ➔ `souls_llm_local_arena` ➔ `souls_llm_cloud_arena` ➔ `souls_server`), com **teste-guarda automático 11/11** (`no_hardcoded_z_drive_gate`) falhando se reaparecer `Z:` fora de testes.
3. **Sistema de Arquivos Adaptativo (NTFS + ReFS):**
   * Detecção dinâmica de volume via `GetVolumeInformationW`: ReFS Block Cloning apenas em ReFS; em NTFS padrão, snapshots via `VACUUM INTO` (`create_atomic_db_snapshot`) e PRAGMAs SQLite de alta vazão (`synchronous=NORMAL`, `mmap_size=268435456`, `temp_store=MEMORY`, `busy_timeout=5000`).
4. **Quitação de Dívida Real, Itens `A1–A3`/`A9` & Whisper-Quiet SSE:**
   * Confirmação de `BUG-001` e `BUG-002` resolvidos; correção de `A1` (`tier1_passed`), `A2` (`infer_module_type`), `A3` (exclusão de `tps <= 0.0` sem outlier `6.000` + coluna `prompt_id` em bancos novos) e `A9` (`wiki_sync` com `source_hint`, `data_only_provenance`, guarda contra escape de symlinks para `raw/`/`staging/` e remoção de nomes pessoais).
   * **Whisper-Quiet SSE:** hub único de broadcast em `AppState` compartilhado entre abas (idle zero-polling com 0 clientes) + cache de `souls_config.toml` por `(path, mtime)`.
5. **LLM Wiki (Obsidian Bases + Hermes) & Galeria Pública de Personalidades:**
   * Padrão de notas evoluído para **LLM Wiki** em `Documentos\Souls Engine\LLM Wiki` (`user_llm_wiki_dir()`), com *scaffolder* idempotente (`SCHEMA.md`, `index.md`, `log.md`, `raw/`, `staging/inbox/`, `wiki/{concepts,entities,syntheses,daily}/`, `_schema/templates/`, `_schema/bases/*.base`), vínculo nativo `WIKI_PATH` com a skill oficial `llm-wiki` do Hermes (rotas `/api/v1/llm-wiki/{status,provision}`) e ingestão estendida para o Hipocampo L3 via `wiki_sync` (respeitando `curated_by: human` e `<!-- human-lock -->`).
   * Galeria pública `GET /api/v1/personas/templates` ampliada para **8 templates públicos** (*Assistente Pessoal*, **Finanças Pessoais**, **Patrimônio & Investimentos** — ambos com privacidade estrita 100% local e sem fallbacks `:free` — e mais 5 perfis 1-clique), além de purga de resíduos pessoais em Rust e templates HTML/JS.
6. **Identidade Visual & Ícones Oficiais Embutidos:**
   * Ícones PNG/ICO oficiais compilados no binário (`include_bytes!`) servidos em `/favicon.ico`, `/apple-touch-icon.png`, `/dashboard/icon/:color`, no plugin `adapters/hermes_dashboard_souls` e no handshake MCP `initialize` (`serverInfo.icons` em `data:image/png;base64,...`, `title`, `description`, `websiteUrl`).

---

### MILESTONE v0.9.7: SILÍCIO UNIVERSAL (WINDOWS 11 — NVIDIA, AMD, INTEL & CPU) — ✅ CONCLUÍDA (2026-12-07)

**Meta para o usuário:** *"Ele entende meu computador e baixa sozinho o motor e os modelos certos para o meu hardware."*

1. **Profiler de Hardware 2.0 ("Raio-X do PC") — Entregue:**
   * Enumeração nativa multi-GPU via DXGI (`dxgi_probe.rs` com `windows-sys = "0.59"`) + NVML (NVIDIA) + fallback Registro, separando VRAM dedicada de memória compartilhada, CPU (núcleos, AVX2/AVX-512), disco livre (`>= 15 GB` mínimo) e **NPU** (exibição informativa na v1.0). Validado no host real: `NVIDIA GeForce RTX 2060` + `Intel(R) UHD Graphics 630`.
2. **Faixas Automáticas de Hardware (`HardwareTier`) & Modo Ultraleve — Entregue:**
   * Classificação em `CpuOnly`, `IntegratedGpu`, `DedicatedEntry`, `DedicatedMid`, `DedicatedHigh` (`evaluate_operational_zone_agnostic` + `EngineType::LlamaCppVulkan`), ajustando quantização, `-ngl`, contexto, suporte MoE híbrido (`>= 24 GB RAM`) e aviso amigável Ultraleve abaixo de `16 GB RAM`.
3. **Gerenciador Automático de `llama.cpp` — Entregue:**
   * Consulta `/releases?per_page=10` (aceitando `prerelease: true` com cache `ETag`), seleciona **CUDA 12**, **Vulkan** ou **CPU AVX2**, reutiliza cache `cudart` por SHA-256, valida `asset.digest` *fail-closed*, extrai contra *Zip Slip* para `<data_dir>/runtime/`, executa smoke test acotado com fallback automático (`Cuda -> Vulkan -> CpuAvx2`) e expõe `/api/v1/runtime/{status,check-update,install}`.
4. **Watchdog Agnóstico, Starter Packs, Alfândega Reversível & Validações `A5`/`A7`/`A10` — Entregues:**
   * Starter Packs curados por faixa em `/api/v1/inventory/starter-pack{,/install}`, separação `A5` (`/api/v1/inventory/utilities` + Arena `ENCODER`/`UTILITY`), A/B `A7` validado (`q8_0/q8_0` economizou `818 MB` VRAM em `16384` ctx mantendo `68,99 tok/s` com drift `0,32%`), encoder PT-BR `A10` (`Qwen3-Embedding-0.6B-Q8_0` MRL `384d` @ `0 MB VRAM`: `nDCG@10 = 0,9414`, p95 `244,92 ms` em CPU), e Alfândega de Pseudonimização Reversível em 3 níveis (`standard`, `pseudonymized` bloqueando `:free`, `local_only`) conectada de ponta a ponta (HTTP `/api/v1/privacy/*`, `/api/v1/memory/recall`, MCP `privacy_customs` = 105 tools).
5. **Alfândega de Consumo & Refino (`v0.9.7+1`) — Entregue:**
   * Implementado `HostResourceGovernor` com medição real de CPU (`GetSystemTimes` + EMA), GPU NVML e RAM + fila de represamento/drenagem sob histerese silenciosa de `20s`, cache lento de `15s` em `/api/v1/telemetry`, feeder adaptativo (`2s`/`10s`), pausa SPA em `document.hidden`, silenciamento do spam NVML/GGUF (`3,68%` CPU e `~15 logs/s` reduzidos para **`0,0938%` CPU** em repouso com **zero spam de logs** no daemon vivo), `A7` auto-KV `q8_0` (`ctx >= 8192`, `<= 6,5 GB`), `A10` `embed_query` (`Instruct:`/`query:`), `clippy --workspace --all-targets -- -D warnings` com **0 warnings** nas 11 crates e **`607 passed; 0 failed`** em `42` suítes.

---

### MILESTONE v0.9.8: CARA DE PRODUTO, REDESIGN "HERMES-NATIVE" & BASE ESTRUTURAL (**CONCLUÍDA EM `v0.9.8` — ABERTA PARA TRILHA `+1/+2`**)

> **Playbook Operacional & Protocolo Simbiótico SSOT:**  
> 📄 [V098_UX_SYMBIOTIC_STUDIO_AND_DESIGN_PLAYBOOK.md](file:///Z:/souls_engine/docs/product/V098_UX_SYMBIOTIC_STUDIO_AND_DESIGN_PLAYBOOK.md) — *(Rege a ordem Macro ➔ 1x1, o arsenal de Design/Anti-Slop `impeccable` + `DESIGN.md` + `humanizer`, o protocolo de Region Comments em `.png` avulso e o "Modo Estúdio UI" `?studio=1` dev-only para reordenação e marcação cirúrgica na tela viva).*

**Meta para o usuário:** *"Eu entendo cada tela, o visual parece um produto acabado dentro do Hermes e cada filtro e recomendação é confiável."*

0. **Fundação Anti-Genérica (`DESIGN.md`), Arsenal de Skills & Modo Estúdio Simbiótico (`?studio=1`) — Entregue (`v0.9.8`):**
   * Formalização de `docs/product/DESIGN.md` (identidade **"Monolith Noir"** com tokens OKLCH, ritmo tipográfico, voz humana e validação WCAG) + skill autoral `.agents/skills/souls-product-craft/SKILL.md` (incluindo diretriz permanente *Documentação Oficial Primeiro*), apoiados por `official/creative/impeccable`, `claude-design`, `popular-web-designs`, `humanizer` e `official/dogfood/adversarial-ux-test`.
   * Overlay *dev-only* **`?studio=1` (`Ctrl+Shift+E` / Estúdio v2)** com captura multi-aba/sub-aba/modal, auto-save resistente a `F5` e navegação direta pelo dock — pronto para as rodadas iterativas `v0.9.8+1/+2`.
1. **Arquitetura de Informação Dual-Mode (`Essencial` / `Avançado`) — Entregue (`v0.9.8`):**
   * Modo Essencial focado nas áreas do dia a dia e Modo Avançado revelando o grupo Laboratório sem remoção de recursos.
2. **Redesign Visual "Hermes-Native" & Área Segura Embarcada — Entregue (`v0.9.8`):**
   * Correção do plugin no Hermes Desktop (`adapters/hermes_dashboard_souls/plugin.js`): borda segura de drag para não bloquear o topo do iframe, conversão `rem ➔ px` de `--window-controls-right`, ícone **Fantasminha Soul** no rail de plugins e área segura validada em `1280×800` e `1440×900`.
3. **Transparência na Cloud Arena (`Gratuitos ($0)`, `Ofertas`, Políticas & `Raio-X do Score`) + Passe UX — Entregue (`v0.9.8`):**
   * Aba **`🎁 Gratuitos`** no Model Picker do Início, chips vivos clicáveis de Ofertas e Gratuitos, filtros combináveis (`ZDR`, `Pesos Abertos`, `Sem Moderação`), modal **`Raio-X do Score`** e passe uniforme nas abas secundárias (2 linhas `.kpi-sub-stack`, `(i)` humanos, badges `.has-pending`).
4. **Base `i18n` (`pt-BR` ➔ `en`) & Modularização JS (`ADR-012`) — Entregue (`v0.9.8`):**
   * `i18n.js` expandido (~130+ chaves + `applySoulsI18n()`) e `dashboard.js` fatiado em 5 módulos de domínio via `include_str!`.
5. **Indicador Visual do `HostResourceGovernor`, Fix `last_task_at` & Calibrações `A4` / `A8` — Entregue (`v0.9.8`):**
   * Popover `PC livre` com explicação `(i)` do governador de recursos, normalização `last_task_at` (`i64` + ISO) e rubricas `A4` + telemetria `A8` implementadas e testadas em `souls_llm_local_arena` (`27/27`, compiladas em `souls_arena.exe 0.9.8`).
6. **Fechamento Pré-v1.0 & Hotfix (`v0.9.8+1` — Entregue em 2026-12-14):**
   * Hotfix CSS puro `.codicon-souls-ghost` no plugin do Hermes Desktop (eliminando crash React `removeChild`); correção estrita por gateway de modelos gratuitos (`1` Nous + `14` OpenRouter, `0` meta-roteadores) com toggle opcional para gateways sem chave; vitrine compacta `#cloud-spotlight-strip` (**Novos**, **Gratuitos ($0)**, **Promoções**) e ordenações **`Mais utilizados`** (`hermes_usage_ledger`) + **`Mais recentes`** (`released_at`); correção do fallback em `runtime_engine.rs`; quitação empírica na GPU de `A8` (`LFM3` `110,9 TPS`, `Hermes-3-3B` `78,3 TPS`) e `A4` (`Qwen3.5-4B-Coder` `42,0%` vs `Phi-4-Mini` `60,0%`) fixado em `b12144` (devido à regressão 76× de prefill do `b12969` em Turing `sm_75`); auditoria limpa de `A6` (`souls_anthropophagy` `31/31`, `0` warnings); plano [HERMES_GATEWAY_UNIFICATION_PLAN.md](file:///Z:/souls_engine/docs/planning/HERMES_GATEWAY_UNIFICATION_PLAN.md) para os 35 provedores do Hermes + `hermes model --refresh`.
7. **Paleta Semântica Wave 1A & Google 3-Rotas Plug-and-Play Wave 1B (`v0.9.8+2` — Entregue em 2026-12-15):**
   * Aplicação da paleta semântica de domínio no `DESIGN.md` / Dashboard (`Command Deck` e `Seu Dia`), além da entrega em `souls_protocol` / `souls_core` / `souls_server` das **3 Rotas Google Plug-and-Play sem CASA** (1-Clique Zero-CASA, Ponte Pessoal Apps Script 60s, Padrões Abertos `.ics`/CalDAV/IMAP), Tráfego & Deslocamento em 2 Camadas Gratuitas e YouTube, expandindo o catálogo MCP para **109 ferramentas canônicas**.

---

### MILESTONE v0.9.90: TAXONOMIA SEMÂNTICA (`PULSE ➔ FRONTIER`), DUAL-ENGINE `STRATA` & MODELO `DEEP` HÍBRIDO (`ADR-039`)

**Meta para o usuário:** *"Entender de relance para que serve cada modelo local (`Pulso`, `Utilitário`, `Ao Vivo`, `Profundo`, `Fronteira`) sem jargão de Tiers quebrados e rodar modelos profundos de 35B+ 100% privados na minha máquina em 20–26 tok/s com 1 clique."*

* **Base Empírica Validada no Silício (`2026-12-15`):** `Qwen4-35B-A3B GSQ-RCO-IQ3_XXS-abliterated` (`14,47 GiB` + PLE `Q8_0` `20,27 GiB` no NVMe) alcançou **`25,3 tok/s`** no `Strata v0.2.32` (`4,87 GB` VRAM, `11,8 GB` RAM com `STRATA_RESIDENT_HEADROOM_GIB=3`, `58,9 °C`, `23,0 tok/s` em `15,1K` tokens, `2,73×` mais rápido que `llama.cpp` b12969).
* **Execução em 5 Fases Atômicas (Onda Transversal `ADR-039` / 1 Commit por Crate):**
  1. **Fase 1 — Contratos, Runtime Inventory & Local Arena (`souls_protocol` ➔ `souls_llm_inventory` ➔ `souls_llm_local_arena`):**
     * Introduzir `ModelClass` (`Pulse`, `Utility`, `Live`, `Deep`, `Frontier` com aliases legados `0..4`), `ModelModality`, `PluginRole` e `RuntimeEngineKind`.
     * Confinar `Strata` headless em `<data_dir>/runtime/strata` (`STRATA_DATA_DIR` + `STRATA_NO_PATH=1`, fallback `%LOCALAPPDATA%\Strata`), detectar elegibilidade `Deep` (`RAM >= 24 GB`, GPU `>= 6 GB VRAM`, `>= 40 GB` livres) e estender `evaluate_runtime_ab_qualification` para o **Engine Canary Gate** (`update --check` / `update --yes` / `components rollback`).
     * Atualizar `scanner.rs` + `hermes_link.rs` para `model_manifest.json` v2, pastas `01_pulse..04_deep` + `plugins/` (mantendo fallback às pastas `tier_*`), suporte multi-shard/PLE sem duplicação no catálogo, `EngineType::StrataCuda`, `Type 5` até `32K/64K` e `ALTER TABLE` aditivos em `vault.rs`.
  2. **Fase 2 — Runtime Dual-Engine (`souls_inference_runtime`):**
     * Implementar `GpuLeaseController` unificado (`None | LlamaCpp | Strata`) com `evict()` obrigatório na troca de motor, gate triplo (`vram_free >= 4.400 MiB`, `ram_free >= 14.000 MiB`, `gpu_temp < 75°C`), `STRATA_RESIDENT_HEADROOM_GIB` dinâmico, teto de `4–6` threads CPU, `idle_unload` (`180–300 s`) e aplicação automática de `sampling_profiles` + `min_max_tokens >= 2048` com `thinking`.
  3. **Fase 3 — Roteamento, Catnap & Crítico Offline (`souls_core` ➔ `souls_model_router`):**
     * Integrar `Deep` à Cerca Local (`local_only` para `finance`/`wealth` e LLM Wiki), `Utility` ao `BurstQuotaGuard` e `Live` ao `ToolCapableGate`; habilitar `Deep` como **Crítico Offline (`\$0,00`)** no `Cognitive Catnap` (Cordis + Ralph Loop) e disparador do `Engine Canary Gate`.
  4. **Fase 4 — API REST, MoA & Interface Dual-Mode (`souls_server` + Templates SPA):**
     * Expor `/api/v1/runtime/strata/{status,install,update,rollback}`, integrar `Deep` como **Árbitro Final** no `moa_local.rs` sequencial, e atualizar `local_models.{html,js}`, `fleet_strategy.js`, `settings.js`, `subagents.js` e `i18n.js` com agrupamento humano, badges de modalidade, botão 1-clique **"Ativar Motor Profundo (Strata)"** e comparador multi-motor no Modo Avançado (`100%` XSS-free).
  5. **Fase 5 — Validação Real End-to-End no Silício:**
     * `CARGO_INCREMENTAL=0`, `cargo test --workspace`, `cargo test -p souls_server -- --test-threads=1`, alternância ao vivo `Live ➔ Deep ➔ idle_unload ➔ Live` em `:9123` e slice real do Catnap com preempção `< 1 ms`.
* **Gate de Pronto:** `souls_arena sync` + bateria real do `Qwen4-35B-A3B` (`--engine strata-cuda` e `--engine llama-cuda`) gravada no Vault + zero regressão no Modo Simples/Avançado.

---

### MILESTONE v0.9.91: HERMES SDK, SKILL `hermes-sdk`, LIMPEZA & PLUGIN UNIFICADO `souls-engine`

**Meta para o usuário:** *"O Souls aparece dentro do Hermes Desktop como um produto oficial unificado, sem lixo legado, sem jargão técnico e compatível com múltiplos perfis."*

1. **Estudo & Cristalização da Skill `hermes-sdk`:**
   * Auditar a superfície oficial do Hermes instalado (`plugins/AGENTS.md`, `apps/docs/content/en/developer-guide/plugins/index.md`, `apps/desktop/src/sdk/`, `web/src/plugins/sdk.d.ts`) e destilar o conhecimento operacional em `.agents/skills/hermes-sdk/SKILL.md`.
2. **Limpeza no Host & Correção de Provisionamento:**
   * Remover restolhos inválidos no host (`plugins/solstice/` sem manifesto) e o duplicado errado em `desktop-plugins/hermes_memory_souls/`; revisar plugins não utilizados (`qqbot`, `weixin`, etc.); corrigir `tools/install_hermes_plugins.ps1` eliminando qualquer referência a `Z:\`.
3. **Empacotamento Unificado `souls-engine` & Branding de Produto:**
   * Unificar `hermes_dashboard_souls` e `hermes_memory_souls` em um pacote único `plugins/souls-engine/` (`plugin.yaml` v2 com `label`, `kind`, `manifest_version: 2`, `requires_hermes`, versão sincronizada, `README.md` de produto, ícones oficiais e copy humana zero-jargão) contendo `__init__.py` + `desktop/plugin.js` reconciliado nativamente via `desktop_plugin_halves.py`.
   * Auditar compatibilidade multi-perfil e `plugins.isolation: host` (`hermes_home_key()`, `spawn_context_thread`, `get_secret`, zero auto-updater dentro do código do plugin em obediência à Regra #3 do catálogo oficial).
* **Gate de Pronto:** `hermes plugins validate` e `hermes plugins doctor` 100% verdes para `souls-engine`.

---

### MILESTONE v0.9.92: LEITOR VISUAL DA LLM WIKI, CONTRATOS `SOUL.md`/`AGENTS.md` + `c1` & FECHAMENTO UX/GOOGLE REAL

**Meta para o usuário:** *"Eu consigo ler e navegar toda a minha base de conhecimento aqui dentro mesmo sem Obsidian, editar regras sem travar o sistema e usar minha conta Google conectada de ponta a ponta."*

1. **Sub-Aba "Meu Conhecimento (Wiki)" no Dashboard:**
   * Leitor Markdown integrado ao cofre `Documentos\Souls Engine\LLM Wiki` (`index.md`, `log.md`, `wiki/{concepts,entities,syntheses,daily}/`) com busca instantânea, links `[[...]]` clicáveis, badge visual de proteção `<!-- human-lock -->` e botão opcional *"Abrir no Obsidian"* (complementar ao `memory-wiki` de sessões `state.db`).
2. **Contratos `SOUL.md` vs. `AGENTS.md` & Re-Assinatura `c1`:**
   * Manter `personas_hub.rs` focado em `SOUL.md` + `config.yaml` + `profile.yaml`, acoplando re-assinatura consciente do pino `c1` (`POST /api/v1/harness/pins/resign`) com Myers Diff antes de gravar `SOUL.md`.
   * Adicionar **Inspetor/Editor de Contratos de Workspace** (separado de Personas) para visualizar e editar `AGENTS.md` / `AGENTS.override.md` dos projetos abertos, integrado ao pino `c1`.
3. **Fechamento da Auditoria Visual `?studio=1` & Google Real E2E:**
   * Encerrar pendências visuais das 23 superfícies em `docs/product/UX_AUDIT_MATRIX.md` e executar teste prático completo com conta Google real autenticada nas 3 rotas da Wave 1B.
* **Gate de Pronto:** `cargo test -p souls_server -- --test-threads=1` verde, `UX_AUDIT_MATRIX.md` 100% `OK` e fluxo Google real validado.

---

### MILESTONE v0.9.93: DIETA BARE-METAL, AUDITORIA DE DEPENDÊNCIAS RUST & FATIAMENTO DE MANUTENÇÃO

**Meta para o usuário:** *"O aplicativo ficou muito mais leve para baixar e instalar, rápido para compilar e seguro contra dependências obsoletas."*

1. **Auditoria & Enxugamento Rust (`Cargo.toml` / `Cargo.lock`):**
   * Remover `tiktoken = "3.1.4"` (concluindo o ADR-011 em favor de `toktier-gigatoken-core`), centralizar `lopdf` no `[workspace.dependencies]`, substituir `tokio = { features = ["full"] }` pelas features mínimas por crate, ativar `strip = "symbols"` no `[profile.release]`, avaliar upgrade `axum 0.7` ➔ `0.8` e auditar CVEs/licenças via `cargo audit` e `cargo deny`.
2. **Sidecars SAST Sob Demanda (Redução ~174 MB do Instalador):**
   * Retirar os 4 binários SAST (`opengrep`, `biome`, `ruff`, `oxlint` em `crates/souls_anthropophagy/bin/`) do pacote base, movendo-os para download sob demanda com verificação SHA-256 quando o usuário ativar o Modo Avançado ▸ Antropofagia Digital.
3. **Fatiamento Cirúrgico de Manutenção (`souls_server`):**
   * Decompor `styles.css` (409 KB) em folhas temáticas (`tokens`, `base`, `components`, `tabs`), fatiar os maiores scripts (`local_models.js` 215 KB, `google_hub.js` 156 KB, `settings.js` 138 KB) e extrair handlers residuais de `main.rs` (426 KB) / `routes/dashboard.rs` (208 KB), preservando zero-copy `include_str!`.
* **Gate de Pronto:** `CARGO_INCREMENTAL=0`, `cargo test --workspace` + `cargo clippy --workspace --all-targets -- -D warnings` + `node --check` 100% verdes, com redução mensurada do release `.exe`.

---

### MILESTONE v0.9.94: UNIFICAÇÃO MULTI-GATEWAY HERMES (35+ PROVEDORES, `gateway_offerings` & ASSINATURAS `$0`)

**Meta para o usuário:** *"Qualquer provedor ou assinatura que eu já conectei no Hermes aparece automaticamente na Cloud Arena e nos Subagentes sem precisar reconfigurar nada."*

1. **Sincronização do Manifesto Vivo do Hermes (`souls_llm_cloud_arena`):**
   * Executar a Fase 1–2 de [HERMES_GATEWAY_UNIFICATION_PLAN.md](file:///Z:/souls_engine/docs/planning/HERMES_GATEWAY_UNIFICATION_PLAN.md): ingerir `https://hermes-agent.nousresearch.com/docs/api/model-catalog.json` (com fallbacks GitHub raw + ETag/`If-None-Match`) e consultar `/v1/models` ao vivo apenas para provedores autenticados.
2. **Tabela Relacional `gateway_offerings` & Assinaturas Marginais `$0`:**
   * Substituir colunas fixas `nous_*` / `or_*` por tabela relacional N-gateways (`gateway_offerings(canonical_id, provider_slug, prompt_price, completion_price, discount_pct, is_free, is_zdr, context_window)`), lendo passivamente em `profiles.rs` provedores e plugins de modelo (`openai-codex`, `xai-oauth`, `google` AI Ultra, `anthropic`, `deepseek`, `bedrock`, `azure-foundry`, `opencode-zen`/`go`, etc.) para habilitar rotas `$0` marginais no `ParetoBandit`.
3. **Transparência na Cloud Arena:**
   * Botão único **"Atualizar Catálogos Agora"** espelhando `hermes model --refresh`, isolando gateways sem chave e destacando *"Menor tarifa entre seus gateways conectados"*.
* **Gate de Pronto:** `cargo test -p souls_llm_cloud_arena` + `souls_model_router` + verificação de zero credenciais falsas na Cloud Arena.

---

### MILESTONE v0.9.95: SIMBIOSE PROFUNDA VIA HERMES SDK (`DelegationProvider`, RESEARCH PUSH & PONTE MOBILE)

**Meta para o usuário:** *"Os subagentes do Hermes escolhem o melhor modelo sozinhos via Souls, minhas pesquisas começam com 1 clique e aprovações urgentes chegam no meu celular."*

1. **`DelegationProvider` Nativo no Hermes (Frota Unificada Completa):**
   * Implementar `ctx.register_delegation_provider()` no plugin `souls-engine` conectando `delegate_task` diretamente à **Frota Unificada** (`ToolCapableGate` + `LocalPrivacyFence` / Cerca Local + `BurstQuotaGuard` + `ParetoBandit` + `Self-MoA`/`Deep` em `souls_model_router`), garantindo roteamento ótimo e blindagem de privacidade até nos subagentes sem depender de chamada manual a `route_subtask`.
2. **Disparador Ativo em `Deep Research` (Push 1-Clique):**
   * Evoluir `research_hub.rs` de fila passiva (*pull-only*) para acionamento ativo (disparo direto do worker Hermes ou local ao clicar **"Iniciar Missão"** no Dashboard).
3. **Ponte `Hermes Mobile` & Spike `ContextEngine`:**
   * Conectar notificações críticas do **BMAD Agent Inbox** e do **Pulso Proativo** ao plugin oficial `hermes-mobile-app-connector` (`pre_approval_request` + push).
   * Conduzir spike técnico avaliando acoplamento da compressão LEAN/CCR em `ctx.register_context_engine()`.
* **Gate de Pronto:** Delegação automática end-to-end no Hermes, missão STORM disparada do Dashboard e alerta BMAD entregue em teste real/mock controlado.

---

### MILESTONE v0.9.96: CATÁLOGO HERMES (3.068 PLUGINS) EM 3 CAMADAS & ANTROPOFAGIA DIGITAL FASE 2 ("DEEP EVOLUTION")

**Meta para o usuário:** *"Quando eu precisar de uma nova habilidade, o agente indica o plugin certo com ficha clara de segurança e instala em 1 clique; e repositórios analisados viram planos prontos para evoluir o próprio Souls."*

1. **Índice RAM do `plugin-catalog` & Instalação Assistida BMAD 1-Clique:**
   * Indexar os ~3.068 manifestos do `plugin-catalog` (priorizando os `29` `tier: official/trusted`, filtrando `platforms: windows` e respeitando *fail-closed* a kill-list `removed.yaml`).
   * Ferramenta MCP `ops.discover_hermes_plugin` gerando cartão humano no BMAD Inbox com `Disclosure`, `known_issues`, `capabilities` e `requires_env`. Após aprovação humana: `hermes plugins install --no-enable` ➔ `plugins_install_scan` ➔ formulário guiado de credenciais ➔ `enable` + `reload-plugins`.
2. **Feed do Catálogo no Radar da Antropofagia & Triângulo de Decisão:**
   * Alimentar o Radar `$0.00` de `souls_anthropophagy` com candidatos filtrados do catálogo Hermes, aplicando o **Triângulo Adotar / Integrar / Antropofagizar**.
3. **Antropofagia Fase 2 — Pipeline "Deep Analysis ➔ Evolução Contínua do Harness":**
   * Criar orquestrador `deep_evolution` em `souls_anthropophagy`: para repositórios aprovados (`ABSORB`/`CANNIBALIZE` sob Firewall SPDX), cruzar `transplantable_core` + `target_crates` contra o código vivo do Souls (`souls_ast` outline/impact + 6 Linhas Vermelhas do `AGENTS.md`).
   * Gerar automaticamente: (a) **Pacote SDD acionável** (rascunho de ADR + Spec + Plano por Crate Única + Blast Radius) ou (b) **Fibra Cordis / Skill candidata** na Quarentena do Skills Hub.
   * Botão **"Iniciar Deep Analysis de Evolução"** na Super-Tabela (95+ colunas) e nova aba no **Dossiê 360°**.
* **Gate de Pronto:** `cargo test -p souls_anthropophagy` + fluxo completo Radar ➔ Dossiê 360° ➔ Pacote SDD + recomendação BMAD de plugin validados.

---

### MILESTONE v0.9.97: MOTOR DE ATUAÇÃO REAL NA TELA (OLHOS AXTREE O(1) + MÃOS SEGURAS UIA / `cua`)

**Meta para o usuário:** *"O assistente não apenas lê a tela — ele consegue clicar, preencher e operar aplicativos Windows de ponta a ponta com segurança, sem sequestrar meu mouse."*

1. **Auditoria do Driver `computer_use/cua` Nativo do Hermes:**
   * Validar funcionamento, isolamento de cursor/foco e limites do driver built-in [`plugins/computer_use/cua`](file:///C:/Users/rosas/AppData/Local/hermes/hermes-agent/plugins/computer_use/cua/plugin.yaml) no Windows 11.
2. **Evolução Real de `ui_interact` (`souls_core::vision` + `souls_server`):**
   * Preservar o modo `hit_test` read-only atual e adicionar ações reais seguras baseadas em **Windows UIA Patterns** (`InvokePattern`, `ValuePattern`, `TogglePattern`, `ScrollPattern` — operando sem mover o cursor físico quando suportado) + fallback controlado com cancelamento instantâneo `Esc`, verificação pós-ação automática via `ui_diff` e confirmação **BMAD** obrigatória para ações destrutivas/financeiras.
3. **Registro via Hermes SDK:**
   * Expor o provedor híbrido (olhos `ui_inspect`/`ui_diff`/`ui_snapshot` + mãos UIA/`cua`) via `ctx.register_computer_use_provider()`.
* **Gate de Pronto:** Suite `souls_core` / `souls_server` + teste prático ao vivo operando janela de teste Windows 11 com `ui_diff` pós-ação e abort `Esc`.

---

### MILESTONE v0.9.98: PRIMEIRO CONTATO ("WOW") — INSTALADOR `.exe` UNIVERSAL, ONBOARDING LOCAL, BACKUP & AUTO-UPDATE

**Meta para o usuário:** *"Baixei o instalador, dei dois cliques e em ~10–15 minutos estava conversando com a minha IA local — com backup e atualização em 1 clique."*

1. **Instalador `.exe` Universal (`installer/souls_engine_setup.iss` Refeito):**
   * Caminhos 100% relativos no build (`#define SourceRoot`), remoção total de `Z:\` e `Souls_FORGE.vhdx`, instalação padrão sem exigir administrador em `%LOCALAPPDATA%\Programs\SoulsEngine` com dados em `%LOCALAPPDATA%\SoulsEngine\data`.
   * Pré-checagem humana (Windows 11 x64, 16 GB RAM, AVX2, disco livre), detecção do Hermes com oferta de instalação **1-clique** se ausente e injeção estrutural segura no `config.yaml` (com backup) + instalação do plugin unificado `souls-engine`.
   * Companion de bandeja oficializado, início automático opcional, desinstalador com opção *"Manter meus modelos e dados"* e abertura automática do painel na tela de boas-vindas.
2. **Onboarding Conversacional "WOW" no Painel Web:**
   * Boas-vindas ➔ Raio-X humano do computador ➔ Download do `llama.cpp` + Starter Pack `Live`/`Pulse` com mini-tour interativo *(preservando SLA `<= 15 min`; em PCs elegíveis `>= 24 GB RAM` + dGPU `>= 6 GB`, exibir cartão opt-in pós-onboarding **"Ativar Motor Profundo (Strata + 35B+)"** sem atrasar o primeiro boot)* ➔ Teste automático relâmpago ➔ **Conversa ao vivo 100% offline conduzida pelo próprio modelo local** (`/v1/chat/completions`, preservando `LV2`/`LV3`) coletando nome, objetivos, estilo e voz opcional ➔ Assistente Google opcional (3 Rotas Plug-and-Play sem JSON obrigatório, incluindo publicação/configuração do **OAuth Client ID oficial Zero-CASA** da Rota A para usuários terceiros, com Rota B Apps Script 60s e Rota C `.ics`/IMAP sempre disponíveis sem GCP) ➔ Hermes conectado + primeira tarefa útil ao vivo.
   * Botão opcional **"Ativar Turbo de Desempenho"** (solicita UAC pontual apenas para adicionar exclusões do Windows Defender na pasta de dados e em `souls_engine.exe`).
3. **Backup/Restore 1-Clique, Modo Seguro & Auto-Update Atômico do Daemon:**
   * Exportar/restaurar `.zip` limpo do cérebro do usuário (`VACUUM INTO` de bancos, configs, personas, LLM Wiki — excluindo GGUFs de gigabytes).
   * **Modo Seguro / Recuperação 1-Clique** no `souls_launcher` e no painel para restaurar configs/plugins problemáticos preservando 100% dos dados, LLM Wiki e modelos do usuário.
   * Atualização automática assistida pelo painel web (exclusiva do daemon nativo, fora do plugin Hermes): consulta GitHub Releases, exibe resumo humano e aplica substituição atômica (`MoveFileExW` + graceful restart) preservando dados e modelos.

---

### MILESTONE v0.9.99 *(e `v0.9.99+1`, `+2`, `+3`...)*: ALFÂNDEGA GERAL PRÉ-RC, VM LIMPA & SOAK TEST

**Meta para o usuário:** *"Tudo foi provado em um Windows 11 virgem, sem GPU dedicada e sem ferramentas de desenvolvedor, antes de chegar à versão pública."*

1. **Homologação em VM Limpa do Windows 11 (Hyper-V):**
   * Partição NTFS comercial padrão, zero `Z:\`, CPU-only (16 GB RAM), sem Hermes pré-instalado — validar cronometradamente do clique no `.exe` até a primeira tarefa útil (`<= 15 min`).
2. **Soak Test Multi-Dia & Onda de Polimentos `v0.9.99+n`:**
   * Execução contínua sob carga sintética (zero leaks de handles Win32/VRAM/RAM, zero corrupção SQLite em NTFS, preempção `< 1 ms` do Catnap, zero spam SSE).
   * Correções pontuais etiquetadas como `v0.9.99+1`, `v0.9.99+2`, ... até 100% dos gates pré-RC ficarem verdes.

---

### MILESTONE v1.0.0-rc ➔ v1.0.0 REAL: BETA PÚBLICA, ASSINATURA DIGITAL & LANÇAMENTO OFICIAL

A consagração do Souls Engine como produto público confiável em Windows 11, com base arquitetural preparada para expansão na `v1.1+`.

1. **Beta Pública (`v1.0.0-rc`) & Telemetria Opt-In Multi-Hardware:**
   * Botão **"Gerar Relatório da Minha Máquina"** na Beta Pública (anônimo, zero PII, revisável antes do envio em issue) para validar GPUs dedicadas fortes (`>= 12 GB VRAM`) e GPUs AMD/Intel reais fora da máquina de referência.
2. **Documentação Humana, Licenças, Assinatura Digital & Catálogo Hermes:**
   * `README.md` de produto, *Guia de Início em 5 Minutos*, *FAQ*, *Guia "Algo deu errado?"* e *Compromisso de Privacidade*.
   * Inventário de licenças de terceiros (`llama.cpp`, `Strata`, `opengrep`, `biome`, `ruff`, `oxlint` sob demanda e modelos Starter Pack).
   * Assinatura digital do `.exe` (**SignPath Foundation** OSS vs. **Azure Trusted Signing**) para mitigar aviso SmartScreen + pipeline reprodutível em `tools/build_souls_release.ps1` com checksums SHA-256.
   * Submissão oficial do pacote unificado `souls-engine` (pinado por SHA-40) ao `plugin-catalog` do Hermes Agent.
3. **Base Agnóstica Cross-Platform (Preparada para `v1.1+`):**
   * `souls_core::paths` preparado para resolução futura em Linux (`$XDG_DATA_HOME/souls_engine`, `systemd`, `ext4`/`btrfs`) e macOS (`~/Library/Application Support/SoulsEngine/`, `launchd`, `APFS` CoW + Metal), junto com uso real de NPU, app Google OAuth verificado (CASA Tier 2+) e tradução completa EN.

---

## 5. NOVAS IDEIAS EMERGENTES & CANDIDATOS A FUTUROS DEEP RESEARCHES

A análise dos três estudos de referência revelou padrões arquiteturais inéditos que enriquecem a visão de longo prazo do Souls Engine:

### 5.1 Ideias Emergentes Incorporadas ao Sistema
1. **The Cognitive Catnap Protocol (O Ciclo de Cochilos Cognitivos Ociosos):**
   Superação do gargalo do modelo clássico de lote noturno (esperar o computador ligado às 4h da manhã geraria um gargalo gigantesco e falhas recorrentes caso o usuário desligue a máquina). A consolidação opera em **Micro-Cochilos Ociosos**: detecta brechas naturais de inatividade do usuário ao longo do dia no Windows 11 (pausa para café, almoço, leitura estática, tela bloqueada) e executa micro-lotes fatiados de consolidação (poda e reconciliação no LadybugDB, expurgo de memórias efêmeras via Langevin Decay e calibração de skills). Se o operador mover o mouse, tocar no teclado ou enviar um prompt no Hermes, o motor interrompe o cochilo instantaneamente (*preempção de zero milissegundos*), salvando o cursor de progresso no SQLite STRICT sem qualquer impacto na fluidez do sistema.
2. **Repoless Google Jules como Offloader de Build na Nuvem:**
   Utilizar as sessões "Repoless" do Google Jules (com Gemini 3 Pro e máquinas virtuais Linux pré-equipadas com Rust, Node e Python) como um compilador serverless gratuito na nuvem para compilações pesadas ou testes extensos de crates, poupando a dGPU e a CPU física do host contra aquecimento térmico prolongado.
3. **Fatiamento MinionS na RAM via Dev Drive ReFS (`memmap2`):**
   Integrar o particionamento em blocos do protocolo MinionS diretamente com a infraestrutura de `memmap2` em Rust do Souls Engine sobre a unidade Dev Drive ReFS `Z:\`, alcançando fatiamento e ranqueamento BM25 em velocidade de memória RAM (< 1ms por megabyte de documento).
4. **Preservação de Cache de Prefixo via Injeção Efêmera em `pre_llm_call`:**
   Reforço da Linha Vermelha 2: nenhuma notificação ou telemetria em tempo real (Gmail, Calendar, Jules, VRAM) altera o system prompt. Toda a dinâmica entra efemeramente no turno do usuário ou via `prefetch()`, assegurando taxa de hit de prefix cache >95%.

### 5.2 Cadernos de "Deep Research" Estruturados para o Ecossistema

Para manter o padrão de excelência de especificação técnica e blindar o projeto contra premissas redundantes ou "slop" de mercado, foram consolidados quatro cadernos de pesquisa aprofundada com direcionamento cirúrgico para embasar as futuras implementações:

#### Deep Research 1: Grounding Visual Híbrido sob Demanda & FinOps de Visão (AXTree O(1) + Fast DXGI Snapshots para Áreas Gráficas / Canvas)
* **Contexto & Justificativa Técnica:**
  - O streaming contínuo de tela a 30 FPS (WebRTC/WebSockets contínuos) foi formalmente rechaçado como anti-padrão tóxico e desperdício de recursos: aloca continuamente tensores ou banda de rede, aquece a GPU e gera contas de centenas de dólares por dia em tokens na nuvem (ou $3,60–$7,20/h no Gemini Live).
  - O padrão oficial consolidado do Souls Engine é a **Visão Cognitiva $\mathcal{O}(1)$ via AXTree** (95% dos casos, 0 MB VRAM, 0 tokens de imagem).
  - A lacuna técnica que este caderno investiga é o **Grounding Visual Híbrido sob Demanda (On-Demand Visual Snapshot)**:
    1. *Detecção Heurística de Necessidade de Pixel:* Como o agente detecta automaticamente que a janela ativa é uma superfície gráfica (Figma, Canva, Miro, Blender, `<canvas>`, WebGL ou PDF escaneado) ou que a tarefa é de QA estético de CSS/Layout, disparando a captura sob demanda.
    2. *Captura Relâmpago DXGI em Sub-50ms:* Captura do quadro isolado via DirectX Desktop Duplication API (DXGI) direto na RAM Host (zero passagem por disco e zero alocação de VRAM).
    3. *Compressão Adaptativa em RAM:* Compressão enxuta em WebP/JPEG na CPU com corte cirúrgico da região de interesse (ROI) antes de enviar para a API de visão da LLM prescrita pelo ParetoBandit.
* **Desafio Bare-Metal & Hardware (RTX 2060m):**
  - Isolamento de handles DXGI e liberação imediata de buffers (`AcquireNextFrame` / `ReleaseFrame`) para evitar vazamento de memória WDDM.
  - Mitigação de latência: pipeline completo (detecção ➔ captura DXGI ➔ recorte ROI ➔ WebP na RAM) em menos de 60 ms.
* **Entregáveis Esperados:**
  - ADR formalizando a política de On-Demand Visual Snapshotting vs AXTree.
  - Ferramenta MCP `screen_inspect_region` e `screen_capture_canvas` consumindo 0 VRAM adicional.

#### Deep Research 2: LadybugDB High-Density Scaling & Catnap Pruning (petgraph RAM Footprint vs Mapped B-Tree sob Carga de 100k+ Nós & Langevin Decay)
* **Contexto & Justificativa Técnica:**
  - A disputa entre KùzuDB e LanceDB já foi formalmente liquidada (ADR-004): KùzuDB (C++ FFI) foi expurgado; LanceDB (`mmap` Arrow) é L3 Vetorial com 0 MB VRAM; e LadybugDB (`petgraph::DiGraph` em RAM persistido no FrankenSQLite STRICT WAL) é o Grafo Ontológico de L2.
  - A incerteza real reside na **escalabilidade e fragmentação de Heap** sob alta densidade: qual é o comportamento e a pegada de RAM do `petgraph` quando o grafo ontológico ultrapassar 100.000 nós e 500.000 arestas relacionais, geradas pela ingestão contínua de símbolos de código (Tree-sitter) e notas do Obsidian?
* **Desafio Bare-Metal & Concorrência:**
  - Evitar que o rebalanceamento de ponteiros do grafo na RAM trave as consultas de leitura do Hermes Agent.
  - Implementação da rotina de **Poda por Decaimento de Langevin e Expurgos BFS** fatiada em micro-lotes de 30 a 90 segundos durante os **Cochilos Cognitivos (*Cognitive Catnap Protocol*)**, garantindo preempção imediata (0 ms) se o usuário retomar o uso do computador.
* **Metodologia & Benchmarking Proposto:**
  - Simulação sintética de estresse gerando de 10.000 a 250.000 nós causais e medindo consumo de memória RSS no Windows 11 Dev Drive ReFS vs NTFS.
  - Avaliação de alternativas: `petgraph` puro vs estruturas em disco memory-mapped (ex: `lmdb-rkv`, `sled` ou B-Tree flat buffer) caso a RAM ultrapasse 500 MB.
* **Entregáveis Esperados:**
  - Dossiê empírico com curvas de latência BFS de 2 saltos e limite físico de nós em RAM.
  - Algoritmo de particionamento atômico e reconciliação assíncrona MPSC para o LadybugDB.

#### Deep Research 3: User-Session Daemonization, Session 0 NVML Bypass & Universal Packaging (Windows Task Scheduler vs SCM & Defender Exclusions)
> **Documento de Referência Arquitetural SSOT:**  
> 📄 [Arquitetura e Engenharia de Colorizacao de Logs para Servicos em Rust no Ambiente Windows PowerShell.md](file:///Z:/souls_engine/docs/reference/Arquitetura%20e%20Engenharia%20de%20Colorizacao%20de%20Logs%20para%20Servicos%20em%20Rust%20no%20Ambiente%20Windows%20PowerShell.md)

* **Contexto & Justificativa Técnica:**
  - O `souls_server.exe` já é um binário único headless com Graceful Shutdown em 5 fases. A discussão teórica entre UI Desktop e daemon está encerrada (ADR-001).
  - O ponto cego crítico identificado é o **Paradoxo da Isolação da Sessão 0 no Windows NT**: se o daemon for registrado cegamente como um Windows Service clássico via SCM (Service Control Manager), ele roda na Sessão 0. Na Sessão 0, o Windows 11 isola chamadas gráficas WDDM, e o driver C-FFI do NVML (NVIDIA) e o driver ACPI da ASUS (`\\.\ATKACPI` para leitura de ventiladores/potência de laptop) frequentemente retornam `ACCESS_DENIED` ou `DEVICE_NOT_FOUND`, cegando o Hardware Watchdog!
* **Desafio Bare-Metal & Governança Win32:**
  - Provar a viabilidade e estabilidade de um **Daemon de Sessão de Usuário de Alta Resiliência** (executado na Sessão 1 via Agendador de Tarefas do Windows / Task Scheduler com a flag `"Run only when user is logged on"` e reinício automático) vs um NT Service em Sessão 0 com elevação de privilégios.
  - Automação limpa e idempotente das exclusões do Windows Defender (`Add-MpPreference -ExclusionPath` e `-ExclusionProcess`) pelo instalador `setup.ps1` sem disparar alertas heurísticos do SmartScreen.
  - Padronização multiplataforma para execução como serviço sem privilégios de root (`systemd --user` no Linux e `LaunchAgents` no macOS).
* **Metodologia & Benchmarking Proposto:**
  - Testes de leitura de métricas térmicas e RPM em laptop ASUS com RTX 2060m sob Sessão 0 vs Sessão 1.
  - Validação do instalador PowerShell em máquina Windows 11 virgem sem ferramentas de desenvolvimento instaladas.
* **Entregáveis Esperados:**
  - Dossiê de arquitetura de daemonização e mitigação da Sessão 0.
  - Script universal `setup.ps1` com injeção de exclusões Defender, verificação de integridade e registro no Task Scheduler.

#### Deep Research 4: Cross-Platform Bare-Metal Storage & File-System Virtualization (NTFS vs ReFS vs APFS vs ext4 & Defender Evasion)
* **Contexto & Justificativa Técnica:**
  - **Clarificação Canônica de Produção vs Desenvolvimento:** A unidade Dev Drive ReFS (`Z:\souls_engine`) é uma infraestrutura exclusiva da máquina de desenvolvimento do Arquiteto. Em máquinas de produção de usuários finais, **o Souls Engine opera obrigatoriamente sobre NTFS comercial padrão do Windows 11** (ou ext4/btrfs no Linux, APFS no macOS). Nenhuma funcionalidade de produção pode depender ou assumir a existência de ReFS.
  - É imperativo garantir que o FrankenSQLite STRICT WAL e o LanceDB alcancem paridade de IOPS e imunidade contra bloqueios (`os error 5` / `database is locked`) em qualquer partição comercial NTFS sem exigir ReFS.
* **Desafio Bare-Metal & I/O de Baixo Nível:**
  - Compensação da ausência de Block Cloning no NTFS: adoção do comando online `VACUUM INTO 'snapshot.db'` ou hardlinks idempotentes para snapshots sem congelamento de transações.
  - Validação das diretivas de tunings do SQLite (`PRAGMA synchronous = NORMAL;`, `PRAGMA mmap_size = 268435456;`, `PRAGMA temp_store = MEMORY;`) sob rajadas de escrita no NTFS.
  - Abstração do sistema de arquivos através do módulo `souls_core::paths` respeitando convenções XDG no Linux e Library no macOS.
* **Metodologia & Benchmarking Proposto:**
  - Benchmark comparativo de throughput de leitura vetorial e inserção SQLite (10.000 transações concorrentes) em NTFS sem exclusão vs NTFS com exclusão Defender vs ReFS.
* **Entregáveis Esperados:**
  - Matriz de calibração de I/O em runtime que aplica dinamicamente os melhores PRAGMAs com base no sistema de arquivos detectado pelo motor no boot.

#### Deep Research 5: Motores de Navegação Headless em Rust (Obscura vs Moli vs BrowserOxide) & Auto-Update Atômico
* **Contexto & Justificativa Técnica:**
  - Agentes dependem historicamente de Chromium completo (Playwright/Puppeteer), consumindo 300-500 MB de RAM por aba e demorando segundos para inicializar, ou de fetch estático (Tier 0) que quebra diante de SPAs modernas (React, Vue, Next.js).
  - Investigação da nova geração de motores headless leves em Rust com V8 embutido:
    1. *Obscura (`h4ckf0r0day/obscura`):* Suporte nativo a CDP e MCP, conversão DOM para Markdown, ~70 MB binário e 30-40 MB RAM.
    2. *Moli:* Motor sem loop de renderização de 60 FPS, combinando `html5ever`, `Stylo` (Servo CSS) e `Taffy`.
    3. *BrowserOxide (`deno_core` / V8):* Foco extremo em evasão anti-bot com BoringSSL TLS e fingerprints JA4 limpos.
* **Desafio Bare-Metal & Auto-Update:**
  - **Esteira de Auto-Update no Windows sem Travar o Daemon:** O Windows NT bloqueia a exclusão ou sobrescrita de binários `.exe` em execução (`Access Denied`). Investigação da técnica canônica *Atomic Rename-to-Replace* (`MoveFileExW`): renomeia `souls_engine.exe` para `.old`, baixa `.new`, move `.new` para o nome oficial e faz graceful restart durante um *Cognitive Catnap*.
  - Gestão de ciclo de vida de sidecars: como o Souls Engine audita, baixa e atualiza binários auxiliares (como o Obscura) sem intervenção do usuário.
* **Entregáveis Esperados:**
  - ADR formalizando a escolha do motor headless leve para navegação SPA no Tier 0.
  - Módulo `souls_core::updater` com rotina atômica de auto-update e verificação criptográfica SHA-256.

#### Deep Research 6: Win32 Job Objects & Process Supervisor Bare-Metal (Eliminação de Zumbis e Contenção de Recursos)
* **Contexto & Justificativa Técnica:**
  - Agentes autônomos executam ferramentas de terminal de longa duração (`npm install`, compilações, testes, scripts Python). Quando o comando atinge timeout ou a tarefa é abortada, processos filhos órfãos frequentemente continuam rodando no Windows (`node.exe`, `python.exe`), devorando CPU e travando portas TCP.
* **Desafio Bare-Metal Win32:**
  - Encapsular cada execução de processo filho em um **Windows Job Object** (`CreateJobObjectW` via `windows-sys`).
  - Configurar a flag `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`: quando o Souls Engine fechar o handle do Job, o kernel do Windows elimina instantaneamente toda a árvore de processos filhos, garantindo **zero processos zumbis**.
  - Imposição de tetos rígidos de memória máxima e afinidade de CPU por processo executado por agentes.
* **Entregáveis Esperados:**
  - Crate ou módulo `souls_core::process_supervisor` blindando execuções de comandos locais.

#### Deep Research 7: Fatiador Colunar Zero-Copy para Dados Estruturados em RAM (CSV, Parquet, XLSX sem LLM)
* **Contexto & Justificativa Técnica:**
  - Ao analisar tabelas grandes (planilhas de 50-200 MB, CSVs pesados, logs analíticos), agentes comuns gastam milhares de tokens tentando ler linhas brutas no prompt ou falham por estouro de contexto.
* **Desafio Bare-Metal & FinOps:**
  - Motor de processamento colunar baseado em `arrow2` ou `polars` em Rust no Tier 0 determinístico.
  - O agente submete consultas analíticas estruturadas (ex: agregações, filtros e contagens) que rodam em sub-10ms na CPU com zero alocação de LLM, retornando para a LLM apenas o extrato semântico consolidado de poucas linhas.
* **Entregáveis Esperados:**
  - Ferramenta MCP `data_query_structured` para fatiamento de dados volumosos com custo zero de tokens.

#### Deep Research 8: In-Memory Headless LSP & Grafo de Símbolos Cross-File para Refatoração $\mathcal{O}(1)$
* **Contexto & Justificativa Técnica:**
  - O `souls_ast` realiza outline e slices por arquivo via Tree-sitter. Contudo, em refatorações amplas (renomear structs, alterar contratos de traits em múltiplos arquivos), agentes ainda recorrem a buscas textuais burras (`grep`), gerando alucinações e erros de compilação.
* **Desafio Bare-Metal:**
  - Construção de um índice de referências cruzadas em memória (usando o grafo L2 do LadybugDB persistido no SQLite) mapeando declarações e usos de símbolos entre todas as crates.
  - O agente consulta: *"Quem implementa este trait ou chama esta função em todo o repositório?"* e obtém a lista exata de offsets e arquivos para alteração atômica em passo único.
* **Entregáveis Esperados:**
  - Ferramenta MCP `ast_find_references` e `ast_rename_symbol_atomic`.

#### Deep Research 9: Local Session Vault & Cookies Re-Hydration para Redução de Rate-Limits e Popups
* **Contexto & Justificativa Técnica:**
  - Navegações repetidas de subagentes em sites técnicos enfrentam popups de cookies da LGPD/GDPR, banners de login e rate-limits por nova sessão.
* **Desafio Bare-Metal & Privacidade:**
  - Armazenamento criptografado de cookies de sessão legítima no SQLite STRICT (`session_vault.db`).
  - Re-hidratação transparente da sessão em memória ao visitar domínios recorrentes, pulando popups de consentimento e reduzindo fricção de rede sem comprometer credenciais sensíveis.
* **Entregáveis Esperados:**
  - Módulo `souls_core::session_vault` acoplado ao motor de navegação leve.

#### Deep Research 10: Rust-Native RLM Engine (Recursive Language Models em Rust Bare-Metal para SLMs Locais)
* **Contexto & Justificativa Técnica:**
  - SLMs locais (3B a 8B de parâmetros) sofrem de colapso cognitivo em janelas longas (>8k/16k tokens) decorrente do fenômeno *Context Rot* / *Lost-in-the-Middle*.
  - O paper do MIT CSAIL (Alex L. Zhang) propôs RLMs operando dentro de um REPL Python. Em um ambiente de sistemas bare-metal, **o Python é um gargalo desnecessário**: uma implementação em **Rust puro** é 10x a 50x mais rápida, tem zero GIL e roda com pegada de RAM minúscula.
* **Mecânica em Rust Bare-Metal:**
  - O corpus massivo (milhões de tokens de código ou logs) reside em RAM como buffers mapeados contíguos (`memmap2`).
  - O SLM raiz (*root LM*) nunca lê o texto inteiro; ele executa garras cirúrgicas:
    1. *Peeking:* Lê apenas os primeiros N bytes para inspecionar a topologia.
    2. *Grepping:* Aplica o motor DFA de regex ultrarrápido do Rust (`regex` crate) para isolar regiões de interesse em sub-milissegundo.
    3. *Partition-Map/Reduce:* Dispara chamadas recursivas paralelas para SLMs locais via pool Tokio sobre fragmentos estritos (<1.000 tokens), mantendo 98%+ de acurácia com custo ínfimo.
* **Entregáveis Esperados:**
  - Crate ou módulo `souls_core::rlm_engine` habilitando ingestão ilimitada de contexto em SLMs locais.

### 5.3 Catálogo Canônico de Ideações para o Backlog Pós-v1.0.0 (v1.1+)
Mapeadas e preservadas formalmente a partir do acervo do **Canon V7 (256 Fontes)** para estruturação e refinamento após a consolidação da versão 1.0.0:

#### 1. Governança Cognitiva & Inteligência Sistêmica Avançada
1. **ParetoBandit Primal-Dual com Multiplicador de Lagrange $\lambda_t$ Dinâmico:** Adaptação contínua e estocástica de taxas de desvio orçamentário para escalas massivas de chamadas diárias.
2. **AutoScientists & Torneios ELO (Modelo Bradley-Terry):** Torneios de debate pairwise e ranqueamento automático de hipóteses científicas e qualidade de código gerado.
3. **Logit Probing na CPU em <150 µs:** Execução exclusiva do forward-pass (prefill) em SLM leve local, inspecionando probabilidades brutas dos tokens ("Sim"/"Não") para disparar Interrupção Socrática perante alta ambiguidade sem gerar texto.
4. **Orquestração Assíncrona estilo Symphony (OpenAI Codex Spec):** Desacoplamento entre sessões interativas e o ciclo de vida de tickets em gerenciadores de estado (Linear/Kanban), com agentes gerenciando branches, rebases e CI sem alternância de terminais pelo operador.

#### 2. Saúde, Fisiologia Circadiana & Ergonomia Neuro-Inclusiva (TDAH / 2e)
5. **Variação Circadiana da Interface (Twilight Mode vs. Dawn Mode):**
   - *Twilight Mode (Noite):* Terminal acústico de áudio em fundo OLED preto absoluto (`oklch 0.12`), com purga total do espectro azul para preservar a melatonina.
   - *Dawn Mode (07:00):* Materialização visual do diário noturno em Grafo de Conhecimento com 3 classes de nós: Vermelho (Problemas), Laranja (Premissas Rompidas em *Double-Loop Learning*) e Verde (Ações Práticas na Agenda).
6. **Atraso Sintético Biomecânico (Stealth Assessment & Wu Wei):** Monitoramento passivo de digitação acelerada e cliques erráticos (marcadores de ansiedade ou hiperfoco desregulado), introduzindo um atrito intencional de 800 ms a 1.500 ms na UI para forçar a desaceleração do ritmo respiratório.
7. **Focus Rack (Limite Estrito de 5 Slots em CSS Grid 2D):** Contenção física de impulsos dopaminérgicos em perfis neurodivergentes; o sistema bloqueia visualmente a abertura de uma 6ª tarefa concorrente, exigindo arquivar ou delegar antes de acumular caos executivo.
8. **Monitoramento de Carga Alostática Vocal via eGeMAPS:** Análise de biomarcadores de voz na CPU (jitter, shimmer, flutuações de pitch e achatamento espectral), chaveando automaticamente entre Modo Sparring, Modo Descompressão e Silêncio Compassivo.
9. **Digital Twin Simulation Canvas ("Cadeira Vazia" da Gestalt em 3D):** Ensaio de conversas difíceis e mediação de conflitos interpessoais; a IA instancia o avatar da outra pessoa e executa rotação esférica de câmera em 180° (*Role-Switch*), forçando o usuário a responder sob a perspectiva do outro antes da reunião real.
10. **Âncoras de Carreira (Edgar Schein) Integradas ao Filtro Heurístico:** Mapeamento de âncoras inegociáveis do operador (como Autonomia ou Criatividade); tarefas de agentes que violem essas âncoras são sinalizadas com atrito visual antes da execução.

#### 3. Interfaces Espaciais Tácteis & GenUI de Segunda Ordem
11. **Protocolo GenUI / MCP Apps (Extensão `ext-apps` via `srcdoc` em iframe sandbox):** Geração dinâmica de mini-aplicativos interativos (gráficos, planilhas, simuladores) com comunicação bidirecional com o backend Rust via `postMessage`.
12. **World-Interaction Observer Passivo:** Captura inteligente de compromissos e tarefas mencionadas informalmente no chat comum, sugerindo inclusão no Google Calendar com 1 clique sem burocracia.
13. **Data & Spreadsheet Canvas:** Interface tabular de alta velocidade com engine de fórmulas executada em Rust/WASM, onde agentes locais higienizam grandes massas de dados estruturados.

#### 4. Segurança Militar & Finanças Descentralizadas Soberanas
14. **Jaula de Sandboxing em 3 Camadas no Windows 11:**
    - Camada 1: Scripts rápidos em Wasmtime (WASI 0.3) em <5 ms.
    - Camada 2: Binários do host confinados em Low-Privilege AppContainer (LPAC) via `windows-sys`.
    - Camada 3: Código de terceiros ou pacotes suspeitos executados em Windows Sandbox descartável (Hyper-V via `.wsb`) montado como Somente-Leitura.
15. **Sincronização Soberana P2P via Iroh (Zero-Cloud):** Sincronização direta de ponta a ponta (E2EE) entre as máquinas do usuário sem depender de servidores centrais de terceiros.
16. **Pilar de Finanças Pessoais Soberanas & Open Finance BR:** Integração local com *Actual Budget* (método de envelopes), leitura de extratos locais e telemetria de Pix via webhooks do Tasker, aliado ao *Bitcoin Research Kit (BRK)* em Rust conectado ao Bitcoin Core local.
17. **Escada Furtiva Claw Completa:** Emulação avançada de ambientes gráficos (Camoufox, Xvfb virtual e Tesseract OCR) para raspagens de extrema complexidade com resolução de desafios WAF de borda. *(Nota de atualização 2026-12-15: o plugin oficial `camofox` do catálogo do Hermes já cobre este fluxo via Via A — Adotar sob BMAD 1-clique na `v0.9.96`, evitando manter Camoufox em Rust.)*

---

## 6. MAPA DE DEPENDÊNCIAS & ORDEM CRÍTICA DE EXECUÇÃO (DAG)

Para assegurar uma esteira de entrega limpa e sem regressões (em estrita obediência à Regra da Crate Única por Turno):

```mermaid
flowchart TD
    v050["v0.5.0: Base Consolidada (UI Modular + SSOT Rust)"]
    subgraph M060 ["Milestone v0.6.0 — CONCLUÍDO (Governança Visual & Agentes)"]
        SkillsHub["Skills Hub & Forge (souls_server)"]
        Personas["Hermes Personas & Governance Inspector (souls_server)"]
    end

    subgraph M070 ["Milestone v0.7.x — CONCLUÍDO (Cognição & Gateway Universal)"]
        DeepResearch["Deep Research Nativo (Tier 0-3 / MinionS / IterResearch)"]
        MultiCloud["Universal Cloud Dispatch Gateway (DeepSeek, Groq, Bedrock)"]
    end

    subgraph M080 ["Milestone v0.8.x — CONCLUÍDO (Streaming PDF, Gateways & AXTree)"]
        PDFStreaming["Streaming PDF & Strict WAL (souls_memory)"]
        AgentCLIs["Gateways Globais & CLIs Agênticas (agy, claude, codex)"]
        AXTreeVision["Visão Cognitiva O(1) via AXTree (LEAN 71% / 0 MB VRAM)"]
    end

    subgraph M090 ["Milestone v0.9.0 — CONCLUÍDO (Maturidade & Cockpit de Evolução)"]
        HardwareAgno["Dynamic NVML & Hardware Agnostic"]
        MultiCloud16["Unificação dos 16 Provedores Canônicos"]
        PersonalPulse["Cockpit de Evolução Pessoal & Zero Placebos"]
    end

    subgraph M091 ["Milestone v0.9.1 — CONCLUÍDO (Precision Dark UI & SVG Icons)"]
        PrecisionUI["Topbar 6 Pilares + Command Palette Ctrl+K"]
        SvgTokens["80 Ícones SVG + Tokens OKLCH + Purga Inline Styles"]
        ClsAutoSave["CLS=0 + Auto-Save 400ms + Lab Drawers"]
    end

    subgraph M092 ["Milestone v0.9.2 — CONCLUÍDO (Google Personal & Life Hub)"]
        GoogleLife["Híbrido Seguro (Workspace, Tasks/Obsidian, Routes v2, People, YouTube)"]
        NLMDashboard["Gemini Notebooks UI (22+ RPCs Wiz + Player HTTP Range) & Gems API"]
        BmadInbox["BMAD Agent Inbox (Myers Diff + Gravity Lock + Taint Guard + 80 MCP Tools)"]
    end

    subgraph M0921 ["Milestone v0.9.2.1 — CONCLUÍDO (Proatividade, Apps Script, Forms & MinionS)"]
        PulseProactive["Pulso Multi-Cadência 5m/10m/15m + Quiet Hours + Hermes Prefetch"]
        AppsScriptForms["Apps Script 24/7 + Forms + Chat Workspace + OAuth Incremental"]
        MinionsAutoSync["MinionS Deep Analyze (Cache SHA-256) + Drive Auto-Sync + 85 MCP Tools"]
    end

    subgraph M0922 ["Milestone v0.9.2.2 — CONCLUÍDO (Alfândega Hermes + Cloud Arena 2.0 + FinOps)"]
        HermesCustoms["Alfândega Hermes (Slugs Canônicos + Sessões + MoA + Favoritos)"]
        CloudArena2["Cloud Arena 2.0 (:free + Sem Colisão + Pareto Dinâmico)"]
        HermesFinops["Ledger FinOps Real (state.db -> hermes_usage_ledger)"]
    end

    subgraph M093 ["Milestone v0.9.3 — CONCLUÍDO (Percepção Multimodal Híbrida & Rapport Polivagal)"]
        HybridVision["AXTree O(1) + On-Demand SoM/SHA-256 + Qwen2.5-VL Watchdog"]
        SovereignAudio["Áudio Soberano CPU (0 MB VRAM) + /v1/audio/* + Rapport Polivagal"]
    end

    subgraph M094 ["Milestone v0.9.4 — CONCLUÍDO (Souls Evolutive Harness)"]
        CordisKernel["DeepSeek Cordis Reversible Microkernel"]
        CatnapProtocol["The Cognitive Catnap Protocol (0ms Preempt)"]
        ShadowProbing["Tombstones JIT + WeEvolve ELO + Ralph Loop"]
    end

    subgraph M095 ["Milestone v0.9.5 — CONCLUÍDO (Souls Anthropophagy)"]
        Anthropophagy["Souls Anthropophagy (11 Blobs + 4 SAST + SPDX)"]
        GlassWindow["Super-Tabela SPA (80+ Colunas + Dossiê 360°)"]
        DeepAnalysis["Switchboard 19ª Skill + Ponte L2 + _donor/ Extinto"]
    end

    subgraph M096 ["Milestone v0.9.6 — CONCLUÍDO (Fundação Modo Produto)"]
        PathsWave["souls_core::paths + Gate Zero Z:"]
        NtfsAdaptive["NTFS Adaptativo + Quitação BUGs/A1-A10"]
        PublicTemplates["Separação Conteúdo Pessoal + ADR-038"]
    end

    subgraph M097 ["Milestone v0.9.7 — CONCLUÍDO (Silício Universal)"]
        Profiler2["Profiler 2.0 (CUDA + Vulkan + CPU + NPU Info)"]
        LlamaAuto["Gerenciador llama.cpp + Starter Packs + Governor"]
    end

    subgraph M098 ["Milestone v0.9.8 — CONCLUÍDO (Cara de Produto + Wave 1A/1B)"]
        HermesNativeUI["Modo Simples/Avançado + Redesign Hermes-Native"]
        AuditMatrix["Matriz UX + Cloud Arena + Google 3-Rotas (109 Tools)"]
    end

    subgraph M0990_M0999 ["Trilha Atômica Pré-RC (v0.9.90 -> v0.9.99)"]
        U90["v0.9.90: Taxonomia Pulse->Frontier + Strata Dual-Engine + Deep"]
        U91["v0.9.91: Skill hermes-sdk + Plugin Unificado souls-engine"]
        U92["v0.9.92: Leitor LLM Wiki + c1/AGENTS.md + Google E2E"]
        U93["v0.9.93: Dieta Rust/Deps + SAST On-Demand + Fatiamento UI"]
        U94["v0.9.94: Unificação Multi-Gateway Hermes (35+ Provedores)"]
        U95["v0.9.95: DelegationProvider + Research Push + Mobile"]
        U96["v0.9.96: Catálogo 3k BMAD + Antropofagia Fase 2 Evolution"]
        U97["v0.9.97: Motor Atuação Real na Tela (UIA Patterns + CUA)"]
        U98["v0.9.98: Instalador .exe + Onboard WOW + Backup + Auto-Update"]
        U99["v0.9.99 (+n): VM Win11 Limpa + Soak Test + Alfândega Pré-RC"]
        U90 --> U91 --> U92 --> U93 --> U94 --> U95 --> U96 --> U97 --> U98 --> U99
    end

    subgraph M100 ["Milestone v1.0.0-rc -> v1.0.0 (Lançamento Público)"]
        SoakBeta["Beta Pública (Relatório Anônimo Multi-HW)"]
        ReleaseV1["Assinatura, Licenças, Docs & Catálogo Hermes"]
        SoakBeta --> ReleaseV1
    end

    v050 --> SkillsHub
    v050 --> Personas
    SkillsHub --> DeepResearch
    Personas --> MultiCloud
    DeepResearch --> PDFStreaming
    MultiCloud --> AgentCLIs
    PDFStreaming --> AXTreeVision
    AXTreeVision --> HardwareAgno
    HardwareAgno --> MultiCloud16
    MultiCloud16 --> PersonalPulse
    PersonalPulse --> PrecisionUI
    PrecisionUI --> SvgTokens
    SvgTokens --> ClsAutoSave
    ClsAutoSave --> GoogleLife
    GoogleLife --> NLMDashboard
    NLMDashboard --> BmadInbox
    BmadInbox --> PulseProactive
    PulseProactive --> AppsScriptForms
    AppsScriptForms --> MinionsAutoSync
    MinionsAutoSync --> HermesCustoms
    HermesCustoms --> CloudArena2
    CloudArena2 --> HermesFinops
    HermesFinops --> HybridVision
    HybridVision --> SovereignAudio
    SovereignAudio --> CordisKernel
    CordisKernel --> CatnapProtocol
    CatnapProtocol --> ShadowProbing
    ShadowProbing --> Anthropophagy
    Anthropophagy --> GlassWindow
    GlassWindow --> DeepAnalysis
    DeepAnalysis --> PathsWave
    PathsWave --> NtfsAdaptive
    NtfsAdaptive --> PublicTemplates
    PublicTemplates --> Profiler2
    Profiler2 --> LlamaAuto
    LlamaAuto --> HermesNativeUI
    HermesNativeUI --> AuditMatrix
    AuditMatrix --> U90
    U99 --> SoakBeta
```

---

## 7. DEFINITION OF DONE (DoD) PARA A VERSÃO 1.0 REAL

O Souls Engine só será declarado na versão **1.0.0 Real** quando atender cumulativamente a:
1. **Instalador Zero-Atrito:** Instalação completa em VM limpa do Windows 11 (NTFS padrão, sem `Z:`, sem Hermes pré-instalado), sem editar manualmente nenhum arquivo JSON/YAML/TOML.
2. **Auto-Adaptação de Silício Comprovada:** Execução estável comprovada em:
   - VM limpa CPU-only (16 GB RAM, testada internamente);
   - Máquina de referência homologada (RTX 2060m 6 GB + 32 GB RAM);
   - **≥ 3 relatórios reais da Beta Pública** cobrindo GPUs distintas (incluindo ≥ 1 AMD ou Intel e ≥ 1 GPU com ≥ 12 GB VRAM).
3. **UX & Dados 100% Auditados:** Todas as 23 superfícies marcadas como `OK` nas 4 dimensões de `docs/product/UX_AUDIT_MATRIX.md`, Leitor Visual da LLM Wiki ativo, colisão de janela no Hermes Desktop eliminada e zero jargão técnico na superfície do Modo Simples.
4. **Onboarding "WOW" Cronometrado:** Do clique no `.exe` até completar a primeira tarefa útil conversando com a IA local em ≤ 15 minutos numa conexão de 50 Mbps.
5. **Isolamento de Memória & Privacidade:** Zero vazamento de PII de saúde/finanças para provedores de nuvem (atestado pelo `PiiRedactor` e testes E2E) e zero dados pessoais do Arquiteto no pacote distribuível.
6. **Qualidade & Higiene de Build:** Zero `Z:` em código de produção (gate automático verde), `cargo test --workspace`, `cargo test -p souls_server -- --test-threads=1` e `cargo clippy` limpos, com suíte crítica cobrindo cada uma das 11 crates.
7. **Plugin Unificado & Certificação Hermes:** Pacote único `souls-engine` 100% verde em `hermes plugins validate` e `hermes plugins doctor`, compatível com multi-perfil e `plugins.isolation: host`, e estritamente sem código de auto-updater dentro do plugin.
8. **Dieta de Distribuição, Segurança de Dependências & Backup:** `strip = "symbols"` ativo no release, `tiktoken` removido (ADR-011 concluído), `cargo audit`/`cargo deny` limpos, sidecars SAST (~174 MB) provisionados sob demanda e Backup/Restore `.zip` em 1 clique validado.
