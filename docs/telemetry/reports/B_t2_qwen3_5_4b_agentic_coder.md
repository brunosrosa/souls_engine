# 🏟️ SOULS ARENA — Relatório Executivo de Benchmarks de Silício Local

> **Data de Geração:** Unix Epoch 1795938859  
> **Hardware Host:** Intel Core i9-9980HK CPU (AVX2) | 32GB DDR4 | NVIDIA GeForce RTX 2060 (6GB GDDR6, WDDM 3.x)  
> **Governança:** ADR-004 (VRAM Ceiling 5.294 MB) & ADR-007 (Desacoplamento Ontológico dos Benchmark Types)

## 🧠 Type 2: Avaliação Cognitiva E³ (Rust AST, JSON e CoT)

| Model ID | Trilha | Acurácia (%) | AST Válido | Think Tokens | CoT Ratio | E³ Score | Veredito |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| `qwen3-5-4b-agentic-coder-v4-i1-q4-k-s` | RustAstSyntax (2A) | 95.0% | ✅ Sim | 0 | 0.000 | 2718.78 | `QUALIFIED` |
| `qwen3-5-4b-agentic-coder-v4-i1-q4-k-s` | StructuredJson (2B) | 10.0% | ✅ Sim | 0 | 0.000 | 61.29 | `REJECTED` |
| `qwen3-5-4b-agentic-coder-v4-i1-q4-k-s` | CotEfficiency (2C) | 90.0% | ✅ Sim | 0 | 0.000 | 2235.41 | `QUALIFIED` |
| `qwen3-5-4b-agentic-coder-v4-i1-q4-k-s` | HardEvalDiscriminatoryComposite (Canonical 10-Track) | 48.0% | ❌ Não | 0 | 0.000 | 845.54 | `REJECTED_HARD_EVAL` |

---
*Gerado automaticamente pela CLI `souls_arena` (Souls Engine).*
