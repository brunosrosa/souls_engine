# Estudo — Dimensão de Embeddings no Souls Engine

> **GÊNERO:** nota de pesquisa / survey de literatura. **Não é ADR, não é decisão, não é fila de bugs.**
> **STATUS:** `EM INVESTIGAÇÃO` — nada ratificado, nada implementado, nada medido no cofre.
> **DATA:** 2026-11-29
> **AUTORIA:** Hermes Bruno (a partir de alinhamento com Bruno)
> **DECISÃO RELACIONADA:** `docs/decisions/adrs/ADR-035-Retrieval-Semantico-Cofre-Encoder-ptBR-e-Governanca.md` (`PROPOSED`). Este documento é **evidência de apoio**; o ADR é o registro de decisão.
> **SEPARAÇÃO DE GÊNEROS (precedente do repo):** `THEORY.md` (teoria) · `PLAN.md` (plano) · `ledger.jsonl` (medição) · `docs/decisions/adrs/` (decisão) · `HERMES_BUGS_AND_FEEDBACKS.md` (fila acionável).
> **NOTAÇÃO:** **FATO** (paper / código / dado citado) · **HIPÓTESE** (dedução) · **ESPECULAÇÃO** (sem evidência direta). Sem PII.

---

## 1. Escopo e pergunta

Este documento existe para **não perder a evidência** enquanto se decide a dimensão do encoder, e para **evitar que um survey vire conteúdo de ADR**. Guarda: o que a literatura diz, os números, as correções de raciocínio e as frentes ainda abertas. **Não fixa nenhum valor.**

Perguntas que o originaram:
1. O que mudaria ao subir de 384 para 1024?
2. As consequências positivas suprem as negativas, ou é exagero?
3. Existe um *sweet spot* geral, válido hoje e no futuro, **agnóstico ao cofre de cada usuário**?
4. Vale refinar para **menos** dimensões?

---

## 2. O que a dimensão é — e o que não é

Um **embedding** é uma lista de `d` números (`Float32` = 4 bytes cada) que representa o sentido de um trecho.

| Grandeza | Fórmula | 384 → 1024 (50.000 trechos) |
|---|---|---|
| Disco / RAM do índice | `N × d × 4` | **73 MB → 195 MB** |
| Custo por comparação (cosseno) | `O(d)` | **2,67×** |
| Schema LanceDB | `FixedSizeList<Float32, d>` | **exige recriar a tabela** |

**FATO de código (revalidado em `a63482e`):** `lancedb.rs` declara `pub const VECTOR_DIMENSION: usize = 384` e o schema usa `FixedSizeList(Float32, VECTOR_DIMENSION as i32)`. A dimensão está no **tipo do dado**, não em runtime — o custo dominante de uma troca é a **migração do índice derivado**, não disco nem CPU.

**O que a dimensão NÃO controla:**
- **Janela de contexto** (8K / 32K tokens) — controlada pelo encoder.
- **Chunking / granularidade** — controlado pelo pipeline de ingestão.
- **Idioma, domínio, capacidade de separar sentidos** — controlados pelo **treino e pelos dados**.

> **FATO:** dimensão é resolução do ponto no espaço vetorial; contexto é o tamanho do texto de entrada. São eixos independentes.

---

## 3. Evidências da literatura

