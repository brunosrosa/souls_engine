# Plano Arquitetural — Unificação Multi-Gateway Hermes ➔ Souls Engine (`HERMES_GATEWAY_UNIFICATION_PLAN`)

> **Status:** Planejamento Técnico Base (`v0.9.8+1`, 2026-12-14)
> **Escopo Alvo:** Expansão do Cloud Arena, Seleção de Modelos e `souls_model_router` (`v0.9.9` / `v1.0.0` ➔ `v1.1.0`)
> **Fontes Inspecionadas (Hermes Agent Local):**
> - `%LOCALAPPDATA%\hermes\hermes-agent\hermes_cli\provider_catalog.py`
> - `%LOCALAPPDATA%\hermes\hermes-agent\hermes_cli\models_catalog_static.py`
> - `%LOCALAPPDATA%\hermes\hermes-agent\hermes_cli\model_catalog.py`
> - `%LOCALAPPDATA%\hermes\hermes-agent\hermes_cli\auth.py`

---

## 1. Como Funciona o `hermes model --refresh` no Hermes Agent

A descoberta e atualização de modelos no Hermes Agent combina **manifesto remoto versionado**, **cache local com revalidação ETag**, **listas estáticas de fallback** e **consulta live por provedor autenticado**:

1. **Invalidação explícita (`reset_cache()` em `hermes_cli/model_catalog.py`):**
   - Limpa o cache em processo (`_catalog_cache`, `_catalog_cache_source_mtime`, `_catalog_cache_source_path`) e zera o backoff de falhas (`_fetch_retry_after`, janela padrão `FETCH_RETRY_DELAY_SECONDS = 300.0`).
   - Recarrega a lista de modelos consultando os endpoints `/v1/models` dos provedores autenticados.
2. **Manifesto Remoto (`get_catalog()`):**
   - URL primária: `https://hermes-agent.nousresearch.com/docs/api/model-catalog.json`
   - Fallbacks (caso Vercel/CDN retorne HTTP 403/desafio anti-bot):
     1. `https://raw.githubusercontent.com/NousResearch/hermes-agent/main/apps/docs/public/api/model-catalog.json`
     2. `https://raw.githubusercontent.com/NousResearch/hermes-agent/main/website/static/api/model-catalog.json`
   - Persistência em `~/.hermes/cache/model_catalog.json` com `DEFAULT_TTL_MINUTES = 20`, timeout `DEFAULT_FETCH_TIMEOUT = 8.0s` e revalidação assíncrona via cabeçalho HTTP `If-None-Match` (ETag vinculado ao hash do corpo em disco).
   - Quando offline ou sem rede, `seed_cache_from_checkout()` semeia a partir do checkout local e `CuratedFallbackModels` evita sobrescrever o catálogo real da conta.
3. **Resolução de Aliases & Overrides (`_CatalogAliases`):**
   - Normaliza slugs sinônimos (ex.: `z-ai` / `glm` ➔ `zai`, `x-ai` / `grok` ➔ `xai`, `dashscope` / `qwen` ➔ `alibaba`, `nim` / `nemotron` ➔ `nvidia`, `vercel` ➔ `ai-gateway`, `ollama` ➔ `custom`, `ollama_cloud` ➔ `ollama-cloud`) e aceita overrides por URL configurados pelo usuário.

---

## 2. Inventário Completo dos Provedores do Hermes Agent

### 2.1 Os 35 Provedores Canônicos Built-in (`CANONICAL_PROVIDERS` em `models_catalog_static.py`)

