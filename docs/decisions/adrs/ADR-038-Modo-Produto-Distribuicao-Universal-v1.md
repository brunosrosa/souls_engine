# ADR-038: Modo Produto, Adaptação Universal de Hardware e Distribuição Pública (`v0.9.6` ➔ `v1.0.0`)

> **STATUS:** `APPROVED` (Aprovado pelo Arquiteto em 2026-12-06 — Trilha `v0.9.6` ➔ `v1.0.0`)
> **DATA:** 2026-12-06
> **CRATES & COMPONENTES REGIDOS:** Todas as 11 crates canônicas, `adapters/hermes_dashboard_souls`, SPA Web Dashboard (`crates/souls_server/src/templates/`), `installer/` e `tools/`
> **RELAÇÃO COM ADRs ANTERIORES:** Emenda e evolui `ADR-001` (Daemon Headless), `ADR-004` (Governança VRAM / WDDM), `ADR-005` (Centralização I/O / ReFS), `ADR-012` (SPA Zero-Copy), `ADR-030` (Google Life Hub), `ADR-032` (Cloud Arena 2.0) e `ADR-037` (Hardening Zero-Trust).

---

## 1. Contexto e Diagnóstico Real da `v0.9.5`

Ao concluir a `v0.9.5`, o Souls Engine atingiu maturidade de infraestrutura bare-metal (11 crates, 104 ferramentas MCP, memória L3, Google Life Hub, áudio/visão local, auto-evolução e antropofagia digital). Contudo, uma auditoria voltada ao uso em máquinas de terceiros revelou **6 travas estruturais** que impedem sua entrega como produto público `v1.0.0`:

1. **Acoplamento ao Ambiente de Desenvolvimento (`Z:\`):** O código de produção ainda possui dezenas de fallbacks e caminhos fixos para `Z:\souls_engine` (em `souls_core`, `souls_memory`, `souls_inference_runtime`, `souls_llm_local_arena`, `souls_llm_cloud_arena` e `souls_server`). Além disso, `validate_refs_path` (`souls_core/src/fs.rs`) concede privilégio especial à letra `Z:` e há divergência entre `%LOCALAPPDATA%\SoulsEngine\config` e `%LOCALAPPDATA%\SoulsEngine\data\config`.
2. **Detecção de Silício Centrada em NVIDIA:** Apenas NVIDIA (NVML) é inspecionada em profundidade. `souls_llm_inventory::profiler` detecta CPU (AVX2/AVX-512), mas não enumera GPUs AMD/Intel, memória compartilhada/unificada nem NPU.
3. **Dependência Externa do `llama.cpp`:** `resolve_latest_llamacpp_binary` busca o runtime local apenas em `SOULS_LLAMACPP_BIN_DIR` ou `%LOCALAPPDATA%\hermes\tools`. Um usuário novo não possui esse binário por padrão.
4. **Instalador Preso à Máquina do Arquiteto:** `installer/souls_engine_setup.iss` contém caminhos absolutos em `Z:\`, tenta montar `C:\dev_projects\Souls_FORGE.vhdx` e aciona `Z:\souls_engine\tools\install_souls.ps1`, sem detectar/instalar o Hermes nem oferecer onboarding.
5. **Superfície Visual Densa & Colisão no Hermes Desktop:** São 23 superfícies (14 abas + 9 sub-abas de Settings), `dashboard.js` com 574 KB, `styles.css` com 306 KB e excesso de jargão técnico visível. Além disso, a evolução visual do Hermes Desktop (janela *frameless*) fez os botões nativos (`Minimizar`, `Maximizar`, `Fechar`) colidirem sobre o botão *"Abrir no Navegador"* da barra extra do plugin `adapters/hermes_dashboard_souls`, somando 4 barras horizontais empilhadas e estética ruidosa incompatível com um produto acabado.
6. **Dívida de Uso Real e Divergências Constitucionais:** Bugs e feedbacks práticos abertos em `docs/planning/HERMES_BUGS_AND_FEEDBACKS.md` (`BUG-001`, `BUG-002`, `FEEDBACK-001/002`, itens `A1–A10`, CPU ociosa de SSE) e desalinhamento entre o `AGENTS.md` (que proibia bandeja e fixava `Z:`) e a realidade operacional do companion `tools/souls_launcher.ps1`.

---

## 2. Decisões Arquiteturais e de Produto (Consolidadas via `/grill-me`)

### D1 — Público-Alvo & Interface Dual-Mode (Modo Simples / Modo Avançado)
- O produto `v1.0.0` destina-se a **pessoas curiosas por IA, não-programadoras**, que usam o Hermes Agent no dia a dia.
- A interface adota **Modo Simples** como padrão (5 áreas orientadas a uso humano: **Início**, **Minha Vida**, **Pesquisa**, **Meus Modelos**, **Configurações**) e um seletor **Modo Avançado** no topo que revela todas as demais capacidades (*Laboratório de Referências*, *Habilidades & Ferramentas*, *Personalidades*, *Auto-Aprendizado*, *Benchmarks*, *Fila de Subagentes* e ajustes técnicos) sem remover nenhuma funcionalidade.

### D2 — Hermes Agent como Pré-Requisito Assistido em 1 Clique
- O Hermes Agent Desktop permanece como pré-requisito simbiótico.
- O instalador detecta automaticamente a presença do Hermes; caso ausente, oferece baixá-lo e instalá-lo com **1 clique** e, ao término, realiza a conexão estrutural segura no `config.yaml` (com backup automático).

### D3 — Onboarding Conversacional "WOW" no Painel Web
- O primeiro contato acontece no Web Dashboard logo após a instalação:
  1. **Raio-X humano do computador** enquanto o motor (`llama.cpp`) e o Starter Pack são baixados (com tour interativo opcional).
  2. **Teste automático relâmpago** do runtime local.
  3. **Conversa de boas-vindas 100% offline conduzida pelo próprio modelo local** (via `/v1/chat/completions` do Souls, preservando estritamente as Linhas Vermelhas 2 e 3 sem tocar no chat mestre do Hermes) para coletar nome, objetivos, estilo de interação e voz opcional.
  4. **Conexão Google opcional** e **primeira tarefa útil ao vivo**.

### D4 — Silício Universal no Windows 11 (CUDA + Vulkan + CPU) & NPU Informativa
- Na `v1.0.0`, o Souls Engine suporta nativamente **NVIDIA (CUDA)**, **AMD/Intel dedicada ou integrada (Vulkan)** e **CPU-only (AVX2/AVX-512)**.
- O gerenciador de runtime baixa automaticamente a variante correta do `llama.cpp` das Releases oficiais para `<data_dir>/runtime/` com verificação SHA-256 e versão pinada/atualizável pelo painel (a pasta do Hermes permanece apenas como fallback).
- **NPU (Intel/AMD/Qualcomm):** na `v1.0.0`, é detectada e exibida no Raio-X da máquina para transparência; o despacho de inferência real em NPU fica formalmente para a `v1.1+`.

### D5 — Piso Mínimo de Hardware & Máquina de Referência
- **Piso mínimo oficial da `v1.0.0`:** Windows 11 64-bit, **16 GB de RAM**, CPU x64 com AVX2 e ~15 GB livres em disco.
- A máquina de desenvolvimento (Intel Core i9 / 32 GB RAM / NVIDIA RTX 2060m 6 GB VRAM) deixa de ser piso e passa a ser a **Máquina de Referência Homologada**.

### D6 — Distribuição Pública, Idioma & Auto-Atualização
- Distribuição **Open Source no GitHub público**, com instalador `.exe` publicado nas Releases.
- Idioma inicial **PT-BR**, com toda a camada de textos preparada em dicionário i18n para **Inglês (EN)** (ativável na `v1.0.0` conforme conclusão da trilha, ou imediatamente após sem refatorar HTML/JS).
- Atualização automática assistida diretamente pelo painel web (verificação de Release, resumo humano e execução segura do instalador preservando dados/modelos).
- Assinatura digital do `.exe` (para eliminar aviso do Windows SmartScreen): avaliar **SignPath Foundation** (OSS) vs. **Azure Trusted Signing** antes do release final.

### D7 — Google Personal & Life Hub na `v1.0.0` (Emenda Wave 1B — 3 Rotas Plug-and-Play & Tráfego 2 Camadas)
- Para evitar o bloqueio de auditoria CASA paga exigida pelo Google em apps públicos com escopos restritos de Gmail, o onboarding passa a operar em **3 Rotas Plug-and-Play sem JSON obrigatório**:
  1. **Rota A — Conexão 1-Clique (Zero-CASA):** usa exclusivamente escopos gratuitos sem CASA (`calendar.events`, `tasks`, `contacts.readonly`, `drive.file`, `youtube.readonly`) e callback OAuth com auto-fetch de e-mail via `userinfo` + deduplicação por e-mail normalizado.
  2. **Rota B — Ponte Pessoal 60s (Apps Script `doPost`):** Web App gerado sob a própria conta do usuário (`Execute as: Me`, `LockService` em escritas, segredo 256-bit no JSON body, follow `302 Found` em `script.googleusercontent.com`) liberando Gmail, Agenda e Drive/Docs/Sheets/Slides sem projeto no Google Cloud.
  3. **Rota C — Padrões Abertos (`.ics` / CalDAV / IMAP):** ingestão RFC 5545 `.ics` unificada no calendário (`Hoje | 3 Dias | Semana`) e validadores CalDAV/IMAP/SMTP (mantendo BYO `client_secret.json` e `gws` recolhidos no Modo Avançado).
- **Tráfego & Deslocamento em 2 Camadas Gratuitas:** Camada 1 Day-0 sempre ativa (Photon/ORS + Haversine + links 1-clique Waze e Google Maps, zero cartão) + Camada 2 opcional gratuita via TomTom (`20.000` req/mês sem cartão, cache de geocoding estritamente transiente em RAM por compliance ToS).
- A publicação de um app OAuth oficial verificado (CASA Tier 2+) fica reservada para a `v1.1+`.

### D8 — Estratégia de Validação Multi-Hardware
- Validação combinada em três frentes:
  1. **VM limpa do Windows 11 (Hyper-V)** no host do Arquiteto (NTFS, sem `Z:`, sem GPU dedicada, sem Hermes pré-instalado).
  2. **Máquina de Referência Homologada** (RTX 2060m 6 GB, 32 GB RAM, NTFS e ReFS).
  3. **Beta Pública (`v1.0.0-rc`)** com botão **"Gerar Relatório da Minha Máquina"** (anônimo, zero PII, revisável pelo usuário antes do envio) para validar GPUs dedicadas de maior porte (12–24 GB VRAM) e GPUs AMD/Intel reais.

### D9 — Emendas Constitucionais ao `AGENTS.md`
Ficam formalmente aprovadas as seguintes emendas ao `AGENTS.md`:
1. **Linha Vermelha 1 (Daemon Headless + Companion de Bandeja):** O binário `souls_server.exe` / `souls_engine.exe` permanece 100% headless; fica oficialmente autorizado um **companion de bandeja desacoplado** em processo separado (`souls_launcher`) estritamente limitado a indicar status, abrir o painel web e iniciar/parar o motor.
2. **Linha Vermelha 4 (Diretório Canônico de Dados Agnóstico):** Substitui a restrição exclusiva a `Z:` pelo **diretório canônico de dados**, resolvido na ordem: `SOULS_DATA_DIR` ➔ ambiente de desenvolvimento (`Z:\souls_engine\.souls_data`) ➔ `%LOCALAPPDATA%\SoulsEngine\data` (ou equivalente XDG/Application Support na `v1.1+`). Continua proibido espalhar arquivos soltos em `%TEMP%`, `%APPDATA%` ou fora dessa raiz.
3. **§2.1 Exceção Controlada — "Onda Transversal":** Para refatorações mecânicas transversais exigidas pelo Modo Produto (como substituição do resolvedor de caminhos em múltiplas crates), autoriza-se a execução em **Onda Transversal**, desde que vinculada a este ADR, executada com **1 commit atômico por crate** e finalizada com `CARGO_INCREMENTAL=0` + `cargo test --workspace` (e `-p souls_server -- --test-threads=1`) 100% verdes.
4. **§3 & §5 (NTFS Cidadão de Primeira Classe & Piso 16 GB):** NTFS padrão em qualquer letra de unidade é o ambiente primário de produção (usando `VACUUM INTO` e PRAGMAs otimizados); Dev Drive ReFS permanece como otimização opcional. O instalador não exige privilégios de administrador por padrão, oferecendo um botão opcional **"Turbo de Desempenho"** (UAC pontual para adicionar exclusões do Windows Defender).
5. **Higiene Pública Obrigatória:** Personas pessoais, contas, cofres Obsidian e caminhos privados do Arquiteto jamais podem integrar o pacote distribuível; o produto entrega exclusivamente templates genéricos.

### D10 — Redesign Visual "Hermes-Native" & Área Segura Embarcada
- Correção obrigatória da integração em `adapters/hermes_dashboard_souls` e no topo do Web Dashboard:
  - Respeitar a **área segura dos controles de janela (`Minimizar`/`Maximizar`/`Fechar`)** do Hermes Desktop *frameless* — nenhum botão do plugin ou da aplicação pode colidir com o canto superior direito.
  - Eliminar a barra superior redundante do plugin e colapsar o empilhamento de 4 faixas horizontais para no máximo **1–2 faixas limpas**.
  - Elevar o nível de acabamento visual (hierarquia tipográfica clara, espaço negativo generoso, redução drástica de bordas coloridas e badges ruidosos, harmonia de paleta com o Hermes Desktop).

### D11 — Auditoria Profunda Aba-a-Aba em 4 Dimensões (`UX_AUDIT_MATRIX.md`) & Protocolo Simbiótico
- **Playbook Operacional SSOT:** `docs/product/V098_UX_SYMBIOTIC_STUDIO_AND_DESIGN_PLAYBOOK.md` (rege a ordem obrigatória **Macro/Design System ➔ Modo Simples ➔ Auditoria 1x1**, o arsenal anti-slop `impeccable` + `DESIGN.md` + `humanizer`, o uso de `.png` avulso fatiado por dobras para *Region Comments* e o overlay *dev-only* `?studio=1` para reordenação e marcação cirúrgica na tela viva).
- A revisão da `v0.9.8` sobre todas as **23 superfícies** (14 abas + 9 sub-abas de Configurações) NÃO será uma checagem superficial de renderização. Cada tela e seus itens interativos serão auditados e refinados em `docs/product/UX_AUDIT_MATRIX.md` sob **4 dimensões obrigatórias**:
  1. **Verdade dos Dados, Cálculos, Filtros e Recomendações:** conferir fórmulas, fontes reais no backend, filtros, ordenação e modelos recomendados (com prioridade explícita para o **Cloud Arena**, revisando preços, scores, variantes e filtros).
  2. **Clareza Humana & Zero Jargão:** texto compreensível por não-programadores no Modo Simples, tooltips úteis e estados vazios que ensinam o próximo passo.
  3. **Craft Visual & Responsividade:** estética "Hermes-Native", sem cortes, sem sobreposição no modo standalone e no modo embarcado.
  4. **Teste Prático Real no Daemon Vivo:** fluxo completo exercitado no navegador contra o daemon rodando, com evidência registrada.

### D12 — Personas Financeiras, LLM Wiki (Obsidian Bases + Skill Oficial Hermes) e Identidade Visual MCP
- **Galeria Pública de 8 Personas (Foco em Privacidade Financeira):** Expande a galeria pública (`/api/v1/personas/templates`) com duas personas financeiras dedicadas — **Finanças Pessoais** (`finance`) e **Patrimônio & Investimentos** (`wealth`) — ambas com `requires_strict_privacy: true`, remoção automática de fallbacks `:free` e prioridade total ao processamento local.
- **Padrão LLM Wiki + Obsidian Bases sem Duplicação:** Adota `Documentos\Souls Engine\LLM Wiki` como pasta padrão com *scaffolder* idempotente em `souls_core::llm_wiki` (`SCHEMA.md`, `index.md`, `log.md` na raiz + `raw/`, `staging/inbox/`, `wiki/{concepts,entities,syntheses,daily}/` + `_schema/templates/` + `_schema/bases/*.base` do Obsidian Bases), integrado diretamente via `WIKI_PATH` à skill oficial `llm-wiki` do Hermes Agent e sincronizado ao Hipocampo L3 via `souls_memory::wiki_sync` (respeitando `curated_by: human` e `<!-- human-lock -->`, sem criar banco paralelo tipo `hwiki`).
- **Identidade Visual & Ícones Oficiais Embutidos:** Embarca os ícones PNG/ICO do Souls Engine direto no binário (`include_bytes!`), expondo `serverInfo.icons` (PNG 48x48 em `data:image/png;base64,...` conforme especificação MCP `2025-11-25`), `title`/`description`/`websiteUrl` no handshake MCP, `/favicon.ico`, `/apple-touch-icon.png`, `/dashboard/icon/:color` e no plugin `adapters/hermes_dashboard_souls`.

### D13 — Frota Ativa Unificada, YAML Lossless, Roteamento Via A/B & MoA em 3 Arquétipos (`v0.9.8+3`)
- **Cockpit Unificado da Frota do Hermes Desktop:**
  - Substitui a fragmentação de 5 telas por um Card **Frota Ativa** na Home (`Orquestrador · Brain Model`, `Plano B (Fallback)`, `Workers (Subagentes)`, `Provedores Conectados` sem falso positivo de `GITHUB_TOKEN`, sonda ao vivo Google AI Studio `Free`/`Paid` e sincronização multi-perfil via `yaml-edit` lossless preservando 100% dos comentários com backup `.yaml.bak` + validação estrita `serde_yaml_ng`).
  - Introduz a sub-aba **Frota & Estratégia** em `Meus Modelos` governando: (a) **Cerca Local (`local_only`)** genérica em `<data_dir>/profile_policies.json` (zero hardcodes de perfis pessoais); (b) **11 Auxiliares em 4 Grupos Humanos** com `BurstQuotaGuard` (mantendo slots em rajada — `title_generation`, `compression`, `approval`, `kanban_decomposer`, `profile_describer` — em CPU AVX2 `$0` com RPM ilimitado) e `ToolCapableGate` (bloqueando SLMs `<3B` quando `has_tools = true`); (c) **Via A (`delegation.model_map`)** + **Via B (`souls/auto-worker` 100% silício local)**.
- **Conselho de Agentes (Mixture of Agents) Sem Colisão WDDM:**
  - `souls_inference_runtime::warm_server` gera `models-preset.ini` (Regra A7 `q8_0/q8_0`, `flash-attn = auto`, trava térmica `>=75°C -> -ngl 0`), opera `llama-server b12969` em Router Mode (`--models-max 1 --models-memory-margin 850 --sleep-idle-seconds 300 --parallel 3`) e protege todas as inferências locais com `gpu_async_execution_lock()`.
  - `souls_server::moa_local` expõe `souls/moa:<preset>` nos 3 modos locais (`Self-MoA 0-Swap` padrão, `Dual-Silicon GPU+CPU` e `Multi-Modelo Sequencial` com SSE ao vivo + shutdown cooperativo) e sincroniza presets `Híbrido` (agregador direto no provedor cloud — **zero proxy L7**, respeitando as Linhas Vermelhas #2/#3) e `Cloud` nativo no Hermes.

### Emenda `ADR-039` (`v0.9.90`) — Dual-Engine Gerenciado (`Strata` em `<data_dir>/runtime/strata`), Taxonomia `Pulse ➔ Frontier` & Integração `Deep` em `D12`/`D13`
- **Emenda a `D4` (Runtime Dual-Engine & Instalação Virgem):** Além do `llama.cpp` obrigatório no piso universal (`16 GB RAM`), o gerenciador de runtimes passa a provisionar e atualizar de forma opcional, 100% headless e confinada ao diretório canônico de dados (`STRATA_DATA_DIR=<data_dir>/runtime/strata` e `STRATA_NO_PATH=1`, com fallback de descoberta em `%LOCALAPPDATA%\Strata`), o runtime **`Strata`** para aceleração Sparse-MoE híbrida. Em hosts elegíveis identificados no Raio-X (`RAM >= 24 GB`, GPU dedicada `>= 6 GB VRAM`, `>= 40 GB` livres em disco), o onboarding e a aba `Meus Modelos` exibem botão 1-clique **"Ativar Motor Profundo (Strata)"** com recomendação opcional do pack `Qwen4-35B-A3B GSQ-RCO-IQ3_XXS` — mantendo a verificação pós-update via `Engine Canary Gate` com `strata components rollback` automático.
- **Emenda a `D11` / `D1` (Nomenclatura Semântica Zero-Jargão):** Os modelos locais passam a ser apresentados pela escada semântica **`Pulso → Utilitário → Ao Vivo → Profundo → Fronteira`** (`Pulse → Utility → Live → Deep → Frontier`), substituindo `Tier 0..4`, enquanto capacidades como `Visão` (`mmproj`) e `Aceleradores` (`draft`) figuram como pílulas/anexos dos modelos sem quebrar a escada.
- **Emenda a `D12` & `D13` (Cerca Local `finance`/`wealth`, LLM Wiki & MoA):** Personas de privacidade estrita (`finance`, `wealth`) e a curadoria assíncrona da **LLM Wiki** passam a escalar para o modelo **`Deep`** local (`~21–26 tok/s` no `Strata`) dentro da Cerca Local (`local_only`) sempre que o host estiver elegível; no `MoA Multi-Modelo Sequencial`, o modelo `Deep` atua opcionalmente como **Árbitro Final** coordenado pelo `GpuLeaseController`, mantendo `Utility` no `BurstQuotaGuard` e `Live` no `ToolCapableGate`.

---

## 3. Consequências e Riscos Mitigados

- **Positivas:** Desbloqueia execução e instalação em qualquer Windows 11 com ≥ 16 GB RAM; elimina conflito constitucional sobre o companion de bandeja e `Z:`; estabelece barra alta de qualidade visual e confiabilidade de dados antes da `v1.0.0`.
- **Risco — Spike de Memória GPU AMD/Intel:** Na `v0.9.7`, a detecção de VRAM/memória compartilhada para AMD/Intel será validada primeiro via spike curto mantendo `windows-sys = "0.59"` (Registro `HardwareInformation.qwMemorySize` + contadores PDH). Caso o spike demonstre imprecisão relevante, uma emenda pontual ao `AGENTS.md §3` deverá ser submetida ao Arquiteto antes de introduzir bindings DXGI/COM.
- **Risco — SmartScreen no Windows:** Sem assinatura digital, o Windows exibe alerta ao executar o `.exe` baixado. A avaliação e definição de assinatura (SignPath Foundation ou Azure Trusted Signing) entra como gate explícito antes da publicação `v1.0.0`.
