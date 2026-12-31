# LESSONS_LEARNED_AND_POSTMORTEM.md — Caderno de Lições Aprendidas, Anti-Patterns & Post-Mortems (v7)

> **ESTATUS DO DOCUMENTO:** CANÔNICO & VINCULANTE (DOCS-AS-GUARDRAILS)  
> **DATA DE CONSOLIDAÇÃO:** 2026-10-12  
> **DISCIPLINA OPERACIONAL:** Agent Self-Learning Loop (`/learn`)

---

## 1. POST-MORTEM: A CORRUPÇÃO DO `config.yaml` DO HERMES AGENT

### 1.1 Contexto & Sintoma
Ao executar o comando `hermes update`, o utilitário acusava a seguinte quebra sintática:
```text
Your settings file (%USERPROFILE%\AppData\Local\hermes\config.yaml) has a formatting error at line 8.
Details: expected <block end>, but found '<block mapping start>'
```

### 1.2 Causa-Raiz Técnica (Root Cause Analysis)
O manipulador de presets do Web Dashboard (`crates/souls_server/src/routes/dashboard.rs`) utilizava substituição ingênua de linhas baseada em casamento de prefixos:
```rust
// ANTI-PATTERN: Substituição de texto cega em arquivo YAML hierárquico
if line.trim_start().starts_with("model:") {
    new_lines.push(format!("model: \"{}\"", target_model));
}
```
No arquivo `config.yaml` do Hermes Agent, a chave `model:` de nível superior não é um escalar puro, mas o início de um bloco mapeado com campos aninhados:
```yaml
model:
  default: meituan/longcat-2.5-preview:free
  provider: nous
  base_url: 'https://inference-api.nousresearch.com/v1'
```
Ao substituir a linha `model:` por `model: "deepseek/deepseek-chat"`, a linha seguinte (`  default: ...`) tornou-se um filho mapeado sob um valor escalar. Em conformidade com a especificação formal do YAML, isso gera erro imediato de gramática (`expected <block end>, but found '<block mapping start>'`).

### 1.3 Solução Implementada & Regra Canônica
1. **Parser Consciente de Contexto:** A rota foi refatorada no commit `e3269f8` para rastrear o estado hierárquico (`inside_top_model`) e atualizar **exclusivamente** o campo `  default:` sob o bloco `model:` raiz, preservando todas as demais chaves e indentação.
2. **Lei Negativa:** É **estritamente proibido** aplicar regex ou `starts_with` em arquivos de configuração YAML/TOML sem parsing estruturado ou rastreamento explícito de blocos.

---

## 2. POST-MORTEM: CONFLITO DE PORTA TCP (WSAEADDRINUSE) E PROCESSOS ZUMBIS

### 2.1 Contexto & Sintoma
Ao tentar abrir uma segunda instância do `souls_server.exe` ou `souls_engine.exe` enquanto outro processo já ocupava a porta `127.0.0.1:9123`, o `TcpListener::bind` retornava erro fatal de sistema operacional (`os error 10048`), causando saída abrupta com `ExitCode(1)`.

### 2.2 Solução Bare-Metal: Single-Instance Probe & PID Tracking
No commit `1163afb`:
1. **Sonda de Saúde HTTP Imediata:** Diante do erro de bind, o processo emite um ping assíncrono para `http://127.0.0.1:9123/health` (timeout de 800ms).
   - Se responder **200 OK Saudável**: O processo reconhece que o Souls Engine já está operando normalmente, exibe mensagem clara ao usuário e encerra a execução redundante com **código 0 (sucesso limpo)**, evitando janelas de erro no Windows.
   - Se não responder (processo travado/órfão): O processo emite alerta preciso informando que a porta está ocupada por um processo zumbi e instrui o uso de `stop_souls.bat`.
2. **Rastreamento de Ciclo de Vida via PID:** Gravação determinística de `souls_server.pid` no diretório `.souls_data` durante a inicialização e exclusão atômica no graceful shutdown.
3. **Purga em Lote:** O script `stop_souls.bat` finaliza concorrentemente instâncias de `souls_server` e `souls_engine`.

---

## 3. APRENDIZADO: A DUPLA IDENTIDADE DE BINÁRIOS NATIVOS NO RUST CARGO

### 3.1 Contexto
O usuário solicitou um executável com a identidade direta `souls_engine.exe`, enquanto a crate executável canônica do workspace foi nomeada historicamente como `souls_server` (em aderência à Linha Vermelha 1 do `AGENTS.md` como daemon headless).

### 3.2 Solução de Engenharia & Build Release
1. Duplicação de targets `[[bin]]` com o mesmo `src/main.rs` em um único `Cargo.toml` gera warning de manifesto no compilador (`file found to be present in multiple build targets`).
2. Para manter **0 warnings no Cargo**, preservamos o binário canônico `souls_server` e construímos a esteira de publicação em `tools/build_souls_release.ps1`, que compila em modo `--release` otimizado (MSVC x86_64, AVX2, LTO) e gera simultaneamente:
   - `target\release\souls_server.exe` (34.9 MB)
   - `target\release\souls_engine.exe` (34.9 MB)
3. O launcher de bandeja (`tools/souls_launcher.ps1`) e o script `start_souls.bat` foram programados para priorizar o executável de release `souls_engine.exe` caso exista, com fallback transparente para o modo debug.

---

## 4. APRENDIZADO: RESTRIÇÕES DE PRIVILÉGIOS NO `hermes update` SOB WINDOWS 11

