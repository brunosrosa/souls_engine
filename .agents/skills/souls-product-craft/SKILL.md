---
name: souls-product-craft
description: Playbook exclusivo de acabamento de produto, design Sovereign Warm Slate, voz humana PT-BR, neuro-inclusão 2e/TDAH e validação das 4 dimensões do Souls Engine (v0.9.8+).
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

1. **`docs/product/DESIGN.md`** — Tokens normativos *Sovereign Warm Slate*, escala tipográfica, layout `44px + sidebar 212px/56px`, reserva `152px` do Hermes Desktop e regras anti-slop.
2. **`docs/product/V098_UX_SYMBIOTIC_STUDIO_AND_DESIGN_PLAYBOOK.md`** — Ordem estrita *Macro ➔ Modo Simples ➔ Auditoria 1x1*, uso de `.png` avulso fatiado por dobras e overlay `?studio=1`.
3. **`AGENTS.md` (§9 e §10.3)** — Lei Zero Jargão, facilitadores 1-clique, XSS-free e acessibilidade de modais.

## Procedure

### 1. Disciplina Visual ("Sovereign Warm Slate" — Zero AI Slop)
- Use exclusivamente os tokens definidos em `docs/product/DESIGN.md` (`#0E0E11` canvas, `#131317` sidebar, `#16161B` surface, `#1D1D23` elevated, `#F3F1EC` text primary, `#D89B52` Âmbar Soberano, `#67B8CD` Ciano Mineral, `#55A583` Verde Sálvia).
- Utilize ícones vetoriais Duotone de `crates/souls_server/src/templates/components/icons.svg` via `uiIcon()` com cores minerais suaves por área. Emojis e gradientes neon são proibidos.
- Evite caixas aninhadas dentro de caixas: prefira listas limpas com divisores `1px solid` sutis (`rgba(245, 240, 232, 0.08)`).
- Respeite a neuro-inclusão (2e/TDAH): limite a densidade simultânea acima da dobra, evite badges piscando ou múltiplas cores competindo pela atenção e use `tabular-nums` em toda métrica.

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
- O overlay de desenvolvimento (`?studio=1` / `/dev/studio.js`) deve permanecer estritamente isolado e retornar `404` fora de desenvolvimento.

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
