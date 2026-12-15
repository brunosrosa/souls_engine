# Matriz de Auditoria UX & Produto — Milestone v0.9.8 ("Monolith Noir Vivo")

> **Estado:** Consolidado após rollout em produção (`crates/souls_server`) e verificação em daemon vivo (`127.0.0.1:9123` / `localhost:9123`).
> **Commits da entrega de código (`main`):**
> - `3c53c3e` — `feat(v0.9.8): port Monolith Noir Vivo foundation, Soul Voice API, and favorites/recents model picker`
> - `4fe4220` — `feat(v0.9.8): audit Cloud Arena FinOps math, Fold-1 density, and synced favorites/recents`
> - `150a0de` — `feat(v0.9.8): redesign Minha Vida, Aprovações, Pesquisa and Cadernos in Monolith Noir Vivo`
> - `948474d` — `feat(v0.9.8): harmonize Settings, Connections and Advanced Lab surfaces to Monolith Noir Vivo`
> - `ed078df` — `fix(v0.9.8): paginate Cloud Arena table, guard disconnected Google tasks 401, and polish Settings identity pills`
> - `29b255a` — `fix(v0.9.8): enforce tab-scoped and visibility-aware SSE lifecycle to prevent HTTP/1.1 pool exhaustion`
> - `8a77a0a` — `docs(v0.9.8): record Architect UX polish laws (2-line stacking, alive badges, Studio browse mode)`
> - `db2b4c8` — `feat(cloud-arena): ingest Nous dynamic discounts (pricing.original), OpenRouter ZDR/open-weight metadata, and expanded benchmarks/labs`
> - `32ce4a6` — `feat(v0.9.8): resolve all 18 Home Studio pins, add Cloud Arena Deals/ZDR/labs, Command Tab autocomplete, and single animated mode toggle`

---

## 1. Resumo da Verificação Executada

- **Suíte Rust & Linter (`crates/souls_server`):**
  - `cargo test -p souls_llm_cloud_arena` -> **18 passed, 0 failed** (`7` unitários + `11` integração, incluindo `test_extract_pricing_parses_nous_original_discount_pct` e `test_migrations_and_deals_zdr_persistence`) + `clippy -- -D warnings` **0 warnings**.
  - `cargo test -p souls_server -- --test-threads=1` -> **137 passed, 0 failed, 0 ignored** + `cargo clippy -p souls_server --all-targets -- -D warnings` -> **0 warnings**.
  - `node --check` validado nos scripts editados (`core_nav.js`, `dashboard.js`, `telemetry.js`, `home.js`, `google_hub.js`, `research_hub.js`) + checagem de finais de linha `LF` sem BOM.
- **Binário Release & Daemon Vivo:**
  - `cargo build --release -p souls_server --bin souls_server` (`target\x86_64-pc-windows-msvc\release\souls_server.exe`, `173.074.432` bytes), implantado em `%LOCALAPPDATA%\SoulsEngine\souls_server.exe` e `souls_engine.exe`.
  - Endpoints verificados ao vivo:
    - `GET /health`: `status = "healthy"`, `gpu_temp_c` dinâmica via NVML, `vram_usable_mb = 5294` (`6144 - 850` WDDM).
    - `GET /api/v1/system/soul-voice`: `status = "success"`, saudação pessoal derivada passivamente de `USER.md`, 3 linhas determinísticas por tom (`parceiro`, `direto`, `calmo`) + suporte opcional a SLM em CPU AVX2 (`0 MB VRAM`, `-ngl 0`).
    - `GET /api/v1/cloud/finops`: `periods.projection_basis = "last_30d"`, `projected_monthly_run_rate_usd = 53.942692813600004`, evitando subestimação por semana esparsa (`run_rate_7d_usd = 5.099` com apenas 1 sessão em 7d) e alinhando estimativas mensais de tokens à mesma base.
    - `GET /api/v1/cloud/champions`: retornando campeões válidos por perfil (`executive`, `coding`, etc.) sem `NaN`/`Infinity`.