| Estudo | Resultado | Confiança |
|---|---|---|
| **Scaling Laws for Embedding Dimension in IR** — arXiv:2602.05062 (2026) | Ganho segue **lei de potência** → **rendimentos decrescentes**. Quando a tarefa não está alinhada ao treino: *"performance **degrading** with larger embedding dimensions for certain tasks"* | Alta (análise sistemática), preprint |
| **Randomly Removing 50% of Dimensions…** — EMNLP 2025, arXiv:2508.17744 | 6 encoders, 26 tarefas: remover **aleatoriamente** 50% → queda **< 5%** (abstract: < 10%). Figura 1: das 1024 dimensões do E5-large, **430 degradantes** e 594 *improving* | **Alta** (revisado por pares) |
| **On the Theoretical Limitations of Embedding-Based Retrieval** — arXiv:2508.21038 | *"the number of top-k subsets of documents capable of being returned is **limited by the dimension**"*; deriva **lower bound** de `d` em função de `N` documentos e `k` | Alta (teoria + experimentos) |
| **What Limits Does Quantization Place on Dense Top-k Retrieval?** — arXiv:2606.11780 | Condições para representar **`N` documentos** em **`d` dimensões** de modo que todo subconjunto top-k seja alcançável | Média-alta, preprint |
| **Matryoshka Representation Learning** — Kusupati et al., **NeurIPS 2022**, arXiv:2205.13147 | Representações *coarse-to-fine* "at least as accurate" quanto treino direto em dimensão baixa; até **14× menor** com mesma acurácia e **14× mais rápido** em retrieval. *Ressalva: experimentos originais são de visão/ImageNet; aplicação a texto é posterior* | **Alta** (NeurIPS) |
| **To MRL or not to MRL** — arXiv:2605.16608v3 (2026) | Robustez à truncagem existe **mesmo sem treino MRL**; MRL só decide em corte pesado (≥ 70–80%) | Alta, preprint |
| **More Than Efficiency: Embedding Compression Improves Domain Adaptation** — ACL 2026 SurgLLM | **PCA nas queries melhora NDCG@10 em 75% dos casos**, superando técnica SOTA de adaptação de domínio | Média-alta (workshop revisado) |
| **When Reducing Representations Improves** — ECIR 2026 WRRIP | Seleção do **conjunto ótimo de dimensões** (algoritmo genético) melhora o resultado | Média |
| **Redundancy, Isotropy & Intrinsic Dimensionality** — arXiv:2506.01435 | *"embeddings after dimensionality reduction **perform better** than same-dimensional embeddings produced by smaller models"* | Média-alta |
| **Semantics at an Angle** — arXiv:2504.16318 · **Adversarial Hubness** — arXiv:2412.14113 | Em dimensão alta: **concentração de distâncias** e **hubness** (pontos próximos de tudo) reduzem o poder discriminativo do cosseno | Média (teoria + empírico) |
| **AdaWidth: Query-Adaptive Embedding Width** — arXiv:2608.23862 (2026) | *"not all dimensions need to be evaluated at retrieval time"*; propõe **largura adaptativa por consulta** com análise de suficiência de prefixo | Média, preprint recente |
| **jina-embeddings-v3** — arXiv:2409.10173 | Default 1024, reduzível a **32** via MRL "without compromising performance"; degraus 32/64/128/256/512/1024 | Alta |
| **Vespa, "Embedding Tradeoffs, Quantified"** | **32× menos memória, 4× mais rápido, qualidade quase idêntica** | Média (benchmark de engenharia) |

---

## 4. Números de truncagem do **mesmo** modelo

`nomic-embed-text-v1.5` (MRL):

