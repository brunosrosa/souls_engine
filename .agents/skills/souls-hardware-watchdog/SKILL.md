---
name: souls-hardware-watchdog
description: >-
  Monitora VRAM útil (vram_usable_mb em runtime), temperatura da GPU via NVML e FinOps de silício
  para evitar throttling térmico e spillover PCIe no host local.
  Usar antes de cargas locais pesadas ou ao rotear workers SLM em CPU vs GPU.
  Não usar para edição de código de UI, consultas Obsidian/Google ou tarefas puramente em nuvem.
metadata:
  version: "1.1.0"
  author: "Souls Engine Architecture"
  namespace: "ops"
---

# Souls Hardware Watchdog — Playbook de Governança de Silício

Este playbook rege a observabilidade física em tempo real do hardware bare-metal hospedeiro (NVIDIA GeForce RTX 2060m 6GB e Intel Core i9-9880H).

## 🌡️ LIMITES FÍSICOS INVIOLÁVEIS (ADR-004)
1. **Teto Útil WDDM da VRAM Derivado em Runtime:** O Windows DWM reserva VRAM compartilhada (`config.wddm_reserve_mb`, padrão `850` MB). O teto útil efetivo deve ser sempre lido de `/health.hardware.vram_usable_mb` (`vram_total_mb - config.wddm_reserve_mb`).
2. **Barreira Térmica:** A temperatura de junção da GPU não deve ultrapassar **$78^\circ\text{C}$**.
3. **Spillover PCIe Proibido:** Se a alocação de vídeo ultrapassar o teto útil, o Windows aciona a memória compartilhada via PCIe, derrubando a taxa de 45 tok/s para menos de 1,5 tok/s.

---

## 🛠️ FLUXO OPERACIONAL

### 1. Inspecione a Telemetria com `metrics`
Antes de inicializar subagentes pesados locais ou batches de inferência:
* Invoque `metrics()`.
* **Verificações Críticas:**
  * Se $\text{VRAM}_{\text{livre}} \le 800\text{ MB}$: desvie a tarefa para execução em CPU Host ou Nuvem.
  * Se $T \ge 78^\circ\text{C}$: pause execuções locais para resfriamento passivo.

### 2. Auditoria FinOps com `feedback`
Para inspecionar o histórico de custos acumulados e score $E^3$:
* `feedback(limit=20)`: extrai médias de tokens gerados, tempos até o primeiro token ($TTFT$) e custos agregados.

### 3. Roteamento de Worker SLMs Compactos (CPU AVX2 vs WDDM)
Para tarefas auxiliares locais (ex.: MinionS `google_deep_analyze`, extração JSON, resumos de chunks), NUNCA confie na ordem alfabética de `.gguf` nem force `-ngl > 0` na RTX 2060m sob WDDM:
1. **Filtro Obrigatório de Artefatos:** Exclua modelos auxiliares/não-instruct cujo nome contenha `mmproj`, `-vl-`, `_vl_`, `vision`, `hy-mt`, `embed` ou `rerank`.
2. **Seleção por Faixa Compacta:** Ranqueie primeiro modelos *instruct* entre `250 MB` e `1,8 GB` em ordem crescente de tamanho (ex.: `Qwen2.5-Coder-0.5B-Instruct-Q4_K_M.gguf` — benchmark verificado no host Intel i9 AVX2: carregamento em `170 ms`, geração a `50,5 tok/s`, `0 MB VRAM`).
3. **Execução em CPU AVX2 (`0 MB VRAM`):** Force `ExecutionTarget::CpuAvx2` (`-ngl 0`), limite o prompt de entrada (~`4.500` caracteres) e `max_tokens` (`256`) para evitar explosão de latência.
4. **Timeout e Guarda Semântica:** Envolva a chamada `spawn_blocking` em `tokio::time::timeout` com *fallback* gracioso para síntese determinística Tier 0, e descarte saídas que apenas ecoem placeholders de gramática GBNF (ex.: `"string"`).

## Guardrails Rust & Referências (quando alterar `souls_inference_runtime`)
- **Portabilidade de hardware:** nunca hardcode modelo de GPU ou MB fixo em código de produção; derive sempre `vram_usable_mb` em runtime via `/health.hardware.vram_usable_mb` e probes em `souls_inference_runtime::{nvml, dxgi_probe}`.
- **Fronteira `unsafe`:** todo bloco `unsafe` em `souls_inference_runtime` exige `// SAFETY: <invariante>` na linha imediatamente acima; use `outline`/`symbol` (sem upfront dump).
- Model checking `stateright` de exclusão mútua de VRAM e padrões Rust: [`souls-rust-verification`](../souls-rust-verification/SKILL.md) e [`rust-patterns.md`](../souls-code-surgeon/references/rust-patterns.md).