- **Verificação no Navegador Real (`1440×900`, subagente `browser`):**
  - Na passagem final em `http://localhost:9123/` (alternado de `http://127.0.0.1:9123/` devido a abas legadas pré-existentes no perfil compartilhado ocupando o pool de `127.0.0.1`, motivando inclusive o fix `29b255a` de ciclo de vida SSE por aba/visibilidade):
    - **Erros de console JS:** `0`
    - **Exceções `pageerror`:** `0`
    - **Respostas HTTP `>= 400`:** `0` (eliminado o `401` em `/api/v1/google/tasks` quando desconectado)
  - **Observação honesta de escopo:**
    - As vistas principais do fluxo diário, os 18 pinos do Arquiteto, o Estúdio `?studio=1` e o chaveamento Essencial/Avançado possuem evidência visual direta via screenshots em `1440×900` (`v098_live_01`..`07` e `v098_pin_01`..`05`).
    - Fluxo conectado autenticado do Google Workspace/OAuth (com conta real logada) e calibrações pesadas de longo curso (`A4`/`A8`) permanecem fora da execução automatizada desta auditoria e são registrados como pendentes de validação interativa pelo operador.
    - No Model Picker (`v098_pin_03`), a busca em `limit=500` agora fixa sempre o modelo ativo atual (`tencent/hy4`), mostra o Top 3 mais usado real (`1675x`, `256x`, `209x`) e lista as `7` ofertas dinâmicas da Nous (`-80%` / `-90%`) com selos `ZDR`.
    - Na Cloud Arena (`v098_pin_04`), o catálogo ao vivo validou `396` modelos (`7` Ofertas, `245` ZDR sem retenção de dados, `160` Pesos Abertos) com badges de laboratórios coloridos (`TENCENT`, `UPSTAGE`, `GOOGLE`, etc.).

---

## 2. Legenda das 4 Dimensões Auditadas

1. **D1 — Verdade Matemática & Backend:** Consistência de cálculos, projeções, preços, scores, guardas contra `401`/null e persistência em estado real.
2. **D2 — Clareza Humana & Zero Jargão:** Títulos, subtítulos e CTAs em PT-BR claro no Modo Simples; detalhes de engenharia encapsulados em popovers `(i)` (`home-info-btn`) ou `<details class="lab-drawer">`.
3. **D3 — Craft Visual ("Monolith Noir Vivo" + Hermes-Native):** Superfície obsidiana OKLCH, hairlines especulares, botões `#FAFAFA`, responsividade Dobra 1 (`1440×900`), Modo `Vivo` / `Sóbrio` (2e/TDAH), e área segura embarcada.
4. **D4 — Verificação no Daemon Vivo:** Checagem real em binário compilado (`http://127.0.0.1:9123` / `http://localhost:9123`), cobertura de testes/HTTP e/ou captura visual em navegador.

---

## 3. Matriz das 14 Abas Principais

