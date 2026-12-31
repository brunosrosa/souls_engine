# Padrões Rust Canônicos & Loop de Validação — Souls Engine

> Referência compartilhada entre skills Rust do repositório.
> *Nota de portabilidade:* links `../souls-code-surgeon/references/...` dependem do monorepo `.agents/skills/` completo (portável via Git).

## 1. Tabela Binária: Escreva Assim / Não Escreva Assim

| Tema | Escreva assim | Não escreva assim |
| --- | --- | --- |
| **Erros no core e libs** | `thiserror = "2"` com enum tipado por crate (`src/error.rs`, ex.: `CoreError`, `AstError`, `InventoryError`). | `anyhow::Error`, `Box<dyn Error>`, ou `.unwrap()`/`.expect()` em caminhos de produção. |
| **Parse leve / proc-macros** | `venial` ou `unsynn` quando realmente precisar de parse sintático leve ou proc-macro pontual. | `syn` pesado em runtime ou sem justificativa explícita de compile-time. |
| **Acesso Git** | `gix = "0.91"` (puro Rust, já usado em `souls_ast::heatmap`). | `git2` (FFI para `libgit2`/OpenSSL no Windows). |
| **Caminhos & diretórios (portabilidade)** | `souls_core::paths` (`SOULS_DATA_DIR` → `.souls_data` em dev → dir padrão do SO, ex.: `%LOCALAPPDATA%\SoulsEngine\data` no Windows, `XDG_DATA_HOME` no Linux, `Library/Application Support` no macOS). Esse é o comportamento legítimo de produção para usuários comuns. | Letras de drive hardcoded (`Z:\...`), suposição de ReFS, URLs/portas fixas ou paths absolutos da máquina de dev, `%APPDATA%` ou `%TEMP%` arbitrários em código de produção. |
| **Hardware & capacidades** | Descoberta em runtime: ler `vram_usable_mb` em `/health.hardware.vram_usable_mb` e consultar `souls_inference_runtime::nvml` / `dxgi_probe` e features de CPU dinamicamente. | Hardcodar modelo de GPU, valores fixos em MB de VRAM ou depender de regras de hardware/UI defasadas. |
| **`unsafe` / FFI** | `#![forbid(unsafe_code)]` (8 crates: `protocol`, `ast`, `model_router`, `llm_local_arena`, `llm_cloud_arena`, `llm_inventory`, `anthropophagy`, `server`). Nas 3 exceções auditadas (`souls_core`, `souls_inference_runtime`, `souls_memory`), adicionar `// SAFETY: <invariante>` na linha imediatamente acima de todo bloco/fn `unsafe`. | `unsafe { ... }` sem `// SAFETY:` imediato ou fora das 3 crates de exceção auditada. |
| **Subprocessos no Windows** | `stdin(Stdio::null())`, drenar `stdout` em `std::thread::spawn` (evita deadlock de pipe de 4 KB), polling com `try_wait()` sob timeout, e `let _ = child.kill(); let _ = child.wait();` ao vencer. | `.output()` bloqueante sem timeout ou `kill()` sem `wait()`. |
| **Tokens & chunking** | Confirmar API real antes de usar: `souls_core::context_lean::count_tokens` (`FastCl100kPretokenizer` + fallback `tiktoken` `cl100k_base`) e `souls_core::research::chunker::chunk_document`. | Reinventar contador aproximado sem verificar se a crate já expõe a API ou citar nomes de funções sem conferir no `.rs`. |
| **Saída para subagentes** | JSON compacto, determinístico e sem ruído ANSI/banner (ex.: campos explícitos, erros tipados). | Logs verbosos coloridos ou prose livre quando um subagente/script consome a saída. |
| **Leitura de código** | `outline` → `symbol` / busca direcionada → leitura de faixa curta (`StartLine`/`EndLine`) → `edit`. | *Upfront dump* (ler arquivos inteiros para descobrir assinaturas/tipos). |

## 2. Loop Fixo de Validação ("Corrigir o 1º Erro do Compilador Primeiro")

Execute sempre em sequência, na crate alterada (**Single Crate Rule**):

1. **Checagem rápida (fail-fast):**
   ```powershell
   $env:CARGO_INCREMENTAL = "0"
   cargo check -p <crate_name>
   ```
2. **Se falhar:** leia e corrija **somente o 1º erro raiz** emitido pelo `rustc` (erros subsequentes frequentemente são cascata do primeiro). Volte ao passo 1 até zerar erros.
3. **Testes da crate:**
   ```powershell
   cargo test -p <crate_name>
   ```
   Para `souls_server` (ou qualquer crate com testes que mutam env vars globais), execute obrigatoriamente em série:
   ```powershell
   cargo test -p souls_server -- --test-threads=1
   ```
4. **Lint sem warnings novos:**
   ```powershell
   cargo clippy -p <crate_name> --all-targets -- -D warnings
   ```
5. **Se o script estiver disponível:** prefira o runner portável `../souls-rust-verification/scripts/verify_crate.ps1 -Crate <crate_name>` (resolve a raiz do repo dinamicamente e aplica fail-fast no `cargo check`).

## 3. Regra Anti-Defasagem

- Se um comentário, doc antigo ou skill entrar em conflito com `Cargo.toml`, `souls_protocol` ou `/health` vivo, **o código e a medição em runtime prevalecem**. Atualize a doc/skill (sem reescrever arquivos `c1` pinados sem aprovação humana).
- Nunca dependa de premissas de hardware específico, UI legada ou ambiente de desenvolvimento local para decidir comportamento de produção.
