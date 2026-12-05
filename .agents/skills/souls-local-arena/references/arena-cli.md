# `souls_arena` CLI, manifests e baterias

## Binário e comandos

```powershell
cd Z:\souls_engine
$EXE = ".\target\x86_64-pc-windows-msvc\release\souls_arena.exe"
$EXE --help
$EXE list [--tier <0|0.5|1|2|3|4>]
$EXE sync
$EXE run --type <1|2|3|4|5|all> --model <substring> --tier <tier> --engine <engine> --output <path>
```

`sync` grava no SQLite `souls_heuristic_vault.db` e sincroniza os hard links com `%LOCALAPPDATA%\hermes\models`. `list` descobre do disco em tempo real, então modelos novos aparecem nele **antes** do `sync`.

**Gate de frescor do verificador:**

```bash
stat -c '%y  %n' target/x86_64-pc-windows-msvc/release/souls_arena.exe \
  crates/souls_llm_local_arena/src/bin/souls_arena.rs
```

Se o `.exe` for mais antigo que o `.rs`, reconstrua antes de confiar em qualquer dossiê: `cargo build -p souls_llm_local_arena --bin souls_arena --release`. Confirme também no `--help` se `--engine` admite `mock` como default e fixe `--engine llama-cuda` em todo `run`. Um placar produzido sob `mock` é sintético — não o entregue como medição.

## `model_manifest.json`

Coloque no **mesmo diretório do `.gguf`**. Exemplo mínimo:

```json
{
  "model_id": "lfm3-1-7b-q4-k-m",
  "tier": "1",
  "parameters": "1.7B",
  "quantization": "Q4_K_M",
  "has_mmproj": false
}
```

Para VLM:

```json
{
  "model_id": "smolvlm2-256m-video-instruct-q8-0",
  "tier": "3",
  "parameters": "256M",
  "quantization": "Q8_0",
  "has_mmproj": true,
  "mmproj_filename": "mmproj-SmolVLM2-256M-Video-Instruct-Q8_0.gguf"
}
```

O scanner lê `model_id`, `tier`, `parameters`, `quantization`, `has_mmproj`, `mmproj_filename`. Valores de `tier`: `0`, `0.5`, `1`, `2`, `3`, `4`. Com `has_mmproj: true` ele usa `mmproj_filename` em vez do fallback de buscar um sidecar no diretório.

**Taxonomia de tiers:** `0` bootstrap CPU (<350 MB, 0 VRAM); `0.5` sensor epistêmico CPU (360M–2B); `1` master/agentes na dGPU (limitado em runtime por `/health.hardware.vram_usable_mb`); `2` MoE pesado em RAM; `3` VLM com `--mmproj`; `4` drafters especulativos (α ≥ 55%).

## As 5 baterias

| Type | Nome | Mede |
|---|---|---|
| 1 | `HardwareProfile` | TTFT, TPOT, TPS, pico de VRAM, temperatura via NVML |
| 2 | `CognitiveEval` | 10 trilhas SWE/agência: AST Rust, JSON schema, CoT, IFEval negativo, deadlock, ambiguidade MCP, PT-BR técnico, patches, anti-alucinação, auto-heal |
| 3 | `MultimodalVision` | acoplamento do `mmproj`, bounding boxes |
| 4 | `SpeculativeDraft` | taxa de aceitação α do drafter `-md` |
| 5 | `ContextPressure` | needle-in-a-haystack em 8.192 tokens |

Ordem recomendada para uma leva nova: `Type 1` em todos → `Type 2` nos candidatos a substituto de tool-calling/código → `Type 4` no par modelo+drafter → `Type 3` no VLM.

## Hard links

Origem `%USERPROFILE%\llm_local_models\<tier>\<modelo>\`, destino `%LOCALAPPDATA%\hermes\models\`. Mesmo volume → `os.link(src, dst)` (Python) ou `std::fs::hard_link` (Rust), 0 bytes adicionais. Nunca copie o GGUF. O scanner ignora arquivos com `mmproj` no nome como modelo primário, mas o sincronizador cria link para o projetor também.

## Load-check (antes de qualquer bateria)

```powershell
& "$env:LOCALAPPDATA\hermes\tools\llamacpp-cuda-<build>-win32-x64\llama-cli.exe" `
  -m <gguf> -p ping -n 1 -ngl 0 -c 512 --no-warmup -st
```

`rc=0` com 1 token gerado = arquitetura suportada pelo build instalado. Para VLM acrescente `--mmproj <projetor>`. Consulte `--help` do binário para o nome exato da flag de turno único; ela muda entre releases.

## Passo 8 — Hill-climb de inferência (`inference-optimisation`)

Somente **após** o passo 7 com placar aceito, gate de VRAM OK e `.exe` mais novo que `.rs`:

```powershell
# 1. Medir bandwidth real do host (nunca usar spec sheet)
python Z:\souls_engine\.agents\skills\inference-optimisation\scripts\ceiling.py --measure-host-bw --write-calibration Z:\souls_engine\.souls_data\config\hardware_calibration.json

# 2. Executar fila serializada (ctl/cand/ctl, mediana >= 6 por usage, prefix cache check)
$GIT_BASH run "cd Z:/souls_engine/docs/observability/reports/inference_hillclimb && bash ../../../.agents/skills/inference-optimisation/scripts/queue.sh baseline-rtx2060"
```

- **Modo inicial:** propor em leitura em `PLAN.md` / `THEORY.md` / `ledger.jsonl`, respeitando `gotchas.md` (MTP/draft pode ficar abaixo do baseline; KV `q8_0`/`q4_0` pode ser mais lento em modelos com poucas camadas KV).
