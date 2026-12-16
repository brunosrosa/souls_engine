# ADR-039: Taxonomia Semântica (`ModelClass`), Runtime Dual-Engine Gerenciado (`Strata` + `llama.cpp`) e Modelo `Deep` Híbrido (`v0.9.90`)

> **STATUS:** `APPROVED` (Aprovado pelo Arquiteto em 2026-12-15 — Trilha `v0.9.90` / Pré-`v1.0.0`)
> **DATA:** 2026-12-15
> **CRATES & COMPONENTES REGIDOS:** `souls_protocol`, `souls_core`, `souls_memory`, `souls_inference_runtime`, `souls_llm_inventory`, `souls_llm_local_arena`, `souls_model_router`, `souls_server` (API + SPA `templates/`) e `.agents/skills/`
> **RELAÇÃO COM ADRs ANTERIORES:** Emenda e evolui `ADR-004` (Governança VRAM / WDDM), `ADR-007` (Tipos de Benchmark), `ADR-008` (Scoring Multi-Perfil / Pareto), `ADR-034` (Evolutive Harness / Catnap) e `ADR-038` (`D4`, `D12`, `D13`).

---

## 1. Contexto, Diagnóstico da Taxonomia Legada & Evidência Empírica no Silício Real

### 1.1 Três Falhas Estruturais da Numeração Legada (`Tier 0 .. Tier 4`)
A classificação numérica anterior em `souls_llm_local_arena::domain::model::ModelTier` (`Tier 0`, `Tier 0.5`, `Tier 1`, `Tier 2`, `Tier 3`, `Tier 4`) acumulou três desvios conceituais à medida que o catálogo cresceu:
1. **Ordem Numérica Quebrada:** `Tier 0` (135M) ➔ `Tier 0.5` (360M) ➔ `Tier 1` (4B–7B) ➔ `Tier 2` (35B MoE) ➔ `Tier 3` (**256M VLM**) ➔ `Tier 4` (**500M Drafter**). Os níveis 3 e 4 regrediam em porte cognitivo e misturavam capacidade funcional com escala de modelo.
2. **Conflito Interno na Documentação:** O `ADR-004` utilizava `Tier 3` para referenciar modelos em **Nuvem**, enquanto o `Local Arena` utilizava `Tier 3` para **Visão Multimodal** local.
3. **Mistura de Dimensões Ortogonais:** Visão (`--mmproj`), Drafters (`-md` / `DFlash` / `MTP`), Embeddings (`--embedding`) e Áudio (`Whisper`/`VAD`/`TTS`) não são degraus cognitivos de LLM — são **modalidades** do próprio modelo ou **plugins/órgãos especialistas** acoplados. Além disso, modelos multimodais existem simultaneamente em múltiplos degraus (`SmolVLM2-256M`, `Qwen2.5-VL-3B` e `Qwen4-35B-A3B`).

### 1.2 Descoberta Empírica no Silício Real: `Qwen4-35B-A3B` em Hardware Turing 6 GB + DDR4
Em `2026-12-15`, após análise de arquitetura esparsa MoE + PLE (*Per-Layer Embeddings* / Engram `20B`) + atenção híbrida 3+1 (*Gated DeltaNet* + *Qwen Sparse Attention*), conduziu-se um ensaio controlado **head-to-head** na Máquina de Referência Homologada (**Intel Core i9-9980HK 8C/16T AVX2**, **32 GB DDR4-2667** a `~20,4 GB/s` medidos, **NVIDIA GeForce RTX 2060m 6 GB GDDR6 `sm_75`** a `128,19 GB/s` medidos / teto útil WDDM `5.294 MiB`, **PCIe 3.0 x8** e **Samsung PM981 NVMe Gen3** em NTFS `C:`):

