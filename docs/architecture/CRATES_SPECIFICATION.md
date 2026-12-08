# CRATES_SPECIFICATION.md — Dicionário e Matriz Arquitetural das 11 Crates Canônicas

> **ESTATUS DO DOCUMENTO:** CANÔNICO E OBRIGATÓRIO (DOCS-AS-GUARDRAILS)
> **APLICAÇÃO:** Todos os agentes de IA (Cursor, Windsurf, Claude Code, Trae, Hermes) e engenheiros humanos.
> **PROPÓSITO:** Congelar as fronteiras de software, eliminar acoplamentos circulares e erradicar o _Context Rot_ por invasão de escopo no Cargo Workspace do **Souls Engine**.

## 1. PREÂMBULO E TOPOLOGIA GERAL DO WORKSPACE

O workspace do Souls Engine é concebido como um **Grafo Acíclico Dirigido (DAG)** de dependências estáticas de alta performance, projetado para compilação nativa no Windows 11 MSVC (`x86_64-pc-windows-msvc`) sobre Dev Drive ReFS (`Z:\souls_engine`).

### 1.1 A Lei Inegociável da Topologia de 11 Crates

O workspace é composto por **exatamente 11 crates canônicas** (formalizadas pelo Arquiteto Humano no protocolo `/grill-me` e consolidada pelo ADR-010). É expressamente proibido:
1. Adicionar crates satélites temporárias ou auxiliares fora das 11 canônicas.
2. Fundir ou colapsar crates existentes.
3. Criar dependências circulares diretas ou indiretas.

### 1.2 Grafo Canônico de Dependências (Matriz de Fluxo)

A tabela abaixo define a matriz estrita de importações permitidas no workspace. Qualquer adição de dependência cruzada fora desta matriz requer aprovação humana prévia e emissão de ADR.


| **Crate de Origem**           | **Dependências Permitidas no Workspace (Pode Importar)**                  | **Crates que Podem Importá-la (Pode ser Importada por)**                                                                                                         | **Nível Arquitetural**                 |
| ----------------------------- | ------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------- |
| **`souls_protocol`**          | _(Nenhuma dependência de workspace)_                                      | Todas as 10 crates do workspace                                                                                                                                  | **Nível 0 (Fundação Pura)**            |
| **`souls_core`**              | `souls_protocol`                                                          | `souls_ast`, `souls_memory`, `souls_inference_runtime`, `souls_model_router`, `souls_llm_local_arena`, `souls_llm_cloud_arena`, `souls_anthropophagy`, `souls_server` | **Nível 1 (Infraestrutura Base)**      |
| **`souls_ast`**               | `souls_protocol`, `souls_core`                                            | `souls_anthropophagy`, `souls_server`                                                                                                                            | **Nível 2 (Análise Estática)**         |
| **`souls_memory`**            | `souls_protocol`, `souls_core`                                            | `souls_model_router`, `souls_server`                                                                                                                             | **Nível 2 (Persistência & Hipocampo)** |
| **`souls_inference_runtime`** | `souls_protocol`, `souls_core`                                            | `souls_llm_local_arena`, `souls_llm_inventory`, `souls_model_router`, `souls_server`                                                                             | **Nível 2 (Silício & Runtimes)**       |
| **`souls_llm_local_arena`**   | `souls_protocol`, `souls_core`, `souls_inference_runtime`                 | `souls_server`                                                                                                                                                   | **Nível 3 (Benchmarking Silício)**     |
| **`souls_llm_cloud_arena`**   | `souls_protocol`, `souls_core`                                            | `souls_model_router`, `souls_server`                                                                                                                             | **Nível 3 (Benchmarking Nuvem)**      |
| **`souls_llm_inventory`**     | `souls_protocol`, `souls_inference_runtime`                               | `souls_server`                                                                                                                                                   | **Nível 3 (Inventário & Downloader)**  |
| **`souls_model_router`**      | `souls_protocol`, `souls_core`, `souls_memory`, `souls_inference_runtime`, `souls_llm_cloud_arena` | `souls_server`                                                                                                                          | **Nível 3 (Inteligência FinOps)**      |
| **`souls_anthropophagy`**     | `souls_protocol`, `souls_core`, `souls_ast`                               | `souls_server`                                                                                                                                                   | **Nível 3 (Engenharia Reversa)**       |
| **`souls_server`**            | Todas as 10 crates anteriores                                             | _(Nenhuma — Binário Executável Raiz)_                                                                                                                            | **Nível 4 (Aplicação Executável)**     |

## 2. ESPECIFICAÇÃO DETALHADA DAS 11 CRATES

### 2.1 `souls_protocol`

#### Missão Canônica Única

Centralizar os contratos de dados agnósticos, envelopes de comunicação JSON-RPC 2.0, esquemas formais de ferramentas MCP e definições estruturais Arrow, garantindo interoperabilidade com zero dependências de I/O de rede ou disco.

#### Grafo de Dependências

- **Dependências do Workspace:** Nenhuma.
- **Crates Dependentes:** Todas (`souls_core`, `souls_ast`, `souls_memory`, `souls_inference_runtime`, `souls_model_router`, `souls_llm_local_arena`, `souls_anthropophagy`, `souls_server`).
- **Crates Externas Homologadas:** `serde` (com feature `derive`), `serde_json`, `arrow` (versão alinhada ao LanceDB), `thiserror`.

#### Estrutura Canônica de Módulos (`crates/souls_protocol/src/`)