| # | Slug Canônico | Rótulo Humano | Arquétipo de Auth Principal | Notas / Escopo |
|---|---|---|---|---|
| 1 | `nous` | Nous Portal | `oauth_device_code` / `api_key` | Gateway primário (300+ modelos, ofertas, `:free`, billing portal) |
| 2 | `fireworks` | Fireworks AI | `api_key` | API direta OpenAI-compatível |
| 3 | `openrouter` | OpenRouter | `oauth_external` (PKCE) / `api_key` | Agregador pay-per-use + modelos `:free` |
| 4 | `moa` | Mixture of Agents | `api_key` / composição | Presets nomeados sobre modelos de referência |
| 5 | `novita` | NovitaAI | `api_key` | Cloud Model API & GPU Cloud |
| 6 | `lmstudio` | LM Studio | local (`http://127.0.0.1:1234`) / `custom` | Servidor local OpenAI-compatível |
| 7 | `anthropic` | Anthropic | `api_key` / `external_process` (Claude Code) | Modelos Claude via chave direta ou CLI local |
| 8 | `openai-codex` | ChatGPT / Codex Subscription | `oauth_device_code` | Conta ChatGPT/Codex (token pool + quota probe) |
| 9 | `openai-api` | OpenAI API | `api_key` | `api.openai.com` |
| 10 | `alibaba` | Qwen Cloud | `api_key` | DashScope / Alibaba Cloud (+ variantes `alibaba-cn`, `-coding-plan`, `-token-plan`) |
| 11 | `xai-oauth` | xAI Grok OAuth | `oauth_device_code` | Assinatura SuperGrok / Premium+ com proxy headers |
| 12 | `xiaomi` | Xiaomi MiMo | `api_key` | Modelos MiMo-V2 / V2.5 / V2.6 |
| 13 | `tencent-tokenhub` | Tencent TokenHub | `api_key` | Endpoint `tokenhub.tencentmaas.com` (Hy4 preview) |
| 14 | `tencent-tokenplan` | Tencent TokenPlan | `api_key` | Endpoint `api.lkeap.cloud.tencent.com` (Anthropic Messages) |
| 15 | `nvidia` | NVIDIA NIM | `api_key` / local NIM | Nemotron via `build.nvidia.com` ou NIM local |
| 16 | `huggingface` | Hugging Face | `api_key` | Hugging Face Inference Providers |
| 17 | `vertex` | Google Vertex AI | `oauth_external` / Service Account / ADC | Gemini via GCP (`google/` publisher prefix) |
| 18 | `deepseek` | DeepSeek | `api_key` | API direta DeepSeek V3/V4/R1/coder |
| 19 | `xai` | xAI | `api_key` | xAI Grok API direta |
| 20 | `zai` | Z.AI / GLM | `api_key` | Zhipu / Z.AI endpoint detector |
| 21 | `kimi-coding` | Kimi / Kimi Coding Plan | `api_key` | `api.kimi.com` & Moonshot API |
| 22 | `kimi-coding-cn` | Kimi / Moonshot (China) | `api_key` | API doméstica China |
| 23 | `stepfun` | StepFun Step Plan | `api_key` | Modelos Step Plan |
| 24 | `minimax` | MiniMax | `api_key` | API global direta |
| 25 | `minimax-oauth` | MiniMax (OAuth) | `oauth_minimax` (PKCE browser) | Coding Plan (`minimax.io`) |
| 26 | `minimax-cn` | MiniMax (China) | `api_key` | API doméstica China |
| 27 | `ollama-cloud` | Ollama Cloud | `api_key` | Modelos abertos em `ollama.com` |
| 28 | `arcee` | Arcee AI | `api_key` | Modelos Trinity (`trinity-large-thinking`, `-mini`) |
| 29 | `gmi` | GMI Cloud | `api_key` | API direta multi-modelo |
| 30 | `kilocode` | Kilo Code | `api_key` | Kilo Gateway API |
| 31 | `opencode-zen` | OpenCode Zen | `api_key` | Catálogo curado pay-as-you-go (`_LIVE_FIRST_PICKER_PROVIDERS`) |
| 32 | `opencode-go` | OpenCode Go | `api_key` | Assinatura de modelos abertos |
| 33 | `bedrock` | AWS Bedrock | `aws_sdk` / IAM / `api_key` | Perfis de inferência `us.*` + `ListFoundationModels` |
| 34 | `azure-foundry` | Azure Foundry | `api_key` | Endpoint customizado OpenAI ou Anthropic |
| 35 | `ai-gateway` | Vercel AI Gateway | `api_key` | Agregador multi-modelo (`alibaba/`, `zai/`, `xai/`) |
| *(legado)* | `qwen-oauth` | Qwen OAuth (Portal) | `oauth_device_code` (descontinuado) | Mantido para logins CLI Qwen existentes (`36ª` entrada na tupla com aviso de descontinuidade) |