| # | Aba (`DOM ID`) | Modo | D1 — Verdade & Backend | D2 — Clareza & Zero Jargão | D3 — Craft Visual | D4 — Daemon Vivo (Observado) |
|---|---|---|---|---|---|---|
| 1 | **Início** (`#tab-overview`) | Simples | `soul-voice` API + `system/pulse` + `SSE` térmico real (`_soulsTempHistory`) + Command Deck (`Capturar` em *Seu Dia* + `Perguntar` L3 inline via `/api/v1/memory/recall` + `Planejar` preview + YouTube `/api/v1/google/youtube/transcript` + Mic `/api/v1/audio/transcribe`) + *Seu Dia* Local-First (`local_tasks`/`local_events` + clima opt-in Open-Meteo `$0`) + `Prontos p/ troca` clicáveis + `deltaX = 0px` em `Dia/Mês/Ano` | Saudação pessoal, modos semânticos (`Capturar / Perguntar / Planejar`), 2 chips dinâmicos reais, popovers `(i)` limpos, zero jargão e modal `Fechar o dia em 3 min` | Sistema Cromático Semântico Global (`.card-icon`, `.home-ico-tile`, `.pillar-subnav-btn`, `.item-amber`/`item-sky`), `.grid-2x2` estrito `2×2` mesmo em `2240×1000` (`708px`×2 cols) e área segura Hermes `1280×800` | **`v098p2_01..04`** (`140/140` testes Rust, `0` warnings Clippy, `0` erros console/pageerror/HTTP >= 400; `Cofre L3 (5 resultados)` inline, `deltaX = 0px` em `#btn-finops-month`) |
| 2 | **Minha Vida** (`#tab-google-hub`) | Simples | Guarda em `loadGoogleTasks()` impede `401` quando desconectado; SSE `/api/v1/google/events/stream` fechado ao sair da aba | Linguagem humana orientando conexão em 1 clique; `(i)` explicativo no cabeçalho | Hero compacto, barra de 4 sub-vistas alinhada, estado desconectado claro sem alarme falso | **Screenshot `03`** + `0` erros HTTP `401` (`briefing`, `accounts`, `pulse`, `events/stream` = `200`); **pendente:** fluxo com conta OAuth real logada |
| 3 | **Central de Aprovações** (`#tab-agent-inbox`) | Simples (subnav/badge) | Contagem `#pill-agent-inbox` e listagem de aprovações pendentes reais (`google_hub.inbox.list`) | Redação humana orientada à revisão antes do envio (`Equilibrado`), zero termos de protocolo na superfície | Badge discreto na sidebar inferior, cards contrastados em Monolith Noir | Verificada transição por clique em `#pill-agent-inbox` (`Pendentes: 0`) sem erros |
| 4 | **Voz & Visão** (`#tab-multimodal`) | Simples (subnav) | Endpoints de áudio/visão preservados; zero exibição de valores fixos falsos | Removido jargão técnico (`0 MB de vídeo` humanizado) e adicionado `(i)` explicativo | Hero `.card-hero.multimodal-hub-hero` harmonizado em OKLCH e tokens compartilhados | Coberta por `test_v093_multimodal_vision_audio_and_hermes_voice_customs` e integridade de templates; **pendente:** captura visual dedicada |
| 5 | **Pesquisa Profunda** (`#tab-research`) | Simples | `/api/v1/research/stream` aberto somente quando `#tab-research` está ativa e fechado ao sair ou ocultar aba | Removido termo `STORM` do Modo Simples; `.research-prompt-deck` com exemplos rápidos e estimativa clara de custo | Card `.research-prompt-deck` integrado ao padrão Monolith Noir + estimativa destacada | **Screenshot `04`** + `0` erros console/HTTP; **pendente:** execução de missão completa ao vivo |
| 6 | **Meus Cadernos** (`#tab-gemini-notebooks`) | Simples (subnav Pesquisa) | Integração MCP NotebookLM preservada | Busca instantânea `#nb-gallery-search` (`filterNotebooksGallery`), título humano + popover `(i)` | Cards `.nb-gallery-card` em gradiente Monolith Noir com hairline especular | Coberta por validação JS (`node --check google_hub.js`) e `cargo test`; **pendente:** screenshot com cadernos sincronizados |
| 7 | **Meus Modelos** (`#tab-local`) | Simples | `compute_monthly_projection_summary()` usa `projection_basis = "last_30d"` (`$53.94/mês`); `Prontos` e `★ Favoritos` sincronizados com `souls.cloud_favorites`; paginação 40 + `"Mostrar mais 60"` elimina travamento do renderer; `disconnectDownloadsSSE()` libera HTTP/1.1 | Subtítulos humanos, badge `"Gratuitos ($0)"`, `(i)` de FinOps, remoção de menção fixa a GPU específica no painel Hub | Dobra 1 compacta (`cloud-fold1-banner`, `cloud-finops-compact`, Pódio + tabela visíveis), estrelas `★` alinhadas | **Screenshot `05`** (`40` linhas iniciais de `312`, `"Mostrar mais 60"`, `Favoritos (1)` sincronizado, `$53.94 / mês` verificado via HTTP e DOM); **pendente:** calibração pesada `A4`/`A8` |
| 8 | **Configurações** (`#tab-settings`) | Simples (4) / Avançado (9) | Persistência real de `souls_config.toml` + sincronia em tempo real (`localStorage` + `souls:motion-change`) entre Home e Settings | Badge `Preferências`, descrições humanas para as 4 sub-abas simples, `(i)` único alinhado | Sidebar obsidiana, pílulas `.soul-tone-pills`/`.soul-tone-btn` estilizadas, inputs OKLCH | **Screenshot `06`** confirmando 4 sub-abas no Modo Simples e 9 no Modo Avançado |
| 9 | **Referências** (`#tab-anthropophagy`) | Avançado (Lab) | SSE `/api/v1/anthropophagy/stream` desconectado ao sair; pipeline e licenças intactos | Cabeçalho claro com botão `(i)` explicando absorção de repositórios + aprovação explícita | `.anthro-subnav` e cards alinhados ao Monolith Noir Vivo | Coberta por `test_v095_alfandega_*` e integridade UI; visível no menu Lab (`Screenshot 07`) |
| 10 | **Personalidades** (`#tab-personas`) | Avançado (Lab) | Preserva soberania de `SOUL.md` / `USER.md` e templates públicos genéricos | KPI `Seus Assistentes` com `(i)` explicativo | `.skills-kpi-card` e `.personas-cards-grid .card` harmonizados em OKLCH | Coberta por `personas_hub::tests::*`; visível no menu Lab (`Screenshot 07`) |
| 11 | **Habilidades & MCP** (`#tab-skills`) | Avançado (Lab) | Catálogo local, Marketplace e Switchboard preservados sem alteração de contrato | KPI `Minhas Habilidades` com `(i)` explicativo em PT-BR claro | `.skills-kpi-card` em Monolith Noir com ícones em squircle | Coberta por `skills_hub::tests::*`; visível no menu Lab (`Screenshot 07`) |
| 12 | **Auto-Aprendizado** (`#tab-evolutive-harness`) | Avançado (Lab) | Catnap, Cordis, Tombstones e pinagem SHA-256 intactos | Cabeçalho humanizado com `(i)` explicando recuperação de memórias substituídas e regras protegidas | Hero `.card-hero.multimodal-hub-hero` e grid `mm-grid-2` harmonizados | Coberta por `test_v094_evolutive_harness_*`; visível no menu Lab (`Screenshot 07`) |
| 13 | **Subagentes** (`#tab-subagents`) | Avançado (Lab) | Sessões Pareto, handoffs e matriz de roteamento preservados | Cabeçalho com `(i)` explicando despacho em segundo plano sem poluir o chat principal | Hero e stat-boxes alinhados ao sistema Monolith Noir | Coberta por `test_subagent_lifecycle_*`; visível no menu Lab (`Screenshot 07`) |
| 14 | **Conexões & CLIs** (`#tab-connections`) | Avançado (Lab) / CTA Google | Ordem canônica (`#clis-grid` -> `#google-gv2-section` -> `#providers-grid`) e validação OAuth2 preservadas | Cabeçalho humanizado com `(i)` sobre chaves criptografadas e onboarding 1-clique | `.conn-step-card` e heróis alinhados em OKLCH | Coberta por `test_v092_google_accounts_*` e `test_milestone_v092_*`; visível no menu Lab (`Screenshot 07`) |

