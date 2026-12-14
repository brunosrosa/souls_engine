# Teto Teórico — NVIDIA GeForce RTX 2060 Mobile (Turing `sm_75`)

## Especificação de Hardware Aferida
- **GPU:** NVIDIA GeForce RTX 2060 (arquitetura Turing TU106, `compute capability 7.5`)
- **VRAM Dedicada:** `6.144 MiB` GDDR6 (reserva WDDM Windows 11 = `850 MiB`; teto útil = `5.294 MiB`)
- **Barramento & Clock Máximo de Memória:** `192-bit` @ `7.001 MHz` (`14.002 MT/s` efetivos)
- **Largura de Banda Teórica de Pico:** `336,05 GB/s` (`14,002 × 192 / 8`)
- **Largura de Banda Sustentada Real (Turing Mobile):** `~255–275 GB/s` (~76–82% da teórica sob teto térmico/WDDM)

## Teto de Decode (Memory-Bandwidth Bound)

| Modelo Referência | Tamanho em Disco (`GB`) | Teto Absoluto (`336,05 GB/s`) | Alvo Realista (`260 GB/s`) | Medido `b12969` (Mediana `r=6`) | Aproveitamento do Teto |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `LFM3-1.7B-Q4_K_M` | `1,10 GB` (`1.099.627.808 B`) | `305,6 tok/s` | `~236 tok/s` | `136,66 tok/s` | `44,7%` (híbrido/overhead GPU) |
| `Hermes-3-Llama-3.2-3B-Q4_K_M` | `2,02 GB` (`2.019.373.888 B`) | `166,4 tok/s` | `~129 tok/s` | `90,54 tok/s` | `54,4%` (denso Llama Q4_K_M) |

## Hipótese Turing `sm_75` (`Flash Attention` & `ubatch`)
- Na arquitetura Turing `sm_75` (`64 KiB` shared memory / SM, sem Tensor Cores Ampere/Ada), o uso de `-fa on/auto` altera drasticamente o fluxo de prefill (`pp512`):
  - `b12969` default (`-fa auto -ub 512`) manteve `2.350,49 tok/s` (`pp512`) e `90,54 tok/s` (`tg128`), superando `-fa off` (`2.037,95 / 82,33`) e `-ub 1024` (`2.204,72 / 88,59`).
  - `b13269` introduziu regressão de **travamento (`timeout > 120s`)** em modo padrão (`-fa auto`) tanto em `LFM3-1.7B` quanto em `Hermes-3-3B` na RTX 2060 `sm_75`, e perda de `-44,4%` em prefill de `LFM3-1.7B` mesmo com `-fa on`.