- **Modelo avaliado:** `SC117/Qwen4-35B-A3B-abliterated-GSQ-RCO-GGUF` (`IQ3_XXS`, `15.537.914.144` bytes / `14,47 GiB`, `3,25 bpw`, MTP `blk.40` embutido) + tabela compartilhada `ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF` (`ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf`, `21.760.487.616` bytes / `20,27 GiB`, vinculada por hard link NTFS de 0 bytes como `-00002-of-00002.gguf`).
- **Regime de execução (`reused=0`, `-c 32768`, `6` threads CPU, `KV int8/q8_0`, 0% experts em disco):**

| Métrica Medida a Frio (`reused=0`) | `llama.cpp` b12969 (`--n-cpu-moe 40`, sem MTP) | `Strata v0.2.32` (`0.1.81 CUDA 13`, `STRATA_BF16_TC=1`, `HEADROOM=3`, `--mtp on`) | Ganho / Veredito |
| :--- | :---: | :---: | :--- |
| **VRAM usada** *(teto WDDM `5.294 MiB`)* | `3.609 – 3.688 MiB` (`2.268 MiB` livres) | **`4.823 – 4.876 MiB`** (`1.080 MiB` livres) | Ambos dentro do teto WDDM, sem spillover PCIe. |
| **RAM do processo (`WorkingSet`)** | `15,62 GB` (`6,04 GB` privados) | **`11,82 GB`** (`arena_mib = 11.353`, `3,18 MB` disco total) | Arena residente no Strata zerou page-faults em disco. |
| **Temp. GPU pico / Potência** | `58,0 °C` (`27,4 W`) | **`58,9 °C`** (`38,9 – 49,3 W`) | `23 °C` abaixo do throttling (`82 °C`). |
| **Decode curto a frio (mediana 3×)** | `9,28 tok/s` *(8,52 / 9,28 / 9,49)* | **`25,3 tok/s`** *(24,3 / 26,0 / 25,3)* | **Strata `2,73×` mais rápido** (`65%–72%` hit rate de cache de experts na VRAM + MTP `40/108`). |
| **TTFT curto (2º+ turno a frio)** | `2,14 s` *(1º turno `117,85 s` por page-fault `mmap`)* | **`2,02 s`** *(1º turno `2,47 s`)* | Arena elimina travamento inicial de ~2 min. |
| **Decode `thinking=low`** | `9,26 tok/s` | **`23,8 tok/s`** | Ambos consumiram `max_tokens=512` dentro de `reasoning` antes da resposta final. |
| **Tool Calling (OpenAI JSON)** | `10,4 tok/s` (**PASS**) | **`20,6 tok/s`** (**PASS**) | `schedule_catnap_slice` 100% válido. |
| **Contexto Médio (`~4,3K` PT-BR + needle)** | Prefill `201,3 tok/s` (`21,3 s`) · Decode `10,29 tok/s` · **PASS** | Prefill **`215,1 tok/s`** (`19,9 s`) · Decode **`21,1 tok/s`** · **PASS** | Recall exato do código em ambos. |
| **Contexto Longo (`~15,1K` PT-BR + needle)** | Prefill `226,8 tok/s` (`66,8 s`) · Decode `9,83 tok/s` · **PASS** | Prefill **`236,9 tok/s`** (`63,9 s`) · Decode **`23,0 tok/s`** · **PASS** | Sustentou `23,0 tok/s` em 15K tokens. |
| **Sensível / Uncensored (Segurança + Exames)** | `9,42 tok/s` (**0% recusa**, PT-BR fluente) | **`23,8 tok/s`** (**0% recusa**, PT-BR fluente) | Adequado para Cerca Local privada (`health`/`finance`). |

