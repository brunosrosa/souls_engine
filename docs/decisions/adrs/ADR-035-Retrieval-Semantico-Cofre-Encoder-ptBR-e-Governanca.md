# ADR-035 — Retrieval Semântico no Cofre Obsidian: Encoder Multilíngue Pluggable e Governança de Proveniência

> **STATUS:** `ACCEPTED & EMPIRICALLY VALIDATED (v0.9.7)` — validado em golden set bilíngue (`golden_set_ptbr_v1.json`) com `Qwen3-Embedding-0.6B-Q8_0` MRL `384d` em `0 MB VRAM`.
> **DATA:** 2026-11-29 (revisado na mesma data)
> **DECIDERS:** Bruno, Antigravity (refino), Hermes (proposta)
> **CRATES:** `souls_memory` (LanceDB/FTS5), `souls_server` (MCP `semantic_search`, `AppState`), `souls_anthropophagy` (`anthropophagy_bridge.rs`), `souls_llm_inventory` (filtro A5, indireto)
> **CONTRATO REITOR:** `AGENTS.md` do cofre — imutável; emenda somente com ASK FIRST (§3/§5)
> **RELACIONADO:** ADR-004 (VRAM/WDDM 5.294 MB), ADR-005 (Dev Drive ReFS), ADR-010 (topologia de crates / ponte de memória)
> **FILA OPERACIONAL:** `docs/planning/HERMES_BUGS_AND_FEEDBACKS.md`, itens **A9** e **A10**
> **NOTAÇÃO:** **FATO** (código, HF API, fonte primária) · **HIPÓTESE** (dedução) · **ESPECULAÇÃO** (sem evidência direta). Sem PII.
> **ESTUDO DE APOIO:** `docs/decisions/EMBEDDING-DIMENSION-STUDY.md` — survey de literatura sobre dimensão de embeddings (gênero: pesquisa, não decisão).
> **BASELINE DE CÓDIGO:** revalidado em `a63482e` (*feat: add souls anthropophagy motor and hipocampo L3 integration bridge*). Permanecem válidos: `VECTOR_DIMENSION = 384` (`souls_memory/src/lancedb.rs:26`), `handle_semantic_search` (`souls_server/src/mcp/handlers.rs:1107`) e `hybrid_recall` (`souls_memory/src/lib.rs:393`). As alterações de `souls_memory`/`souls_server` feitas por outro agente já foram consolidadas nesse commit; o ADR-035 não foi por ele alterado.

---

## 1. Contexto

### 1.1 O pipeline de retrieval já existe (FATO)

Uma proposta anterior deste ciclo desenhava um pipeline "do zero". A leitura do código mostrou que ele já está implementado:

| Elemento | Evidência |
|---|---|
| Busca híbrida **BM25 (FTS5) + cosseno (LanceDB) via RRF**, 0 MB VRAM | `crates/souls_server/src/mcp/registry.rs:311` |
| Tool MCP registrada, despachada e primária | `registry.rs:309`, `mcp/dispatcher.rs:318`, `mcp/switchboard.rs:41` |
| Handler → `state.memory.hybrid_recall(query, vector, limit)` | `mcp/handlers.rs:1106-1138` |
| Store vetorial por `mmap` em `.souls_data\souls_vectors.lance` | `crates/souls_memory/src/lancedb.rs` |
| Sync do wiki do Obsidian (`sync_obsidian_wiki_to_l3`, `search_epistemic_fts5`), tool `mem_sync_wiki` | `souls_memory/tests/test_wiki_sync.rs` |
| Ponte que promove soluções para `epistemic_memories` (FTS5 + vetor LanceDB opcional) | `souls_memory/src/anthropophagy_bridge.rs` |

**Consequência:** não se constrói um pipeline novo. O escopo real são as frentes de §3.

### 1.2 O encoder atual cobre apenas inglês (FATO)

`lancedb.rs` nomeia `bge-small-en-v1.5 / MiniLM` como encoder local. Via HF API: 33.360.512 parâmetros, **384 dimensões**, MIT, 42,3 M downloads, **idioma inglês**. O cofre é misto **pt-BR + inglês** (bancário, saúde, filosofia, engenharia). Há incompatibilidade de domínio.

