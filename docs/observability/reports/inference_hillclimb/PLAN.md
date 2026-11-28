# PLAN.md — Log de Experimentos de Inferência (RTX 2060 6 GB / WDDM)

> **Modo Inicial:** `PROPOSE_ONLY` (propor mudanças em leitura após medição; não aplicar configurações permanentes sem aprovação explícita e gate em contexto cheio).
> **Log histórico de falhas e pré-requisitos:** [HERMES_BUGS_AND_FEEDBACKS.md](file:///Z:/souls_engine/docs/planning/HERMES_BUGS_AND_FEEDBACKS.md)

## Restrições e Alvos

- **Host:** Windows 11 Pro · RTX 2060 (6.144 MB GDDR6, teto útil WDDM = **5.294 MB** / `5.17 GiB`) · `llama.cpp` b12144 · Souls Engine `http://127.0.0.1:9123` (`v0.9.4+8`)
- **Restrições duras:**
  1. 1 job de GPU por vez (`queue.sh` lock em `%TEMP%`).
  2. Pré-gate de VRAM obrigatório (`modelo + extra + margem KV <= vram_free_mb`) antes de qualquer hill-climb.
  3. Contagem de tokens exclusivamente por `usage.completion_tokens` (nunca chunks SSE).
  4. AC power ativo (`require_ac: true`).
  5. Números de Arc B390/B70, RTX 3090, H200, EXL3/SGLang/vLLM do README upstream são **priors, não metas**.

## Registro de Experimentos (Passo 8 — Modo Proposta)

| Exp | Harness / Modelo | Resultado | Veredito | Motivo / Nota técnica (`gotchas.md`) |
|---|---|---|---|---|
| `calibracao-bw` | `ceiling.py --measure-host-bw` (`LFM3-1.7B-Q4_K_M`) | `117,46 tok/s` decode / `3.750,7 tok/s` prefill / **`128,19 GB/s`** | **ACEITO (Base Teórica)** | Largura de banda efetiva medida na RTX 2060 sob WDDM (`peak_tflops: 25.8`). |
| `baseline-rtx2060` | `queue.sh` + `bench.py --reps 6` (`lfm3-1-7b-q4-k-m` via `:9123`) | `c1 = 97,34 tok/s` (`97,7%` do teto `99,7` / `ceiling.py`), `prefill = 3.236,2 tok/s`, `TTFT = 109 ms`, `cached_tokens = 264`, `mem = 3,08 GiB`, `flags = []` | **ACEITO (Baseline Limpo)** | Warm `llama-server` com prefix caching ativo (`hit: true`). |
| `type1-lfm3-v0948` | `souls_arena run --type 1 --model lfm3-1-7b-q4-k-m --engine llama-cuda` | `TPS(med) = 108,5` (`86,7%` do teto, `Reps=6`), `TTFT = 532,8 ms`, `TPOT = 9,2 ms`, `VRAM = 1.959 MB`, `RAM = 32,8 MB` | **ACEITO (A7 Corrigido)** | Bypass de `generate()` redundante em `Type 1`; mediana pura de 6 via `llama-bench`. |
| `type4-spark-dspark` | `souls_arena run --type 4 --model spark-x2-6-4b-dspark-32k --engine llama-cuda` | Falha explícita no carregamento GGUF na b12144 (`tensor 'blk.0.attn_q_norm.weight' not found`) | **REJEITADO (GGUF/b12144)** | Pareado dinamicamente (`draft-dspark` via `markov_w1` + `vocab_fingerprint`). Incompatibilidade física do GGUF na build `b12144` (llama.cpp `#31985`). |
| `type4-nemotron-dflash` | `souls_arena run --type 4 --model nemotron-3-5-bolt-dflash-q8-0 --engine llama-cuda` | Bloqueado pelo pré-gate de VRAM (`4.666 MB < 4.854 MB` necessários) | **BLOQUEADO (Gate VRAM ✅)** | Pareado dinamicamente (`draft-dflash` via `gemma4` `vocab_fingerprint` + `target_layers=[6..36]`). Evitou spillover PCIe. |
| `type4-qwen35-mtp-v0948` | `souls_arena run --type 4 --model qwen3-5-4b-uncensored --engine llama-cuda` | `Base: 54,3` -> `Spec k=4: 75,9 tok/s` (`1,40x`), `Step: 18,4 / 61,9 ms`, `Alpha: 97,4%`, `len=4,70` (`k=1:62,4 \| k=2:72,3 \| k=4:75,9`) | **ACEITO (`MTP_SPEEDUP_CONFIRMED`)** | `has_mtp_heads` detectado em O(1) (`nextn=1`); métricas puras de geração `-v` (`eval time` + `draft acceptance`). |
| `type4-lfm3-ngram-v0948` | `souls_arena run --type 4 --model lfm3-1-7b-q4-k-m --engine llama-cuda` | `none: 92,4 tok/s` -> `ngram-mod: 101,9 tok/s` (`1,10x`, `α=100,0%`, `0 MB` VRAM extra) | **ACEITO (`NGRAM_SPEEDUP_CONFIRMED`)** | Ganho real sem drafter em VRAM para código/texto repetitivo; medir antes em escrita criativa. |
| `type5-lfm3-v0948` | `souls_arena run --type 5 --model lfm3-1-7b-q4-k-m --engine llama-cuda` | `50%(16k): PASS`, `100%(32k): PASS` (`Decl: 256k`, `Tested: 32k`, `Eff: 32k`, `PASS_STABLE`) | **ACEITO (`A3` Corrigido)** | Supressão `<think></think>` + `max_tokens: 256` eliminou truncamento de raciocínio; `32k` estável dentro do cap RTX 2060. |

## Próximas Propostas (Aguardando Aprovação do Operador)

1. **Testar `-ctk f16 -ctv f16` vs `-ctk f16 -ctv q4_0` no `ManagedLlamaServer`** com controles intercalados `ctl / cand / ctl` (conforme `gotchas.md`, KV quantizado pode custar velocidade em modelos híbridos/poucas camadas KV como `LFM3` ou `Nemotron`).
2. **Testar `qwen3-5-4b-agentic-coder-v4-i1-q4-k-s` no `bench.py` (`c1` + `--long 16384`)** usando o mesmo harness de warm server para qualificar modelo principal de ferramentas sob gate de contexto real.
