---
version: alpha
name: "Souls Engine — Monolith Noir"
description: "Identidade visual Hermes-Native acromática de precisão extrema (estilo Raycast/Leica/Linear): preto obsídian puro, bordas especulares prata fina, CTA branco nítido, ciano cirúrgico do mascote Soul e navegação lateral adaptativa."
colors:
  primary: "#FAFAFA"
  secondary: "#22D3EE"
  tertiary: "#A1A1AA"
  neutral: "#070709"
  canvas: "#070709"
  sidebar: "#0C0C0F"
  surface: "#121216"
  elevated: "#1B1B21"
  border: "#27272E"
  textPrimary: "#FAFAFA"
  textSecondary: "#A1A1AA"
  textTertiary: "#8A8A94"
  accentInk: "#070709"
  statusOk: "#34D399"
  statusWarn: "#F59E0B"
  statusDanger: "#F87171"
  domainHome: "#22D3EE"
  domainLife: "#34D399"
  domainResearch: "#818CF8"
  domainModels: "#38BDF8"
  domainSettings: "#A1A1AA"
typography:
  h1:
    fontFamily: "Plus Jakarta Sans, Segoe UI Variable, system-ui, sans-serif"
    fontSize: "1.875rem"
    fontWeight: 600
    lineHeight: 1.15
    letterSpacing: "-0.03em"
  h2:
    fontFamily: "Plus Jakarta Sans, Segoe UI Variable, system-ui, sans-serif"
    fontSize: "1.125rem"
    fontWeight: 600
    lineHeight: 1.3
    letterSpacing: "-0.015em"
  h3:
    fontFamily: "Plus Jakarta Sans, Segoe UI Variable, system-ui, sans-serif"
    fontSize: "1rem"
    fontWeight: 600
    lineHeight: 1.35
    letterSpacing: "-0.015em"
  body-md:
    fontFamily: "Plus Jakarta Sans, Segoe UI Variable, system-ui, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 400
    lineHeight: 1.5
    letterSpacing: "0em"
  body-sm:
    fontFamily: "Plus Jakarta Sans, Segoe UI Variable, system-ui, sans-serif"
    fontSize: "0.8125rem"
    fontWeight: 400
    lineHeight: 1.45
    letterSpacing: "0em"
  caption:
    fontFamily: "Plus Jakarta Sans, Segoe UI Variable, system-ui, sans-serif"
    fontSize: "0.75rem"
    fontWeight: 500
    lineHeight: 1.4
    letterSpacing: "0.02em"
  mono-tabular:
    fontFamily: "JetBrains Mono, Cascadia Code, ui-monospace, monospace"
    fontSize: "0.75rem"
    fontWeight: 500
    lineHeight: 1.4
    letterSpacing: "0em"
rounded:
  xs: "4px"
  sm: "6px"
  md: "8px"
  lg: "10px"
  xl: "14px"
  full: "999px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "24px"
  2xl: "32px"
components:
  topbar-bar:
    backgroundColor: "{colors.canvas}"
    textColor: "{colors.textPrimary}"
    height: "44px"
    padding: "12px"
  sidebar-panel:
    backgroundColor: "{colors.sidebar}"
    textColor: "{colors.textSecondary}"
    width: "218px"
    padding: "12px"
  sidebar-item-active:
    backgroundColor: "{colors.elevated}"
    textColor: "{colors.textPrimary}"
    rounded: "{rounded.md}"
    padding: "8px"
  card-surface:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.textPrimary}"
    rounded: "{rounded.xl}"
    padding: "20px"
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.accentInk}"
    rounded: "{rounded.md}"
    padding: "12px"
  button-primary-hover:
    backgroundColor: "{colors.secondary}"
    textColor: "{colors.accentInk}"
    rounded: "{rounded.md}"
    padding: "12px"
  button-secondary:
    backgroundColor: "{colors.elevated}"
    textColor: "{colors.textPrimary}"
    rounded: "{rounded.md}"
    padding: "12px"
  input-field:
    backgroundColor: "{colors.neutral}"
    textColor: "{colors.textPrimary}"
    rounded: "{rounded.sm}"
    padding: "8px"
  status-pill-ok:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.statusOk}"
    rounded: "{rounded.full}"
    padding: "8px"
  status-pill-warn:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.statusWarn}"
    rounded: "{rounded.full}"
    padding: "8px"
  status-pill-danger:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.statusDanger}"
    rounded: "{rounded.full}"
    padding: "8px"
  domain-chip-home:
    backgroundColor: "{colors.elevated}"
    textColor: "{colors.domainHome}"
    rounded: "{rounded.md}"
    padding: "8px"
  domain-chip-life:
    backgroundColor: "{colors.elevated}"
    textColor: "{colors.domainLife}"
    rounded: "{rounded.md}"
    padding: "8px"
  domain-chip-research:
    backgroundColor: "{colors.elevated}"
    textColor: "{colors.domainResearch}"
    rounded: "{rounded.md}"
    padding: "8px"
  domain-chip-models:
    backgroundColor: "{colors.elevated}"
    textColor: "{colors.domainModels}"
    rounded: "{rounded.md}"
    padding: "8px"
  domain-chip-settings:
    backgroundColor: "{colors.elevated}"
    textColor: "{colors.domainSettings}"
    rounded: "{rounded.md}"
    padding: "8px"
  modal-dialog:
    backgroundColor: "{colors.elevated}"
    textColor: "{colors.textPrimary}"
    rounded: "{rounded.xl}"
    padding: "24px"
  muted-caption:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.textTertiary}"
    rounded: "{rounded.xs}"
    padding: "4px"
  divider-rule:
    backgroundColor: "{colors.border}"
    textColor: "{colors.tertiary}"
    height: "1px"
