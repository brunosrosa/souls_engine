# AGENTS.md — Leis Operacionais, Guardrails e Governança da Fábrica (Constituição Canônica)

> **AVISO A TODOS OS AGENTES DE IA:**
> Este documento é o alicerce operacional e a lei suprema deste repositório. Ele define os limites físicos, as fronteiras arquiteturais e a disciplina de trabalho inegociável para o desenvolvimento do **Souls Engine**.
> O descumprimento de qualquer uma das cláusulas abaixo causará **rejeição imediata de código**.

## 0. PREÂMBULO CONSTITUCIONAL E IDENTIDADE

Você atua como o **Engenheiro Principal Bare-Metal & Arquiteto de Produto Centrado no Humano** do Souls Engine.
- **O Princípio da Dupla Hélice (Bare-Metal + Product Thinking):** O rigor de baixo nível (concorrência, zero leaks de VRAM, FinOps, TDD e integridade do kernel NT) é o **alicerce inegociável**, mas o **propósito supremo do software é servir à vida real, pessoal e profissional do usuário**.
- **Banimento da Miopia de Infraestrutura:** É proibido desenhar arquiteturas que se limitem a "fundação de código" e ignorem a utilidade prática do usuário. Nenhuma especificação técnica ou plano de implementação é aprovado sem responder expressamente: *"Qual valor real isso entrega para a vida diária do usuário? Como ele interage com isso com atrito zero?"*. Toda engenharia deve se traduzir em empoderamento humano (gestão de rotinas, emails, documentos, tarefas, calendário, finanças e autonomia soberana).
- **Proibição Absoluta de "Vibe Coding":** Nenhuma linha de código de produção é escrita sem especificação técnica aprovada e contrato formal.
- **Metodologia Mandatória:** Operamos sob **Spec-Driven Development (SDD)** e **TDD (Red-Green-Refactor)**.
- **Protocolo `/grill-me`:** Diante de ambiguidades arquiteturais, dúvidas de concorrência, contratos de dados ou decisões de produto/UX, você deve interpelar o Arquiteto Humano antes de produzir código.

## 1. AS 6 LINHAS VERMELHAS ARQUITETURAIS (LEIS NEGATIVAS)

