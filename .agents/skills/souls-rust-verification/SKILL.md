---
name: souls-rust-verification
description: >-
  Executa verificação rigorosa, testes de propriedade, modelagem de estados, orçamento de
  alocação e auditoria fail-closed em código Rust e pipelines de CI nas 11 crates do Souls Engine.
  Usar ao criar ou revisar testes, validar segurança de I/O/Wasm/ZIP/SQLite/MCP ou rodar gates de CI.
  Não usar para edição de documentação pura, consultas Obsidian/Google ou mudanças triviais de UI sem Rust.
metadata:
  version: "1.0.0"
  author: "Souls Engine Architecture"
  namespace: "ops"
---

# Souls Rust Verification — Verificação, Concorrência & Checklist Fail-Closed

Skill dedicada à verificação técnica das **11 crates** do Souls Engine em qualquer host (Windows 11, Linux ou macOS — sem assumir letra de drive, sistema de arquivos ou GPU fixa).

> **Portabilidade:** links relativos como `../souls-code-surgeon/references/...` pressupõem o diretório `.agents/skills/` completo do monorepo (versionado via Git).

## Regra "Sem Upfront Dump" & Alinhamento

- Inspecione módulos-alvo com `outline` / `symbol` / busca direcionada antes de ler arquivos inteiros.
- Consulte [`crate-index.md`](../souls-code-surgeon/references/crate-index.md) e [`rust-patterns.md`](../souls-code-surgeon/references/rust-patterns.md) antes de criar novos helpers ou testes.
- Confirme sempre a assinatura real no `.rs` antes de citar APIs de contagem de tokens, chunking, hardware ou roteamento.

## Os 7 Pilares de Verificação

1. **Traits estáticos de capacidades (protocolo vs I/O):** separe `souls_protocol` (puro/zero-I/O) e lógica de negócio de I/O via generics estáticos (`<F: FsPort, C: ClockPort>`), injetando `MemFs` e relógio fixo em `#[cfg(test)]`.
2. **Model checking com `stateright` em `cargo test`:** modele invariantes de exclusão mútua de VRAM (`vram_usable_mb` obtido em runtime) e a máquina de estados do `ParetoBandit` / `CooldownManager` (sem chaveamento intradiálogo).
3. **Property-based testing com `proptest`:** teste parsers (`souls_ast`, `html_cleaner`, `pii_redactor`), tipos LEAN (`souls_protocol::lean`), chunking (`souls_core::research::chunker::chunk_document`) e contagem de tokens (`souls_core::context_lean::count_tokens`).
4. **Orçamento de alocação com `dhat` (`dhat-heap`):** restrito **exclusivamente** a testes/feature isolada de CI — **nunca** compilado no binário de release/produção.
5. **Mutação e sabotagem (`cargo-mutants` + teste de sabotagem):** quebre deliberadamente 1 guarda *fail-closed* e prove que o teste fica vermelho. Integra com [`calibrar-o-verificador-antes-de-confiar-nele`](../calibrar-o-verificador-antes-de-confiar-nele/SKILL.md).
6. **Execução e cobertura (`cargo-nextest` + `cargo-llvm-cov`):** isolamento de processo por teste, série (`--test-threads=1`) para `souls_server` / env vars globais e relatório de cobertura. Inclui fallback imediato com `cargo test`.
7. **Checklist *fail-closed*:** sidecars SQLite (`.db-wal`, `.db-shm`, `.db-journal`), tetos anti-zip-bomb calibrados para runtimes reais em `souls_llm_inventory`, limites Wasmtime em `souls_ast` e proteção HashDoS/body/header em `souls_server`.

## Loop Fixo de Validação (Fail-Fast)

Use o runner portável (resolve a raiz do repo dinamicamente, ASCII puro, LF):

```powershell
pwsh -File .agents/skills/souls-rust-verification/scripts/verify_crate.ps1 -Crate <crate_name>
pwsh -File .agents/skills/souls-rust-verification/scripts/verify_crate.ps1 -Help
```

Ou manualmente:
1. `CARGO_INCREMENTAL=0 cargo check -p <crate>` (fail-fast: **corrija apenas o 1º erro raiz** antes de seguir).
2. `CARGO_INCREMENTAL=0 cargo test -p <crate>` (use `-- --test-threads=1` para `souls_server` ou mutação de env vars).
3. `CARGO_INCREMENTAL=0 cargo clippy -p <crate> --all-targets -- -D warnings`.

## Referências (1 nível)

- **[verification-matrix.md](references/verification-matrix.md)** — receitas de traits estáticos, `stateright`, `proptest`, `dhat`, `cargo-mutants`, `nextest`/`llvm-cov`, status de ferramentas no host e crates opt-in (`criterion`, `mockall`, `assert_fs`, `static_assertions`, `kani`).
- **[fail-closed-checklist.md](references/fail-closed-checklist.md)** — checklist *fail-closed* ancorado nos arquivos reais do repositório (sidecars SQLite `.db-wal`/`.db-shm`/`.db-journal`, ZIP, Wasmtime, HashDoS MCP).
- **[verify_crate.ps1](scripts/verify_crate.ps1)** — runner portável de validação por crate com `-Help` e fail-fast.
