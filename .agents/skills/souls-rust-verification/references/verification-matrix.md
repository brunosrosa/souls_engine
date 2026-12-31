# Matriz de Verificação Rust & CI — Souls Engine

> Referência técnica de 1 nível para [`souls-rust-verification`](../SKILL.md).
> **Estado atual do host:** `rustc`, `cargo`, `sccache`, `clippy`, `fmt` e `doc` estão presentes; `cargo-nextest`, `cargo-llvm-cov`, `cargo-mutants`, `cargo-deny`, `cargo-audit` e as crates `stateright`, `proptest`, `dhat` ainda **não** estão no `Cargo.toml` / host (adoção gradual).

## 1. Traits Estáticos de Capacidades (Protocolo vs I/O)

Separe regras puras e contratos (`souls_protocol`, sem I/O) de efeitos de disco, rede e relógio usando **dispatch estático** (generics, sem `dyn` no hot path):

```rust
pub trait FsPort {
    fn read_to_string(&self, path: &std::path::Path) -> std::io::Result<String>;
    fn exists(&self, path: &std::path::Path) -> bool;
}

pub trait ClockPort {
    fn now_epoch_secs(&self) -> i64;
}

// Em produção: RealFs / SystemClock.
// Em #[cfg(test)]: MemFs (BTreeMap<PathBuf, Vec<u8>>) / FixedClock (i64 determinístico).
```

O workspace já adota esse estilo em funções puras como `souls_core::paths::resolve_data_dir_with(env_data_dir, dev_repo_root, platform_local_dir)`. Prefira ampliar esse padrão antes de introduzir mocks dinâmicos.

## 2. Model Checking com `stateright` (dentro de `cargo test`)

Use `stateright` em `#[cfg(test)]` / testes de integração para explorar exaustivamente intercalações de estado sem depender de GPU real ou `sleep`:

- **Exclusão mútua VRAM (`souls_inference_runtime`):**
  - Estado: `{ loaded_tier1_mb, loaded_tier2_mb, vram_usable_mb, in_flight_ops }`.
  - Invariante (`always`): Tier 1 e Tier 2 nunca coexistem acima de `vram_usable_mb`; `vram_usable_mb` é sempre parâmetro simbólico/em runtime (nunca valor fixo de uma GPU específica).
  - Propriedade: toda transição de troca descarrega antes de alocar, ou desvia explicitamente para fallback/spillover.
- **Máquina de estados do `ParetoBandit` & `CooldownManager` (`souls_model_router`):**
  - Modelo fixo no diálogo mestre: invariante de que nenhuma ação de bandit altera o modelo intradiálogo (`delegate_task` / `auxiliary.*` apenas).
  - Transições do circuit breaker (`souls_model_router::circuit_breaker::CircuitBreakerState`): verificar monotonicidade de cooldown, expiração com relógio simbólico e rejeição de recompensas `NaN`/infinitas.

## 3. Property-Based Testing com `proptest`

Alvos prioritários (zero panic, UTF-8 válido, invariantes algébricas):

- **Parsers & redatores:** `souls_ast::treesitter`, `souls_core::research::html_cleaner`, `souls_core::pii_redactor` (inputs arbitrários Unicode, bytes de controle, tags truncadas).
- **LEAN & chunking:** `souls_protocol::lean`, `souls_core::context_lean::{compress_lean_code, dedup_text, rehydrate_text}`, `souls_core::research::chunker::chunk_document` (preservação de conteúdo, `overlap < chunk_size`, não-vazio quando input não-vazio).
- **Contagem de tokens:** `souls_core::context_lean::count_tokens` (usa `FastCl100kPretokenizer` com fallback `tiktoken` `cl100k_base`) — conferir monotonicidade e coerência entre o pretokenizer rápido e o fallback em strings ASCII/Unicode variadas.

## 4. Orçamento de Alocação com `dhat` (`dhat-heap` — WSL2 / CI Linux)

