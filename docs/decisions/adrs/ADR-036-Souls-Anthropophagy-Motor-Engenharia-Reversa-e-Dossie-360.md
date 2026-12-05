# ADR-036: Souls Anthropophagy — Motor Soberano de Engenharia Reversa, SAST Estático, 3 Lentes e Dossiê 360° (`v0.9.5`)

> **STATUS:** `ACCEPTED & IMPLEMENTED` (`v0.9.5`)
> **DATA:** 2026-12-03
> **CRATES DIRETAMENTE REGIDAS:** `souls_protocol` (`anthropophagy.rs`), `souls_anthropophagy` (`radar`, `harvester`, `blob_quality`, `distiller`, `swarm`, `synthesizer`, `runner`, `store`, `sgr`, `canon`, `config`), `souls_memory` (`anthropophagy_bridge.rs`), `souls_server` (`anthropophagy_hub.rs`, `routes/anthropophagy.rs`, `mcp/tools_anthropophagy.rs`, `templates/tabs/anthropophagy.html`, `templates/scripts/anthropophagy.js`)
> **RELAÇÃO COM ADRs ANTERIORES:** `ADR-004` (Termodinâmica VRAM / WDDM), `ADR-005` (Dev Drive ReFS), `ADR-009` (Master Brain & FinOps), `ADR-010` (Topologia de 11 Crates), `ADR-012` (SPA Single-Binary Modular), `ADR-026` (Switchboard MCP), `ADR-034` (Cognitive Catnap).

---

## 1. Contexto e Problema

Durante as ondas anteriores do Souls Engine, o acervo legado em `_donor/` acumulava scripts Python/PowerShell soltos (`audit_blob_quality.py`, `extract_audit_blobs.py`, etc.) e fluxos manuais centrados em planilhas externas para investigar repositórios open-source e extrair algoritmos compatíveis com a arquitetura bare-metal em Rust/Tokio. Esse modelo fragmentado sofria de três problemas crônicos:
1. Falta de isolamento estrutural de licenças SPDX antes de extrair ou promover código (`CopyleftViral` vs `Restrictive` vs `Permissive`).
2. Alto desperdício de tokens ao analisar repositórios inteiros sem fatiamento sintático prévio nem pré-voo de custos FinOps.
3. Ausência de uma máquina de estados explícita com portões humanos (HITL) unificada ao Web Dashboard SPA e ao Hipocampo L2 (`OrganVault` + `epistemic_memories` + `LadybugDB`).

## 2. Decisão Arquitetural (`v0.9.5`)

Consolidamos 100% da esteira de engenharia reversa na crate canônica **`souls_anthropophagy`** e encerramos definitivamente o código legado em `_donor/`:

1. **Banco Isolado FrankenSQLite STRICT WAL (`Z:\souls_engine\.souls_data\db\souls_anthropophagy.db`):**
   - 10 tabelas `STRICT` (`anthropophagy_repos`, `anthropophagy_blobs`, `anthropophagy_essences`, `anthropophagy_packages`, `anthropophagy_debates`, `anthropophagy_solutions`, `anthropophagy_justifications`, `anthropophagy_solution_history`, `anthropophagy_runs`, `anthropophagy_deep_components`), índice FTS5 (`anthropophagy_solutions_fts` com triggers sincronizados) e 3 views (`vw_action_matrix`, `vw_quarantine_radar`, `vw_ecosystem_topology`).
   - Separado fisicamente de `souls_memory.db`; dados promovidos chegam ao Hipocampo L2 apenas mediante aprovação explícita humana via `souls_memory::anthropophagy_bridge`.