- `lib.rs`: Reexportação canônica e declaração da macro `#![forbid(unsafe_code)]`.
- `dto.rs`: Data Transfer Objects universais (telemetria, métrica $E^3$, status do hardware).
- `mcp.rs`: Estruturas do protocolo Model Context Protocol (RPC request, response, error, tool definitions).
- `lean.rs`: Tipos de dados compactados sob a notação LEAN (representação sintética sem ruído).
- `multimodal.rs`: Contratos puros `v0.9.3` para visão híbrida, SoM, cascata TTS/STT, PCOMP, Gateway OpenAI Audio e `UserRapportProfileDto`.
- `harness_evolve.rs`: Contratos puros `v0.9.4` (`ADR-034`) para slots `c1`–`c8`, pinagem SHA-256, fibras Cordis, configuração/ledger Catnap, Tombstones JIT, WeEvolve ELO/EMA, Ralph Loop e `DomainExperienceEntryDto`.
- `error.rs`: Enumeração canônica de códigos de erro JSON-RPC e erros de serialização.

#### Superfície Pública Canônica

- `struct JsonRpcRequest<T>` / `struct JsonRpcResponse<T>` / `struct JsonRpcError`
- `struct McpToolDefinition` / `struct McpToolCall` / `struct McpToolResult`
- `enum EpistemicPartition { Stable, Evolving }`
- `struct TelemetrySnapshot` / `struct FinOpsMetricE3`

#### Anti-Patterns Estritos (Linhas Vermelhas)

- **PROIBIDO** importar `tokio`, `std::net`, `reqwest` ou qualquer crate de runtime de I/O.
- **PROIBIDO** acessar o sistema de arquivos (`std::fs`).
- **PROIBIDO** introduzir tipos dependentes de arquiteturas específicas (ex: Win32 FFI).
- **PROIBIDO** qualquer uso de código `unsafe`.

#### Comando de Validação

```
cargo check -p souls_protocol
cargo test -p souls_protocol
```

### 2.2 `souls_core`

#### Missão Canônica Única

Prover serviços bare-metal de baixo nível, inicialização do Tokio Runtime, telemetria estruturada, barreiras assíncronas contra pânico, buffers de agregação MPSC para proteção do NVMe e abstrações de I/O no Dev Drive ReFS.

#### Grafo de Dependências

- **Dependências do Workspace:** `souls_protocol`.
- **Crates Dependentes:** `souls_ast`, `souls_memory`, `souls_inference_runtime`, `souls_model_router`, `souls_llm_local_arena`, `souls_anthropophagy`, `souls_server`.
- **Crates Externas Homologadas:** `tokio` (features `full`), `tracing`, `tracing-subscriber`, `tracing-appender`, `windows-sys` (`0.61`), `thiserror`.

#### Estrutura Canônica de Módulos (`crates/souls_core/src/`)

- `lib.rs`: Ponto de entrada da infraestrutura e exportação de guardrails de inicialização.
- `paths.rs` & `llm_wiki.rs`: Resolvedor único de caminhos canônicos (`SOULS_DATA_DIR` ➔ dev `.souls_data` ➔ `%LOCALAPPDATA%\SoulsEngine\data`, `ADR-038`), guarda anti-OneDrive para modelos pesados e *scaffolder* idempotente de **LLM Wiki** com Obsidian Bases (`.base`) (`#![forbid(unsafe_code)]`).
- `config.rs`: Leitor e validador de configurações centrais ancorado dinamicamente via `souls_core::paths`.
- `logging.rs`: Tracing estruturado assíncrono com rotação não bloqueante.
- `panic.rs`: Envoltórios `catch_unwind` assíncronos para contenção de pânicos em tarefas do Tokio.
- `mpsc_flusher.rs`: Canal produtor-consumidor MPSC para amortização de escritas em disco (Batch Flushing de 5s).
- `fs.rs`: Primitivos de manipulação de arquivos com detecção dinâmica de volume (`GetVolumeInformationW`): ReFS Block Cloning CoW (`FSCTL_DUPLICATE_EXTENTS_TO_FILE`) em ReFS e fallback seguro/snapshots `VACUUM INTO` em **NTFS de primeira classe (`ADR-038`)**, com validação de caminho confinada a `data_dir()` e `workspace_root()`.
- `subprocess_guard.rs` & `file_locker.rs`: Isolamento de subprocessos Windows NT via `WindowsJobGuard` (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) com timeout/dreno de pipes e travamento de arquivos.
- **Fronteira `unsafe` (`ADR-037`):** Exceção Win32 FFI (`windows-sys = "0.61"`) restrita estritamente a `fs.rs` e `subprocess_guard.rs`; módulos de lógica pura (`google_bridge/*`, `harness/*`) mantêm `#[forbid(unsafe_code)]` / `#![forbid(unsafe_code)]`.
- `vision/`: Percepção cognitiva híbrida O(1) (`ax_tree.rs` UIA `-STA`/LEAN, `diff.rs` estrutural, `snapshot.rs` SoM + Blind-Spot + GDI `0 MB VRAM`).
- `audio/`: Pipeline vocal PT-BR soberano em CPU (`ZERO_AUDIO_VRAM_CONSUMPTION_MB = 0`, PCOMP, SenseVoice, Camada 3, cascatas TTS/STT e provisionamento `Systran/faster-whisper-base`).
- `harness/`: Evolutive Harness `v0.9.4` (`surface.rs` SHA-256 `c1` fail-closed + `SCRUB_ENV` + POSIX path normalization + ACI folding, `cordis.rs` microkernel LIFO + coeffects + drift guard, `catnap.rs` `< 1 ms` preemption + Quiet Hours + backoff isolado + `runmark.fingerprint`).

#### Superfície Pública Canônica

