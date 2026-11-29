# 🏟️ SOULS ARENA — Relatório Executivo de Benchmarks de Silício Local

> **Data de Geração:** Unix Epoch 1795939121  
> **Hardware Host:** Intel Core i9-9980HK CPU (AVX2) | 32GB DDR4 | NVIDIA GeForce RTX 2060 (6GB GDDR6, WDDM 3.x)  
> **Governança:** ADR-004 (VRAM Ceiling 5.294 MB) & ADR-007 (Desacoplamento Ontológico dos Benchmark Types)

## 🧠 Type 2: Avaliação Cognitiva E³ (Rust AST, JSON e CoT)

| Model ID | Trilha | Acurácia (%) | AST Válido | Think Tokens | CoT Ratio | E³ Score | Veredito |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| `spark-x2-6-4b-paretrix-quality-36pc` | RustAstSyntax (2A) | 95.0% | ✅ Sim | 0 | 0.000 | 3336.72 | `QUALIFIED` |
| `spark-x2-6-4b-paretrix-quality-36pc` | StructuredJson (2B) | 10.0% | ✅ Sim | 0 | 0.000 | 63.78 | `REJECTED` |
| `spark-x2-6-4b-paretrix-quality-36pc` | CotEfficiency (2C) | 90.0% | ✅ Sim | 0 | 0.000 | 1676.67 | `QUALIFIED` |
| `spark-x2-6-4b-paretrix-quality-36pc` | HardEvalDiscriminatoryComposite (Canonical 10-Track) | 54.0% | ❌ Não | 0 | 0.000 | 884.24 | `PROVISIONAL_HARD_EVAL` |

---
*Gerado automaticamente pela CLI `souls_arena` (Souls Engine).*