---

## 4. Matriz das 9 Sub-Abas de Configurações

| # | Sub-Aba (`DOM ID`) | Modo | D1 — Verdade & Backend | D2 — Clareza & Zero Jargão | D3 — Craft Visual | D4 — Verificação |
|---|---|---|---|---|---|---|
| 15 | **Assistente & Identidade** (`#subtab-brain`) | Simples | Card `#settings-soul-identity-card` sincroniza `#cfg-soul-nickname`, `#cfg-soul-tone` e `#cfg-soul-motion` em tempo real com o popover do Início | Rótulo da sidebar humanizado (`Assistente & Identidade`); removidos `delegate_task`, `Best Value ROI` e `(i)` duplicado | Pílulas `.soul-tone-pills`/`.soul-tone-btn` estilizadas e `.card-title-inline` alinhado | **Screenshot `06`** confirmado em `1440×900` |
| 16 | **Roteador Inteligente** (`#subtab-router`) | Avançado | Parâmetros ParetoBandit e priors persistidos em TOML | Marcada com `data-advanced-only="true"`, isolada do Modo Simples | Herda `.form-control`, `.form-select` e `.card` Monolith Noir | Visível ao alternar para Avançado (`Step G`); `cargo test` verde |
| 17 | **Raciocínio & Modo Socrático** (`#subtab-reasoning`) | Avançado | Thinking budget e limiares de entropia mantidos | Isolada com `data-advanced-only="true"` no Modo Avançado | Inputs/selects harmonizados em OKLCH | Visível ao alternar para Avançado (`Step G`); `cargo test` verde |
| 18 | **Memória de Longo Prazo** (`#subtab-memory`) | Simples | Contadores reais (`#metric-memory-*`, `#metric-ladybug-*`) intactos | Título humanizado (`Memória de Longo Prazo & Conexões`), subtítulo claro + `(i)` explicativo | Cards KPI e controles em superfície Monolith Noir | Verificada em templates + `cargo test` (preservando texto exato de contrato no Início) |
| 19 | **Cofre de Conhecimentos** (`#subtab-obsidian`) | Simples | Configs `raw/` -> `wiki/` e privacidade preservadas | Título humanizado (`Cofre de Notas & Wiki Pessoal (Obsidian)`) + `(i)`; `"Somente leitura protegida"` | Cards clicáveis e inputs harmonizados | Coberta por `llm_wiki_bridge::tests::*` e `cargo test` |
| 20 | **Aceleração Local** (`#subtab-finops`) | Simples | Teto WDDM derivado de `/health.hardware` e métricas térmicas NVML intactas | Título humanizado (`Aceleração Local & Proteção do Hardware`), sem jargões técnicos na dobra visível + `(i)` | Tiles e sliders em Monolith Noir | Coberta por `test_finops_limits_cache_returns_consistent_snapshot` |
| 21 | **Segurança & Espaço de Trabalho** (`#subtab-sandbox`) | Avançado | Confinamento léxico e guardrails de sandbox intactos | Isolada com `data-advanced-only="true"` no Modo Avançado | Inputs e cards harmonizados via tokens globais | Visível ao alternar para Avançado (`Step G`); testes de contenção verdes |
| 22 | **Ferramentas & Permissões MCP** (`#subtab-tools`) | Avançado | Governança MCP (desabilitação persistida e schemas) intacta | Isolada com `data-advanced-only="true"` no Modo Avançado | Controles `.form-control`/`.card` em Monolith Noir | Coberta por `test_t11_mcp_governance_disables_tool_and_persists` |
| 23 | **Configuração Avançada (TOML)** (`#subtab-raw`) | Avançado | Leitura/escrita validada de `souls_config.toml` | Isolada com `data-advanced-only="true"` no Modo Avançado | Editor com `.form-control` e fundo obsidiano escuro | Visível ao alternar para Avançado (`Step G`); `cargo test` verde |

