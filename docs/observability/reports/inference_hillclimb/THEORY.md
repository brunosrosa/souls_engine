# THEORY.md — Tetos Teóricos Medidos (RTX 2060 6 GB / WDDM)

> **Regra nº 1 (`inference-optimisation`):** calcular o teto a partir de **largura de banda efetiva medida no host**, nunca de folha técnica. Números do upstream (Arc B390/B70, RTX 3090, H200) são priors, não metas.

## Hardware Medido no Host (2026-11-28)

- **GPU:** NVIDIA GeForce RTX 2060 Mobile (6.144 MB GDDR6, teto útil WDDM = **5.294 MB** / `5.17 GiB`, reserva WDDM = `850 MB`).
- **Calibração física (`ceiling.py --measure-host-bw` via `llama-bench.exe` b12144, `-fa on -ctk f16 -ctv q4_0 -ngl 99`, `r=3`):**
  - **Modelo de referência denso:** `LFM3-1.7B-Q4_K_M.gguf` (`1,091 GB` em disco)
  - **Mediana decode (`n=64`):** **`117,46 tok/s`**
  - **Prefill (`p=512`):** **`3.750,7 tok/s`**
  - **Largura de banda efetiva medida (decode quantizado):** **`128,19 GB/s`**
  - Persistida em `.souls_data/config/hardware_calibration.json` e `ceiling-rtx2060-souls.json`.

## Tetos Calculados para `LFM3-1.7B-Q4_K_M` (`1,091 GB`, `lm_head ~0,12 GB`)

| Métrica | Teto Prático (`ceiling.py`) | Medido (`bench.py` via `127.0.0.1:9123`) | % do Teto | Medido (`souls_arena Type 1` CLI `v0.9.4+8`) | Como foi medido |
|---|---:|---:|---:|---:|---|
| `c1 decode` (short) | **99,7 tok/s** (cap `ceiling.py`) / **128,19 GB/s** | **97,34 tok/s** | **97,7%** | **108,5 tok/s** (`86,7%` do teto `llama-bench`) | `bench.py`: mediana de 6 via `usage.completion_tokens` em warm `llama-server`; `Type 1`: mediana de 6 via `llama-bench -n 64` (b12144) |
| `c1 decode` @ 4K/8K/16K | **100 / 95 / 86 tok/s** | — | — | — | Estimativa analítica (`16 KB/tok` KV) |
| `prefill` (2.932 tok, cold) | **3.650 tok/s @ 4K** (`peak_tflops: 25.8`, MFU `0.5`) | **3.236,2 tok/s** | **88,7%** | `532,8 ms` TTFT | Prompt único anti-cache, `prompt_tokens / TTFT` |
| `TTFT curto` / `Prefix cache` | ~30–60 ms piso | **109,0 ms** (curto) / `250→234 ms` (`264` cached) | — | `532,8 ms` (`p=256`) | Streaming SSE `/v1/chat/completions`, `cached_tokens > 0` confirmado |
| Pico de VRAM WDDM | **5.294 MB** (`5,17 GiB`) cap | **3,08 GiB** | 59,6% do cap | **1.959 MB** (`RAM: 32,8 MB`) | `nvidia-smi` + `/health` (`hardware.vram_used_mb`) + `K32GetProcessMemoryInfo` |
