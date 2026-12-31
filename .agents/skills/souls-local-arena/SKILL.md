---
name: souls-local-arena
description: >-
  Conduz onboarding, validação de manifest, sincronização e benchmarks locais de modelos GGUF
  em souls_llm_local_arena respeitando vram_usable_mb em runtime.
  Usar ao baixar, registrar, sincronizar ou avaliar modelos locais em disco/GPU.
  Não usar para tarifas ou modelos de nuvem (usar souls-cloud-arena-advisor) nem docs gerais.
version: 1.1.0
author: Souls Engine Team
license: MIT
tags: [souls-engine, local-arena, gguf, vram, benchmark]
---

# Souls Local Arena — onboarding e avaliação no silício

## When to Use

Use quando o operador aprovar uma fila de modelos locais para baixar/testar, ou pedir para registrar/avaliar um GGUF no `souls_llm_local_arena`. A contraparte de nuvem (`souls-cloud-arena-advisor`) cobre tarifas e perfis cognitivos remotos; esta cobre o disco e a GPU locais.

## Regras sempre ativas

1. **Meça a linha de base antes de opinar.** Consulte `/v1/models` e `/health` do engine e o inventário medido em `docs/observability/reports/souls_llms_inventory_summary.md`. Sem TPS/TTFT/VRAM reais do host, os rótulos "substituto" e "complementar" são palpites.
2. **Respeite o teto útil de VRAM derivado em runtime, não o nominal.** Sob WDDM o Windows reserva memória de vídeo (`config.wddm_reserve_mb`, padrão `850 MB`); leia sempre `/health.hardware.vram_usable_mb` como teto útil efetivo (nunca fixe valor absoluto de VRAM). Nunca aceite um quant que caiba exato — precisa sobrar espaço para KV cache. Some sempre o checkpoint principal, o `mmproj` e o drafter como alocações distintas. Telemetria: `souls-hardware-watchdog`.
3. **Nunca apresente placar de benchmark sem calibrar o verificador.** Antes de `run --type N`: (a) compare por `stat` o timestamp do binário com o do source — executável mais antigo que o `.rs` produz output não-confiável; (b) fixe `--engine llama-cuda` (ou `--engine strata-cuda` para Sparse-MoE `Deep`, após `v0.9.90`) explicitamente para modelos de GPU (o default do CLI é `llama-cpu` para `Pulse`/Tier 0/0.5 e `llama-cuda` para os demais); (c) se qualquer um falhar, **não rode** e diga por quê; (d) após update de motor (`strata update` ou novo `llama.cpp`), valide via **Engine Canary Gate** antes de aceitar o placar. Ver `calibrar-o-verificador-antes-de-confiar-nele`.
4. **Registre achados de engine por apensamento**, nunca sobrescrevendo, em `docs/planning/HERMES_BUGS_AND_FEEDBACKS.md` (data + evidência + classificação + contorno; sem PII). Não faça commit/push sem autorização explícita de correção; antes de qualquer commit, confira `git status -sb` para não incluir arquivos `M` pré-existentes.
5. **Feche com um resumo conciso** de decisões/resultados (métricas medidas, pendências e próximos passos claros) quando houver próxima decisão em aberto.

## Fluxo de onboarding (ordem obrigatória)

1. Confirmar o build de `llama.cpp` instalado (`llama-cli.exe --version`) contra o mínimo exigido por cada arquitetura. `llama-cpp` cobre descoberta, download e load-check.
2. Baixar para o volume com espaço real (`df -h`), validando cada arquivo byte-a-byte contra `size` da tree API.
3. **Criar um `model_manifest.json` (v2 após `v0.9.90`, ou v1 compatível) por diretório de modelo antes do `sync`.** O scanner infere `parameters`, `class`/`tier` e `quant` do nome do arquivo e erra em nomes fracionários ou rótulos de quant customizados. O manifest é o mecanismo nativo e substitui qualquer `UPDATE` no banco.
   - **O manifest fica no diretório-pai imediato do `.gguf` primário** — para sidecars em subpastas, vai dentro da subpasta.
   - Chaves canônicas (`ADR-039`): `schema_version`, `model_id`, `class` (`pulse`/`utility`/`live`/`deep`/`frontier`, mantendo `tier`/`legacy_tier` durante transição), `parameters`, `quantization`, `modalities`, `placement` (`primary_shard`, `extra_shards` para tabelas PLE/ngram, `attachments.vision_projector`), `engines`, `hardware_envelope`, `sampling_profiles`, `known_quirks`.
