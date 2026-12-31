---
name: souls-safe-sandbox
description: >-
  Rege execução segura de comandos de terminal e higiene de subprocessos Rust no Windows/OS
  (sem stdin bloqueante, dreno de stdout em thread, timeout e kill+wait).
  Usar ao rodar builds/testes ou auditar std::process::Command em código Rust.
  Não usar para edição pura de docs, consultas Obsidian/Google ou chamadas HTTP/MCP simples.
metadata:
  version: "1.1.0"
  author: "Souls Engine Architecture"
  namespace: "sys"
---

# Souls Safe Sandbox — Playbook de Execução Segura

Este playbook rege a execução de comandos de sistema operacional e ferramentas de linha de comando no Windows 11.

## 🛡️ GUARDRAILS DE EXECUÇÃO
1. **Zero Comandos Bloqueantes Interativos:** Comandos que aguardam entrada de usuário (`stdin`) interativa sem timeout são proibidos.
2. **Higienização de Escape ANSI:** O descritor de saída do comando é sanitizado contra sequências de escape ANSI que corrompem o parsing de texto.
3. **Isolamento de Diretório Portável:** Todo comando deve especificar `cwd` na raiz dinâmica do repositório (localizada subindo ancestrais até `Cargo.toml` com `[workspace]`), sem hardcodar letras de drive (`Z:\`) ou alterar o ambiente global com `cd`. Em código Rust de produção, resolva diretórios exclusivamente via `souls_core::paths` (nunca `%APPDATA%`, `%TEMP%` ou paths fixos).

---

## 🛠️ FLUXO OPERACIONAL

### 1. Execução Controlada com `execute`
Para rodar comandos atômicos de compilação ou ferramentas CLI:
```json
execute({
  "command": "cargo test -p souls_server -- --nocapture",
  "cwd": "Z:/souls_engine",
  "timeout_secs": 60
})
```

### 2. Uso de Shell com Poda de Logs
Se o comando produzir grandes volumes de log:
* Use `shell(command="...", max_output_lines=200)` para prevenir estouro de contexto do agente.

### 3. Higiene Bare-Metal de Subprocessos Rust no Windows
Ao implementar ou auditar chamadas de subprocessos em Rust (`std::process::Command`) sob Windows 11:
1. **Nunca use `.output()` sem teto temporal:** Se o processo filho travar (ex.: `llama-completion.exe` sob WDDM), o handle permanece preso indefinidamente e gera processos zumbis órfãos.
2. **Padrão Canônico Anti-Deadlock:**
   * Configure `.stdin(Stdio::null())`, `.stdout(Stdio::piped())`, `.stderr(Stdio::null())` (ou drenado).
   * Drene `stdout` em uma `std::thread::spawn` dedicada enquanto o loop principal faz polling em `child.try_wait()` (evita *deadlock* no buffer de 4 KB de pipe do Windows).
   * No vencimento do timeout (ex.: `SOULS_LLAMA_TIMEOUT_SECS`), execute compulsoriamente `let _ = child.kill(); let _ = child.wait();` antes de retornar erro.
3. **Testes Determinísticos com Env Vars:** Crates cujos testes alteram variáveis globais do processo (`SOULS_HERMES_CONFIG_PATH`, `SOULS_GOOGLE_DATA_DIR`) devem ser validadas com `cargo test -p <crate> -- --test-threads=1`.

## Sem Upfront Dump & Referências
- Ao auditar subprocessos em `.rs`, use busca direcionada (`Command::new`) + `symbol` antes de ler o arquivo inteiro.
- Loop fixo de validação ("1º erro primeiro") e padrões binários: [`rust-patterns.md`](../souls-code-surgeon/references/rust-patterns.md) | Índice das 11 crates: [`crate-index.md`](../souls-code-surgeon/references/crate-index.md) | Runner portável: [`souls-rust-verification`](../souls-rust-verification/SKILL.md) (links pressupõem `.agents/skills/` completo no monorepo).