---

## 5. Artefatos Visuais Standalone Capturados (1440×900)

1. `v098_live_01_inicio.png` — Início (Modo Simples), Hero com Soul Voice, Command Deck Vivo, Seu Dia e telemetria real (Eco Ring / Constellation / Thermal Trace).
2. `v098_live_02_model_picker_favs.png` — Modal Escolher Assistente Padrão com aba `★ Favoritos 1`, estrela ativa e scrollbar escura.
3. `v098_live_03_minha_vida_aprovacoes.png` — Minha Vida com conta Google desconectada limpa e zero erros `401`.
4. `v098_live_04_pesquisa.png` — Pesquisa Profunda com `.research-prompt-deck` e estimativa de custo.
5. `v098_live_05_cloud_arena_fold1.png` — Cloud Arena Dobra 1 com FinOps corrigido (`$53.94 / mês`, base 30d), filtro `Favoritos (1)` sincronizado e tabela paginada em 40 linhas.
6. `v098_live_06_configuracoes.png` — Configurações (Modo Simples: 4 sub-abas), badge `Preferências`, card `Identidade & Movimento do Soul` com pílulas estilizadas e único `(i)` alinhado.
7. `v098_live_07_modo_avancado.png` — Modo Avançado com grupo `Laboratório` expandido na sidebar e subnav contextual no Início.
8. `v098_pin_01_inicio_studio_nav.png` — Início com `?studio=1` em modo `Navegar` padrão (`Alt+Clique` p/ pinos), botão único `Essencial`, `0 pendências` espaçado e legenda `5 brutas`.
9. `v098_pin_02_cmd_autocomplete.png` — Autocomplete por `Tab` + lista interativa em modo `Comandos`.
10. `v098_pin_03_picker_ofertas_top3.png` — Model Picker com Top 3 mais usados reais, `tencent/hy4` fixado e aba `🔥 Ofertas (7)`.
11. `v098_pin_04_cloud_arena_ofertas_zdr.png` — Cloud Arena filtrada em `Ofertas (7)` com `Sem Retenção (ZDR) (245)`, `Pesos Abertos (160)` e cores de laboratórios.
12. `v098_pin_05_avancado_fold2_2lines.png` — Modo Avançado (`btn-ui-mode-toggle.is-advanced`) e Dobra 2 empilhada em 2 linhas sem quebra por `•`.
13. `v098_final_01_inicio_picker_free.png` — Picker do Início em `🎁 Gratuitos 98` (98 modelos `$0` ordenados por score, tabs sem clipping com `Meu PC ($0)` íntegro).
14. `v098_final_02_cloud_arena_raiox.png` — Cloud Arena filtrada (`Gratuitos ($0)` + `Sem Retenção ZDR`) com modal **Raio-X do Score** aberto (benchmarks, tarifas reais, gateways e privacidade).
15. `v098_final_03_studio_v2_multitab.png` — `?studio=1` (Estúdio v2) multi-aba com pinos em `overview` e `local › installed` persistidos após `F5` e navegação automática pelo dock.
16. `v098_final_04_embed_hermes_1280.png` — Contexto embarcado `?embed=hermes&wcoRight=152` em `1280×800` com `Abrir fora ↗`, reserva limpa do WCO e chips vivos `7 ofertas · até -90%` e `98 gratuitos ($0)`.
17. `v098_final_05_abas_secundarias.png` — Aba `Habilidades & MCP` hidratada (`96` habilidades), stacks de 2 linhas, `(i)` alinhado na mesma linha e popover `PC livre (i)` (`HostResourceGovernor`) aberto.

---

## 6. Backlog Consolidado de Fechamento `v0.9.8` & Trilha `v0.9.8+1/+2`

> **Registro Permanente Entre Sessões (Aprovado no `/grill-me` em 2026-12-13):**
> Este inventário garante que nenhuma melhoria solicitada pelo Arquiteto ou dívida técnica mapeada se perca após compactações ou transições entre milestones.