2. **Pipeline de 5 Estágios com 2 Portões Humanos (`HITL`):**
   - **Estágio 1 — Radar GitHub (`$0.00`):** Metadados via API GitHub + ETag (`If-None-Match` / HTTP `304`), resolução de versão e **parser recursivo descendente SPDX** (`classify_spdx_license` com suporte a parênteses, `WITH`, precedência `AND > OR`).
   - **Estágio 2 — Triagem Inicial (`Scout`) -> Portão 1 (`TriagedAwaitingHitl`):** Classificação preliminar do propósito (`RepoKind`: `CodeRepo`, `SkillLibrary`, `ContentRepo`) antes de clonar ou gastar tokens profundos.
   - **Estágio 3 — Harvester Estático Zero-Execução:** Shallow clone em workspace isolado gerido por `WindowsJobGuard` (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`), construção dos **11 recortes canônicos** (`CANONICAL_BLOB_TYPES`, `blob_01_promessa_readme`..`blob_11_ux_contracts`) com avaliador nativo 0–100 (`blob_quality.rs`) e **4 analisadores SAST locais** (`opengrep`, `biome`, `ruff`, `oxlint` com exclusões `SEMGREP_SCAN_EXCLUDES` e pacotes `blob_06_security.yml`, `soda-*.yaml`, `official-semgrep-rules/*`, `trailofbits-community`).
   - **Estágio 4 — Destilação & Debate Dialético 3 Lentes (`Product/UX`, `Architecture`, `Operations`):** Desidratação econômica em essências (`_essence_NN_*`) e síntese comparativa sob 3 pacotes contextuais (`A`, `B`, `C`).
   - **Estágio 5 — Sintetizador SGR (5 Blocos) & Veredito (`ReadyForHitlDecision`) -> Portão 2:** Gera veredito executivo, ouro a extrair, 16 eixos qualitativos com `justifications_json`, notas derivadas ponderadas por `ScoringWeightsDto`, guarda **Anti-Homogenização** e **Embargo** automático (`EmbargoStatus::Embargoed`).

3. **Firewall de Licenças SPDX (`Permissive` vs `CopyleftViral` / `Restrictive` / `Unknown`):**
   - Repositórios sob `CopyleftViral` (`GPL`, `AGPL`, `SSPL`, etc.), `Restrictive` ou `Unknown` (fail-closed per `ADR-037`) sofrem bloqueio de absorção direta de código no Bloco 5 do Sintetizador (`AbsorbConcept` / `Concept`) e na ponte de promoção (`souls_memory::anthropophagy_bridge`), permitindo apenas referências conceituais reimplementadas (clean-room).

4. **Controle FinOps, Matriz de 7 Slots e Micro-Fatia Catnap (`$0.00`):**
   - Pré-voo obrigatório com estimativa por estágio (`estimate_batch_cost`, custo `$0.00` para `ExplicitLocal`/`AgenticCli` e parada no Portão 1) e teto por lote (`max_batch_cost_usd`) aplicado também no meio do processamento (`ensure_paid_allowed()`).
   - Micro-fatia `anthropophagy_drift_check` acoplada ao `Cognitive Catnap Protocol` verificando novas versões online via GitHub ETag sem custo de LLM.

5. **Superfície MCP, Switchboard & 7º Pilar SPA (`Antropofagia Digital`):**
   - **5 ferramentas MCP** sob revelação progressiva (`namespace: "anthropophagy"`, elevando o catálogo total para **104 ferramentas** = 8 Nível 0 + 96 progressivas) + **19ª skill** (`souls-anthropophagy`) no Two-Stage Switchboard.
   - **7º Pilar no Web Dashboard SPA** (`#tab-anthropophagy`) com Super-Tabela personalizável (80+ colunas), Triagem Relâmpago por atalhos de teclado, Comparador lado a lado (2–4 repos), Dossiê 360° em 8 abas, fila em tempo real via SSE e exportação CSV/Markdown.

6. **Descomissionamento do `_donor/`:**
   - Todo o acervo legado em `Z:\souls_engine\_donor\`, scripts legados de `docs/runtime/scripts/` e binário obsoleto `mcp-google-*.exe` foram removidos permanentemente após a auditoria **Alfândega Geral** (`Turnos A..G`).

## 3. Consequências

- **Positivas:** Elimina 100% dos scripts externos em Python, isola riscos de licença por contrato de tipo e validações em múltiplas camadas (parser SPDX -> sintetizador -> portão HITL -> ponte L2 -> UI), reduz drasticamente tokens por repositório e entrega curadoria humana fluida (zero-jargão).
- **Invariantes:** `crates/souls_anthropophagy` depende apenas de `souls_protocol`, `souls_core` e `souls_ast` (sem dependência circular com `souls_memory`), e os 4 binários SAST + diretório `semgrep/` devem ser empacotados em `%LOCALAPPDATA%\SoulsEngine\anthropophagy\` pelos scripts de build e instalação.