- `pub fn init_tracing(log_level: &str) -> Result<WorkerGuard, CoreError>`
- `pub async fn run_safe_task<F, T>(future: F) -> Result<T, CoreError> where F: Future<Output = T>`
- `pub struct MpscBatchBuffer<T> { tx: tokio::sync::mpsc::Sender<T> }`
- `pub fn ensure_refs_directory(path: &Path) -> Result<(), CoreError>`

#### Anti-Patterns Estritos (Linhas Vermelhas)

- **PROIBIDO** importar runtimes de IA (`llama.cpp`, `ort`) ou bibliotecas de parsing sintático.
- **PROIBIDO** referenciar bibliotecas de banco de dados (`sqlx`, `lancedb`).
- **PROIBIDO** utilizar `winapi v0.3.9` ou `core_affinity` (usar exclusivamente `windows-sys = "0.61"`).
- **PROIBIDO** realizar escritas síncronas bloqueantes de telemetria direto no disco.

#### Comando de Validação

```
cargo check -p souls_core
cargo test -p souls_core
```

### 2.3 `souls_ast`

#### Missão Canônica Única

Executar análise sintática estática de código-fonte em alta velocidade e em memória, extraindo esqueletos estruturais desidratados (outlines), recortes semânticos de escopo (slices), Myers Diffs seguros e métricas de calor via Frecency gitoxide.

#### Grafo de Dependências

- **Dependências do Workspace:** `souls_protocol`, `souls_core`.
- **Crates Dependentes:** `souls_anthropophagy`, `souls_server`.
- **Crates Externas Homologadas:** `wasmtime` (`51+`, sandbox puro sem WASI/component-model), `similar` (algoritmo Myers Diff), `gix` (`gitoxide v0.91+`, modular sem `default-features`), `dashmap`.

#### Estrutura Canônica de Módulos (`crates/souls_ast/src/`)

- `lib.rs`: Interface pública para desidratação e fatiamento sintático.
- `treesitter.rs`: Gerenciador de parsers, compilação de gramáticas nativas e cursor pools.
- `outline.rs`: Algoritmo de desidratação na origem (Source-Side Dehydration) eliminando corpos de funções.
- `slice.rs`: Localizador pontual de nós sintáticos por símbolo (`AIAgent::step`, `struct GgufHeader`).
- `myers.rs`: Computador de diferenças mínimas com verificação de invariantes estruturais de fechamento.
- `heatmap.rs`: Extrator de histórico de commits via `gitoxide` para cálculo da métrica de Frecency ($F$).

#### Superfície Pública Canônica

- `pub fn generate_outline(code: &str, language: SupportedLang) -> Result<String, AstError>`
- `pub fn extract_symbol_slice(code: &str, language: SupportedLang, query: &str) -> Result<String, AstError>`
- `pub fn compute_safe_myers_diff(old_content: &str, new_content: &str) -> Result<MyersPatch, AstError>`
- `pub fn calculate_repo_frecency(repo_path: &Path, time_window_days: u32, half_life_days: f64) -> Result<Vec<FileHeatEntry>, AstError>`

#### Anti-Patterns Estritos (Linhas Vermelhas)

- **PROIBIDO** ler arquivos de disco de forma descontrolada dentro dos parsers (a função deve receber `&str` ou `&[u8]`).
- **PROIBIDO** gerar código através de heurísticas regex ingênuas onde Tree-sitter for obrigatório.
- **PROIBIDO** salvar ou emitir saídas contendo quebras de linha CRLF (`\r\n`).
- **PROIBIDO** invocar o binário `git.exe` via `std::process::Command` (utilizar estritamente a API bare-metal do `gitoxide`).

#### Comando de Validação

```
cargo check -p souls_ast
cargo test -p souls_ast
```

### 2.4 `souls_memory`

#### Missão Canônica Única

Operar como o Hipocampo L3 soberano, gerenciando com exclusividade o banco relacional FrankenSQLite em modo STRICT WAL, o repositório vetorial LanceDB em Dev Drive, o grafo ontológico LadybugDB e as rotinas noturnas do Chyros Daemon.

#### Grafo de Dependências

- **Dependências do Workspace:** `souls_protocol`, `souls_core`.
- **Crates Dependentes:** `souls_anthropophagy`, `souls_model_router`, `souls_server`.
- **Crates Externas Homologadas:** `sqlx` (com SQLite, runtime-tokio-rustls), `lancedb`, `arrow`, `petgraph` (base do grafo LadybugDB), `thiserror`.

#### Estrutura Canônica de Módulos (`crates/souls_memory/src/`)

- `lib.rs`: Coordenação do subsistema de memória e pooling de conexões.
- `sqlite.rs`: Pool de conexões FrankenSQLite STRICT WAL (**20** tabelas canônicas: 19 `STRICT` + 1 virtual `FTS5`), aplicação de PRAGMAs NT e migrations DDL.
- `lancedb.rs`: Camada colunar vetorial com governança de arquivos `mmap` e proteção Win32.
- `ladybug.rs`: Grafo ontológico de dependências em memória RAM com busca em largura (BFS).
- `chyros.rs`: Daemon assíncrono noturno executando Langevin Decay e `VACUUM INTO`.
- `rrf.rs`: Reciprocal Rank Fusion combinando resultados BM25 (SQLite FTS5) e cosseno (LanceDB).
- `rapport.rs`: Motor de Rapport Polivagal EMA (`user_rapport_profile`, clamping `mirroring_ratio <= 0.35`) e ledger de deduplicação SHA-256 (`vision_snapshot_ledger`).
- `evolve.rs`: Persistência Evolutive Harness `v0.9.4` (`ADR-034`: Tombstones lógicos `epistemic_memory_tombstones` + aresta `conflicts_with` no `LadybugDB`, `WeEvolve` Bradley-Terry ELO/EMA em `weevolve_ratings`, ledger Catnap `catnap_consolidation_ledger` e `DomainExperienceLibrary` `EXPERIENCE.md`/`INDEX.md`).