### 6.1 Bloco A — Fechamento Estrutural da Milestone `v0.9.8` (CONCLUÍDO — Commits `7632e5b`, `042aaad`, `aa8c831`, `83c7519`, `18d3f48`, `2c46df3`, `bd1e382`)
1. **Modularização JS de `dashboard.js` (`ADR-012`) — CONCLUÍDO (`83c7519`):** monólito de ~11.583 linhas fatiado em 5 módulos de domínio (`dashboard.js`, `local_models.js`, `cloud_arena.js`, `settings.js`, `subagents.js`) via `include_str!`.
2. **Base Estrutural `i18n` (`pt-BR` ➔ `en`) — CONCLUÍDO (`18d3f48`):** `scripts/i18n.js` expandido para ~130+ chaves (Shell/Sidebar, Topbar, Modo Essencial/Avançado, Card do Assistente, Model Picker, Cloud Arena + Raio-X, Saúde do PC e cabeçalhos de Configurações) + `applySoulsI18n()`.
3. **Hermes Desktop Embarcado (`adapters/hermes_dashboard_souls/plugin.js` + CSS) — CONCLUÍDO (`aa8c831`, `18d3f48`):**
   - Faixa invisível `-webkit-app-region: drag` reduzida de `48px` para borda segura de `6px` + correção `rem` ➔ `px` em `--window-controls-right`;
   - Ícone da sidebar trocado para o **Fantasminha Soul** SVG no rail lateral de plugins;
   - Área segura `?embed=hermes&wcoRight=152` validada ao vivo em `1280×800` e `1440×900` sem colisões (`0` erros de console / `0` HTTP `>= 400`).
4. **Visão de Superfícies & Passe Uniforme UX — CONCLUÍDO (`18d3f48`, `bd1e382`):** aplicada Lei das 2 Linhas (`.kpi-sub-stack`), badges vivos `.has-pending`, alinhamento horizontal `(i)` em `.skills-kpi-label`, popovers `(i)` humanos em abas secundárias e popover explicativo do `HostResourceGovernor` em `#pc-health-popover`.
5. **Fix `last_task_at` em `routes/dashboard.rs` — CONCLUÍDO (`83c7519`):** normalização de timestamps legados Unix `i64` (segundos/ms) e ISO-8601 em `sub_agent_sessions`.
6. **Calibrações `A4` & `A8` (`souls_llm_local_arena`) — CÓDIGO & TESTES CONCLUÍDOS (`042aaad`, `27/27` verdes, compilado em `souls_arena.exe 0.9.8`):**
   - `A4`: rubricas granulares `Type 2` (HardEval) implementadas e cobertas por testes unitários.
   - `A8`: telemetria `gpu_util_before_pct`, `gpu_temp_before_c`, `gpu_temp_after_c`, `host_under_load` + `HOST_BUSY_WARNING` (`>= 25%` GPU / `>= 65°C`) implementada e testada. Execução ao vivo em GPU adiada honestamente porque o compositor/navegadores no desktop mantiveram a GPU em `23%–34%` (acima da trava limpa `< 25%`).
