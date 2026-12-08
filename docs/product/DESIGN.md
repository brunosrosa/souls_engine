---
version: alpha
name: "Souls Engine — Sovereign Warm Slate"
description: "Identidade visual Hermes-Native de precisão silenciosa e calor humano: grafite levemente aquecido, ícones SVG Duotone minerais e navegação lateral adaptativa."
colors:
  primary: "#D89B52"
  secondary: "#67B8CD"
  tertiary: "#A7A49E"
  neutral: "#0E0E11"
  canvas: "#0E0E11"
  sidebar: "#131317"
  surface: "#16161B"
  elevated: "#1D1D23"
  border: "#2A292E"
  textPrimary: "#F3F1EC"
  textSecondary: "#A7A49E"
  textTertiary: "#8A867F"
  accentInk: "#18130D"
  statusOk: "#55A583"
  statusWarn: "#D89B52"
  statusDanger: "#E06C75"
  domainHome: "#67B8CD"
  domainLife: "#5DB08D"
  domainResearch: "#D89B52"
  domainModels: "#78A8D8"
  domainSettings: "#9CA3AF"
typography:
  h1:
    fontFamily: "Segoe UI Variable, Inter, system-ui, sans-serif"
    fontSize: "1.5rem"
    fontWeight: 600
    lineHeight: 1.2
    letterSpacing: "-0.02em"
  h2:
    fontFamily: "Segoe UI Variable, Inter, system-ui, sans-serif"
    fontSize: "1.125rem"
    fontWeight: 600
    lineHeight: 1.3
    letterSpacing: "-0.015em"
  h3:
    fontFamily: "Segoe UI Variable, Inter, system-ui, sans-serif"
    fontSize: "0.9375rem"
    fontWeight: 600
    lineHeight: 1.35
    letterSpacing: "-0.01em"
  body-md:
    fontFamily: "Segoe UI Variable, Inter, system-ui, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 400
    lineHeight: 1.5
    letterSpacing: "0em"
  body-sm:
    fontFamily: "Segoe UI Variable, Inter, system-ui, sans-serif"
    fontSize: "0.8125rem"
    fontWeight: 400
    lineHeight: 1.45
    letterSpacing: "0em"
  caption:
    fontFamily: "Segoe UI Variable, Inter, system-ui, sans-serif"
    fontSize: "0.75rem"
    fontWeight: 500
    lineHeight: 1.4
    letterSpacing: "0.02em"
  mono-tabular:
    fontFamily: "Cascadia Code, JetBrains Mono, ui-monospace, monospace"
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
    width: "212px"
    padding: "12px"
  sidebar-item-active:
    backgroundColor: "{colors.elevated}"
    textColor: "{colors.textPrimary}"
    rounded: "{rounded.md}"
    padding: "8px"
  card-surface:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.textPrimary}"
    rounded: "{rounded.lg}"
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
    rounded: "{rounded.lg}"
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

O **Souls Engine** adota a personalidade visual **"Sovereign Precision & Warm Calm"** sob o sistema **Sovereign Warm Slate**: precisão silenciosa de instrumento de engenharia (inspirada em *Linear*, *Raycast* e *Hermes Desktop*) combinada com acolhimento humano para pessoas curiosas não-programadoras.

Três pilares estruturais regem toda a interface (`v0.9.8` ➔ `v1.0.0`):
1. **Arquitetura Lateral Adaptativa ("Opção C Refinada"):** barra superior ultrafina de `44 px` e menu lateral esquerdo adaptativo (`212 px` expandido em telas `>= 1180 px`, auto-recolhido para `56 px` com ícones e tooltips em janelas estreitas, preservando preferência manual).
2. **Dupla Camada Cognitiva em 2 Níveis (`ADR-038 D1`):**
   - **Modo Simples (padrão):** exibe apenas 5 áreas humanas (*Início*, *Minha Vida*, *Pesquisa*, *Meus Modelos*, *Configurações*) e os controles essenciais dentro de cada área, sem jargão técnico.
   - **Modo Avançado:** revela a seção **Laboratório** na barra lateral (*Referências*, *Habilidades & MCP*, *Personalidades*, *Auto-Aprendizado*, *Subagentes*, *Conexões & CLIs*) e libera as sub-opções e gavetas técnicas dentro de cada área, sem perder nenhuma das 23 superfícies existentes.
3. **Harmonia Hermes-Native (`ADR-038 D10`):** eliminação da barra extra redundante do plugin em `adapters/hermes_dashboard_souls`, respeitando integralmente a área segura de `152 px` dos botões nativos (`— □ ×`) da janela *frameless* do Hermes Desktop.

## Colors