#### Superfície Pública Canônica

- `pub struct SoulsMemoryStore { sqlite_pool: SqlitePool, lance_table: lancedb::Table, ... }`
- `pub async fn hybrid_recall(&self, query: &str, limit: usize) -> Result<Vec<MemoryRecallEntry>, MemoryError>`
- `pub async fn persist_turn(&self, session_id: &str, user: &str, assistant: &str) -> Result<(), MemoryError>`
- `pub async fn execute_checkpoint_v2(&self, session_id: &str, messages: &[MessageDto]) -> Result<(), MemoryError>`
- `pub async fn run_chyros_metabolism(&self) -> Result<ChyrosReport, MemoryError>`

#### Anti-Patterns Estritos (Linhas Vermelhas)

- **PROIBIDO** permitir que processos externos abram arquivos LanceDB em `Z:\souls_engine\.souls_data\vectors\` diretamente.
- **PROIBIDO** criar tabelas no SQLite sem a cláusula obrigatória `STRICT`.
- **PROIBIDO** executar `PRAGMA journal_mode = DELETE` ou alterar o modo WAL.
- **PROIBIDO** aplicar decaimento estocástico (Langevin Decay) sobre a partição `STABLE`.
- **PROIBIDO** alocar tensores em memória de vídeo (VRAM). O LanceDB deve rodar com **0 MB de VRAM**.

#### Comando de Validação

```
cargo check -p souls_memory
cargo test -p souls_memory
```

### 2.5 `souls_inference_runtime`

#### Missão Canônica Única

Prover a camada bare-metal de execução de silício local, gerenciando o ONNX Runtime na CPU (Tier 0), llama.cpp para logit probing na CPU (Tier 0.5), inferência acelerada CUDA na RTX 2060m (Tier 1), leitor GGUF zero-copy em $\mathcal{O}(1)$, monitor térmico NVML e esteira de Response Healing.

#### Grafo de Dependências

- **Dependências do Workspace:** `souls_protocol`, `souls_core`.
- **Crates Dependentes:** `souls_llm_local_arena`, `souls_model_router`, `souls_server`.
- **Crates Externas Homologadas:** `ort` (ONNX Runtime com CPU AVX2), `memmap2`, `nvml-wrapper`, `serde_json`, `thiserror`.

#### Estrutura Canônica de Módulos (`crates/souls_inference_runtime/src/`)

- `lib.rs`: Interface unificada de despacho de inferência local e alocação de tensores.
- `onnx.rs`: Driver de inferência rápida em CPU para ModernBERT / GLiClass (Tier 0).
- `llamacpp.rs`: Interface nativa com o backend llama.cpp para CPU (Tier 0.5) e dGPU CUDA (Tier 1), com resolução dinâmica da build mais recente.
- `gguf_mmap.rs`: Parser de cabeçalhos binários GGUF em $\mathcal{O}(1)$ via visualizações de memória virtual.
- `nvml.rs`: Watchdog termodinâmico com amostragem a cada 500 ms de VRAM e temperatura da RTX 2060m.
- `vision_ephemeral.rs`: Executor visual efêmero `EphemeralVisionRunner` (`Qwen2.5-VL-3B-Instruct-Q4_K_M`, seleção prioritária com `mmproj` irmão, trava NVML `<= 4.200 MB` VRAM / `< 78.0 °C` e arquivos transitórios em `.souls_data/vision_snapshots`).
- `healing.rs`: Algoritmo determinístico baseado em pilha para correção em voo de JSONs truncados ou defeituosos.

#### Superfície Pública Canônica

- `pub struct HardwareWatchdog { ... }`
- `pub fn inspect_gguf_metadata_o1(path: &Path) -> Result<GgufMetadataInfo, InferenceError>`
- `pub async fn infer_tier0_classify(&self, input: &str) -> Result<ClassificationOutput, InferenceError>`
- `pub async fn infer_tier1_generate(&self, prompt: &str, params: &GenParams) -> Result<String, InferenceError>`
- `pub fn heal_json_response(raw: &str) -> Result<serde_json::Value, InferenceError>`

#### Anti-Patterns Estritos (Linhas Vermelhas)

- **PROIBIDO** ultrapassar o teto útil de VRAM derivado em runtime via `/health.hardware.vram_usable_mb` (`vram_total_mb - config.wddm_reserve_mb`, reserva padrão configurável `850 MB`).
- **PROIBIDO** manter Tier 1 e Tier 2 simultaneamente ativos na memória dedicada da GPU (Exclusão Mútua de VRAM).
- **PROIBIDO** acionar shared memory fallback via barramento PCIe (o Watchdog deve abortar antes do spillover).
- **PROIBIDO** código `unsafe` sem a justificativa documental obrigatória `// SAFETY: <racional>` (delimitado a FFI e `memmap2`).

#### Comando de Validação

```
cargo check -p souls_inference_runtime
cargo test -p souls_inference_runtime
```

### 2.6 `souls_model_router`

#### Missão Canônica Única

Implementar o motor de inteligência FinOps e roteamento contextual bayesiano multiobjetivo (**ParetoBandit**), calculando a fronteira de Pareto com barreira termodinâmica $\Phi$ e métrica $E^3$ exclusivamente para subagentes (`delegate_task`) e slots auxiliares (`auxiliary.*`).