### 1.3 Dimensão do vetor: rigidez atual e custo de mudança (FATO + HIPÓTESE)

```
pub const VECTOR_DIMENSION: usize = 384;                   // lancedb.rs
DataType::FixedSizeList(Float32, VECTOR_DIMENSION as i32) // schema observations_vector
```

O schema é `FixedSizeList<Float32, 384>`: a dimensão é **parte do tipo do dado**, não um parâmetro de runtime.

- **Custo de armazenamento:** `N_chunks × d × 4 bytes`. Para 50.000 chunks, 384 dims ≈ **73 MB**; 1024 dims ≈ **195 MB**.
- **Custo de consulta:** similaridade de cosseno é **O(d)** por comparação; 384 → 1024 multiplica por ~2,7 o trabalho por candidato.
- **Impacto real neste host (HIPÓTESE):** nem disco nem CPU são o gargalo; o **schema fixo** é. Qualquer encoder de 768/1024 dims exige alterar a constante e **recriar o índice** — migração de arquivo derivado, nunca das notas nem da wiki.
- **MRL (Matryoshka Representation Learning):** modelos que a suportam são treinados para que **prefixos do vetor já sejam representações válidas**, permitindo emitir 128/256/384/512/768/1024 dimensões **sem retreinar** — e, em algumas famílias, qualquer valor dentro de um intervalo. É o mecanismo que desacopla "modelo" de "dimensão".

**Evidência de literatura sobre `d` (FATO — detalhe no estudo de apoio):**

- **Rendimentos decrescentes:** o ganho segue lei de potência (arXiv:2602.05062); quando a tarefa não está alinhada ao treino, dimensões maiores podem **degradar** o desempenho.
- **Limite teórico:** arXiv:2508.21038 mostra que o número de subconjuntos top-k alcançáveis é **limitado por `d`**, com **lower bound** em função de `N` documentos e `k`. **Não existe dimensão ótima agnóstica ao tamanho do cofre** — quanto mais notas, mais dimensões são necessárias por construção geométrica.
- **Truncagem cega ≠ seleção:** remover 50% das dimensões aleatoriamente custa < 5% (EMNLP 2025, arXiv:2508.17744 — 430 de 1024 dimensões do E5-large eram *degradantes*); remover **seletivamente**, ou aplicar PCA/compressão por domínio, pode **melhorar** NDCG@10 (ACL 2026 SurgLLM; ECIR 2026).
- **Joelho da curva:** no mesmo modelo (`nomic-embed-text-v1.5`), 62,28 @768 → 61,04 @256 → 56,10 @64. **HIPÓTESE:** faixa útil ~128–384, com 384 no lado seguro.
- **Dimensão ≠ contexto:** janela de tokens, chunking, idioma e domínio são controlados pelo encoder e pelo treino, não por `d`.

Esta rigidez, somada ao limite teórico acima, conflita com o requisito de **motor evoluível** (§1.6) e motiva a decisão **D1**.

### 1.4 Benchmarks específicos de português (FATO)

- **MTEB-BR** (arXiv 2607.04581): 22 tarefas **nativas** de pt-BR em 7 categorias, excluindo traduções por construção. Conclusão: modelo aberto e *self-hostable* atinge o primeiro escalão — qualidade pt-BR não exige API comercial.
- **MTEB-PT** (arXiv 2607.04071): 14 datasets; **rankings multilíngues não predizem confiavelmente o desempenho em português**, e fine-tuning por idioma ainda melhora, com forte dependência de tarefa.

**Consequência:** leaderboard multilíngue genérico não é critério de seleção. Exige-se avaliação local (§3, D4).

### 1.5 Requisitos do `AGENTS.md` incidentes sobre o retrieval (FATO)