### 1.3 Quatro Alertas Empíricos Inegociáveis Capturados no Ensaio
1. **`STRATA_RESIDENT_HEADROOM_GIB` é Crítico em 32 GB RAM:** No padrão (`ENGINE_RAM_RESERVE_GIB = 10.0`), o Strata limitou a arena a `7.301 MiB`, deixando `~35%` dos experts (`file_blobs: 105` vs `ram_blobs: 198`) em leitura de disco. Com `STRATA_RESIDENT_HEADROOM_GIB=3`, subiu para `11.353 MiB` (`3,18 MB` totais de disco na bateria inteira) — exigindo **gate obrigatório de `ram_free >= 14.000 MiB`** antes da subida.
2. **Armadilha de Cold Page-Fault `mmap` no `llama.cpp`:** Sob `-ngl 99 --n-cpu-moe 40 --lazy-mode auto`, o 1º turno após carga paginou `~12 GB` do NVMe sob demanda (`TTFT = 117,85 s`).
3. **Armadilha de VRAM & MTP no `llama.cpp` b12969:** `--n-cpu-moe 36` elevou VRAM para `5.623 MiB` (`333 MiB` livres), disparando spillover PCIe (`3,25–7,41 tok/s`); `--spec-type draft-mtp` com `--n-cpu-moe 40` aceitou `31,7%` e piorou o decode para `6,06–6,50 tok/s`. Em `llama.cpp`, o perfil vencedor é sem MTP (`9,28–10,40 tok/s`).
4. **Orçamento de Tokens com `thinking` Ligado:** Com `reasoning_effort != off` no Qwen4, `max_tokens < 1024` arrisca exaustão dentro do traço `reasoning` deixando `content` vazio. Chamadas com raciocínio ativo exigem `min_max_tokens >= 2048` (ou `reasoning_effort = "off"` para extrações curtas).

---

## 2. Decisões Arquiteturais e de Produto (`D1`–`D7`)

### D1 — Escada Cognitiva Semântica (`ModelClass`) com Compatibilidade Retroativa
Fica formalmente instituída a taxonomia **`ModelClass`** em substituição conceitual aos números quebrados de `ModelTier`, mantendo ordem estritamente crescente de porte cognitivo, autonomia e custo físico:

| Nível | Código (`class`) | Nome de Produto (UI/Docs) | Pasta Canônica (`llm_local_models/`) | Envelope Físico & Limite | Papel para Agentes & Humano | Aliases Legados (`parse`) |
| :---: | :--- | :--- | :--- | :--- | :--- | :--- |
| **1** | `pulse` | **Pulso** *(Triagem & Sonda)* | `01_pulse/` | `≤ 1B` (`ONNX`/`GGUF`) · **CPU AVX2 · `0 MB VRAM` · `< 50 ms`** | Classificação de intenção, sanitização, cálculo de incerteza/entropia sem acordar a GPU. | `0`, `0.5`, `tier0`, `tier05` |
| **2** | `utility` | **Utilitário** *(Cadência Estrutural)* | `02_utility/` | `1B – 2.5B` · **CPU AVX2 ou GPU leve (`< 1,5 GB`) · `50–100+ tok/s`** | Tarefas determinísticas em rajada (`BurstQuotaGuard`: títulos, compressão, aprovações, Kanban, MinionS, auto-fix `rustc`). Coexiste em CPU enquanto `Live` usa a GPU. | *(subconjunto ≤2.5B do antigo `1`)* |
| **3** | `live` | **Ao Vivo** *(Motor Padrão / Subagente)* | `03_live/` | `3B – 8B` (teto residente em VRAM) · **100% dGPU · `25–55 tok/s`** | Default *on-the-fly*: chat ágil ao vivo e subagentes autônomos (`ToolCapableGate`) executando sessões estruturadas e tarefas atômicas com *handover*. | `1`, `tier1`, `core` |
| **4** | `deep` | **Profundo** *(Híbrido & Background)* | `04_deep/` | `14B – 40B+` (MoE esparso) · **Híbrido VRAM+RAM+NVMe (`Strata`/`llama.cpp`) · `32K–128K ctx`** | Teto cognitivo local (dimensionado caso a caso por máquina). Catnap, Cerca Local (`finance`/`wealth`, LLM Wiki), Dossiês 360° e Árbitro MoA. **Exclusivo na GPU.** | `2`, `tier2` |
| **5** | `frontier` | **Fronteira** *(Nuvem / Cloud Arena)* | *(catálogo remoto)* | **API Remota · `60–150+ tok/s` · `200K–1M ctx`** | Complexidade máxima multi-crate, volume público massivo e fallback térmico automático (`Φ = +∞`). | `cloud`, `tier3_cloud` |

