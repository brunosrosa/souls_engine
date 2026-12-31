---
name: souls-code-surgeon
description: >-
  Inspeciona, edita e refatora código Rust nas 11 crates do Souls Engine aplicando
  outline/symbol/grep antes de leitura integral, padrões canônicos (thiserror v2, gix,
  souls_core::paths, #![forbid(unsafe_code)]) e loop fixo de compilação.
  Usar ao ler ou modificar arquivos .rs/.toml do workspace.
  Não usar para documentação pura, consultas Obsidian/Google ou planejamento sem código.
metadata:
  version: "1.1.0"
  author: "Souls Engine Architecture"
  namespace: "code"
---

# Souls Code Surgeon — Playbook de Cirurgia Sintática

Este playbook rege a inspeção e modificação de código-fonte nas **11 crates** do workspace do Souls Engine (portável em Windows 11, Linux e macOS).

> **Portabilidade:** os links `references/...` e `../souls-rust-verification/...` pressupõem o diretório `.agents/skills/` completo do monorepo (versionado via Git).

## 🚨 REGRA "SEM UPFRONT DUMP" (FINOPS)
É **estritamente proibido** ler arquivos de código inteiros para descobrir assinaturas, tipos, métodos ou arquitetura. Use sempre `outline`, `symbol` ou busca direcionada (`grep`/regex) antes de abrir qualquer faixa específica de linhas.

---

## 🛠️ FLUXO OPERACIONAL EM 3 ETAPAS

```
1. outline(path) ────────► 2. symbol(path, symbol_query) ────────► 3. edit ou delta_diff
   (Visão Esquelética)        (Localização Cirúrgica de Linhas)       (Patch Atômico)
```

### Etapa 1: Inspeção Esquelética com `outline`
Ao investigar um módulo ou arquivo desconhecido:
* Chame `outline(path="caminho/do/arquivo.rs", include_private=false)`.
* **Resultado:** O parser Tree-sitter desidrata os corpos das funções e métodos, preservando 100% das assinaturas públicas, structs, enums, traits e docstrings com marcadores métricos (ex.: `/* ... omitted [32 lines] ... */`).
* **Economia:** 70% a 85% de redução de tokens em relação à leitura crua.

### Etapa 2: Localização de Coordenadas com `symbol`, `callers` e `callees`
Quando souber qual função, método ou struct precisa ser modificado:
* Use `symbol(path="...", symbol_query="nome_do_simbolo")` para extrair as coordenadas precisas (`file:line:col`) e o corpo exato daquele símbolo.
* Para analisar dependências de chamada antes de refatorar:
  * `callers(path="...", symbol_name="...")`: mapeia quem invoca esse símbolo no workspace.
  * `callees(path="...", symbol_name="...")`: mapeia quais métodos o símbolo consome internamente.

### Etapa 3: Patch Cirúrgico com `edit` ou `delta_diff`
* **Para edições pontuais (Search/Replace):**
  * Invoque `edit(path="...", old_content="...", new_content="...")`.
  * Garanta que `old_content` seja um trecho de código único e exato.
* **Para blocos estruturais ou verificação de diffs:**
  * Invoque `delta_diff(path="...", original_content="...", modified_content="...")` para calcular o Myers Diff estrutural antes de aplicar alterações destrutivas.

---

## 🔒 GUARDRAILS, PADRÕES BINÁRIOS & LOOP DE VALIDAÇÃO

| Tema | Escreva assim | Não escreva assim |
| --- | --- | --- |
| Erros | `thiserror = "2"` tipado por crate (`src/error.rs`) | `anyhow` / `.unwrap()` em produção |
| Parse leve | `venial` / `unsynn` (se precisar de proc-macro leve) | `syn` pesado em runtime |
| Git | `gix = "0.91"` (`souls_ast::heatmap`) | `git2` (FFI C/OpenSSL) |
| Caminhos | `souls_core::paths` (`SOULS_DATA_DIR` → `.souls_data` → dir do SO) | Letras de drive (`Z:\`), ReFS, URLs/portas fixas ou `%APPDATA%`/`%TEMP%` arbitrários |
| `unsafe` | `#![forbid(unsafe_code)]` (8 crates) ou `// SAFETY:` imediato nas 3 exceções | `unsafe` sem justificativa imediata |

1. **Finais de Linha LF Obrigatórios:** use exclusivamente `\n` (LF puro).
2. **Single Crate Rule & Loop Fixo ("1º erro primeiro"):**
   - Rode `CARGO_INCREMENTAL=0 cargo check -p <crate_name>` (fail-fast).
   - Se falhar, **corrija apenas o 1º erro raiz** e repita o `check` antes de avançar.
   - Depois rode `cargo test -p <crate_name>` (`-- --test-threads=1` para `souls_server` ou env vars) e `cargo clippy -p <crate_name> --all-targets -- -D warnings`.

## Referências (1 nível)
- **[crate-index.md](references/crate-index.md)** — índice "Já Existe" das 11 crates reais (consulte antes de criar helpers).
- **[rust-patterns.md](references/rust-patterns.md)** — tabela binária completa, portabilidade de hardware/APIs, JSON compacto para subagentes e loop de validação.
- **[souls-rust-verification](../souls-rust-verification/SKILL.md)** — `stateright`, `proptest`, `dhat`, `cargo-mutants`, checklist *fail-closed* e `verify_crate.ps1`.
