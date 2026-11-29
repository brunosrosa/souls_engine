# 🏟️ SOULS ARENA — Relatório Executivo de Benchmarks de Silício Local

> **Data de Geração:** Unix Epoch 1795938291  
> **Hardware Host:** Intel Core i9-9980HK CPU (AVX2) | 32GB DDR4 | NVIDIA GeForce RTX 2060 (6GB GDDR6, WDDM 3.x)  
> **Governança:** ADR-004 (VRAM Ceiling 5.294 MB) & ADR-007 (Desacoplamento Ontológico dos Benchmark Types)

## ⚡ Type 1: Hardware Profile (Desempenho Físico e Latência)

| Model ID | Tier | Engine | TTFT (ms) | TPOT (ms) | TPS (Med) | Peak VRAM (MB) | CLI RAM (MB) | Reps | Teto (%) | Status |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| `nemotron-3-5-bolt-e4b-ud-q3-k-xl` | Tier 1 | `llama-cuda` | 796.2 | 23.0 | **43.4** | 1109.0 | 33.6 | 6 | 133.0% | `NOMINAL` |
| `nemotron-3-5-bolt-dflash-q8-0` | Tier 4 | `llama-cuda` | 2191.3 | 51.6 | **19.4** | 1106.0 | 33.4 | 6 | 5.6% | `NOMINAL` |

---
*Gerado automaticamente pela CLI `souls_arena` (Souls Engine).*
