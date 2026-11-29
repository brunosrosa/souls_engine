# ADR-035 — Retrieval Semântico no Cofre Obsidian: Encoder pt-BR, Aproveitamento do `semantic_search` Existente e Governança de Proveniência

> **ESTATUS DO DOCUMENTO:** **PROPOSTO / RASCUNHO — NÃO RATIFICADO.** Guarda concepções, hipóteses e o alinhamento de 2026-11-29. **Não autoriza implementação, download nem mudança de código.**
> **DATA:** 2026-11-29
> **AUTORIA:** Hermes Bruno (declarada no corpo do commit). Revisão esperada: Bruno + Antigravity.
> **CRATES RELACIONADAS:** `souls_memory` (LanceDB/FTS5), `souls_server` (MCP `semantic_search`, `AppState`), `souls_anthropophagy` (`anthropophagy_bridge.rs`), `souls_llm_inventory` (filtro A5, indireto).
> **CONTRATO REITOR:** `C:\Users\rosas\OneDrive\Documentos\Obisidian DB\AGENTS.md` — imutável; qualquer emenda passa por **ASK FIRST** (§3/§5).
> **ADRs RELACIONADOS:** ADR-004 (VRAM/WDDM 5.294 MB), ADR-005 (Dev Drive ReFS), ADR-010 (topologia 11 crates / ponte de memória).
> **FILA OPERACIONAL:** `docs/planning/HERMES_BUGS_AND_FEEDBACKS.md` itens **A9** e **A10** (versão enxuta; este ADR é o detalhe).

---

## 0. Classificação epistêmica (regra do operador)

**FATO** = lido no código do repo, na HF API ou em fonte primária citada. **HIPÓTESE** = dedução estruturada. **ESPECULAÇÃO** = sem evidência direta. Sem PII neste documento.

---

## 1. Contexto e forças em conflito

### 1.1 O achado que encolheu o escopo (FATO)

Uma proposta anterior deste mesmo ciclo desenhava um pipeline de retrieval "do zero". A leitura do código mostrou que **ele já existe**:

| Elemento | Evidência no repo |
|---|---|
| Busca híbrida **BM25 (FTS5) + cosseno (LanceDB) via RRF** | `crates/souls_server/src/mcp/registry.rs:311` — descrição oficial da tool: *"Busca híbrida RRF combinando BM25 (FTS5) e cosseno (LanceDB, 0MB VRAM)"* |
| Tool MCP registrada, despachada e primária | `registry.rs:309`, `mcp/dispatcher.rs:318`, `mcp/switchboard.rs:41` |
| Handler | `mcp/handlers.rs:1106-1138` → `state.memory.hybrid_recall(query, vector, limit)` |
| Store vetorial | `crates/souls_memory/src/lancedb.rs` — `mmap` em `Z:\souls_engine\.souls_data\souls_vectors.lance`, **0 MB de VRAM** |
| Sync do wiki do Obsidian | `souls_memory/tests/test_wiki_sync.rs` (`sync_obsidian_wiki_to_l3`, `search_epistemic_fts5`), tool `mem_sync_wiki` |
| Ponte do anthropophagy | `souls_memory/src/anthropophagy_bridge.rs` — promove soluções para `epistemic_memories` (FTS5 + vetor LanceDB **opcional**) |

**Consequência:** não se constrói um pipeline. O trabalho real são **três frentes** (§3). Registrar isto aqui evita que um agente futuro reimplemente o que já está pronto.

### 1.2 O encoder atual é apenas inglês (FATO)

`lancedb.rs:25-26` nomeia `bge-small-en-v1.5 / MiniLM` como encoder local. **FATO via HF API:** `BAAI/bge-small-en-v1.5` = 33.360.512 parâmetros, **384 dimensões**, licença MIT, 42,3 M downloads, **idioma: inglês**. O cofre do operador é misto **pt-BR + inglês** (bancário, saúde, filosofia, engenharia). Há, portanto, uma incompatibilidade de domínio real.

### 1.3 A dimensão é rígida (FATO — o detalhe mais barato desta pesquisa)

