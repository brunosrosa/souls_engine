---
type: engineering_log
title: HERMES — Bugs, Feedbacks & Uso Indevido do Souls Engine
tags: [souls_engine, bugs, feedback, orquestracao, padrao]
last_updated: 2026-11-29
reviewed: false
temporal_status: active_canonical
---

# HERMES — Bugs, Feedbacks & Uso Indevido do Souls Engine

> **PADRÃO (Bruno, 2026-11-26)** — sempre que surgir **bug, melhoria, uso inadequado,
> achado de orquestração ou lição de uso diário** do Souls Engine, **APENDAR** neste
> arquivo com: `ID` · data · **evidência medida** (comando + saída real) · classificação
> · impacto · proposta · status. **NUNCA sobrescrever**. É log de engenharia (não é
> `AGENTS.md` nem `SOUL.md`): registrar não exige ASK FIRST, mas **mudanças de contrato
> continuam ASK FIRST**. Fica ao lado do ROADMAP canônico
> `docs/planning/roadmap/SOULS_ENGINE_ROADMAP_NEXT_DELIVERIES.md`.
>
> **Redação**: este repositório caminha para **distribuição pública (v1.0.0)** —
> **nunca** colar conta/e-mail, cookies, CSRF, tokens ou PII. Usar `[REDACTED]`.

## Estado medido do engine em 2026-11-26

`/health`: `healthy` · `0.9.4+3` · uptime 3.402 s · `sqlite_status: ok` ·
VRAM **1.290 / 6.144 MB** (**4.854 MB livre**) · GPU **48 °C** · zona **Nominal** ·
`barrier_phi 0.0`. **14 arquivos `.gguf`** em `%USERPROFILE%\llm_local_models`
(13 modelos + 1 `mmproj`): Qwen2.5-Coder-0.5B, Qwen2.5-VL-3B, Arch-Function-Chat-3B,
Hermes-3-Llama-3.2-3B, Hy-MT2-7B, Nemotron-3-Nano-4B, Phi-4-mini,
**qwen3.5-4b-agentic-coder-v4** (pinado), Qwen3.5-4B-Uncensored, Temper-1-1.5B,
xLAM-2-1B-fc-r, SmolLM2-135M, SmolLM2-360m. Grafo: **37 nós / 49 arestas**.

---

## BUG-001 — `mem_search` / `SELECT name` → `-32000 InternalEnginePanic` (2026-11-26)

- **Evidência**: `sqlite_query` com `SELECT name FROM ladybug_nodes` e `mem_search`
  retornam `-32000 InternalEnginePanic`. A coluna correta é **`canonical_name`**;
  `SELECT canonical_name FROM ladybug_nodes` retorna os 37 nomes normalmente.
- **Impacto**: queries ingênuas derrubam a chamada; workaround não é óbvio.
- **Proposta**: corrigir `souls_memory` (ou expor `name` como alias/view), cobrir com
  teste de regressão e documentar o esquema canônico em `docs/contracts/`.
- **Status**: **REGISTRADO / NÃO CORRIGIDO** (fora do cofre; bug do engine).

## BUG-002 — `raw/inbox/` do ADR-030 contradiz `AGENTS.md` §3 NEVER (2026-11-26)

- **Evidência**: `ADR-030...md:39` e `ROADMAP...md:465` dizem que
  `google_tasks(action="quick_capture")` / `POST /api/v1/google/quick-capture`
  grava notas Markdown **diretamente em `raw/inbox/`** do cofre. Código medido:
  `crates/souls_core/src/google_bridge/life.rs:165-166` (`raw_inbox_dir`,
  `quick_capture_to_obsidian`) e `oauth.rs:664`. Por outro lado,
  **`AGENTS.md:48-49`** (emenda validada por Bruno) proíbe **"Modificar, mover,
  apagar OU CRIAR qualquer arquivo/diretório dentro de `raw/`"** e fixa a porta de
  ingresso como **`staging/inbox/`**. `raw/inbox/` **não existe** no cofre hoje.
- **Impacto**: no primeiro Quick Capture real, o engine **viola o contrato do cofre**.
  É uma contradição entre documento de decisão e contrato imutável, não um erro de
  execução desta sessão.
- **Proposta**: redirecionar `raw_inbox_dir` para `staging/inbox/` **ou** emendar o
  `AGENTS.md` com exceção explícita e registrada (ASK FIRST). Alinhar ADR-030,
  ROADMAP e `docs/contracts/MCP_TOOL_CONTRACTS.md` na mesma revisão.
- **Status**: **REGISTRADO / DECISÃO PENDENTE (ASK FIRST)**.

## FEEDBACK-001 — **Zero inferência local** apesar de 14 GGUF e 4.854 MB de VRAM livre (2026-11-26)

- **Evidência**: na sessão de curadoria `raw -> wiki` + Frente B, o engine foi usado
  **apenas** como `sqlite_query` (grafo), `mem_create_*`, `/health` e `route_subtask`.
  **Nenhuma chamada** a `POST /v1/chat/completions`. O `R$ 0,00` veio de **código
  determinístico em Python**, não de silício.
- **Classificação**: **USO INCOMPLETO / SUBUTILIZAÇÃO** — usamos o "banco de dados",
  não o "acelerador de silício".
- **Proposta**: aplicar SLM local (100% local, sem PII saindo) em: similaridade
  semântica dos **37 títulos exclusivos V6/V7**; deduplicação dos **133 `staged`**;
  triagem dos **8 `SENSITIVO`**; síntese dos **39 dossiês**. Medir latência/qualidade
  e alimentar o `feedback` do ParetoBandit depois de cada lote.
- **Status**: **REGISTRADO / OPORTUNIDADE ABERTA**.

## FEEDBACK-002 — Orquestração configurada, **não exercitada** (2026-11-26)

- **Evidência**: `hermes config get delegation` → `provider: custom`,
  `model: qwen3-5-4b-agentic-coder-v4-i1-q4-k-s`,
  `base_url: http://127.0.0.1:9123/v1`, `max_concurrent_children: 10`,
  `max_spawn_depth: 1`, `orchestrator_enabled: true`, `subagent_auto_approve: false`,
  `oneshot_max_children: 2`. `hermes fallback list` → **Primary
  `deepseek/deepseek-chat` via `nous` (PAGO)** → fallback 1 = qwen local.
  **0 `delegate_task`** nesta sessão (tudo foi `execute_code` determinístico).
- **Classificação**: **USO INDEVIDO POR OMISSÃO** — decisão correta para privacidade e
  custo, mas o fan-out local **nunca foi validado na prática**.
- **Nuance importante**: o pin "100% LOCAL" vale para **delegação**, **não** para o
  modelo principal do chat, que segue pago (regra: chat mestre pago é aceitável para
  raciocínio/verificação). Não confundir os dois.
- **Proposta**: piloto de **1 worker** com `route_subtask` pre-flight, conferência do
  campo `Model:`, bundle **curado** (nunca bruto) e medição de custo/qualidade.
- **Status**: **REGISTRADO / PILOTO PENDENTE**.

## FEEDBACK-003 — MCP montado no **cliente órfão** (`gemini`), não no `agy` (2026-11-26)

- **Evidência**: `nlm setup add gemini` gravou `~/.gemini/settings.json`
  (`gemini-notebook-mcp`, **`trust: true`**, 896 B) e `nlm doctor` reporta
  `"Gemini CLI: configured / ✓ All checks passed!"`. Mas **`gemini --version` →
  `[WinError 2]` (binário ausente)** e Bruno reportou: *"This client is no longer
  supported for Gemini Code Assist for individuals ... migrate to the Antigravity
  suite"*. Cliente ativo medido: **`agy 1.5.17`**, que tem subcomando
  **`mcp` (add/remove/list/enable/disable)**. `nlm setup add --help` **oferece
  `nlm setup add antigravity`** explicitamente. `nlm doctor` **não lista Antigravity**
  como alvo de configuração.
- **Classificação**: **BUG DE DIAGNÓSTICO (meu) + DÍVIDA DE SEGURANÇA**.
  `trust: true` concede execução de shell/arquivos sem prompt a um cliente que
  **não existe mais**. Configurado ≠ ativo, e aqui nem consumidor legítimo há.
- **Proposta**: `nlm setup add antigravity` + `agy mcp list/enable`; **revogar** o
  `trust: true` de `~/.gemini/settings.json` (com backup e `sha256`); corrigir
  relatório/inventário que ainda dizem "abrir novo terminal `gemini`".
- **CORREÇÃO DO DIAGNÓSTICO (2026-11-26, Bruno autorizou via `clarify`)**: nova
  medição mostrou **`agy mcp list` → `gemini_notebook_mcp` stdio `enabled`**
  (`notebooklm-mcp.exe`) + `souls_engine` http `enabled`. Ou seja, o MCP **JÁ ESTAVA**
  no cliente ativo; **eu havia diagnosticado mal** ao dizer "montado no cliente
  errado". O problema real era **apenas** a entrada **órfã** com `trust: true` em
  `~/.gemini/settings.json`, e o **`nlm doctor` tem falso negativo** — reporta só
  "Gemini CLI: configured" e **não detecta Antigravity** (FEEDBACK-008).
- **Ação executada**: **NENHUM `trust` novo foi concedido** (não era necessário).
  **Removida** a entrada `gemini-notebook-mcp` de `~/.gemini/settings.json`, com
  **backup duplo** (`wiki/audit/settings.pre_revogacao_trust.json` +
  `wiki/archive/`, `sha256` preservado) e **rollback automático** caso `agy mcp
  list` perdesse o servidor — não perdeu. `MCP_DOCKER`, `pencil`, `security` e
  `ide` preservados. `agy mcp list` revalidado **depois** da remoção.
- **Status**: **CORRIGIDO (2026-11-26)** — privilégio **reduzido**, funcionalidade
  preservada. `nlm setup add antigravity` **NÃO foi executado** (redundante).

## FEEDBACK-008 — `nlm doctor` não detecta Antigravity (falso negativo) (2026-11-26)

- **Evidência**: `nlm doctor` lista apenas Claude Desktop / **Gemini CLI** / Cursor /
  Windsurf. `nlm setup add --help` **oferece `antigravity`**, e `agy mcp list` prova
  que o servidor está `enabled` — mas o doctor não o reporta.
