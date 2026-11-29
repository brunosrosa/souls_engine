# 🏟️ SOULS ARENA — Relatório Executivo de Benchmarks de Silício Local

> **Data de Geração:** Unix Epoch 1795937693  
> **Hardware Host:** Intel Core i9-9980HK CPU (AVX2) | 32GB DDR4 | NVIDIA GeForce RTX 2060 (6GB GDDR6, WDDM 3.x)  
> **Governança:** ADR-004 (VRAM Ceiling 5.294 MB) & ADR-007 (Desacoplamento Ontológico dos Benchmark Types)

## ⚡ Type 1: Hardware Profile (Desempenho Físico e Latência)

| Model ID | Tier | Engine | TTFT (ms) | TPOT (ms) | TPS (Med) | Peak VRAM (MB) | CLI RAM (MB) | Reps | Teto (%) | Status |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| `smollm2-135m-reasoning-5k-q4-k-m` | Tier 0 | `llama-cuda` | 589.0 | 5.3 | **188.4** | 1449.0 | 33.4 | 6 | 14.4% | `NOMINAL` |

---
*Gerado automaticamente pela CLI `souls_arena` (Souls Engine).*