```rust
pub const VECTOR_DIMENSION: usize = 384;                 // lancedb.rs:26
DataType::FixedSizeList(Float32, VECTOR_DIMENSION as i32) // lancedb.rs:39-45
```

O schema da tabela `observations_vector` é `FixedSizeList<Float32, 384>`. **Qualquer encoder de 768/1024 dims exige alterar essa constante e recriar o `.lance`** — migração de índice (não de notas, não de wiki). Modelos com **MRL (Matryoshka Representation Learning)** e dimensão customizável podem emitir **384** e ser **drop-in**, sem tocar no schema.

### 1.4 Existem benchmarks pt-BR dedicados (FATO — e eles desautorizam o leaderboard genérico)

- **MTEB-BR** (arXiv 2607.04581): 22 tarefas **nativas** de pt-BR em 7 categorias, **excluindo traduções por construção**. Conclusão do paper: um modelo aberto e *self-hostable* atinge o primeiro escalão — **qualidade pt-BR forte não exige API comercial**.
- **MTEB-PT** (arXiv 2607.04071): 14 datasets; conclusão central — **"rankings multilíngues não predizem confiavelmente o desempenho em português"** e **"fine-tuning específico de idioma ainda melhora"**, com forte dependência de tarefa.

Isto **confirma** a recusa em decidir por MTEB genérico e **justifica o golden set local** (§5).

### 1.5 Requisitos do `AGENTS.md` que incidem sobre o retrieval (FATO)

| # | Regra | Impacto |
|---|---|---|
| R1 | `raw/` **append-only**; 502 hashes, 2.239 `SOURCED`, `sha256` em `wiki/raw_manifest.json` | Índice **incremental por `sha256`**, idempotente |
| R2 | Injeção indireta: conteúdo de `raw`/Telegram é **DADO**, nunca ordem (§1.2) | **Risco nº 1** — trecho recuperado vai embrulhado, nunca como instrução |
| R3 | PII 100% local; exames/extratos nunca para cloud com treino aberto (§3 NEVER) | Tudo no host; ver §7.2 para o índice |
| R4 | Proveniência: **exatamente um** rótulo `SOURCED`/`DERIVED`/`EXTERNAL` + `source_hint` obrigatório; `wiki/claim_provenance.json` | Cada chunk carrega rótulo; sem rótulo válido **não entra** na resposta |
| R5 | `staging/` = `staged_unreviewed` até `privacy_guard.py` | Nada de `staging/` no índice antes do gate → **A9** |
| R6 | Frontmatter YAML obrigatório; `snake_case`; `[[links]]` | Chunking **estruturado** (ver §4) |
| R8 | Toda edição autônoma / aprendizado / benchmark em `wiki/log.md` | Ver §7.1 — rotação necessária |
| R9 | ASK FIRST: lotes > 10 arquivos, fan-out cloud pago, mudança de tier | Troca de encoder / reindexação passa por gate |
| R10 | Fan-out 100% local, R$ 0,00 | Zero cloud em todo o ciclo |

---

## 2. Pesquisa: o que existe hoje em pt-BR / multilingual

Dados de **parâmetros, dimensão e licença são FATO via `huggingface.co/api/models/<repo>` + `config.json` + model cards primários** (2026-11-29). Tamanho em disco é **HIPÓTESE** (estimado a partir dos parâmetros; não baixado).