### 4.1 Contexto
Ao rodar `hermes update`, pacotes binários dentro de `%LOCALAPPDATA%\hermes\tools\` (como `ffmpeg-9.0.1-win32-x64`) podem falhar ao serem renomeados para `.previous-*` com `[WinError 5] Acesso negado`.

### 4.2 Causa & Procedimento
1. O Windows 11 bloqueia renomeações atômicas de pastas se houver processos em segundo plano com handles de DLL ou arquivo abertos (ex: áudio do Hermes ou terminal em execução).
2. O comando `hermes update` deve ser executado obrigatoriamente a partir de um terminal **PowerShell com privilégios de Administrador**, com os gateways do Hermes previamente pausados (`hermes gateway stop`).

---

## 5. POST-MORTEM: CLASSIFICAÇÃO DE PARÂMETROS, ARQUITETURAS MoE E ANCORAGEM FLEXBOX

### 5.1 Contexto & Sintoma (Sessão Model Hub)
1. **Falso Positivo em Modelos MoE:** Um modelo com identificador `35B-A3B` foi incorretamente rotulado como `⚡ Sweet Spot dGPU (100% VRAM)` no explorador do Hugging Face.
2. **Desalinhamento Vertical de Cards Flexbox:** A introdução do badge `✓ INSTALADO` no canto superior direito empurrou os elementos do lado esquerdo para baixo em 12px.
3. **Equívoco de Teto de KV Cache:** Exibição inicial de 32k tokens de contexto sem considerar que modelos 7B em Q4_K_M deixam apenas ~920 MB de VRAM livre, estourando a VRAM em KV cache FP16.

### 5.2 Causa-Raiz Técnica
1. **Parsing por Substring Ingênua:** O teste utilizava `.includes('3b')`, que casava com o `"3b"` do sufixo de parâmetros ativos `"a3b"` dentro de `"35b-a3b"`, ignorando que o modelo tem 35 bilhões de parâmetros totais em disco (~20 GB).
2. **Quebra de Fluxo em Contêiner Flex:** O elemento wrapper `<span id="curated-badge-installed-...">` permaneceu como filho inline no fluxo de um container flex (`flex-direction: column; gap: 12px;`), ativando o espaçamento vertical mesmo com o badge interno posicionado como absoluto.
3. **Cálculo Teórico Desacoplado da dGPU:** Em modelos de 7B/8B, o KV cache FP16 em 32k demanda ~1.88 GB. Sem quantização de KV cache (`Q4_0`), o spillover PCIe colapsa a inferência.

### 5.3 Solução Implementada & Regras Canônicas
1. **Parser Regex com Fronteiras e Detecção MoE:**
   - Detecção explícita de notações MoE `(\d+)b-a(\d+)b` e `(\d+)x(\d+)b`. Modelos MoE como `35B-A3B` são atribuídos ao **Tier 2 (CPU Host AVX2 / 32 GB RAM)** com badge de aviso.
   - Modelos densos usam regex estrito `\b(\d+)b\b`. Apenas modelos $\le 4\text{B}$ recebem o selo `Sweet Spot dGPU`.
2. **Âncoras Absolutas Fora de Fluxo:** Todo elemento de canto superior em card flexbox deve residir em um container com `position: absolute; pointer-events: none;` (`.installed-badge-anchor`), garantindo impacto zero no alinhamento vertical dos filhos do flex.
3. **Partição Explícita de VRAM:** A telemetria física expõe explicitamente `Teto Pesos: ~3.8 GB (Q4_K_M)` e `Margem KV Cache: ~1.3 GB`, com teto seguro para 7B calibrado em `16.384 tokens (até 32k c/ KV Q4)`.

---

## 6. POST-MORTEM & APRENDIZADOS: AUDITORIA CROSS-TAB, PARIDADE ADR-009 E CURADORIA DINÂMICA (v0.9.1)

### 6.1 Contexto & Sintomas Identificados
1. **Desalinhamento de Perfis Cognitivos na Cloud Arena e Settings:** A Cloud Arena expunha apenas 6 perfis estáticos enquanto a governança ADR-009 exige 9 perfis (`executive`, `coding`, `agentic`, `reasoning`, `fast`, `design`, `research`, `security`, `curation`), além de perfis built-in em `souls_server::profiles` usando IDs legados (`web_researcher`, `memory_curator`, `security_auditor`) que falhavam quando o catálogo era reidratado parcialmente.
2. **Estagnação de Curadoria e Falsos "Instalado" no Model Hub:** "O Trio Recomendado" apenas apontava modelos já baixados sem sugerir o próximo upgrade compatível; "Melhores Escolhas por Função" dependia de metadados estáticos sem fusão com novidades ao vivo do Hugging Face; e a marcação `Instalado` verificava apenas a família/repositório, exibindo `⚡ Usar` mesmo para quantizações (`Q6_K`, `Q8_0`) que não estavam em disco.
3. **KPIs Fictícios e Stubs em Abas Secundárias:** O Cockpit Pulse e algumas sub-abas de Settings exibiam métricas estáticas (`$14.20 USD`, `142 fatos`, `88.4%`) ou botões simuladores desconectados da telemetria bare-metal real, além de controles sem feedback tátil de sincronização (`Atualizar`).

### 6.2 Causa-Raiz Técnica
1. **Identificadores Divergentes entre Crates & Frontend:** Ausência de contrato único de IDs dos 9 perfis entre `souls_llm_cloud_arena`, `souls_server::profiles` e o router matrix da UI.
2. **Casamento Frouxo de Artefatos GGUF:** O estado `is_installed` comparava nomes de modelo/família em vez do arquivo GGUF e da quantização exata selecionada no dropdown; as estimativas de throughput usavam constantes fixas em vez de cálculo físico por largura de banda de memória.
3. **Resquícios de Protótipo na Camada de Telemetria:** Handlers de resumo retornavam literais de fallback mesmo quando SQLite STRICT WAL, LadybugDB, Obsidian e NVML já forneciam contagens reais.

### 6.3 Solução Implementada & Regras Canônicas
1. **Paridade Estrita dos 9 Perfis ADR-009:** Unificação canônica de `executive`, `coding`, `agentic`, `reasoning`, `fast`, `design`, `research`, `security` e `curation` em todo o stack (`souls_llm_cloud_arena`, `souls_server::profiles`, Router Matrix e filtros da Cloud Arena), com ranking multiobjetivo dinâmico na Fronteira de Pareto e reidratação individual de perfis faltantes.
2. **Model Hub Evolutivo, Híbrido & Físico:** Implementação do Trio Recomendado em **Modo Evolutivo** (campeão local + próximo upgrade compatível com o teto VRAM da GPU), catálogo híbrido (curados + HF live/trending), detecção estrita `is_installed` por variante de quantização (alternando dinamicamente `⚡ Usar` vs `⬇ Baixar`), estimativa física de TPS por largura de banda e Explorer HF unificado com autocomplete (`250 ms` debounce).
3. **Telemetria 100% Real & Feedback Visual Zero-Atrito:** Substituição integral dos stubs em `/api/v1/system/pulse` e Settings por métricas auditáveis em 4 pilares (SQLite STRICT, LadybugDB, Obsidian e NVML), com formatação concisa de hardware (`Estável (XX°C • X.X/X.X GB)`) e trava visual anti-duplo clique com pulso de confirmação no botão `Atualizar`.

---

## 7. POST-MORTEM & APRENDIZADOS: SMOKE TEST AO VIVO DO MINIONS, SUBPROCESSOS ZUMBIS NO WINDOWS E PULSO MULTI-CADÊNCIA (v0.9.2.1)

### 7.1 Contexto & Sintomas Identificados
Durante o teste ao vivo (*live smoke test*) de `POST /api/v1/google/analyze/minions` no daemon real `souls_engine.exe` (`127.0.0.1:9123`) sobre um documento real de ~33 KB:
1. **Travamento >60s e Processo Zumbi (`PID 24532`):** O modo `"auto"` estourou timeout de cliente HTTP sem encerrar o filho `llama-completion.exe`, deixando um processo órfão com `Threads: {}` ativo no Windows.
2. **Economia de Tokens `0%` no Modo Determinístico:** O modo `"fast_deterministic"` retornou `savings_pct = 0.0` porque todo o corpus de 33 KB foi tratado como um único chunk.
3. **Condição de Corrida em Testes Paralelos:** `cargo test -p souls_server` apresentou flakiness pontual em testes que mutam `SOULS_HERMES_CONFIG_PATH` concorrentemente.

### 7.2 Causa-Raiz Técnica
1. **Subprocesso Bloqueante Sem Drenagem nem Kill:** `Tier1GenerativeEngine::execute_model_pass` (`souls_inference_runtime`) usava `cmd.output()` sem timeout nem limpeza do processo filho.
2. **Seleção Alfabética de GGUF + Contenção WDDM:** `resolve_local_minions_model()` selecionava o primeiro `.gguf` alfabeticamente (`Arch-Function-Chat-3B-Q5_K_M.gguf`) e o despachava com `-ngl 33` na RTX 2060m sob WDDM, travando a inicialização CUDA; além disso, modelos pequenos podem ecoar placeholders de gramática GBNF (`"string"`).
3. **Quebra Ingênua de Parágrafos:** `chunk_document` (`souls_core::research::chunker`) dividia exclusivamente por `"\n\n"`, falhando em textos densos separados apenas por `\n` simples.

### 7.3 Solução Implementada & Evidências Verificadas no Host Real
1. **Subprocessos Acotados e Imunes a Deadlock (commit `77d5fc5`):** `llama-completion.exe` passou a ser iniciado com `Stdio::null()` em `stdin`, thread OS dedicada drenando `stdout`, polling `try_wait()` sob `SOULS_LLAMA_TIMEOUT_SECS` e `child.kill()` + `child.wait()` obrigatórios no vencimento.
2. **Worker SLMs Compactos em CPU AVX2 (`0 MB VRAM`) (commit `7e65cb1`):** Filtro explícito de `mmproj`/`vl`/`vision`/`hy-mt`/`embed`/`rerank`, ranqueamento menor-primeiro na faixa `250 MB–1,8 GB` e execução em `CpuAvx2` (`-ngl 0`). Benchmark real no Intel i9-9880H com `Qwen2.5-Coder-0.5B-Instruct-Q4_K_M.gguf`: carga em `170 ms`, geração a `50,5 tok/s`, análise MinionS completa em `8.596 ms` com `0 MB VRAM` e proteção contra eco GBNF (`"string"`).
3. **Janela Deslizante para Corpus Denso (commit `090ba13`):** Subdivisão automática de blocos `>350` palavras em janelas de `300` palavras (`overlap` de `50`). No mesmo documento de 33 KB, o resultado saltou de `1` chunk / `0%` para `17` chunks / `85,9%` de economia em `5 ms` (e cache SHA-256 em `<1 ms`).
4. **Arquitetura de Pulso Multi-Cadência & SemVer 2.0 (commits `ce122d6`, `b41ef7b`, `193fcb0`):** Padronização de heartbeat base de 5 min com multiplicadores (`1x`/`2x`/`3x`), *backoff* isolado por monitor, **Quiet Hours configurável e desligável**, auditoria pré-spec de APIs externas (evitando Jules descontinuado e bloqueando Keep/Chat em `@gmail.com`) e versão SemVer 2.0 `0.9.2+1` no Cargo.

---

## 8. POST-MORTEM & APRENDIZADOS: VALIDAÇÃO ESTÁTICA EM CLIENTES MCP ESTRITOS (`tool_dispatch`), EXTIRPAÇÃO DE MOCKS EM INFERÊNCIA E RESOLUÇÃO DINÂMICA DO LLAMA.CPP (v0.9.2+3)

### 8.1 Contexto & Sintomas Identificados
1. **Bloqueio de Ferramentas Nível 1 no Cliente Hermes Agent:** O runtime Python do Hermes Agent valida o nome da tool a ser chamada contra a lista recebida estaticamente no handshake inicial do protocolo MCP. Como apenas 7 tools estavam no Boot Level 0 (para poupar contexto), qualquer tentativa do Hermes de chamar diretamente ferramentas descobertas via `tool_search` (ex: `google_gmail`, `semantic_search`) era barrada prematuramente no validador do cliente antes de atingir o servidor Axum.
2. **Resíduo de Mock Sintético em `/v1/chat/completions`:** Durante auditoria de chamadas locais, identificou-se que o gateway de completions ainda continha uma string de teste sintética (`"[LLAMA UPSTREAM GGML] Response generated with KV Cache..."`) retornada quando o binário local não respondia a tempo ou em caminhos de fallback.
3. **Múltiplas Versões de `llama.cpp` e Resolução Rígida:** O Hermes Agent baixa ferramentas em `%LOCALAPPDATA%\hermes\tools\` gerando múltiplas pastas (`llamacpp-cuda-10362-win32-x64`, `llamacpp-cuda-10679-win32-x64`, `llamacpp-cuda-11370-win32-x64`). O Souls Engine apontava para caminhos rígidos ou incompletos, correndo o risco de usar binários desatualizados ou não encontrar `llama-server.exe`.

### 8.2 Causa-Raiz Técnica
1. **Falta de Primitiva de Despacho Genérico no Nível 0:** A revelação progressiva funcionava perfeitamente para servidores e clientes com invocação dinâmica pura (ex: via HTTP REST ou MCP com validação relaxada), mas quebrava clientes estritos de IA que usam enums fechados baseados no primeiro `tools/list`.
2. **Timeout Curto (20s) vs Carga Fria CUDA em Mobile dGPU:** Em notebooks com GPU móvel (RTX 2060m), cold boot de modelos GGUF de 3-4 GB via CLI leva de 25 a 30 segundos. O timeout antigo de 20s forçava o kill do processo e ativava o fallback de mock que havia sido deixado no protótipo.
3. **Ausência de Scanner de Builds Semânticos:** Não havia função para escanear a pasta de tools do Hermes, ordenar as builds numericamente por sufixo e selecionar sempre a versão mais recente e estável com suporte CUDA.

### 8.3 Solução Implementada & Regras Canônicas
1. **Meta-Ferramenta `tool_dispatch` / `dispatch` no Boot Level 0 (commit `v0.9.2+3`):** Exposição permanente no handshake MCP inicial (elevando o Boot Level 0 para 8 ferramentas canônicas). Clientes estritos como o Hermes Agent agora executam chamadas como `tool_dispatch(tool="google_gmail", arguments={...})` sem gastar ~20k tokens de esquemas estáticos, com trava de recursão `-32602` e contenção ReFS.
2. **Extirpação Absoluta de Mocks em Produção (`AGENTS.md` Linha Zero):** Remoção total de respostas simuladas no caminho de geração de release. Fixtures de teste foram isoladas via detecção estrita de ambiente de testes (`SOULS_TEST_MODE` / caminhos `target\debug\deps\`). Em produção, a inferência é 100% física no silício (RTX 2060m / CPU AVX2) ou encaminhada ao `llama-server` upstream na porta 8080.
3. **Resolução Dinâmica da Build Mais Recente de `llama.cpp`:** Implementação de `resolve_latest_llamacpp_binary(bin_name)` em `souls_inference_runtime`, parseando os números de build como inteiros (`11370` > `10679` > `10362`) e selecionando dinamicamente os binários mais modernos (`llama-server.exe`, `llama-completion.exe`, `llama-cli.exe`, `llama-bench.exe`).
4. **Verificação Real em Hardware RTX 2060m:** Teste ao vivo de `/v1/chat/completions` executado com sucesso sobre `tier1_qwen_coder_gpu` (`Qwen2.5-Coder-3B-Instruct`), gerando inferência real via CUDA com saída confirmada no daemon de produção.

---

## 9. POST-MORTEM & APRENDIZADOS: ALFÂNDEGA MULTIMODAL GRAU S/S+, PROVISIONAMENTO PT-BR REAL & CIRURGIA MULTI-PERFIL HERMES (v0.9.3)

### 9.1 Contexto & Sintomas Identificados (Auditorias Round 1 & Round 2)
Durante a homologação cruzada da `v0.9.3` contra o cliente Python real do Hermes Desktop e o host Windows 11, duas rodadas de auditoria ("Alfândega Grau S/S+") revelaram seis armadilhas sutis que testes unitários isolados com *mocks* não capturavam:
1. **Descompasso de Contrato `response_format="text"`:** O cliente de transcrição em nuvem do Hermes (`transcription_cloud.py`, modelo `whisper-1`) envia `response_format="text"` e espera `text/plain` puro, enquanto `/v1/audio/transcriptions` devolvia sempre JSON.
2. **Cirurgia Destrutiva ou Incompleta de YAML no Hermes:** Reescritas ingênuas ameaçavam apagar sub-blocos irmãos (`stt.local.model: base`, `tts.elevenlabs`), e os sub-perfis ativos em `%LOCALAPPDATA%\hermes\profiles\*\config.yaml` (`financas`, `hiperfocos`, `saude`) ficavam fora da sincronização inicial do perfil raiz.
3. **Falso Positivo de `whisper_ready` & Alucinação Cross-Language:** O probe inicial considerava `whisper_ready = true` apenas pela presença do pacote Python `faster_whisper` sem pesos em disco; além disso, o fallback `Select-Object -First 1` em `[SpeechRecognitionEngine]::InstalledRecognizers()` aplicava o reconhecedor `MS-1033-80-DESK (en-US)` sobre áudio em português, gerando alucinações em inglês.
4. **Cópia Órfã de VLM Vencendo Diretório com `mmproj`:** O resolvedor de `Qwen2.5-VL-3B-Instruct-Q4_K_M.gguf` escolhia uma cópia sem projetor `mmproj*.gguf` em `%LOCALAPPDATA%\hermes\models` antes do diretório completo em `tier_3_multimodal_vision\qwen2-5-vl-3b-instruct-q4-k-m\`, além de `execute_vlm_subprocess` usar `std::env::temp_dir()` (desvio da Red Line 4).
5. **Disparo Espúrio de VLM em `mode=auto` sem Prompt:** Chamadas `/api/v1/vision/snapshot` e `ui_snapshot` com `mode="auto"` e sem `prompt` podiam tentar escalonar para `llama-mtmd-cli` sem pergunta visual explícita.
6. **PowerShell UIA sem `-STA` & Versão SSR Antiga:** Capturas UIA fora de *Single-Threaded Apartment* retornavam árvores vazias em janelas modernas, e o SSR de `topbar.html` ainda exibia `(v0.9.0)`.

### 9.2 Solução Implementada & Regras Canônicas Permanentes
1. **Wire Compatibility & Cirurgia Multi-Perfil Hermes (`routes/audio.rs`):** `parse_multipart_form_data` e `AudioTranscribeJsonRequest` agora honram `response_format="text"` retornando `text/plain; charset=utf-8`; `rewrite_voice_section` e `sync_single_voice_yaml_file` preservam chaves irmãs, desarmam `use_gateway: false`, geram `.yaml.bak` e sincronizam perfil raiz + todos os sub-perfis (`default`, `financas`, `hiperfocos`, `saude`).
2. **Veracidade de Pesos + Provisionamento PT-BR em 1 Clique & Pós-Instalação (`souls_core::audio`, `tools/install_souls.ps1`):** `whisper_ready` exige `faster_whisper_py.is_some() && faster_whisper_model.is_some()` (reportando `"faster_whisper_needs_download"` enquanto faltam pesos). Criado `provision_local_faster_whisper_model()` baixando `Systran/faster-whisper-base` (`141,04 MB`, CPU `int8`, `0 MB VRAM`) via `huggingface_hub` para `.souls_data/models/audio/faster-whisper-base`; removido o fallback cross-language no Windows Speech.
3. **Prioridade `mmproj` Irmão, Guardião `mode=auto` & Red Line 4 (`vision_ephemeral.rs`, `routes/vision.rs`, `tools_multimodal.rs`):** Seleção prioriza GGUFs acompanhados de `mmproj*.gguf`, arquivos temporários permanecem estritamente sob `Z:\souls_engine\.souls_data\vision_snapshots`, e `VisualAnalysisMode::Auto` sem `prompt` degrada determinísticamente para `DeterministicSomOnly` (`0 MB VRAM`).
4. **UIA `-STA` & Evidência Real E2E:** `capture_live_windows_ax_tree` executa `powershell -NoProfile -STA`; em homologação real após rebuild (`161.943.040 bytes`), o ciclo `/v1/audio/speech` (`edge_tts_neural_pt_br`) → `/v1/audio/transcriptions` (`faster_whisper_cpu`, `language=pt`, `response_format=text`) transcreveu fielmente em português na CPU sem consumir VRAM.

---

## 10. POST-MORTEM & APRENDIZADOS: SYSTRAY STATE MACHINE, SYNC SEGURO DE SKILLS & HIGIENE DE TARGET REFS (`0.9.4+3`)

### 10.1 Contexto & Sintomas Identificados
1. **Systray preso em `"Iniciando servidor..."`:** Mesmo com o daemon respondendo `/health = healthy`, o companion permanecia em cinza com texto fixo de inicialização e rótulo legado `"v7"`.
2. **Overwrite Silencioso de Skills no Sync:** `tools/sync_skills.ps1` sobrescrevia `SKILL.md` em `%LOCALAPPDATA%\hermes\skills\souls-engine\` sem comparar hashes, apagando diretivas operacionais locais aprendidas em sessão.
3. **Esgotamento Súbito do Dev Drive `Z:\` em Testes Workspace:** `cargo test --workspace` falhou no linker `rust-lld` com `no space on device` ao atingir `0,00 GB` livres nos 80 GB da unidade `Z:\`.

### 10.2 Causa-Raiz & Soluções Permanentes
1. **Systray (`tools/souls_launcher.ps1` + `GET /health`):** O timer consultava `/api/v1/telemetry` (~80 KB, ~889 ms) sob timeout de `450 ms`, falhando em 100% dos ticks e caindo no ramo de texto fixo (`Iniciando servidor...`), agravado por `$ErrorActionPreference = "SilentlyContinue"`. Migrado para `GET /health` leve com timeout `1500 ms`, máquina de estados explícita (`stopped`/`starting`/`error`/`running`), tooltip truncado a `<= 63` chars derivado do runtime (`/health.version` e `vram_usable_mb`) e log rotativo em `Z:\souls_engine\.souls_data\logs\souls_launcher.log`.
2. **Sync Protegido por Hash (`tools/sync_skills.ps1`):** Introduzido manifesto `.souls_sync_manifest.json` (SHA-256 normalizado em LF). Em modo padrão, arquivos divergentes localmente são pulados (`[PRESERVED LOCAL EDIT]`); com `-Force`, salva `.bak` e preserva blocos `<!-- LOCAL_DIRECTIVES_START --> ... <!-- LOCAL_DIRECTIVES_END -->`, mantendo pastas extras e `quarantine/` intocadas.
3. **Expurgo de Artefatos Antigos no Target:** `target\x86_64-pc-windows-msvc\debug\deps` acumulava `33,76 GB` em 6.118 arquivos de builds anteriores; limpeza direcionada pré-release liberou mais de `34 GB` sem tocar em `.souls_data\` nem no código-fonte.

---

## 11. POST-MORTEM & APRENDIZADOS: FROTA UNIFICADA, SELF-MOA LOCAL, FILTRO COPILOT & ALFÂNDEGA WAVE 4 (`v0.9.8+3`)

### 11.1 Armadilhas Descobertas na Validação ao Vivo & Regras Permanentes
1. **Espelho Silencioso de `env:GITHUB_TOKEN` em `auth.json` (`profiles.rs`):** Mesmo após remover a leitura direta de `GITHUB_TOKEN` do `.env`, o Hermes Desktop espelha a variável para `auth.json -> credential_pool.copilot[]` com `source: "env:GITHUB_TOKEN"` e `label: "GITHUB_TOKEN"`, gerando pílula falsa `Copilot` em Provedores Conectados.
   - **Regra:** Filtre entradas de `credential_pool.copilot` cujo `source` ou `label` seja `GITHUB_TOKEN` (case-insensitive) ou `disabled == true`, aceitando apenas tokens dedicados/OAuth do Copilot.
2. **Cold-Start, Ordem `[system, user]` no Agregador MoA & `reasoning_content` (`moa_local.rs`):** Chamadas reais a `souls/moa:self_moa_fast` expuseram três falhas que testes com mock HTTP não capturaram:
   - Sem acionar `ensure_upstream_warm_server_endpoint` nem resolver `"souls/auto-worker"` para o slug GGUF concreto, o MoA falhava com `502` quando `:8080` ainda não estava aquecido;
   - Inserir `"role": "system"` *após* mensagens de usuário quebrava templates Jinja exigindo `system` na posição `0`, gerando `choices[0].message.content == ""`;
   - Modelos de raciocínio (`LFM3` / `Qwen3.5`) consomem centenas de tokens em `reasoning_content` antes da resposta final.
   - **Regra:** Toda orquestração MoA local resolve IDs virtuais e aquece o runtime sob `gpu_async_execution_lock()`, constrói mensagens do agregador via `build_aggregator_messages` (`role: "system"` sempre no índice `0`), garante piso de `512` tokens na agregação e faz fallback seguro para `reasoning_content` se `content` vier vazio.
3. **Contenção CSS Grid Sem Mutilar Popovers (`styles.css`):** Em `1600×960` e embed `1280×860`, `.home-day-connected-cols` com `grid-template-columns: 1fr 1fr` (equivale a `minmax(auto, 1fr)`) permitia que títulos longos de tarefas expandissem `#home-day-card` para debaixo de `#home-assistant-card`, ocultando o botão `+`. Aplicar `overflow: hidden` no card errado, porém, cortaria popovers externos (`#home-sync-hermes-popover`).
   - **Regra:** Usar `minmax(0, 1fr)` nas colunas do grid, `min-width: 0` em flex/grid children (`.home-ev-title`, `.home-task-row`, `.home-task-quick-input`) e `overflow: hidden` estritamente em `#home-day-card` / colunas internas, nunca no wrapper `.home-studio-card` que ancora popovers.