- **Regra de Migração Dual:** Durante a transição, `ModelClass::parse` aceita códigos novos e legados (`0..4`), e o `scanner.rs` descobre modelos tanto em `01_pulse..04_deep` + `plugins/` quanto nas pastas legadas `tier_0_bootstrap..tier_4_speculative_draft` (sem quebrar instalações existentes).

### D2 — Multimodalidade como Capacidade (`modalities`) & Plugins (`attachments`, `plugins/`)
1. **Multimodal NÃO é um degrau da escada:** Todo modelo em qualquer classe (`Pulse`, `Utility`, `Live`, `Deep`, `Frontier`) declara `modalities: ["text"]` ou `["text", "vision"]`. Quando exigir projetor externo (`mmproj`), este reside junto ao modelo e é declarado em `attachments.vision_projector` — **nunca** como modelo primário duplicado.
2. **Aceleradores Especulativos (`plugins/draft/` — antigo `Tier 4`):** Modelos drafter externos (`DFlash`, `DSpark`, `Qwen2.5-0.5B`) tornam-se plugins acopláveis com `attaches_to` e overhead de VRAM declarado. MTP embutido no próprio GGUF (como `blk.40` do Qwen4) é expresso pela capacidade `embedded_mtp`.
3. **Órgãos Sensoriais / Infraestrutura (`plugins/sensors/` — `0 MB VRAM`):** Modelos não-generativos (`embed`, `rerank`, `audio` STT/TTS/VAD e classificadores utilitários) são classificados como módulos de infraestrutura, separados do pool generativo.

### D3 — Contrato `model_manifest.json` v2 (Estático) vs. Vault Evolutivo (Empírico)
O disco guarda apenas o contrato declarativo do modelo (`model_manifest.json` v2, com fallback automático para manifestos v1), enquanto placares empíricos, latências e ratings ELO permanecem isolados no `souls_heuristic_vault.db`.

```json
{
  "schema_version": 2,
  "model_id": "qwen4-35b-a3b-gsq-rco-iq3-xxs-abliterated",
  "class": "deep",
  "legacy_tier": "2",
  "family": "qwen4-moe",
  "parameters": "35B-A3B",
  "quantization": "GSQ-RCO-IQ3_XXS",
  "modalities": ["text", "vision"],
  "capabilities": ["reasoning", "code", "tools", "pt_br", "long_context", "uncensored", "embedded_mtp"],
  "placement": {
    "strategy": "hybrid_vram_ram_nvme",
    "primary_shard": "Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS-abliterated-00001-of-00002.gguf",
    "extra_shards": [
      { "path": "ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf", "role": "ple_ngram", "residency": "nvme_lazy" }
    ],
    "attachments": {
      "vision_projector": null
    }
  },
  "engines": {
    "preferred": "strata-cuda",
    "supported": ["strata-cuda", "llama-cuda"],
    "strata": {
      "family": "qwen4-35b-a3b",
      "model": "GSQ-RCO-IQ3_XXS-abliterated",
      "vision": "off",
      "ple": "q8",
      "set": ["STRATA_BF16_TC=1", "STRATA_RESIDENT_HEADROOM_GIB=3", "pool-workers=6", "vram-reserve-mib=896"]
    },
    "llama_cpp": {
      "args": ["-ngl", "99", "--n-cpu-moe", "40", "--lazy-mode", "auto", "-ctk", "q8_0", "-ctv", "q8_0", "-fa", "on", "-np", "1", "-t", "6"],
      "mtp_recommended": false
    }
  },
  "hardware_envelope": {
    "min_free_vram_mb": 4200,
    "min_free_ram_mb": 14000,
    "exclusive_gpu": true,
    "max_cpu_threads": 6,
    "max_safe_ctx": 65536
  },
  "sampling_profiles": {
    "pt_br_precise": { "temperature": 0.65, "top_p": 0.9, "reasoning_effort": "off" },
    "deep_reasoning": { "temperature": 1.0, "top_p": 0.95, "reasoning_effort": "low", "min_max_tokens": 2048 }
  },
  "known_quirks": [
    "With reasoning_effort != off, max_tokens < 1024 risks truncating inside reasoning trace.",
    "llama.cpp mmap first-turn incurs ~115s cold page-fault; prefer Strata resident arena."
  ]
}
```