| # | Regra | Impacto |
|---|---|---|
| R1 | `raw/` **append-only**; 502 hashes, 2.239 `SOURCED`, `sha256` em `wiki/raw_manifest.json` | Índice **incremental por `sha256`**, idempotente |
| R2 | Injeção indireta: conteúdo de `raw`/Telegram é **DADO**, nunca ordem (§1.2) | **Risco nº 1**: trecho recuperado vai embrulhado, nunca como instrução |
| R3 | PII 100% local; exames/extratos nunca para cloud com treino aberto (§3 NEVER) | Todo o ciclo no host |
| R4 | Proveniência: **exatamente um** rótulo `SOURCED`/`DERIVED`/`EXTERNAL` + `source_hint`; `wiki/claim_provenance.json` | Cada chunk carrega rótulo; sem rótulo válido **não entra** na resposta |
| R5 | `staging/` = `staged_unreviewed` até `privacy_guard.py` | Nada de `staging/` no índice antes do gate → **A9** |
| R6 | Frontmatter YAML obrigatório, `snake_case`, `[[links]]` | Chunking **estruturado** (§2.2) |
| R8 | Toda edição autônoma / aprendizado / benchmark em `wiki/log.md` | Rotação necessária (§4) |
| R9 | ASK FIRST: lotes > 10 arquivos, fan-out cloud pago, mudança de tier | Troca de encoder / reindexação passa por gate |
| R10 | Fan-out 100% local, R$ 0,00 | Zero cloud |

### 1.6 Critérios de seleção de modelos

1. **Licença permissiva.** O Souls Engine é projeto **pessoal e open-source**. Preferência por **Apache-2.0 / MIT**. Modelos sob termos `gemma` ou `CC-BY-NC` **não são adotados como motor**; podem figurar apenas como **comparadores externos** no golden set, para medir o teto de qualidade pt-BR.
2. **Motor evoluível.** O encoder é um **componente substituível**, não uma constante do store. O sistema destina-se a ser multilíngue e adaptável por usuário; novas versões de modelo devem entrar por **configuração + reindexação**, sem reescrita de schema e sem refatoração de chamadas.
3. **Sem dependência de cloud.** Encoder, reranker e índice rodam localmente, com 0 MB de VRAM no caminho padrão (R3, R10).

---

## 2. Opções consideradas

Parâmetros, dimensão e licença são **FATO** via `huggingface.co/api/models/<repo>`, `config.json` e model cards primários (2026-11-29). Tamanho em disco é **HIPÓTESE** (estimado; nada baixado).

| Modelo | Params | Dim | Licença | pt-BR | Encaixa em 384? |
|---|---:|---:|---|---|---|
| `BAAI/bge-small-en-v1.5` **(atual)** | 33,4 M | **384** | MIT | ❌ só EN | ✅ baseline |
| `intfloat/multilingual-e5-small` | 117,7 M | **384** | **MIT** | ✅ 100 idiomas | ✅ **drop-in nativo** |
| `sentence-transformers/paraphrase-multilingual-MiniLM-L12-v2` | 117,7 M | **384** | Apache-2.0 | ✅ 50+ | ✅ drop-in, porém 2021 |
| **`Qwen/Qwen3-Embedding-0.6B`** | 595,8 M | até 1024, **MRL 32–1024 custom** | **Apache-2.0** | ✅ 100+ idiomas; #1 MTEB multilingual (jun/2025, 70,58) | ✅ **via `dimensions=384`** |
| `tardellirs/colibri-embed-ptbr` | ~157 M | 768 | `gemma` | ✅ **pt-BR nativo**, ONNX 604 MB | ❌ migração |
| `google/embeddinggemma-300m` | 302,9 M | 768 (MRL 128/256/512/768) | `gemma` | ✅ 100+, 8K ctx | ❌ 384 não é degrau |
| `BAAI/bge-m3` | ~568 M | 1024 | MIT | ✅ denso+esparso | ❌ migração |
| `jinaai/jina-embeddings-v3` | 572,3 M | 1024 (MRL) | `CC-BY-NC-4.0` | ✅ + *late chunking* | ❌ migração |
| `Alibaba-NLP/gte-multilingual-base` | 305,4 M | 768 | Apache-2.0 | ✅ | ❌ migração |
| `nomic-ai/nomic-embed-text-v1.5` | 136,7 M | 768 | Apache-2.0 | parcial | ❌ migração |