4. **Higiene de Espaço em `Z:\` & Caminho Canônico do Binário Release (`.cargo/config.toml`):** Como `.cargo/config.toml` define `target = "x86_64-pc-windows-msvc"`, o binário release reside em `target\x86_64-pc-windows-msvc\release\souls_server.exe` (e não em `target\release\`). Além disso, `.pdb` de testes debug chegam a `> 40 GB` no Dev Drive de 80 GB.
   - **Regra:** Em baterias completas no Windows (`cargo test --workspace`), exportar `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0` e verificar `Get-PSDrive Z` + `LastWriteTime` do caminho triple antes de copiar para `%LOCALAPPDATA%\SoulsEngine\`.
5. **Isolamento `!Send` em Handlers Axum (`ThreadRng` & `tokio::sync::watch::Ref`):** Reter `ThreadRng` (de `ParetoBanditRouter::route_task`) ou `watch::Ref` (de `wait_for`) através de pontos `.await` torna futuros `!Send` e quebra handlers Axum.
   - **Regra:** Despachar `route_task` em runtime `current_thread` isolado com `std::thread::spawn` + `oneshot`, e monitorar `subscribe_shutdown()` com `borrow_and_update()` + `changed().await`.
6. **Fronteira LLM vs UI no Taint Guard (`google_hub.js`):** Delimitadores anti-prompt-injection (`[SECURITY NOTICE]` / `<<<SOULS_UNTRUSTED_DATA:...>>>`) existem para isolar dados externos enviados a LLMs, não para exibição visual crua ou dupla escapagem (`&#39;`) em cards humanos.
   - **Regra:** Sanitizar/decodificar o envelope apenas na camada de apresentação humana (`formatHumanEmailSnippet`), sempre antes de aplicar `escapeHtml()` contra XSS.

