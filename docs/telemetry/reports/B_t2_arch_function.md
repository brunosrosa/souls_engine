# 🏟️ SOULS ARENA — Relatório Executivo de Benchmarks de Silício Local

> **Data de Geração:** Unix Epoch 1795938548  
> **Hardware Host:** Intel Core i9-9980HK CPU (AVX2) | 32GB DDR4 | NVIDIA GeForce RTX 2060 (6GB GDDR6, WDDM 3.x)  
> **Governança:** ADR-004 (VRAM Ceiling 5.294 MB) & ADR-007 (Desacoplamento Ontológico dos Benchmark Types)

## 🧠 Type 2: Avaliação Cognitiva E³ (Rust AST, JSON e CoT)

| Model ID | Trilha | Acurácia (%) | AST Válido | Think Tokens | CoT Ratio | E³ Score | Veredito |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| `arch-function-chat-3b-q5-k-m` | RustAstSyntax (2A) | 95.0% | ✅ Sim | 0 | 0.000 | 2477.18 | `QUALIFIED` |
| `arch-function-chat-3b-q5-k-m` | StructuredJson (2B) | 10.0% | ✅ Sim | 0 | 0.000 | 68.98 | `REJECTED` |
| `arch-function-chat-3b-q5-k-m` | CotEfficiency (2C) | 90.0% | ✅ Sim | 0 | 0.000 | 2104.58 | `QUALIFIED` |
| `arch-function-chat-3b-q5-k-m` | HardEvalDiscriminatoryComposite (Canonical 10-Track) | 62.2% | ❌ Não | 0 | 0.000 | 1413.87 | `PROVISIONAL_HARD_EVAL` |

---
*Gerado automaticamente pela CLI `souls_arena` (Souls Engine).*