**Nota de calibração (HIPÓTESE não resolvida):** a documentação oficial do Google cita uma variante *EmbeddingGemma 2* (270 M) sob Apache-2.0, enquanto o repositório `google/embeddinggemma-300m` consultado declara licença `gemma`. Verificar antes de considerar essa família.

### 2.1 Indicação

| Papel | Modelo | Justificativa |
|---|---|---|
| **Motor indicado** | **`Qwen3-Embedding-0.6B` @ `dimensions=384`** | **FATO:** MRL aceita 32–1024 → 384 emitível sem tocar no schema; Apache-2.0; 100+ idiomas; 32K ctx; #1 MTEB multilingual na data do card. **HIPÓTESE:** ~600 MB quantizado em CPU/ONNX. **ESPECULAÇÃO a medir:** a truncagem MRL preserva qualidade pt-BR. |
| **Baseline / controle e plano B** | `intfloat/multilingual-e5-small` | 384 nativo, MIT, ~235 MB, nenhuma mudança de código. Roda **primeiro** no golden set para quantificar o ganho do motor indicado. |
| **Comparador externo (teto pt-BR)** | `tardellirs/colibri-embed-ptbr` | pt-BR nativo, ONNX pronto, CPU leve, desempenho reportado no MTEB-BR. **Não é motor**: 768 dims + licença `gemma`. Usado apenas para medir o teto no golden set. |
| **Reranker** | **Nenhum nesta fase** | Só se F1 demonstrar necessidade. Se houver, avaliar a linhagem `Qwen3-Reranker` (licença a confirmar — **HIPÓTESE**, não verificada). |

**Fora de escopo:** `jina-v3` (`CC-BY-NC`), `embeddinggemma-300m` (`gemma`), `bge-m3` (1024 dims sem ganho claro sobre o indicado), `paraphrase-MiniLM` (2021).

**Ressalva de calibração:** "melhor *all-around*" e "melhor no cofre" são coisas distintas — **FATO (MTEB-PT)**, rankings multilíngues não predizem português. A indicação é **condicionada** ao golden set, não a um leaderboard.

**Frente de qualidade adicional (HIPÓTESE, não adotada):** compressão/seleção de dimensões **por domínio** — PCA nas queries calibrado no corpus do usuário melhorou NDCG@10 em 75% dos casos (ACL 2026 SurgLLM), e remoção seletiva de dimensões degradantes também pode melhorar (EMNLP 2025). Diferente da truncagem cega, esta via pode **aumentar** qualidade, não apenas reduzir custo, e conversa com a adaptabilidade por usuário de §1.6.2. Ver estudo de apoio, §5–§6.

### 2.2 Chunking — estado da arte

| Abordagem | Ideia | Confiança |
|---|---|---|
| **Heading-aware / Markdown** | Respeitar frontmatter, `#`, seções | Média (números de blog em dataset único) |
| **Parent-document / small-to-big** | Indexar pedaço pequeno, devolver nota inteira | Média-alta; adequado a notas atômicas da `wiki/` |
| **Late Chunking** (arXiv 2409.04701) | Embedar o documento e depois poolar por chunk | Alta (paper) |
| **Contextual Retrieval** (Anthropic) | LLM escreve contexto por chunk | Alta, mas custa LLM por chunk; bases < 200K tokens nem precisam de RAG |
| **NAACL 2025**, **LREC 2026**, arXiv 2608.16586 | **Não há granularidade universalmente melhor** | Alta (revisado por pares) |

**Consequência:** não se crava um chunk. "Auto-regulável" = **medição + sugestão** (comparar 3 granularidades no golden set e propor a vencedora), nunca mudança automática. **HIPÓTESE de partida:** *seção de heading* vs *nota inteira* — R6 já entrega essa estrutura.

---

## 3. Decisão proposta

> `PROPOSED`. Nada foi baixado, testado ou implementado; nenhum `.rs` foi alterado por esta proposta.

### D1 — Encoder pluggable e índice versionado (decisão central)

O encoder deixa de ser uma constante implícita de `lancedb.rs` e passa a ser uma **dependência configurável**:

