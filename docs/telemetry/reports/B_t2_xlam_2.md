# 🏟️ SOULS ARENA — Relatório Executivo de Benchmarks de Silício Local

> **Data de Geração:** Unix Epoch 1795938464  
> **Hardware Host:** Intel Core i9-9980HK CPU (AVX2) | 32GB DDR4 | NVIDIA GeForce RTX 2060 (6GB GDDR6, WDDM 3.x)  
> **Governança:** ADR-004 (VRAM Ceiling 5.294 MB) & ADR-007 (Desacoplamento Ontológico dos Benchmark Types)

## 🧠 Type 2: Avaliação Cognitiva E³ (Rust AST, JSON e CoT)

| Model ID | Trilha | Acurácia (%) | AST Válido | Think Tokens | CoT Ratio | E³ Score | Veredito |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| `xlam-2-1b-fc-r-q4-k-m` | RustAstSyntax (2A) | 95.0% | ✅ Sim | 0 | 0.000 | 3819.30 | `QUALIFIED` |
| `xlam-2-1b-fc-r-q4-k-m` | StructuredJson (2B) | 10.0% | ✅ Sim | 0 | 0.000 | 66.00 | `REJECTED` |
| `xlam-2-1b-fc-r-q4-k-m` | CotEfficiency (2C) | 90.0% | ✅ Sim | 0 | 0.000 | 2894.92 | `QUALIFIED` |
| `xlam-2-1b-fc-r-q4-k-m` | HardEvalDiscriminatoryComposite (Canonical 10-Track) | 51.0% | ❌ Não | 0 | 0.000 | 1255.92 | `PROVISIONAL_HARD_EVAL` |

---
*Gerado automaticamente pela CLI `souls_arena` (Souls Engine).*