> **REGRAS INVIOLÁVEIS:**
> 1. `dhat` e a feature `dhat-heap` são **estritamente restritos a testes e feature isolada de CI**. **Nunca** habilite `dhat-heap` no perfil padrão nem em binários de release/produção (`souls_server.exe`, `souls_engine.exe`).
> 2. **Limitação Windows MSVC:** `dhat` não é suportado nativamente em `x86_64-pc-windows-msvc` (depende de hooks/toolchain orientados a ELF/Mach-O Unix). Rode perfis `dhat-heap` em **WSL2 (`x86_64-unknown-linux-gnu`)** ou em runner **CI Linux**.

- Uso típico em `Cargo.toml` da crate testada:
  ```toml
  [features]
  dhat-heap = ["dep:dhat"]

  [dependencies]
  dhat = { version = "0.3", optional = true }
  ```
- Crie um binário ou teste de integração dedicado com `#[cfg(feature = "dhat-heap")]` e `dhat::assert_stats!` fixando teto de alocações/bytes para hot paths (`context_lean`, `rrf`, `treesitter`).
- Execute apenas em job isolado: `cargo test -p <crate> --features dhat-heap --test alloc_budget`.

## 5. `cargo-mutants` & Teste de Sabotagem

- Rode **de forma cirúrgica por arquivo** (`cargo mutants -p <crate> -f <arquivo_critico>`), nunca no workspace inteiro localmente.
- **Ressalvas Windows 11 MSVC:** alto I/O de recompilação, risco de locks em `.pdb`/`.rlib` e falhas de `MAX_PATH` se *Long Paths* não estiverem habilitados no Windows. Exclua `target/` e `CARGO_HOME` do Windows Defender se usar localmente.
- **Teste de sabotagem manual (obrigatório em guardas *fail-closed*):** altere temporariamente 1 guarda (ex.: inverter verificação de limite ZIP, `enclosed_name()`, ou `table_growing`), confirme que o teste **falha** (RED), e reverta a sabotagem voltando a GREEN.
- Conecte sempre com a calibração de FP/FN em [`calibrar-o-verificador-antes-de-confiar-nele`](../../calibrar-o-verificador-antes-de-confiar-nele/SKILL.md).

## 6. `cargo-nextest` & `cargo-llvm-cov`

- **Fallback imediato (já instalado):** `CARGO_INCREMENTAL=0 cargo test -p <crate>` (use `-- --test-threads=1` para `souls_server` ou env vars globais).
- **Adoção recomendada no CI (instalação opt-in pelo operador):**
  ```powershell
  cargo install cargo-nextest --locked
  cargo install cargo-llvm-cov --locked
  cargo install cargo-mutants --locked
  ```
- **Ressalvas reais no Windows 11 MSVC:**
  - `cargo-nextest`: spawns por teste são mais lentos que `fork` no Linux (especialmente sem exclusão de `target/` e `CARGO_HOME` no Windows Defender); além disso, **pula doctests** — rode `cargo test --doc` separadamente.
  - `cargo-llvm-cov`: cobertura de linha/região é estável no MSVC; **evite `--branch`** (instabilidade conhecida) e normalize separadores `\` vs `/` ao exportar `lcov`/JSON para parsers externos.
- Execução quando instalados:
  - `cargo nextest run -p <crate>` (para `souls_server`, configure `test-threads = 1` no perfil ou `--test-threads 1`).
  - `cargo llvm-cov -p <crate> --summary-only` (relatório de cobertura sem poluir `target/` de release).

## 7. Ferramentas Adicionais (Adoção Gradual / Opt-In)

| Crate / Ferramenta | Finalidade | Status |
| --- | --- | --- |
| `criterion` | Microbenchmarks estatísticos de regressão (`context_lean`, `rrf`, `myers`) | Opt-in / gradual |
| `mockall` | Mocks de traits quando generics estáticos não bastarem em testes de integração | Opt-in / gradual |
| `assert_fs` | Fixtures temporárias determinísticas e asserções de diretório em testes de I/O | Opt-in / gradual |
| `static_assertions` | Asserções em compile-time (`Send`, `Sync`, tamanhos de structs, invariantes de layout) | Opt-in / gradual |
| `kani` | Prova formal bounded model checking em algoritmos puros críticos (ex.: parsers/bounds) | Opcional / CI Linux |
