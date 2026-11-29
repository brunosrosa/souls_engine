# 🏟️ SOULS ARENA — Relatório Executivo de Benchmarks de Silício Local

> **Data de Geração:** Unix Epoch 1795938621  
> **Hardware Host:** Intel Core i9-9980HK CPU (AVX2) | 32GB DDR4 | NVIDIA GeForce RTX 2060 (6GB GDDR6, WDDM 3.x)  
> **Governança:** ADR-004 (VRAM Ceiling 5.294 MB) & ADR-007 (Desacoplamento Ontológico dos Benchmark Types)

## 🧠 Type 2: Avaliação Cognitiva E³ (Rust AST, JSON e CoT)

| Model ID | Trilha | Acurácia (%) | AST Válido | Think Tokens | CoT Ratio | E³ Score | Veredito |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| `hermes-3-llama-3.2-3b-q4-k-m` | RustAstSyntax (2A) | 95.0% | ✅ Sim | 0 | 0.000 | 2752.15 | `QUALIFIED` |
| `hermes-3-llama-3.2-3b-q4-k-m` | StructuredJson (2B) | 10.0% | ✅ Sim | 0 | 0.000 | 67.43 | `REJECTED` |
| `hermes-3-llama-3.2-3b-q4-k-m` | CotEfficiency (2C) | 90.0% | ✅ Sim | 0 | 0.000 | 2235.41 | `QUALIFIED` |
| `hermes-3-llama-3.2-3b-q4-k-m` | HardEvalDiscriminatoryComposite (Canonical 10-Track) | 52.0% | ❌ Não | 0 | 0.000 | 1097.31 | `PROVISIONAL_HARD_EVAL` |

---
*Gerado automaticamente pela CLI `souls_arena` (Souls Engine).*
