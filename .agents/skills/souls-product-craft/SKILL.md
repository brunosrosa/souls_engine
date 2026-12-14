---
name: souls-product-craft
description: Playbook exclusivo de acabamento de produto, design Monolith Noir, voz humana PT-BR, neuro-inclusão 2e/TDAH e validação das 4 dimensões do Souls Engine (v0.9.8+).
version: 1.0.0
author: Souls Engine Team
license: MIT
platforms: [windows, linux, macos]
---

# Souls Product Craft — Padrão Oficial de UI/UX do Souls Engine

## When to Use

Ative esta skill obrigatoriamente antes de criar, editar ou auditar qualquer tela, componente HTML/CSS/JS, texto de interface, estado vazio, tooltip ou integração visual do Souls Engine (`crates/souls_server/src/templates/` e `adapters/hermes_dashboard_souls/`).

Não use para alterações puramente internas de banco de dados, kernel Win32 ou algoritmos sem impacto em interface ou texto voltado ao usuário.

## Constitutional & SSOT Anchors

1. **`docs/product/DESIGN.md`** — Tokens normativos *Monolith Noir Vivo*, escala tipográfica, layout `44px + sidebar 218px/56px`, reserva `152px` do Hermes Desktop e regras anti-slop.
2. **`docs/product/V098_UX_SYMBIOTIC_STUDIO_AND_DESIGN_PLAYBOOK.md`** — Ordem estrita *Macro ➔ Modo Simples ➔ Auditoria 1x1*, uso de `.png` avulso fatiado por dobras e overlay `?studio=1`.
3. **`AGENTS.md` (§9 e §10.3)** — Lei Zero Jargão, facilitadores 1-clique, XSS-free e acessibilidade de modais.

## Procedure

### 1. Disciplina Visual ("Monolith Noir" — Precisão Raycast/Leica, Zero AI Slop)
- Use exclusivamente os tokens definidos em `docs/product/DESIGN.md` (`#070709` canvas, `#0C0C0F` sidebar, `#121216` surface, `#1B1B21` elevated, `#FAFAFA` texto e CTA primário nítido, `#A1A1AA` secundário, `#22D3EE` Soul Cyan cirúrgico e `#34D399` Emerald para status saudável), com bordas especulares `inset 0 1px 0 rgba(255, 255, 255, 0.095)`.
- Preserve sempre o mascote oficial **Soul** (`souls_icon_cyan_128.png`) na marca e utilize ícones vetoriais Duotone de `crates/souls_server/src/templates/components/icons.svg` via `uiIcon()`. Nunca substitua o mascote por estrelinhas, nunca use estética bege/"cozy", serifa itálica ornamental ou emojis crus.
- Evite caixas aninhadas dentro de caixas e gráficos decorativos sem lastro real: prefira painéis de instrumentos unificados com divisores `1px solid` sutis (`rgba(255, 255, 255, 0.09)`) e barras proporcionais reais.
- Inclua botões educativos **`(i)`** discretos e acessíveis nos indicadores e seções-chave do Modo Simples para explicar em português claro o propósito e a origem real de cada dado.
- Respeite a neuro-inclusão (2e/TDAH): limite a densidade simultânea acima da dobra, evite badges piscando ou múltiplas cores competindo pela atenção e use `tabular-nums` em toda métrica.

### 1B. Camadas Vivas & Tato do Produto ("Monolith Noir Vivo")
- Aplique de forma consistente nas 23 superfícies as **9 Camadas (A–I)** e o padrão tátil de janelas descritos em `docs/product/DESIGN.md`:
  - **Presença & Voz Pessoal (A–B):** halo respiratório no mascote + frase humana personalizada com o nome/apelido aprendido de `USER.md`/memória L3 (via SLM local CPU `0 MB VRAM` cacheada + *fallback* determinístico, jamais hardcoded no código).
  - **Atmosfera, Spotlight & Barra Viva (C–E):** grade sutil mascarada, borda reativa ao cursor, feixe ciano no foco da barra de comandos e pill deslizante de modos.
  - **Visualizações Lastreadas (F–I):** anel de economia real, constelação de memória com pulso ao salvar, traço térmico via SSE e contadores com *stagger* suave.
  - **Janelas, Botões & Toasts:** *sheen* + `scale(0.975)` + morph `✓` em CTAs `#FAFAFA`, modais/paleta `Ctrl+K` com *spring zoom-rise* e teclado completo (`↑`/`↓`/`Enter`/`Esc`), popovers `(i)` ancorados, toasts com barra regressiva pausável no hover e modos `Vivo` / `Sóbrio` com respeito a `document.hidden` e `prefers-reduced-motion`.

