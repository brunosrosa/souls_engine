---
name: souls-anthropophagy
description: >-
  Opera o Motor de Antropofagia Digital (pipeline de 5 estágios, 2 portões HITL, firewall SPDX
  fail-closed, estimativa FinOps e promoção ao Hipocampo L2) nas 11 crates do Souls Engine.
  Usar ao enfileirar repositórios GitHub, consultar dossiês ou disparar estágios.
  Não usar para refatoração rotineira de crates existentes nem tarefas Google/Obsidian.
version: "0.9.6"
author: "Souls Engine Team"
license: "MIT"
tags: ["anthropophagy", "antropofagia", "github", "radar", "harvester", "dossier", "sgr", "finops", "v0.9.5"]
---

# Souls Anthropophagy — Motor Soberano de Antropofagia Digital (`v0.9.5`)

## When to Use

Acione este playbook e suas 5 ferramentas canônicas via `tool_dispatch` sempre que o usuário ou fluxo agêntico precisar:
- Enfileirar repositórios GitHub ou slugs `owner/repo` para avaliação estrutural (`anthropophagy_enqueue`).
- Consultar a Super-Tabela via busca FTS5, views pré-configuradas ou filtros de status/licença (`anthropophagy_query`).
- Inspecionar o veredito, explicabilidade de score, riscos e artefatos de um repositório sem desperdiçar tokens (`anthropophagy_get_dossier`).
- Estimar custo FinOps antes de executar um lote e disparar estágios do pipeline em segundo plano (`anthropophagy_run_stage`).
- Promover uma solução aprovada ao Hipocampo L2 (`OrganVault`, memória `STABLE` FTS5 e grafo `LadybugDB`) (`anthropophagy_promote_to_memory`).

## Procedure

### 1. Descoberta Progressiva (`ADR-036` / `Boot Level 0 Intacto`)
- As 5 ferramentas de Antropofagia vivem sob `namespace: "anthropophagy"` com `is_level_0: false` (catálogo total de **104** ferramentas: 8 Boot Nível 0 + 96 progressivas).
- Descubra esquemas sob demanda com `tool_search(namespace="anthropophagy")` ou invoque diretamente via `tool_dispatch(tool="anthropophagy_...", arguments={...})`.

### 2. Fluxo Operacional de 5 Estágios + 2 Portões HITL
1. **Enfileiramento & Radar ETag (`$0.00`):** Use `anthropophagy_enqueue` informando `urls` ou `raw_urls_text`, `batch_id`, `user_tags` e `intake_context_note` (*"Por que salvei este repositório?"*). Ative `auto_radar: true` para resolver licença SPDX, stars e versão sem gastar LLM.
2. **Pré-Voo FinOps Obrigatório:** Antes de iniciar `up_to_triage`, `up_to_harvest`, `up_to_swarm`, `full_to_verdict` ou `re_run_stage_only`, execute primeiro:
   `tool_dispatch(tool="anthropophagy_run_stage", arguments={"target_stage": "full_to_verdict", "batch_id": "...", "estimate_only": true})`
   Informe ao menos um escopo (`project_names`, `batch_id`, `status_filter`) ou `all_eligible: true`, e só dispare com `estimate_only: false` se o custo estimado estiver dentro de `max_batch_cost_usd` (`max_concurrency` limitado a `1..=8`).
3. **Consulta Econômica & Dossiê 360°:**
   - Use `anthropophagy_query` com `compact: true` (padrão) e `limit: 25` antes de abrir dossiês individuais. Ao filtrar por `terminal_classification`, utilize `SCREAMING_SNAKE_CASE` (ex.: `STACK_CORE_PLAN_A1`, `ABSORB_CONCEPT`).
   - Use `anthropophagy_get_dossier` mantendo `include_blobs: false`, `include_essences: false`, `include_debate: false` e `include_history: false` por padrão; habilite-os (ou `include_markdown: true`) apenas quando precisar desses anexos completos.
4. **Check de Drift `$0.00` em Ócio (`Catnap`):** Para verificar atualizações de versão via GitHub ETag em repositórios já analisados sem custo LLM, utilize:
   `tool_dispatch(tool="harness_catnap_pulse", arguments={"slice_kind": "anthropophagy_drift_check", "force_manual": true})`
5. **Promoção ao Hipocampo L2:** Após conclusão da Síntese (`analyzed_at` preenchido) e decisão humana positiva no Dashboard (`Antropofagia`), cristalize o conhecimento com:
   `tool_dispatch(tool="anthropophagy_promote_to_memory", arguments={"project_name": "owner/repo", "include_epistemic": true})`
   (o retorno vem em `structuredContent.report`; soluções pendentes, rejeitadas ou embargadas são bloqueadas salvo `force: true`, e o Firewall SPDX fail-closed bloqueia geração de órgãos de código para `CopyleftViral`, `Restrictive` e `Unknown` per `ADR-037`).

## Guardrails & Pitfalls

1. **Firewall de Licenças SPDX (`CopyleftViral`, `Restrictive` e `Unknown`):** Repositórios sob `AGPL`, `GPL`, `SSPL`, licenças restritivas/proprietárias ou licença não identificada (`Unknown`) avançam até o Portão HITL 1 com alerta explícito e **nunca** devem ter código copiado ou transplantado — apenas estudados conceitualmente como referência (`InspirationReference`).
2. **Isolamento de Storage & Zero Proxy:** O estado reside exclusivamente no caminho resolvido por `souls_core::paths::anthropophagy_db_path()` (ex.: `.souls_data/db/souls_anthropophagy.db` em dev ou diretório padrão do SO em produção; separado de `souls_memory.db` — nunca hardcode letra de drive).
3. **Economia Estrita de Contexto (`Sem Upfront Dump` / `Source-Side Dehydration`):** Nunca solicite `include_blobs: true` ou `compact: false` em consultas exploratórias; inspecione primeiro `blob_summaries` e `score_breakdown`. Ao editar código em `souls_anthropophagy`, use `outline`/`symbol` e consulte [`crate-index.md`](../souls-code-surgeon/references/crate-index.md) e [`rust-patterns.md`](../souls-code-surgeon/references/rust-patterns.md).
4. **Soberania HITL:** Apenas a operação humana no Dashboard (ou decisão explícita autorizada) aprova a transição dos portões HITL 1 (`triaged_awaiting_hitl`) e HITL 2 (`ready_for_hitl_decision`).

## Verification

- Confirme via `tool_search(namespace="anthropophagy")` que exatamente 5 ferramentas são retornadas.
- Confirme estimativa determinística com `anthropophagy_run_stage(estimate_only=true)` antes de lotes reais.
- Confirme `organ_id` não vazio e `ladybug_edges_created` após `anthropophagy_promote_to_memory`.