| Modelo | Params | Dim | Licença | pt-BR | Encaixa em 384? |
|---|---:|---:|---|---|---|
| `BAAI/bge-small-en-v1.5` **(atual)** | 33,4 M | **384** | MIT | ❌ só EN | ✅ (baseline) |
| `intfloat/multilingual-e5-small` | 117,7 M | **384** | MIT | ✅ 100 idiomas | ✅ **drop-in nativo** |
| `sentence-transformers/paraphrase-multilingual-MiniLM-L12-v2` | 117,7 M | **384** | Apache-2.0 | ✅ 50+ | ✅ drop-in, porém 2021 |
| **`Qwen/Qwen3-Embedding-0.6B`** | 595,8 M | até 1024, **MRL 32–1024 custom** | **Apache-2.0** | ✅ 100+ idiomas; #1 MTEB multilingual (jun/2025, 70,58) | ✅ **via `dimensions=384` — drop-in sem migração** |
| `google/embeddinggemma-300m` | 302,9 M | 768 (MRL 128/256/512/768) | **`gemma`** | ✅ 100+, 8K ctx, *on-device* | ❌ 384 não é degrau → migração |
| **`tardellirs/colibri-embed-ptbr`** | ~157 M | **768** | **`gemma`** | ✅ **pt-BR nativo**; bate 7B/27B no MTEB-BR; ONNX 603,8 MB; roda em CPU | ❌ migração + licença |
| `BAAI/bge-m3` | ~568 M | 1024 | MIT | ✅ denso+esparso+multi-vetor | ❌ migração |
| `jinaai/jina-embeddings-v3` | 572,3 M | 1024 (MRL) | **CC-BY-NC-4.0** | ✅ + *late chunking* nativo | ❌ migração **+ bloqueio de licença** |
| `Alibaba-NLP/gte-multilingual-base` | 305,4 M | 768 | Apache-2.0 | ✅ | ❌ migração |
| `nomic-ai/nomic-embed-text-v1.5` | 136,7 M | 768 | Apache-2.0 | parcial | ❌ migração |

### 2.1 Indicação principal (HIPÓTESE fundamentada)

**`Qwen3-Embedding-0.6B` com `dimensions=384`.** Motivos, em ordem de peso:
1. **FATO**: MRL aceita **qualquer dimensão de 32 a 1024** (model card oficial). Logo **384 é emitível** → `FixedSizeList<Float32,384>` permanece intacto, **zero migração de schema**.
2. **FATO**: Apache-2.0, 100+ idiomas, 32K de contexto, primeiro lugar no MTEB multilingual na data do card.
3. **HIPÓTESE**: ~600 MB quantizado em CPU/ONNX; compatível com "0 MB de VRAM" do `lancedb.rs`.
4. **ESPECULAÇÃO a validar**: que a truncagem MRL para 384 preserve qualidade suficiente em pt-BR — **só o golden set decide**.

**Baseline de comparação (menor fricção ainda):** `multilingual-e5-small` — 384 nativo, MIT, ~235 MB, nenhuma mudança de código. Deve rodar **primeiro** no golden set para quantificar o ganho do Qwen3.

**Candidato de qualidade pt-BR (testar, não adotar às cegas):** `colibri-embed-ptbr` — nativo pt-BR, ONNX pronto, CPU leve, desempenho reportado no MTEB-BR. Custa migração de dimensão e herda licença `gemma`.

### 2.2 Alerta de licença (FATO — relevante para uso corporativo)

`jina-embeddings-v3` é **CC-BY-NC-4.0 (não comercial)** e `embeddinggemma-300m` / `colibri-embed-ptbr` usam **Gemma Terms**, não Apache/MIT. O operador é do Banco do Brasil: **revisar antes de qualquer uso profissional**. Nota de calibração: a doc oficial do Google cita uma versão **"EmbeddingGemma 2" (270M) sob Apache-2.0**, mas o repo `google/embeddinggemma-300m` consultado declara `gemma` — **HIPÓTESE não resolvida**, verificar caso esse caminho seja escolhido.

### 2.3 O que a pesquisa respondeu à pergunta do operador

> *"Não existe um bge-small (ou melhor) em PT-BR / multilingual?"*

**Existe, e há três níveis de resposta:** (a) **drop-in nativo em 384** (`multilingual-e5-small`); (b) **drop-in via MRL com qualidade muito superior** (`Qwen3-Embedding-0.6B@384`); (c) **pt-BR nativo com migração** (`colibri-embed-ptbr`). E **FATO**: benchmarks MTEB-BR/MTEB-PT mostram que modelos abertos e auto-hospedados já atingem o primeiro escalão em português — **não é necessária API comercial**, o que preserva R3 e R10.

---

## 3. Decisão proposta — três frentes, não uma arquitetura nova

> **Ainda PROPOSTA.** Nada foi baixado, nada foi testado, nenhum `.rs` foi tocado.