### 2. Dupla Camada Cognitiva (Modo Simples vs. Modo Avançado)
- **Modo Simples (padrão):** exibe as 5 áreas humanas (*Início*, *Minha Vida*, *Pesquisa*, *Meus Modelos*, *Configurações*) e apenas os controles essenciais dentro de cada tela.
- **Modo Avançado:** preserva 100% das 23 superfícies e controles laboratoriais (seção *Laboratório* na lateral + sub-opções avançadas dentro das áreas + `<details class="lab-drawer">`). Nunca remova recursos ao simplificar o padrão.

### 3. Lei Zero Jargão & Filtro `humanizer`
Antes de publicar qualquer título, subtítulo, tooltip ou estado vazio no Modo Simples:
- Substitua termos de engenharia pelo benefício humano direto:
  - `WDDM / Alocação de VRAM` ➔ `Memória de vídeo usada`
  - `NVML Watchdog / Throttle` ➔ `Temperatura do computador`
  - `HostResourceGovernor (Quiet/Active/HeavyLoad)` ➔ `PC livre / em uso / ocupado`
  - `FrozenMemorySnapshot / Recall L3` ➔ `Memória pessoal protegida`
  - `Antropofagia Digital` (rótulo simples) ➔ `Referências` (ou *Estudo de Projetos*)
  - `BMAD Agent Inbox` ➔ `Caixa de Aprovações`
  - `E³ / FinOps` ➔ `Economia e eficiência`
- Passe o texto pelo filtro anti-AI-isms (`humanizer`): corte frases promocionais, travessões excessivos (`—`), listas com rótulo em negrito repetitivo e aberturas robóticas. Prefira voz ativa direta e frases curtas.

### 4. Segurança Frontend & Higiene (`AGENTS.md §10.3`)
- Toda interpolação de dado dinâmico em HTML deve passar por `escapeHtml()` ou usar `textContent`.
- Links externos devem passar por `safeHttpUrl()`.
- Eventos devem usar `data-*` com listeners delegados (nunca `onclick="fn('${var}')"`).
- Modais devem declarar `role="dialog" aria-modal="true"` e fechar com `Escape`.
- O overlay de desenvolvimento (`?studio=1` / `/dev/studio.js`) deve permanecer estritamente isolado e retornar `404` fora de desenvolvimento, abrindo por padrão em modo `Navegar` (`Alt+Clique` para pinar sem sequestrar cliques normais).

### 4.1 Regras de Acabamento Simbiótico (Capturadas na Auditoria v0.9.8)
- **Empilhamento em 2 Linhas (Zero `" • "` quebrando):** em boxes de estatística e subtítulos curtos, empilhar linha principal + linha secundária em vez de juntar duas métricas com `•` ou `/`.
- **Respiro Numérico e Estado Vivo:** aplicar `gap` explícito entre número e rótulo; dar destaque cromático + pulso discreto em badges quando `count > 0` (`.has-pending`); reservar `3px` de folga vertical em containers com `hover: translateY(-1px)` para evitar corte da borda superior.
- **Popovers `(i)` Úteis & Verdade Financeira:** todo `(i)` deve responder *o que é*, *para que serve* e *como age no dia a dia*; distinguir estimativa local heurística de gasto real de API.
- **Documentação Oficial Primeiro (Imperativo Padrão):** antes de assumir comportamento de SDKs, navegadores, Electron, APIs ou extensões externas (ex.: Hermes Desktop `@hermes/plugin-sdk`, Chrome/Electron drag-regions, APIs cloud), consultar obrigatoriamente a documentação oficial mais recente e/ou o código-fonte real instalado no host.

### 5. Ciclo de Auditoria em 4 Dimensões (`docs/product/UX_AUDIT_MATRIX.md`)
Nenhuma tela pode ser marcada como concluída sem passar pelas 4 dimensões:
1. **Verdade dos Dados, Cálculos, Filtros & Recomendações** (conferir a matemática no backend Rust).
2. **Clareza Humana & Zero Jargão** (incluindo estado vazio útil e gavetas técnicas recolhidas).
3. **Craft Visual & Responsividade** (navegador standalone + embarcado no Hermes Desktop com `152px` livres no topo direito).
4. **Teste Prático Real no Daemon Vivo** (`http://127.0.0.1:9123/`, `0` erros de console e evidência `.png` avulsa fatiada por dobras).

## Verification

- Rodar `npx -y -p @google/design.md designmd lint docs/product/DESIGN.md` sem erros (`broken-ref = 0`).
- Validar JS concatenado/modular com `node --check` e suíte Rust com `CARGO_INCREMENTAL=0 cargo test -p souls_server -- --test-threads=1` + `cargo clippy -p souls_server --all-targets -- -D warnings`.
- Verificar visualmente no daemon vivo (`http://127.0.0.1:9123/`) com screenshots `.png` avulsos entregues como Artifacts diretos.