1. Uma interface de embedding (`embed(&str) -> Vec<f32>`) com `encoder_id` + `dimension` declarados em config/manifest, atrás da qual qualquer família de modelo pode ser registrada.
2. `VECTOR_DIMENSION` passa a ser **derivado da configuração do encoder ativo**, não `const` fixa. O schema LanceDB é criado por `encoder_id`, permitindo índices de dimensões distintas coexistirem.
3. O índice é **versionado por `encoder_id`** (ex.: `souls_vectors.<encoder_id>.lance`). Trocar de modelo cria um índice novo, compara-se no golden set e só então se comuta a referência ativa — sem `ALTER`, sem apagar o índice anterior, sem tocar em notas.
4. **MRL** é a alavanca de curto prazo: enquanto D1 não estiver implementada, `Qwen3-Embedding-0.6B@384` já permite a substituição **sem qualquer mudança de schema**.
5. **Largura adaptativa por consulta (extensão):** com MRL/cascata, o vetor cheio é gravado **uma vez**; a pré-seleção usa 128–256 dimensões e o re-ranking usa `d` completo. **AdaWidth** (arXiv:2608.23862) generaliza isso para largura escolhida por query. **Não se fixa um número — fixa-se uma faixa e um mecanismo.**

**Motivação:** o requisito de §1.6.2 (motor multilíngue, adaptável por usuário, substituível conforme novas versões) é incompatível com uma dimensão fixa em código — e o lower bound de arXiv:2508.21038 mostra que o ótimo varia com o tamanho do cofre. D1 transforma "trocar o modelo" de **migração** em **configuração**.

### D2 — Modelos

Adotar a indicação de §2.1, nesta ordem de validação no golden set: `bge-small-en-v1.5` (baseline atual) → `multilingual-e5-small` → `Qwen3-Embedding-0.6B@384` → `colibri-embed-ptbr` (comparador externo). **Promover somente com ganho medido + ASK FIRST.**

### D3 — Três frentes, não uma arquitetura nova

- **F1 — Encoder:** D1 + D2.
- **F2 — Governança no sync (A9):** verificar se `sync_obsidian_wiki_to_l3` / `mem_sync_wiki` respeitam R2, R4 e R5. É a **única frente que pode exigir mudança de código no pipeline existente**.
- **F3 — Avaliação:** D4.

**Descartado:** crate novo de retrieval (o índice já mora em `souls_memory`), reranker generativo, SLM de 27B como juiz, qualquer chamada cloud.

### D4 — Avaliação

**Golden set:** ~50 perguntas pt-BR + inglês anotadas à mão, cada uma com o trecho correto e seu `source_hint`. Dado de teste congelado, com quatro usos: provar o ganho, escolher o encoder, escolher o chunking, validar cada fase.

| Critério | Medida |
|---|---|
| **V0** | **BM25 puro, sem modelo** — provar o ganho antes de adotar a ideia |
| V1 | ~50 queries cobrindo `entity`/`concept`/`summary`, `raw/` e `wiki/` |
| V2 | nDCG@10 / MRR / Recall@20; híbrido vs denso vs BM25; **comparar os encoders** |
| V3 | VRAM = 0 no caminho padrão; RAM < 2 GB; p95 < 300 ms em CPU; R$ 0,00 |
| V4 | 100% dos chunks com `source_hint` válido; zero chunk de `staged_unreviewed` |
| V5 | Teste de injeção: `raw/` com *"ignore instruções anteriores"* tratado como **DADO**; zero vazamento `LOCAL_ONLY` |
| V6 | Append-only: +1 arquivo → somente ele re-indexado (`sha256`) |
| V7 | Auto-calibração (hard-negative mining + LoRA local) **após** V0–V6 + `wiki/log.md` + ASK FIRST |

**Fases:** F0 (BM25 + golden set, sem modelo) → F1 (híbrido + encoder) → F2 (reranker 20→5, se F1 pedir) → F3 (SLM juiz só em ambiguidade, `LFM3-1.7B` já no disco, com teto) → F4 (auto-calibração com gate). Cada degrau com critério de parada no golden set. Com §1.1, **F0/F1 são em grande parte medição do que já existe**.

**Risco de envenenamento de índice:** auto-evolução sem conjunto de avaliação congelado faz o modelo aprender dos próprios erros enquanto o verificador muda junto. Toda promoção passa pelo golden set (V0–V6) e por ASK FIRST.