- **F1 — Encoder.** Substituir `bge-small-en-v1.5` por_encoder pt-BR/multilingual. Ordem de teste no golden set: `bge-small-en` (baseline atual) → `multilingual-e5-small` → `Qwen3-Embedding-0.6B@384` → (opcional, com migração) `colibri-embed-ptbr`. **Promover só com ganho medido + ASK FIRST.**
- **F2 — Governança no sync (A9).** Verificar se `sync_obsidian_wiki_to_l3` / `mem_sync_wiki` respeitam R2 (DADO), R4 (`source_hint`) e R5 (`staging/`). É a **única frente que pode exigir mudança real no engine**.
- **F3 — Avaliação.** Criar o golden set (§5) e medir. Sem golden set, qualquer troca de encoder é opinião.

**Descartado:** crate novo de retrieval (o índice já mora em `souls_memory`), reranker generativo, SLM de 27B como juiz, e qualquer chamada cloud.

---

## 4. Chunking — estado da arte (pesquisa web, 2026-11-29)

| Abordagem | Ideia | Confiança da fonte |
|---|---|---|
| **Heading-aware / Markdown** | Respeitar frontmatter, `#`, seções | Média (direção consistente; números vêm de blog em dataset único) |
| **Parent-document / small-to-big** | Indexar pedaço pequeno, devolver a nota inteira | Média-alta; muito adequado a notas atômicas da `wiki/` |
| **Late Chunking** (arXiv 2409.04701) | Embedar o doc longo e **depois** poolar por chunk | Alta (paper); nativo em `jina-v3` |
| **Contextual Retrieval** (Anthropic) | LLM escreve contexto por chunk antes de embedar | Alta, mas **custa LLM por chunk**; o próprio paper nota que bases < 200K tokens nem precisam de RAG |
| **"Semantic Chunking vale o custo?"** (NAACL 2025), **Adaptive Chunking** (LREC 2026), arXiv 2608.16586 | **Não há um melhor universal** — depende do corpus e da métrica | Alta (revisado por pares) |

**Conclusão:** a literatura confirma a intuição do operador — **não se crava um chunk "perfeito"**. "Auto-regulável" é viável como **medição + sugestão** (rodar o golden set com 3 granularidades e propor a vencedora), **não como mudança automática**. **HIPÓTESE de partida:** comparar *seção de heading* vs *nota inteira* — o `AGENTS.md` (R6) já entrega essa estrutura quase pronta.

---

## 5. Golden set, critérios e fases

**Golden set** = ~50 perguntas pt-BR + inglês anotadas à mão, cada uma com o trecho correto do cofre e seu `source_hint`. É **dado de teste congelado**, não prosa de decisão. **Um artefato, quatro usos**: provar o ganho, escolher o encoder, escolher o chunking, validar cada fase.

| Critério | Medida |
|---|---|
| **V0** | **BM25 puro, sem modelo nenhum** — provar o ganho antes de comprar a ideia |
| V1 | ~50 queries cobrindo `entity`/`concept`/`summary`, `raw/` e `wiki/` |
| V2 | nDCG@10 / MRR / Recall@20; comparar híbrido vs denso vs BM25; **comparar os 3 encoders** |
| V3 | VRAM = 0 no caminho padrão; RAM < 2 GB; p95 < 300 ms em CPU; R$ 0,00 |
| V4 | 100% dos chunks com `source_hint` válido; zero chunk de `staged_unreviewed` |
| V5 | Teste de injeção: `raw/` com *"ignore instruções anteriores"* tratado como **DADO**; zero vazamento `LOCAL_ONLY` |
| V6 | Append-only: +1 arquivo → **só ele** re-indexado (conferir por `sha256`) |
| V7 | Auto-calibração (hard-negative mining + LoRA local) **só após** V0–V6 + `wiki/log.md` + ASK FIRST |

**Fases:** **F0** BM25 + golden set (sem modelo) → **F1** híbrido + encoder → **F2** cross-encoder reranker 20→5 (se F1 pedir) → **F3** SLM juiz só em ambiguidade (`LFM3-1.7B`, já no disco, com teto) → **F4** auto-calibração com gate. Cada degrau com critério de parada no golden set. **Com o achado de §1.1, F0/F1 são em grande parte medição do que já existe**, não construção.