7. **Bump Formal `0.9.8` & Build Release Duplo — CONCLUÍDO (`2c46df3` + deploy `0.9.8`):** `Cargo.toml` em `0.9.8`, `clippy --workspace --all-targets -- -D warnings` (`0` warnings nas 11 crates), testes das 11 crates verdes (`souls_server` `138/138` com `--test-threads=1`) e binários `souls_server.exe`, `souls_engine.exe` e `souls_arena.exe` implantados em `%LOCALAPPDATA%\SoulsEngine\`.

### 6.2 Bloco B — Refinamentos de Produto & Estúdio v2 (`v0.9.8` CONCLUÍDO + Trilha `+1/+2`)
1. **Estúdio UI v2 (`?studio=1` / `studio_overlay.js`) — CONCLUÍDO (`83c7519`, `bd1e382`):** contexto completo (`tab`, `subtab`, `modal` apenas quando visível, `ui_mode`), `MutationObserver`, auto-save `souls.studio_draft_v2` resistente a `F5` e navegação ao clicar no pino. Pronto para as rodadas iterativas **`v0.9.8+1`, `+2`, ...** aba-a-aba.
2. **Filtro Fácil `Gratuitos ($0)` + Chip Vivo + Transparência `Raio-X do Score` — CONCLUÍDO (`18d3f48`, `bd1e382`):**
   - Aba dedicada **`🎁 Gratuitos`** no Picker do Início + chips vivos clicáveis (`7 ofertas · até -90%`, `98 gratuitos ($0)`) com cache instantâneo;
   - Filtros combináveis (`Sem Retenção ZDR`, `Pesos Abertos`, `Sem Moderação`) + modal **`Raio-X do Score`** na Cloud Arena.
3. **Regra Permanente ("Documentação Oficial Primeiro") — CONCLUÍDO (`7632e5b`):** registrada em `.agents/skills/souls-product-craft/SKILL.md`.

### 6.3 Bloco C — Dívidas Técnicas Pré-`v1.0` Preservadas (Fora desta Rodada)
- **`A6` (`souls_anthropophagy`):** auditoria verificada na `v0.9.8+1` (`clippy` 0 warnings, `31/31` testes verdes, fiação MCP/REST íntegra); manifestos higienizados (`19253ce`).
- **Atualização futura `llama.cpp` além de `b12969`:** `b12969` foi qualificado em GPU ociosa (`4037,8 pp / 136,66 tg` em `LFM3-1.7B` e `2350,49 pp / 90,54 tg` em `Hermes-3-3B`); `b13269` foi rejeitado por travamento sob `-fa auto` na RTX 2060m `sm_75`. Modelos com tensor customizado/fork (`dspark-32K`, `aion`, `dory`) seguem aguardando suporte upstream/fork compatível.
- **Google OAuth Plug-and-Play & Dívidas Registradas para Continuidade (`v0.9.8+3 ➔ v1.0.0`):** fluxo BYO `client_secret.json` e 3-Rotas Zero-CASA/Apps Script 60s/ICS concluídos no código; permanecem abertos: **(1)** revisão humana `?studio=1` nas superfícies `[02]`, `[07]` e `[14]` (já com QA técnico da Wave 4) além de `[03]..[06]`, `[08]..[13]` e `[15]..[23]`, **(2)** publicação de OAuth Client ID oficial Zero-CASA antes da `v1.0.0`, **(3)** bump SemVer dos `Cargo.toml` (`0.9.8+1` ➔ `0.9.8+3`/`0.9.9`), e **(4)** ensaio ao vivo opcional dos modos secundários (MoA `Dual-Silicon`/`Sequencial`, Apps Script Bridge em conta real e TomTom Live com chave real).

---

## 7. Fechamento Alfândega Geral `v0.9.8+1` & Checklist Oficial das 23 Superfícies (`?studio=1`)

- **Hardening & Performance entregues pré-revisão 1x1:**
  - SQL do Cloud Arena (`/api/v1/cloud/models`) otimizado via CTEs indexados (`67,6 ms` warm / `114,9 ms` cold vs `2,33 s` anterior) com paridade exata (`396` modelos, `1` gratuito no Nous Portal, `14` no OpenRouter, `7` ofertas, `0` vazamentos de meta-routers).
  - Vitrine `.cloud-spotlight-strip` corrigida para 3 colunas em 1 linha (`minmax(215px, 1fr)`, `v098_p1_04_cloud_3col_xss_clean.png`).
  - `99/99` manipuladores inline com `${...}` em todos os 12 scripts JS migrados para delegação `data-*` segura contra XSS (`test_zero_inline_onclick_template_interpolation` ativo).
  - Gate A/B determinístico `evaluate_runtime_ab_qualification` integrado em `souls_llm_inventory`.

### Checklist para a Sessão Dedicada de Revisão Aba-a-Aba (`?studio=1` antes da `v0.9.9`)

Marque cada superfície após inspeção visual + funcional + JSON de pinos/reordenação no Estúdio `?studio=1`:

- [x] **01.** Início (`#tab-overview`) — Revisão fina final & UX Command Deck (`v0.9.8+2` / Onda 1A + Polimento Pin #2 `Fechar dia`/`Minha Vida` em Onda 1B + Card Unificado **Frota Ativa** & Picker Gemini Free/Paid na Onda 2A; validação e correção de contenção `minmax(0, 1fr)` / filtro Copilot `env:GITHUB_TOKEN` na Wave 4: `v098p3_01`, `v098p3_02`, `v098p3_07`)
- [ ] **02.** Minha Vida (`#tab-google-hub`) — *(evolução técnica + QA Wave 4 OK; aguarda revisão humana `?studio=1` do Arquiteto)* (`Hoje | 3 Dias | Semana`, Deslocamento 2 Camadas Waze/Maps/TomTom, Busca YouTube `$0`, aviso PT-BR e snippet Gmail limpo: `v098p3_03`, `v098p3_03b`)
- [ ] **03.** Central de Aprovações (`#tab-agent-inbox`) — Gravity Lock & Myers Diff
- [ ] **04.** Voz & Visão (`#tab-multimodal`) — Áudio PT-BR & AXTree/SoM
- [ ] **05.** Pesquisa Profunda (`#tab-research`) — Nova Missão, Missões Ativas, Biblioteca & Qualidade
- [ ] **06.** Meus Cadernos (`#tab-gemini-notebooks`) — Galeria & Player Range
- [ ] **07.** Meus Modelos (`#tab-local`) — *(evolução técnica + QA Wave 4 OK; aguarda revisão humana `?studio=1` do Arquiteto)* (Local Silicon Arena, Starter Pack, Cloud Arena, FinOps & **Frota & Estratégia** com 11 Auxiliares, `souls/auto-worker`, `Plano B` e **Compositor Visual MoA** validado ao vivo na RTX 2060m: `v098p3_05`, `v098p3_05b`, `v098p3_06`)
- [ ] **08.** Configurações (`#tab-settings`) — Fluxo macro Simples (4) vs Avançado (9)
- [ ] **09.** Referências (`#tab-anthropophagy`) — Super-Tabela & Dossiê 360° (Modo Avançado)
- [ ] **10.** Personalidades (`#tab-personas`) — Galeria, Bancada & Guardião (Modo Avançado)
- [ ] **11.** Habilidades & MCP (`#tab-skills`) — Catálogo, Quarentena, Forge (Modo Avançado)
- [ ] **12.** Auto-Aprendizado (`#tab-evolutive-harness`) — Catnap, Cordis, Tombstones (Modo Avançado)
- [ ] **13.** Subagentes (`#tab-subagents`) — Fila, Handoffs & Matriz (Modo Avançado)
- [ ] **14.** Contas & Conexões (`#tab-connections`) — *(evolução técnica + QA Wave 4 OK; aguarda revisão humana `?studio=1` do Arquiteto)* (Assistente 3 Rotas Zero-CASA/Apps Script 60s/ICS + TomTom `$0`, zero jargão em opções NotebookLM: `v098p3_04`)
- [ ] **15.** Sub-aba Assistente & Identidade (`#subtab-brain`)
- [ ] **16.** Sub-aba Roteador Inteligente (`#subtab-router`, Avançado)
- [ ] **17.** Sub-aba Raciocínio & Modo Socrático (`#subtab-reasoning`, Avançado)
- [ ] **18.** Sub-aba Memória de Longo Prazo (`#subtab-memory`)
- [ ] **19.** Sub-aba Cofre de Conhecimentos (`#subtab-obsidian`)
- [ ] **20.** Sub-aba Aceleração Local (`#subtab-finops`)
- [ ] **21.** Sub-aba Segurança & Espaço de Trabalho (`#subtab-sandbox`, Avançado)
- [ ] **22.** Sub-aba Ferramentas & Permissões MCP (`#subtab-tools`, Avançado)
- [ ] **23.** Sub-aba Configuração Avançada TOML (`#subtab-raw`, Avançado)

