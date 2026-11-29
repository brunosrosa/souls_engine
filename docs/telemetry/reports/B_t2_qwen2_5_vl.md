# 🏟️ SOULS ARENA — Relatório Executivo de Benchmarks de Silício Local

> **Data de Geração:** Unix Epoch 1795938775  
> **Hardware Host:** Intel Core i9-9980HK CPU (AVX2) | 32GB DDR4 | NVIDIA GeForce RTX 2060 (6GB GDDR6, WDDM 3.x)  
> **Governança:** ADR-004 (VRAM Ceiling 5.294 MB) & ADR-007 (Desacoplamento Ontológico dos Benchmark Types)

## 🧠 Type 2: Avaliação Cognitiva E³ (Rust AST, JSON e CoT)

| Model ID | Trilha | Acurácia (%) | AST Válido | Think Tokens | CoT Ratio | E³ Score | Veredito |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| `qwen2-5-vl-3b-instruct-q4-k-m` | RustAstSyntax (2A) | 95.0% | ✅ Sim | 0 | 0.000 | 2477.52 | `QUALIFIED` |
| `qwen2-5-vl-3b-instruct-q4-k-m` | StructuredJson (2B) | 10.0% | ✅ Sim | 0 | 0.000 | 61.00 | `REJECTED` |
| `qwen2-5-vl-3b-instruct-q4-k-m` | CotEfficiency (2C) | 90.0% | ✅ Sim | 0 | 0.000 | 2284.10 | `QUALIFIED` |
| `qwen2-5-vl-3b-instruct-q4-k-m` | HardEvalDiscriminatoryComposite (Canonical 10-Track) | 45.0% | ❌ Não | 0 | 0.000 | 874.93 | `REJECTED_HARD_EVAL` |

---
*Gerado automaticamente pela CLI `souls_arena` (Souls Engine).*