| `d` | MTEB | Delta vs 768 |
|---:|---:|---|
| 768 | **62,28** | — |
| 256 | **61,04** | **−1,24** por **3× menos espaço** |
| 64 | **56,10`** | **−6,18** (e −4,94 vs 256) |

Outros sinais (**FATO**):
- **Arctic Embed 2.0** usa MRL com **um único ponto de truncagem: 256**.
- **Dimensão intrínseca** de PLMs pré-treinados: **~100** (Aghajanyan et al.).
- **EACL 2026** (*Unveiling Intrinsic Dimension of Texts*): ID ≈ **8** em prosa científica, com **estratificação por gênero de texto**.

**HIPÓTESE:** o joelho da curva situa-se na faixa **~128–384**; **384 está dentro dela, no lado seguro**.

⚠️ **Armadilha metodológica registrada:** o artigo *"Why 768?"* apresenta 384 → ~56 e 768 → ~63 de MTEB, sugerindo grande ganho. **Compara modelos diferentes, não truncagens do mesmo modelo.** Não é evidência limpa para decidir dimensão. Toda comparação válida deve manter **o mesmo modelo** e variar apenas `d`.

---

## 5. Correções de raciocínio consolidadas

1. **"Mais dimensões = melhor" → FALSO como regra.** Rendimentos decrescentes (lei de potência); pode **piorar** quando há desalinhamento treino↔tarefa; há concentração de distâncias/hubness em `d` alto.
2. **"Menos dimensões = mais qualidade" → FALSO como regra, VERDADEIRO com condição.** Remover **aleatoriamente** custa pouco (< 5%); remover **seletivamente** as dimensões degradantes, ou aplicar **PCA/compressão por domínio**, pode **melhorar**. A palavra operacional é **seleção**, não **redução**.
3. **"Sweet spot geral e agnóstico ao cofre" → IMPOSSÍVEL (FATO teórico).** arXiv:2508.21038 dá um **lower bound** de `d` em função de `N` e `k`: quanto mais documentos, mais dimensões são necessárias só para que certas combinações top-k sejam *alcançáveis*. Some-se a estratificação da dimensão intrínseca **por gênero de texto** (EACL 2026). Um cofre monotemático de 500 notas e um misto de 500.000 não podem ter o mesmo ótimo.
4. **"Trocar `const 384` por `const 128`" → repete o erro, com outro número.** Troca uma rigidez por outra e **otimiza a variável que não dói**: no host atual, 73 MB → ~24 MB é irrelevante; o gargalo é o **schema rígido** e o **domínio/idioma do encoder**.

**Síntese:** a informação útil de um embedding é limitada pelo **treino e pelos dados**, não pelo tamanho do vetor. `d` acima disso é espaço vazio — e, em parte dos modelos, ruído mensurável.

---

## 6. Estado da arte: adaptação por dimensão

A alternativa a "fixar um número" não é "fixar outro", é **faixa + mecanismo**:

| Mecanismo | Ideia | Fonte |
|---|---|---|
| **MRL / cascata** | Indexar o vetor cheio uma vez; pré-selecionar com 128–256; **re-ranquear** os candidatos com `d` completo | NeurIPS 2022 (slides: *"High-d embedding for cheap & precise re-ranking"*) |
| **Degraus MRL** | 32/64/128/256/512/1024 no mesmo modelo, sem reindexar | jina-v3 |
| **AdaWidth** | **Largura por consulta** — cada pergunta escolhe quantas dimensões avaliar | arXiv:2608.23862 |
| **Compressão por domínio** | PCA nas queries, calibrado no corpus do usuário → **melhora** NDCG@10 | ACL 2026 SurgLLM |

**Consequência prática:** subir para **1024 fixo** é o **oposto** de adaptável (paga-se o teto em toda consulta). O adaptável é **ter o teto disponível e usar 128–384 quando convém**.

---

## 7. Consequência para o Souls Engine

| Horizonte | Leitura | Classe |
|---|---|---|
| **Hoje** | **384 está bom** — lado seguro da faixa ~128–384. Não mexer. Ganho de descer ≈ 50 MB; risco de perda de recall num cofre já multilíngue e misto | HIPÓTESE |
| **Curto prazo** | **MRL** permite trocar de encoder sem migração de schema (`Qwen3-Embedding-0.6B@384`) | FATO (model card) |
| **Futuro** | O que importa não é 384 vs 128, é **não estar preso a nenhum dos dois** — encoder pluggable + dimensão derivada da config + índice versionado por `encoder_id` (ADR-035, **D1**) | Decisão proposta |
| **Frente de qualidade** | **Seleção/compressão por domínio** é a única via que pode **melhorar** resultado, não só custo — e conversa com "adaptável a qualquer usuário" | HIPÓTESE |

**Ressalva de custo:** o gasto que se economizaria cortando `d` já é **~zero** neste host. A variável que dói é **domínio/idioma do encoder**, não largura do vetor.

---

## 8. Frentes de investigação — **NÃO são gate**

1. Medir **64 / 128 / 256 / 384 / 1024 do MESMO modelo** no golden set e localizar o joelho da curva pt-BR + EN.
2. Testar **seleção de dimensões / PCA nas queries** no cofre misto (bancário, saúde, filosofia, engenharia) — verificar se o ganho de 75% do ACL 2026 se reproduz.
3. Calcular o **lower bound** teórico para o `N` real do cofre (~2.700 `SOURCED` + 502 hashes em `raw/`) com a formulação de arXiv:2508.21038.
4. Verificar se **LanceDB / llama.cpp do engine** suportam **prefixos MRL em runtime** (pré-requisito de AdaWidth/cascata).
5. Confirmar que `Qwen3-Embedding-0.6B@384` não sofre a queda observada no `nomic` em 64/128.

> **Governança:** investigação **paralela, não bloqueante**. O **V0** (BM25 puro) e a troca do encoder **não dependem** do sweet spot: com MRL + D1, a dimensão é ajustável depois **sem migração**. Tratar isto como pré-requisito criaria uma dependência artificial sobre o trabalho em curso.

---

## 9. Classificação final

- **FATO:** os papers, o lower bound teórico, os números do `nomic`, o `const 384` no código, os degraus do jina-v3.
- **HIPÓTESE:** joelho do cofre em 256–384; ganho de compressão por domínio no pt-BR misto; 384 como default seguro.
- **ESPECULAÇÃO:** existência de um número ótimo universal — **contestada pelo limite teórico de arXiv:2508.21038**.
- **Não medido:** nenhum destes números foi reproduzido no cofre. O golden set (ADR-035, **D4/V2**) é o instrumento de verificação.

> Este documento **não autoriza** implementação, download, mudança de código nem alteração de `AGENTS.md`. Quando a investigação produzir uma decisão ratificada e separável (ex.: *"adotar largura adaptativa por consulta como política padrão"*), ela deve virar **ADR próprio** com `RELACIONADO: ADR-035` — não ser anexada aqui nem ao ADR-035.