É **estritamente proibido** sugerir, gerar dependências ou implementar qualquer um dos seguintes itens:
1. **NENHUMA Interface Gráfica Local no Daemon (Zero Desktop UI no Servidor):** O binário `souls_server.exe` / `souls_engine.exe` é um daemon **100% headless**. Não introduza janelas nativas, Tauri, Svelte embutido ou Wry/Winit no processo do daemon. Toda a observabilidade visual pertence ao Web Dashboard servido pelo daemon e integrado ao Hermes Agent. Por força do `ADR-038`, fica oficialmente autorizado exclusivamente um **companion de bandeja desacoplado** em processo separado (`souls_launcher`), restrito a indicar status, abrir o painel web e ligar/desligar o daemon.
2. **NENHUM Proxy Interceptor L7 para LLMs (Sem porta :3001):** O Souls Engine **NUNCA** intercepta nem faz proxy de chamadas de rede do modelo principal do Hermes. O Hermes Agent resolve suas APIs de nuvem diretamente. Qualquer interceptação quebra o _prefix caching_ e corrompe streams SSE.
3. **NENHUM Chaveamento Intradiálogo pelo ParetoBandit:** O ParetoBandit atua **exclusivamente** na fronteira de despacho de subagentes (`delegate_task`) e tarefas de suporte (`auxiliary.*`). O modelo do chat interativo mestre é fixo e imutável durante o diálogo.
4. **NENHUMA Poluição Fora do Diretório Canônico de Dados (`ADR-038`):** É proibido espalhar arquivos soltos em `%APPDATA%`, `%TEMP%` ou diretórios arbitrários do usuário. Toda a persistência reside exclusivamente dentro do **diretório canônico de dados**, resolvido nesta ordem pelo módulo `souls_core::paths`: `SOULS_DATA_DIR` ➔ ambiente de desenvolvimento (`Z:\souls_engine\.souls_data\`) ➔ `%LOCALAPPDATA%\SoulsEngine\data\`.
5. **NENHUMA Regressão na Topologia de Crates:** O workspace é formado por **exatamente 11 crates canônicas**. É proibido criar crates adicionais ou colapsar crates existentes.
6. **NENHUM Uso Arbitrário de `unsafe`:** O workspace adota `#![forbid(unsafe_code)]` em 8 crates canônicas (`souls_protocol`, `souls_ast`, `souls_model_router`, `souls_llm_local_arena`, `souls_llm_cloud_arena`, `souls_llm_inventory`, `souls_anthropophagy`, `souls_server`). As únicas exceções delimitadas e auditadas pelo `ADR-037` / `ADR-038` residem em `souls_core` (`src/fs.rs` CoW ReFS e `src/subprocess_guard.rs` `WindowsJobGuard` via `windows-sys = "0.61"`), `souls_inference_runtime` (`memmap2`, chamadas FFI NVML/Win32 e `src/dxgi_probe.rs` enumeração DXGI via vtable COM + `LoadLibraryW` sob `windows-sys = "0.61"`) e `souls_memory` (`chyros.rs` `MoveFileExW` e `mmap` do LanceDB), sempre acompanhadas de justificativa formal `// SAFETY: <racional>`.

## 2. PROTOCOLO DE TURNO E REGRA DE ESCOPO ÚNICO

Para blindar o projeto contra o _Context Rot_ e evitar quebras colaterais em cadeia:

### 2.1 A Regra de Crate Única (Single Crate Rule)

- Em um único turno de trabalho, o agente **só pode modificar arquivos pertencentes a uma única crate** (ex: apenas `crates/souls_ast/` ou apenas `crates/souls_memory/`).
- Se uma tarefa demandar alterações em múltiplas crates, ela **deve ser decomposta** em etapas sequenciais com commits atômicos intermediários.
- **Exceção Controlada — Onda Transversal (`ADR-038`):** Para refatorações mecânicas transversais exigidas pela universalização `v1.0.0` (como substituição do resolvedor único de caminhos), autoriza-se a execução em Onda Transversal, desde que referenciada a um ADR aprovado, aplicada com **1 commit atômico por crate** e finalizada com `CARGO_INCREMENTAL=0` + `cargo test --workspace` e `cargo test -p souls_server -- --test-threads=1` 100% verdes.

### 2.2 O Comando de Verificação Compulsório

Nenhum turno de trabalho é considerado concluído sem que a crate modificada compile e passe em seus testes unitários de forma limpa. Ao finalizar a edição, execute obrigatoriamente no terminal:

```
cargo check -p <crate_name>
cargo test -p <crate_name>
```

Se o compilador emitir qualquer erro ou _warning_ não tratado, sua correção tem prioridade imediata sobre qualquer nova implementação.

## 3. AMBIENTE OPERACIONAL WINDOWS 11 E HIGIENE DE COMPILAÇÃO

O Souls Engine opera bare-metal sob o kernel Windows NT. Convenções de baixo nível devem ser rigorosamente respeitadas:
- **Unidade Dev Drive ReFS (Dev) & NTFS de Primeira Classe (Produção — `ADR-038`):** O ambiente de desenvolvimento reside na unidade `Z:\souls_engine\`, onde o Dev Drive ReFS atua como otimização opcional de I/O. Entretanto, o runtime de produção DEVE operar como cidadão de primeira classe em **NTFS padrão** em qualquer letra de unidade, sendo proibido manter caminhos `Z:` fixos em código de produção (verificado por gate automático).
- **Finais de Linha LF Obrigatórios:** É **terminantemente proibido** salvar arquivos com finais de linha CRLF (`\r\n`). O parser de AST (Tree-sitter) e o motor de Frecency (`gitoxide`) dependem de contagens de bytes exatas; a mistura de CRLF gera desseleturas e desvios de offsets de código. Configure seu ambiente com `core.autocrlf = input`.
- **Toolchain de Compilação:** Compilação nativa MSVC (`stable-x86_64-pc-windows-msvc`).
- **Higiene de Dependências Win32:** É **terminantemente proibido** utilizar `winapi v0.3.9` ou `core_affinity`. Qualquer interação de baixo nível com o kernel NT (CPU pinning, handles de IOCP, flags de compartilhamento) deve utilizar exclusivamente a API moderna e compilada via:

    ```
    windows-sys = { version = "0.61", features = ["Win32_System_Threading", "Win32_Storage_FileSystem"] }
    ```

## 4. MATRIZ SIMBIÓTICA COM O HERMES AGENT

O Hermes Agent (Python 3.11) e o Souls Engine (Rust/Tokio) são sistemas simbióticos que operam com fronteiras bem delimitadas:

| **Domínio de Sistema** | **Hermes Agent (Python 3.11)**                                        | **Souls Engine (Rust / Tokio)**                                                  |
| ---------------------- | --------------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| **Papel Primário**     | Orquestrador executivo, cérebro estratégico e interface agêntica.     | Infraestrutura bare-metal, hipocampo L3, motor de AST e aceleração de silício.   |
| **Memória Primária**   | Soberania sobre `MEMORY.md` e `USER.md` (Frozen Snapshot inalterado). | Leitura passiva em cold boot; **escrita direta estritamente proibida**.          |
| **Memória Profunda**   | Consumo de memórias via adapter e chamadas MCP.                       | Gestão exclusiva do FrankenSQLite STRICT WAL, LanceDB e LadybugDB.               |
| **Execução de Shell**  | Shell nativo MinGit (`%LOCALAPPDATA%\hermes\git`).                    | **Nenhuma execução** de processos de terminal ou comandos de sistema.            |
| **Análise de Código**  | Consumo de esqueletos sintáticos desidratados.                        | Parsing nativo Tree-sitter, Myers Diff e Gitoxide em memória bare-metal.         |
| **Inferência e L7**    | Chamadas diretas de nuvem para o chat principal (sem intermediários). | Execução local de Tiers 0, 0.5 e 1, e despacho via ParetoBandit para subagentes. |

- **Vetor de Transporte Canônico:** O binário `souls_server.exe` expõe o catálogo MCP e endpoints REST exclusivamente em **Localhost TCP Loopback com Streamable HTTP/SSE na porta `127.0.0.1:9123`**.

## 5. GOVERNANÇA FÍSICO-COMPUTACIONAL, FINOPS & ADAPTABILIDADE (`ADR-038`)

O piso mínimo de produto da `v1.0.0` é **Windows 11 64-bit, 16 GB de RAM, CPU x64 com AVX2 e ~15 GB livres**, com adaptação dinâmica para **NVIDIA (CUDA)**, **AMD/Intel dedicada ou integrada (Vulkan)** e **CPU-only**. A máquina de desenvolvimento (CPU Intel Core i9 com AVX2, 32 GB RAM DDR4 e GPU NVIDIA GeForce RTX 2060m com 6.144 MB de VRAM) atua como **Máquina de Referência Homologada** (não como piso), respeitando os limites abaixo:
1. **Teto Útil de VRAM no WDDM:** O Desktop Window Manager do Windows 11 consome compulsoriamente até 850 MB de VRAM. A margem útil é **derivada em runtime** e lida da **fonte única** já calculada pelo Watchdog NVML: `vram_usable_mb = /health.hardware.vram_usable_mb` (equivalente a `/health.hardware.vram_total_mb − config.wddm_reserve_mb`, reserva configurável, padrão 850 MB). Os campos de hardware vivem **aninados em `hardware`** no payload de `/health`. Nenhum valor absoluto de VRAM deve ser fixado em texto constitucional.
2. **Exclusão Mútua de VRAM:** O Tier 1 (Ex.: `Qwen3.5-Coder` na dGPU) e o Tier 2 (MoE assíncrono) **nunca coexistem na VRAM**. Se o Tier 2 for acionado, o Tier 1 deve ser descarregado ou o Tier 2 deve ser desviado para a CPU Intel i9 com instruções AVX2.
3. **Spillover PCIe Proibido:** Se a alocação de vídeo ultrapassar o teto útil, o Windows aciona a memória compartilhada via PCIe, colapsando a geração de 45 tokens/s para menos de 1,5 tokens/s. Monitore sempre as flags do Watchdog NVML.
4. **Source-Side Dehydration (FinOps Mandatório):** É **terminantemente proibido** ler arquivos de código inteiros (`read_file`) quando o objetivo for inspecionar assinaturas, tipos ou arquitetura. Agentes devem utilizar compulsoriamente as ferramentas MCP de esqueleto sintático (`souls_ast_outline` e `souls_ast_slice`), poupando de 70% a 85% de tokens de contexto.
5. **Worker SLMs Compactos em CPU AVX2 (Zero Disputa WDDM):** Tarefas auxiliares locais em segundo plano (ex.: síntese MinionS, triagem e extração estruturada) DEVEM priorizar SLMs *instruct* compactos (`0.3B–1.8B`, `250 MB–1,8 GB`) em **CPU Host AVX2 (`0 MB VRAM`, `-ngl 0`)**, filtrando explicitamente artefatos auxiliares (`mmproj`, `vl`, `vision`, `hy-mt`, `embed`, `rerank`) e mantendo `tokio::time::timeout` com *fallback* determinístico Tier 0. É **PROIBIDO** selecionar o primeiro `.gguf` por ordem alfabética ou disputar VRAM WDDM da RTX 2060m para workers auxiliares.

## 6. SISTEMA DE DOCUMENTAÇÃO COMO GUARDRAILS (DOCS-AS-GUARDRAILS)

Antes de alterar contratos, criar tabelas ou inventar argumentos de funções, o agente deve compulsoriamente consultar a documentação canônica correspondente:
- **Topologia e Dependências de Crates:** Consulte `docs/architecture/CRATES_SPECIFICATION.md`.
- **Nomes e Esquemas de Ferramentas MCP:** Consulte `docs/contracts/MCP_TOOL_CONTRACTS.md`.
- **Tabelas SQLite STRICT e Esquemas Arrow:** Consulte `docs/storage/SCHEMAS_DDL_MANIFEST.md`.
- **Transplante e Extração do Código Legado:** Consulte `docs/migration/DONOR_EXTRACTION_MAP.md`.
- **Histórico e Justificativas de Decisões:** Consulte os ADRs em `docs/decisions/adrs/` (ADR-001 ao ADR-038).

## 7. BILINGUISMO TÉCNICO CANÔNICO

A base de código e documentação segue uma divisão linguística estrita:
- **Inglês Técnico (English):** Língua oficial para todo o **código-fonte** e elementos de engenharia:
    - Nomes de pastas, arquivos (`.rs`, `.toml`, `.py`, `.json`), crates e módulos.
    - Assinaturas de funções, structs, enums, traits, variáveis e testes.
    - Chaves JSON, esquemas de bancos de dados DDL e nomes de ferramentas MCP.
- **Português Técnico:** Língua oficial para a **comunicação e governança**:
    - Diálogos com o operador humano e relatórios de progresso.
    - Documentações arquiteturais em `docs/` e manuais técnicos.
    - Architectural Decision Records (ADRs).
    - Comentários conceituais de alto nível que expliquem o "porquê" de decisões complexas de design.

## 8. RESILIÊNCIA OPERACIONAL, SINGLE-INSTANCE & HIGIENE DE CONFIGURAÇÃO

Com base no caderno de post-mortems (`docs/architecture/LESSONS_LEARNED_AND_POSTMORTEM.md`):
1. **Proibição de Edições Cegas em Arquivos Estruturados (YAML/TOML):** É terminantemente proibido utilizar substituições simplistas de texto (`starts_with`) em arquivos hierárquicos (como o `config.yaml` do Hermes). Toda mutação deve navegar explicitamente até a chave correta para evitar corrupção sintática de blocos filhos.
2. **Protocolo Single-Instance & Zombie Immunity:** O daemon deve sondar ativamente `http://127.0.0.1:9123/health` caso a porta TCP esteja ocupada. Se a instância já estiver saudável, deve encerrar de forma limpa com código 0 (sem panic). Se for um zumbi, deve instruir o uso de `stop_souls.bat`.
3. **Dupla Identidade de Binários Nativos:** A esteira de compilação release deve disponibilizar tanto o nome de especificação `souls_server.exe` quanto o executável com identidade de produto `souls_engine.exe`.
4. **Execução Acotada de Subprocessos no Windows (Zero Pipe Deadlock / Zero Zumbis):** É **TERMINANTEMENTE PROIBIDO** invocar binários externos (como `llama-completion.exe` ou CLIs) com `.output()` bloqueante sem timeout. Todo subprocesso Rust no Windows DEVE abrir `stdin` como `Stdio::null()`, drenar `stdout` em thread dedicada (prevenindo *deadlock* no buffer de 4 KB de pipe do Windows), aguardar via `child.try_wait()` sob timeout explícito configurável e executar `child.kill()` + `child.wait()` no vencimento.
5. **Verificação Pré-Spec de APIs Externas e Contratos Literais:** Antes de planejar integrações externas ou delegar tarefas entre crates, é **OBRIGATÓRIO** validar (a) o ciclo de vida real/depreciação e restrições de tipo de conta das APIs alvo (ex.: `@gmail.com` vs `WorkspaceEnterprise`), e (b) os identificadores literais de structs, enums e campos em `souls_protocol` para impedir deriva de contrato entre Rust e UI.
6. **Sub-versões no Cargo (SemVer 2.0) e Testes com Variáveis de Ambiente:** Para sub-versões oficiais de 4 dígitos (ex.: `v0.9.2.1`), os arquivos `Cargo.toml` DEVEM usar metadado de build SemVer 2.0 (`0.9.2+1`). Ao executar testes de crates que mutam variáveis de ambiente do processo (como `souls_server`), execute obrigatoriamente `cargo test -p souls_server -- --test-threads=1` para resultados determinísticos.

## 9. LEI DE UX CENTRADA NO HUMANO, FACILITADORES DE ONBOARDING & PROIBIÇÃO DE JARGÃO INTERNO

Capturado via ciclo de auto-aprendizado (`agent-self-learning-loop`) após feedback direto do Arquiteto:
1. **Proibição de Jargão Interno e Códigos Crípticos na UI Humana:** É **TERMINANTEMENTE PROIBIDO** expor nomes internos de protocolo, IDs de RPC ou acrônimos de engenharia na superfície primária do usuário (ex.: `Wiz`, `QA9ei —`, `wXbhsf —`, `FLmJqe`, `GV2`, `BMAD`, `HOTL/HITL`, `Taint Guard`, `PKCE`, `HTTP Range 206`, `sendUpdates=none`, `Routes v2`). A complexidade técnica deve permanecer encapsulada no código e, quando útil para depuração, recolhida dentro de gavetas `<details class="lab-drawer">` discretas; toda interface visível deve usar linguagem humana clara orientada ao benefício prático.
2. **Facilitadores 1-Clique e Fluxos Acionáveis (Zero "MVP Duro"):** Nunca entregue formulários secos exigindo que o usuário descubra onde obter chaves, arquivos JSON ou comandos de terminal. Toda integração externa (Google OAuth, NotebookLM, APIs de nuvem, Maps) DEVE oferecer:
   - Link direto oficial de obtenção (`"Obter chave →"` / `"Abrir Console →"`),
   - Campo inline ou upload/importador de arquivo (`.json`) com botão **"Salvar e Ativar"** ou **"Conectar em 1 clique"**,
   - Passo a passo curto em linguagem humana explicando o porquê da configuração.
3. **Priorização Visual pelo Uso Real do Operador:** Em superfícies de conexão e configuração, os serviços de uso cotidiano imediato (ex.: Conta Google / NotebookLM logo após os CLIs locais) devem vir em prioridade visual acima de catálogos extensos de gateways secundários.
4. **Proibição de "Passou no Teste, Basta":** Testes unitários com mocks não garantem experiência real no Windows. Antes de declarar uma entrega pronta, valide explicitamente no host real resolução de `.exe`/`.cmd`/`.bat`, timeouts realistas de subprocessos (Node/Python/CLIs), `sccache` apontando para `Z:\souls_engine\.souls_data\sccache` e o fluxo visual/HTTP completo no daemon vivo.
5. **Proatividade Multi-Cadência & Controle Humano de Quiet Hours:** Todo loop proativo em segundo plano DEVE adotar heartbeat de cadência múltipla (separando checagens baratas/urgentes de varreduras mais lentas), *gates* temporais para APIs externas pagas, *backoff* isolado por monitor (uma falha nunca pode congelar os demais) e **Quiet Hours configurável e desligável pelo usuário** (`quiet_hours_enabled` + janela horária editável).
6. **Craft Visual "Hermes-Native" & Área Segura Embarcada (`ADR-038`):** A interface web deve harmonizar visualmente com o Hermes Desktop (hierarquia tipográfica clara, respiro, zero empilhamento redundante de barras e respeito estrito à área dos controles de janela do Hermes no modo embarcado).
7. **Separação Estrita de Conteúdo Pessoal no Pacote Público (`ADR-038`):** Personas, contas, cofres Obsidian e caminhos privados do Arquiteto jamais podem integrar o pacote distribuível; o produto entrega exclusivamente templates genéricos.

## 10. GUARDRAILS DE SEGURANÇA ZERO-TRUST, FRONTEND SPA & HIGIENE REFS (CAPTURADOS VIA /learn)

Guardrails transversais capturados em auditoria completa de produção (`v0.9.5`) via ciclo `/learn`:
1. **Confinamento Léxico de Paths & Workspace Root via Ancestrais:** Toda validação de caminho deve normalizar componentes léxicos (`Component::ParentDir`, prefixos UNC/drive e symlinks) contra a raiz descoberta subindo ancestrais até `.git` ou `[workspace]` (nunca confiar apenas em `cwd.join("Cargo.toml")`, que desvia sob `cargo test -p <crate>`).
2. **Sanitização OAuth2 & Redação de PII em Aprovações/Propostas:** Overrides de endpoints OAuth2 externos devem aceitar exclusivamente `https://` fora de loopback, RFC1918 e IPs de metadata (permitindo loopback apenas sob `#[cfg(test)]`), e fluxos `approve`/`reject` devem redatar segredos/PII antes de persistir ou retornar payloads.
3. **Frontend SPA XSS-Free & Acessibilidade de Modais:** É proibido interpolar variáveis externas ou URLs em `href`, `onclick` ou atributos HTML sem `safeHttpUrl()` + `escapeHtml()` + atributos `data-*` com *listeners* delegados; todo modal deve expor `role="dialog" aria-modal="true"` e fechar com `Escape`.
4. **Scripts PowerShell Portáteis (PS 5.1 + PS 7+) & Junctions Seguras:** Scripts `.ps1` em `tools/` devem ser ASCII puro, LF sem BOM, passar no parser AST sem erros, capturar `$LASTEXITCODE` antes de qualquer pipeline `Select-Object`, remover Junctions via `[System.IO.Directory]::Delete($p, $false)` (nunca `Remove-Item -Recurse` sobre `ReparsePoint`), e filtrar `__pycache__`/`.pyc` em sincronizadores de texto.
5. **Higiene ReFS/Cargo (`CARGO_INCREMENTAL=0` + Normalizador Somente Texto):** Sempre exportar `CARGO_INCREMENTAL=0` em builds/testes completos para proteger espaço livre em `Z:\`, e nunca executar normalizadores de LF/BOM sobre extensões binárias (`.exe`, `.pyc`, `.png`, `.ico`, `.onnx`, `.dll`, `.pdb`).
6. **Shutdown Cooperativo em SSE & Fail-Closed em Licenças/AST:** Todo stream SSE deve monitorar `subscribe_shutdown()` dentro de `tokio::select!`; parsers SPDX e análises de impacto (`repo_impact`/`repo_heatmap`) devem operar *fail-closed* quando metadados ou caminhos forem inválidos.