### 2.2 Extensão Dinâmica por Plugins (`sync_plugin_provider_catalog`)

Além dos slugs embutidos, o Hermes lê `plugins/model-providers/<name>/` via `providers.list_providers()` e injeta automaticamente novos provedores em `CANONICAL_PROVIDERS` (respeitando `picker_after`, `picker_group`, labels e aliases dinâmicos em `_CatalogAliases`), mantendo visibilidade condicionada a credenciais reais via `auth.get_auth_status()`.

### 2.3 Os 6 Arquétipos de Autenticação Mapeados

1. `api_key`: chave em `~/.hermes/.env` ou `auth.json` + resolução `provider_env_base_url()`.
2. `oauth_device_code`: fluxo device-code + polling + refresh automático (`nous`, `openai-codex`, `xai-oauth`, `qwen-oauth`).
3. `oauth_external`: PKCE localhost / OAuth externo / GCP ADC (`openrouter`, `vertex`).
4. `oauth_minimax`: PKCE browser + user code dedicado (`minimax-oauth`).
5. `external_process`: delegação para binário CLI autenticado localmente (`anthropic` via Claude Code).
6. `aws_sdk`: credenciais IAM / perfil AWS SDK (`bedrock`).

---

## 3. Arquitetura em 3 Fases para Unificação no Souls Engine

| Fase | Janela Alvo | Entregas Concretas no Souls Engine | Guardrails & Valor ao Usuário |
|---|---|---|---|
| **Fase 1 — Cobertura Core + Refresh Real** | `v0.9.9` / `v1.0.0` | 1. Sincronizador `souls_llm_cloud_arena` consumindo `https://hermes-agent.nousresearch.com/docs/api/model-catalog.json` (com fallback GitHub raw + ETag/If-None-Match) além de Nous Portal e OpenRouter.<br>2. Consulta live de `/v1/models` apenas para provedores **autenticados** no `~/.hermes/` (`anthropic`, `openai-api`, `gemini`/`vertex`, `deepseek`, `xai`, `zai`, `kimi-coding`, `fireworks`, `nvidia`, `groq`, `ollama-cloud`, `ai-gateway`).<br>3. Botão único **"Atualizar Catálogos Agora"** na Cloud Arena espelhando `hermes model --refresh` em segundo plano com TTL + cache. | **Zero credenciais falsas:** gateways sem chave aparecem claramente isolados (`sem chave` / opcional), sem inflar contagem de "Prontos" ou "Gratuitos ($0)". |
| **Fase 2 — OAuth, Assinaturas & Normalizador de Tarifas** | `v1.1.0` | 1. Descoberta read-only de estado OAuth/pool do Hermes (`openai-codex`, `xai-oauth`, `minimax-oauth`, `bedrock`, `azure-foundry`, `opencode-zen`/`go`) em `profiles.rs`.<br>2. Tabela canônica `gateway_offerings(canonical_id, provider_slug, prompt_price, completion_price, discount_pct, is_free, is_zdr, context_window)` substituindo colunas fixas `nous_*` / `or_*` por modelo relacional N-gateways.<br>3. Comparador automático na Cloud Arena ("Menor tarifa entre seus gateways conectados"). | Elimina dívida estrutural de schema rígido (`nous` + `or` apenas) e habilita roteamento `ParetoBandit` por assinatura já paga (`$0` marginal) em `openai-codex`, `opencode-go` e `xai-oauth`. |
| **Fase 3 — Ponte de Plugin Providers & Custom Self-Hosted** | `v1.1.x+` | 1. Leitura passiva dos manifestos em `~/.hermes/plugins/model-providers/*/` (e `lmstudio` / `llama-server` local) como provedores de primeira classe.<br>2. Suporte na UI ao cadastro guiado 1-clique para provedores regionais (`tencent-tokenhub`, `alibaba`, `stepfun`, `arcee`, `novita`, `kilocode`). | Paridade 100% com o ecossistema extensível do Hermes Agent mantendo `AGENTS.md §1` (zero proxy L7 `:3001` e escrita segura apenas via `customs`/backup). |
