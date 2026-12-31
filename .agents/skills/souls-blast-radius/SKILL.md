---
name: souls-blast-radius
description: >-
  Mede o raio de impacto (Blast Radius via AST) e a Frecency histórica (via gix) antes de
  refatorações estruturais nas 11 crates do Souls Engine.
  Usar ao alterar assinaturas públicas, traits compartilhadas ou DTOs de souls_protocol/souls_core.
  Não usar para edições locais triviais de 1 linha, documentação ou tarefas fora do código Rust.
metadata:
  version: "1.1.0"
  author: "Souls Engine Architecture"
  namespace: "ops"
---

# Souls Blast Radius & Frecency — Playbook de Análise de Impacto

Este playbook rege a inspeção de risco estrutural e relevância histórica de código antes de qualquer refatoração que altere assinaturas públicas ou traits compartilhadas.

## 🎯 FLUXO OPERACIONAL

### 1. Cálculo do Raio de Impacto com `repo_impact`
Antes de modificar um símbolo ou struct em crates de fundação (`souls_core`, `souls_protocol`, `souls_memory`):
```json
repo_impact({
  "path": "crates/souls_protocol/src/dto.rs",
  "symbol": "EpistemicMemoryRecord"
})
```
* **O Motor Avalia:** Executa BFS reversa no grafo de AST para mapear todas as structs, funções e arquivos que colapsarão se a assinatura mudar.
* **Critério de Decisão:** Se o blast radius for $\ge 5$ arquivos, o agente deve compulsoriamente planejar a refatoração via `souls-socratic-thinking` antes de editar.

### 2. Medição de Calor de Desenvolvimento com `repo_heatmap`
Para inspecionar quais arquivos sofrem mutações mais frequentes:
* `repo_heatmap()`: analisa o histórico de commits via **`gix` (`gitoxide`, puro Rust)** — **não** use `git2` (FFI).

## Guardrails & Referências
- **Sem upfront dump:** inspecione apenas os símbolos retornados por `repo_impact` com `outline`/`symbol` antes de abrir arquivos inteiros.
- Consulte [`crate-index.md`](../souls-code-surgeon/references/crate-index.md) e [`rust-patterns.md`](../souls-code-surgeon/references/rust-patterns.md) antes de criar helpers ou alterar código (links pressupõem `.agents/skills/` completo no monorepo).
- Pós-refatoração, execute o loop fixo de validação ("corrigir o 1º erro primeiro") ou [`souls-rust-verification`](../souls-rust-verification/SKILL.md).