### Evidências Standalone Wave 4 (`v098p3_*` em `1600×960` e `1280×860` embed)
1. `v098p3_01_inicio_frota_ativa.png` — `[01]` Início pós-Wave 4 (Frota Ativa, sem pílula fantasma Copilot, `Seu Dia` com gap de `20px` antes da coluna direita).
2. `v098p3_02_inicio_gemini_picker.png` — `#home-model-picker-modal` na aba Gemini com barra `Plano Gratuito` / `Plano Pago`.
3. `v098p3_03_minha_vida_3rotas.png` — `[02]` Minha Vida (`Hoje | 3 Dias | Semana`, Deslocamento 2 camadas, zero jargão de env vars).
4. `v098p3_03b_minha_vida_youtube.png` — `[02]` Rotina & Ferramentas (Triagem Gmail sem envelope cru + Google Tasks).
5. `v098p3_04_conexoes_google_tomtom.png` — `[14]` Contas & Conexões (Wizard Google 3 Rotas + TomTom `$0`).
6. `v098p3_05_frota_estrategia_moa.png` — `[07]` Meus Modelos ➔ `Frota & Estratégia` (`Plano B` e `Roteamento de Subagentes`).
7. `v098p3_05b_moa_composer.png` — `[07]` `Frota & Estratégia` rolada exibindo Grupos Auxiliares e Compositor Visual MoA.
8. `v098p3_06_frota_optimize_modal.png` — Modal `#fleet-optimize-modal` (`Otimizar Tudo com Arena`) com diff humanizado e fechamento `Escape`.
9. `v098p3_07_embed_hermes_1280.png` — Modo embarcado Hermes (`1280×860`, `?embed=hermes&wcoRight=152`, folga WCO `188px >= 152px`, linha única em `Orquestrador · Brain Model`, botão `+` 100% visível).
