# PLAN.md — Log de Experimentos de Inferência (RTX 2060 6 GB / WDDM)

> **Modo Inicial:** `PROPOSE_ONLY` (propor mudanças em leitura após medição; não aplicar configurações permanentes sem aprovação explícita e gate em contexto cheio).
> **Log histórico de falhas e pré-requisitos:** [HERMES_BUGS_AND_FEEDBACKS.md](file:///Z:/souls_engine/docs/planning/HERMES_BUGS_AND_FEEDBACKS.md)

## Restrições e Alvos

- **Host:** Windows 11 Pro · RTX 2060 (6.144 MB GDDR6, teto útil WDDM = **5.294 MB** / `5.17 GiB`) · `llama.cpp` b12144 · Souls Engine `http://127.0.0.1:9123` (`v0.9.4+7`)
- **Restrições duras:**
  1. 1 job de GPU por vez (`queue.sh` lock em `%TEMP%`).
  2. Pré-gate de VRAM obrigatório (`modelo + extra + margem KV <= vram_free_mb`) antes de qualquer hill-climb.
  3. Contagem de tokens exclusivamente por `usage.completion_tokens` (nunca chunks SSE).
  4. AC power ativo (`require_ac: true`).
  5. Números de Arc B390/B70, RTX 3090, H200, EXL3/SGLang/vLLM do README upstream são **priors, não metas**.

## Registro de Experimentos (Passo 8 — Modo Proposta)

| Exp | Harness / Modelo | Resultado | Veredito | Motivo / Nota técnica (`gotchas.md`) |
|---|---|---|---|---|
| `calibracao-bw` | `ceiling.py --measure-host-bw` (`LFM3-1.7B-Q4_K_M`) | `117,46 tok/s` decode / `3.750,7 tok/s` prefill / **`128,19 GB/s`** | **ACEITO (Base Teórica)** | Largura de banda efetiva medida na RTX 2060 under WDDM. |
| `baseline-rtx2060` | `queue.sh` + `bench.py --reps 6` (`lfm3-1-7b-q4-k-m` via `:9123`) | `c1 = 97,34 tok/s` (`92,6%` do teto `105,2`), `prefill = 3.236,2 tok/s`, `TTFT = 109 ms`, `cached_tokens = 264`, `mem = 3,08 GiB`, `flags = []` | **ACEITO (Baseline Limpo)** | Warm `llama-server` já atinge 92,6% do teto prático; prefix caching ativo (`hit: true`). |
| `type1-lfm3` | `souls_arena run --type 1 --model lfm3-1-7b-q4-k-m --engine llama-cuda` | `TPS(med) = 44,9` (6 reps, `35,9%` do teto), `VRAM = 1.484 MB`, `RAM = 32,8 MB` | **OK (Baseline CLI)** | Não comparar diretamente número do CLI (`r=1` cold-per-call) com `bench.py` em servidor warm (`97,34 tok/s`). |
| `type4-spark-dspark` | `souls_arena run --type 4 --model spark-x2-6-4b-dspark-32k --engine llama-cuda` | Falha explícita no carregamento GGUF na b12144 (`tensor 'blk.0.attn_q_norm.weight' not found`) | **REJEITADO (GGUF/b12144)** | `-no-cnv` eliminado; sem fallback falso de 38 tps. GGUF `dspark-32K-Paretrix-Balanced` incompatível com `llama.cpp` b12144. |
| `type4-nemotron-dflash` | `souls_arena run --type 4 --model nemotron-3-5-bolt-dflash-q8-0 --engine llama-cuda` | Bloqueado pelo pré-gate de VRAM (`4.666 MB < 4.854 MB` necessários) | **BLOQUEADO (Gate VRAM ✅)** | Evitou spillover PCIe com sucesso (`modelo 4.024 MB + drafter 380 MB + KV 450 MB`). |
| `type4-qwen35-mtp` | `souls_arena run --type 4 --model qwen3-5-4b-uncensored --engine llama-cuda` | Sweep `k=1,2,4` executado (`Base: 3,5` -> `Spec k=2: 4,1 tok/s`, `1,18x` em wall-clock incl. load) | **PARCIAL (`gotchas`)** | `llama-cli -st` validado sem erro de flag; `ms/step` ainda inclui tempo de carga quando `--perf` não emite `eval time` no modo piped. |
| `type5-lfm3` | `souls_arena run --type 5 --model lfm3-1-7b-q4-k-m --engine llama-cuda` | `50%(16k): FAIL`, `100%(32k): FAIL` (`Decl: 256k`, `Eff: 0k`, `RETRIEVAL_FAILED`) | **REPROVADO (Honesto)** | Não promove `LFM3-1.7B` como `best` em contexto longo (respeita gate de contexto cheio). |

## Próximas Propostas (Aguardando Aprovação do Operador)

1. **Testar `-ctk f16 -ctv f16` vs `-ctk f16 -ctv q4_0` no `ManagedLlamaServer`** com controles intercalados `ctl / cand / ctl` (conforme `gotchas.md`, KV quantizado pode custar velocidade em modelos híbridos/poucas camadas KV como `LFM3` ou `Nemotron`).
2. **Testar `qwen3-5-4b-agentic-coder-v4-i1-q4-k-s` no `bench.py` (`c1` + `--long 16384`)** usando o mesmo harness de warm server para qualificar modelo principal de ferramentas sob gate de contexto real.
