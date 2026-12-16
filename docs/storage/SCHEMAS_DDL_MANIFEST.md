# SCHEMAS_DDL_MANIFEST.md — A Verdade Canônica de Persistência: FrankenSQLite STRICT & LanceDB Arrow

> **ESTATUS DO DOCUMENTO:** CANÔNICO E IMUTÁVEL (DOCS-AS-GUARDRAILS)
> **APLICAÇÃO:** Todos os agentes de IA (Cursor, Windsurf, Claude Code) e engenheiros humanos.
> **CRATES DIRETAMENTE REGIDAS:** `souls_memory`, `souls_protocol`, `souls_server`, `souls_anthropophagy`.
> **PROPÓSITO:** Congelar as definições DDL relacionais, contratos colunares Arrow e esquemas vetoriais, erradicando alucinações de colunas, incompatibilidade de tipos e quebras de migração no Dev Drive ReFS (`Z:\souls_engine\.souls_data\`).

## 1. PREÂMBULO E TOPOLOGIA DE PERSISTÊNCIA WIN32 REFS

Toda a persistência de dados do Souls Engine reside exclusivamente no volume montado em **Dev Drive ReFS** na partição canônica:

```
Z:\souls_engine\.souls_data\
├── db\
│   ├── souls_memory.db          # FrankenSQLite STRICT WAL (Base de dados relacional principal)
│   ├── souls_memory.db-wal      # Write-Ahead Log (Buffer volátil de escrita)
│   └── souls_memory.db-shm      # Shared Memory Index (Ponteiros de coordenação de leitores)
├── vectors\
│   └── souls_vectors.lance\     # Repositório vetorial colunar Apache Arrow / LanceDB
├── models\                      # Pesos quantizados GGUF e modelos ONNX
└── spool\                       # Buffer de telemetria transitória e logs de recuperação
```

### 1.1 Primitivos de Conexão e PRAGMAs Win32 Obrigatórios

Para anular contenções de concorrência (`SQLITE_BUSY`) e violações de bloqueio obrigatório no kernel Windows NT (`ERROR_SHARING_VIOLATION` código 32 e `ERROR_USER_MAPPED_FILE` código 1224), qualquer inicialização de pool de conexões SQLite através do `sqlx` na crate `souls_memory` deve aplicar rigorosamente os seguintes parâmetros:

```
-- Executado no handshake de cada conexão do pool SQLite
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA busy_timeout = 5000;
PRAGMA temp_store = MEMORY;
PRAGMA foreign_keys = ON;
PRAGMA cache_size = -64000; -- Alocação fixa de 64 MB de cache em RAM por conexão
PRAGMA auto_vacuum = NONE;  -- Desfragmentação manual delegada exclusivamente ao Chyros Daemon
```

### 1.2 Regras de Compartilhamento no Kernel NT

O driver de abertura de descritores de arquivo deve especificar as flags de compartilhamento Win32:

```
// flags aplicadas via windows-sys = "0.59" na abertura de descritores NT
FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
```

O interpretador Python do Hermes Agent e subagentes externos estão **terminantemente proibidos** de instanciar conexões diretas de escrita no arquivo `souls_memory.db` ou abrir descritores em `Z:\souls_engine\.souls_data\vectors\`. Todo o I/O é serializado exclusivamente pela crate `souls_memory` no processo nativo `souls_server.exe`.

## 2. DDL CANÔNICO DO FRANKENSQLITE (MODO STRICT)

A tipagem dinâmica padrão do SQLite é categoricamente banida. Todas as tabelas relacionais devem conter a cláusula `STRICT` no fechamento de sua declaração, garantindo que qualquer inserção com desvio de tipo gere um erro fatal no momento da inserção (`DataTypeMismatch`).

### 2.1 Tabela `epistemic_memories` (Hipocampo Relacional L3)

Armazena fatos permanentes, diretrizes operacionais, decisões conceituais e fragmentos transitórios da interação homem-máquina.

```
CREATE TABLE IF NOT EXISTS epistemic_memories (
    id TEXT PRIMARY KEY NOT NULL,
    session_id TEXT NOT NULL,
    category TEXT NOT NULL,
    content TEXT NOT NULL,
    partition TEXT NOT NULL CHECK(partition IN ('STABLE', 'EVOLVING')),
    salience REAL NOT NULL CHECK(salience >= 0.0 AND salience <= 1.0),
    access_count INTEGER NOT NULL DEFAULT 0,
    source_ref TEXT,
    created_at INTEGER NOT NULL,
    last_accessed_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_epistemic_partition_salience 
    ON epistemic_memories (partition, salience DESC);

CREATE INDEX IF NOT EXISTS idx_epistemic_session 
    ON epistemic_memories (session_id);

CREATE INDEX IF NOT EXISTS idx_epistemic_category 
    ON epistemic_memories (category);
```

### 2.2 Tabela Virtual `epistemic_memories_fts` (Motor FTS5 BM25)

Prover busca léxica de alta velocidade e cálculo de pontuação BM25 integrada ao algoritmo Reciprocal Rank Fusion (RRF).

```
CREATE VIRTUAL TABLE IF NOT EXISTS epistemic_memories_fts USING fts5 (
    id UNINDEXED,
    content,
    category,
    tokenize = 'unicode61 remove_diacritics 2'
);
```

#### Triggers de Sincronização Atômica FTS5

A sincronização entre a tabela `STRICT` e o índice invertido FTS5 é atômica e automática:

```
CREATE TRIGGER IF NOT EXISTS trg_epistemic_memories_ai 
AFTER INSERT ON epistemic_memories BEGIN
    INSERT INTO epistemic_memories_fts (id, content, category)
    VALUES (new.id, new.content, new.category);
END;

CREATE TRIGGER IF NOT EXISTS trg_epistemic_memories_ad 
AFTER DELETE ON epistemic_memories BEGIN
    DELETE FROM epistemic_memories_fts WHERE id = old.id;
END;

CREATE TRIGGER IF NOT EXISTS trg_epistemic_memories_au 
AFTER UPDATE ON epistemic_memories BEGIN
    DELETE FROM epistemic_memories_fts WHERE id = old.id;
    INSERT INTO epistemic_memories_fts (id, content, category)
    VALUES (new.id, new.content, new.category);
END;
```

### 2.3 Tabela `telemetry_events` (Buffer de Desidratação MPSC)

Recebe os eventos esvaziados a cada 5 segundos pelo `MpscBatchBuffer` da crate `souls_core`, prevenindo SSD Write Amplification no NVMe.

```
CREATE TABLE IF NOT EXISTS telemetry_events (
    id TEXT PRIMARY KEY NOT NULL,
    session_id TEXT NOT NULL,
    event_type TEXT NOT NULL,
    execution_tier TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    latency_ms REAL NOT NULL,
    tokens_input INTEGER NOT NULL DEFAULT 0,
    tokens_output INTEGER NOT NULL DEFAULT 0,
    direct_cost_usd REAL NOT NULL DEFAULT 0.0,
    e3_score REAL NOT NULL DEFAULT 0.0,
    created_at INTEGER NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_telemetry_created_tier 
    ON telemetry_events (created_at DESC, execution_tier);

CREATE INDEX IF NOT EXISTS idx_telemetry_session 
    ON telemetry_events (session_id);
```

### 2.4 Tabela `pareto_bandit_priors` (Persistência Bayesiana FinOps)

Armazena as distribuições Beta a posteriori $\text{Beta}(\alpha_{k,c}, \beta_{k,c})$ para cada braço de modelo $k$ e categoria de tarefa $c$.

```
CREATE TABLE IF NOT EXISTS pareto_bandit_priors (
    tier_name TEXT NOT NULL,
    task_category TEXT NOT NULL,
    alpha REAL NOT NULL CHECK(alpha >= 1.0),
    beta REAL NOT NULL CHECK(beta >= 1.0),
    pull_count INTEGER NOT NULL DEFAULT 0,
    cumulative_reward REAL NOT NULL DEFAULT 0.0,
    last_updated_at INTEGER NOT NULL,
    PRIMARY KEY (tier_name, task_category)
) STRICT;
```

### 2.5 Tabela `organ_vault` (Catálogo da Crate `souls_anthropophagy`)

Armazena os algoritmos purificados, corpos de funções isoladas e estruturas de dados extraídas de repositórios abertos auditados por conformidade SPDX.

```
CREATE TABLE IF NOT EXISTS organ_vault (
    id TEXT PRIMARY KEY NOT NULL,
    symbol_name TEXT NOT NULL,
    language TEXT NOT NULL,
    spdx_license TEXT NOT NULL,
    source_repository TEXT NOT NULL,
    ast_kind TEXT NOT NULL,
    dependencies_json TEXT NOT NULL,
    signature_decl TEXT NOT NULL,
    pure_implementation TEXT NOT NULL,
    cyclomatic_complexity INTEGER NOT NULL,
    loc_count INTEGER NOT NULL,
    created_at INTEGER NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_organ_symbol 
    ON organ_vault (symbol_name, language);

CREATE INDEX IF NOT EXISTS idx_organ_license 
    ON organ_vault (spdx_license);
```

### 2.6 Tabelas de Espelhamento do Grafo Ontológico LadybugDB

Embora o grafo LadybugDB resida em memória RAM em uma estrutura de dados `petgraph` de alta velocidade, sua topologia é serializada relacionalmente para garantir reidratação em cold boot em menos de 20 ms.

```
CREATE TABLE IF NOT EXISTS ladybug_nodes (
    id TEXT PRIMARY KEY NOT NULL,
    node_type TEXT NOT NULL,
    canonical_name TEXT NOT NULL,
    metadata_json TEXT NOT NULL,
    created_at INTEGER NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_ladybug_node_type 
    ON ladybug_nodes (node_type, canonical_name);

CREATE TABLE IF NOT EXISTS ladybug_edges (
    source_id TEXT NOT NULL,
    target_id TEXT NOT NULL,
    relationship TEXT NOT NULL CHECK(relationship IN ('depends_on', 'conflicts_with', 'implements', 'relates_to')),
    weight REAL NOT NULL DEFAULT 1.0,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (source_id, target_id, relationship),
    FOREIGN KEY (source_id) REFERENCES ladybug_nodes(id) ON DELETE CASCADE,
    FOREIGN KEY (target_id) REFERENCES ladybug_nodes(id) ON DELETE CASCADE
) STRICT;
```

### 2.7 Tabela `session_checkpoints` (Pre-Compress Hook API v2)

Registra os snapshots do histórico conversacional validados antes de qualquer truncamento executado pelo `ContextCompressor` do Hermes Agent.

```
CREATE TABLE IF NOT EXISTS session_checkpoints (
    id TEXT PRIMARY KEY NOT NULL,
    session_id TEXT NOT NULL,
    checkpoint_version INTEGER NOT NULL DEFAULT 2,
    raw_messages_blob TEXT NOT NULL,
    message_count INTEGER NOT NULL,
    pre_compress_tokens INTEGER NOT NULL,
    hash_sha256 TEXT NOT NULL,
    created_at INTEGER NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_checkpoint_session 
    ON session_checkpoints (session_id, created_at DESC);
```

### 2.8 Base de Dados SSOT do Heuristic Vault (`souls_heuristic_vault.db`)

Governada pela crate `souls_llm_local_arena` para registro do inventário de silício, telemetria física dos 5 Benchmark Types e classificação multi-perfil ratificada no ADR-008.

#### Tabela `model_registry` (Catálogo Unificado de Modelos e Silício)

```sql
CREATE TABLE IF NOT EXISTS model_registry (
    file_path TEXT PRIMARY KEY NOT NULL,
    model_name TEXT NOT NULL,
    model_id TEXT,
    tier_classified TEXT,
    parameters TEXT,
    quantization TEXT,
    file_size_bytes INTEGER DEFAULT 0,
    context_length INTEGER DEFAULT 8192,
    has_mmproj_sidecar INTEGER DEFAULT 0,
    mmproj_file_path TEXT,
    engine_selected TEXT,
    ttft_ms REAL DEFAULT 0.0,
    tpot_ms REAL DEFAULT 0.0,
    tps REAL DEFAULT 0.0,
    vram_peak_mb REAL DEFAULT 0.0,
    e3_score REAL DEFAULT 0.0,
    score_code_ast REAL DEFAULT 0.0,
    score_json_tools REAL DEFAULT 0.0,
    score_reasoning REAL DEFAULT 0.0,
    score_vision_vqa REAL DEFAULT 0.0,
    mtp_acceptance_rate REAL DEFAULT 0.0,
    is_active INTEGER DEFAULT 1,
    last_benchmarked_epoch INTEGER DEFAULT 0,
    score_profile_coding REAL,
    score_profile_agentic REAL,
    score_profile_reasoning REAL,
    score_profile_fast REAL,
    silicon_cost_index REAL,
    roi_silicon_coding REAL,
    roi_silicon_agentic REAL,
    roi_silicon_reasoning REAL,
    roi_silicon_fast REAL,
    pareto_coding_tag TEXT,
    pareto_agentic_tag TEXT,
    pareto_reasoning_tag TEXT,
    pareto_fast_tag TEXT
);
```

#### Tabela `arena_telemetry` (Histórico Cronológico dos 5 Benchmark Types)

```sql
CREATE TABLE IF NOT EXISTS arena_telemetry (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    file_path TEXT NOT NULL,
    prompt_id TEXT,
    model_id TEXT NOT NULL,
    benchmark_type TEXT NOT NULL,  -- HardwareProfile, CognitiveEval, MultimodalVision, SpeculativeDraft, ContextPressure
    engine TEXT NOT NULL,          -- llama-cuda, llama-cpu, onnx-cpu
    ttft_ms REAL DEFAULT 0.0,
    tpot_ms REAL DEFAULT 0.0,
    tps REAL DEFAULT 0.0,
    vram_peak_mb REAL DEFAULT 0.0,
    ram_mb REAL DEFAULT 0.0,
    e3_score REAL DEFAULT 0.0,
    status TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_telemetry_lookup 
    ON arena_telemetry (model_id, benchmark_type, id DESC);
```

#### Tabela `model_task_profiles` (Matriz Canônica de Perfis e Fronteira de Pareto — ADR-008)

```sql
CREATE TABLE IF NOT EXISTS model_task_profiles (
    model_id TEXT PRIMARY KEY NOT NULL,
    file_path TEXT NOT NULL,
    tier TEXT NOT NULL,
    parameters TEXT NOT NULL,
    quantization TEXT NOT NULL,
    score_coding REAL NOT NULL,
    score_agentic REAL NOT NULL,
    score_reasoning REAL NOT NULL,
    score_fast REAL NOT NULL,
    silicon_cost REAL NOT NULL,
    roi_coding REAL NOT NULL,
    roi_agentic REAL NOT NULL,
    roi_reasoning REAL NOT NULL,
    roi_fast REAL NOT NULL,
    is_pareto_coding INTEGER NOT NULL,
    is_pareto_agentic INTEGER NOT NULL,
    is_pareto_reasoning INTEGER NOT NULL,
    is_pareto_fast INTEGER NOT NULL,
    pareto_tag_coding TEXT NOT NULL,
    pareto_tag_agentic TEXT NOT NULL,
    pareto_tag_reasoning TEXT NOT NULL,
    pareto_tag_fast TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_profiles_tier_coding 
    ON model_task_profiles (tier, score_coding DESC);
```

#### Evolução Aditiva do Heuristic Vault (`ADR-039` / `v0.9.90`)

Migrações não-destrutivas (`ALTER TABLE` aditivo) para acomodar a taxonomia semântica (`ModelClass`), modalidades declarativas, multi-shard PLE, amostragem por modelo, motor `strata-cuda` e o **`Engine Canary Gate`**:

```sql
-- 1. model_registry: classe semântica, modalidades, contrato dual-engine e manifesto v2
ALTER TABLE model_registry ADD COLUMN model_class TEXT;          -- pulse, utility, live, deep, frontier
ALTER TABLE model_registry ADD COLUMN modalities_json TEXT;      -- ex.: '["text","vision"]'
ALTER TABLE model_registry ADD COLUMN engines_json TEXT;         -- ex.: '["strata-cuda","llama-cuda"]'
ALTER TABLE model_registry ADD COLUMN placement_strategy TEXT;   -- cpu_only, vram_resident, hybrid_vram_ram_nvme
ALTER TABLE model_registry ADD COLUMN extra_shards_json TEXT;    -- paths/roles de shards PLE/ngram
ALTER TABLE model_registry ADD COLUMN sampling_profiles_json TEXT;
ALTER TABLE model_registry ADD COLUMN known_quirks_json TEXT;
ALTER TABLE model_registry ADD COLUMN hardware_envelope_json TEXT;

-- 2. arena_telemetry: rastreio de versão de motor, hit rate de cache MoE e Engine Canary Gate
-- engine passa a suportar: llama-cuda, llama-vulkan, llama-cpu, onnx-cpu, strata-cuda
ALTER TABLE arena_telemetry ADD COLUMN engine_version TEXT;
ALTER TABLE arena_telemetry ADD COLUMN config_hash TEXT;
ALTER TABLE arena_telemetry ADD COLUMN hit_rate REAL DEFAULT 0.0;
ALTER TABLE arena_telemetry ADD COLUMN mtp_acceptance REAL DEFAULT 0.0;
ALTER TABLE arena_telemetry ADD COLUMN gpu_temp_peak_c REAL DEFAULT 0.0;
ALTER TABLE arena_telemetry ADD COLUMN verifier_mtime INTEGER DEFAULT 0;

-- 3. model_task_profiles: comparação Pareto head-to-head por classe e motor
ALTER TABLE model_task_profiles ADD COLUMN model_class TEXT;
ALTER TABLE model_task_profiles ADD COLUMN engine_type TEXT DEFAULT 'llama-cuda';

CREATE INDEX IF NOT EXISTS idx_profiles_class_engine
    ON model_task_profiles (model_class, engine_type, score_coding DESC);
```

### 2.9 Base de Dados da Cloud Arena (`souls_heuristic_vault.db` / `souls_llm_cloud_arena`)

Governada pela crate `souls_llm_cloud_arena` para ingestão diária de precificação de provedores de nuvem (Nous Portal, OpenRouter), telemetria de latência, compilação de benchmarks cognitivos e avaliação multi-perfil da Fronteira de Pareto (ADR-009).

```sql
CREATE TABLE IF NOT EXISTS canonical_models (
    id TEXT PRIMARY KEY NOT NULL,
    display_name TEXT NOT NULL,
    family TEXT NOT NULL,
    developer TEXT NOT NULL,
    context_window INTEGER NOT NULL,
    supports_tools INTEGER NOT NULL DEFAULT 0,
    supports_structured_outputs INTEGER NOT NULL DEFAULT 0,
    supports_caching INTEGER NOT NULL DEFAULT 0,
    is_multimodal INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS model_aliases (
    alias TEXT PRIMARY KEY NOT NULL,
    canonical_id TEXT NOT NULL,
    source TEXT NOT NULL,
    FOREIGN KEY (canonical_id) REFERENCES canonical_models(id) ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS pricing_telemetry_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    canonical_id TEXT NOT NULL,
    source TEXT NOT NULL,
    prompt_price_per_m REAL NOT NULL,
    completion_price_per_m REAL NOT NULL,
    cache_read_price_per_m REAL NOT NULL DEFAULT 0.0,
    cache_write_price_per_m REAL NOT NULL DEFAULT 0.0,
    ttft_ms REAL,
    throughput_tps REAL,
    recorded_at TEXT NOT NULL,
    FOREIGN KEY (canonical_id) REFERENCES canonical_models(id) ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS benchmark_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    canonical_id TEXT NOT NULL,
    general_elo REAL,
    coding_elo REAL,
    hard_prompts_elo REAL,
    bfcl_score REAL,
    ifeval_score REAL,
    gpqa_score REAL,
    vqa_multimodal_score REAL,
    recorded_at TEXT NOT NULL,
    FOREIGN KEY (canonical_id) REFERENCES canonical_models(id) ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS daily_evaluations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    canonical_id TEXT NOT NULL,
    evaluation_date TEXT NOT NULL,
    profile_task TEXT NOT NULL,
    composite_score REAL NOT NULL,
    task_blended_cost REAL NOT NULL,
    roi_index REAL NOT NULL,
    is_pareto_optimal INTEGER NOT NULL,
    pareto_tag TEXT NOT NULL,
    FOREIGN KEY (canonical_id) REFERENCES canonical_models(id) ON DELETE CASCADE
) STRICT;

CREATE INDEX IF NOT EXISTS idx_pricing_lookup 
    ON pricing_telemetry_snapshots(canonical_id, recorded_at);

CREATE INDEX IF NOT EXISTS idx_bench_lookup 
    ON benchmark_snapshots(canonical_id, recorded_at);

CREATE INDEX IF NOT EXISTS idx_eval_date 
    ON daily_evaluations(evaluation_date, profile_task);
```

## 3. ESQUEMAS COLUNARES APACHE ARROW (LANCEDB L3)

O repositório vetorial é governado com exclusividade pela crate `souls_memory` através do LanceDB, estruturado diretamente sobre o formato de dados colunar **Apache Arrow**.

### 3.1 Garantia de Silício (0 MB de VRAM)

O LanceDB opera exclusivamente acoplado ao disco Dev Drive ReFS através de mapeamento de memória virtual (`mmap`). As tabelas colunares Arrow e os índices de produto vetorial operam na RAM física do sistema (consumindo ~180 MB de heap sob carga), mantendo **estritamente 0 MB de VRAM** da dGPU RTX 2060m alocados para o banco de vetores.

### 3.2 Tabela Vetorial Canônica: `epistemic_vectors`

- **Caminho Físico:** `Z:\souls_engine\.souls_data\vectors\souls_vectors.lance`
- **Dimensão do Vetor:** $384$ floats de 32 bits (`Float32`).
- **Modelo Canônico de Embedding:** `bge-small-en-v1.5` / `all-MiniLM-L6-v2` executado via ONNX Runtime em CPU AVX2 (Tier 0).
- **Métrica de Distância:** Cosseno (`MetricType::Cosine`).

#### Definição Formal do Arrow Schema

| **Nome da Coluna Arrow** | **Tipo de Dado Arrow (arrow::datatypes::DataType)**      | **Nullable** | **Descrição Técnica**                                                          |
| ------------------------ | -------------------------------------------------------- | ------------ | ------------------------------------------------------------------------------ |
| `id`                     | `Utf8` (String)                                          | **Não**      | Identificador único idêntico à chave primária em `epistemic_memories.id`.      |
| `vector`                 | `FixedSizeList(Field::new("item", Float32, false), 384)` | **Não**      | Vetor denso de embedding de dimensão 384 em precisão simples IEEE 754.         |
| `session_id`             | `Utf8` (String)                                          | **Não**      | Identificador da sessão conversacional para filtragem por escopo.              |
| `category`               | `Utf8` (String)                                          | **Não**      | Tag categórica para particionamento pré-busca (ex: `architecture`, `finops`).  |
| `partition`              | `Utf8` (String)                                          | **Não**      | Partição ontológica: restrita aos valores literais `"STABLE"` ou `"EVOLVING"`. |
| `salience`               | `Float32`                                                | **Não**      | Grau de relevância da memória ($S_m \in [0.0, 1.0]$).                          |
| `created_at`             | `Int64`                                                  | **Não**      | Carimbo de data/hora Epoch Unix em milissegundos.                              |

#### Declaração do Schema em Rust (`souls_memory/src/lancedb.rs`)

```
use arrow::datatypes::{DataType, Field, Schema};
use std::sync::Arc;

pub fn canonical_lance_schema() -> Arc<Schema> {
    Arc::new(Schema::new(vec![
        Field::new("id", DataType::Utf8, false),
        Field::new(
            "vector",
            DataType::FixedSizeList(
                Arc::new(Field::new("item", DataType::Float32, false)),
                384,
            ),
            false,
        ),
        Field::new("session_id", DataType::Utf8, false),
        Field::new("category", DataType::Utf8, false),
        Field::new("partition", DataType::Utf8, false),
        Field::new("salience", DataType::Float32, false),
        Field::new("created_at", DataType::Int64, false),
    ]))
}
```

## 4. POLÍTICAS DE RETENÇÃO E METABOLISMO DO CHYROS DAEMON

O Chyros Daemon é a rotina noturna assíncrona da crate `souls_memory` que atua durante períodos de ociosidade prolongada da CPU Intel i9.

### 4.1 Imunidade Ontológica da Partição `STABLE`

Qualquer registro onde `partition = 'STABLE'` possui imunidade física incondicional.

- O valor de `salience` é mantido fixo em $1.0$.
- É **expressamente proibido** aplicar decaimento de Langevin ou comandos de `DELETE` automatizados sobre registros estáveis.

### 4.2 Langevin Decay sobre a Partição `EVOLVING`

Para registros onde `partition = 'EVOLVING'`, o daemon calcula o decaimento discreto a cada ciclo noturno:

$$S_m(t + \Delta t) = S_m(t) \cdot \exp\left(-\frac{\Delta t}{\tau \cdot (\text{access\_count} + 1)}\right) + \mathcal{N}(0, \sigma^2)$$

Onde:

- $\Delta t$: Tempo decorrido desde `last_accessed_at` em dias.
- $\tau$: Constante de tempo de meia-vida básica ($\tau = 7.0\text{ dias}$).
- $\mathcal{N}(0, \sigma^2)$: Ruído estocástico gaussiano com $\sigma = 0.02$.

### 4.3 Limiar Crítico de Expurgo

Se, após a atualização matemática, a saliência cair abaixo do limiar crítico:

$$S_m(t + \Delta t) < 0.15$$

O Chyros Daemon executa a purga atômica coordenada em duas etapas:
1. `DELETE FROM epistemic_memories WHERE id = ?;` (Acionando o trigger de exclusão no FTS5).
2. Remoção física do registro vetorial correspondente na tabela LanceDB:
    `lance_table.delete(format!("id = '{}'", id_expurgado)).await?;`

### 4.4 Protocolo de Desfragmentação sem Fragmentar o Dev Drive

Ao final da varredura, o daemon **não** executa `VACUUM` síncrono no arquivo em uso (o que causaria locks e fragmentação de páginas no ReFS). Em vez disso, invoca a replicação desfragmentada atômica:

```
VACUUM INTO 'Z:\souls_engine\.souls_data\db\souls_memory_compact.db';
```

Após a finalização do comando, o arquivo antigo é rotacionado de forma atômica utilizando primitivos do kernel NT com `MoveFileExW` substituindo o descritor mestre.

## 5. MAPEAMENTO BIDIRECIONAL DE TIPOS: SQLITE, ARROW E RUST

Para eliminar incongruências em tempo de compilação, a tabela abaixo formaliza a correspondência exata de tipos entre o FrankenSQLite STRICT, o Arrow Schema do LanceDB e as structs canônicas da crate `souls_protocol`:

| **Domínio de Dados**      | **FrankenSQLite STRICT**                   | **Apache Arrow LanceDB**      | **Tipo em Rust (souls_protocol)**              |
| ------------------------- | ------------------------------------------ | ----------------------------- | ---------------------------------------------- |
| Identificador Universal   | `TEXT`                                     | `Utf8`                        | `String` (UUID v4 / Prefixo `mem_`)            |
| Vetor de Embedding        | _(Não armazenado no SQLite)_               | `FixedSizeList(Float32, 384)` | `[f32; 384]` ou `Vec<f32>`                     |
| Partição Epistêmica       | `TEXT` (`CHECK in ('STABLE', 'EVOLVING')`) | `Utf8`                        | `enum EpistemicPartition { Stable, Evolving }` |
| Saliência / Recompensa    | `REAL`                                     | `Float32`                     | `f32` (Normalizado em $[0.0, 1.0]$)            |
| Contadores / Offsets      | `INTEGER`                                  | `Int64`                       | `i64` / `u64`                                  |
| Timestamps Unix Epoch     | `INTEGER`                                  | `Int64`                       | `i64` (Milissegundos desde Epoch)              |
| Latência em Milissegundos | `REAL`                                     | `Float64`                     | `f64`                                          |
| Payloads Estruturados     | `TEXT`                                     | `Utf8`                        | `serde_json::Value`                            |
| Licença SPDX              | `TEXT`                                     | `Utf8`                        | `String` (Validado via `spdx-rs`)              |

### 5.1 Structs Canônicas em Rust (`crates/souls_protocol/src/dto.rs`)

```
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EpistemicPartition {
    Stable,
    Evolving,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpistemicMemoryRecord {
    pub id: String,
    pub session_id: String,
    pub category: String,
    pub content: String,
    pub partition: EpistemicPartition,
    pub salience: f32,
    pub access_count: i64,
    pub source_ref: Option<String>,
    pub created_at: i64,
    pub last_accessed_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryBatchRecord {
    pub id: String,
    pub session_id: String,
    pub event_type: String,
    pub execution_tier: String,
    pub payload_json: String,
    pub latency_ms: f64,
    pub tokens_input: i64,
    pub tokens_output: i64,
    pub direct_cost_usd: f64,
    pub e3_score: f64,
    pub created_at: i64,
}
```

## 6. PROTOCOLO DE MIGRAÇÃO E LINHAS VERMELHAS DE PERSISTÊNCIA

1. **PROIBIÇÃO ABSOLUTA DE `ALTER TABLE` ARBITRÁRIO:** Modificações de esquema exigem a emissão de uma migration numerada sequencial em `crates/souls_memory/migrations/V00X__descricao.sql`. É expressamente proibido alterar nomes de colunas ou remover constraints em produção sem recriação atômica via tabela de transição temporária.
2. **PROIBIÇÃO DE MODIFICAÇÃO DE PRAGMAS:** Sob nenhuma hipótese o agente de IA deve sugerir alterar `journal_mode` de `WAL` para `DELETE` ou desativar `foreign_keys`.
3. **PROIBIÇÃO DE INSERÇÃO DIRETA FORA DO TOKIO RUNTIME:** Qualquer I/O no SQLite ou LanceDB deve ser despachado de forma assíncrona nas threads especializadas do Tokio em `souls_memory`.
4. **INTEGRIDADE DE CHECKSUM:** A tabela `session_checkpoints` deve conter obrigatoriamente o hash SHA-256 do payload cru gerado no gancho `on_pre_compress` do Hermes Agent para fins de auditoria forense de integridade conversacional.

## 7. TABELAS DE PERCEPÇÃO MULTIMODAL E RAPPORT POLIVAGAL (`v0.9.3` / `ADR-033`)

Definidas em `crates/souls_memory/src/sqlite.rs` (`CANONICAL_DDL_MANIFEST`) e operadas por `crates/souls_memory/src/rapport.rs`:

### 7.1 Tabela `#15 user_rapport_profile`

Armazena a modelagem linguística adaptativa (EMA $\alpha = 0.15$) e os parâmetros polivagais de cadência vocal do usuário.

```sql
-- 15. User Rapport & Polivagal Cognitive Profile (v0.9.3 / ADR-033)
CREATE TABLE IF NOT EXISTS user_rapport_profile (
    user_id TEXT PRIMARY KEY NOT NULL,
    formality_score REAL NOT NULL DEFAULT 3.5 CHECK(formality_score >= 0.0 AND formality_score <= 10.0),
    avg_sentence_length INTEGER NOT NULL DEFAULT 12 CHECK(avg_sentence_length >= 1),
    preferred_pacing TEXT NOT NULL DEFAULT 'short_direct' CHECK(preferred_pacing IN ('short_direct', 'elaborate', 'bulleted')),
    slang_lexicon_json TEXT NOT NULL DEFAULT '[]',
    mirroring_ratio REAL NOT NULL DEFAULT 0.25 CHECK(mirroring_ratio >= 0.0 AND mirroring_ratio <= 0.35),
    active_cognitive_mode TEXT NOT NULL DEFAULT 'auto' CHECK(active_cognitive_mode IN ('auto', 'hands_on', 'sparring', 'decompression', 'crisis_paralysis', 'philosophical')),
    contemplative_base_ms INTEGER NOT NULL DEFAULT 250 CHECK(contemplative_base_ms >= 100 AND contemplative_base_ms <= 1000),
    backchannel_enabled INTEGER NOT NULL DEFAULT 1 CHECK(backchannel_enabled IN (0, 1)),
    last_emotion TEXT NOT NULL DEFAULT 'neutral',
    turn_count INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL
) STRICT;
```

### 7.2 Tabela `#16 vision_snapshot_ledger`

Registra snapshots sob demanda de tela para auditoria efêmera, marcas Set-of-Mark (SoM) e deduplicação SHA-256 por sessão e janela alvo (com teto de omissão `MAX_SNAPSHOT_OMISSION_STREAK = 5`).

```sql
-- 16. Vision Snapshot Dedup & Ephemeral Audit Ledger (v0.9.3 / ADR-033)
CREATE TABLE IF NOT EXISTS vision_snapshot_ledger (
    snapshot_id TEXT PRIMARY KEY NOT NULL,
    session_id TEXT NOT NULL,
    app_name TEXT NOT NULL,
    window_title TEXT NOT NULL,
    sha256_hash TEXT NOT NULL,
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    som_marks_count INTEGER NOT NULL DEFAULT 0,
    escalation_reason TEXT NOT NULL,
    screen_unchanged INTEGER NOT NULL DEFAULT 0 CHECK(screen_unchanged IN (0, 1)),
    created_at INTEGER NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_vision_snapshot_session_target
    ON vision_snapshot_ledger (session_id, app_name, window_title, created_at DESC);
```

### 7.3 Correspondência em Rust (`crates/souls_protocol/src/multimodal.rs`)

- **`UserRapportProfileDto`:** Mapeia 1:1 a tabela `user_rapport_profile`, aplicando `clamp_mirroring_ratio` (`[0.0, 0.35]`), `CognitiveVoiceMode` (`auto`, `hands_on`, `sparring`, `decompression`, `crisis_paralysis`, `philosophical`) e `DetectedEmotionTag`.
- **`VisualSnapshotResultDto` / `VisionEscalationReason`:** Mapeiam a auditoria e o resultado da captura sob demanda de `vision_snapshot_ledger` acompanhados dos marcadores `SomOverlayMark` e do diagnóstico `BlindSpotAssessment`.

---

## 8. TABELAS DO SOULS EVOLUTIVE HARNESS (`v0.9.4` / `ADR-034`)

Definidas em `crates/souls_memory/src/sqlite.rs` (`CANONICAL_DDL_MANIFEST` — totalizando **19** tabelas `STRICT`) e operadas por `crates/souls_memory/src/evolve.rs`:

### 8.1 Tabela `#17 epistemic_memory_tombstones`

Implementa o padrão **TencentDB JIT Tombstone**: invalida memórias contraditórias de forma lógica (`status = 'superseded'`) sem nunca deletar fisicamente registros da partição `STABLE` (ADR-006), filtrando-os em 0 ms do RRF Recall / FTS5 com restauração humana em 1 clique (`status = 'restored'`).

```sql
-- 17. Epistemic Memory JIT Tombstones (v0.9.4 / ADR-034 — TencentDB Tombstone Pattern)
CREATE TABLE IF NOT EXISTS epistemic_memory_tombstones (
    tombstone_id TEXT PRIMARY KEY NOT NULL,
    superseded_memory_id TEXT NOT NULL UNIQUE,
    superseded_by_memory_id TEXT NOT NULL,
    category TEXT NOT NULL,
    superseded_content_preview TEXT NOT NULL,
    new_content_preview TEXT NOT NULL,
    reason_pt TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'superseded' CHECK(status IN ('superseded', 'restored')),
    created_at INTEGER NOT NULL,
    restored_at INTEGER
) STRICT;

CREATE INDEX IF NOT EXISTS idx_tombstones_superseded_status
    ON epistemic_memory_tombstones (superseded_memory_id, status);
```

### 8.2 Tabela `#18 weevolve_ratings`

Armazena avaliações em malha fechada pelo algoritmo **Bradley-Terry ELO & EMA ($\alpha = 0.15$)** para fibras Cordis, skills, dicas de ferramentas e perfis de subagentes.

```sql
-- 18. WeEvolve Bradley-Terry ELO & EMA Ratings (v0.9.4 / ADR-034)
CREATE TABLE IF NOT EXISTS weevolve_ratings (
    target_id TEXT PRIMARY KEY NOT NULL,
    target_kind TEXT NOT NULL CHECK(target_kind IN ('cordis_fiber', 'skill', 'tool_guidance', 'subagent_profile')),
    elo_rating REAL NOT NULL DEFAULT 1200.0,
    ema_score REAL NOT NULL DEFAULT 0.5 CHECK(ema_score >= 0.0 AND ema_score <= 1.0),
    total_matches INTEGER NOT NULL DEFAULT 0,
    last_signal TEXT NOT NULL DEFAULT 'init',
    updated_at INTEGER NOT NULL
) STRICT;
```

### 8.3 Tabela `#19 catnap_consolidation_ledger`

Registra cada micro-fatia cooperativa executada ou preemptada pelo **Cognitive Catnap Protocol**, preservando `runmark_fingerprint` SHA-256, `cursor_checkpoint` e custo FinOps real.

```sql
-- 19. Cognitive Catnap & Shadow Probing Consolidation Ledger (v0.9.4+5 / ADR-034)
CREATE TABLE IF NOT EXISTS catnap_consolidation_ledger (
    slice_id TEXT PRIMARY KEY NOT NULL,
    slice_kind TEXT NOT NULL CHECK(slice_kind IN ('shadow_probe_ppc', 'ladybug_reconcile', 'obsidian_wiki_sync', 'langevin_micro_batch', 'diary_distillation', 'ralph_crystallize')),
    runmark_fingerprint TEXT NOT NULL,
    cursor_checkpoint TEXT NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('completed', 'preempted', 'skipped', 'failed')),
    duration_ms REAL NOT NULL DEFAULT 0.0,
    cost_usd REAL NOT NULL DEFAULT 0.0,
    summary_pt TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    trigger_mode TEXT NOT NULL DEFAULT 'automatic',
    actor TEXT NOT NULL DEFAULT 'catnap_daemon',
    provenance_json TEXT
) STRICT;
-- Migração idempotente garantida por ensure_catnap_audit_columns() e hidratação UTC diária por get_catnap_utc_day_totals().

CREATE INDEX IF NOT EXISTS idx_catnap_ledger_created
    ON catnap_consolidation_ledger (created_at DESC);
```

### 8.4 Tabela `#20 epistemic_observations` (`v0.9.4+4` — BUG-001)

Armazena observações factuais estruturadas associadas a entidades do Hipocampo L3 e consultadas por `mem_search` / `mem_add_observations` / `mem_delete_observations`.

```sql
-- 20. Epistemic Observations (Structured Entity Observations)
CREATE TABLE IF NOT EXISTS epistemic_observations (
    id TEXT PRIMARY KEY NOT NULL,
    entity_name TEXT NOT NULL,
    observation TEXT NOT NULL,
    source_ref TEXT NOT NULL DEFAULT 'mcp',
    created_at INTEGER NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_epistemic_observations_entity
    ON epistemic_observations (entity_name, created_at DESC);
```

### 8.5 Correspondência em Rust (`crates/souls_protocol/src/harness_evolve.rs`)

- **`MemoryTombstoneDto`:** Espelha `epistemic_memory_tombstones` e é complementado por arestas `conflicts_with` no `LadybugDB`.
- **`WeEvolveRatingDto`:** Espelha `weevolve_ratings` e alimenta o detector de deriva Split-Brain no `CordisMicrokernel`.
- **`CatnapSliceRecordDto` & `CatnapConfigDto`:** Espelham `catnap_consolidation_ledger` e a seção persistida `[evolutive_harness]` em `souls_config.toml`.

---

## 9. BANCO ISOLADO `souls_anthropophagy.db` (`v0.9.5` / `ADR-036`)

Definido em `crates/souls_anthropophagy/src/store/schema.rs` (`ANTHROPOPHAGY_DDL_MANIFEST`, isolado de `souls_memory.db` em `Z:\souls_engine\.souls_data\db\souls_anthropophagy.db` — totalizando **10** tabelas `STRICT`, índice FTS5 e **3** views):

| # | Tabela `STRICT` / View | Papel Canônico |
|---|------------------------|----------------|
| 1 | `anthropophagy_repos` | Intake de repositórios, estado da máquina de pipeline, ETag GitHub, política SPDX (`permissive`/`copyleft_viral`/`restrictive`/`unknown` — estas três últimas fail-closed para código per `ADR-037`), decisão e prioridade HITL, `retry_count` e `last_error`. |
| 2 | `anthropophagy_blobs` | 11 artefatos estáticos canônicos (`blob_01_promessa_readme` .. `blob_11_ux_contracts`) com SHA-256, bytes e score 0–100 de densidade/qualidade (`blob_quality.rs`). |
| 3 | `anthropophagy_essences` | Essências desidratadas em CPU/SLM (`_essence_NN_*`), zona de roteamento, modelo utilizado e contagem de tokens. |
| 4 | `anthropophagy_packages` | Pacotes contextuais balanceados (`A`, `B`, `C`) para alimentar as 3 Lentes sem estourar janela de contexto. |
| 5 | `anthropophagy_debates` | Registro estruturado das 3 Lentes (`lens_a_json`, `lens_b_json`, `lens_c_json`) e telemetria de modelos usados. |
| 6 | `anthropophagy_solutions` | Veredito executivo SGR completo, ouro a extrair, vetores de destino (`landing_vectors_json`), 16 eixos qualitativos, 11 notas base e scores derivados ponderados + FTS5 (`anthropophagy_solutions_fts` + triggers `ai`/`ad`/`au`). |
| 7 | `anthropophagy_justifications` | Justificativas discriminantes por bloco (`block_3`) exigidas pelo guarda Anti-Homogenização. |
| 8 | `anthropophagy_solution_history` | Snapshots históricos por versão analisada para auditoria de regressão e evolução temporal. |
| 9 | `anthropophagy_runs` | Execuções em lote, contagem concluída/falha, consumo de tokens/cache e gasto USD vs `max_budget_usd`. |
| 10 | `anthropophagy_deep_components` | Decomposição granular de componentes aprovados e contratos públicos de API para incorporação. |
| V1 | `vw_action_matrix` | Visão filtrada de soluções acionáveis (`STACK_CORE_PLAN_*`, `INTEGRATE_AS_COMPONENT`, `ABSORB_PARTIALLY`) livres de embargo. |
| V2 | `vw_quarantine_radar` | `LEFT JOIN` cobrindo itens com embargo, risco alto/crítico, licença `copyleft_viral`/`restrictive` ou `version_drift_detected = 1`. |
| V3 | `vw_ecosystem_topology` | Agregação estatística por macrocategoria, topologia arquitetural e natureza funcional. |