A paleta **Sovereign Warm Slate** equilibra neutralidade quente de longo uso (reduzindo fadiga ocular) com acentos minerais suaves e contraste WCAG AA (`>= 4.5:1`):

- **Superfícies Neutras Quentes (90% da tela):**
  - `canvas` (`#0E0E11` / `oklch(16.2% 0.006 270)`): fundo principal silencioso em grafite levemente aquecido.
  - `sidebar` (`#131317` / `oklch(18.5% 0.007 270)`): coluna lateral com separação sutil por hairline (`1px solid rgba(245, 240, 232, 0.08)`).
  - `surface` (`#16161B` / `oklch(20% 0.007 270)`): cartões e agrupamentos principais.
  - `elevated` (`#1D1D23` / `oklch(23% 0.008 270)`): modais, popovers, barras de ferramentas flutuantes e itens selecionados.
  - `border` (`#2A292E` sólido / `rgba(245, 240, 232, 0.08)` hairline): contorno discreto sem ruído luminoso.
- **Hierarquia Tipográfica:**
  - `textPrimary` (`#F3F1EC` / `oklch(95.5% 0.008 85)`): marfim suave para títulos e leitura principal (contraste > `15:1` sobre `surface`).
  - `textSecondary` (`#A7A49E`): descrições, rótulos de apoio e texto secundário (contraste > `6.5:1`).
  - `textTertiary` (`#8A867F`): metadados sutis, carimbos de tempo e legendas auxiliares (contraste `>= 4.5:1` garantido sobre `surface` e `canvas`).
- **Acentos & Estados Semânticos (9% estrutura / 1% ação):**
  - `primary` — **Âmbar Soberano** (`#D89B52` / `oklch(74% 0.105 72)` com texto `accentInk` `#18130D`, contraste `~7.8:1`): reservado para a ação principal da tela e destaques humanos.
  - `secondary` — **Ciano Mineral** (`#67B8CD` / `oklch(74% 0.08 212)`): identidade do mascote Souls, telemetria local e indicadores de sistema.
  - `statusOk` (**Verde Sálvia** `#55A583`), `statusWarn` (**Âmbar** `#D89B52`), `statusDanger` (**Coral Contido** `#E06C75`): usados exclusivamente para sinalizar estado real, nunca como decoração.
- **Ícones Duotone por Domínio (Cores Minerais Suaves, Zero Neon):**
  - `Início` (`#67B8CD`), `Minha Vida` (`#5DB08D`), `Pesquisa` (`#D89B52`), `Meus Modelos` (`#78A8D8`), `Configurações` (`#9CA3AF`). Os domínios de Laboratório reutilizam essa mesma escala mineral dessaturada com `fill-opacity: 0.16` sobre fundo neutro.

## Typography

A tipografia prioriza legibilidade imediata em português e alinhamento numérico rigoroso em tabelas financeiras e métricas de silício:

- **Família UI:** `'Segoe UI Variable', 'Inter', system-ui, -apple-system, sans-serif` — limpa, nativa no Windows 11 e sem peso ornamental excessivo.
- **Família Numérica/Técnica:** `'Cascadia Code', 'JetBrains Mono', ui-monospace, monospace` com `font-variant-numeric: tabular-nums` obrigatório em preços (`$/1M`), temperaturas (`°C`), VRAM (`GB`), contagens e atalhos de teclado.
- **Escala:**
  - `h1` (`1.5rem` / `24px`, peso `600`, tracking `-0.02em`): título da área aberta.
  - `h2` (`1.125rem` / `18px`, peso `600`, tracking `-0.015em`): cabeçalho de seção principal.
  - `h3` (`0.9375rem` / `15px`, peso `600`): título de cartão ou grupo.
  - `body-md` (`0.875rem` / `14px`, peso `400`, line-height `1.5`): texto padrão de leitura e descrições.
  - `body-sm` (`0.8125rem` / `13px`): itens de menu, tabelas densas e sub-abas.
  - `caption` (`0.75rem` / `12px`, peso `500`): rótulos de formulário, badges e metadados mínimos (nunca texto funcional abaixo de `12px`).

## Layout

