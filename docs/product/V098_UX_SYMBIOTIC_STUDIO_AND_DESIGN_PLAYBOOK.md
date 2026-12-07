# Playbook de Produtização, Craft Visual & Simbiose UI/UX (`v0.9.8`)

> **STATUS:** `PREPARATION_SSOT` (Bases arquiteturais, arsenal de skills e protocolo de trabalho simbiótico capturados para a Milestone `v0.9.8`)
> **REFERÊNCIAS CANÔNICAS:** [ADR-038](file:///z:/souls_engine/docs/decisions/adrs/ADR-038-Modo-Produto-Distribuicao-Universal-v1.md) (`D1`, `D10`, `D11`) & [SOULS_ENGINE_ROADMAP_NEXT_DELIVERIES.md](file:///z:/souls_engine/docs/planning/roadmap/SOULS_ENGINE_ROADMAP_NEXT_DELIVERIES.md)

---

## 1. Propósito & Visão de Produto ("Anti-Slop", Personalidade & Humanização)

A Milestone `v0.9.8` é o divisor de águas onde o Souls Engine deixa de parecer um "painel de engenharia para o criador" e assume **cara, alma e acabamento de Produto Oficial** integrado ao Hermes Agent.

Três mandamentos estéticos e de produto governam todas as decisões desta fase:
1. **Zero "AI Slop" / Zero Cara de Template Genérico:** Banimento explícito de clichês visuais gerados por IA (gradientes roxo-azulados genéricos, excesso de badges brilhantes gritando ao mesmo tempo, caixas aninhadas dentro de caixas sem hierarquia, textos robóticos sem alma). A personalidade visual do Souls Engine é **"Sovereign Precision & Warm Calm"** — escura e silenciosa como instrumentos de precisão (inspirada na sobriedade de *Linear / Raycast / Hermes Desktop*), mas calorosa, acolhedora e cristalina para um humano curioso não-programador.
2. **Dupla Camada Cognitiva Real (Modo Simples vs. Modo Avançado):**
   - No **Modo Simples (padrão)**, a complexidade bare-metal desaparece dos olhos e se transforma em **benefício humano direto** em 5 áreas limpas (*Início*, *Minha Vida*, *Pesquisa*, *Meus Modelos*, *Configurações*).
   - No **Modo Avançado**, toda a potência de laboratório (*Antropofagia*, *Skills & MCP*, *Personas*, *Auto-Evolução*, *Cloud/Local Arena*, *Subagentes*) permanece a 1 clique, porém com hierarquia visual silenciosa (`quieter`), sem poluição cromática.
3. **Contrato Formal de Identidade (`DESIGN.md` + `PRODUCT_VOICE.md`):** Antes de editar as 23 telas, formalizaremos a especificação viva de tokens OKLCH, escala tipográfica, ritmo espacial (grid de 4/8px), micro-interações e voz humana da marca para que nenhuma tela desvie da identidade.

---

## 2. Arsenal Curado de Skills & Ferramentas para a `v0.9.8`

Levantamento completo cruzando o **Antigravity Marketplace**, o **Hermes Skills Hub local (`105.072` skills indexadas)** e o estado da arte open-source em Design Engineering para agentes:

### 2.1 Já Instaladas na Máquina (Prontas para Uso Imediato)
Localizadas em `%LOCALAPPDATA%\hermes\skills\` e nativas do Antigravity — podemos lê-las e aplicá-las diretamente:
1. **`claude-design`** (`creative/claude-design`): Processo completo de direção de arte, criação de variantes visuais comparativas, ritmo tipográfico e prevenção de *AI-design slop*.
2. **`design-md`** (`creative/design-md`): Padrão aberto do Google (`DESIGN.md`) que une YAML de tokens normativos + racional de marca em Markdown + validação matemática de contraste WCAG. Será a base do nosso `docs/product/DESIGN.md`.
3. **`popular-web-designs`** (`creative/popular-web-designs`): 54 sistemas de design reais dissecados (incluindo *Linear*, *Stripe*, *Vercel*, *Raycast*, *Notion*) com valores reais de espaçamento, sombras, bordas sutis e hierarquia para extrairmos referências de alto nível sem chutar CSS.
4. **`humanizer`** (`creative/humanizer`): Filtro cirúrgico contra 34 padrões de escrita artificial de IA ("AI-isms"), calibrando voz natural, direta, humana e com personalidade para todos os títulos, descrições, tooltips e estados vazios do Modo Simples.
5. **`inspecting-hermes-desktop-dom`** (`software-development/inspecting-hermes-desktop-dom`) + **`dogfood`** (`software-development/dogfood`): Inspeção real via CDP do DOM renderizado dentro do Hermes Desktop (crucial para validar a área segura dos botões `Minimizar/Maximizar/Fechar` da janela *frameless*) e auditoria exploratória sistemática com captura de erros silenciosos de console.
6. **`generative_ui` + `browser` subagent** (Nativos do Antigravity): Prototipação rápida de variantes lado a lado antes de mexer no Rust e captura automatizada de screenshots verificados contra `http://127.0.0.1:9123/`.

### 2.2 Recomendadas para Incorporar Antes de Iniciar a `v0.9.8` (Top 2 do Ecossistema)
Encontradas diretamente no catálogo oficial (`source: official`) do nosso próprio Marketplace local do Souls Engine:
1. **`impeccable`** (`official/creative/impeccable` — *Paul Bakaus / NousResearch*):
   - **Por que é ouro puro para a `v0.9.8`:** É hoje a maior referência mundial anti-genérica para UI/UX com IA. Traz 7 guias profundos (tipografia, cor OKLCH, espaço, movimento, interação, responsividade e UX writing) e verbos operacionais exatos para o nosso caso:
     - `quieter`: silencia dashboards barulhentos (remove bordas gritantes, excesso de badges e ruído cognitivo — perfeito para o nosso Cockpit e Cloud Arena!).
     - `bolder`: dá personalidade, presença de marca e impacto visual onde importa (Onboarding "WOW" e cabeçalhos principais).
     - `distill`: enxuga textos prolixos até sobrar só o essencial humano.
     - `critique` & `polish`: scorecard heurístico rigoroso (P0–P3) + passe final de alinhamento sub-pixel.
2. **`adversarial-ux-test`** (`official/dogfood/adversarial-ux-test`):
   - **Por que é essencial:** Simula um **usuário real não-programador impaciente/hostil** tentando usar as 5 áreas do Modo Simples sem ler manual, denunciando imediatamente qualquer jargão esquecido, botão ambíguo ou fluxo confuso.

*(Nota: No Marketplace oficial de plugins do Antigravity também existe o plugin **Mobbin** — `antigravity-plugins-partners/plugin/mobbin`, com 600.000+ telas reais de apps — caso o Arquiteto possua/queira usar conta Mobbin; caso contrário, a dupla gratuita `impeccable` + `popular-web-designs` + `claude-design` já nos dá cobertura completa com custo zero).*

### 2.3 Nossa Skill Autoral Exclusiva (A Criar no Passo Zero da `v0.9.8`)
- **`.agents/skills/souls-product-craft/SKILL.md`**: Consolidará as regras inegociáveis específicas do Souls Engine (`DESIGN.md` do Souls + Harmonia Hermes-Native + Regras Neuro-Inclusivas 2e/TDAH de baixa carga cognitiva + Lei Zero Jargão `AGENTS.md §9` + Checklist das 4 Dimensões), garantindo que tanto o Antigravity quanto o Hermes apliquem exatamente a mesma identidade em qualquer manutenção futura.

---

## 3. Protocolo Simbiótico de Revisão Visual (Arquiteto + Agente)

Aprendizados práticos validados em sessão de teste real no Antigravity:

### 3.1 Regras Práticas do Antigravity para Marcação em Imagens
1. **Sempre `.png` Avulso como Artifact Direto (Nunca Só Dentro de `.md`):**
   - Imagens embutidas dentro de arquivos Markdown (`![...](...)`) abrem apenas em *lightbox* simples (Copiar / Baixar / Fechar), **sem** a ferramenta de desenhar retângulos de comentário.
   - Para habilitar o **Region Commenting** (arrastar retângulo sobre componentes específicos + empilhar vários comentários pendentes na tela), o agente DEVE sempre entregar links clicáveis diretos para os arquivos `.png` salvos no diretório de Artifacts da conversa.
2. **Fatiamento por Dobras Legíveis (Zero "Tripa Ilegível"):**
   - Em telas com rolagem vertical longa, o subagente `browser` nunca tirará um único print espremido ilegível; tirará capturas fatiadas por dobras naturais em escala 100% nítida (*Dobra 1: Topo & Resumo*, *Dobra 2: Corpo Principal*, *Dobra 3: Gaveta/Modal aberto*).
3. **Tela Real Viva Lado a Lado (`Ctrl+Shift+B`):**
   - O navegador embutido do Antigravity permite manter `http://127.0.0.1:9123/` rodando **ao vivo** ao lado do chat (com animações, scroll real, hover e botão 📷 *Add screenshot to conversation* na barra superior).

### 3.2 O "Modo Estúdio UI" (`?studio=1` / `Ctrl+Shift+E`) — *Dev-Only Overlay* na Tela Real
Para permitir que o Arquiteto **reestruture, reordene caixas inteiras, teste textos novos no lugar e aponte detalhes na interface viva** (com cores, animações e scroll real), o Passo Zero técnico da `v0.9.8` incluirá um inspetor ultraleve **estritamente de desenvolvimento** (inativo/ausente para usuários finais):
- **Drag & Swap / Reordenação de Blocos (`↑` / `↓`):** Selecionar um card, seção ou item de menu e movê-lo na tela viva para sentir a nova ordem e o respiro imediatamente.
- **Edição Inline de Textos (Duplo-Clique):** Testar novos rótulos, títulos e microcopy diretamente no componente real para validar quebra de linha e tom humano.
- **Pinos Numerados de Feedback (`Alt + Clique`):** Clicar em qualquer botão, filtro, badge ou coluna de tabela para fixar um pino (`#1`, `#2`, `#3`...) com a instrução de mudança.
- **Ponte Direta 1-Clique com o Agente:** Botão *"Salvar Revisão para o Agente"* que persiste um manifesto JSON estruturado (contendo Aba + Seletor DOM exato `#id`/`.class` + Reordenações feitas + Textos editados + Notas dos pinos). O Arquiteto apenas diz *"Aplica o que deixei no Estúdio"* no chat, e o agente traduz tudo diretamente para o código-fonte do `souls_server` com zero ambiguidade.

---

## 4. Ordem Crítica de Execução da `v0.9.8` (Do Macro ao 1x1)

Para evitar qualquer retrabalho de polir componentes que serão movidos ou remodelados, a `v0.9.8` seguirá estritamente **4 etapas sequenciais**:

```mermaid
flowchart LR
    S0["Etapa 0: Base e Estudio (Skills + DESIGN.md + ?studio=1)"] --> S1["Etapa 1: Redesign Macro (Hermes-Native + Topo Limpo + Simples/Avancado)"]
    S1 --> S2["Etapa 2: Simbiose Modo Simples (5 Areas Humanas + Adversarial UX)"]
    S2 --> S3["Etapa 3: Auditoria 1x1 Completa (23 Superficies + Cloud Arena em UX_AUDIT_MATRIX.md)"]
```

---

## 5. Checklist dos 23 Alvos Canônicos & Regras de Guarda da `v0.9.8`

Para que nenhuma sessão futura tome atalhos ou pule superfícies:
- **As 14 Abas Principais + 9 Sub-Abas de Configurações (23 Superfícies)** devem ser catalogadas em `docs/product/UX_AUDIT_MATRIX.md`, cada uma com status explícito nas **4 Dimensões Obrigatórias** (`1. Verdade dos Dados/Cálculos/Filtros`, `2. Clareza Humana & Zero Jargão`, `3. Craft Visual & Responsividade Standalone/Embarcado`, `4. Teste Real no Daemon Vivo + Evidência PNG`).
- **Modularização JS (`ADR-012`) & i18n (`pt-BR` ➔ `en`):** Antes ou durante o redesign macro, fatiar `dashboard.js` (574 KB) por domínio mantendo `include_str!` zero-copy e extrair textos visíveis para dicionário `pt-BR` preparado para `en`.
- **Segurança Frontend Inegociável (`AGENTS.md §10.3`):** Todo componente novo ou refatorado DEVE manter zero XSS (`safeHttpUrl()` + `escapeHtml()` + `data-*` com listeners delegados, nunca `onclick` inline interpolado), modais com `role="dialog" aria-modal="true"` + fechamento por `Escape`, e **zero vazamento do overlay `?studio=1`** no modo padrão de usuário final.
- **Compilação & Homologação Real (`AGENTS.md §9.4`):** Não basta compilar (`cargo test -p souls_server -- --test-threads=1`); o binário do daemon vivo (`127.0.0.1:9123`) deve ser atualizado/reiniciado a cada entrega para validação visual real pelo Arquiteto e pelo subagente `browser`.

---

## 6. Ordens de Execução das Etapas

1. **Etapa 0 — Fundação de Design & Modo Estúdio:**
   - Instalar `official/creative/impeccable` e `official/dogfood/adversarial-ux-test` via Skills Hub.
   - Definir e aprovar com o Arquiteto (via `/grill-me` + protótipos comparativos em `generative_ui`) o `docs/product/DESIGN.md` (personalidade visual, paleta OKLCH refinada, tipografia, voz humana) e criar a skill `.agents/skills/souls-product-craft/SKILL.md`.
   - Habilitar o overlay *dev-only* `?studio=1` + fatiamento modular inicial de `dashboard.js`.
2. **Etapa 1 — Redesign Macro "Hermes-Native" & Arquitetura Dual-Mode (Antes do 1x1!):**
   - Resolver a área segura *frameless* do Hermes Desktop (`adapters/hermes_dashboard_souls`), colapsando as 4 barras empilhadas do topo para 1–2 faixas limpas e elegantes.
   - Implementar a chave **Modo Simples (5 áreas humanas)** vs. **Modo Avançado** e aplicar a estética global aprovada na Etapa 0.
3. **Etapa 2 — Refinamento Simbiótico das 5 Áreas do Modo Simples:**
   - Rodadas rápidas na tela real viva (`?studio=1`) ajustando ordem de caixas, textos humanizados (`humanizer` + `impeccable distill/quieter`), animações sutis e estados vazios acolhedores.
4. **Etapa 3 — Auditoria Profunda 1x1 das 23 Superfícies & Verdade dos Dados (`UX_AUDIT_MATRIX.md`):**
   - Revisão sistemática conjunto-a-conjunto das 4 dimensões (`ADR-038 D11`), iniciando pela **verdade matemática, filtros, preços e recomendações do Cloud Arena**, seguida pelas demais superfícies avançadas e 9 sub-abas de Configurações, com teste real no daemon vivo e evidência `.png` verificada.