---

## 12. POST-MORTEM & APRENDIZADOS: PROGRESSIVE DISCLOSURE, `souls_ast` MULTI-LINHA & `NlmCliBridge` (`v0.9.8+1`)

### 12.1 Diagnóstico & Soluções Permanentes
1. **Teto de `24.000 bytes` em Regras & Gordura de Frontmatter:** O `AGENTS.md` atingiu `21.239 bytes` (`88,5%` do limite de truncamento por arquivo no Antigravity) e as 24 skills somavam `9.433 chars` de frontmatter (incluindo descrição truncada em `calibrar-o-verificador-antes-de-confiar-nele`). Enxugado para `7.793 bytes` (`32,5%`) e `7.304 chars`, mantendo 100% das leis duras.
2. **`gemini_notebook_mcp` sem Filtragem Nativa (`47.851 B / ~12.592 tok`):** Nem `notebooklm-mcp-cli` nem o `mcp_config.json` do Antigravity suportam `includeTools`/`excludeTools` por servidor. Aplicado *progressive disclosure* real: `gemini_notebook_mcp` desabilitado do boot (`agy mcp disable gemini_notebook_mcp`), roteando operações diárias por `souls_engine::tool_dispatch("google_notebooklm")` → `NlmCliBridge` / `nlm 0.16.9` CLI autenticado, e reabilitando sob demanda apenas para recursos exclusivos (`report`, `studio_revise`, `pipeline`).
3. **Deriva de Subcomandos no `NlmCliBridge` (`wiz_rpc.rs`):** 3 métodos invocavam gramática obsoleta inexistente no `nlm 0.16.9` (`stale sources`, `sync sources`, `query notebook`). Corrigidos para `source stale <id> --json`, `source sync <id> --confirm` e `notebook query <id> <q> --json` com helpers puros testáveis offline (`test_google_bridge.rs`). O `run_google_doctor` (`oauth.rs`) agora distingue `disabled_on_demand` com nota positiva quando `nlm` está instalado.
4. **Quebra Silenciosa de *Source-Side Dehydration* (`souls_ast/src/treesitter.rs`):** `dehydrate_outline` e `extract_symbol_slice` assumiam `{` na mesma linha de `fn `, fazendo assinaturas `rustfmt` multi-linha vazarem inteiras (`outline` de `tools_google.rs` devolveu **3.400 linhas**; `symbol` devolveu **1 linha**), além de vazar funções privadas com `include_private=false`, não aplicar *word boundary* e ignorar `/* ... */` multi-linha / raw strings `r#"..."#`. Resolvido com `BraceScanState` + `AwaitingFnBody` + `matches_symbol_word` sob TDD: validação ao vivo reduziu `outline(tools_google.rs, include_private=false)` para **162 linhas (−95,2%)** e `symbol("handle_google_notebooklm")` para **176 linhas completas**.
5. **Higiene de Caches MCP Órfãos:** Removidos 5 diretórios antigos em `~/.gemini/antigravity/mcp/` (`agent-gateway`, `souls`, `souls_http`, `souls_sse`, `chrome_devtools`) e permissões legadas `mcp(souls/*)` / `mcp(souls_http/*)` em `~/.gemini/config/config.json`.