#### Grafo de Dependências

- **Dependências do Workspace:** `souls_protocol`, `souls_core`, `souls_memory`, `souls_inference_runtime`.
- **Crates Dependentes:** `souls_server`.
- **Crates Externas Homologadas:** `rand` (amostragem bayesiana), `rand_distr` (distribuição Beta), `serde`, `thiserror`.

#### Estrutura Canônica de Módulos (`crates/souls_model_router/src/`)

- `lib.rs`: Orquestração da decisão de roteamento e registro de recompensas.
- `bandit.rs`: Algoritmo Contextual Multi-Armed Bandit com Thompson Sampling e barreira termodinâmica $\Phi$.
- `finops.rs`: Calculadora da Métrica $E^3$ (Eficácia, Economia, Eficiência) e gestão de custos por token.
- `context.rs`: Extrator de recursos contextuais da tarefa ($x_i \in \mathbb{R}^d$: contagem de tokens, densidade de código, complexidade ciclomática).
- `priors.rs`: Persistência e atualização contínua dos hiperparâmetros $\alpha$ e $\beta$ no SQLite.

#### Superfície Pública Canônica

- `pub struct ParetoBanditRouter { ... }`
- `pub async fn route_task(&self, task: &TaskContext) -> Result<RoutingDecision, RouterError>`
- `pub async fn record_outcome(&self, task_id: &str, outcome: &TaskOutcome) -> Result<(), RouterError>`
- `pub fn calculate_e3_metric(structural_score: f64, direct_cost: f64, latency_sec: f64) -> f64`

#### Anti-Patterns Estritos (Linhas Vermelhas)

- **PROIBIDO** aplicar chaveamento de modelo turno-a-turno dentro da conversa principal (_intradialogue turn-level switching_).
- **PROIBIDO** carregar pesos de modelos de linguagem ou executar inferência dentro desta crate.
- **PROIBIDO** hardcodar preços de APIs ou priors bayesianos sem possibilidade de calibração dinâmica.

#### Comando de Validação

```
cargo check -p souls_model_router
cargo test -p souls_model_router
```

### 2.7 `souls_llm_local_arena`

#### Missão Canônica Única

Executar suítes de benchmarking empírico contínuo, aferição de tokens por segundo reais no hardware da máquina (Intel i9 + RTX 2060m), testes de rigidez sintática contra gramáticas JSON com `llguidance` e alimentação empírica dos priors do ParetoBandit.

#### Grafo de Dependências

- **Dependências do Workspace:** `souls_protocol`, `souls_core`, `souls_inference_runtime`.
- **Crates Dependentes:** `souls_server`.
- **Crates Externas Homologadas:** `llguidance`, `tokio`, `serde`, `serde_json`, `thiserror`.

#### Estrutura Canônica de Módulos (`crates/souls_llm_local_arena/src/`)

