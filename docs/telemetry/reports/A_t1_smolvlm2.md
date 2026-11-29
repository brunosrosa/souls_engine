# 🏟️ SOULS ARENA — Relatório Executivo de Benchmarks de Silício Local

> **Data de Geração:** Unix Epoch 1795937705  
> **Hardware Host:** Intel Core i9-9980HK CPU (AVX2) | 32GB DDR4 | NVIDIA GeForce RTX 2060 (6GB GDDR6, WDDM 3.x)  
> **Governança:** ADR-004 (VRAM Ceiling 5.294 MB) & ADR-007 (Desacoplamento Ontológico dos Benchmark Types)

## ⚡ Type 1: Hardware Profile (Desempenho Físico e Latência)

| Model ID | Tier | Engine | TTFT (ms) | TPOT (ms) | TPS (Med) | Peak VRAM (MB) | CLI RAM (MB) | Reps | Teto (%) | Status |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| `smolvlm2-256m-video-instruct-q8-0` | Tier 3 | `llama-cuda` | 388.8 | 5.6 | **179.1** | 1456.0 | 33.4 | 6 | 22.8% | `NOMINAL` |

---
*Gerado automaticamente pela CLI `souls_arena` (Souls Engine).*