4. Rodar `souls_arena sync` e `souls_arena list`; conferir que o `TOTAL` subiu e que os metadados vieram do manifest, não da inferência. **Alerta pré-`v0.9.90`:** não rode `souls_arena sync` com modelos multi-shard/PLE (`-00002-of-00002.gguf` / `ngram/`) antes da Fase 1 da `v0.9.90` (`scanner.rs` ainda precisa filtrar `extra_shards` para não duplicar o PLE no banco).
5. Conferir os hard links em `%LOCALAPPDATA%\hermes\models` (0 bytes adicionais, mesmo volume). Se faltarem, criá-los com `os.link`/`std::fs::hard_link` — nunca copiar os GGUFs.
6. Load-check real (1 token, `-ngl 0`, sem mock) antes de qualquer bateria.
7. Só então rodar `run --type N --model <filtro> --engine llama-cuda`.
8. **Hill-climb de inferência (`inference-optimisation`) — somente APÓS passo 7 com placar aceito (NUNCA após o download).**
   - **Gatilho obrigatório (todas verdadeiras):** load-check OK + placar do passo 7 aceito + `vram_free_mb >= modelo (+ drafter/mmproj) + margem KV` (gate de VRAM em `nvml_guard.rs`) + `.exe` mais novo que `.rs` (`stat`).
   - **Guardas obrigatórias:** 1 job de GPU por vez (`inference-optimisation/scripts/queue.sh` lock em `%TEMP%`), watchdog de memória (`scripts/mem.sh` + `/health`), `require_ac` (Win32 `BatteryStatus`), e registro em `docs/observability/reports/inference_hillclimb/{PLAN.md,THEORY.md,ledger.jsonl}`.
   - **Modo inicial:** **propor em leitura** — calcular o teto com bandwidth medida (`ceiling.py --measure-host-bw`), medir controles intercalados (`ctl/cand/ctl`, mediana ≥6 via `usage`) e propor otimizações ao operador **sem aplicar mudanças permanentes nem publicar `best` sem aprovação** nem passar no gate de contexto cheio.

## Pitfalls

- **Passo 3.** Não corrija metadados editando Rust nem o SQLite: o `model_manifest.json` é relido a cada varredura e é reversível apagando o arquivo.
- **Passo 3.** Não presuma que a pasta do tier define o tier — o classificador usa tamanho e padrão de nome. Declare `tier` no manifest.
- **Passo 4.** Um `sync` que reporta apenas a linha do banco, sem a linha de hard links, é sinal de binário desatualizado; confirme por `stat` antes de acusar o código-fonte.
- **Passo 7.** O `Ctx(k)` do `list` pode ser um default de header e não o contexto real do modelo; verifique o header GGUF antes de usar `Type 5` (ContextPressure).
- **Geral.** O `mmproj` é ignorado como modelo primário e aparece como `mmproj SIM` no modelo pai. Não conte sidecars como modelos distintos.

## References

- **[arena-cli.md](references/arena-cli.md)** — comandos do CLI, schema do `model_manifest.json`, as 5 baterias, hard links e o gate de verificador.
- **[crate-index.md](../souls-code-surgeon/references/crate-index.md)** e **[rust-patterns.md](../souls-code-surgeon/references/rust-patterns.md)** — sem upfront dump, `thiserror v2`, `souls_core::paths` e loop "1º erro primeiro" ao editar `souls_llm_local_arena`.
- **[souls-rust-verification](../souls-rust-verification/SKILL.md)** — validação automatizada e modelagem de exclusão mútua de VRAM.