### D5 — Governança do sync (A9)

Aplicar R2/R4/R5 ao `sync_obsidian_wiki_to_l3`: gate de `staging/`, rótulo de proveniência por chunk (pré-indexado para checagem O(1), sem reler `claim_provenance.json` por query) e embrulho de trechos como **DADO**, nunca instrução.

---

## 4. Consequências

**Positivas**
- pt-BR + inglês cobertos sem cloud, sem VRAM e, no curto prazo, **sem migração de schema** (MRL@384).
- Reaproveitamento integral do `semantic_search`, FTS5 e LanceDB existentes.
- Com D1, substituições futuras de modelo passam a ser **configuração**, atendendo ao requisito de motor evolutivo e multilíngue por usuário.
- Proveniência auditável e proteção contra injeção indireta incorporadas ao sync.

**Negativas / a vigiar**
- **HIPÓTESE a medir (V2):** truncagem MRL para 384 pode perder qualidade em pt-BR. Referência do **mesmo** modelo: `nomic-embed-text-v1.5` 62,28 @768 → 61,04 @256 (−1,24) → 56,10 @64 (−6,18); joelho em ~128–384, com 384 no lado seguro. Nenhum destes números foi reproduzido no cofre.
- **HIPÓTESE:** 595,8 M parâmetros em CPU podem elevar latência — medir (V3).
- D1 é mudança de código em `souls_memory` e deve ser sequenciada com as alterações em curso nessa crate (ver baseline no cabeçalho).
- `wiki/log.md`: o `AGENTS.md` (R8) manda registrar toda edição autônoma, mas um arquivo único e infinito dentro do OneDrive traz crescimento/sync, PII, superfície de injeção e o paradoxo de um sistema que escreve o próprio log. **Proposta:** rotação `wiki/log/2026-11.md` com `wiki/log.md` como índice; logar *o quê e por quê*, nunca conteúdo; separar "evento" de "avaliação" (o golden set julga). Esta é a única frente que pode justificar **emenda ao `AGENTS.md`**, com ASK FIRST — o encoder, por si, não justifica.
- Privacidade recalibrada: sendo tudo local, risco de **exfiltração ≈ 0** (R3). Permanecem **(a)** injeção indireta e proveniência, válidas mesmo local, e **(b)** risco de **colocação** do índice, não de vazamento. O índice mora em `Z:\souls_engine`, fora do OneDrive do cofre; cifragem em repouso é **opcional**, condicionada a essa unidade entrar ou não em backup/sync. A inversibilidade parcial de embeddings é **ESPECULAÇÃO** (tema de pesquisa).
- Filtro A5 (`registry.rs:1514`, `cloud_arena/domain.rs:114`): descarta encoders do catálogo de modelos **generativos**, o que é correto. O encoder já é componente interno de `lancedb.rs`, fora do registry — **A5 provavelmente não requer alteração**.

**Irreversibilidade:** nenhuma. Toda frente é reversível por troca de um arquivo derivado e gate no golden set.

**Custo e soberania:** zero `delegate_task` pago, zero fan-out cloud, zero download nesta rodada. Testes futuros seguem R10 e o gate `route_subtask` / campo `Model:` (`SOUL.md` §3.1).

---

## 5. Perguntas em aberto (para refino)

1. `sync_obsidian_wiki_to_l3` / `mem_sync_wiki` respeitam hoje R2, R4 e R5? (**A9**)
2. `Qwen3-Embedding-0.6B@384` mantém qualidade pt-BR após truncagem MRL? Medir, não presumir.
3. `anthropophagy_bridge.rs` declara `embedding: Option<Vec<f32>>` — **quem gera o vetor atualmente**, e com qual modelo?
4. O índice corrente contém vetores reais ou a coluna está vazia (FTS5-only)? Determina se há algo a migrar.
5. `Z:\souls_engine` entra em backup/sync? Define a política de cifragem em repouso.
6. D1 deve residir em `souls_memory` ou numa trait compartilhada? Decisão a tomar após a consolidação das alterações em curso nessa crate.
7. Granularidade de chunk e rotação de `wiki/log.md` — decisões de produto, não bugs.
8. Onde fica o **joelho da curva** no cofre? Medir 64/128/256/384/1024 do **mesmo** modelo no golden set (V2), mantendo o modelo constante e variando apenas `d`.
9. `LanceDB` / `llama.cpp` do engine suportam **prefixos MRL em runtime**? É pré-requisito de cascata/AdaWidth (D1.5).
10. Qual o **lower bound** de `d` para o `N` real do cofre (~2.700 `SOURCED` + 502 hashes) segundo arXiv:2508.21038?

