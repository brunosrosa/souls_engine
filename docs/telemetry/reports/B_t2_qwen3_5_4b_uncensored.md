# 🏟️ SOULS ARENA — Relatório Executivo de Benchmarks de Silício Local

> **Data de Geração:** Unix Epoch 1795938960  
> **Hardware Host:** Intel Core i9-9980HK CPU (AVX2) | 32GB DDR4 | NVIDIA GeForce RTX 2060 (6GB GDDR6, WDDM 3.x)  
> **Governança:** ADR-004 (VRAM Ceiling 5.294 MB) & ADR-007 (Desacoplamento Ontológico dos Benchmark Types)

## 🧠 Type 2: Avaliação Cognitiva E³ (Rust AST, JSON e CoT)

| Model ID | Trilha | Acurácia (%) | AST Válido | Think Tokens | CoT Ratio | E³ Score | Veredito |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| `qwen3-5-4b-uncensored-hauhaucs-aggressive-mtp-q4-k-m` | RustAstSyntax (2A) | 95.0% | ✅ Sim | 0 | 0.000 | 1992.27 | `QUALIFIED` |
| `qwen3-5-4b-uncensored-hauhaucs-aggressive-mtp-q4-k-m` | StructuredJson (2B) | 10.0% | ✅ Sim | 0 | 0.000 | 60.79 | `REJECTED` |
| `qwen3-5-4b-uncensored-hauhaucs-aggressive-mtp-q4-k-m` | CotEfficiency (2C) | 90.0% | ✅ Sim | 0 | 0.000 | 2248.75 | `QUALIFIED` |
| `qwen3-5-4b-uncensored-hauhaucs-aggressive-mtp-q4-k-m` | HardEvalDiscriminatoryComposite (Canonical 10-Track) | 54.8% | ❌ Não | 0 | 0.000 | 940.18 | `PROVISIONAL_HARD_EVAL` |

---
*Gerado automaticamente pela CLI `souls_arena` (Souls Engine).*