- **Ritmo Espacial:** grade estrita de `4px / 8px` (`--space-1` a `--space-8`), com `20px` a `24px` de respiro entre blocos principais e largura máxima confortável de leitura (`1120px` a `1280px`) para evitar linhas intermináveis em monitores ultrawide.
- **Topo Ultrafino (`44px`):** contém apenas o botão de recolher/expandir lateral, ícone e nome da área atual, atalho de busca `Ctrl+K`, chave `Modo Simples / Modo Avançado` e, quando embarcado no Hermes Desktop, botão discreto `Abrir fora` seguido da **reserva obrigatória de `152px`** (`144px` dos controles `— □ ×` + `8px` de folga).
- **Barra Lateral Adaptativa (`212px` ↔ `56px`):**
  - Expandida (`212px`) em janelas `>= 1180px`, agrupando *Uso Diário* (5 áreas), *Laboratório* (apenas no Modo Avançado) e rodapé fixo com *Aprovações* e *Saúde do PC* (`PC livre · °C · VRAM`).
  - Auto-recolhida (`56px` só ícones SVG Duotone + tooltips acessíveis) abaixo de `1180px`, preservando alternância manual em `localStorage`.
- **Composição por Arquétipo:** telas de acompanhamento (*Início*, *Modelos*) usam fluxo assimétrico *Monitor + Operate* (coluna principal acionável + coluna lateral calma), nunca "hero de marketing + 3 cartões idênticos".

## Elevation & Depth

- **Hierarquia por Luminância, não por Sombras:** superfícies em repouso (`canvas` ➔ `sidebar` ➔ `surface`) são planas e diferenciadas por passos de luminância e bordas hairline de `1px` em `8%` de opacidade marfim (`rgba(245, 240, 232, 0.08)`).
- **Zero Caixas Aninhadas:** evite colocar cartões com borda dentro de outros cartões com borda; use divisores horizontais (`hairline-t` / `divide-y`) para listar ações e métricas relacionadas dentro de uma mesma superfície.
- **Elevação Reservada a Camadas Flutuantes:** apenas popovers (`Saúde do PC`), command palette (`Ctrl+K`), toasts e modais utilizam fundo `elevated` (`#1D1D23`) com borda mais nítida (`15%`) e sombra difusa de recorte.

## Shapes

- **Contenção Geométrica:** raios consistentes por função sem excesso de arredondamento decorativo:
  - `4px` (`xs`): chips compactos, atalhos `<kbd>`, micro-barras de progresso.
  - `6px` (`sm`): inputs, selects, botões compactos de tabela e itens da barra lateral.
  - `8px` (`md`): botões primários/secundários, sub-tabs e superfícies elevadas internas.
  - `10px` (`lg`): cartões principais, modais e popovers.
  - `14px` (`xl`): moldura externa em previews e embeds.
  - `999px` (`full`): exclusivamente pílulas de status e pontos indicadores (`status-dot`).

## Components

- **Ícones Vetoriais SVG Duotone (`components/icons.svg`):** uso obrigatório de `uiIcon()` (`stroke-width: 1.75`, preenchimento interno `0.14–0.18`). Emojis na interface são proibidos.
- **Sub-tabs em 2 Níveis:** na barra de sub-opções dentro de *Minha Vida*, *Pesquisa*, *Meus Modelos* e *Configurações*, as opções avançadas ficam ocultas no Modo Simples e aparecem claramente sinalizadas no Modo Avançado.
- **Gavetas Técnicas (`<details class="lab-drawer">`):** métricas brutas de engenharia (`SHA`, `WDDM`, `NVML`, payloads JSON, comandos CLI) permanecem recolhidas por padrão em gavetas discretas, nunca competindo com o texto humano principal.
- **Estados Vazios Educativos:** toda lista vazia explica em 1–2 frases humanas o que aparece ali quando houver atividade e oferece 1 botão claro de próximo passo.
- **Modais Acessíveis (`AGENTS.md §10.3`):** todo diálogo possui `role="dialog"`, `aria-modal="true"`, foco gerenciado, fechamento via `Escape` e zero `onclick` inline com interpolação de strings externas.

## Do's and Don'ts

- **Faça (Do):** traduza todo termo interno no Modo Simples para benefício real do dia a dia (ex.: *"Memória de vídeo usada"* em vez de *"Alocação de VRAM sob WDDM"*; *"PC livre"* em vez de *"Quiet / Nominal Zone"*), aplicando o filtro `humanizer` contra frases artificiais de IA.
- **Faça (Do):** valide toda superfície nova ou refatorada nas 4 dimensões de `docs/product/UX_AUDIT_MATRIX.md` contra o daemon vivo em `127.0.0.1:9123`.
- **Não faça (Don't):** nunca use gradientes roxo/azul neon, glow colorido em botões/abas, bordas laterais coloridas decorativas (`accent rail`), mais de 2 faixas de navegação no topo ou exposição do overlay dev-only `?studio=1` para usuários finais.
- **Não faça (Don't):** nunca delete funcionalidades avançadas existentes ao simplificar a visão padrão — tudo permanece acessível em 1 clique pelo **Modo Avançado**.