---

## Overview

O **Souls Engine** adota a personalidade visual **"Monolith Noir"** (decisão de direção de arte aprovada em `v0.9.8`): precisão acromática inspirada em *Raycast*, *Leica* e *Linear*, combinada ao ciano cirúrgico (`#22D3EE`) herdado diretamente do mascote oficial **Soul** ([souls_icon_cyan_128.png](file:///z:/souls_engine/assets/branding/souls_icon_cyan_128.png)) e zero estética "cozy" ou decorativa.

Três pilares estruturais regem toda a interface (`v0.9.8` ➔ `v1.0.0`):
1. **Arquitetura Lateral Adaptativa ("Opção C Refinada"):** barra superior ultrafina de `44 px` e menu lateral esquerdo adaptativo (`218 px` expandido em telas `>= 1180 px`, auto-recolhido para `56 px` com ícones e tooltips em janelas estreitas, preservando preferência manual).
2. **Dupla Camada Cognitiva em 2 Níveis (`ADR-038 D1`):**
   - **Modo Simples (padrão):** exibe apenas 5 áreas humanas (*Início*, *Minha Vida*, *Pesquisa*, *Meus Modelos*, *Configurações*) e os controles essenciais dentro de cada área, com botões `(i)` educativos e zero jargão técnico.
   - **Modo Avançado:** revela a seção **Laboratório** na barra lateral (*Referências*, *Personalidades*, *Habilidades & MCP*, *Auto-Aprendizado*, *Subagentes*, *Conexões & CLIs*) e libera sub-abas, gavetas e telemetria técnica sem perder nenhuma das 23 superfícies existentes.
3. **Harmonia Hermes-Native (`ADR-038 D10`):** eliminação da barra extra redundante do plugin em `adapters/hermes_dashboard_souls`, respeitando integralmente a área segura de `152 px` dos botões nativos (`— □ ×`) da janela *frameless* do Hermes Desktop.

## Colors

A paleta **Monolith Noir** trabalha com neutralidade pura de altíssimo contraste e um único acento cirúrgico ligado à identidade do mascote **Soul**, mantendo contraste WCAG AA (`>= 4.5:1`):

- **Superfícies Neutras Acromáticas (90% da tela):**
  - `canvas` (`#070709` / `oklch(13% 0.004 270)`): fundo principal profundo em obsídian puro sem viés bege ou marrom.
  - `sidebar` (`#0C0C0F` / `oklch(16% 0.004 270)`): coluna lateral com separação precisa por hairline (`1px solid rgba(255, 255, 255, 0.09)`).
  - `surface` (`#121216` / `oklch(18.5% 0.005 270)`): cartões e painéis principais com borda especular superior (`inset 0 1px 0 rgba(255, 255, 255, 0.095)`).
  - `elevated` (`#1B1B21` / `oklch(22.5% 0.006 270)`): modais, popovers `(i)`, barras selecionadas e itens ativos.
  - `border` (`#27272E` sólido / `rgba(255, 255, 255, 0.09)` hairline): contorno limpo de instrumento.
- **Hierarquia Tipográfica:**
  - `textPrimary` (`#FAFAFA`): branco nítido para títulos, números principais e ações primárias (contraste `> 17:1`).
  - `textSecondary` (`#A1A1AA`): descrições, rótulos de apoio e texto secundário (contraste `> 7.2:1`).
  - `textTertiary` (`#8A8A94`): metadados sutis, carimbos de tempo e rótulos uppercase (contraste `>= 5.3:1` sobre `surface` e `canvas`).
- **Acentos & Estados Semânticos (9% estrutura / 1% ação):**
  - `primary` — **Crisp White** (`#FAFAFA` com texto `accentInk` `#070709`, contraste `~19:1`): reservado para botões primários de ação direta (estilo *Linear* / *Vercel*).
  - `secondary` — **Soul Cyan** (`#22D3EE` / `oklch(79% 0.125 208)`): cor cirúrgica oficial dos olhos do mascote **Soul**, foco ativo, modelo padrão selecionado, marcador `"Agora"` na linha do tempo e popovers `(i)`.
  - `statusOk` (**Emerald** `#34D399`), `statusWarn` (**Amber** `#F59E0B`), `statusDanger` (**Coral** `#F87171`): exclusivos para sinalização factual de estado e saúde.
- **Sistema Cromático Semântico Global ("Repouso Silencioso, Foco Nítido" — `v0.9.8+2`):**
  - O Ciano (`#22D3EE`) permanece reservado à identidade **Soul**, foco padrão e barra de comandos (`Capturar`), sem monopolizar cartões ou sub-abas.
  - **Domínios & Funções:** `Início / Soul` (`#22D3EE`), `Minha Vida / Agenda / Economia` (`#34D399`), `Aprovações / Alertas / Atividade Agêntica` (`#F59E0B`), `Pesquisa / Modo Perguntar` (`#818CF8`), `Memória L3 / Voz & Personalidades` (`#A78BFA`), `Meus Modelos / Silício / Hardware` (`#38BDF8`, descolado do Ciano e Esmeralda), `Referências / YouTube / Segurança` (`#FB7185`) e `Configurações` (`#A1A1AA`).
  - **Aplicação:** `.card-icon` e `.home-ico-tile` usam tint suave (`12%` fundo / `28%` borda, zero glow neon); `.pillar-subnav-btn` permanece neutro em repouso e acende a cor do próprio domínio quando ativo; `#home-command-deck` alterna `--deck-accent` entre `Capturar` (`#22D3EE`), `Perguntar` (`#818CF8`) e `Planejar` (`#34D399`).

## Typography

A tipografia rejeita qualquer ornamentalidade ou serifa "cozy", priorizando nitidez de software moderno e precisão numérica:

- **Família UI:** `'Plus Jakarta Sans', 'Segoe UI Variable', system-ui, -apple-system, sans-serif` — geométrica contemporânea com leitura confortável em português.
- **Família Numérica/Técnica:** `'JetBrains Mono', 'Cascadia Code', ui-monospace, monospace` com `font-variant-numeric: tabular-nums` obrigatório em preços (`$/1M`), horários, temperaturas (`°C`), VRAM (`GB`), contagens e atalhos `<kbd>`.
- **Escala:**
  - `h1` (`1.875rem` / `30px`, peso `600`, tracking `-0.03em`): saudação e títulos principais de estúdio.
  - `h2` (`1.125rem` / `18px`, peso `600`, tracking `-0.015em`): cabeçalho de painel principal.
  - `h3` (`1rem` / `16px`, peso `600`): título de cartão ou seção.
  - `body-md` (`0.875rem` / `14px`, peso `400`, line-height `1.5`): leitura padrão e descrições humanas.
  - `body-sm` (`0.8125rem` / `13px`): itens de menu, tarefas e tabelas densas.
  - `caption` (`0.75rem` / `12px`, peso `500`): rótulos de instrumento, badges e metadados.

## Layout

- **Ritmo Espacial:** grade estrita de `4px / 8px` (`--space-1` a `--space-8`), respiro de `20px` a `24px` entre colunas e largura máxima confortável (`1280px`).
- **Topo Ultrafino (`44px`):** botão de recolher/expandir lateral, ícone e nome da área atual, atalho `Ctrl+K`, chave `Simples / Avançado` e, no Hermes Desktop, botão discreto `Abrir fora` + reserva obrigatória de `152px` (`144px` + `8px`).
- **Barra Lateral Adaptativa (`218px` ↔ `56px`):** exibe o mascote oficial **Soul** (`souls_icon_cyan_128.png`) no topo, *Uso Diário* (5 áreas), *Laboratório* (Modo Avançado) e rodapé fixo com *Aprovações* e *Saúde do PC*.
- **Composição por Arquétipo:** a tela *Início* separa claramente ação/dia (**Operate**, coluna esquerda ~62% com Barra de Comando `⌘` + Linha do Tempo *Seu Dia*) de instrumentos de acompanhamento (**Monitor**, coluna direita ~38% com *Assistente Padrão* + bloco unificado *Pulso do Motor*).

## Elevation & Depth

- **Bordas Especulares (*Edge-Lit Dark*):** superfícies `surface` e `recessed` recebem borda fina prata (`rgba(255, 255, 255, 0.09)`) somada a brilho especular superior de `1px` (`inset 0 1px 0 rgba(255, 255, 255, 0.095)`).
- **Zero Caixas Aninhadas:** métricas relacionadas (*Economia Real*, *Sua Memória*, *Seu Computador*) dividem um único painel com separadores `1px solid` horizontais e barras proporcionais reais.
- **Elevação Flutuante:** popovers `(i)`, `Saúde do PC`, paleta `Ctrl+K` e modais utilizam fundo `elevated` (`#1B1B21`), `backdrop-filter: blur(4px)` no backdrop e fechamento por `Escape`.

## Shapes

- `4px` (`xs`): chips `<kbd>`, barras de progresso.
- `6px` (`sm`): inputs, botões compactos e badges internos.
- `8px` (`md`): botões primários `#FAFAFA`, itens da lateral, blocos de eventos.
- `10px` (`lg`): popovers `(i)` e banners inline.
- `14px` (`xl`): cartões principais do estúdio, Command Deck e modais.
- `999px` (`full`): pílulas de status e botões circulares `(i)`.

## Components

- **Mascote Oficial Inegociável (`souls_icon_cyan_128.png`):** nunca substituir o mascote **Soul** por ícones genéricos ou estrelinhas; na barra de comando rápida usa-se o símbolo vetorial centralizado `⌘` (`#icon-command`).
- **Botões Educativos `(i)`:** pontos-chave do Modo Simples oferecem um botão circular `(i)` com popover explicando em português direto de onde vem o dado e para que serve.
- **Gavetas Técnicas (`<details class="lab-drawer">`):** métricas brutas ficam recolhidas ou abaixo do divisor de Modo Avançado.
- **Modais Acessíveis (`AGENTS.md §10.3`):** `role="dialog"`, `aria-modal="true"`, fechamento via `Escape`, listeners delegados via `data-*` e sanitização com `escapeHtml()` / `safeHttpUrl()`.

## Motion, Presence & Tactility ("Monolith Noir Vivo")

Apreciação estética e presença viva oficial do Souls Engine (`v0.9.8+`) — mantendo intacta a neutralidade obsídian e o rigor factual:

### As 9 Camadas Aprovadas (A–I)
- **A — Presença do Soul:** base obsídian própria com halo ciano respiratório suave e órbita fina indicando motor ativo; reage sutilmente ao foco da barra de comandos (escutando) e à conclusão de ações (pulso ciano).
- **B — Voz Pessoal do Soul:** frase curta, humana e contextual na abertura usando o **nome ou apelido aprendido** do usuário (lido exclusivamente de `USER.md`/memória L3 — nunca fixo no código) combinada a dados reais do momento, podendo ser refinada por SLM local compacto em CPU AVX2 (`0 MB VRAM`, cacheada por período/contexto com timeout curto) com *fallback* determinístico instantâneo.
- **C — Spotlight no Cursor:** brilho ciano sutil acompanhando o ponteiro ao longo das bordas hairlines dos cards.
- **D — Profundidade Atmosférica:** grade de pontos ultrafina mascarada com iluminação ambiente discreta no topo, sem poluição visual.
- **E — Barra de Comandos Viva:** feixe ciano perimetral contínuo no foco (`@property --ang` / `conic-gradient`), indicador deslizante entre os modos (`Anotar`, `Pesquisar`, `Comandos`) e transição suave do ícone.
- **F — Anel de Economia Real:** anel SVG animado até o percentual real executado localmente ou em cache.
- **G — Constelação da Memória:** partículas em `<canvas>` na proporção real entre fatos, notas e conexões do cofre, emitindo pulso luminoso ao registrar novas memórias.
- **H — Traço Térmico ao Vivo:** linha contínua dos últimos minutos alimentada pelo stream real SSE `/api/v1/telemetry/stream`.
- **I — Entrada Coreografada:** escalonamento leve (*stagger*) na entrada dos blocos e contadores `tabular-nums` que rolam suavemente até o valor real.

### Micro-Interações Globais de Botões, Janelas & Feedback (Padrão das 23 Superfícies)
- **Botões Primários `#FAFAFA`:** *sheen* especular diagonal no hover, feedback tátil de pressão (`scale(0.975)`) e *morphing* de confirmação inline (`✓`) quando aplicável.
- **Modais & Paleta `Ctrl+K`:** desfoque progressivo de fundo, entrada *spring zoom-rise* (`cubic-bezier(0.16, 1, 0.3, 1)`), borda superior especular ciano, *stagger* na lista, navegação completa por teclado (`↑`/`↓`/`Enter`/`Esc`) e destaque deslizante.
- **Popovers `(i)` e Drawers Ancorados:** abertura ancorada com micro-escala, explicação humana clara e origem factual do dado.
- **Cockpit Unificado *Frota Ativa* & *Frota & Estratégia*:** na Home, um único cartão consolida `Orquestrador · Brain Model`, `Plano B (Fallback)`, `Workers (Subagentes)`, pílulas compactas de `Provedores Conectados` (máx. 4 + overflow `+N`, com sonda live Free/Paid no Gemini) e popover dinâmico `Sincronizar com Hermes`. Em `Meus Modelos`, a sub-aba `Frota & Estratégia` apresenta os 11 slots auxiliares em 4 grupos humanos (*Olhos & Voz*, *Memória & Contexto*, *Automação & Tarefas*, *Qualidade & Curadoria*), toggle de `Cerca Local (100% Offline)`, preview modal em 1 clique e o **Compositor Visual de Conselho (MoA)** em 3 arquétipos (`Local 0-Swap / Dual-Silicon / Sequencial`, `Híbrido` sem proxy L7 e `Cloud` nativo).
- **Toasts Vivos:** entrada deslizada com barra de progresso regressiva pausável quando o cursor repousa sobre o aviso.
- **Chave `Simples ↔ Avançado`:** botão único animado com alternância cromática semântica (ciano **Essencial** ↔ roxo/índigo **Avançado**) e revelação escalonada da seção **Laboratório**.

### Leis de Polimento Capturadas com o Arquiteto (`v0.9.8` — Feedback Simbiótico)
- **Empilhamento Harmônico em 2 Linhas (Zero `" • "` em Caixas Estreitas):** nunca concatenar duas métricas ou qualificadores com `•` ou `/` quando houver risco de quebra feia; usar linha principal (`.stat-stack-main`) + linha secundária empilhada (`.stat-stack-sub`).
- **Respiro Número + Rótulo:** sempre manter espaçamento explícito (`gap >= 5px`) entre contagem numérica e palavra (ex.: `0` + `pendências`), nunca texto colado.
- **Badges & Controles Vivos:** contadores `> 0` (ex.: aprovações pendentes) recebem destaque cromático + pulso discreto (`.has-pending`); grupos de filtros/segmentos usam cor semântica ativa e transição tátil; containers com `translateY(-1px)` no hover reservam padding vertical para não cortar a borda superior.
- **Transparência Financeira & Copys Humanos:** distinguir sempre estimativa local heurística do faturamento real auditado da API (`hermes_finops`), explicando métricas como `E³` diretamente nos popovers `(i)` (*o que é*, *para que serve*, *como usar*).
- **Estúdio Simbiótico (`?studio=1`) Não-Destrutivo:** abrir por padrão em modo `Navegar` (`Alt+Clique` fixa pino a qualquer momento sem bloquear cliques normais de abas e botões).

### Governança Neuro-Inclusiva (2e/TDAH)
- **Dois níveis de intensidade:** **Vivo** (padrão) e **Sóbrio** (reduz brilho, halos e amplitude de movimento, preservando clareza).
- **Respeito ao sistema & bateria:** suspensão automática de loops `requestAnimationFrame` quando `document.hidden` for verdadeiro e acatamento integral de `@media (prefers-reduced-motion: reduce)`.

## Do's and Don'ts

- **Faça (Do):** use linguagem humana clara, números tabulares reais vindos do backend (zero gráficos ou curvas decorativas falsas) e preserve 100% da telemetria no Modo Avançado.
- **Não faça (Don't):** nunca use tons bege/"cozy", serifa itálica ornamental, estrelinhas como substituto da marca Soul, gradientes roxo/azul slop ou sobrecarga visual sem hierarquia.