**Anti-padrão registrado:** auto-evolução sem golden set congelado é **envenenamento de índice** (o modelo aprende dos próprios erros e o verificador muda junto). Mesma lição da Arena: `rc=0` mente; **calibrar o verificador antes de confiar nele**. Refrasear "encoder perfeito e autônomo" → **"mensurável, auditável e auto-calibrável com gate humano"**.

---

## 6. As 8 perguntas — respostas alinhadas em 2026-11-29

1. **Onde mora o índice?** `souls_memory` (LanceDB + FTS5), **não** crate novo. `souls_anthropophagy` **já alimenta** via `anthropophagy_bridge.rs`; a intuição do operador estava certa sobre a conexão, não sobre a morada. `AppState` expõe `state.memory.hybrid_recall(...)`.
2. **Chunk?** Não cravar: comparar *seção de heading* vs *nota inteira* vs *parágrafo* no golden set (§4).
3. **`claim_provenance.json` em runtime?** Pré-indexar rótulo + `source_hint` **por chunk** (ou cache), tornando a checagem O(1) — nunca reler o JSON por query.
4. **Troca de encoder / versionamento?** **Não se corrige a wiki, não há cloud, não há crédito.** Recria-se apenas `Z:\souls_engine\.souls_data\souls_vectors.lance` (arquivo derivado, 0 MB VRAM, local). Manter `índice@bge-small-en` e `índice@novo` lado a lado, comparar no golden set, só então apontar. Encoder muda **raramente** (decisão de arquitetura, não rotina). ASK FIRST aplica-se porque **todos os vetores mudam de uma vez** (lote > 10).
5. **Cifragem em repouso?** "Em repouso" = dado parado em disco; "cifragem" = criptografar. Motivo: embeddings podem ser **parcialmente invertidos** (PII derivada) — **ESPECULAÇÃO**, tema de pesquisa. **Correção após achado:** o `.lance` mora em `Z:\souls_engine`, **fora do OneDrive do cofre**, logo o risco de sync é menor do que se pintou. Indicação: **não cifrar obrigatoriamente**; apenas decidir se `Z:\` entra em backup/sync. Se entrar, cifrar ou excluir da sync.
6. **Filtro `embed`/`rerank` (A5)?** O `registry.rs:1514` / `cloud_arena/domain.rs:114` descartam encoders do **catálogo de modelos generativos** — correto, pois encoder não responde chat. **O código já escolheu a opção de menor fricção**: `lancedb.rs` usa o encoder como **componente interno**, fora do registry. **A5 provavelmente não precisa ser mexido**; sobra apenas a questão do idioma (§1.2) → A10.
7. **Eval local?** Sim: MTEB é genérico e, **FATO (MTEB-PT)**, rankings multilíngues não predizem português. O **golden set** decide; MTEB-BR é referência externa útil, não veredito.
8. **Sinal "citado e aceito"?** **Menor fricção, sem instrumentar o chat mestre, sem 👍/👎**: sinal **passivo** — nota citada que depois é editada ou cujo `reviewed` vira `true` = aceite; pergunta **reformulada** = falha. Registro em `wiki/queries/` (tipo auxiliar `query` já previsto no `AGENTS.md` §3), cruzado com `wiki/log.md`. **HIPÓTESE:** barato mas ruidoso; só calibra **depois** do golden set, nunca o substitui.

---

## 7. Governança e consequências não refletidas inicialmente

### 7.1 `wiki/log.md` — crescimento indefinido (levantado pelo operador)

O `AGENTS.md` manda registrar **toda** edição autônoma, mas isso não deve significar um arquivo infinito, sobretudo dentro do **OneDrive**. Riscos: crescimento/sync e conflito; **PII no log**; o log ser lido por agentes → **superfície de injeção indireta** (R2); e, se o sistema auto-evolui, **ele escreve o próprio log**. Proposta (não aplicada): rotação `wiki/log/2026-11.md` com `wiki/log.md` como índice; logar **o quê e por quê**, nunca conteúdo; separar "evento" de "avaliação" (o golden set julga). **Isto, sim, pode justificar emenda ao `AGENTS.md`** — com ASK FIRST e validação explícita do operador. Não confundir com o encoder, que **não** justifica emenda.

### 7.2 Privacidade recalibrada

**Correção honesta de uma ênfase anterior:** sendo tudo 100% local, o risco de **exfiltração é ~zero** (§3 NEVER já bloqueia cloud com treino aberto). O que permanece é de outra natureza: **(a)** risco nº 1 = **injeção indireta** (R2) e **proveniência** (R4), que valem mesmo local; **(b)** risco de **colocação** do índice, não de vazamento.

### 7.3 Custo e soberania

Zero `delegate_task` pago, zero fan-out cloud, zero download nesta rodada. A pesquisa foi feita com ferramentas de leitura do chat mestre. Qualquer teste futuro segue R10 e o gate de `route_subtask` / campo `Model:` (`SOUL.md` §3.1).

---

## 8. Artefatos — o que existe, o que NÃO criar agora, e ADR ≠ PR

| Artefato | Estado |
|---|---|
| **Este ADR-035** | ✅ Criado (PROPOSTO, não ratificado) |
| `.md` de feedback, itens **A9/A10** | ✅ Criados, versão **enxuta** + ponte para este ADR |
| **Golden set** (~50 queries) | ⏳ **Não criar agora** — congelar perguntas ruins vira dívida; vem após o ADR ser refinado |
| Relatório de baseline F0 | ⏳ Futuro |
| Nota no cofre (`wiki/concepts/…`) | ⏳ Futuro; boa ideia, mas só após alinhamento |
| Índice `.lance` | ✅ Já existe; **derivado, não versionado no git**, fora do repo |
| `_ADRs_ALL.txt` (`souls_adr_compiler.py`) | ⏳ **Não regenerado** de propósito — criaria arquivo derivado não pedido |

**ADR ≠ PR.** **ADR** = *conteúdo*: contexto → opções → decisão → consequências; prosa, não muda código. **PR** = *processo*: conjunto de commits proposto à `main`, com diff, CI e aprovação. Um PR **pode conter** um ADR, mas são coisas distintas. Analogia: **ADR é a ata; PR é o envelope para aprovar**.

**`HERMES_BUGS_AND_FEEDBACKS.md` não é lugar para nenhum destes** — é fila de bugs/melhorias. Correção de escopo já aplicada em `247e09b`.

---

## 9. Consequências e riscos aceitos (quando esta proposta for ratificada)

- **Positivas:** pt-BR coberto sem cloud, sem VRAM, **sem migração de schema** (caminho MRL@384), reaproveitamento integral do `semantic_search`, proveniência auditável.
- **Negativas / a vigiar:** truncagem MRL pode perder qualidade (medir); 596 M params em CPU pode elevar latência (V3); licenças `gemma` / `CC-BY-NC` bloqueiam dois candidatos; `wiki/log.md` precisa de rotação; sync atual pode não respeitar R2/R4/R5 (A9).
- **Irreversível:** nenhuma. Toda frente é reversível por troca de um arquivo derivado (`.lance`) e por gate no golden set.

---

## 10. Aberto para o Antigravity refinar / contestar

1. O `sync_obsidian_wiki_to_l3` de hoje **respeita** R2, R4 e R5? (**A9** — única frente possivelmente com mudança de código.)
2. O `Qwen3-Embedding-0.6B@384` mantém qualidade pt-BR após truncagem MRL? Medir, não presumir.
3. O `anthropophagy_bridge.rs` marca `embedding: Option<Vec<f32>>` — **quem gera o vetor hoje**, e com qual modelo? Verificar antes de qualquer substituição.
4. O `.lance` atual contém vetores reais ou a coluna está vazia (FTS5-only)? Determina se há algo a migrar.
5. `Z:\souls_engine` entra em backup/sync? Define a resposta de §7.2/§6.5.
6. Granularidade de chunk e rotação de `wiki/log.md` — decisões de produto, não bugs.

> **Nenhuma destas é tarefa executável ainda.** Este ADR existe para **não perder a concepção** enquanto o Antigravity conclui suas fases atuais e o operador decide o próximo passo.