> **ESPECIFICAÇÃO DETALHADA E TAXONOMIA:** Consulte [`docs/architecture/ARENA_BENCHMARK_SPECIFICATION.md`](file:///Z:/souls_engine/docs/architecture/ARENA_BENCHMARK_SPECIFICATION.md) e [`docs/decisions/adrs/ADR-007-Desacoplamento-Ontologico-Arena-Benchmark-Types.md`](file:///Z:/souls_engine/docs/decisions/adrs/ADR-007-Desacoplamento-Ontologico-Arena-Benchmark-Types.md).

- `lib.rs`: Interface executiva da Arena e re-exportação de contratos de benchmark.
- `domain/`: Entidades de domínio desatreladas (`ModelDescriptor`, `ArenaInferEngine`, `EngineType`).
- `discovery/`: Scanner de modelos locais zero-copy (`scanner.rs`, `metadata.rs`, `vault.rs`).
- `batteries/`: As 5 Baterias de Teste (`type1_hardware.rs`, `type2_cognitive.rs`, `type3_vision.rs`, `type4_speculative.rs`, `type5_pressure.rs`).
- `harness/`: Isolamento em worker thread com `catch_unwind` e barreira NVML.
- `reporters/`: Formatadores de saída para terminal e relatórios Markdown em `docs/telemetry/reports/`.
- `bin/souls_arena.rs`: CLI Standalone executável para disparo de avaliações via terminal.

#### Superfície Pública Canônica

- `pub async fn run_benchmark(descriptor: &ModelDescriptor, battery: BenchmarkType, engine: EngineType) -> Result<BenchmarkReport, ArenaError>`
- `pub fn scan_local_models(search_paths: &[PathBuf]) -> Result<Vec<ModelDescriptor>, ArenaError>`
- `pub async fn recalculate_and_sync_task_profiles(&self) -> Result<usize, ArenaError>` (Cálculo e persistência atômica da Fronteira de Pareto e notas multi-perfil no SQLite — ADR-008)

#### Anti-Patterns Estritos (Linhas Vermelhas)

- **PROIBIDO** utilizar a palavra "Tier" para descrever tipos ou modalidades de benchmark (usar estritamente `BenchmarkType 1..5`).
- **PROIBIDO** executar testes de estresse sem monitoramento simultâneo do Watchdog NVML da RTX 2060m.
- **PROIBIDO** introduzir dependências de crates de visualização gráfica local.
- **PROIBIDO** executar testes que deliberadamente ignorem os tetos de segurança térmica ($\ge 82^\circ\text{C}$) ou o teto útil dinâmico de VRAM sob WDDM (`/health.hardware.vram_usable_mb`).

#### Comando de Validação

```
cargo check -p souls_llm_local_arena
cargo test -p souls_llm_local_arena
```

### 2.8 `souls_llm_cloud_arena`

#### Missão Canônica Única

Ingerir, normalizar, persistir e analisar diariamente o custo-benefício e métricas cognitivas de modelos de linguagem (LLMs) em nuvem, cruzando provedores de inferência (Nous Research Portal, OpenRouter) com benchmarks consolidados (LMSYS Arena Elo, SWE-bench, BFCL, IFEval, GPQA, LiveBench) sob os 5 perfis cognitivos ponderados, e calcular a Fronteira de Pareto de nuvem para alimentar o `souls_model_router` e `souls_server`.

#### Grafo de Dependências

- **Dependências do Workspace:** `souls_protocol`, `souls_core`.
- **Crates Dependentes:** `souls_model_router`, `souls_server`.
- **Crates Externas Homologadas:** `reqwest` (features `json`, `rustls-tls`), `tokio`, `serde`, `serde_json`, `sqlx` (com SQLite, runtime-tokio), `chrono`, `comfy-table`, `thiserror`.

#### Estrutura Canônica de Módulos (`crates/souls_llm_cloud_arena/src/`)

- `lib.rs`: Ponto de entrada da Cloud Arena e exportação de orquestradores de sincronização.
- `domain.rs`: Tipos de domínio e DTOs (ModelSnapshot, PricingRecord, BenchmarkRecord, TaskProfile).
- `config.rs`: Leitor de credenciais (%NOUS_API_KEY%, %OPENROUTER_API_KEY%) com fallbacks graciosos.
- `error.rs`: Enumeração canônica de erros de ingestão, parsing e persistência.
- `storage/`: Migrations DDL STRICT e repositório de persistência em `souls_heuristic_vault.db`.
- `canonical/`: Resolução canônica de modelos e aliases de provedores.
- `sources/`: Clientes HTTP assíncronos (Nous Portal, OpenRouter e Benchmarks cognitivos).
- `analytics/`: Matriz de 5 perfis ponderados, normalização de métricas e Fronteira de Pareto.
- `sync.rs`: Orquestrador de sincronização diária com checagem `last_update < today`.
- `report/`: Gerador de relatórios Markdown e saídas formatadas para terminal.
- `bin/souls_cloud_arena.rs`: CLI Standalone executável para disparo e inspeção manual.

#### Superfície Pública Canônica

- `pub struct CloudArenaSync { ... }`
- `pub async fn sync_if_needed(&self) -> Result<SyncOutcome, CloudArenaError>`
- `pub async fn force_sync(&self) -> Result<SyncOutcome, CloudArenaError>`
- `pub async fn get_pareto_champions(&self) -> Result<Vec<ChampionReport>, CloudArenaError>`
- `pub fn calculate_task_scores(bench: &BenchmarkData, price: &PricingData) -> ProfileEvaluation`

#### Anti-Patterns Estritos (Linhas Vermelhas)

- **PROIBIDO** qualquer uso de código `unsafe` (`#![forbid(unsafe_code)]`).
- **PROIBIDO** bloquear a thread assíncrona do Tokio com chamadas HTTP síncronas.
- **PROIBIDO** falhar ou derrubar o daemon se houver timeout ou falta de conectividade externa (resiliência com cache local obrigatória).
- **PROIBIDO** poluir diretórios fora do Dev Drive ReFS (`Z:\souls_engine\.souls_data\`).

#### Comando de Validação

```
cargo check -p souls_llm_cloud_arena
cargo test -p souls_llm_cloud_arena
```

### 2.9 `souls_anthropophagy`

#### Missão Canônica Única

Executar a esteira industrial e estática de engenharia reversa de repositórios GitHub (`v0.9.5` / `ADR-036`): Radar GitHub via ETag (`$0.00`), parser recursivo descendente de licenças SPDX (`Permissive`, `CopyleftViral`, `Restrictive`), shallow clone isolado sob `WindowsJobGuard`, extração dos **11** recortes canônicos (`CANONICAL_BLOB_TYPES`) + avaliador de densidade `0–100` + **4** analisadores SAST locais (`opengrep`, `biome`, `ruff`, `oxlint`), destilação em essências, debate dialético de 3 Lentes, sintetizador estruturado SGR (5 blocos com anti-homogenização e embargo) e persistência no banco isolado `souls_anthropophagy.db` (`10` tabelas `STRICT` + FTS5 + `3` views).

#### Grafo de Dependências

- **Dependências do Workspace:** `souls_protocol`, `souls_core`, `souls_ast` (**nunca** importa `souls_memory`; a promoção ao Hipocampo L2 ocorre em `souls_memory::anthropophagy_bridge` orquestrada por `souls_server`).
- **Crates Dependentes:** `souls_server`.
- **Crates Externas Homologadas:** `tokio`, `serde`, `serde_json`, `sqlx`, `thiserror`, `tracing`, `async-trait`, `chrono`, `sha2`, `reqwest`, `regex`.

#### Estrutura Canônica de Módulos (`crates/souls_anthropophagy/src/`)

- `lib.rs` & `error.rs`: Interface executiva, reexportação de `CANONICAL_BLOB_TYPES` e erros tipados de domínio.
- `radar.rs`: Coleta HTTP GitHub via ETag (`304 Not Modified`), normalização de URL/slug e parser recursivo descendente SPDX (`classify_spdx_license`).
- `harvester/`: Isolamento `WindowsJobGuard` + detecção de stack/`SkillLibrary` + construção dos 11 blobs + scanners SAST (`opengrep`, `biome`, `ruff`, `oxlint`).
- `blob_quality.rs`: Avaliador determinístico `0–100` em Rust puro dos 11 recortes estáticos.
- `distiller.rs`, `swarm.rs`, `synthesizer.rs`, `sgr.rs`, `prompts.rs`, `canon.rs`: Desidratação em essências, pacotes A/B/C, 3 Lentes, Sintetizador SGR 5 blocos e firewall Bloco 5 fail-closed (`CopyleftViral`, `Restrictive` e `Unknown` per `ADR-037`).
- `runner.rs`, `config.rs`, `store/`: Orquestração por estágios, pré-voo e teto FinOps, persistência em `souls_anthropophagy.db` e máquina de estados HITL (Portões 1 e 2).

#### Anti-Patterns Estritos (Linhas Vermelhas)

- **PROIBIDO** importar `souls_memory` (respeitar DAG unidirecional e isolamento de bancos).
- **PROIBIDO** extrair órgãos de código para `CopyleftViral`, `Restrictive` ou `Unknown` no Bloco 5 ou ponte L2 (`ADR-037`).
- **PROIBIDO** clonar repositórios diretamente para fora de `Z:\souls_engine\.souls_data\` ou executar código do repositório analisado.

#### Comando de Validação

```
cargo check -p souls_anthropophagy
cargo test -p souls_anthropophagy
```

### 2.10 `souls_llm_inventory`

#### Missão Canônica Única

Gerenciar o inventário de modelos de IA locais, profiling de compatibilidade de hardware bare-metal (RAM via NT `GlobalMemoryStatusEx` e VRAM via NVML), aquisição resiliente de modelos em GGUF e bundles VLM (`mmproj-F16.gguf`) via downloads HTTP Range resumíveis com hash SHA-256 e integração com o Hugging Face Hub.

#### Grafo de Dependências

- **Dependências do Workspace:** `souls_protocol`, `souls_inference_runtime`.
- **Crates Dependentes:** `souls_server`.
- **Crates Externas Homologadas:** `tokio`, `reqwest`, `sha2`, `serde`, `serde_json`, `windows-sys` (`0.61`, feature `Win32_System_SystemInformation`), `thiserror`, `tracing`.

#### Estrutura Canônica de Módulos (`crates/souls_llm_inventory/src/`)

- `lib.rs`: Exposição canônica dos serviços de inventário e profilagem.
- `hardware_profiler.rs`: Avaliação de compatibilidade (`FitCategory`: `FitGuaranteed`, `TightFit`, `ExceedsResources`) contra o teto útil dinâmico de VRAM sob WDDM (`vram_usable_mb`) e RAM host.
- `downloader.rs`: Fila FIFO de download assíncrono com Range requests, gravação em `.part` e validação SHA-256.
- `hf_client.rs`: Cliente Hugging Face Hub para busca e inspeção de metadados de repositórios GGUF.
- `matrix.rs`: Catálogo curado SweetSpot e Heavyweight.

#### Comando de Validação

```
cargo check -p souls_llm_inventory
cargo test -p souls_llm_inventory
```

### 2.11 `souls_server`

#### Missão Canônica Única

Atuar como o daemon executável bare-metal **100% headless** (`souls_server.exe`), unificando o servidor HTTP Axum em `127.0.0.1:9123`, o catálogo MCP via HTTP/SSE, os endpoints REST para o Thin Adapter de memória e Web Dashboard, e a orquestração do Graceful Shutdown de 5 fases no Windows NT.

#### Grafo de Dependências

- **Dependências do Workspace:** Todas as 10 crates anteriores (`souls_protocol`, `souls_core`, `souls_ast`, `souls_memory`, `souls_inference_runtime`, `souls_llm_local_arena`, `souls_llm_cloud_arena`, `souls_llm_inventory`, `souls_model_router`, `souls_anthropophagy`).
- **Crates Dependentes:** Nenhuma (é a raiz executável do binário).
- **Crates Externas Homologadas:** `axum`, `tower-http`, `tokio`, `tracing`, `windows-sys` (`0.61`), `serde_json`.

#### Estrutura Canônica de Módulos (`crates/souls_server/src/`)

- `main.rs`: Ponto de entrada Win32, inicialização do Tokio Runtime bare-metal e orquestração de shutdown.
- `branding.rs` & `llm_wiki_bridge.rs`: Ativos visuais oficiais embutidos via `include_bytes!` (MCP `serverInfo.icons` base64, `/favicon.ico`, `/dashboard/icon/:color`) e vínculo seguro da LLM Wiki com a skill oficial `llm-wiki` do Hermes (`WIKI_PATH`).
- `mcp/`: Catálogo de **104** ferramentas (`8` Boot Level 0 + `96` progressivas), `registry.rs`, `dispatcher.rs`, `switchboard.rs` (**19** skills), `tools_multimodal.rs` (`ui_*` / `voice_*`), `tools_harness.rs` (`harness_*`) e `tools_anthropophagy.rs` (`anthropophagy_*`).
- `routes/`: Submódulos de rotas Axum (`dashboard.rs`, `inventory.rs`, `models.rs`, `telemetry.rs`, `chat.rs`, `vision.rs`, `audio.rs` com gateway OpenAI `/v1/audio/*` e Alfândega de Voz multi-perfil, `harness.rs` `/api/v1/harness/*`, `anthropophagy.rs` `/api/v1/anthropophagy/*`, além de `google/*` e `inbox/*`).
- `anthropophagy_hub.rs`: Orquestrador de execuções em lote, stream SSE, matriz de 7 slots, pré-voo FinOps e exportação Dossiê 360° (`souls_anthropophagy.db` <-> `souls_memory::anthropophagy_bridge`).
- `templates/`: Motor de montagem zero-copy do Dashboard SPA via macro Rust `concat!(include_str!(...))` (ADR-012 / ADR-013):
  - `mod.rs`: Ponto de costura estática em tempo de compilação (zero I/O em runtime).
  - `styles.css`: Design System OKLCH desacoplado do DOM (zero `style="..."` inline).
  - `components/`: Componentes reutilizáveis (`topbar.html`, `navigation.html`, `modals.html`, `icons.svg`).
  - `tabs/`: Visões de nível superior (`overview.html`, `subagents.html`, `evolutive_harness.html`, `anthropophagy.html`, `local_models.html`, `cloud_arena.html`, `multimodal_hub.html`, etc.).
  - `settings/`: Submódulos atômicos de governança e configuração (`subtab_brain.html` a `subtab_raw.html`).
  - `scripts/`: Inteligência e reatividade client-side (`dashboard.js`, `multimodal_hub.js`, `evolutive_harness.js`, `anthropophagy.js`, etc.).
- `profiles.rs`: Gestão de perfis dinâmicos de subagentes e tríades cognitivas.
- `shutdown.rs`: Protocolo ordenado de encerramento em 5 fases (Axum -> MPSC -> SQLite WAL -> LanceDB mmap -> CUDA reset).
- `state.rs`: `AppState` compartilhado com contenção de concorrência RAII.

#### Superfície Pública Canônica

- `fn main() -> Result<(), Box<dyn std::error::Error>>`
- `pub async fn start_axum_server(config: ServerConfig) -> Result<(), ServerError>`
- `pub async fn handle_graceful_shutdown(state: AppState) -> Result<(), ServerError>`

#### Anti-Patterns Estritos (Linhas Vermelhas)

- **PROIBIDO** introduzir qualquer elemento gráfico local (Zero UI, Zero Systray, sem Winit, sem Tauri, sem Svelte embutido).
- **PROIBIDO** escutar em interfaces públicas (vincular estritamente em `127.0.0.1:9123`).
- **PROIBIDO** atuar como proxy interceptador de LLMs na porta `:3001` para o chat mestre do Hermes.
- **PROIBIDO** finalizar o processo sem drenar o canal MPSC e executar o checkpoint do SQLite WAL.

#### Comando de Validação

```
cargo check -p souls_server
cargo test -p souls_server -- --test-threads=1
```

## 3. MATRIZ DE ISOLAMENTO E NÃO-INVASÃO DE ESCOPO

Para impedir o _Context Rot_ e evitar que agentes misturem responsabilidades de baixo nível, a matriz abaixo define com precisão cirúrgica quais crates têm permissão para manipular determinados subsistemas físicos ou lógicos:

| **Subsistema / Recurso Técnico**          | **Crates AUTORIZADAS**                                         | **Crates ESTRITAMENTE PROIBIDAS**                            |
| ----------------------------------------- | -------------------------------------------------------------- | ------------------------------------------------------------ |
| **I/O Físico no Disco (Dev Drive)**       | `souls_core`, `souls_memory`, `souls_anthropophagy`, `souls_server` | `souls_protocol`, `souls_ast`, `souls_model_router`     |
| **Aceleração CUDA & FFI do llama.cpp**    | `souls_inference_runtime`                                      | Todas as outras 10 crates                                    |
| **Acesso FFI à NVML (NVIDIA Driver)**     | `souls_inference_runtime`                                      | Todas as outras 10 crates                                    |
| **Conexões SQLite & Consultas SQL**       | `souls_memory`, `souls_anthropophagy`, `souls_llm_local_arena`, `souls_llm_cloud_arena` | `souls_protocol`, `souls_ast`              |
| **Manipulação de Arquivos Arrow/LanceDB** | `souls_memory`                                                 | Todas as outras 10 crates                                    |
| **Parsing Tree-sitter & Myers Diff**      | `souls_ast`                                                    | Todas as outras 10 crates                                    |
| **Servidor HTTP & Rotas de Rede**         | `souls_server`                                                 | Todas as outras 10 crates                                    |
| **Modelagem Thompson Sampling / Pareto**  | `souls_model_router`, `souls_llm_cloud_arena`                  | `souls_protocol`, `souls_ast`, `souls_core`                  |
| **Clientes HTTP Externos (APIs / GitHub)**| `souls_llm_cloud_arena`, `souls_anthropophagy`, `souls_llm_inventory`, `souls_server` | `souls_protocol`, `souls_ast`    |
| **Tipagem e Serialização Pura**           | `souls_protocol` (canônica), Todas                             | _(Todas consomem `souls_protocol`)_                          |

## 4. PROTOCOLO DE EXPANSÃO E HIGIENE DO WORKSPACE

1. **Adição de Novos Tipos:** Se um tipo precisar ser compartilhado entre duas ou mais crates, ele **pertence compulsoriamente a `souls_protocol`**. Nunca crie structs duplicadas em crates diferentes.
2. **Uso de Dependências Externas no `Cargo.toml`:** A adição de qualquer nova dependência externa nos arquivos `Cargo.toml` deve:
    - Ser declarada preferencialmente no `[workspace.dependencies]` do arquivo raiz.
    - Não violar a compatibilidade com a compilação MSVC pura (`windows-sys`).
    - Ser compatível com as flags de arquitetura do processador (`AVX2`).
3. **Isolamento de Testes Unitários:** Cada crate deve manter seus testes em sua própria pasta `tests/` ou dentro de módulos `#[cfg(test)]` nos arquivos de código, garantindo que `cargo test -p <crate>` execute em menos de 10 segundos para manter o ciclo de feedback do desenvolvedor ultraveloz.