---

## 13. AUDITORIA DE RULES/SKILLS, `souls-rust-verification` & DÍVIDAS ABERTAS (`v0.9.8+1`)

### 13.1 Mudanças Versionadas Nesta Sessão
1. **Workflows legados & orçamento *always-on*:** `0` workflows legados encontrados no workspace ou em `%USERPROFILE%\.gemini\config\`. `AGENTS.md` (`c1`, `7.793 B / ~1.922 tok`) mantido intocado; orçamento *always-on* pós-reforma: **`~3.557 tok`** (workspace, `17,8%` do teto de `20k`) / **`~3.924 tok`** (incluindo `lean-ctx.md` global).
2. **Fonte única & higiene:** removidos artefatos `.pyc`/`__pycache__/` de `.agents/skills/inference-optimisation/scripts/`, atualizado `.gitignore` para `**/__pycache__/` e adicionado `--help`/`-h` (`exit 0`) em `bench.py`, `ceiling.py`, `mem.sh` e `queue.sh`.
3. **Referências compartilhadas (1 nível, portáveis via Git):** criados `.agents/skills/souls-code-surgeon/references/crate-index.md` (índice "Já Existe" das **11 crates reais**, corrigindo menções antigas a "9 crates") e `rust-patterns.md` (tabela binária `thiserror v2`, `venial`/`unsynn`, `gix`, `souls_core::paths` sem `Z:\`/ReFS/URLs fixas, descoberta de hardware em runtime via `vram_usable_mb`, `#![forbid(unsafe_code)]` + `// SAFETY:`, subprocessos Windows, APIs reais `count_tokens`/`chunk_document`, JSON compacto para subagentes e loop *fail-fast* "corrigir o 1º erro primeiro").
4. **Nova skill `.agents/skills/souls-rust-verification/`:** `SKILL.md`, `references/verification-matrix.md` (traits estáticos `FsPort`/`MemFs`/`ClockPort`, `stateright`, `proptest`, `dhat`/`dhat-heap` restrito a testes/CI, `cargo-mutants` + teste de sabotagem, `cargo-nextest`/`cargo-llvm-cov` e adoção opt-in de `criterion`/`mockall`/`assert_fs`/`static_assertions`/`kani`), `references/fail-closed-checklist.md` (sidecars SQLite `.db`/`.db-wal`/`.db-shm`/`.db-journal`, anti-zip-bomb calibrado para runtimes reais, Wasmtime, HashDoS/headers HTTP/1.1 MCP) e `scripts/verify_crate.ps1` (ASCII puro, LF sem BOM, raiz dinâmica, *fail-fast*, `-Help -> exit 0`).
5. **11 skills Rust revisadas:** `description` em 3ª pessoa com gatilhos positivos/negativos, regra "sem upfront dump", links relativos portáveis e remoção de paths `Z:\` hardcoded em `souls-code-surgeon`, `souls-safe-sandbox` e `souls-anthropophagy`.

### 13.2 Dívidas Abertas & Backlog Prioritário (Fora Deste Lote)
1. **~~Revisão dedicada de `AGENTS.md` (`c1`)~~ (Resolvido no Lote D):** generalizadas as 4 referências locais (`L16`, `L30`, `L42`, `L59`) em `f944488` e pin `c1` re-assinado via `POST /api/v1/harness/pins/resign` com proveniência estruturada (`pins_verified=True` nos 4 pins).
2. **~~Pacote público & skills (`ADR-038`)~~ (Resolvido no Lote A):** removidas referências a hardware fixo/nome pessoal em `souls-hardware-watchdog`, `souls-subagent-dispatch`, `souls-local-arena`, `agent-self-learning-loop`, `obsidian-vault-curator`, `gemini-notebooklm-master` e `inference-optimisation` (`0` hits restantes em `.agents/skills/`).
3. **~~Caminhos/URLs/portas hardcoded em Rust~~ (Resolvido no Lote D):** `0` `Z:\` em produção; adicionados `platform_local_data_dir()`, `windows_roaming_appdata_dir()` e `hermes_home_dir()` em `souls_core::paths` e migradas todas as leituras diretas de `LOCALAPPDATA`/`APPDATA` em `souls_core` (`66752ff`), `souls_inference_runtime` (`06f8c14`) e `souls_server`.
4. **~~`// SAFETY:` em `unsafe`~~ (Resolvido no Lote B):** `souls_core` (`0`) e `souls_memory` (`0`) limpos fora de `#[cfg(test)]`; adicionado comentário `// SAFETY:` em `souls_inference_runtime/src/dxgi_probe.rs:435` (`92b9865`).
5. **~~Fronteiras *fail-closed*~~ (Resolvido no Lote B — 1 commit por crate):**
   - `souls_llm_inventory/src/runtime_manager.rs`: `extract_zip_safe` com streaming (`1 GiB`/arquivo, `3 GiB` total, `512` entradas, razão `100:1` isenta `< 64 KiB`) e rollback apenas dos arquivos/pastas criados em erro (`b82f87b`).
   - `souls_ast/src/treesitter.rs`: `TABLE_ELEMENTS_LIMIT = 10_000` em `WasmMemoryLimiter::table_growing` + `epoch_interruption(true)` com thread ticker global (`souls-wasm-epoch`) (`23707b5`).
   - `souls_core/src/fs.rs` (`1636b77`) + `souls_memory` (`c54caec`): helper `validate_sqlite_path_and_sidecars` (`GetFileInformationByHandle` / `FILE_ATTRIBUTE_REPARSE_POINT` / `nNumberOfLinks > 1`) aplicado a `.db`, `.db-wal`, `.db-shm` e `.db-journal`.
   - `souls_server` (`mcp/transport.rs`, `routes/mod.rs`): `DefaultBodyLimit::max(4 MiB)` explícito em `/mcp` e `/messages`, limite de `8` query params e validação `validate_mcp_session_id` (`<= 128` chars ASCII `[A-Za-z0-9_-]`, retornando `400`/`431` *fail-closed*).
6. **Toolchain opcional & higiene global (Lote C parcial concluído):** `lean-ctx.md` arquivado como `lean-ctx.md.bak` e 14 cópias globais `souls-*` removidas de `%USERPROFILE%\.gemini\config\skills\` (mantidas as 5 transversais pessoais). Em Windows 11 MSVC: **`proptest v1.12.0`** (`souls_core` `f8cdebd`, `souls_ast` `0708efc`) e **`stateright v0.31.0`** (`souls_inference_runtime` `28d3d23`, `souls_model_router`) foram adicionados em `[workspace.dependencies]`/`[dev-dependencies]` e validados nativamente. Na primeira execução, `proptest_core` detectou e motivou a correção de um **panic real de fatiamento UTF-8 multibyte** em `souls_core::research::html_cleaner::parse_html_entity` (`"&0aaa𐀀𐀀"`). Permanecem opt-in: `dhat` (`dhat-heap`, **WSL2 / CI Linux**), `cargo-nextest`, `cargo-llvm-cov` e `cargo-mutants`.


