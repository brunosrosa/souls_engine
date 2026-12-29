# CONTINUATION_PLAYBOOK.md — Guia de Retomada & Prompt Hub (`v0.9.8+4` ➔ `v1.0.0 REAL`)

> **PROPÓSITO:** Ponto único de retomada para iniciar qualquer nova sessão com zero perda de contexto, zero retrabalho entre o pente-fino UX (`?studio=1`) e as entregas atômicas (`v0.9.90` ➔ `v0.9.99` ➔ `v1.0.0`), mantendo sempre a **Dupla Hélice** (rigor bare-metal a serviço de pessoas comuns com atrito zero).
> **MAPA MESTRE:** [SOULS_ENGINE_ROADMAP_NEXT_DELIVERIES.md](file:///Z:/souls_engine/docs/planning/roadmap/SOULS_ENGINE_ROADMAP_NEXT_DELIVERIES.md)
> **ESTADO BASE DE REFERÊNCIA:** `main` em `c2d11f1` (`v0.9.8+3` — Waves 1A, 1B, 2A, 2B, 3 e 4 concluídas; `ADR-039` aprovado para `v0.9.90`).

---

## 1. Higiene de Abertura & Fechamento de Toda Sessão (5 Regras)

1. **Antes de codificar:** conferir `git status -s` (commitar/isolar pendências antes de abrir nova frente) e `GET http://127.0.0.1:9123/health`.
2. **Ordem obrigatória:** Leitura Canônica ➔ Auditoria Empírica no Código/Host ➔ Pesquisa Oficial/Web ➔ Ataque às Premissas ➔ `/grill-me` ➔ `/plan` (SDD + TDD).
3. **Disciplina Bare-Metal:** Single Crate Rule (`1` commit atômico por crate; Onda Transversal só sob ADR aprovado), LF puro sem BOM, `CARGO_INCREMENTAL=0`, `SCCACHE_DIR=Z:\souls_engine\.souls_data\sccache`, zero `Z:` em produção, **nunca parar `Hermes.exe`**.
4. **Sincronização de Versão no Fechamento:** ao concluir uma unidade atômica (`v0.9.9X`), alinhar `Cargo.toml` + `plugin.yaml` do `souls-engine` + `/health.version` e atualizar o checklist deste guia e de `SOULS_ENGINE_ROADMAP_NEXT_DELIVERIES.md`.
5. **Validação no Host Vivo:** nunca encerrar apenas com testes unitários — comprovar no daemon release `:9123`, no navegador/Hermes Desktop real (`?embed=hermes`) e com `clippy -- -D warnings` zerado.

---

## 2. Sequência Integrada Sem Retrabalho (`v0.9.8+4` ➔ `v1.0.0 REAL`)

A ordem abaixo **intercala o pente-fino humano `?studio=1` apenas quando cada tela já recebeu sua arquitetura final**, evitando revisar a mesma superfície duas vezes:

| Ordem | Versão / Sessão | Status | Foco Principal | Telas `?studio=1` Fechadas Aqui | Prompt a Usar |
| :---: | :--- | :---: | :--- | :--- | :---: |
| **0** | **Higiene `main`** | `[ ]` | Revisar/commitar os `.md` locais pendentes (`AGENTS.md`, `HERMES_BUGS_AND_FEEDBACKS.md`, skills) para partir de árvore limpa. | — | Direto |
| **1** | **`v0.9.8+4`** | `[ ]` | Pente-fino humano `?studio=1` no **Uso Diário Core já estável** (+ teste real opcional de Rota B Apps Script / TomTom). | `[02]` Minha Vida, `[03]` Aprovações, `[06]` Cadernos, `[14]` Conexões | **Prompt #1** |
| **2** | **`v0.9.90`** *(ADR-039)* | `[ ]` | Taxonomia Semântica (`Pulso ➔ Fronteira`), Dual-Engine `Strata` + `llama.cpp`, `GpuLeaseController`, Modelo `Deep` 35B+ e Árbitro MoA. | `[07]` Meus Modelos *(já com a cara nova!)* | **Prompt #2** |
| **3** | **`v0.9.91`** | `[ ]` | Hermes SDK, Skill `hermes-sdk`, limpeza de plugins legados (`solstice`, duplicado `desktop-plugins`), **Plugin Unificado `souls-engine`** (`plugin.yaml` v2, zero auto-updater no plugin, `validate/doctor` verdes). | Container Hermes Desktop | **Prompt #2** |
| **4** | **`v0.9.92`** | `[ ]` | **Leitor Visual da LLM Wiki** no Dashboard, re-assinatura `c1` ao editar `SOUL.md`, Inspetor `AGENTS.md` de Workspaces, Google E2E real e fechamento UX das telas restantes. | `[10]` Personalidades, `[11]` Habilidades, `[12]` Auto-Aprendizado, `[13]` Subagentes, `[19]` Cofre, `[08]/[15..23]` Configurações | **Prompt #2** |
| **5** | **`v0.9.93`** | `[ ]` | Dieta Bare-Metal: remover `tiktoken` (ADR-011), centralizar `lopdf`, podar `tokio/full`, `strip="symbols"`, `cargo audit`/`deny`, SAST `174 MB` sob demanda (SHA-256) e fatiamento de `styles.css` / maiores `.js` / `main.rs`. | Regressão visual zero | **Prompt #2** |
| **6** | **`v0.9.94`** | `[ ]` | Unificação Multi-Gateway Hermes (35+ provedores, `model-catalog.json`, tabela `gateway_offerings`, assinaturas `$0` marginais e botão *"Atualizar Catálogos Agora"*). | Sub-aba Cloud Arena (`[07]`) | **Prompt #2** |
| **7** | **`v0.9.95`** | `[ ]` | Simbiose Profunda via SDK: `DelegationProvider` plugando a **Frota Unificada** (`ToolCapableGate` + `LocalPrivacyFence` + `BurstQuotaGuard` + `ParetoBandit` + `MoA`), **Deep Research Push 1-clique**, Ponte `Hermes Mobile` e spike `ContextEngine`. | `[05]` Pesquisa Profunda | **Prompt #2** |
| **8** | **`v0.9.96`** | `[ ]` | Catálogo Hermes (`3.068` plugins) em 3 Camadas (**BMAD 1-clique** c/ `Disclosure` + `requires_env` guiado + Triângulo *Adotar/Integrar/Antropofagizar*) + **Antropofagia Fase 2** (*Deep Analysis ➔ Pacote SDD / Fibra Cordis*). | `[09]` Antropofagia | **Prompt #2** |
| **9** | **`v0.9.97`** | `[ ]` | **Motor de Atuação Real na Tela:** auditar `computer_use/cua` nativo, evoluir `ui_interact` para Windows UIA Patterns (sem roubar cursor) + fallback `Esc` + trava BMAD + `ui_diff` pós-ação + `register_computer_use_provider()`. | `[04]` Voz & Visão | **Prompt #2** |
| **10** | **`v0.9.98`** | `[ ]` | **Primeiro Contato ("WOW"):** `souls_engine_setup.iss` universal (zero `Z:`, sem admin, Hermes 1-clique), Onboarding local (`<= 15 min`, com `Strata`/`Deep` opt-in pós-onboard), **Modo Seguro / Recuperação 1-clique**, Backup/Restore `.zip`, Auto-Update atômico do daemon e OAuth Client ID oficial Zero-CASA (Rota A). | Fluxo Onboarding & Recovery | **Prompt #2** |
| **11** | **`v0.9.99`** *(+1/+2/...)* | `[ ]` | **Alfândega Geral Pré-RC:** VM Windows 11 virgem (Hyper-V NTFS, zero `Z:`, CPU-only 16 GB, sem Hermes), Soak Test multi-dia e hotfixes `v0.9.99+n`. | Todas (`[01]..[23]`) | **Prompt #2** |
| **12** | **`v1.0.0-rc` ➔ `v1.0.0`** | `[ ]` | Beta Pública (relatório anônimo multi-HW em `>= 3` GPUs), assinatura digital (SignPath / Azure Trusted Signing), licenças (incl. `llama.cpp`, `Strata`, SAST), docs 5 min e submissão oficial de `souls-engine` ao `plugin-catalog` do Hermes. | Lançamento | **Prompt #2** |

---

## 3. Melhorias de Horizonte Integradas (Sinergias que Evitam Furos Pré-v1.0)

1. **SLA `<= 15 min` protegido no Onboarding (`v0.9.98` + `ADR-039`):** o instalador/onboarding baixa apenas `llama.cpp` + Starter Pack `Live`/`Pulse`. O motor `Strata` + modelo `Deep` (`35B+`, ~35 GB) aparece como **cartão opt-in pós-onboarding** exclusivamente em máquinas elegíveis (`>= 24 GB RAM` + dGPU `>= 6 GB`).
2. **Frota Unificada inteira no `DelegationProvider` (`v0.9.95`):** conectar não só o `ParetoBandit`, mas também `ToolCapableGate`, `LocalPrivacyFence` (*Cerca Local* para finanças/saúde), `BurstQuotaGuard` e `MoA` diretamente ao `delegate_task` do Hermes — garantindo privacidade até em subagentes.
3. **Google OAuth Client ID Oficial Zero-CASA (`v0.9.98`/`v1.0.0-rc`):** formalizar a publicação do Client ID gratuito (sem escopos CASA) para que terceiros usem a **Rota A 1-Clique** sem JSON próprio (mantendo Rota B Apps Script 60s e Rota C `.ics`/IMAP sempre funcionais como fallback zero-GCP).
4. **Modo Seguro / Recuperação 1-Clique (`v0.9.98`):** opção no `souls_launcher` e no painel para resetar configs/plugins problemáticos preservando 100% da memória L3, LLM Wiki e modelos GGUF — essencial para usuários não-técnicos.
5. **Inventário de Licenças Completo (`v1.0.0`):** cobrir explicitamente `llama.cpp`, `Strata`, sidecars SAST sob demanda (`opengrep`, `biome`, `ruff`, `oxlint`) e modelos Starter Pack.
6. **Versionamento Sincronizado:** cada fechamento `v0.9.9X` atualiza `Cargo.toml`, `plugin.yaml` do `souls-engine` e `/health.version` em conjunto.

---

## 4. Base de Prompt #1 — Sessão de Pente-Fino UX (`?studio=1`, ex.: `v0.9.8+4`)

Use quando o objetivo da sessão for revisar visual, clareza humana e verdade de dados em telas já estáveis:

````markdown
Vamos executar uma **Sessão de Revisão Aba-a-Aba (`?studio=1`)** no **Souls Engine** (`z:\souls_engine`).

### 1. Alvo Desta Sessão
- **Versão / Rodada:** `v0.9.8+4` *(ajuste se necessário)*
- **Superfície(s) Alvo:** `[02] Minha Vida, [03] Central de Aprovações, [06] Meus Cadernos, [14] Contas & Conexões` *(ajuste conforme o bloco desejado)*

### 2. Leitura Obrigatória Inicial (Read-Only)
1. `AGENTS.md` (§0 Dupla Hélice, §1 6 Linhas Vermelhas, §2 Single Crate Rule, §5 VRAM/FinOps, §9 Zero Jargão & UX Humana, §10 Zero-Trust / XSS-Free `data-*`).
2. `docs/planning/CONTINUATION_PLAYBOOK.md` (para alinhar fronteiras e evitar retrabalho com `v0.9.90+`).
3. `docs/product/DESIGN.md`, `docs/product/V098_UX_SYMBIOTIC_STUDIO_AND_DESIGN_PLAYBOOK.md` e `docs/product/UX_AUDIT_MATRIX.md` (Seção 7, `[01]..[23]`).
4. `docs/planning/HERMES_BUGS_AND_FEEDBACKS.md` (seção de fechamento mais recente).

### 3. Método & Guardrails Inegociáveis
1. **4 Dimensões em toda tela revisada:** `D1` Verdade & Matemática dos dados, `D2` Clareza Humana & Zero Jargão (`<details class="lab-drawer">` / popovers `(i)`), `D3` Craft Monolith Noir Vivo + Hermes-Native, `D4` Validação ao vivo no daemon + `browser` (standalone `1600×960` + embed Hermes `1280×860`) com PNGs avulsos inspecionados via `read_file`.
2. **Disciplina Bare-Metal:** Single Crate Rule (`1` commit por crate; docs separados), LF sem BOM, `CARGO_INCREMENTAL=0`, `SCCACHE_DIR=Z:\souls_engine\.souls_data\sccache`, release implantado em dupla identidade (`souls_server.exe` + `souls_engine.exe`), **NUNCA parar `Hermes.exe`** e **NUNCA deixar `?studio=1` ativo por padrão**.
3. **Alfândega Final obrigatória** ao fim das mudanças (console errors `0`, HTTP `>=400` `0`, `clippy -- -D warnings` `0`, atualização de `UX_AUDIT_MATRIX.md` e `CONTINUATION_PLAYBOOK.md`).

### 4. Primeiro Passo Agora
Verifique rapidamente `http://127.0.0.1:9123/health` e `git status -s`, carregue o estado atual da(s) superfície(s) alvo e **aguarde meu JSON de pinos do `?studio=1` + feedback funcional** antes de propor o plano.
````

---

## 5. Base de Prompt #2 — Sessão Atômica de Evolução (`v0.9.90` ➔ `v0.9.99` / `v1.0.0-rc`)

Use para iniciar qualquer unidade atômica do roadmap (`v0.9.90`, `v0.9.91`, ..., `v0.9.99`, `v1.0.0-rc`):

````markdown
# INÍCIO DE SESSÃO ATÔMICA — SOULS ENGINE

**VERSÃO ALVO:** `v0.9.9X` *(substitua pela versão desejada: `v0.9.90`, `v0.9.91`, ..., `v0.9.99`, `v0.9.99+1`, `v1.0.0-rc`)*
**FOCO / OBSERVAÇÕES EXTRAS DO ARQUITETO (opcional):** *(deixe vazio ou informe prioridades extras)*

---

## REGRA DE MODO DESTA FASE
Nesta etapa inicial, opere **100% em modo investigação, pesquisa, diagnóstico e planejamento (read-only)**. **NÃO edite nenhum arquivo de código nem execute mutações no repositório ou no host** até concluirmos o `/grill-me` e eu aprovar o plano final.

Siga rigorosamente as **4 Fases** abaixo em ordem:

### FASE 1 — Leitura Canônica (Docs-as-Guardrails) & Auditoria Empírica Real
1. **Constituição, Playbook & Roadmap:**
   - Releia `AGENTS.md` e `docs/planning/CONTINUATION_PLAYBOOK.md`.
   - Leia em `docs/planning/roadmap/SOULS_ENGINE_ROADMAP_NEXT_DELIVERIES.md`:
     - A subseção **`3.1 Decisões Arquiteturais Consolidadas`**;
     - A especificação completa da **`VERSÃO ALVO`** (e das versões vizinhas para validar dependências);
     - A Seção **`7. Definition of Done (DoD)`**.
2. **Contratos, ADRs & Skills Relacionadas:**
   - Consulte apenas os ADRs (`docs/decisions/adrs/`), contratos (`docs/contracts/MCP_TOOL_CONTRACTS.md`, `docs/storage/SCHEMAS_DDL_MANIFEST.md`, `docs/architecture/CRATES_SPECIFICATION.md`, `docs/product/DESIGN.md`, `docs/product/UX_AUDIT_MATRIX.md`, `docs/planning/HERMES_GATEWAY_UNIFICATION_PLAN.md`) e skills (`.agents/skills/`) diretamente ligados à **`VERSÃO ALVO`**.
3. **Verificação Empírica no Código & Host Vivo (Zero Achismo):**
   - Inspecione o estado real do código com **Source-Side Dehydration** (`souls_ast` outline/symbol/slice ou leituras cirúrgicas).
   - Valide contratos literais em `souls_protocol` e rotas/tools reais em `souls_server`.
   - Se a versão envolver o **Hermes Agent**, inspecione diretamente `%LOCALAPPDATA%\hermes\` (`hermes-agent/`, `plugins/`, `desktop-plugins/`, `profiles/`).

### FASE 2 — Pesquisa Externa (Documentação Oficial Primeiro) & Ataque Crítico às Premissas
1. **Pesquisa Web & Documentação Oficial:**
   - Para APIs externas, crates Rust, recursos do Windows NT/UIA/DXGI/Inno Setup, `Strata`/`llama.cpp`, segurança/licenças ou contratos do Hermes SDK, pesquise a **documentação oficial mais atual** (depreciações, limites de conta/auth, versões estáveis, breaking changes).
2. **Desafio às Premissas (Anti-Slop & Anti-Reengenharia Desnecessária):**
   - Questione criticamente o escopo da `VERSÃO ALVO`: há abordagem mais simples/limpa? Algo que o Hermes já entrega nativamente (Via A Adotar / Via B Integrar)? Há risco oculto de segurança (Zero-Trust / XSS / SSRF / Supply Chain), performance (VRAM WDDM / CPU ociosa / tamanho de binário) ou UX (jargão técnico / atrito para não-programadores)?

### FASE 3 — Raio-X & Entrevista Cirúrgica (`/grill-me`) — PARE AQUI E AGUARDE MINHAS RESPOSTAS
Apresente em Português Técnico claro e objetivo:
1. **Raio-X Factual da `VERSÃO ALVO`:** o que já existe, gaps reais no código/host e achados decisivos da pesquisa externa.
2. **Premissas Questionadas / Recomendações de Refinamento.**
3. **Perguntas `/grill-me`:** apenas decisões genuinamente em aberto (produto/UX, fronteiras Hermes × Souls, trade-offs técnicos ou escopo), **sempre trazendo sua opção recomendada primeiro com o racional técnico e humano**.

**Aguarde minhas respostas antes de gerar o plano final da Fase 4.**

### FASE 4 — Plano Executável Definitivo (`/plan` — SDD + TDD) *(apenas após meu retorno do `/grill-me`)*
Com minhas decisões incorporadas, produza o **Plano Técnico Completo e Executável** contendo:
1. **Valor Humano & Experiência do Usuário (Dupla Hélice):** valor prático no dia a dia, Modo Essencial vs. Avançado e Zero Jargão (`AGENTS.md §9`).
2. **Decisões Congeladas & Contratos Literais:** crates afetadas, structs/DTOs (`souls_protocol`), DDL `STRICT`, rotas REST, tools MCP, arquivos de plugin/UI.
3. **Decomposição em Ondas Atômicas (Single Crate Rule / Onda Transversal + TDD):** arquivos/símbolos, testes (Red ➔ Green ➔ Refactor) e comandos exatos de verificação (`CARGO_INCREMENTAL=0`, `cargo check`, `cargo test`, `cargo test -p souls_server -- --test-threads=1`, `clippy -- -D warnings`, `node --check`, checagem LF sem BOM, `hermes plugins validate/doctor`).
4. **Validação Real no Host Vivo:** prova em `:9123`, navegador/Hermes Desktop real, FinOps/VRAM/CPU e zero `Z:` em produção.
5. **Riscos, Pitfalls & Critérios de Re-Planejamento (`Re-plan if`).**
6. **Gate de Fechamento da `VERSÃO ALVO`:** DoD objetivo + sincronização de versão (`Cargo.toml`/`plugin.yaml`) e atualização de `CONTINUATION_PLAYBOOK.md`, `SOULS_ENGINE_ROADMAP_NEXT_DELIVERIES.md` e `UX_AUDIT_MATRIX.md`.
````