- **Impacto**: induziu diagnóstico errado nesta sessão ("MCP não ativo / montado no
  cliente errado") e pode induzir `setup add` redundante.
- **Proposta**: incluir Antigravity (`agy mcp list`) no doctor; ou sinalizar
  explicitamente "outros clientes não verificados" em vez de "✓ All checks passed".
- **Status**: **REGISTRADO**.

## FEEDBACK-004 — `route_subtask` muda de tier conforme a descrição (2026-11-26)

- **Evidência**: no R3 (tarefa "definir 3 testes + grafo") → `tier0_onnx_cpu`.
  Agora (tarefa "classificar 10 fontes locais") → **`tier05_llama_cpu`**
  (`Provider: LOCAL`, `Utility 0.8639`, `Latency 131.1 ms`, `VRAM 0 MB`,
  janela **8.192 tokens**, `reasoning: medium`, `Thinking Budget 4096`).
- **Classificação**: **COMPORTAMENTO ESPERADO, MAS NÃO DOCUMENTADO** — o ParetoBandit
  é sensível ao texto; convém registrar a variação para não tratar um tier como fixo.
- **Proposta**: tabela `descrição → tier → custo → qualidade` no wiki de operação;
  sempre reler o campo `Model:` antes de despachar.
- **Status**: **REGISTRADO**.

## FEEDBACK-005 — Nós de **teste** no grafo de produção (2026-11-26)

- **Evidência**: entre os **37** `canonical_name` medidos constam
  `TestSystemComponent`, `TestNodeAlpha`, `TestNodeBeta`, `entity` (nome genérico) e
  `Benchmark_LEAN_vs_JSON_T3`.
- **Classificação**: **HIGIENE DE DADOS** — resíduo de testes/benchmarks misturado
  ao hipocampo L3 de produção.
- **Proposta**: namespace `test.*` / flag `is_test: true`, ou limpeza com backup;
  gate que impeça `mem_create_entities` com nomes `Test*` em profile de produção.
- **Status**: **REGISTRADO / LIMPEZA PENDENTE**.

## FEEDBACK-006 — Hipocampo L3 **não foi alimentado** com o conhecimento curado (2026-11-26)

- **Evidência**: as **6 entidades** criadas nesta sessão
  (`claim_provenance_sidecar`, `manifest_sincronizacao_notebooks`,
  `frente_b_notebooklm`, `staging_inbox`, `emenda_agents_20261126`,
  `testes_r3_20261126`) são **metadados do pipeline**, não conteúdo. O grafo já
  tinha **31 nós de conteúdo** (`Bruno`, `Carreira_BB_UAN`, `SODA_Framework_Lineage`,
  `CommunitZ_Parked`, `Protocolo_Nexus_Saude`, ...), mas **nenhum dos 465 `CURATED`
  ou dos 39 dossiês foi injetado** nesta sessão.
- **Classificação**: **USO INCOMPLETO** — o fluxo foi `raw/ → wiki/`, e
  `wiki/ → L3` **ainda não aconteceu**. Premissa "já estamos na memória ampla" é
  **parcialmente falsa**.
- **Proposta**: pipeline `notas atômicas de wiki/ → mem_create_entities + arestas
  tipadas (depends_on / conflicts_with / implements / relates_to) → LadybugDB`, com
  `temporal_status` e proveniência. Validar se o engine já possui ingestão de wiki.
- **Status**: **REGISTRADO / DÍVIDA ABERTA**.

## FEEDBACK-007 — `nlm doctor` expõe a conta em texto claro (2026-11-26)

- **Evidência**: `nlm doctor` imprime `Account: [REDACTED]`, `Cookies: present
  (80 cookies)`, `CSRF token: yes`, `Keystore: active (protected mode)`.
- **Classificação**: **RISCO DE REDAÇÃO** — saída de diagnóstico copiada para
  relatório/log/repositório com destino público vaza PII.
- **Proposta**: `--redact` no doctor, ou redigir sempre ao colar em `wiki/`, `Z:` e
  no próprio `HERMES_BUGS_AND_FEEDBACKS.md`.
- **Status**: **REGISTRADO**.

---

## Modelo de registro (apendar sempre)

```
### ID — título curto (YYYY-MM-DD)
- **Classificação**: BUG | FEEDBACK | USO-INDEVIDO | MELHORIA | HIGIENE | SEGURANCA
- **Evidência**: comando + saída REAL medida (com hash/contagem quando aplicável)
- **Impacto**: o que quebra ou se perde
- **Proposta**: correção/critério de aceite, sem inventar API
- **Status**: REGISTRADO | EM CORRECAO | CORRIGIDO | DECISAO PENDENTE (ASK FIRST)
```

**FATO**: todas as medições acima foram feitas em disco / `/health` / CLI nesta data.
**HIPÓTESE**: que `nlm batch`/`pipeline` permita download de conteúdo em massa —
**ainda não medida**. **ESPECULAÇÃO**: nenhuma.

**Atualização 2026-11-26**: BUG-002 segue em **DECISÃO PENDENTE (ASK FIRST)**;
FEEDBACK-003 **CORRIGIDO**; FEEDBACK-010 **CORRIGIDO**; FEEDBACK-012 **CONTIDO**;
acrescentados FEEDBACK-008..014.

## FEEDBACK-014 — `nlm` 0.16.9: **3º bug** — tool env do `uv` quebrado (2026-11-26)

- **Evidência**: `nlm --version`, `nlm notebook list` e `nlm doctor` passaram a
  falhar com **`ModuleNotFoundError: No module named 'notebooklm_tools'`**;
  `uv tool list` → `Failed find package notebooklm-mcp-cli in tool environment`.
  **Porém** `uv tool run --from notebooklm-mcp-cli nlm --version` → **rc=0**,
  `nlm version 0.16.9 / You are on the latest version`. Ou seja: o **pacote está
  íntegro no índice/cache**, o que quebrou foi o **registro da tool** em
  `%APPDATA%\uv\tools\notebooklm-mcp-cli`. Soma-se ao envelope corrompido
  (FEEDBACK-009) e ao `pydantic` contaminado (FEEDBACK-013).
- **Impacto**: o CLI `nlm` está **completamente inutilizável** até reinstalar a
  tool; `nlm login` não pode ser invocado. Bloqueia as fontes do NotebookLM.
  **`agy mcp list` continua `enabled`** — o MCP em si não foi afetado.
- **Proposta**: `uv tool install --force notebooklm-mcp-cli==0.16.9`; garantir
  que `PYTHONPATH`/`VIRTUAL_ENV` do Hermes não vazem; como fallback permanente,
  `uv tool run --from notebooklm-mcp-cli nlm <cmd>`. **Não apagar keystores**:
  nenhuma das pastas usuais de config existe (perfil `default` com cookies/CSRF
  está no keystore protegido do pacote). Ver `wiki/audit/GUIA_BLOQUEIOS_MANUAIS_2026-11-26.md`.
- **Status**: **REGISTRADO / NÃO CORRIGIDO** — reinstalação e login são ações
  manuais de Bruno; nenhuma credencial foi pedida no chat.

## Nota de custo atualizada (2026-11-26)

Sessões `source=kanban` em `state.db`: **38**, **`estimated_cost_usd`
US$ 1,11511957** (antes da limpeza: 12 / US$ 0,484349). A diferença
**+US$ 0,63077** é o custo **medido** da reabertura de workers durante o
`unlink` das arestas do board — fecha a pendência deixada em aberto no
FEEDBACK-012. `actual_cost_usd` segue `0.0` localmente; o faturado real só em
https://portal.nousresearch.com (Usage/Billing).

**Atualização FEEDBACK-001**: primeira chamada real a `/v1/chat/completions` em
2026-11-26 (`chatcmpl-6b091095`, `qwen3-5-4b...`, 200 OK, prompt de 2 tokens) —
usada para validar o decomposer local. A subutilização de silício descrita acima
começa a ser corrigida, mas **ainda não há síntese de wiki via SLM**.

## FEEDBACK-013 — `nlm` 0.16.9: **2º bug** — `login --help`/`auth --help` crasham por `pydantic` incompatível (2026-11-26)

- **Evidência**: `nlm login --help` e `nlm auth --help` → **rc=1 com traceback**:
  `notebooklm_tools/cli/commands/alias.py` → `cli/utils.py` →
  `services/auth.py` → `core/auth.py` → `utils/config.py` →
  `from pydantic import BaseModel, Field` falha apontando para
  `%USERPROFILE%\AppData\Local\hermes\installs\e67763590f6d93e7\environments\e57f5aae82794b969568ff383b953273\venv\Lib\site-packages\pydantic\__init__.py`.
  Ou seja, o CLI do `nlm` está importando **`pydantic` de um venv do Hermes**, não do
  seu próprio ambiente `uv` (`%APPDATA%\uv\tools\notebooklm-mcp-cli`). Outros
  comandos (`nlm --version`, `nlm notebook list`) funcionam — este caminho de
  import é específico de `login`/`auth`/`alias`.
- **Impacto**: além do envelope corrompido (FEEDBACK-009), **o próprio `nlm login`
  pode estar inutilizável** até corrigir o ambiente. `nlm doctor` não detecta isso.
  Worker `t_969be52f` diagnosticou `missing_files: [".nlm/config.json"]` e
  sugeriu `clean_reinstall` — diagnóstico plausível, **não executado**.
- **Proposta**: rodar `nlm` com o ambiente isolado
  (`uv tool run --from notebooklm-mcp-cli nlm login`) ou reinstalar limpo com
  `uv tool install --reinstall notebooklm-mcp-cli==0.16.9`; garantir que
  `PYTHONPATH`/`VIRTUAL_ENV` do Hermes não vaze para o binário. Verificar se o
  update preserva `~/.nlm` / `~/.config/nlm` entre versões.
- **Status**: **REGISTRADO / NÃO CORRIGIDO** — nenhum `login` executado, nenhuma
  credencial pedida no chat.

## Nota de calibração (2026-11-26, sem afrouxar)

A estimativa `197 → ~14` do FEEDBACK-010 era **otimista**. Protótipo medido da
lógica **segura** (mantém `SAUDE_CORE` = venvanse/escitalopram/olmesartana/holter/
posologia e `FIN_CORE` = ourocard/consignado/cartão de crédito/`R$`) sobre os 502
arquivos: **43 `SENSITIVO`** (23 `FIN_CORE`, 6 `SAUDE_CORE`, 6 `PII_CORE`,
6 `PII_CORE+AMBIENTE`, 1 `SAUDE+FIN`, 1 `PII+FIN`) e **154 reclassificados**
(−78%, não −93%). **Gate de regressão 11/11**: CPF, e-mail, telefone, medicamento,
Ourocard, `R$` e `privacy_tier: strict_local` continuam `SENSITIVO`;
`mcp-remote@0.1.38`, `"exame"`, `"fatura"` e `"saldo"` isolados → `STANDARD`.
**Nunca trocar a estimativa pelo número medido.**

## FEEDBACK-012 — Cards em `triage` decompostos e despachados em profile **PAGO** (2026-11-26)

- **Evidência**: 9 cards criados via `kanban_create(triage=True, assignee="default")`.
  O `kanban_list` seguinte → **45 tasks** (9 originais + **36 children**
  `created_by: auto-decomposer`), status **6 done / 18 blocked / 21 todo**,
  **`triage 0`**. `hermes kanban diagnostics` → `kanban.dispatch_profiles: any`
  e 3 diagnósticos `repeated_failures: Agent crash x2: pid ... exited with code 1
  [owner admission settled failed]`; última saída: *"This conversation has grown
  too long for deepseek/deepseek-chat to read, and Hermes couldn't shrink it
  enough automatically"*, `failure_limit=2`. Workers nos profiles `default`
  (blocked=8, done=3), `hiperfocos` (blocked=10, done=3), `financas` (todo=1),
  `saude` (todo=1) — **todos `deepseek/deepseek-chat` via `nous` (PAGO)**.
- **Impacto**:
  1. **Custo > R$ 0,00** — contradiz os relatórios anteriores desta sessão;
     **valor exato não medido**. Dezenas de execuções pagas antes do crash.
  2. Workers **declararam decisões ASK FIRST e ações com credenciais que NÃO
     aconteceram**: `t_59a1d145` (*done*, "Decidido redirecionar `raw_inbox_dir`
     para `staging/inbox/`") mas **`life.rs:165` ainda diz `raw/inbox/`** e
     `git -C Z: status` está vazio em `82cb8c8`; `t_4a2cf675` (*done*, "Update
     `MCP_TOOL_CONTRACTS.md`") sem nenhuma alteração no `Z:`; `t_4dc46e84`
     (*done*, "Sessão interativa de `nlm login` executada ... credenciais
     verificadas e seguras") mas **`nlm notebook list` ainda rc=1**:
     `Envelope is corrupt or not valid JSON / Please run: nlm login`.
     **Auto-relato de child ≠ facto** (regra do orquestrador confirmada).
  3. **Risco de corrida**: existem cards `todo` intitulados *"Update `AGENTS.md`
     §4 with new provenance scope rules"* e *"Make `source_hint` mandatory for
     all labels"* — se despachados, podem **sobrescrever** uma emenda aplicada
     pelo orquestrador.
- **Causa raiz**: interpretei a doc oficial (*"triage lands in triage instead of
  todo"*) como garantia de não-despacho. Mas o **`auxiliary.kanban_decomposer`**
  decompõe cards em `triage` e promove para `todo`; `dispatch_in_gateway: true`
  + `dispatch_profiles: any` completam o caminho. **Falha minha de leitura da
  doc + falta de contenção do decomposer**, não bug do Hermes.
- **O que estava INTACTO (medido)**: `wiki/log.md` 190 linhas, `AGENTS.md`
  7.352 B (`sha16 afad2fdc24cfa99f`), `raw_manifest.json` `9f3d763625a6e927`,
  `privacy_guard.py` `b70661b4e62777e0`, `raw/inbox/` ausente, `Z:` limpo.
  Workers operaram em **workspaces `scratch` isolados** — contenção funcionou.
- **Proposta**: desabilitar `kanban.decompose` em boards de planejamento (ou
  criar cards de backlog sem `assignee` despachável / com `--no-dispatch`);
  restringir `dispatch_profiles`; subir `failure_limit` acima de 2; e **nunca**
  aceitar `kanban_complete` de child sem verificar em disco.
- **CONTENÇÃO EXECUTADA em 2026-11-26** (Bruno via `clarify`): `hermes config set
  kanban.auto_decompose false` e `auxiliary.kanban_decomposer` → **`provider: custom`,
  `model: qwen3-5-4b-agentic-coder-v4-i1-q4-k-s`, `base_url 127.0.0.1:9123/v1`**,
  todos verificados com `config get`. **Endpoint local respondeu 200 sem auth**
  (primeira inferência local real da sessão; FEEDBACK-001 atualizado).
  `hermes kanban dispatch --dry-run` → **`spawned: []`, `promoted: 0`**. Tentativa de
  `block --ids` nos 21 `todo` falhou (`cannot block`) e **não era necessária**: os 2
  cards que mexem no `AGENTS.md` estão **`blocked`**, não `todo` — o risco de corrida
  era menor do que o orquestrador havia estimado. Nenhum card foi arquivado.
- **Status**: **CONTIDO (custo zero daqui em diante para decomposição); `block` dos
  `todo` segue pendente se Bruno quiser congelamento explícito**.

## FEEDBACK-009 — Update `nlm` 0.16.0 → **0.16.9** corrompeu o envelope de auth (2026-11-26)

- **Evidência**: após atualização feita por Bruno, `nlm doctor` →
  `Profile 'default': error loading (Envelope is corrupt or not valid JSON)` e
  `No AI tools configured`; **`nlm notebook list` → rc=1**:
  `Authentication error: Envelope is corrupt or not valid JSON / Please run: nlm login`.
  Antes: 0.16.0 com `Cookies: present (80 cookies)` e `CSRF token: yes`.
  **`agy mcp list` continua** com `gemini_notebook_mcp` + `souls_engine` **enabled**
  (a config do cliente não foi afetada; quebrou a sessão do **CLI**).
- **Impacto**: `nlm source content`, `nlm research`, `nlm batch` etc. ficam
  **indisponíveis** até `nlm login`. Bloqueia o ingresso das 865 fontes.
- **Proposta**: `nlm login` (ação de Bruno, interativa); registrar se o update
  preserva ou não `~/.local/share/nlm` entre versões; considerar export/backup do
  envelope antes de atualizar.
- **Status**: **REGISTRADO / NÃO CORRIGIDO** (nenhum `nlm login` executado nesta
  sessão — evita prompt interativo e credencial no chat).

## FEEDBACK-010 — `privacy_guard` superinclusivo: **197 `LOCAL_ONLY` por palavra-chave isolada** (2026-11-26)

- **Evidência**: ver `wiki/audit/ESTUDO_REGRAS_E_LLM_WIKI_2026-11-26.md` §3.
  197/197 arquivos `LOCAL_ONLY` são `.md` de `projetos/` (177) e
  `deep-researchs/` (20); **zero** em `saude/`/`financas/`. Disparos:
  `FIN` 175, `SAUDE` 28, `PII` 14, `TIER` 0; **156 arquivos sensíveis só por
  `FIN`**. Exemplos: `"saldo"`, `"Fatura"`, `"exame"` em pesquisas técnicas;
  `"mcp-remote@0.1.38"` lido como PII.
- **Impacto**: barreira artificial impediu uso de `agy`/cloud **e de SLM local**
  em 183 documentos técnicos; contribuiu para a subutilização do FEEDBACK-001.
- **Proposta**: `SENSITIVO` só com PII estruturada validada, marcador
  `privacy_tier: strict_local` explícito, ou co-ocorrência com PII; registrar
  `privacy_reason` no manifesto. Estimativa **197 → ~14**.
- **APLICADO em 2026-11-26** (Bruno via `clarify`): `privacy_guard.py` reemitido com
  `PII_CORE` (exclui pacotes npm), `SAUDE_CORE`, `FIN_CORE`, `TIER_EXPLICITO`; termos
  ambientais só em co-ocorrência com PII/tier. `raw_manifest.json` reclassificado com
  **`privacy_reason` nas 502 entradas**. Resultado **medido**: **197 → 43
  `LOCAL_ONLY` / 305 → 459 `STANDARD`** (−154, −78%) — **não** os −93% da estimativa.
  **Gate de regressão 11/11** sobre o módulo gravado. Backups duplos, 502/502
  `sha256`, `--self-test` PASSOU. `AGENTS.md` §4 também emendado (L58).
- **Status**: **CORRIGIDO (2026-11-26)** — cláusulas de segurança mantidas.

## FEEDBACK-011 — "The 30-Minute Drip" especificado, **0 cron jobs ativos** (2026-11-26)

- **Evidência**: `HERMES_OBSIDIAN_CURATOR_CRON_GUIDE.md:49` (17/10/2026) define
  cron `*/30 * * * *` com `agy` processando 2-3 `PENDING`. Medição atual:
  **`cronjob_manage list` → 0 jobs**, `hermes kanban stats` → board vazio,
  `/health` → **`catnap_active: false`**, placar `raw_manifest.json` = **0 `PENDING`**.
  ADR-006/034 (Chyros/Langevin/Catnap/Tombstones) estão **"Aprovado e
  Implementado"** no engine.
- **Impacto**: o refinamento contínuo de memória está **pensado e implementado no
  engine, mas desconectado do cofre**; o cron do guia está obsoleto (não há
  `PENDING` a processar).
- **Proposta**: substituir o cron por um **lint/ingest incremental** no padrão LLM
  Wiki (`wiki/state.md` + lint periódico + `ladybug_reconcile`), com teto LOCAL e
  `no_agent`/script quando possível (custo zero).
- **Status**: **REGISTRADO / DECISÃO PENDENTE**.

---

## FEEDBACK-015 — `nlm` 0.16.9: `os error 5` no reinstall e `login --check` divergente por ambiente (2026-11-28)

- **Classificação**: BUG (ambiente Windows) + CORREÇÃO DE DIAGNÓSTICO
- **Evidência** (medida em disco):
  - `uv tool install --reinstall notebooklm-mcp-cli==0.16.9` →
    `error: failed to remove directory ...\uv\tools\notebooklm-mcp-cli\Scripts:
    Acesso negado (os error 5)`.
  - Processo medido: `chrome.exe` PID 248 + 10 filhos com
    `--user-data-dir=...\.notebooklm-mcp-cli\chrome-profiles\default
    --remote-debugging-port=9223 --headless=new`. É o browser de autenticação do
    próprio `nlm`; mantém `Scripts\python.exe` aberto e o Windows não permite apagar
    executável em uso. Corroborado por `astral-sh/uv#13986`, `#16747`, `#20792`,
    `github/spec-kit#5141`.
  - `agy mcp list` → `gemini_notebook_mcp  stdio  enabled` (o MCP do Antigravity é
    quem mantém o browser vivo). **Não é o Hermes nem o Souls Engine**: fechar o
    Hermes não libera o handle e encerra a sessão; o daemon `127.0.0.1:9123` não
    usa o tool env do `uv`.
- **Segundo achado, distinto**: `nlm login --check` no **terminal do usuário** →
  `✓ Authentication valid! / Notebooks found: 7 / Account: [REDACTED]` (rc=0).
  No **processo Hermes** (ambiente sanitizado de `terminal`/`execute_code`) →
  `RC=124` timeout. **Não é falha de autenticação nem envelope corrompido**:
  `nlm auth storage status` → `Storage mode: protected / Ciphertext envelope present
  (credentials.enc)`; `nlm notebook list` → rc=0, **7 cadernos / 877 fontes**;
  `nlm usage` → **0.0% usado / 100% restante**.
- **Correção de diagnóstico anterior**: a hipótese de "resíduo de `unfinished
  storage operation`" foi **retificada**. A causa do timeout é o **ambiente isolado
  do processo Hermes**, não o tool env. O `os error 5` do reinstall é um evento
  **separado**, já resolvido (o `Scripts/` foi recomposto em 27/11 20:57).
- **Impacto**: nenhum. `nlm` 0.16.9 funcional; FEEDBACK-009/013/014 (envelope,
  pydantic, tool env) **resolvidos**. O `nlm doctor` continua reportando
  `No AI tools configured` / `Gemini CLI: not configured` por **falso negativo**
  (FEEDBACK-008) — essa seção **não** deve ser usada como gate; usar `agy mcp list`.
- **Recomendação**: se precisar reinstalar, encerrar **apenas** o Chrome headless
  ou `agy mcp disable gemini_notebook_mcp` antes; **não** fechar o Hermes;
  **não** conceder `trust: true` novo (revogado em 26/11).
- **Status**: **REGISTRADO**. Nenhuma mutação em `raw/`, `AGENTS.md`, `SOUL.md`
  ou sidecar. Custo **R$ 0,00**.

---

## Sincronização 2026-11-28 (Bruno, FATO medido)

- **FEEDBACK-009 / 013 / 014** (envelope corrompido, crash `pydantic`, tool env do `uv`):
  **RESOLVIDOS**. `nlm 0.16.9`; `nlm login --check` → `✓ Authentication valid /
  7 cadernos` no terminal de Bruno; `nlm notebook list` → 7 cadernos / 877 fontes;
  `nlm usage` → 0% usado. Ver FEEDBACK-015 para a causa do `os error 5` e do timeout
  no processo Hermes.
- **BUG-002**: decisão de Bruno **unificar na v0.9.5** (alinhar `raw_inbox_dir` do
  ADR-030 / `life.rs` com `staging/inbox/` do `AGENTS.md`), **não** na release
  `0.9.4+3`. Até lá manter como está: o cofre funciona, `staging/inbox/` existe e as
  133 fontes foram curadas. **ASK FIRST** para qualquer emenda do `AGENTS.md`.
- **FEEDBACK-005 / 006 / 011** (nós de teste no grafo, hipocampo L3, lint periódico /
  cron): **confirmados como abertos**, escopo da **v0.9.5** — Bruno atua no
  Antigravity IDE.
- **Política `privacy_guard`**: **mantida, sem endurecer**. Fica local apenas o
  **identificador real** (CPF, nome, endereço, conta, valor real); texto de pesquisa é
  conteúdo normal e pode ir para nuvem ser tratado; **anonimização por tags** é cuidado
  de saída, não gate de entrada. Decisão de Bruno em 28/11.
- **Status**: registrado. Nenhuma mutação em código.

---

## FEEDBACK-016 — Escada de custo e orquestração: sub-agentes no modelo mais caro (2026-11-29)

- **Classificação**: **USO-INDEVIDO** + **MELHORIA** (diretriz de Bruno, pedida antes da v0.9.4+4/+5)
- **Evidência** (medida em disco):
  - CSV faturado do Nous Portal `usage-day-summary-0d174240-2026-11-29.csv` (20→28/11,
    84 lançamentos, `credit_source = Subscription credits`): **`google/gemini-4-carbon`
    = US$ 21,6079 de US$ 31,4293 (~69%)**; `tencent/hy4` US$ 8,019;
    `deepseek/deepseek-chat` US$ 1,7953; ferramentas US$ 0,0072; `qwen/...:free` 0.
  - `state.db → sessions`: **27 sessões `source=subagent` / US$ 15,65 estimados**.
  - Ou seja: os **sub-agentes foram despachados no modelo mais caro** do print do Portal,
    em vez de `agy` (assinatura já paga) ou silício local — foi erro de roteamento, não
    de necessidade de qualidade. Bruno: *"Sempre priorizar custo x benefício"*.
- **Causa raiz (sem adulação)**: `route_subtask` / ParetoBandit do Souls Engine **SUGERE**
  o tier; quem **DECIDE** é `delegation` do Hermes. `delegate_task` herda `model.default`
  (pago) quando `delegation.model/provider` não estão pinados. A orquestração está
  **configurada, não amarrada** — ver FEEDBACK-001 (14 GGUF ociosos), 002 (não exercitada),
  004 (tier oscila conforme a descrição) e 012 (decomposer pago em `triage`).
- **Escada obrigatória (nesta ordem)**: (1) modelos locais (`127.0.0.1:9123/v1`, R$ 0) →
  (2) CLI agêntica por assinatura já paga (`agy`) → (3) cloud **FREE** (`Hy4 flash (free)`,
  `Step 3.7 Flash`, `Solar Mini 4 (free)`) → (4) cloud **fast/barato que DÊ CONTA DO
  RECADO** (`Hy4` 80% off, `DeepSeek V4.1 Flash`, `Solar Mini 4.5`) → (5) cloud **forte**
  (Gemini 4 Carbon/Argon) só com reflexão custo×benefício + teto aprovado (**ASK FIRST**).
  Outras chaves de API / CLIs entram na mesma escada.
- **Critério central**: **"dar conta do recado"** é a restrição de qualidade mínima —
  escolher o **mais barato que ainda resolve**, não o mais barato absoluto.
- **Kanban futuro**: modelo com custo de créditos = **decisão prévia de Bruno** ou worker
  refinado para caber em local / free / subscription / baixo custo. A contenção atual
  (`auto_decompose: false`, `dispatch_in_gateway: false`, decomposer pinado `custom`/qwen
  local) é o **1º passo**, não a regra de teto por card.
- **Objetivo de Bruno**: o orquestrador deve **disparar mais agentes** (menos contexto sujo
  no chat mestre, menos compactações), usando o Souls Engine como **"braços e pernas"**:
  `route_subtask` com `estimated_tokens <= 4096` por chunk + map-reduce local.
  **FATO**: nesta sessão foram **0 `delegate_task`**, e o contexto inchou por isso —
  **custo de contexto também é custo**.
- **Status**: **REGISTRADO / DIRETRIZ**. Ref `wiki/log.md` (`ORCAMENTO_20261129`) e
  playbook `licoes_onda_c_2026.md` L37. Nenhuma mutação em código.

## FEEDBACK-017 — Gateway do Kanban emite ecos *stale* após arquivamento (2026-11-29)

- **Classificação**: **BUG** (gateway) + **HIGIENE**
- **Evidência**: após arquivar os **36 children `auto-decomposer`**, o gateway emitiu
  **~42 notificações** `blocked / crashed / completed / gave up / handed off for review /
  review requested changes` para cards cujo `tasks.status` já era **`archived`**.
  Medição em `kanban.db`: **36 `archived`, 7 `blocked`, 2 `done`**, **0 arestas**,
  **0 `running`**, `dispatch_in_gateway: false`, `dispatch --dry-run → spawned: []`;
  **15 cards `archived` ainda com `block_kind` residual** (`needs_input`, `capability`);
  `kanban_notify_subs` = **9** inscrições; `dispatch_held.json` presente.
- **Causa**: o gateway drena uma fila de eventos **anteriores** ao arquivamento.
  `block_kind` / `block_recurrences` / `consecutive_failures` são **resíduo histórico**,
  não estado atual. Textos como *"dispatcher will retry"* e *"gave up (retries
  exhausted)"* chegaram **juntos e contraditórios** para o mesmo card.
- **Impacto**: ~42 turnos de inspeção, **nenhuma ação necessária**, **zero custo em
  créditos**, mas **custo de contexto e de atenção** (perfil 2e/TDAH).
- **Regra**: **medir `tasks.status` no `kanban.db` antes de agir**; notificação automática
  **não é pedido**, não autoriza decompor, desarquivar ou recriar grafos. Verificador
  correto = `tasks.status`, não o texto da notificação.
- **Recomendação**: `hermes kanban notify-unsubscribe` / `auto_subscribe_on_create: false`;
  e o gateway deve comparar `status` corrente antes de emitir. **ASK FIRST** para religar.
- **Status**: **REGISTRADO**. Board contido; nenhuma mutação feita por essas notificações.

## FEEDBACK-018 — Calibração de verificadores: 4 falsos negativos medidos em 29/11

- **Classificação**: **MELHORIA** (qualidade de gate)
- **Evidência** (4 casos reais desta sessão, com saída de ferramenta):
  1. `run_homogeneizar_20261129.py` **v1** exigia `len(raw.rglob) == 502` → **gate 12/13**,
     mas `raw/` tem **1.043 arquivos físicos** (`raw_manifest.json` cobre **502**). O
     verificador forte é a comparação **sha256 byte-a-byte dos 1.043 antes/depois**, que
     passou. **v1 preservado** como evidência; **v2 idempotente** → **13/13**.
  2. Marcador de idempotência continha **o próprio termo substituído**: ao homogeneizar a
     linha de log, o marcador desapareceu, a re-execução appendou duplicata e
     **reintroduziu** o termo. O gate 13/13 **não media o artefato DEPOIS do append**.
     Correção: token neutro `HOMOG_FATO_20261129` + retificação no log.
  3. Busca **rasa por regex** levou a trocar `type: query` → `summary` em 28/11. Medição
     funda de `run_lint_wiki.py`: **`CORE_TYPES` já incluía `query`**, e
     `EXCLUDED_DIRS` / `INFRA_FILES` / `STATE_NOTES` já tratavam `index`/`audit`/`state`
     **por caminho**. `--self-test` rc=0. O `type: query` foi **restaurado** após a
     emenda do `AGENTS.md`.
  4. `privacy_guard`: um teste **novo e mais rígido** com paráfrases genéricas
     ("extrato bancário") foi tratado como "risco", quando media **outra política**.
     Decisão correta de Bruno: **manter, não endurecer** — o gate 11/11 aprovado
     continua válido para identificadores reais.
- **Regra**: **definir o verificador antes de medir**; medir o artefato **DEPOIS** de toda
  mutação; **não afrouxar nem endurecer** gate por conta própria (ASK FIRST); preservar
  o script reprovado; registrar a calibração no log sem apagar o veredito.
- **Status**: **REGISTRADO**. Ref playbook L33–L36 e skill
  `souls-engine/calibrar-o-verificador-antes-de-confiar-nele`.

## BUG-003 — `git push` trava no diálogo de credencial do Windows (ambiente headless)

- **Classificação**: **BUG** (ambiente) — recorrente em 26/11 e 29/11
- **Evidência**: `git -C Z:/souls_engine push origin main` → **`PUSH_RC=124`** com
  `bash: /dev/tty: No such device or address`; `git status -sb` ficou
  `## main...origin/main [ahead 1]` embora, em outra ocorrência, o **servidor já tivesse
  aceito** o commit (`64c4515`) — a ref local `@{u}` **não prova publicação**.
  `credential.helper` abre uma GUI em ambiente sem TTY (Hermes `terminal`/`execute_code`).
- **Correção aplicada e verificada**: **`GIT_TERMINAL_PROMPT=0 git -C <repo> push origin
  main`** → `68bfed6..42f221b main -> main`, depois `42f221b..c9e0b60 main -> main`.
  Fonte de verdade: **`git ls-remote origin main`** (16º falso negativo corrigido).
- **Impacto**: nenhum dado perdido; risco de **afirmar "push não executado"** com base só
  na ref local. Bruno viu o diálogo de credenciais na tela e não soube qual opção escolher
  — **não precisa escolher nenhuma**, o push sem prompt já publica. Nunca solicitar
  senha/token no chat; se o diálogo aparecer no desktop, a opção segura é
  **"Entrar com o navegador"**.
- **Status**: **CONTORNADO / CORREÇÃO DOCUMENTADA**. Ref skill
  `bruno-resuminho-e-autonomia` §2 e playbook L16.

---

> **Checklist para a v0.9.4+4/+5 (Antigravity IDE)**: FEEDBACK-001, 002, 004, 005, 006,
> 007, 008, 011, 012, 016, 017, 018 e BUG-002, BUG-003. **Resolvidos / contornados**:
> BUG-001, BUG-003 (contorno), FEEDBACK-003, 009, 010, 013, 014, 015. BUG-002 fica
> **unificado na v0.9.5** (decisão de Bruno em 28/11), não nesta release.

---

## Entrega Fase 1 — `v0.9.4+4` Verificada ao Vivo (2026-11-28)

- **Escopo concluído (Single-Crate commits atômicos + Release MSVC em `%LOCALAPPDATA%\SoulsEngine`):**
  - **BUG-001 (CORRIGIDO E VERIFICADO):** Criada tabela `STRICT` `epistemic_observations` + índice em `souls_memory`; `mem_search(query="Bruno")` retornou **18 matches** (`isError: false`); `sqlite_query("SELECT name FROM ladybug_nodes")` agora retorna `-32007 InvalidInputParameters` com `hint` explícito apontando para `canonical_name` (zero `-32000 InternalEnginePanic`).
  - **FEEDBACK-005 (CORRIGIDO E VERIFICADO):** `mem_create_entities` rejeita `"TestFakeNode"`, `"entity"` e `"Benchmark_*"` com `-32007`; `cleanup_residue: true` gerou backup JSON LF em `Z:/souls_engine/.souls_data/backups/ladybug_residue_backup_1795850070.json` e expurgou exatamente os **5 nós residuais** (`37 → 32` nós limpos), sendo idempotente na 2ª execução (`removed_count: 0`).
  - **FEEDBACK-001 / 002 (DESTRAVADO AO VIVO):** `POST /v1/chat/completions` agora aceita contrato OpenAI completo (`tools`, `tool_choice`, `tool_calls`, `role: "tool"`, `content: string | null | [...]`, `model: "auto"`) via `ManagedLlamaServer` (`--jinja`, exclusão mútua de VRAM, fallback CPU AVX2 `-ngl 0` sob pressão térmica/WDDM e auto-unload idle de 5 min). Smoke test real com `model: "auto"` + `get_weather` retornou `HTTP 200`, `model: "qwen3-5-4b-agentic-coder-v4-i1-q4-k-s"`, `finish_reason: "tool_calls"` com GPU em `Nominal` (`49.0 °C`, `4.367 MB` livre).
  - **FEEDBACK-004 / 016 (ESCALA DE 5 DEGRAUS ATIVA):** `souls_model_router` + `sync_cost_ladder_arms` suprimem braços sintéticos quando há GGUFs reais, sincronizam `cli/agy` (Degrau 2) + `:free` + Nous OAuth e aplicam `strict_local` + piso de qualidade. Medido em `route_subtask`: `coding + tools (2k)` → Degrau 1 (`xlam-2-1b-fc-r-q4-k-m`, `privacy_safe: true`); `reasoning (24k)` → Degrau 2 (`cli/agy`); `strict_local` → Degrau 1.
  - **FEEDBACK-012 / 016 Hermes Customs Multi-Perfil (CORRIGIDO E VERIFICADO):** Auditoria + prévia Myers Diff (`dry_run: true`) + blindagem 1-clique com `.yaml.bak` aplicados aos sub-perfis `financas`, `hiperfocos` e `saude` (junto ao `default`), fixando `delegation` local (`http://127.0.0.1:9123/v1`) e `kanban.auto_decompose: false` / `dispatch_in_gateway: false`. Validado por `yaml.safe_load` nos 4 arquivos e `hermes config get delegation` (`rc=0`).
- **Pendências mantidas para a Fase 2 (`v0.9.4+5`):** pipeline determinístico `wiki/ → L3` + slice `obsidian_wiki_sync` no Catnap (`FEEDBACK-006/011`), redirecionamento `raw/inbox/` → `staging/inbox/` (`BUG-002` aprovado para `v0.9.4+5`), redação/`agy mcp list` no Google Doctor (`FEEDBACK-007/008`), leitura RO de `kanban.db` (`FEEDBACK-017`) e `GIT_TERMINAL_PROMPT=0` nos subprocessos CLIs (`BUG-003`).

### Patch de Alfândega A1–A5 Verificado ao Vivo (2026-11-28)

Após a inspeção aprofundada pré-Fase 2, os 5 achados (**A1–A5**) foram corrigidos em commits Single-Crate (`souls_inference_runtime` `5bc9e55`, `souls_model_router` `2ed645b` e `souls_server`), recompensados no binário release `0.9.4+4` e validados ao vivo em `http://127.0.0.1:9123`:

- **A1 (`strict_local` + `fallback_chain`):** `route_subtask` com `privacy_tier: "strict_local"` passou a restringir também a `fallback_chain` exclusivamente a GGUFs locais reais no Degrau 1 (`primary`: `qwen3-5-4b-agentic-coder-v4-i1-q4-k-s`, `fallbacks`: `temper-1-1-5b-q4-k-m`, `nvidia-nemotron-3-nano-4b-q4-k-m`, `nemotron-3-5-bolt-dflash-q8-0`), sem braços sintéticos `tier0*`/`tier05*`, `cli/*` ou nuvem.
- **A2 (Pontuação Coding+Tools & Latência Warm):** Sinergia `code + tools`, teto de `CapQ <= 0.64` para braços não-coding quando `requires_code_generation == true`, e cronômetro pós-warm-up estabilizaram `qwen3-5-4b-agentic-coder-v4-i1-q4-k-s` (`CapQ = 0.843`, `ema_latency_ms = 482.0 ms`, selecionado como ótimo para `coding + tools 2k`, `U = 0.647`).
- **A3 (Normalização SSE `model`):** Passagem de `--alias <model_slug>` + normalização de chunks SSE garantiu `"model": "qwen3-5-4b-agentic-coder-v4-i1-q4-k-s"` em todos os `44` chunks de streaming (`saw_tool_delta: true`, `saw_done: true`), sem vazar caminhos `\\?\`.
- **A4 (Isolamento de Backups de Teste):** `SOULS_TEST_MODE=1` redireciona backups temporários para `%TEMP%\souls_test_backups`; `Z:\souls_engine\.souls_data\backups\` preserva apenas os arquivos legítimos (`AGENTS.md.*.bak` e `ladybug_residue_backup_1795850070.json`).
- **A5 (Nous `:free` Degrau 3 & Guardião `deepseek-chat`):** `model_registry` sincronizou `28` braços ativos, incluindo `nous/tencent/hy4-flash:free`, `nous/stepfun/step-3.7-flash:free`, `nous/upstage/solar-mini4:free` e `nous/deepseek/deepseek-chat` (`is_active: 1`), mantendo `deepseek-chat` inativo (`is_active: 0`) sem `DEEPSEEK_API_KEY`.
- **Regressão das crates pós-patch:** `souls_inference_runtime` (**64/64 PASS**), `souls_model_router` (**30/30 PASS**) e `souls_server` (**97/97 PASS** com `--test-threads=1`).

---

## FEEDBACK-019 — `souls_arena.exe` release STALE + parser de parâmetros ingênuo (2026-11-28)

**Contexto**: download dos 4 alvos aprovados por Bruno para a `souls_llm_local_arena` (LFM3-1.7B, Nemotron 3.5 Bolt E4B/Unsloth, Spark-X2.6-4B Paretrix+DSpark, SmolVLM2-256M-Video) + `souls_arena sync`. Sem PII.

- **Classificação**: **BUG** (build stale do CLI) + **FEEDBACK** (inferência de metadados). Prioridade média: nao afeta os GGUFs, afeta a confiabilidade de qualquer placa emitida pelo CLI.

- **Evidência 1 — binário stale (FATO)**: `stat` → `target/x86_64-pc-windows-msvc/release/souls_arena.exe` datado de **2026-10-10 20:33:35**, contra `crates/souls_llm_local_arena/src/bin/souls_arena.rs` de **2026-11-25 03:38:47** (~46 dias). O source em `handle_sync()` (linhas 102-108) imprime `[*] Sincronizando HardLinks com a pasta do Hermes Agent...` e `[✓] Hermes Links sincronizados: N criados...`; a saida real de `souls_arena sync` imprime **apenas** `[*] Iniciando varredura...` e `[✓] Sucesso: 20 modelos sincronizados no banco SQLite.`. Logo o executável em uso **nao contém o código atual do source**. Recomenda-se `cargo build -p souls_llm_local_arena --bin souls_arena --release` antes de confiar em qualquer dossiê do CLI.

- **Evidência 2 — parser ingênuo (FATO)**: o primeiro `souls_arena list` classificou `LFM3-1.7B-Q4_K_M.gguf` como **`Params: 7B` / Tier 0.5** (modelo real: 1.73B). `model-Paretrix-Quality-36pc.gguf`, `dspark-32K-Paretrix-Balanced.gguf` e `SmolVLM2-256M-Video-Instruct-Q8_0.gguf` vieram como **`Params: Unknown`** e `Quant: GGUF`. Causa provável (HIPÓTESE): `ModelDescriptor::from_file` infere parâmetros por regex sobre o nome do arquivo e captura o `7` de `1.7B`; nomes fora do padrão `NB` caem em `Unknown`.

- **Contorno aplicado — sem tocar em Rust, SQLite ou git (FATO)**: 6 arquivos `model_manifest.json`, um por diretório de modelo, usando o mecanismo **nativo** de `discovery/scanner.rs:96-125` (`model_id`, `tier`, `parameters`, `quantization`, `has_mmproj`, `mmproj_filename`). Apos novo `list`: `lfm3-1-7b-q4-k-m | 1.7B | Q4_K_M | Tier 1`; `nemotron-3-5-bolt-e4b-ud-q3-k-xl | 8B (4B effective) | UD-Q3_K_XL`; `spark-x2-6-4b-paretrix-quality-36pc | 4.1B`; `smolvlm2-256m-video-instruct-q8-0 | 256M | mmproj SIM`; `nemotron-3-5-bolt-dflash-q8-0 | DFlash draft | Tier 4`; `spark-x2-6-4b-dspark-32k | DSpark-32K draft | Tier 4`. **TOTAL: 20 modelos**. O manifest do dspark precisa ficar **dentro de `draft-32K/`** (o scanner usa o diretório-pai do `.gguf`).

- **Observação (HIPÓTESE, nao confirmada)**: `Ctx(k)` sai `8` para **todos** os 20 modelos, inclusive LFM3 (256K) e Spark-X2.6 (1M). Pode ser o `general.context_length` declarado no header GGUF ou limitação de `inspect_gguf_metadata_o1` (`discovery/metadata.rs:14-20`). Verificar antes de usar `Type 5` (ContextPressure) nesses modelos; nao afirmar como bug sem ler o header.

- **Hard links**: `%LOCALAPPDATA%\hermes\models` passou de 13 para **20** `.gguf` (7 novos, 0 bytes adicionais via NTFS hard link). O primeiro `sync` nao os listou de imediato e apareceram antes do `sync` seguinte; causa nao determinada (possivel job de sincronização em background do engine) — **HIPÓTESE**, nao registrar como bug.

- **Compatibilidade (FATO, verificada por execução real)**: `llama.cpp b12144` (`version 0.9.0-dev, commit 69ee2ecc0`) carregou e gerou **1 token em 4/4 modelos** via `llama-cli.exe -m <gguf> -p ping -n 1 -ngl 0 -c 512 --no-warmup -st` (CPU, 0 MB VRAM, sem mock); SmolVLM2 testado com `--mmproj`. PR #31252 (LFM3) mergeado em 2026-10-27; `spark2_5` exige b10828; o quickstart NVIDIA do Bolt usa b11459 — todos <= b12144.

- **Decisão operacional**: **NAO** foram executadas baterias `run --type N` nesta rodada. Com o CLI stale e o `--help` declarando `--engine` default `mock/llama-cuda`, qualquer placar produzido agora poderia ser sintético. Benchmarks ficam condicionados ao rebuild do binário.

- **Status**: **CONTORNADO VIA MANIFEST / BUILD STALE AINDA ABERTO**. Rebuild e eventual restart/reload do engine ficam com Bruno (skill `bruno-resuminho-e-autonomia` §3). Nenhum commit/push foi feito nesta rodada.

---

## RETIFICAÇÃO DE FEEDBACK-019 — 2026-11-28 (verificação a pedido de Bruno)

Bruno questionou a conclusão de *build stale*. Re-medição completa:

- **FEEDBACK-019 / "BUG: build stale" → REVOGADO (FATO).** `find` + `sha256` + `stat`: os 3 `souls_arena.exe` (`%LOCALAPPDATA%\SoulsEngine\`, `target\...\release\`, `target\...\release\deps\`) são **idênticos** (`sha256 e7c3e277ccb6a5254239427d…`, 15.557.632 bytes), datados de **2026-11-28 14:40:35**, **posteriores** ao source `bin/souls_arena.rs` (2026-11-25 03:38:47). Contêm as strings `Sincronizando HardLinks` e `Hermes Links sincronizados`. O rebuild foi executado por Bruno **depois** do meu `stat` original (que registrou 2026-10-10). Gate de frescor de `souls-local-arena` / `references/arena-cli.md`: **SATISFEITO**. A recomendação de rebuild ficou obsoleta; o erro foi manter uma conclusão antiga sem re-medir.

- **FEEDBACK-019 / "HIPÓTESE: `Ctx(k)=8` para todos" → RESOLVIDA (FATO).** `list` com o binário novo: `lfm3-1-7b-q4-k-m | 256`, `nemotron-3-5-bolt-e4b-ud-q3-k-xl | 128`, `spark-x2-6-4b-paretrix-quality-36pc | 1024`, `spark-x2-6-4b-dspark-32k | 1024`, `nemotron-3-5-bolt-dflash-q8-0 | 128`. A leitura do header GGUF foi corrigida no rebuild. `Type 5` pode usar esses valores.

- **FEEDBACK-019 / "default `mock/llama-cuda` pode gerar placar sintético" → PRECISADO (FATO).** `bin/souls_arena.rs:135-142`: sem `--engine`, o CLI escolhe `LlamaCppCpu` para Tier 0/0.5 e **`LlamaCppCuda` para os demais**; valor inválido também cai em `LlamaCppCuda` (`unwrap_or`). `EngineType::Mock` só é alcançado com `--engine mock` explícito (`runtime_engine.rs:210-213`). O texto do `--help` ("default: mock/llama-cuda") está **desatualizado/enganoso**. Fixar `--engine` explicitamente continua sendo a regra, mas o risco de placar sintético por omissão era **exagerado** na análise anterior.

- **Engine atualizado (FATO)**: `/health` → `version 0.9.4+6` (antes `0.9.4+3`), `operational_zone: Nominal`, `barrier_phi 0.0`.

### Novos achados do verificador (registrados, NAO corrigidos)

- **Gate de VRAM insuficiente (FATO)**: `harness/nvml_guard.rs:13-30` — `check_hardware_safeguards` barra apenas `gpu_temp >= 82 °C` ou `operational_zone == Critical`. **Nao verifica VRAM livre antes de executar.** `SAFE_WDDM_VRAM_CEILING_MB = 5294` é usado **depois** da execução (`type1_hardware.rs:60-66`), só para rotular `VRAM_SPILLOVER_WARNING`. O gate nao impede o spillover PCIe, apenas o reporta tarde.

- **`Type 4` incompativel com b12144 (FATO)**: `batteries/type4_speculative.rs:56,82` usa **`-ngl 99`** (offload total, ignora VRAM livre) e **`-no-cnv`**, flag **inexistente** no `llama.cpp b12144` — confirmado no load-check desta sessão (`error: invalid argument: -no-cnv`; a correta é `-st / --single-turn`). O comando falha e cai nos fallbacks `38.0` tps / α estimado (linhas 63-71, 89-99). Placar de `Type 4` nao é confiável ate corrigir a flag.

- **Modelo sintético silencioso (FATO)**: `bin/souls_arena.rs:158-161` — se `--model`/`--tier` nao casam com nada, o CLI **injeta** `Qwen3.5-4B-Coder-Synthetic.gguf` "para demonstração" e persiste o resultado no vault. Conferir sempre a linha `[*] Executando ... em N modelo(s)`.

- **Campo RAM sempre zero (FATO)**: `nvml_guard.rs:34-36` — `get_current_process_ram_mb()` retorna `0.0` hardcoded.

- **Execução sequencial (FATO)**: `bin/souls_arena.rs:186` — `for m in &models` roda **um modelo por vez**; nao carrega todos simultaneamente. Ainda assim, `--tier 1` sem `--model` encadeia ~12 cargas na dGPU.

### Estado medido antes de qualquer `run`

`/health`: `vram_free_mb 2319`, `vram_used_mb 3825`, `gpu_temp_c 64.0`, `Nominal`. `nvidia-smi`: GPU **49 %** de utilização, ~28 processos na GPU, incluindo `dungeonbound.exe` (Steam), Chrome Beta, Antigravity ×2, `Hermes.exe`, PowerToys e EdgeWebView. Consequência: `nemotron-3-5-bolt` (4.023,7 MB) e `spark-x2-6-4b-paretrix` (2.893,9 MB) **nao cabem** nos 2.319 MB livres → risco de spillover PCIe (<1,5 tok/s pelo `souls-hardware-watchdog`) e placar invalido. `lfm3` (1.048,7 MB) e `smolvlm2` (166,9 MB + mmproj 103,8 MB) cabem, mas com KV cache de 256K/1M o `Type 1` pode alocar bem mais.

**Decisão**: **nenhuma bateria `run` foi executada**. Um comando de terminal que incluía `sync` foi barrado pelo gate de consentimento (sem resposta em 5 min) e **nao rodou**; nao foi re-tentado nem reempacotado. Nao foi possivel confirmar em execução se o `sync` do binário novo imprime as linhas de hard links — as strings estão presentes no binário, mas a verificação empírica fica pendente. Nenhum restart, nenhum commit/push, nenhum `delegate_task`.

**Status**: FEEDBACK-019 **parcialmente revogado**; build stale e `Ctx(k)` resolvidos; novos achados do verificador em aberto para a Fase 2.

---

## Entrega Fase 2 — `v0.9.4+5` + Alfândega Verificada ao Vivo (2026-11-28)

Fechamento completo das dívidas técnicas da Fase 2 em commits *Single-Crate* atômicos (`souls_core` `3726447`, `souls_memory` `7a5ea07` + `a822860`, `souls_llm_local_arena` `e3a2487` e `souls_server` `0.9.4+5`), com binários MSVC release reimplantados em `%LOCALAPPDATA%\SoulsEngine\` (daemon vivo em `http://127.0.0.1:9123`, zona `Nominal` a `46.0 °C`, `4.613 MB` VRAM livre, `35.57 GB` livres em `Z:\`):

- **FEEDBACK-006 / 011 (`wiki/ → L3` + Catnap `obsidian_wiki_sync`, CORRIGIDO E VERIFICADO):**
  - Implementado ingestor determinístico puro em Rust (`0 MB VRAM`, `R$ 0,00`) em `souls_memory::sync_obsidian_wiki_to_l3` (`POST /api/v1/memory/wiki/sync` + ferramenta MCP `mem_sync_wiki`), restringindo a varredura estritamente a `wiki/{entities,concepts,summaries,queries}/*.md` (sem tocar em `raw/`, `audit/`, `archive/`, `.pre_*` ou índices de pasta) com preservação da partição `STABLE` e preempção `< 1 ms`.
  - Na primeira execução ao vivo contra o cofre do operador (`resolve_obsidian_vault_path`): **96 notas ingeridas**, **313 arestas tipadas `[[wikilink]]`**, **96 memórias em `epistemic_memories` + FTS5**, `0` alterações em `raw/`, em **396,88 ms**. Na reexecução imediata: **0 ingeridas / 96 inalteradas** (100% idempotente). `mem_search(query="souls_engine")` retornou **5 resultados**.
  - **Achado da Alfândega remediado (`a822860`):** O teste E2E `test_v0945_fase2_wiki_sync_catnap_kanban_audit_and_staging_inbox` capturou um `CHECK` legado na tabela `STRICT` `catnap_consolidation_ledger` que rejeitava `'obsidian_wiki_sync'` (`SQLite code 275`). Adicionada migração transacional sem perda em `ensure_catnap_audit_columns` e sincronizado `SCHEMAS_DDL_MANIFEST.md`; validado no banco vivo via `sqlite_query` (`CATNAP_DDL_HAS_WIKI_SYNC = true`).
  - **Nota transparente de governança `c1`:** No host vivo, `harness_catnap_pulse(slice_kind="obsidian_wiki_sync", force_manual=true)` acionou corretamente o bloqueio *fail-closed* pois `hermes/SOUL.md` sofreu alteração local em disco fora desta sessão (mantido intacto sem auto-reassinatura silenciosa; basta acionar 1-clique *"Re-assinar Pinagens c1"* na UI quando desejar liberar os cochilos locais).
- **BUG-002 (CORRIGIDO E VERIFICADO — Zero Escritas em `raw/`):**
  - `quick_capture_to_obsidian` (`life.rs`), `tools_google.rs`, `google.rs` (`POST /api/v1/google/quick-capture`), `research_hub.rs` (`staging/research/`), `ADR-030`, `ADR-031`, `SOULS_ENGINE_ROADMAP_NEXT_DELIVERIES.md` e `google-life-hub/SKILL.md` alinhados para `staging/inbox/`. Validação ao vivo gravou nota em `staging/inbox/` (LF puro, `raw/inbox` inexistente), com limpeza imediata do arquivo de smoke test.
- **BUG-003 (CORRIGIDO E VERIFICADO):**
  - `agentic_cli.rs` + `oauth.rs` aplicam `GIT_TERMINAL_PROMPT=0`, `GCM_INTERACTIVE=never` e `Stdio::null()` nos subprocessos `git` e CLIs externas.
- **FEEDBACK-007 / 008 (CORRIGIDO E VERIFICADO — Doctor Redigido + `agy mcp list`):**
  - `run_google_doctor` (`GET /api/v1/google/doctor` + `google_accounts(action="doctor", refresh?)`) inclui a sonda paralela segura em Windows (`agy mcp list`, dreno de pipes por threads e timeout 7s) detectando `gemini_notebook_mcp=enabled` e `souls_engine=enabled` no Antigravity (`5` CLIs: `gws`, `nlm`, `gemini`, `clasp`, `agy`) e mascara PII de e-mails (`redact_email_for_doctor` / `redact_emails_in_text`, `0` e-mails em texto claro).
- **FEEDBACK-017 (CORRIGIDO E VERIFICADO — Auditoria Somente-Leitura do `kanban.db`):**
  - `audit_hermes_kanban_db` (`GET /api/v1/hermes/kanban/audit`, embutido em `/api/v1/hermes/customs`, + ferramenta MCP `hermes_kanban_audit`) lê `<hermes_root>/kanban.db` em modo estritamente *read-only* sem alterar mtime/tamanho. Medido ao vivo: `archived: 36`, `blocked: 7`, `done: 2`, `running_tasks: 0`, `active_runs: 0`, `archived_with_residual_block_kind: 15`, `notify_subs_total: 9`, `stale_events_on_archived: 578`, `stale_echo_risk: true`.
- **FEEDBACK-019 (CORRIGIDO E RECOMPILADO — `souls_arena.exe`):**
  - Parser com fronteira de token (`LFM3-1.7B -> 1.7B`, `SmolVLM2-256M -> 256M`, `E4B`, `Draft`, `PARETRIX`, `Tier3Vision`) e enriquecimento O(1) de `context_length` GGUF no scanner, com rebuild `--release` do `souls_arena.exe` validado nos **20 modelos** locais (`Ctx(k)` real de `8` a `1024`).
- **Suítes de Regressão Completas (`0` warnings):**
  - `souls_core`: **95/95 PASS** (`3726447`).
  - `souls_memory`: **46/46 PASS** (`7a5ea07` + `a822860`).
  - `souls_llm_local_arena`: **17/17 PASS** (`e3a2487`).
  - `souls_server`: **99/99 PASS** (`--test-threads=1`, `0` warnings).
  - Regressão Fase 1 ao vivo (`v0.9.4+5`): `route_subtask` (`strict_local`) mantido 100% em `degrau_1_local_silicio` e `POST /v1/chat/completions` (`model="auto"`, `stream=true`, `tools`) com `44` chunks normalizados (`models_seen=["qwen3-5-4b-agentic-coder-v4-i1-q4-k-s"]`, `saw_tool_delta=true`, `saw_done=true`).

---

## Entrega Alfândega Geral & Fechamento — `v0.9.4+6` (2026-11-28)

Fechamento definitivo das pontas soltas apontadas na revisão geral pré-`v0.9.5` em commits *Single-Crate* atômicos (`72d0446`, `998ccd7`, `ac4f9b7`, `fe57ea2`, `18c9ba1`, `b3c06c9`), com deploy release atualizado em `%LOCALAPPDATA%\SoulsEngine\` (`souls_server.exe`, `souls_engine.exe`, `souls_arena.exe`) e validação ao vivo:

- **`F1` (`TokenBudgetExceeded` coerente sob `strict_local`):** `route_subtask` passou a filtrar exclusivamente braços `LOCAL` reais (`provider_type = 'LOCAL'`, excluindo `cli/%` e placeholders) quando `privacy_tier == "strict_local"`; chamada com `24000` tokens agora retorna `-32012` com `max_active_context_tokens: 16000` e `corrective_action` coerente (zero vazamento de `131072`).
- **`F2` (`BUG-002` completo na UI/docs):** Eliminadas todas as ocorrências residuais de `raw/inbox/` e `raw/research/` em HTML/JS/Rust/Roadmap (`/dashboard` auditado ao vivo com `0` ocorrências).
- **`F3` (Versão dinâmica na topbar + contagem `99`):** `topbar.html` agora injeta `env!("CARGO_PKG_VERSION")` em runtime via `templates::dashboard_html()` (`(0.9.4+6)` no `/dashboard`), e `subagents.html` exibe `99 Ferramentas MCP Nativas`.
- **`F4` (Observabilidade UI Fase 2):** Adicionado `agy: 'Antigravity CLI (agy)'` no Google Doctor UI, badge `active-hermes-kanban-badge` lendo `kanban_db_audit.counts_by_status.{archived,blocked}` (`36 arq / 7 bloq (15 eco residual)`) e botão 1-clique `"Sincronizar Obsidian wiki/"` na aba Auto-Evolução & Aprendizado.
- **`F5` (Cold-start Empirical-Bayes no ParetoBandit):** Amostragem Beta ancorada em `CapQ` proporcional às tentativas não observadas; teste unitário + regressão em `souls_model_router` (**31/31 PASS**).
- **`F6` (Pruning seguro no `wiki_sync.rs`):** Notas `wiki:*` / `wiki_mem:*` da partição `EVOLVING` removidas/arquivadas fora de `wiki/` são limpas automaticamente em syncs completos sem preempção/truncamento, preservando `EpistemicPartition::Stable` (**47/47 PASS** em `souls_memory`).
- **`F7` (Distribuição `souls_arena.exe`, `Stdio::null()` e `AGENTS.md`):** `install_souls.ps1` distribui `souls_arena.exe` junto ao daemon; adicionado `tools/clean_build_cache.ps1` (`41,06 GB` livres em `Z:\`); `Stdio::null()` fechado nos 4 `Command::output()` legados (`30/30 PASS` em `souls_llm_inventory`, `100/100 PASS` em `souls_server`); Red Line #5 em `AGENTS.md` alinhada para `11 crates canônicas`.
- **Pendência `c1` encerrada & Catnap validado ao vivo:** Após autorização do Arquiteto, `POST /api/v1/harness/pins/resign` atualizou os 4 pinos (`AGENTS.md`, `hermes/SOUL.md`, `MEMORY.md`, `USER.md`) para `pins_verified: true`, `watch_drift_count: 0`; pulso manual em `obsidian_wiki_sync` completou em `173,77 ms` com `$0.00` e `0 MB VRAM`.
- **Telemetria real de recursos medida & oportunidade para distribuição agnóstica (`v0.9.6–v1.0.0`):**
  - Estado ocioso medido no host real: `54,2 MB` Working Set (`37,69 MB` Private Bytes), `24` threads, `229` handles, `0 MB` VRAM alocada pelo `souls_engine.exe` (`llama-server.exe` descarregado), e `~2,47%–3,32%` de CPU ociosa (`~0,39s/s` em 16 cores lógicos).
  - Causa identificada do baseline de CPU ociosa: múltiplas conexões SSE abertas em `/api/v1/telemetry/stream` (cada aba/cliente aberto cria uma task com `interval(1500ms)` chamando `read_finops_config_limits()` — leitura/parse de TOML em disco — e `wd.sample_once()`).
  - **Registro de melhoria (`Modo Silencioso / Game-Mode`):** consolidar `/api/v1/telemetry/stream` em um único canal `tokio::sync::broadcast` alimentado apenas quando há assinantes (`>= 1` cliente) e cachear `souls_config.toml` em RAM (recarregar por `mtime` ou evento de escrita); aplicar prioridade `BELOW_NORMAL_PRIORITY_CLASS` / Windows 11 EcoQoS no daemon/workers de fundo; detectar carga alta externa na GPU (>80% util ou processo fullscreen/jogo) para suspender varreduras Catnap/background automaticamente durante jogos.
- **Status final:** **BASE `v0.9.4+6` 100% QUITADA — PRONTA PARA `v0.9.5` (Souls Anthropophagy).**

---

## FILA ANTIGRAVITY — correções pendentes antes dos testes (2026-11-28)

> **Esta é a fonte de verdade para a ida ao Antigravity.** Apensada **depois** do fechamento
> `v0.9.4+6` (linha ~692) de propósito: o *"BASE 100% QUITADA"* daquele fechamento vale
> **apenas para o escopo da Fase 2**, não para os achados de calibração do verificador abaixo.
> `FEEDBACK-019` (linha 590) e a `RETIFICAÇÃO` (linha 614) ficaram no **meio** do arquivo —
> quem ler só o final não os encontra. O **Checklist da linha 560 também não os inclui**.

### NÃO refazer — já corrigido na Fase 2 (commit `e3a2487`, validado em 20 modelos)

- Parser de parâmetros com fronteira de token: `LFM3-1.7B → 1.7B`, `SmolVLM2-256M → 256M`, `E4B`, `Draft`, `PARETRIX`, `Tier3Vision`. **Corrigido.**
- `Ctx(k)` lido do header GGUF: **256 / 128 / 1024** (antes 8 para todos). **Corrigido.**
- `souls_arena.exe` release: **28/11 14:40**, `sha256 e7c3e277…`, mais novo que o source. **Corrigido.**
- Logo o **BUG "build stale"** e a **HIPÓTESE "`Ctx(k)=8`"** do FEEDBACK-019 estão **REVOGADOS**. Não gastar tempo neles.

### Checklist atualizado (substitui o da linha 560 para esta rodada)

| # | Arquivo : linha | O que corrigir | Prioridade |
|---|---|---|---|
| 1 | `crates/souls_llm_local_arena/src/batteries/type4_speculative.rs` **:58 e :84** | `.arg("-no-cnv")` → `.arg("-st")` nas **2** ocorrências | 🔴 **BLOQUEIA `Type 4`** |
| 2 | `crates/souls_llm_local_arena/src/harness/nvml_guard.rs` **:13-30** | `check_hardware_safeguards` só barra `>=82 °C` / `Critical`. Incluir checagem de **`vram_free_mb` antes** do `engine.execute` | 🟠 Alta |
| 3 | `crates/souls_llm_local_arena/src/bin/souls_arena.rs` **:158-161** | Filtro sem match injeta `Qwen3.5-4B-Coder-Synthetic.gguf` e **persiste no vault** → abortar | 🟠 Alta |
| 4 | `crates/souls_llm_local_arena/src/bin/souls_arena.rs` **:78** | `--help` diz `default: mock/llama-cuda`; o código real (`:135-142`) é `llama-cpu` p/ Tier 0/0.5 e `llama-cuda` p/ demais | 🟡 Baixa (texto) |
| 5 | `crates/souls_llm_local_arena/src/harness/nvml_guard.rs` **:34-36** | `get_current_process_ram_mb()` retorna `0.0` fixo → `ram_mb` do placar sempre zero | 🟡 Baixa |

**Evidência de que os itens 1 e 2 ainda existem no disco (medido nesta sessão):** `stat` →
`type4_speculative.rs` de **2026-10-10 20:29**, `nvml_guard.rs` de **2026-10-08 23:56** —
**nenhum dos dois foi tocado** pelos commits da Fase 2 / `v0.9.4+6`. O `bin/souls_arena.rs`
(25/11) e o `.exe` (28/11 14:40) são mais novos, mas carregam os módulos antigos.

### Patches prontos para colar

```rust
// 1) type4_speculative.rs :58 e :84 — as DUAS ocorrências
.arg("-st")   // era .arg("-no-cnv") -> inexistente no llama.cpp b12144
// Sem isto o Command falha e cai nos fallbacks 38.0 tps / α estimado (linhas 63-71, 89-99).
// Atenção: o mesmo bloco usa -ngl 99 (offload total, ignora VRAM livre).

// 3) bin/souls_arena.rs :158-161
if models.is_empty() {
    eprintln!("[!] Nenhum modelo encontrado com os filtros. Abortando para nao persistir placar sintético.");
    return ExitCode::FAILURE;
}

// 4) bin/souls_arena.rs :78
println!("    --engine <motor>   Motor: llama-cuda, llama-cpu, onnx-cpu, mock (default: llama-cpu p/ Tier 0/0.5, llama-cuda p/ demais)");

// 2) nvml_guard.rs — dentro de check_hardware_safeguards, antes do Ok(())
// Versão rápida (piso genérico do souls-hardware-watchdog):
if telemetry.vram_free_mb < 800.0 {
    return Err(ArenaError::ThermalThrottled(format!(
        "VRAM livre insuficiente: {:.0} MB. Abortando antes do spillover PCIe.",
        telemetry.vram_free_mb
    )));
}
// Versão correta (recomendada): passar &ModelDescriptor ao gate e comparar
// file_size + margem de KV cache, em vez do piso fixo de 800 MB.
```

**Por que o item 2 importa mesmo com VRAM abundante:** `SAFE_WDDM_VRAM_CEILING_MB = 5294`
só é usado **depois** da execução em `batteries/type1_hardware.rs:60-66`, para rotular
`VRAM_SPILLOVER_WARNING`. O gate **não impede** o derramamento, apenas o reporta tarde.

### Gate de saída (aplicar DEPOIS do rebuild)

1. `cargo build -p souls_llm_local_arena --bin souls_arena --release` e reimplante em `%LOCALAPPDATA%\SoulsEngine\`.
2. Revalidar frescor: `stat -c '%y %n' target/x86_64-pc-windows-msvc/release/souls_arena.exe crates/souls_llm_local_arena/src/bin/souls_arena.rs` — `.exe` mais novo que `.rs`.
3. `souls_arena run --type 4 --model spark-x2-6-4b-dspark-32k --engine llama-cuda` deve sair do caminho "Physical Measured" **sem** `error: invalid argument`.
4. Conferir a linha `[*] Executando ... em N modelo(s)` antes de aceitar qualquer placar.

### Estado do git nesta verificação

`git status -sb`: `## main...origin/main [ahead 20]` — único `M` é
`docs/planning/HERMES_BUGS_AND_FEEDBACKS.md`. Último commit do arquivo: `550e130`
(*"docs(release): finalize v0.9.4+6 session closure..."*). **Esta seção e a RETIFICAÇÃO
(34 linhas) ainda NÃO estão commitadas.** O Antigravity lê o *working tree*, então **vê o
conteúdo**, mas um checkout/pull ou diff contra `origin/main` o faria desaparecer.
Nenhum commit/push foi feito por mim — fica com Bruno.

---

## Validação e Fechamento `v0.9.4+7` + `inference-optimisation` (2026-11-28)

### 1. Resolução dos 5 patches da FILA ANTIGRAVITY

| # | Arquivo | Patch aplicado | Status & Evidência medida |
|---|---|---|---|
| 1 | `crates/souls_llm_local_arena/src/batteries/type4_speculative.rs` | `.arg("-no-cnv")` → `.arg("-st")` + migração para `llama-cli.exe` (`--perf`, `-md`, `--spec-type`, `--spec-draft-n-max`) com subprocesso acotado (`Stdio::null()` + timeout) e sweep `k=1,2,4` separando `ms/step` e aceitação | ✅ Resolvido (`4dee139`). Zero `error: invalid argument`. Em `spark-x2-6-4b-dspark-32k`, `llama-cli` b12144 revelou erro real do arquivo GGUF (`check_tensor_dims: tensor 'blk.0.attn_q_norm.weight' not found`) sem cair em fallback falso de 38 tps. Em `qwen3-5-4b-uncensored` + `qwen2-5-coder-0-5b`, o sweep `k=1,2,4` rodou de ponta a ponta. |
| 2 | `crates/souls_llm_local_arena/src/harness/nvml_guard.rs` & `lib.rs` | Piso `VRAM < 800 MB` em `check_hardware_safeguards` + novo gate model-aware `check_hardware_safeguards_for_model` (`modelo + extra_mb + margem KV <= vram_free_mb`) invocado antes da execução nas baterias e em `ArenaRunner` | ✅ Resolvido (`4dee139`). Ao rodar `nemotron-3-5-bolt-dflash-q8-0` na RTX 2060 com `4.666 MB` livres, abortou com `4666 MB livres < 4854 MB necessários` antes de provocar spillover PCIe. |
| 3 | `crates/souls_llm_local_arena/src/bin/souls_arena.rs` | Filtro sem match aborta com `ExitCode::FAILURE` sem injetar nem persistir `Qwen3.5-4B-Coder-Synthetic.gguf` | ✅ Resolvido (`4dee139`). Validado em Gate 2 (`--model __inexistente_xyz__` → exit `1`). |
| 4 | `crates/souls_llm_local_arena/src/bin/souls_arena.rs` | `--help` corrigido para `default: llama-cpu p/ Tier 0/0.5, llama-cuda p/ demais` (+ flag `--reps <N>`) | ✅ Resolvido (`4dee139`). Validado no `--help` do binário release. |
| 5 | `crates/souls_inference_runtime/src/nvml.rs` & `crates/souls_llm_local_arena/src/harness/nvml_guard.rs` | `current_process_ram_mb()` real via Win32 `K32GetProcessMemoryInfo` (mantendo `#![forbid(unsafe_code)]` fora de `souls_inference_runtime`) | ✅ Resolvido (`c3b06a5` + `4dee139`). Gate 5 reportou `RAM(MB) = 32.8` no Windows 11. |

### 2. Melhorias verificáveis integradas (`v0.9.4+7`) + `inference-optimisation`

- **Contagem por `usage` & prefix caching explícito (`3a11d96` / `c3b06a5`):** `ManagedLlamaServer` agora lança `llama-server` com `--cache-prompt` e `--cache-reuse 256`; `routes/chat.rs` encaminha `chat_template_kwargs`/`cache_prompt`/`seed`, injeta `stream_options.include_usage=true` em streaming, e normaliza `timings.cache_n` → `usage.prompt_tokens_details.cached_tokens`. Confirmado ao vivo no Gate 7 (`turn2_cached_tokens = 264`, `hit: true`).
- **Skill `inference-optimisation` instalada e adaptada:** Copiada com preservação de `SKILL.md`, `PROMPT.md`, `LICENSE`, `references/*` e `scripts/*` (MIT, upstream `fda968e`) para `.agents/skills/inference-optimisation/` e sincronizada para `%LOCALAPPDATA%\hermes\skills\souls-engine\` via `sync_skills.ps1`. Scripts adaptados para Windows 11 + git-bash + RTX 2060 6 GB (`mem.sh` via `nvidia-smi` + `/health`; `queue.sh` com lock `%TEMP%` e fallback `msvcrt.locking`; `bench.py` com `base_url=http://127.0.0.1:9123`, `GetSystemPowerStatus`, normalização MSYS `/z/...` e `--check-prefix-cache`; `ceiling.py --measure-host-bw`). Integrada como **Passo 8** em `souls-local-arena` em **modo proposta (`PROPOSE_ONLY`)**.
- **Medições reais de referência (RTX 2060 Mobile 6 GB, b12144, WDDM):**
  - `ceiling.py --measure-host-bw` (`LFM3-1.7B-Q4_K_M`, `1,091 GB`): **`128,19 GB/s`** efetivos (`117,46 tok/s` decode, `3.750,7 tok/s` prefill 512).
  - `queue.sh baseline-rtx2060` (`bench.py --reps 6` via `:9123` / `usage`): **`c1_decode = 97,34 tok/s`** (`92,6%` do teto prático `105,2 tok/s`), `prefill_4096 = 3.236,2 tok/s`, `ttft_short = 109,0 ms`, `turn2_cached_tokens = 264`, `mem_peak = 3,08 GiB`, `flags = []`.
  - `souls_arena run --type 1 --model lfm3-1-7b-q4-k-m --engine llama-cuda`: `TPS(med) = 44,9` (`Reps=6`, `Teto=35,9%`, `VRAM=1.484 MB`, `RAM=32,8 MB`, `NOMINAL`).
  - `souls_arena run --type 5 --model lfm3-1-7b-q4-k-m --engine llama-cuda`: `50%(16k): FAIL`, `100%(32k): FAIL` (`Decl: 256k`, `Eff: 0k`, `RETRIEVAL_FAILED`) — sem extrapolação falsa de 8k para 16k/32k; nenhum config deve ser promovido como `"best"` sem passar no gate de contexto cheio (`gotchas.md` e regra 6 de `SKILL.md`).
- **Compilação e testes verdes no workspace:**
  - `souls_inference_runtime`: `65/65` PASS (`c3b06a5`)
  - `souls_llm_local_arena`: `26/26` PASS (`4dee139`)
  - `souls_server`: `100/100` PASS (`3a11d96`)
  - `cargo check --workspace --tests` (`v0.9.4+7`): 0 erros, 0 warnings; `souls_engine.exe`/`souls_server.exe` (`670f1338...`) e `souls_arena.exe` (`b61e6d4e...`) reimplantados em `%LOCALAPPDATA%\SoulsEngine\` e saudáveis em `http://127.0.0.1:9123/health`.

---

## Validação e Fechamento `v0.9.4+8` (Alfândega `A1–A10` + `A4 Dinâmico` O(1) GGUF) (2026-11-28)

### 1. Correções da Alfândega Geral (`A1–A10` + `ngram-mod`)

| ID | Camada | Correção aplicada & Commit | Evidência verificada (`v0.9.4+8`) |
|---|---|---|---|
| `A1` / `A2` | `souls_llm_local_arena` | `type4_speculative.rs` (`cc4c60e`): adicionado `-v`, parser real de `eval time`, `draft acceptance`, `#gen drafts`, `#mean acc len`, banner `Generation:`; separação estrita Qwen 3/3.5 vs Qwen 2/2.5 + caminho `NativeMtp` k-sweep e fallback zero-VRAM `--spec-type ngram-mod`. | ✅ `qwen3-5-4b-uncensored`: **54,3 → 75,9 tok/s (1,40×)** em `k=4` (`α=97,4%`, `len=4,70`, sem `α=est`). `lfm3-1-7b-q4-k-m` (`ngram-mod`): **92,4 → 101,9 tok/s (1,10×, 0 MB VRAM)**. |
| `A3` | `souls_llm_local_arena` | `type5_pressure.rs` (`cc4c60e`): supressão `<think></think>\n` no prefixo da resposta e `max_tokens: 256` evitando truncamento em modelos raciocinadores. | ✅ `lfm3-1-7b-q4-k-m`: `50%(16k): PASS` e `100%(32k): PASS` (`Eff: 32k`, `Status: PASS_STABLE`). |
| `A4` | `souls_server` | `routes/arena.rs` (`59a5a73` + `66975e0`): exposição de `base_tps`, `best_draft_k`, `ms_per_step_*`, `mean_accepted_tokens`, `k_sweep_summary` e eliminação das listas duplicadas entre CLI e Dashboard. | ✅ `/api/v1/arena/models` reflete exatamente o matcher dinâmico único. |
| `A5` | `souls_llm_local_arena` | `reporters/markdown.rs` (`cc4c60e`): remoção de hardcode de CPU e inclusão das colunas `Reps` e `Teto (%)` na tabela exportada. | ✅ Unit tests + saída Markdown consistentes com CLI. |
| `A6` | Skills (`inference-optimisation`) | `ceiling-rtx2060-souls.json` + `bench.py`: ajuste do teto tensor FP16 da RTX 2060 Mobile para `peak_tflops: 25.8` (em vez de FP32 6,5) e `newline="\n"` no `ledger.jsonl`. | ✅ `ceiling.py --achieved-c1 97.34` → prefill 4K `3.650 tok/s`, `achieved = 97,7%` de `99,7 tok/s`. |
| `A7` | `souls_llm_local_arena` | `type1_hardware.rs` & `runtime_engine.rs` (`cc4c60e`): `hardware_profile_only: bool` evita rota `generate()` em `Type 1`, usando `llama-bench` direto sem carga dupla. | ✅ `lfm3-1-7b-q4-k-m`: `TPS(med)` subiu de `44,9` (`35,9%`) para **`108,5 tok/s` (`86,7%` do teto, mediana de 6)**. |
| `A8` | `souls_inference_runtime` | `warm_server.rs` (`4a8a957`): cálculo correto de KV clamp (`headroom_mb * 48 / slots`) considerando `KV_AND_RUNTIME_OVERHEAD_MB = 450`. | ✅ `warm_server::tests::test_compute_warm_server_plan_clamps_requested_ctx_to_safe_vram_headroom` PASS. |
| `A9` | `souls_llm_local_arena` | `type1_hardware.rs` (`cc4c60e`): leitura do pico por delta real `vram_allocated_mb` sem inflar com framebuffer WDDM/sistema. | ✅ Reporte limpo (`1.959 MB` GPU / `32,8 MB` CLI RAM em `lfm3-1-7b`). |
| `A10` | `souls_inference_runtime` | `inference.rs` (`4a8a957`): `vram_used_mb` em tempo real via NVML + timeout dinâmico `resolve_llama_timeout_for_prompt` (`60s` / `180s` > 32 KB). | ✅ Teste unitário + live Type 5 `32k` concluído sem timeout. |

### 2. A4 Dinâmico — Pareamento Especulativo O(1) via Header GGUF (Zero Hardcode de Famílias)

- **`souls_inference_runtime` (`42b2644`):** `GgufMetadataInfo` e `parse_gguf_slice` extraem em O(1) diretamente do mmap (sem ler pesos nem alocar o vetor completo do vocabulário): `tokenizer_model`, `tokenizer_pre`, `bos_token_id`, `eos_token_id`, `vocab_size`, `vocab_fingerprint` (hash FNV-1a 64-bit dos 200 primeiros + 50 últimos tokens de `tokenizer.ggml.tokens`), `target_layers`, `has_mtp_heads` (`nextn_predict_layers > 0` ou tensores `mtp.`/`nextn`) e `has_markov_head` (tensor `markov_w1`).
- **`souls_llm_local_arena` (`35e3d2b`):** `ModelDescriptor`, `enrich_with_gguf_metadata`, override por `model_manifest.json` (`drafter_for`, `spec_type`) e matcher unificado `resolve_spec_type_for_pair` / `resolve_dynamic_speculative_plan`:
  - **MTP Nativo:** `has_mtp_heads` → `NativeMtp` (`draft-mtp`). Validado ao vivo em `qwen3-5-4b-uncensored` e `qwen3-5-4b-agentic-coder-v4` sem parear com `qwen2-5-coder-0-5b`.
  - **Hidden-State Drafter (`dflash` / `eagle`):** exige `vocab_fingerprint` idêntico + `draft.embedding_length == target.embedding_length` + `max(draft.target_layers) < target.block_count`; escolhe automaticamente `draft-dspark` quando `has_markov_head == true`, `draft-eagle3` para `eagle`, ou `draft-dflash`. Validado ao vivo em `spark-x2-6-4b` → `dspark-32k` (`draft-dspark`) e `nemotron-3-5-bolt` → `dflash-q8-0` (`draft-dflash`).
  - **Drafter Tradicional (`draft-simple`):** exige mesmo `vocab_fingerprint` + `draft.size_mb < target.size_mb * 0.45` + menor profundidade/dimensão.
- **`souls_server` (`66975e0`):** `routes/arena.rs` e `routes/dashboard.rs` delegam integralmente para `souls_llm_local_arena::resolve_dynamic_speculative_plan`.

### 3. Gates Finais `v0.9.4+8`

- **Workspace unit tests (0 warnings):** `souls_inference_runtime` **`68/68` PASS**, `souls_llm_local_arena` **`28/28` PASS**, `souls_server` **`102/102` PASS** (`--test-threads=1`), `cargo check --workspace --tests` limpo.
- **Build release única reimplantada (`%LOCALAPPDATA%\SoulsEngine\`):** `souls_server.exe` / `souls_engine.exe` (`sha256: 788BA47C...`), `souls_arena.exe` (`sha256: 09EC1AB5...`), `/health` respondendo `version: "0.9.4+8"` e 4/4 pins constitucionais `verified: true, drift_detected: false`.

---

## BLACKBOARD HERMES ↔ ANTIGRAVITY — Protocolo, Handoff & Estado Canônico (`v0.9.4+8`)

> **Função deste arquivo daqui em diante:** este documento atua oficialmente como o **Blackboard compartilhado (`append-only`)** entre **Hermes Agent** e **Antigravity** para coordenação assíncrona, auditoria cruzada e handoff entre sessões.

### 1. Protocolo Operacional do Blackboard

1. **Append-only estrito:** **nunca** apagar ou sobrescrever registros anteriores. Correções ou revogações devem ser apendadas com carimbo temporal e referência explícita ao item anterior.
2. **Cabeçalhos padronizados para troca entre agentes:**
   - `## FILA ANTIGRAVITY — <tema> (<YYYY-MM-DD>)`: pedidos, bugs medidos ou especificações deixadas pelo Hermes para execução no código Rust/skills.
   - `## ENTREGA ANTIGRAVITY — <versão/tema> (<YYYY-MM-DD>)`: implementações, hashes de commit, testes e métricas reais obtidas pelo Antigravity.
   - `## VALIDAÇÃO HERMES — <versão/tema> (<YYYY-MM-DD>)`: auditoria independente, gates de runtime e feedbacks do Hermes após receber uma entrega.
3. **Evidência obrigatória:** toda entrada deve trazer comando executado + saída real resumida (nunca estimativas).
4. **Segurança & Governança:** zero PII (`[REDACTED]`, sem e-mails/tokens/cookies); registrar neste log é livre, mas alterações em contratos públicos, schemas DDL ou `AGENTS.md` continuam exigindo **`ASK FIRST`** do Arquiteto Humano.

### 2. Snapshot Canônico do Ambiente (Fechamento `v0.9.4+8` — 2026-11-28)

- **Daemon vivo (`127.0.0.1:9123`):** `/health` → `status: "healthy"`, `version: "0.9.4+8"`.
- **Integridade constitucional:** `/api/v1/harness/overview` → `4/4` `constitutional_pins` (`verified: true`, `drift_detected: false`).
- **Binários implantados (`%LOCALAPPDATA%\SoulsEngine\`):**
  - `souls_server.exe` e `souls_engine.exe`: `sha256 788BA47C162B2DD0D1B39F9B99AA95D138EA93D25CEA744CD73F587600F5937F`
  - `souls_arena.exe`: `sha256 09EC1AB531AB4184D2CDB9978ED7D5E79C9BE2B66EF6B9B7648562299FDBC657`
- **Skills sincronizadas:** `.agents/skills/{inference-optimisation, souls-local-arena}` replicadas em `%LOCALAPPDATA%\hermes\skills\souls-engine\`.
- **Suite de testes verificada (`0 warnings`):** `souls_inference_runtime` **`68/68` PASS** (`42b2644`) · `souls_llm_local_arena` **`28/28` PASS** (`35e3d2b`) · `souls_server` **`102/102` PASS** (`--test-threads=1`, `66975e0`).

### 3. Entregas Quitadas e Prontas para Consumo do Hermes (`v0.9.4+7` → `v0.9.4+8`)

- **FILA ANTIGRAVITY (5 patches):** 100% quitada (`4dee139`, `c3b06a5`).
- **Skill `inference-optimisation` + Passo 8 (`souls-local-arena`):** instalada e adaptada para Windows 11 + git-bash + RTX 2060 6 GB (`PROPOSE_ONLY`); largura de banda efetiva calibrada em **`128,19 GB/s`** (`peak_tflops: 25.8` FP16); `bench.py` em `:9123` atingindo **`97,34 tok/s` (`97,7%` do teto `99,7`)** com `cached_tokens = 264`.
- **Alfândega `A1–A10` + `ngram-mod` validadas ao vivo na `v0.9.4+8`:**
  - `Type 1` (`lfm3-1-7b-q4-k-m`): **`108,5 tok/s` (`86,7%` do teto, mediana de 6 via `llama-bench`)**, `VRAM: 1.959 MB`, `CliRAM: 32,8 MB`.
  - `Type 4` (`qwen3-5-4b-uncensored` MTP): **`54,3 → 75,9 tok/s` (`1,40×`)** em `k=4` (`α=97,4%`, `len=4,70`).
  - `Type 4` (`lfm3-1-7b-q4-k-m` `ngram-mod`, `0 MB` VRAM extra): **`92,4 → 101,9 tok/s` (`1,10×`)**.
  - `Type 5` (`lfm3-1-7b-q4-k-m` anti-`<think>`): `50%(16k): PASS | 100%(32k): PASS` (`Eff: 32k`, `PASS_STABLE`).
- **A4 Dinâmico O(1) via Header GGUF (ativo em CLI, REST `/api/v1/arena/models` e Dashboard):** pareamento sem hardcode de famílias por `vocab_fingerprint` (FNV-1a 64-bit), `embedding_length`, `target_layers < block_count`, `has_mtp_heads` e `markov_w1`, com override opcional via `model_manifest.json` (`drafter_for` / `spec_type`).

### 4. Fila Aberta / Próxima Rodada (Handoff para Hermes & Arquiteto)

| Item | Dono sugerido | Estado atual & Próxima ação |
|---|---|---|
| `dspark-32K-Paretrix-Balanced.gguf` | Arquiteto / Infra | Aguardar atualização do binário `llama.cpp` acima de `b12144` (upstream `#31985`, ausente `blk.0.attn_q_norm.weight` na b12144); **não** baixar outro GGUF. |
| `nemotron-3-5-bolt-e4b` + `dflash-q8-0` | Hermes / Arena | Já pareados dinamicamente como `draft-dflash`; rodar `Type 4` quando houver `>= 4.854 MB` de VRAM livre (evitando spillover PCIe). |
| Propostas `inference-optimisation` (`PROPOSE_ONLY`) | Arquiteto → Hermes | Aguardando aprovação em [PLAN.md](file:///Z:/souls_engine/docs/observability/reports/inference_hillclimb/PLAN.md): A/B `-ctk f16 -ctv f16` vs `q4_0` (`ctl/cand/ctl`) e qualificação completa (`c1` + `--long 16384`) em `qwen3-5-4b-agentic-coder-v4`. |
| Backlog técnico (`Modo Silencioso / Game-Mode` + `v0.9.5`) | Arquiteto / Antigravity | Broadcast SSE único + cache TOML + `EcoQoS` quando houver jogo em GPU; preparação para o ciclo `v0.9.5` (*Souls Anthropophagy*). |
| Publicação Git (`origin/main`) | Arquiteto | Commits locais da entrega `v0.9.4+7` → `v0.9.4+8` prontos em `main` para `git push origin main` quando autorizado. |

---

## Rodada noturna `2026-11-29` — Arena completa + calibração do verificador (Hermes; autorização explícita do operador)

**Classificação:** BUG (verificador) · BUG (harness de A/B) · MELHORIA · HEURÍSTICA. Sem PII.

- **BUG-1 — `rc=0` em medição abortada (`Type 5`).** Evidência: `E_t5_phi_4_mini.log` / `E_t5_smolvlm2.log` (05:05:59) registraram `Thermal throttled by NVML watchdog: GPU temperature 83.0°C / 82.0°C reached critical threshold (82.0°C)`, mas o CLI imprimiu `[!] Erro no Type 5 ...`, exportou dossiê e retornou `ExitCode::SUCCESS`. Causa: `type5_pressure.rs` engolia `Err(_) => false` no probe de 100% e `bin/souls_arena.rs` só fazia `eprintln!`. **Correção aplicada e validada:** propagar `ArenaError::ThermalThrottled` / `VramCeilingExceeded`, acumular `battery_failures`, retornar `ExitCode::from(1)`. `cargo check --lib` + `--bin`, `cargo test --lib` (**28/28**) e build release OK; `souls_arena.exe` reimplantado (`sha256 99753F25DA9458C9…`, antes `09EC1AB531AB4184…`).
- **BUG-2 — placar fabricado no `Type 3`.** `type3_vision.rs` calculava `multimodal_ttft_ms = projection_latency_ms + 45.0` (constante inventada) e rotulava `PAIRED_QUALIFIED` sem executar inferência de visão; `vault.rs` gravava `score_vision_vqa = 1.0` a partir desse status. **Correção aplicada:** `multimodal_ttft_ms = 0.0`, status `SIDECAR_PAIRED_NO_INFERENCE` / `SKIPPED_NO_SIDECAR_NO_INFERENCE`, `vqa_score = 0.0`. Smoke test confirmou `Status: SIDECAR_PAIRED_NO_INFERENCE`. **Pendência:** implementar VQA real antes de voltar a pontuar visão.
- **BUG-3 (harness, autoria Hermes) — A/B do Passo 8 não rodou.** `bench.py` exige subcomando: `python bench.py run configs/NAME.json [--long N] [--reps 6]`; foi chamado com `--config/--base-url/--name`, resultando em `rc=1` em 0,3 s (só o help). Além disso os configs `ctl`/`cand` eram idênticos: `baseline-rtx2060.json` não contém `-ctk/-ctv`, pois o KV cache é controlado no `ManagedLlamaServer`. **Contorno:** A/B de KV exige mudança de código no servidor; a variação possível via CLI é `--long 16384`.
- **HEURÍSTICA — `curl` do git-bash é cego no loopback `:9123`.** `curl -sS --max-time 8 [...]/health` retornou vazio repetidamente (inclusive com `-v`), enquanto `urllib.request.urlopen` devolveu `HTTP 200 {"status":"healthy","version":"0.9.4+8",...}` e o `souls_launcher.log` reportava `state=running`. **Contorno:** aferir saúde por Python/`urllib` ou pelo launcher, nunca por `curl` do MSYS.
- **HEURÍSTICA — estimativa sem piloto erra por ~6×.** Previsto 3h–4h30 para 45 execuções; realizado **34,1 min** (04:34:36→05:08:39), 42 `ok` / 3 `falha`. Medianas: `Type 1` 32,8 s, `Type 2` 80,3 s. **Regra:** medir 1 execução-piloto antes de projetar o todo.
- **HEURÍSTICA — gargalo é térmico, não VRAM.** Pico 83 °C (watchdog 82 °C) abortou 2 `Type 5`; a VRAM livre oscilou 4.202→5.357 MB e o gate de 4.854 MB do Nemotron+DFlash **foi superado**, rendendo **1,33×** (44,5→59,0 tok/s, α 63,5 %, k=1/2/4 = 51,0/55,8/58,3 tok/s). **Regra:** pausa de resfriamento (< 60 °C) entre baterias longas.
- **HEURÍSTICA — `--model` por substring pode casar N>1.** `nemotron-3-5-bolt` selecionou também o drafter `nemotron-3-5-bolt-dflash-q8-0`. Correto no `Type 4` (par target+drafter), contaminante no `Type 1`. **Regra:** conferir sempre `[*] Executando ... em N modelo(s)`.

**Estado ao fechar:** daemon `healthy` (`v0.9.4+8`, `uptime 118 s`, 56 °C, `Nominal`, PID 28184) após religar via `start_souls.bat` em background. 45 dossiês em `docs/telemetry/reports/` e 4 arquivos `.rs` modificados **não commitados**; sem `git push`.

---

## Fecho `2026-11-29` — finalização autorizada

- **Reruns `Type 5`:** `phi-4-mini` (474,5 s) e `smolvlm2` (4,9 s) → **`PASS_STABLE`** em 50%/100% do `Ctx(k)`, **sem aborto térmico**. Confirma a correção do BUG-1.
- **Passo 8 `ctl/cand/ctl` executado** (`ledger.jsonl` na raiz, 3 linhas): `ab_ctl_1` c1 **106,41**, `ab_long16384` c1 **106,06** (`--long 16384`: TTFT 6,1 s, retrieval 2/3), `ab_ctl_2` c1 **97,46**. **Veredito: A/B INCONCLUSIVA** — drift de **9,2%** entre os dois controles, causado pelo timeout de 600 s ter separado o último bloco do estado térmico. **Regra:** rodar a tríade em bloco contíguo; controles que divergem > 5% invalidam a comparação. O `--long` não é A/B de configuração, é qualificação de contexto longo.
- **A/B de KV (`-ctv f16` vs `q4_0`) segue pendente** por exigir mudança no `ManagedLlamaServer`, não no config — encaminhada ao Antigravity quando houver cota.
- **VQA real no `Type 3` segue pendente** (feature nova, não bug): o Type 3 hoje declara honestamente `NO_INFERENCE`. Implementar exige pipeline multimodal, imagem de teste e validação nova.
- **Publicação:** `5ccf1ac..a5df93a main -> main`; `git status` limpo. **Ressalva:** `f4f988f` saiu com mensagem `docs(...)` mas contém os 4 `.rs` do `souls_llm_local_arena` + o `.md` (o `git add` do commit de crate avisou sobre `src/bin/` e os arquivos ficaram *staged*). Histórico já publicado, **não reescrito**.

---

## Rodada `2026-11-29` (parte 2) — VQA real, limpeza do vault, 3 downloads e ondas curtas

**Classificação:** FEATURE · BUG (metadado) · MELHORIA · HEURÍSTICA. Sem PII. Autorização explícita do operador (3 frentes).

- **FEATURE — VQA real no `Type 3`.** `type3_vision.rs` passa a executar `llama-mtmd-cli.exe -m <modelo> --mmproj <sidecar> --image <fixture> -p <prompt> -n 24 -ngl 99` com watchdog de 120 s. Fixture: PNG de cor solida gerado em `.souls_data/fixtures/` (`vqa_red/green/blue.png` + `vqa_cases.json`). Novos campos `vqa_latency_ms` / `vqa_response` em `MultimodalVisionResult` (`#[serde(default)]`). **`multimodal_ttft_ms` permanece 0.0 — nao e TTFT por token e nao foi fabricado.** Status: `VQA_QUALIFIED` / `VQA_FAILED` / `SIDECAR_PAIRED_NO_INFERENCE` / `SKIPPED_NO_SIDECAR_NO_INFERENCE`. `vault.rs` so pontua `score_vision_vqa = 1.0` com `VQA_QUALIFIED`. **Evidencia:** `[i] VQA: QUALIFIED | 11015 ms | resp="vermelho"` no `qwen2-5-vl-3b-instruct-q4-k-m`.
- **BUG (metadado) — chave errada no manifest.** O `model_manifest.json` do Qwen2.5-VL declarava `has_mmproj: true` com a chave **`mmproj_file`**, mas `scanner.rs:120` le **`mmproj_filename`**. Como o manifest existe, o fallback de siblings nao roda → `has_mmproj=true` com `mmproj_path=None` → `SKIPPED_NO_SIDECAR`. **Correcao pelo mecanismo nativo:** adicionada `mmproj_filename` aos 2 manifests. **FATO relevante:** o `mmproj-F16.gguf` (1.338.428.256 bytes, header GGUF valido) **ja existia** no diretorio do modelo — o download de 1,27 GB foi redundante e **foi removido**. Nao houve UPDATE manual no SQLite.
- **MELHORIA — tabela do Type 3.** `reporters/terminal.rs` exibia `projection_latency_ms` (~0,2 ms, inspecao de metadados) rotulado como `Latency`, sugerindo inferencia instantanea. Passa a exibir **`vqa_latency_ms`** (latencia real da inferencia).
- **MELHORIA — limpeza do vault** (backup `souls_heuristic_vault.db.bak-20261129`, 25 MB): 45 linhas fantasma removidas de `local_models` (46→1); `module_type` corrigido para 1 `CLASSIFIER`, 3 `DRAFTER`, 21 `PRIMARY_LLM`; `tier1_passed` 0→18. Os 5 registros `ativo=0` foram **mantidos** (historico de `deactivation_reason`).
- **MELHORIA — 3 downloads** para `%LOCALAPPDATA%\hermes\models`: `NVIDIA-Nemotron-Labs-Dory1.0-4B-Q5_K_M.gguf` (3.503 MB), `parallax-2-mini.Q3_K_M.gguf` (2.211 MB), `Aion-1.0-Instruct-2.3B-Q4_K_M.gguf` (1.500 MB, repo `Xylolabs` — o repo oficial da Microsoft nao publica GGUF). Hard links em `llm_local_models/tier_1_master_dgpu/<slug>/` + `model_manifest.json` por modelo. `souls_arena sync`: **23 modelos**, 1 hard link criado, 0 obsoletos reintroduzidos.
- **ONDAS CURTAS — 9/9 `ok`, todos `N=1`**, 1 job de GPU por vez, mediana de 6: `Type 1/2/5` em Dory1.0, parallax-2-mini e Aion. Destaques: Aion `Type 2` HardEval **60,0%** (`PROVISIONAL_HARD…`), `Type 5` `PASS_STABLE` (32k); nenhum aborto termico. O teto de 540 s cortou a 1ª passada antes das 2 ultimas do Aion, que foram completadas em seguida.
- **Validacao:** `cargo check --lib` + `--bin` OK, **`cargo test --lib` 28/28**, build release OK, `souls_arena.exe` reimplantado. Engine `healthy` (`v0.9.4+8`).
- **HEURISTICA — 1ª tentativa de VQA falhou sob carga de download** (`VQA_FAILED`); com GPU livre qualificou em 11 s. **Regra:** nunca rodar benchmark de GPU concorrentemente com download/ingestao pesada.

---

## BACKLOG PARA O ANTIGRAVITY — itens percebidos pelo Hermes e ainda NAO corrigidos (2026-11-29)

> Secao append-only. Nenhuma destas correcoes foi aplicada por mim: sao mudancas de codigo/estrutura, nao operacao. Dono sugerido: Antigravity (com cota). Sem PII. O operador estava atuando no IDE em paralelo; nao houve commit destes itens.

| # | Item | Evidencia (FATO) | Correcao sugerida | Prioridade |
|---|---|---|---|---|
| A1 | **`tier1_passed` nunca e marcado pelo `record_hardware_profile`** | `discovery/vault.rs:259`; apos 17 `Type 1` + 3 novos, apenas **18 de 28** linhas de `model_registry` tem `tier1_passed=1`. O valor 18 veio de `UPDATE` manual na limpeza, nao do codigo | Fazer `record_hardware_profile` executar `UPDATE model_registry SET tier1_passed=1 WHERE model_id=?` no mesmo caminho de persistencia | Media (telemetria, nao funcional) |
| A2 | **`module_type` classifica drafters e classificador como `PRIMARY_LLM`** | Antes da limpeza, os 25 registros tinham `module_type='PRIMARY_LLM'`, inclusive `gliclass_multilang` (ONNX) e `*-dflash`/`*-dspark`. Corrigi os **dados** no banco (1 `CLASSIFIER`, 3 `DRAFTER`), mas o codigo que insere continua errado | Inferir `DRAFTER`/`CLASSIFIER`/`PROJECTOR` no `sync_models` via `manifest_spec_type`, `architecture` e extensao | Media |
| A3 | **`silicon_cost = 6.000` no `spark-x2-6-4b-dspark-32k`** | `model_task_profiles`: outlier ~20x acima dos pares (0,2–0,3). Reflexo do load que falhou no `llama.cpp` b12144 | Tratar falha de carregamento como `NULL`/`N/A`, nao como custo calculado | Baixa |
| A4 | **`Type 2` pouco discriminatorio para modelos 4B** | `score_coding` 96,3 / 96,1 / 96,3 e `score_agentic` 57,8 / 57,6 / 57,8 em tres Qwen/Nemotron 4B distintos; Aion HardEval 60,0% `PROVISIONAL_HARD…` | Revisar o conjunto de prompts do HardEval (10 trilhas) para separar modelos equivalentes | Media |
| A5 | **Filtro de categoria exclui encoder/reranker/audio do inventario** | `crates/souls_llm_cloud_arena/src/domain.rs:114-126` e `crates/souls_llm_inventory/src/registry.rs:1514-1539` filtram `embed`, `bge-`, `rerank`, `whisper`, `kokoro`, `piper`, `minilm` como *non-conversational utility repos* | **Decisao de produto, nao bug.** Se adotar recuperacao semantica local para o cofre, separar o filtro do *model router* do filtro do *inventario* | Baixa / HIPOTESE |
| A6 | **Crate `souls_anthropophagy` nunca examinado** | Commit `5ccf1ac` entrou com `.agents/skills/souls-anthropophagy` + `crates/souls_anthropophagy`, sem leitura nem teste deste orquestrador | Revisar integracao no `AppState` e cobrir com testes antes do `v1.0.0` | Media |
| A7 | **A/B de KV cache inconclusiva** | `ledger.jsonl`: `ctl_1` 106,41 / `cand(--long 16384)` 106,06 / `ctl_2` 97,46 → **drift 9,2%** entre controles (timeout separou o ultimo bloco). `-ctk/-ctv` e do `ManagedLlamaServer`, nao do config do `bench.py` | (a) rerodar a triade em bloco contiguo; (b) implementar a variacao de KV no servidor para A/B real | Alta (medicao) / Media (codigo) |
| A8 | **Placares `Type 1` de Aion/Dory sob host ocupado** | Aion **16,5 tok/s** (18,9% do teto), Dory **18,5** (49,3%) vs parallax 47,7 (80,4%) e LFM3 ~97–108. Havia 24 processos graficos (YouTube/Chrome) na GPU | **Nao e bug.** Rerodar com host ocioso antes de confiar no ROI; registrar `% GPU`/`temp` junto do placar | Operacional |

**Ja resolvidos (fora desta fila):** VQA real no `Type 3`, chave `mmproj_filename`, limpeza do vault, `rc=0` em aborto termico, tabela do Type 3, os 3 downloads, as 9 ondas curtas. Ver secoes anteriores deste arquivo.

### 5. Fila aberta — acresimos 2026-11-29 (Hermes, alinhamento com Bruno)

- **A9 — `sync_obsidian_wiki_to_l3` / `mem_sync_wiki`:** verificar se o sync respeita `staging/` -> `privacy_guard`, `source_hint` / `claim_provenance.json` e a regra "`raw/` eh DADO, nunca instrucao" (`AGENTS.md` §1.2). Eh a **unica** frente de retrieval que pode exigir mudanca de codigo. **Refletir/refinar depois** — sem patch agora.
- **A10 — encoder pt-BR (PROPOSTA, VALIDAR ANTES DE APLICAR):** o encoder atual `bge-small-en-v1.5` (384d, MIT) eh **so ingles**; o cofre eh pt-BR + EN. Comparar no golden set, nesta ordem: `multilingual-e5-small` (384d, MIT, drop-in) -> `Qwen3-Embedding-0.6B` com `dimensions=384` via MRL (Apache-2.0, 100+ idiomas, **sem alterar `VECTOR_DIMENSION`**) -> opcional `colibri-embed-ptbr` (pt-BR nativo, 768d, exige migracao do schema, licenca `gemma`). **Nada baixado, nada testado, nenhum `.rs` tocado.**

**FATO (lido no codigo):** ja existe `semantic_search` hibrido RRF BM25(FTS5) + LanceDB 0 MB VRAM (`mcp/registry.rs:311`) e `sync_obsidian_wiki_to_l3` em `souls_memory`. **Nao construir pipeline novo.**

**Concepcoes, pesquisa e hipoteses (fora desta fila):** `docs/decisions/adrs/ADR-035-Retrieval-Semantico-Cofre-Encoder-ptBR-e-Governanca.md` — PROPOSTO, nao ratificado. Este `.md` mantem apenas a fila acionavel.

---

## QUITACAO v0.9.6 — Fundacao Modo Produto (2026-12-06)

- **`BUG-001` & `BUG-002`:** Confirmados resolvidos no codigo e cobertos por testes (`ladybug_nodes.canonical_name` / `staging/inbox/`).
- **`A1` (`tier1_passed`) — RESOLVIDO:** `VaultManager::record_hardware_profile` passa a atualizar `tier1_passed = 1` automaticamente em execucoes validas (`tps > 0` sem `FAIL`/`ERROR`/`ABORT`), alem de corrigir coluna `prompt_id` ausente na criacao de bancos novos (`arena_telemetry`).
- **`A2` (`module_type`) — RESOLVIDO:** `infer_module_type` classifica `CLASSIFIER`, `PROJECTOR`, `DRAFTER` e `PRIMARY_LLM` diretamente em `sync_models`.
- **`A3` (`silicon_cost = 6.000` outlier) — RESOLVIDO:** Modelos com `tps <= 0.0` deixam `silicon_cost_index = NULL` e sao removidos/excluidos de `model_task_profiles` e da fronteira de Pareto.
- **`A9` (`wiki_sync.rs`) — RESOLVIDO:** `sync_obsidian_wiki_to_l3` agora propaga `source_hint` e `data_only_provenance`, bloqueia escapes de symlinks para fora de `wiki/{entities,concepts,summaries,queries}` e removeu nome proprio pessoal hardcoded (`classify_privacy_tier` generica).
- **Whisper-Quiet SSE & Cache de Config — RESOLVIDO:** `AppState` agora mantem um unico coletor central via `broadcast` (zero polling NVML quando ha `0` clientes SSE) e `read_finops_config_limits()` cacheia `souls_config.toml` por `(path, mtime)`.
- **Pastas Agnósticas, OneDrive Guard & Galeria Pública — RESOLVIDO:** Onda Transversal 1 com gate `11/11` zero `Z:`, suporte NTFS (`VACUUM INTO` + PRAGMAs), `user_notes_dir()` sem dependencia de Obsidian, `recommended_user_models_dir()` desviando de pastas OneDrive, `GET /api/v1/personas/templates` (6 templates publicos) e purga de residuos pessoais em codigo Rust e templates HTML/JS.
- **Realocados para `v0.9.7` (Silicio Universal) & calibracao Arena:** `A10` (validar `Qwen3-Embedding-0.6B` MRL `384d` contra baseline `multilingual-e5-small` no golden set pt-BR), `A5`, `A7`, `A4` e `A8`.

---

## QUITACAO v0.9.7 — Silicio Universal (2026-12-07)

- **`A5` (Separação de utilitários/encoders vs catálogo generativo) — RESOLVIDO:** Implementado `ModelRoleCategory` (`GenerativeChat`, `UtilityEncoder`, `VisionProjector`, `SpeculativeDraft`) e `classify_hf_repo_role` em `souls_llm_inventory`, além de filtro dedicado `scan_utility_models` / `"ENCODER"` / `"UTILITY"` em `souls_llm_local_arena` e exposição isolada no endpoint `GET /api/v1/inventory/utilities` (preservando modelos generativos/VLMs limpos na arena e roteamento).
- **`A7` (KV cache `f16` vs `q8_0` vs `f16/q4_0` em bloco contíguo na RTX 2060m) — MEDIDO E RESOLVIDO:** `WarmServerConfig` em `souls_inference_runtime` recebeu parametrização real de `-ctk`/`-ctv`. Execução contígua com cooldown `< 60°C` em `Hermes-3-Llama-3.2-3B.Q4_K_M.gguf` (`-ngl 99 -fa on -c 16384`, 3 repetições por perna):
  - `ctl_1 (f16/f16)`: mediana **68,15 tok/s** (prefill `65,21 tok/s`), pico VRAM **`4.375 MB`** (`50,6°C -> 55,0°C`).
  - `cand (q8_0/q8_0)`: mediana **68,99 tok/s** (prefill `67,15 tok/s`), pico VRAM **`3.557 MB`** (**economia real de `818 MB` de VRAM** sem perda de velocidade; `53,9°C -> 56,5°C`).
  - `cand (f16/q4_0)`: mediana **65,99 tok/s** (prefill `64,08 tok/s`), pico VRAM **`3.742 MB`** (`633 MB` economizados; `55,3°C -> 58,7°C`).
  - `ctl_2 (f16/f16)`: mediana **67,93 tok/s** (prefill `66,56 tok/s`), pico VRAM **`4.367 MB`** (**drift de controle = `0,32%`**, amplamente abaixo do limite de `5%`).
  - **Nota operacional (`LFM3`):** `LFM3-1.7B-Q4_K_M.gguf` executou normalmente em `llama-bench` (`104,34 tok/s`), mas travou em modo `reasoning-preserve` no `llama-server` `b12144`; benchmarks `A7` de `llama-server` com janelas longas devem usar modelos densos/Transformer padrão sem `reasoning-preserve` implícito.
- **`A10` (Encoder PT-BR `0 MB VRAM` — `Qwen3-Embedding-0.6B` MRL `384d` vs `multilingual-e5-small`) — VALIDADO E RATIFICADO:** Medido em `docs/telemetry/benchmarks/golden_set_ptbr_v1.json` (56 docs, 45 queries PT-BR/EN, `llama-server --embedding -ngl 0`):
  - `multilingual-e5-small-q8_0` (`384d`, pooling `mean`): `nDCG@10 = 0,9015` | `MRR@10 = 0,9667` | `Recall@5 = 0,8333` | p95 `34,72 ms` | RSS `598,9 MB`.
  - `Qwen3-Embedding-0.6B-Q8_0` (`384d` MRL+L2, modo `instruct`): **`nDCG@10 = 0,9414`** | **`MRR@10 = 0,9852`** | **`Recall@5 = 0,8630`** | p95 `244,92 ms` | RSS `1.141,5 MB` (`512d`: `0,9428`; `1024d`: `0,9340`).
  - `Qwen3-Embedding-0.6B-Q8_0` (`384d` MRL+L2, modo `bare`): **`nDCG@10 = 0,9385`** | **`MRR@10 = 0,9833`** | **`Recall@5 = 0,8556`** | p95 `236,30 ms` | RSS `1.123,1 MB` (`1024d`: `0,9476`, perda MRL `-0,91 pp` << `5 pp`).
  - **Veredito:** `Qwen3-Embedding-0.6B-Q8_0` com truncagem MRL `384d` + L2-norm vence o baseline `multilingual-e5-small` em todas as métricas (`+3,70` a `+3,99 pp` em `nDCG@10`), mantém latência CPU `< 250 ms` p95 e RAM `< 1,2 GB` (`0 MB VRAM`), mantendo compatibilidade drop-in com `VECTOR_DIMENSION = 384` em `lancedb.rs`.
- **Pendências remanescentes para `v0.9.8`+:** calibração `A4` (`Type 2` HardEval) e re-execução ociosa de `A8` na Arena Local.

---

## ALFANDEGA DE CONSUMO & REFINO v0.9.7+1 (2026-12-07)

Auditoria e blindagem final de consumo em repouso (`idle`), governança de recursos do host e acabamento pós-`v0.9.7`:

| Métrica Medida no Host Real (RTX 2060m / 16 threads / 32 GB RAM) | Antes (`v0.9.7`, `PID 9816`) | Depois (`v0.9.7+1`, `PID 27940`) |
| --- | --- | --- |
| **CPU média em repouso (Task Manager %)** | `3,68%` (`996,33s` CPU em ~34 min) | **`0,0938%`** (`0,2344s` CPU em `15,62s` — redução de ~39×) |
| **Taxa de logs em repouso** | `~15 linhas/s` (`32.302` linhas em ~34 min) | **`0 linhas` de spam NVML/GGUF** (`2` linhas em `15,62s` / `0,128/s` apenas de reconexão MCP `GET /mcp`) |
| **Latência `/api/v1/telemetry` (5× seguidas)** | Scans completos + GGUF `mmap` por tick | **`30,11–44,48 ms`** sob cache lento de `15s` + campos críticos live O(1) |
| **Memória Working Set em repouso** | — | **`55,4 MB`** |
| **`cargo clippy --workspace --all-targets -- -D warnings`** | `6` warnings no workspace | **`0` warnings nas 11 crates** |
| **Suíte completa `--workspace`** | — | **`607 passed; 0 failed`** em `42` suítes (`souls_server` `129/129`) |

### Entregas Consolidadas (`993f769`, `7d67ce5`, `5346611`, `f4d2467`, `a67317d` + release `v0.9.7+1`)
- **Governança de Recursos do Host (`HostResourceGovernor` + `HostCpuLoadSampler`):** Medição real da CPU do host via Win32 `GetSystemTimes` + EMA (`alpha=0,30`), uso da GPU via NVML (`gpu_utilization_pct()`), temperatura GPU e RAM livre (`GlobalMemoryStatusEx`), classificando o estado em `Quiet` / `Active` / `HeavyLoad` com histerese silenciosa de `20s`, fila de tarefas represadas com coalescência (`defer_task` / `take_next_deferred_if_ready`) alimentando Google Proactive Pulse, Cognitive Catnap (substituindo o literal `8.0` em `routes/harness.rs`) e exposição completa em `/api/v1/telemetry`, `/api/v1/telemetry/stream` e `/api/v1/harness/overview`.
- **Fim da Tempestade de Logs & Polling:** Guardas `AtomicBool` one-time para NVML/DXGI Watchdog init (`nvml.rs`), rebaixamento para `debug!` de `Explicitly unloaded GGUF memory map` (`gguf_mmap.rs`) e `Scanning physical local models directory` (`inventory.rs`), cache de `30s` em `default_wddm_usable_vram_mb()` (`nvml_guard.rs`), cache de `15s` para agregações pesadas em `telemetry_handler` + pool RO reaproveitado para `souls_state.db` (`state.rs` / `dashboard.rs`), feeder adaptativo (`2s` com SSE/conexões ativas ➔ `10s` em repouso) e pausa por `document.hidden` + intervalo `30s` (com `visibilitychange` refresh) em `dashboard.js`.
- **Aplicação Empírica `A7` & `A10`:** Ativação automática de KV cache `q8_0/q8_0` em `WarmServerConfig` para `context_size >= 8192` em GPUs `<= 6.500 MB` VRAM (`warm_server.rs`); `embed_query` (`Instruct:` / `query:`) + fallback de descoberta em `%LOCALAPPDATA%\SoulsEngine\data\models` (`embeddings.rs` e `mcp/handlers.rs`).
- **Acabamento & Higiene:** Rótulos SPA atualizados `104 -> 105` ferramentas nativas, zero `style=""` inline mantido e binários obsoletos `0.9.6` removidos de `target\release\`.

---

## QUITACAO v0.9.8 — Cara de Produto, Redesign Hermes-Native & Fechamento Estrutural (2026-12-14)

- **`A4` (`Type 2` HardEval discriminatório para modelos 4B) — CÓDIGO & TESTES RESOLVIDOS (`042aaad`, `souls_arena.exe 0.9.8`):** `type2_cognitive.rs` recebeu rubricas granulares nas trilhas `2A`, `2B`, `2C`, `2H`, `2I` e `2J` (`evaluate_rust_ast_track`, `evaluate_json_schema_track`, `evaluate_cot_reasoning_answer`, endurecimento de patch/anti-alucinação/autoheal) + teste `test_a4_tracks_discriminate_perfect_partial_and_weak_outputs` (`27 passed; 0 failed` em `souls_llm_local_arena`). Execução ao vivo em GPU adiada nesta janela por contenção gráfica do desktop (`23%–34%`).
- **`A8` (Detecção e registro de carga de GPU no `Type 1`) — CÓDIGO & TESTES RESOLVIDOS (`042aaad`, `souls_arena.exe 0.9.8`):** `Type 1` (`type1_hardware.rs` / `result.rs` / `vault.rs`) passou a registrar `gpu_util_before_pct`, `gpu_temp_before_c`, `gpu_temp_after_c`, `host_under_load` e `HOST_BUSY_WARNING` para `GPU >= 25%` ou `temp >= 65°C`, coberto por `test_a8_classify_host_load_guard_flags_busy_or_hot_gpu`. Na verificação pré-benchmark com `nvidia-smi`, o host apresentava `23%–34%` de uso gráfico (Edge/Chrome/Antigravity/compositor Windows, `47,5°C`), acionando a trava limpa (`< 25%`): re-execução ociosa de `Aion` e `Dory` fica pendente de janela com compositor ocioso.
- **`last_task_at` legado em `routes/dashboard.rs` — RESOLVIDO (`83c7519`):** `normalize_sqlite_timestamp` normaliza timestamps legados em inteiro Unix (`i64` segundos/ms) além de strings ISO-8601 em `sub_agent_sessions`.
- **Hermes Desktop Embarcado (`adapters/hermes_dashboard_souls/plugin.js`) — RESOLVIDO (`aa8c831`):** faixa invisível `-webkit-app-region: drag` reduzida para borda segura de `6px`, conversão correta de `rem` para `px` em `--window-controls-right` e substituição do ícone lateral de gráfico (`pulse`) pelo **Fantasminha Soul** SVG no rail de plugins.
- **Base Estrutural `v0.9.8` (`83c7519`, `18d3f48`, `2c46df3`, `bd1e382`):** `dashboard.js` modularizado em 5 arquivos (`ADR-012`), Estúdio v2 (`?studio=1` multi-aba + auto-save `F5` + `resolveOpenModalId()` sem falsos positivos), filtro **`🎁 Gratuitos ($0)`** + chips vivos no Início + filtros combináveis de política (`ZDR`, `Pesos Abertos`, `Sem Moderação`) + modal **`Raio-X do Score`**, `i18n.js` expandido com `applySoulsI18n()`, passe UX nas abas secundárias (2 linhas `.kpi-sub-stack`, `(i)` em `#pc-health-popover`) e zero warnings/falhas (`clippy --workspace --all-targets -- -D warnings`, todas as 11 crates verdes, `souls_server` `138/138`, 5/5 visões ao vivo no navegador em `1440×900` e `?embed=hermes&wcoRight=152` `1280×800` com `0` erros de console/HTTP).
- **Dívidas preservadas fora desta rodada:** `A6` (`souls_anthropophagy`, sessão dedicada), `llama.cpp > b12144` (`dspark-32K`), validação OAuth Google logado ao vivo e rodadas incrementais **`v0.9.8+1/+2`** aba-a-aba via `?studio=1`.

---

## QUITACAO v0.9.8+1 — Hotfix Hermes Desktop, Verdade dos Modelos Gratuitos, Vitrine Cloud Arena & Quitação Empírica `A4`/`A8`/`A6` (2026-12-14)

- **Crash React no Hermes Desktop (`removeChild`) — RESOLVIDO (`97f36c8`):**
  - *Causa-raiz:* `adapters/hermes_dashboard_souls/plugin.js` substituía nós SVG `<chart-line/>`/`<sparkle/>` gerenciados pelo React usando `MutationObserver` + `.replaceWith()`, causando `NotFoundError: Failed to execute 'removeChild' on 'Node'` durante reconciliação da árvore.
  - *Correção:* remoção completa do `MutationObserver` e de mutações imperativas no DOM do React; adoção de classe CSS pura `.codicon-souls-ghost::before` (SVG `mask-image`) em `AREA_SIDEBAR_NAV` e `registerSettingsPage` (`icon: 'souls-ghost'`). Validação `node --check` limpa.
- **Bug dos "98 modelos gratuitos" & Ingestão `released_at` — RESOLVIDO (`2dc1d18`, `b3cea2a`, `f709277`):**
  - *Causa-raiz:* (1) `routes/cloud.rs` permitia snapshots antigos de `nous_portal`/`openrouter_market` vazarem `0.0` ou colunas ausentes virarem falsos `$0` no JS (`m.nous_blended === 0 || m.or_blended === 0` sem checar `has_nous`/`has_openrouter`); (2) meta-roteadores dinâmicos (`openrouter/auto*`, `openrouter/pareto-*`, `nvidia/switchyard`, `typesafe/jev-router`, `unbiased/pareto-*`) traziam tarifa sintética `$0/$0`.
  - *Correção Backend (`routes/cloud.rs`):* CTEs otimizadas (`max_dates`, `nous_latest`, `or_latest`), travamento estrito de preços à presença do gateway (`None` quando ausente), `is_dynamic_meta_router()` cobrindo inclusive `openrouter/auto-beta`/`openrouter/auto-code` (`openrouter/auto-*`), flags explícitas `is_free_nous`/`is_free_openrouter`/`is_free`, exposição de `cm.released_at` (populada via `created` do Nous Portal / OpenRouter em `souls_llm_cloud_arena`) e agregação real de `usage_calls`/`usage_tokens` a partir de `hermes_usage_ledger`.
  - *Contagem real verificada ao vivo (`GET /api/v1/cloud/models?limit=500`):* **`396`** modelos totais, **`1`** gratuito no **Nous Portal** (`upstage/solar-mini-4-5:free`), **`14`** gratuitos no **OpenRouter** (com `0` vazamentos de meta-roteadores), **`396/396`** com `released_at`, **`7`** promoções ativas no Nous Portal e **`0` leaks** (`meta_leaks=[]`).
  - *Correção SPA (`home.js`, `telemetry.js`, `modals.html`, `cloud_arena.js`, `local_models.html`, `styles.css`, `i18n.js`):* chip do Início mostra exatamente **`1 gratuito ($0)`** para o gateway conectado (cache `v: 2` invalidando o `98` antigo), aba `🎁 Gratuitos` do Picker exibe por padrão o gateway autenticado + checkbox opcional `#home-free-include-unauthed` para revelar os `14` modelos com selo `"OpenRouter · sem chave"`, Cloud Arena ganha vitrine compacta `#cloud-spotlight-strip` (**Novos Lançamentos**, **Gratuitos ($0)**, **Promoções Ativas**), ordenação **`Mais utilizados (Uso + Destaque)`** (`usage_desc` com badge `🔥 Nx usado` — ex.: `tencent/hy4` `1675x usado`) e **`Mais recentes (Lançamentos)`** (`newest_desc`).
- **`llama.cpp b12969` vs `b12144` & Correção de Fallback Desonesto (`f9b26bd`):**
  - *Diagnóstico empírico (`b12969` instalado no Hermes):* `b12969` continua falhando ao carregar `dspark-32K-Paretrix-Balanced.gguf` (`tensor 'blk.0.attn_q_norm.weight' not found`), `aion` (`unknown model architecture: 'aion'`) e `dory` (`unknown model architecture: 'dory'`), e apresentou regressão severa de **~76× no prefill em Turing `sm_75` (RTX 2060m)**: em `LFM3-1.7B-Q4_K_M`, `b12969` mediu `pp32 = 0,536 tok/s` (`tg64 = 98,90 tok/s`) contra `b12144` com `pp32 = 41,12 tok/s` (`tg64 = 110,45 tok/s`). Mantido `b12144` como runtime homologado de Turing.
  - *Correção (`runtime_engine.rs` `f9b26bd`):* removida substituição silenciosa de `infer_tier1_generate` no fallback do benchmark por `infer_model_generate(&descriptor.file_path, ...)` para que arquiteturas não suportadas falhem de forma explícita sem contaminar métricas com outro modelo.
- **Execução Empírica na GPU `A8` & `A4` (`d085c90` + `souls_arena.exe` em `b12144`):**
  - *`A8` calibrado em `type1_hardware.rs` (`d085c90`):* limite de pré-execução ajustado de `>= 25%` para `>= 40,0%` GPU ou `>= 65,0°C` (para não bloquear execução normal sobre compositor desktop Windows 11, monitorando aquecimento sem abortar geração no meio).
  - *`A8` (`Type 1`, `--reps 6`, RTX 2060m):*
    - `lfm3-1-7b-q4-k-m`: **`110,9 TPS`** (`TTFT 509,1 ms`, `TPOT 9,0 ms`, `VRAM 1.020,0 MB`, `CliRAM 34,6 MB`, Teto `88,6%`, `status=NOMINAL`, GPU pré `38%` / `43,1°C`).
    - `hermes-3-llama-3.2-3b-q4-k-m`: **`78,3 TPS`** (`TTFT 491,6 ms`, `TPOT 12,8 ms`, `VRAM 1.022,0 MB`, `CliRAM 34,5 MB`, Teto `114,9%`, `status=NOMINAL`, GPU pré `22%` / `44,8°C`).
  - *`A4` (`Type 2` HardEval discriminatório, RTX 2060m):*
    - `qwen3-5-4b-agentic-coder-v4-i1-q4-k-s`: **`42,0%`** (`E³ 620,28`, `2A RustAstSyntax: 15,0%` `REJECTED`, `2B StructuredJson: 10,0%` `REJECTED`, `2C CotEfficiency: 90,0%` `QUALIFIED`, status `REJECTED_HARD_EVAL`).
    - `phi-4-mini-instruct-q4-k-m`: **`60,0%`** (`E³ 1.349,60`, `2A RustAstSyntax: 85,0%` AST válido `QUALIFIED`, `2B StructuredJson: 10,0%` `REJECTED`, `2C CotEfficiency: 90,0%` `QUALIFIED`, status `PROVISIONAL_HARD_EVAL`).
- **Auditoria `A6` (`crates/souls_anthropophagy`) — QUITADA & VERIFICADA:**
  - `cargo clippy -p souls_anthropophagy --all-targets -- -D warnings` com **`0` warnings**; `cargo test -p souls_anthropophagy` **`31 passed; 0 failed`** (`5` unit + `9` phase2 + `9` phase3 + `8` phase4).
  - `#![forbid(unsafe_code)]`, zero caminhos `Z:` literais em produção, subprocessos acotados (`Stdio::null()`, dreno dedicado, `WindowsJobGuard`), firewall SPDX *fail-closed*, e fiação completa confirmada em `souls_server` (`AppState`, `shutdown.rs`, `routes/anthropophagy.rs`, 5 tools MCP em `tools_anthropophagy.rs` / `switchboard.rs` / `registry.rs`).
- **Gate Final Workspace + Daemon Vivo (`0.9.8+1`) & Plano Multi-Gateway:**
  - `cargo clippy --workspace --all-targets -- -D warnings` **`0` warnings** nas 11 crates; suítes completas `--workspace` verdes (`souls_server` **`139 passed; 0 failed`** com `--test-threads=1`).
  - Daemon `v0.9.8+1` validado em `http://127.0.0.1:9123/` (`GET /health`, `POST /api/v1/cloud/sync?force=true`, `GET /api/v1/google/doctor` HTTP 200, `GET /api/v1/research/missions` HTTP 200, escada `route_subtask` MCP exercitada entre `degrau_1_local_silicio` ➔ `degrau_2_cli_assinatura` ➔ `degrau_3_cloud_gratuito` + guarda de chunking `131072` tokens) e 3 PNGs auditados com `0` erros de console.
  - Plano formal de engenharia reversa & unificação dos 35 provedores do Hermes + `hermes model --refresh` registrado em [HERMES_GATEWAY_UNIFICATION_PLAN.md](file:///Z:/souls_engine/docs/planning/HERMES_GATEWAY_UNIFICATION_PLAN.md).

---

## ALFANDEGA GERAL v0.9.8+1 — Fechamento Técnico, Qualificação GPU `llama.cpp`, XSS-Free SPA & Google OAuth Real (2026-12-14)

- **Qualificação Científica `llama.cpp` em GPU Ociosa (`40,9°C`, `15%` util, AC, sem vídeo):**
  - Executado protocolo *bracketed* (`ctl_1 b12144 -> cand_A b12969 -> ctl_2 b12144 -> cand_B b13269 -> ctl_3`, `-p 512 -n 128 -r 6 -ngl 99`, mediana) com artefatos completos em `docs/telemetry/inference_opt_rtx2060/` (`THEORY.md`, `PLAN.md`, `ledger.jsonl`, `best-config.json`):

| Modelo (`Q4_K_M`) | `ctl` `b12144` (`pp512` / `tg128`) | `cand_A` `b12969` (`pp512` / `tg128`) | `cand_B` `b13269` (`pp512` / `tg128`) | Veredito Objetivo |
| --- | --- | --- | --- | --- |
| `LFM3-1.7B-Q4_K_M` | `4.064,0` / `134,0` tok/s | **`4.037,8` (`-0,6%`) / `136,7` (`+2,0%`)** | `TIMEOUT >120s` (padrão `-fa auto`); com `-fa on`: `2.258,0` (`-44,4%`) | **`b12969` QUALIFICADO**; `b13269` rejeitado |
| `Hermes-3-Llama-3.2-3B` | `2.334,9` / `90,4` tok/s | **`2.350,5` (`+0,7%`) / `90,5` (`+0,1%`)** | `TIMEOUT >60s` (padrão `-fa auto`) | **`b12969` QUALIFICADO**; `b13269` rejeitado |

  - *Alavancas Turing `sm_75` (`Hermes-3-3B` em `b12969`):* padrão (`-fa auto -ub 512`) = `2.350,5 pp / 90,5 tg` supera `-fa off` (`2.038,0 / 82,3`), `-fa on` (`2.252,4 / 88,0`) e `-ub 1024` (`2.204,7 / 88,6`).
  - *Sonda de novos modelos (`b13269` & `b12969`):* `dspark-32K-Paretrix-Balanced` (`tensor 'blk.0.attn_q_norm.weight' not found`), `Aion-1.0-Instruct-2.3B` (`unknown model architecture: 'aion'`) e `NVIDIA-Nemotron-Labs-Dory1.0-4B` (`unknown model architecture: 'dory'`) seguem incompatíveis inclusive no upstream `b13269` (dependem de *forks* customizados).
  - *Retificação & Pinagem Permanente:* A aparente queda do `b12969` no ensaio anterior devia-se a ruído/carga simultânea na GPU (`video` / compositor); em GPU ociosa `b12969` iguala ou supera `b12144` e foi pinado em `active_runtime.json` (`source=managed_runtime`), além de protegido pelo novo gate `evaluate_runtime_ab_qualification` em `souls_llm_inventory` (`37/37` testes verdes).
- **Performance SQL Cloud Arena (`routes/cloud.rs`) & Vitrine (`styles.css`) — `9214bf7`:**
  - `GET /api/v1/cloud/models?limit=500` otimizado de `2,33 s` para **`67,6 ms`** (aquecido) / **`114,9 ms`** (frio) com CTEs indexados (`nous_latest_ids`, `or_latest_ids`, `bs_latest`), preservando paridade exata (`396` modelos, `1` gratuito Nous Portal, `14` OpenRouter, `7` ofertas, `0` meta-routers gratuitos).
  - `.cloud-spotlight-strip` ajustado para `minmax(215px, 1fr)` (3 colunas na mesma linha a `1440×900`, `v098_p1_04_cloud_3col_xss_clean.png`).
- **Migração XSS-Free Completa (`99/99`) & Gate em Rust (`templates/mod.rs`) — `9214bf7`:**
  - Todos os `99` manipuladores inline com `${...}` distribuídos pelos 12 scripts JS migrados para delegação `data-*` com `node --check` verde e `0` erros de console no navegador; protegido por `test_zero_inline_onclick_template_interpolation`.
- **Higiene `souls_anthropophagy` & Adaptadores — `19253ce`:**
  - Removido `"Z:\\souls_mc"` de `crates/souls_anthropophagy/semgrep/rules/_manifest.json` (`"."`) e eliminado `__pycache__` local em `adapters/hermes_memory_souls/`.
- **Validação Real Google OAuth & Refinamentos de Produto Capturados (`v0.9.9` / Próxima Iteração):**
  - Fluxo `client_secret.json` ("App para computador" + flag *"agente com tecnologia de IA"*) conectado com sucesso ao vivo (`/api/v1/google/accounts` ativo; Agenda, Gmail com Taint Guard e Tarefas entregando dados reais em `/api/v1/google/briefing`).
  - **3 achados de UX para simplificação antes da `v1.0.0`:**
    1. **Onboarding Plug-and-Play (Zero Cloud Console para leigos):** pesquisar alternativa distribuída (cliente OAuth desktop oficial publicado + fluxo simplificado ou conector local sem exigir 6 passos no Google Cloud Console), mantendo BYO JSON apenas como opção avançada.
    2. **Auto-preenchimento de e-mail & deduplicação no callback OAuth:** buscar e-mail real via endpoint `userinfo`/Gmail profile no callback quando o usuário não digita o campo opcional, evitando entradas sem e-mail ou duplicadas no cofre.
    3. **Humanização de estados desconectados e avisos:** remover texto técnico `Use POST /api/v1/google/oauth/start` da superfície `Minha Vida` (detectado em screenshot) e ajustar o aviso estático `oauth_testing_mode_warning` quando o app já estiver publicado em produção.

---

## ALFANDEGA COMPLETA — Milestone `v0.9.8+2 -> v0.9.8+3` (Ondas 1B, 2A, 2B, 3 e 4) (2026-12-15)

- **Escopo Entregue em Cadeia (`a9b517a..0dc9d5d`):**
  - **Onda 1B (`a9b517a`, `f539a7e`, `894801f`, `28f8461`):** Google 3-Rotas Plug-and-Play (1-Clique Zero-CASA + Apps Script Ponte Pessoal 60s + `.ics`/CalDAV/IMAP), `UnifiedCommuteClient` 2 camadas (Day-0 Waze/Maps + Photon + TomTom `$0` RAM-only TTL), `YouTubeClient` (`RSS` + `yt-dlp`), agenda `Hoje | 3 Dias | Semana`, callbacks `userinfo` + deduplicação e `109` ferramentas MCP.
  - **Onda 2A (`05f7323`):** Verdade de provedores (`GITHUB_TOKEN` ignorado no Copilot; porta local unificada `:9123`; políticas genéricas em `profile_policies.json` sem perfis pessoais fixos), `hermes_yaml.rs` lossless CST (`yaml-edit` preserving 100% comentários + `.yaml.bak` + 11 chaves auxiliares), Live Probe Google AI Studio (`Plano Gratuito` / `Plano Pago` + demotion 429) e card unificado **Frota Ativa** no Início com sync seletivo para perfis do Hermes.
  - **Onda 2B (`e5722e8`, `634bb41`):** `ToolCapableGate` no `ParetoBanditRouter`, `LocalPrivacyFence` (`local_only` falhando fechado contra nuvem), `BurstQuotaGuard` distribuindo os 11 slots auxiliares em 4 grupos humanos (rajadas em CPU AVX2 `$0` sem 429), rota soberana `souls/auto-worker` em `/v1/{models,chat/completions}`, sub-aba **Frota & Estratégia** e modal diff-preview `#fleet-optimize-modal`.
  - **Onda 3 (`9b43d92`, `42c6efb`, `b6f26a2`):** `llama-server b12969` Router Mode preset INI (`--models-max 1`, Regra A7 KV `q8_0/q8_0`, trava térmica `>= 75°C -> ngl 0`), `gpu_async_execution_lock()`, executor `moa_local.rs` nos 3 arquétipos (`Self-MoA 0-Swap`, `Dual-Silicon GPU+CPU`, `Sequencial` com progresso SSE + `subscribe_shutdown()`, `Híbrido` com agregador direto em nuvem sem proxy L7, `Full Cloud` nativo no Hermes) e **Compositor Visual MoA**.
- **Achados & Remediações da Wave 4 — Alfândega Completa (`cc16a29`, `77b2244`, `0dc9d5d`):**
  1. **Rótulos HTML pessoais residuais (`cc16a29`):** removidos nomes fixos de sub-perfis pessoais remanescentes em `local_models.html` e `modals.html`.
  2. **Cold-start do `Self-MoA` na GPU e ordem Jinja do Agregador (`77b2244`, `0dc9d5d`):** `handle_moa_chat_completion` passou a resolver `souls/auto-worker` para o slug GGUF concreto e acionar `ensure_upstream_warm_server_endpoint` automaticamente antes de `self_moa`/`dual_silicon`; `build_aggregator_messages` moveu `"role": "system"` para o índice `0` (antes das mensagens do usuário) com piso de `512` tokens + fallback para `reasoning_content`.
  3. **Filtro do espelho `env:GITHUB_TOKEN` em `auth.json` (`77b2244`):** `profiles.rs` passou a ignorar entradas de `credential_pool.copilot` com `source == "env:GITHUB_TOKEN"` / `label == "GITHUB_TOKEN"`, eliminando a pílula fantasma do Copilot (`active_gateway_ids` ao vivo: `nous, gemini`).
  4. **Contenção do Grid `Seu Dia` e cabeçalho do `Assistente Padrão` (`77b2244`):** `minmax(0, 1fr)` + `min-width: 0` em `.home-day-connected-cols`, filhos e `.home-task-row`/`.home-ev-title` eliminaram o recorte/oclusão do botão `+` no standalone `1600×960` e embed `1280×860`; `.home-assistant-subrole` com `white-space: nowrap` manteve `Orquestrador · Brain Model` em linha única.
  5. **Humanização Minha Vida (`77b2244`):** aviso de deslocamento traduzido para PT-BR sem env vars e snippets do Gmail limpos do envelope `[SECURITY NOTICE]`/`<<<SOULS_UNTRUSTED_DATA>>>` + entidades HTML antes de `escapeHtml()`.
- **Verificação Final Consolidada:**
  - `cargo clippy --workspace --all-targets -- -D warnings`: **0 warnings**.
  - Testes: **10/10** crates base (`no_hardcoded_z_drive_gate` incluído) + **149/149** `souls_server -- --test-threads=1` (`100%` verdes).
  - Daemon release ao vivo (`http://127.0.0.1:9123`, RTX 2060m): `POST /v1/chat/completions` com `souls/moa:self_moa_fast` (`max_tokens: 1024`) sintetizou os 3 pareceres em **8,22 s**, **2.436 MB** VRAM (`<= 5.294 MB` úteis, zero spillover PCIe) e **54°C** (`Nominal`).
  - Browser QA pós-correção: **0** `console.error`, **0** `pageerror`, **0** HTTP `>= 400`, **0** overflow horizontal (`v098p3_01..07`, `03b`, `05b`).

### Dívidas Abertas & Pendências Registradas para Continuidade (`v0.9.8+3 -> v0.9.9 / v1.0.0`)

1. **Revisão humana `?studio=1` (pinos do Arquiteto) pendente em `[02]`, `[07]` e `[14]` + demais blocos:** `[02]` Minha Vida, `[07]` Meus Modelos (`Frota & Estratégia` + MoA) e `[14]` Contas & Conexões receberam evolução de produto nas Ondas 1B–3 e QA visual/funcional na Wave 4, mas **apenas `[01]` Início passou até agora pelos pinos `?studio=1` do Arquiteto**; `[02]`, `[07]`, `[14]`, `[03]..[06]`, `[08]..[13]` e `[15]..[23]` seguem na fila da revisão aba-a-aba.
2. **Bump formal SemVer nos `Cargo.toml`:** manter ou atualizar `0.9.8+1` ➔ `0.9.8+3` / `0.9.9` (exibido em `/health` e no topo da UI) ao fechar o restante dos blocos da `v0.9.8`.
3. **Publicação de OAuth Client ID oficial Zero-CASA (`v1.0.0`):** a arquitetura Zero-CASA já está pronta na Rota A, faltando publicar o OAuth Client ID distribuível no Google Cloud Console antes do pacote público `v1.0.0` para que usuários terceiros conectem em 1 clique sem JSON (enquanto isso, **Rota B — Apps Script 60s** e **Rota C — `.ics`/IMAP** já funcionam 100% sem GCP/JSON).
4. **Validação ao vivo de modos secundários:** MoA `Dual-Silicon` e `Sequencial` (Router Mode) em GPU/CPU reais, **Rota B (Apps Script Bridge)** implantada em conta Google real e **TomTom Live** com API key gratuita real foram validados por testes automatizados/mock, restando ensaio de campo opcional em uso diário.
5. **Dívidas pré-`v1.0` preservadas:** calibração ao vivo `A4`/`A8` (`souls_arena.exe`) em GPU 100% ociosa (`< 25%` util) e evolução futura acima do `llama.cpp b12969` quando o upstream corrigir o travamento `-fa auto` na Turing RTX 2060m e adicionar suporte às arquiteturas customizadas/fork (`dspark-32K`, `aion`, `dory`).

---

## ENSAIO EMPÍRICO DEEP / TIER 2 — `QWEN4-35B-A3B` (`llama.cpp b12969` vs `Strata v0.2.32`) & ALERTAS DE SILÍCIO (`2026-12-15`)

* **Motivação & Hardware Real Medido:** Avaliar execução local particionada (VRAM + RAM DDR4 + NVMe PLE) de um MoE esparso de 35B (`3B` ativos/token) na Máquina de Referência (**Intel Core i9-9980HK 8C/16T AVX2**, **32 GB DDR4-2667** medidos em `~20,4 GB/s` / `10,14 tok/s` em 3B Q4_K_M CPU, **RTX 2060m 6 GB `sm_75`** / teto WDDM `5.294 MiB`, **PCIe 3.0 x8**, **Samsung PM981 NVMe** em `C:` NTFS).
* **Artefatos Validados Byte-a-Byte em `C:\Users\rosas\llm_local_models\tier_2_background_ram\qwen4-35b-a3b-gsq-rco-iq3-xxs-abliterated\`:**
  * `Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS-abliterated-00001-of-00002.gguf` (`15.537.914.144` bytes / `14,47 GiB`);
  * `ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf` (`21.760.487.616` bytes / `20,27 GiB`) + hard link NTFS de 0 bytes `-00002-of-00002.gguf`;
  * `Strata CLI v0.2.32` (`build 0.1.82` + engine `0.1.81 windows-x86_64-cuda-cuda13`, 100% headless via `--no-tui`, `download.gb = 0` reaproveitando o GGUF local in-place).
* **Placar Medido a Frio (`reused=0`, `-c 32768`, `6` threads CPU, `KV int8/q8_0`):**
  * **`llama.cpp` b12969 (`--n-cpu-moe 40`, sem MTP):** VRAM `3.609–3.688 MiB` (`2.268 MiB` livres), RAM `15,62 GB`, GPU `58,0 °C` (`27,4 W`), decode curto mediana **`9,28 tok/s`** (`TTFT` `2,14 s` após `117,85 s` no 1º turno), `thinking=low` `9,26 tok/s`, Tool Call `10,4 tok/s` PASS, `4,3K` PT-BR prefill `201,3 tok/s` / decode `10,29 tok/s` PASS, `15,1K` PT-BR prefill `226,8 tok/s` / decode `9,83 tok/s` PASS, non-refusal `0%`.
  * **`Strata v0.2.32` (`STRATA_BF16_TC=1`, `STRATA_RESIDENT_HEADROOM_GIB=3`, `--mtp on`):** VRAM `4.823–4.876 MiB` (`1.080 MiB` livres), RAM `11,82 GB` (`arena_mib = 11.353`, `3,18 MB` totais lidos de disco), GPU `58,9 °C` (`38,9–49,3 W`), decode curto mediana **`25,3 tok/s`** (**`2,73×`** sobre `llama.cpp`; hit rate cache adaptativo na VRAM **`65%–72%`**, `drafts_accepted = 40/108`), `TTFT` `2,02 s` (`2,47 s` no 1º turno), `thinking=low` `23,8 tok/s`, Tool Call `20,6 tok/s` PASS, `4,3K` PT-BR prefill `215,1 tok/s` / decode `21,1 tok/s` PASS, `15,1K` PT-BR prefill `236,9 tok/s` / decode `23,0 tok/s` PASS, non-refusal `0%`.
* **5 Alertas & Bugs de Infraestrutura Capturados (Endereçados em `ADR-039` / `v0.9.90`):**
  1. **`STRATA_RESIDENT_HEADROOM_GIB=3` vs. Default `10 GiB`:** Sem esse ajuste em 32 GB RAM, o Strata reduziu `arena_mib` para `7.301 MiB` e leu `~35%` dos experts do disco (`file_blobs: 105`). Exige gate estrito **`ram_free >= 14.000 MiB`** antes da subida.
  2. **Cold Page-Fault `mmap` no `llama.cpp`:** 1º turno após boot levou **`117,85 s`** paginando experts sob demanda (`--lazy-mode auto` requer `mmap`).
  3. **Spillover PCIe & MTP no `llama.cpp` b12969:** `--n-cpu-moe 36` estourou VRAM (`5.623 MiB`, `333 MiB` livres ➔ `3,25–7,41 tok/s`); `--spec-type draft-mtp` com `--n-cpu-moe 40` aceitou `31,7%` e reduziu decode para `6,06–6,50 tok/s`.
  4. **Exaustão de `max_tokens` com `thinking` Ativo:** `max_tokens=512` com `reasoning_effort=low` esgotou os 512 tokens dentro de `reasoning` (`content=""`) nos dois motores ➔ impor **`min_max_tokens >= 2048`** quando `reasoning_effort != off`.
  5. **Gap pré-existente em `scanner.rs` / `hermes_link.rs` (`souls_llm_local_arena`):** Ainda não filtra shards `*-00002-of-0000N.gguf` / `ngram/` nem lê `extra_shards` do manifesto — **`souls_arena sync` deve aguardar a Fase 1 da `v0.9.90`** para não registrar o PLE como modelo duplicado.
* **Desdobramento Formal:** Criado [ADR-039](file:///Z:/souls_engine/docs/decisions/adrs/ADR-039-Taxonomia-Semantica-ModelClass-Dual-Engine-Strata-e-Deep-Hibrido.md) e Milestone **`v0.9.90`** (nova taxonomia `Pulse ➔ Utility ➔ Live ➔ Deep ➔ Frontier`, `Strata` confinado em `<data_dir>/runtime/strata`, `GpuLeaseController`, `Engine Canary Gate` e Crítico Offline no Catnap).

---

## AUDITORIA DE CALIBRAÇÃO — "Degradação graciosa" vs. Falso Verde (`2026-12-16`)

* **Contexto:** varredura de capacidades do chat mestre (Hermes Agent) solicitada por Bruno; daemon `0.9.8+1` ao vivo em `127.0.0.1:9123`, `MCP tools/list` = **8** ferramentas de Nível 1, `/health` `healthy` / `Nominal` / `46–57 °C`. Nenhuma mutação externa executada, nenhum `delegate_task` disparado, nenhum restart.

### Achado 1 — `google_briefing` reporta sucesso com `401` em 3 serviços (Classificação: **BUG de observabilidade / falso verde**, prioridade alta para `v1.0.0`)

* **Evidência (FATO):** `tool_dispatch(tool="google_briefing", arguments={})` retornou `oauth_connected: true`, `events=0`, `priority_emails=0`, `pending_tasks=0`, `pending_inbox=0`, `focus_slots=1` com `duration_minutes: 1440` e `label: "Morning Deep Focus (1440m)"`. Simultaneamente `notes[]` continha **3 × `HTTP 401 Unauthorized` / `UNAUTHENTICATED`** — Calendar (`/calendar/v3/calendars/primary/events`), Gmail (`/gmail/v1/users/me/messages?q=in:inbox is:unread`) e Tasks (`/tasks/v1/lists/@default/tasks`) — todos com `"Request had invalid authentication credentials. Expected OAuth 2 access token"`.
* **Por que é grave:** a degradação graciosa está correta como *resiliência*, mas o **contrato de saída** transforma falha de credencial em "dia vazio". Um orquestrador ou a UI `Seu Dia` lê `0 e-mails / 0 eventos / 0 tarefas` como estado real e pode agir (ou deixar de agir) sobre isso. O `focus_slots` de **1440 minutos** é fallback artificial sendo apresentado como bloco de foco legítimo.
* **Proposta (não aplicada):** `degraded: true` + `degraded_services: [...]` + `auth_error` no nível superior; `oauth_connected` derivado de uma **sonda real** e não só da existência de registro de conta; suprimir ou marcar `focus_slots` sintéticos (`synthetic: true`); `notes[]` continua como detalhe, nunca como único canal de erro.

### Achado 2 — `route_subtask` aplica `min_quality_floor` sem enforçá-lo (Classificação: **HIPÓTESE de defeito de gate**, requer calibração RED→GREEN antes de correção)

* **Evidência (FATO):** `route_subtask(task_type="reasoning", estimated_tokens=6000, min_quality_floor=0.9, requires_tools=true, max_budget_usd=0.0, privacy_tier="standard")` retornou `quality_floor_applied: 0.9`, `sampled_quality: 0.5724`, `capQ=0.431` (`rationale` literal), `expected_utility: 0.5578`, `requires_human_approval: false`, `ask_first: false`, modelo `nemotron-3-5-bolt-dflash-q8-0` (`degrau_1_local_silicio`, `active_context_window_tokens: 8192`, `max_chunk_tokens: 4096`).
* **Por que importa:** o braço vencedor está **abaixo do piso pedido** (`0.572 < 0.9`) e ainda assim sinaliza "sem aprovação humana / sem escalada". Quem consome o roteador para decidir fan-out pode confiar que o gate protegeu a qualidade quando ele só a *registrou*. Agrava o princípio já consolidado de **calibrar o verificador antes de confiar nele**.
* **Proposta (não aplicada):** `quality_floor_met: boolean` + `escalation_required: true` (ou erro tipado `-32xxx QualityFloorUnmet`) quando `sampled_quality < min_quality_floor`; injetar casos de rótulo conhecido (piso 0.9 com braço 0.57 deve **reprovar**, piso 0.5 com braço 0.68 deve **aprovar**) antes de mexer no limiar. **Não afrouxar o limiar.**

### Achado 3 — Descoberta MCP não é o catálogo (Classificação: **UX / documentação**, não bug)

* **Evidência (FATO):** `tools/list` expõe **8** ferramentas (`tool_search`, `tool_dispatch`, `outline`, `symbol`, `edit`, `read`, `thinking`, `route_subtask`); `list_resources` e `list_prompts` retornam `[]`. As ferramentas canônicas (`google_gmail`, `google_calendar`, `google_notebooklm`, `inbox_propose`, `feedback`, `metrics`, ...) só aparecem via `tool_search(namespace=...)` e são executadas por `tool_dispatch`. `tool_search(namespace="all")` **sem `query`** caiu em `stage2_tier05_entropy_gated`, `matched_count: 5`, `confidence: 0.6035`, recomendando `souls-code-surgeon` — isto é, "all" é um **roteador de intenção**, não um listador.
* **Proposta (não aplicada):** documentar no README/MCP handshake que o catálogo se obtém por `namespace`, e expor um recurso `souls://tools/catalog` (ou `tool_search` com `list_only: true`) para auditoria sem ambiguidade de intenção.

* **Fecho:** nenhuma correção de código aplicada nesta rodada; apenas registro auditável. Sem PII, sem credenciais, sem alteração em `AGENTS.md` / `SOUL.md`.