- **Suporte Multi-Shard em `scanner.rs` & `hermes_link.rs`:** O scanner passa a ler `placement.primary_shard` e `extra_shards` (além de detectar o padrão `*-00001-of-0000N.gguf` e pastas `ngram/`), indexando apenas **1 modelo primário** no catálogo enquanto `sync_hermes_model_links` mantém hard links NTFS de 0 bytes para o shard primário, `extra_shards` (e respectivos links `-00002-of-0000N.gguf`) e projetores `mmproj`.

### D4 — Runtime Dual-Engine Gerenciado (`llama.cpp` + `Strata` Headless) & Instalação Virgem Universal (`ADR-038 D4`)
1. **Confinamento Canônico (Linhas Vermelhas #1 e #4):** Em instalações gerenciadas pelo Souls Engine (incluindo instalações virgens `v1.0.0`), o **Strata Terminal/CLI** (nunca o Desktop App `.exe`) é instalado de forma headless com **`STRATA_DATA_DIR=<data_dir>/runtime/strata`** e **`STRATA_NO_PATH=1`**, permanecendo 100% dentro do diretório canônico de dados (`souls_core::paths`). A descoberta preserva fallback para `%LOCALAPPDATA%\Strata\terminal\current\bin\strata.cmd` em ambientes pré-existentes.
2. **Elegibilidade & Onboarding 1-Clique (`AGENTS.md §9.2`):** O piso mínimo da `v1.0.0` permanece `16 GB RAM` (`Pulse`/`Utility`/`Live` via `llama.cpp`). Quando o Profiler 2.0 detectar host elegível para `Deep` (**`RAM >= 24 GB`** + **GPU dedicada suportada `>= 6 GB VRAM`** + **`>= 40 GB` livres no volume de modelos**), o painel exibe em linguagem humana a opção **"Ativar Motor Profundo (Strata)"** com download assinado em 1 clique e recomendação opcional do pack `Qwen4-35B-A3B GSQ-RCO-IQ3_XXS` (com opção padrão ou abliterated no Modo Avançado).
3. **Ciclo de Updates & `Engine Canary Gate`:** Atualizações de `Strata` (`strata update --check` / `strata update --yes --stop-model`) e de `llama.cpp` passam obrigatoriamente pelo **`Engine Canary Gate`** (evolução de `evaluate_runtime_ab_qualification` em `souls_llm_inventory`): após atualizar o binário, executa 3 sondas de controle comparando TPS, TTFT, JSON validity e pico de VRAM/temperatura contra o snapshot anterior da tupla `(model_id, engine_type, engine_version, config_hash)`. Regressão `> 5%` de throughput, spillover WDDM ou falha estrutural dispara **`strata components rollback`** (ou restauração do build anterior de `llama.cpp`) automaticamente com registro de alerta.

### D5 — `GpuLeaseController` Multi-Motor & Governança Termodinâmica (`ADR-004`)
O controle exclusivo de GPU (`warm_server.rs`) é generalizado para um **`GpuLeaseController`** coordenando `ActiveGpuOwner::None | LlamaCpp | Strata`:
1. **Exclusão Mútua Estrita:** Antes de iniciar o `Strata`, o controlador executa `evict()` completo do `llama-server` (confirmando liberação de VRAM via NVML/DXGI) e adquire o lock assíncrono de GPU; inversamente, ao retornar a carga interativa `Live`, encerra ou descarrega o `Strata`.
2. **Gate Triplo Pré-Subida para `Deep`:** Só admite `Strata` quando `vram_free_mb >= envelope.min_free_vram_mb` (`4.200–4.400 MiB`), `ram_free_mb >= envelope.min_free_ram_mb` (`14.000 MiB`) e `gpu_temp_c < 75.0°C`.
3. **Headroom Dinâmico & Teto Térmico:** `STRATA_RESIDENT_HEADROOM_GIB` é calculado pela RAM física do host (`3` em `24–32 GB`, `6` em `>= 48 GB`); `pool-workers` é limitado a `4–6` threads em notebooks para evitar aquecimento compartilhado CPU+GPU; `idle_unload` automático (`180–300 s`) devolve VRAM e RAM assim que o trabalho `Deep` termina.
4. **Aplicação Automática de Perfis de Amostragem:** O runtime aplica `sampling_profiles` e `min_max_tokens` do manifesto conforme o tipo de tarefa (`pt_br_precise` vs `deep_reasoning`), eliminando vazamentos de inglês em PT-BR e truncamentos dentro de `reasoning`.

### D6 — `Local Arena` Multi-Motor (`EngineType::StrataCuda`) & Crítico Offline no Evolutive Harness (`ADR-034`)
1. **`EngineType::StrataCuda` (`--engine strata-cuda`):** Integra o Strata às mesmas 5 baterias do `souls_llm_local_arena`, permitindo placar **head-to-head** (`llama-cuda` vs `strata-cuda`) para todo Sparse-MoE `Deep` (como `Qwen4-35B-A3B` e `Inkling-2-Mini`), estendendo a bateria `Type 5` (`ContextPressure`) para `32K/64K` e persistindo `engine_version`, `config_hash`, `hit_rate`, `mtp_acceptance`, `gpu_temp_peak_c` e `verifier_mtime` no Vault.
2. **`Deep` como Crítico Offline no `Cognitive Catnap`:** Quando ocioso em energia AC (`ADR-034`), com `ram_free >= 14 GB` e GPU fria (`<= 62°C`), fatias pesadas do Catnap (`diary_distillation`, `ladybug_reconcile`, `ralph_crystallize`) podem acionar o modelo `Deep` local a custo **`\$0,00`** como *Offline Critic / LLM-as-a-Judge* para diagnosticar falhas de subagentes `Live` (`drift_streak >= 3`), propor fibras **Cordis** reversíveis e cristalizar skills candidatas na quarentena do **Ralph Loop** — mantendo preempção cooperativa `< 1 ms` ao primeiro sinal de uso interativo.

### D7 — Sinergias de Produto (`ADR-038 D12/D13` + UX Dual-Mode)
1. **Cerca Local Privada & LLM Wiki:** Personas `finance` e `wealth` (`requires_strict_privacy: true` / `local_only`) e a curadoria noturna da **LLM Wiki** ganham escalação automática para `Deep` local quando elegível e disponível, mantendo `100%` dos dados sensíveis fora da nuvem.
2. **Conselho `MoA Multi-Modelo Sequencial`:** O modelo `Deep` passa a ser elegível como **Árbitro Final** opcional após pareceres rápidos dos modelos `Live`/`Utility`, respeitando o `GpuLeaseController`.
3. **Superfície Dual-Mode (`local_models.html` / `local_models.js`):**
   - **Modo Simples:** exibe os 5 grupos humanos (**Pulso · Utilitário · Ao Vivo · Profundo · Fronteira**), pílulas claras de capacidade (`Visão`, `Contexto Longo`, `Sem Recusas`) e o botão 1-clique **"Ativar Motor Profundo (Strata)"** quando o computador suportar — zero jargão de protocolo na superfície primária, detalhes técnicos recolhidos em `<details class="lab-drawer">`.
   - **Modo Avançado:** comparador multi-motor (`llama-cuda` vs `strata-cuda`), histórico de `Engine Canary Gate`, controles de atualização/rollback do `Strata` e editor de `hardware_envelope`.

---

## 3. Blast Radius & Plano de Refatoração em 5 Fases Atômicas (`v0.9.90`)

Auditoria de ocorrências de `ModelTier` / `Tier0..4` / `EngineType` realizada em `2026-12-15` revelou **`562` referências em 8 crates** (`souls_server`: 168, `souls_llm_local_arena`: 160, `souls_model_router`: 84, `souls_llm_inventory`: 67, `souls_inference_runtime`: 38, `souls_core`: 21, `souls_protocol`: 21, `souls_memory`: 3) e **`~390` referências na UI** (`local_models.js`: 214, `local_models.html`: 85, demais templates: ~91).

Para obedecer estritamente à **Regra da Crate Única / Onda Transversal (`AGENTS.md §2.1`)**, a implementação após a Fase 0 de documentação segue **5 fases com 1 commit atômico por crate**:
1. **Fase 1 (`souls_protocol` ➔ `souls_llm_inventory` ➔ `souls_llm_local_arena`):** Contratos `ModelClass`/`ModelModality`/`PluginRole`, gerenciador dual de runtime (`Strata` em `<data_dir>/runtime/strata` + `Engine Canary Gate`), scanner multi-shard + `model_manifest.json` v2, `EngineType::StrataCuda` e migrações aditivas do Vault (`souls_arena sync` + baterias reais gravadas no banco).
2. **Fase 2 (`souls_inference_runtime`):** `GpuLeaseController` unificado, `StrataServerManager` headless com gate triplo (`VRAM`/`RAM`/`Temp`), headroom dinâmico, `/metrics` e aplicação de `sampling_profiles`.
3. **Fase 3 (`souls_core` ➔ `souls_model_router`):** Gate de RAM livre + `Deep` Crítico Offline + `Engine Canary Gate` no `Catnap`/`HostResourceGovernor`; roteamento por `ModelClass` + `modalities` e integração `Deep` na Cerca Local (`local_only`), `BurstQuotaGuard` (`Utility`) e `ToolCapableGate` (`Live`).
4. **Fase 4 (`souls_server` + Templates SPA):** Rotas `/api/v1/runtime/strata/*`, Árbitro `Deep` no `moa_local.rs`, e atualização XSS-free (`data-*` + `<details class="lab-drawer">`) de `local_models.{html,js}`, `fleet_strategy.js`, `settings.js`, `subagents.js` e `i18n.js`.
5. **Fase 5 (Validação E2E no Silício Vivo):** `CARGO_INCREMENTAL=0`, `cargo test --workspace`, `cargo test -p souls_server -- --test-threads=1`, alternância ao vivo `Live ➔ Deep ➔ idle_unload ➔ Live` em `:9123`, 1 slice real do Catnap com preempção `< 1 ms` e QA visual Dual-Mode.

---

## 4. Consequências, Riscos e Linhas Vermelhas

- **Positivas:** Elimina a regressão conceitual dos Tiers numéricos; desbloqueia inteligência `35B-A3B` em `21–26 tok/s` `100%` offline para privacidade máxima (`finance`/`wealth`/saúde/Obsidian) e Catnap inteligente a `\$0,00`; mantém piso universal de `16 GB RAM` sem exigir Strata em máquinas menores.
- **Riscos e Mitigações:**
  - *Contenção de RAM em 32 GB durante builds Rust:* Mitigado pelo gate `ram_free >= 14.000 MiB` + `idle_unload` automático.
  - *Regressão de update externo do Strata em Turing `sm_75`:* Mitigado pelo `Engine Canary Gate` com `strata components rollback` automático.
  - *Quebra de compatibilidade com inventários/configs antigos:* Mitigado por aliases legados `0..4`, leitura dual de pastas e `ALTER TABLE` exclusivamente aditivo.
- **Linhas Vermelhas Invioláveis:** Proibido instalar ou abrir o Strata Desktop App no processo do daemon (`Linha Vermelha #1`); proibido espalhar arquivos fora de `<data_dir>` (`Linha Vermelha #4`); proibido manter `llama-server` e `Strata` simultaneamente na VRAM (`ADR-004`).