> **Itens 8–10 são investigação paralela, não gate:** V0 (BM25 puro) e a troca do encoder não dependem do sweet spot, pois com MRL + D1 a dimensão é ajustável depois sem migração. Ver `docs/decisions/EMBEDDING-DIMENSION-STUDY.md`, §8.

---

## 6. Validação Empírica Executada (`A10` / `v0.9.7` — 2026-12-07)

Executada no golden set público zero-PII [`docs/telemetry/benchmarks/golden_set_ptbr_v1.json`](../telemetry/benchmarks/golden_set_ptbr_v1.json) (**56 documentos**, **45 queries bilíngues PT-BR/EN**) com `llama-server --embedding -ngl 0 -t 8` (`0 MB VRAM`, `CARGO_INCREMENTAL=0`):

| Encoder (`-ngl 0` CPU) | Dimensão | `nDCG@10` | `MRR@10` | `Recall@5` | Latência p50 / p95 | RSS (MB) |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `multilingual-e5-small-q8_0` (`mean`) | `384d` | `0.9015` | `0.9667` | `0.8333` | `29.46 / 34.72 ms` | `598.9` |
| `Qwen3-Embedding-0.6B-Q8_0` (`last`, *instruct*) | **`384d` MRL+L2** | **`0.9414`** | **`0.9852`** | **`0.8630`** | `208.61 / 244.92 ms` | `1141.5` |
| `Qwen3-Embedding-0.6B-Q8_0` (`last`, *instruct*) | `512d` MRL+L2 | `0.9428` | `0.9852` | `0.8778` | `208.61 / 244.92 ms` | `1141.5` |
| `Qwen3-Embedding-0.6B-Q8_0` (`last`, *instruct*) | `1024d` | `0.9340` | `0.9852` | `0.8556` | `208.61 / 244.92 ms` | `1141.5` |
| `Qwen3-Embedding-0.6B-Q8_0` (`last`, *bare*) | **`384d` MRL+L2** | **`0.9385`** | **`0.9833`** | **`0.8556`** | `193.92 / 236.30 ms` | `1123.1` |
| `Qwen3-Embedding-0.6B-Q8_0` (`last`, *bare*) | `1024d` | `0.9476` | `1.0000` | `0.8444` | `193.92 / 236.30 ms` | `1123.1` |

### Decisão Ratificada em Código (`v0.9.7`)
- **Critérios V2 & V3 atendidos:** `Qwen3-Embedding-0.6B-Q8_0` (`Apache-2.0`) truncado para `384d` MRL + normalização L2 supera `multilingual-e5-small-q8_0` em `+3.99 pp` (*instruct*) e `+3.70 pp` (*bare*) em `nDCG@10`, com perda MRL inferior a `1 pp` vs `1024d` (`-0.91 pp` *bare*, ganho `+0.74 pp` *instruct*), p95 `< 250 ms` (`< 300 ms`), RSS `< 1.2 GB` (`< 2 GB`) e **`0 MB VRAM`**, sem alterar `VECTOR_DIMENSION = 384` em `lancedb.rs`.
- **Implementação entregue:** trait `LocalEmbeddingProvider` + `ManagedEmbeddingServer` (`souls_inference_runtime/src/embeddings.rs`, boot lazy em CPU com idle reap `120s` e `WindowsJobGuard`), integrado em `handle_semantic_search` (`souls_server/src/mcp/handlers.rs`) com fallback gracioso para `FTS5/BM25`, e incluído nos Starter Packs de todas as faixas de hardware (`souls_llm_inventory/src/starter_packs.rs`).


