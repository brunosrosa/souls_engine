    let localModelsList = [];

    // 3. FETCH LOCAL SILICON ARENA (llm_local)
    async function fetchLocalModels() {
      const tbody = document.getElementById('local-arena-tbody');
      tbody.innerHTML = '<tr><td class="u-text-center u-text-muted" colspan="9">Consultando pesos físicos GGUF...</td></tr>';
      
      try {
        const res = await fetch('/api/v1/models/local');
        if (res.ok) {
          const data = await res.json();
          localModelsList = data.models || [];
          document.getElementById('local-total-models').innerText = (data.total_models || localModelsList.length) + ' modelos físicos';
          document.getElementById('badge-local-count').innerText = data.total_models || localModelsList.length;
          if (data.root_directory) document.getElementById('local-root-dir').innerText = data.root_directory;
          renderLocalTable(localModelsList);

          // Se o catálogo curado já estiver em memória, re-renderiza para refletir badges de instalados
          if (curatedCatalogData && curatedCatalogData.length > 0) {
            renderCuratedCatalog(curatedCatalogData, hubHardwareData);
          }
          if (hubRecommendationsData) {
            renderRecommendedTriad(hubRecommendationsData);
          }
        }
      } catch (e) {
        tbody.innerHTML = '<tr><td class="u-text-center u-text-red" colspan="9">Erro ao carregar modelos locais.</td></tr>';
      }
    }

    function humanizeModelName(id, explicitDisplayName = null) {
      if (!id) return '--';
      const rawId = String(id).trim();
      const lower = rawId.toLowerCase();

      // 1. Catálogo Físico e Especialistas Canônicos Locais
      if (lower.includes('qwen3-5-4b-agentic-coder') || lower.includes('qwen3.5-4b-agentic-coder') || (lower.includes('qwen3-5-4b') && lower.includes('coder'))) return 'Qwen 3.5 4B Agentic Coder v4';
      if (lower.includes('qwen3-5-4b-uncensored') || lower.includes('qwen3.5-4b-uncensored') || (lower.includes('qwen3-5-4b') && lower.includes('mtp')) || lower.includes('hauhaucs')) return 'Qwen 3.5 4B Uncensored MTP';
      if (lower.includes('qwen3.8-4b') || lower.includes('qwen3-8-4b')) return 'Qwen 3.8 4B';
      if (lower.includes('qwen2-5-vl-3b') || lower.includes('qwen2.5-vl-3b')) return 'Qwen 2.5 VL 3B Vision';
      if (lower.includes('qwen2-5-coder-0-5b') || lower.includes('qwen2.5-coder-0.5b')) return 'Qwen 2.5 Coder 0.5B';
      if (lower.includes('qwen2-5-coder-1-5b') || lower.includes('qwen2.5-coder-1.5b')) return 'Qwen 2.5 Coder 1.5B';
      if (lower.includes('qwen2-5-coder-3b') || lower.includes('qwen2.5-coder-3b')) return 'Qwen 2.5 Coder 3B';
      if (lower.includes('qwen2-5-coder-7b') || lower.includes('qwen2.5-coder-7b')) return 'Qwen 2.5 Coder 7B';
      if (lower.includes('qwen2-5-coder-14b') || lower.includes('qwen2.5-coder-14b')) return 'Qwen 2.5 Coder 14B';
      if (lower.includes('qwen2-5-coder-32b') || lower.includes('qwen2.5-coder-32b')) return 'Qwen 2.5 Coder 32B';
      if (lower.includes('qwen2-5-0-5b') || lower.includes('qwen2.5-0.5b')) return 'Qwen 2.5 0.5B';
      if (lower.includes('qwen2-5-7b') || lower.includes('qwen2.5-7b')) return 'Qwen 2.5 7B';

      if (lower.includes('hermes-3-llama-3.2-3b') || lower.includes('hermes-3-llama-3-2-3b') || (lower.includes('hermes-3') && lower.includes('3.2-3b'))) return 'Hermes-3 Llama 3.2 3B';
      if (lower.includes('hy-mt2-7b') || lower.includes('hy-mt2')) return 'Hy-MT2 7B (Hunyuan)';
      if (lower.includes('nvidia-nemotron-3-nano-4b') || lower.includes('nemotron-3-nano-4b') || lower.includes('nemotron-nano-4b')) return 'NVIDIA Nemotron 3 Nano 4B';
      if (lower.includes('phi-4-mini')) return 'Phi-4 Mini 3.8B';
      if (lower.includes('arch-function')) return 'Arch Function Chat 3B';
      if (lower.includes('smollm2-135m')) return 'SmolLM2 135M Reasoning 5K';
      if (lower.includes('smollm2-360m')) return 'SmolLM2 360M Instruct';
      if (lower.includes('temper-1-1-5b') || lower.includes('temper-1')) return 'Temper-1 1.5B';
      if (lower.includes('xlam-2-1b') || lower.includes('xlam-2')) return 'xLAM-2 1B FC (Salesforce)';
      if (lower.includes('mamba-codestral-7b')) return 'Mamba Codestral 7B';
      if (lower.includes('nimbus-4b')) return 'Nimbus 4B';
      if (lower.includes('bonsai-27b')) return 'Bonsai 27B';

      // 2. Componentes Internos e Engines do Silício
      if (lower.includes('tiktoken-ccr')) return 'Tiktoken CCR Dehydrator';
      if (lower.includes('gitoxide')) return 'Gitoxide Frecency & AST';
      if (lower.includes('ladybug')) return 'LadybugDB Ontological Graph';
      if (lower.includes('nvml-barrier') || lower.includes('nvml-watchdog')) return 'NVML Physical Watchdog';

      // 3. Prioridade ao Display Name oficial vindo do Catálogo (preservando Pro/Flash/Flex/High/:free sem colisões)
      const isFreeTier = lower.endsWith(':free');
      let catalogDisplay = explicitDisplayName;
      if (!catalogDisplay && Array.isArray(cachedCloudRankedModels) && cachedCloudRankedModels.length > 0) {
        const hit = cachedCloudRankedModels.find(x => (x.canonical_id || '').toLowerCase() === lower);
        if (hit && hit.display_name) catalogDisplay = hit.display_name;
      }
      if (catalogDisplay && typeof catalogDisplay === 'string') {
        let stripped = catalogDisplay.replace(/^[A-Za-z0-9.\-_ ]{2,22}:\s+/, '').trim();
        stripped = stripped.replace(/\s*\(free\)\s*$/i, '').trim();
        if (stripped && !stripped.includes('/')) {
          return isFreeTier && !stripped.toLowerCase().includes('free') ? `${stripped} (Grátis)` : stripped;
        }
      }

      // 4. Tokenizador Determinístico Sem Colisão (nunca colapsa Pro, Flash, Flex, High, Max, Mini, :free)
      const colonIdx = rawId.lastIndexOf(':');
      const basePart = colonIdx !== -1 ? rawId.slice(0, colonIdx) : rawId;
      const tierTag = colonIdx !== -1 ? rawId.slice(colonIdx + 1).toLowerCase() : '';

      let clean = basePart;
      if (clean.includes('/')) clean = clean.split('/').pop();
      if (clean.includes('\\')) clean = clean.split('\\').pop();

      clean = clean.replace(/\.gguf$/i, '').replace(/\.bin$/i, '');
      clean = clean.replace(/[-_.](i\d+[-_])?q\d+([-_][a-z0-9]+)*$/i, '');
      clean = clean.replace(/[-_.]f(16|32)$/i, '');
      clean = clean.replace(/[-_.]instruct$/i, '');

      const acronyms = {
        'qwen': 'Qwen',
        'llama': 'Llama',
        'nvidia': 'NVIDIA',
        'hermes': 'Hermes',
        'nemotron': 'Nemotron',
        'smollm': 'SmolLM',
        'smollm2': 'SmolLM2',
        'cot': 'CoT',
        'mtp': 'MTP',
        'fc': 'FC',
        'vlm': 'VLM',
        'vl': 'VL',
        'ast': 'AST',
        'mcp': 'MCP',
        'gpt': 'GPT',
        'claude': 'Claude',
        'deepseek': 'DeepSeek',
        'glm': 'GLM',
        'kimi': 'Kimi',
        'mimo': 'MiMo',
        'hy3': 'HY3',
        'hy4': 'HY4',
        'ultraspeed': 'UltraSpeed',
        'avx2': 'AVX2',
        'cpu': 'CPU',
        'dgpu': 'dGPU',
        'gpu': 'GPU',
        'ui': 'UI',
        'api': 'API',
        'ccr': 'CCR',
        'nvml': 'NVML'
      };

      const words = clean.split(/[-_]+/).filter(Boolean);
      if (words.length > 0) {
        const formatted = words.map(w => {
          const wLow = w.toLowerCase();
          if (acronyms[wLow]) return acronyms[wLow];
          if (/^\d+(\.\d+)?[bmk]$/i.test(wLow)) return wLow.toUpperCase();
          if (/^v\d+(\.\d+)?$/i.test(wLow)) return wLow.toUpperCase().replace(/^V/, 'V');
          return w.charAt(0).toUpperCase() + w.slice(1);
        }).join(' ');
        if (tierTag === 'free') return `${formatted} (Grátis)`;
        if (tierTag && tierTag !== 'latest') return `${formatted} (${tierTag})`;
        return formatted;
      }

      return rawId;
    }

    function formatModelDisplayName(canonicalId, isLocal) {
      if (!canonicalId) return '--';
      const friendlyName = humanizeModelName(canonicalId);
      const cpuSimd = window.detectedCpuSimd || 'AVX2';
      if (isLocal) {
        const isCpu = canonicalId.includes('smollm') || canonicalId.includes('tiktoken') || canonicalId.includes('gitoxide') || canonicalId.includes('ladybug');
        const badgeLabel = isCpu ? `CPU ${cpuSimd}` : 'dGPU';
        const badgeClass = isCpu ? 'cpu' : 'local';
        return `
          <div class="model-id-box u-d-flex u-flex-col u-s-43638e">
            <div class="u-d-flex u-items-center u-gap-6p u-nowrap">
              <span class="model-brand-pill ${badgeClass}">${badgeLabel}</span>
              <span class="model-name-text u-fw-600 u-text-white" title="${canonicalId}">${friendlyName}</span>
            </div>
            <div class="mono u-text-muted u-s-fa7df8">${canonicalId}</div>
          </div>
        `;
      }
      const slashIdx = canonicalId.indexOf('/');
      if (slashIdx !== -1) {
        const brand = canonicalId.substring(0, slashIdx).toUpperCase();
        return `
          <div class="model-id-box u-d-flex u-flex-col u-s-43638e">
            <div class="u-d-flex u-items-center u-gap-6p u-nowrap">
              <span class="model-brand-pill">${brand}</span>
              <span class="model-name-text u-fw-600 u-text-white" title="${canonicalId}">${friendlyName}</span>
            </div>
            <div class="mono u-text-muted u-s-fa7df8">${canonicalId}</div>
          </div>
        `;
      }
      return `
        <div class="model-id-box u-d-flex u-flex-col u-s-43638e">
          <div class="u-d-flex u-items-center u-gap-6p u-nowrap">
            <span class="model-brand-pill">CLOUD</span>
            <span class="model-name-text u-fw-600 u-text-white" title="${canonicalId}">${friendlyName}</span>
          </div>
          <div class="mono u-text-muted u-s-fa7df8">${canonicalId}</div>
        </div>
      `;
    }

    // Modal de Aplicação Rápida de Modelo + Confirmação de Gateway
    let quickApplyTargetModel = null;
    let quickApplyTargetProvider = 'nous';
    let quickApplyIsLocal = false;
    let quickApplyModelObj = null;

    function canonicalizeGatewaySlug(prov) {
      const p = (prov || 'nous').toLowerCase().trim();
      if (p === 'nous_portal' || p === 'nous_portal_batch' || p === 'nous') return 'nous';
      if (p === 'openrouter_market' || p === 'openrouter') return 'openrouter';
      if (p === 'local_silicon' || p === 'llamacpp' || p === 'custom' || p === 'local') return 'custom';
      return p;
    }

    function getGatewayCatalogMeta(slug) {
      const c = canonicalizeGatewaySlug(slug);
      const fromCustoms = window.cachedHermesCustoms?.gateways?.find(g => g.id === c);
      if (fromCustoms) return fromCustoms;
      const defaults = {
        nous: { id: 'nous', label: 'Nous Portal', auth_mode: 'oauth_device', authenticated: false, key_url: 'https://portal.nousresearch.com', env_key: null, detail: 'Login OAuth do Nous Portal.' },
        openrouter: { id: 'openrouter', label: 'OpenRouter', auth_mode: 'api_key', authenticated: false, key_url: 'https://openrouter.ai/settings/keys', env_key: 'OPENROUTER_API_KEY', detail: 'Chave OPENROUTER_API_KEY.' },
        deepseek: { id: 'deepseek', label: 'DeepSeek Direct', auth_mode: 'api_key', authenticated: false, key_url: 'https://platform.deepseek.com/api_keys', env_key: 'DEEPSEEK_API_KEY', detail: 'Chave DEEPSEEK_API_KEY.' },
        anthropic: { id: 'anthropic', label: 'Anthropic Direct', auth_mode: 'api_key', authenticated: false, key_url: 'https://console.anthropic.com/settings/keys', env_key: 'ANTHROPIC_API_KEY', detail: 'Chave ANTHROPIC_API_KEY.' },
        'openai-api': { id: 'openai-api', label: 'OpenAI Direct', auth_mode: 'api_key', authenticated: false, key_url: 'https://platform.openai.com/api-keys', env_key: 'OPENAI_API_KEY', detail: 'Chave OPENAI_API_KEY.' },
        gemini: { id: 'gemini', label: 'Google AI Studio', auth_mode: 'api_key', authenticated: false, key_url: 'https://aistudio.google.com/apikey', env_key: 'GEMINI_API_KEY', detail: 'Chave GEMINI_API_KEY.' },
        zai: { id: 'zai', label: 'Z.AI / GLM', auth_mode: 'api_key', authenticated: false, key_url: 'https://z.ai/manage-apikey/apikey-list', env_key: 'ZAI_API_KEY', detail: 'Chave ZAI_API_KEY.' },
        xai: { id: 'xai', label: 'xAI / Grok', auth_mode: 'api_key', authenticated: false, key_url: 'https://console.x.ai/', env_key: 'XAI_API_KEY', detail: 'Chave XAI_API_KEY.' },
        nvidia: { id: 'nvidia', label: 'NVIDIA NIM', auth_mode: 'api_key', authenticated: false, key_url: 'https://build.nvidia.com/settings/api-keys', env_key: 'NVIDIA_API_KEY', detail: 'Chave NVIDIA_API_KEY.' },
        copilot: { id: 'copilot', label: 'GitHub Copilot', auth_mode: 'oauth_external', authenticated: false, key_url: 'https://github.com/settings/tokens', env_key: 'COPILOT_GITHUB_TOKEN', detail: 'Sessão/Token GitHub Copilot.' },
        custom: { id: 'custom', label: 'Silício Local (llama.cpp)', auth_mode: 'local', authenticated: true, key_url: null, env_key: null, detail: 'Servidor local em 127.0.0.1:9123.' }
      };
      return defaults[c] || { id: c, label: humanizeProviderName(c), auth_mode: 'api_key', authenticated: true, detail: `Rota ${c}` };
    }

    function renderQuickApplyGatewayCards() {
      const listEl = document.getElementById('quick-apply-gateway-list');
      const authBox = document.getElementById('quick-apply-auth-helper');
      const forceRow = document.getElementById('quick-apply-force-row');
      const tagEl = document.getElementById('quick-apply-provider-tag');
      if (!listEl) return;

      const m = quickApplyModelObj;
      let candidateGateways = [];
      if (quickApplyIsLocal) {
        candidateGateways = ['custom'];
      } else {
        const set = new Set();
        if (m) {
          if (m.has_nous) set.add('nous');
          if (m.has_openrouter) set.add('openrouter');
          (m.available_gateways || []).forEach(g => set.add(canonicalizeGatewaySlug(g)));
        }
        (window.cachedHermesCustoms?.active_gateway_ids || []).forEach(ag => {
          if (!m || !Array.isArray(m.available_gateways) || m.available_gateways.includes(ag)) {
            set.add(ag);
          }
        });
        set.add(canonicalizeGatewaySlug(quickApplyTargetProvider));
        candidateGateways = Array.from(set).filter(g => g !== 'custom');
      }

      if (!candidateGateways.includes(quickApplyTargetProvider) && candidateGateways.length > 0) {
        quickApplyTargetProvider = candidateGateways[0];
      }

      listEl.innerHTML = candidateGateways.map(gwId => {
        const meta = getGatewayCatalogMeta(gwId);
        const selected = gwId === quickApplyTargetProvider;
        let priceHint = '';
        if (gwId === 'custom') {
          priceHint = 'Local ($0.00)';
        } else if (m) {
          if (m.is_free || (quickApplyTargetModel || '').endsWith(':free')) {
            priceHint = 'Grátis ($0.00)';
          } else if (gwId === 'nous' && m.nous_blended !== null && m.nous_blended !== undefined) {
            priceHint = `$${Number(m.nous_blended).toFixed(2)}/1M`;
          } else if (gwId === 'openrouter' && m.or_blended !== null && m.or_blended !== undefined) {
            priceHint = `$${Number(m.or_blended).toFixed(2)}/1M`;
          } else {
            priceHint = 'API Direta / Base';
          }
        }
        const statusClass = meta.authenticated ? 'customs-pill-ok' : 'customs-pill-warn';
        const statusText = meta.id === 'custom' ? 'Ativo' : (meta.authenticated ? 'Autenticado' : (meta.status === 'expired' ? 'OAuth expirado' : 'Sem chave'));
        return `
          <button type="button" class="gateway-choice-card ${selected ? 'selected' : ''} ${meta.authenticated ? '' : 'unauth'}" data-lm-action="select-gateway" data-gw-id="${escapeHtml(gwId)}">
            <div class="u-d-flex u-justify-between u-items-center u-gap-1">
              <strong class="u-text-white u-s-dbc8d1">${escapeHtml(meta.label || gwId)}</strong>
              <span class="customs-status-pill ${statusClass}">${statusText}</span>
            </div>
            <div class="u-text-muted u-mono u-s-6262d0">${gwId} ${priceHint ? '• ' + priceHint : ''}</div>
          </button>
        `;
      }).join('');

      const activeMeta = getGatewayCatalogMeta(quickApplyTargetProvider);
      if (tagEl) {
        tagEl.innerText = `Gateway Selecionado: ${activeMeta.label} (${quickApplyTargetProvider}) • ${quickApplyIsLocal ? 'Silício Bare-Metal' : 'Cloud API'}`;
      }

      if (authBox) {
        if (!activeMeta.authenticated && activeMeta.id !== 'custom') {
          authBox.classList.remove('is-hidden');
          if (forceRow) forceRow.classList.remove('is-hidden');
          if (activeMeta.auth_mode === 'oauth_device' || activeMeta.id === 'nous') {
            authBox.innerHTML = `
              <div class="u-fw-700 u-text-amber u-mb-1">${uiIcon('alert-triangle', 'icon-xs')} Autenticação Nous Portal Pendente no Hermes</div>
              <div class="u-text-slate u-mb-2">${escapeHtml(activeMeta.detail || 'O token OAuth expirou no Hermes Desktop. Sem login ativo, novas mensagens cairão para o modelo local.')}</div>
              <div class="u-d-flex u-gap-2 u-flex-wrap">
                <button type="button" class="btn btn-sm btn-cyan" onclick="launchHermesOauthLogin('nous')">${uiIcon('terminal', 'icon-xs')} Abrir Login (hermes login)</button>
                <a class="btn btn-sm" href="https://portal.nousresearch.com" target="_blank" rel="noopener noreferrer">${uiIcon('link', 'icon-xs')} Abrir Portal Nous</a>
                <button type="button" class="btn btn-sm" onclick="refreshModalCustomsStatus()">${uiIcon('refresh', 'icon-xs')} Já Autentiquei</button>
              </div>
            `;
          } else if (activeMeta.env_key) {
            authBox.innerHTML = `
              <div class="u-fw-700 u-text-amber u-mb-1">${uiIcon('key', 'icon-xs')} Chave ${activeMeta.env_key} não detectada no Hermes</div>
              <div class="u-text-slate u-mb-2">Cole sua chave abaixo para salvar e ativar imediatamente no Hermes Desktop (incluindo sub-perfis):</div>
              <div class="u-d-flex u-gap-2 u-flex-wrap u-items-center">
                <input type="password" id="modal-inline-api-key" class="setting-input u-flex-1" placeholder="Cole ${activeMeta.env_key} aqui..." />
                <button type="button" class="btn btn-sm btn-cyan" data-lm-action="save-modal-api-key" data-env-key="${escapeHtml(activeMeta.env_key)}">${uiIcon('check', 'icon-xs')} Salvar e Ativar</button>
                ${activeMeta.key_url ? `<a class="btn btn-sm" href="${activeMeta.key_url}" target="_blank" rel="noopener noreferrer">Obter chave oficial</a>` : ''}
              </div>
            `;
          }
        } else {
          authBox.classList.add('is-hidden');
          authBox.innerHTML = '';
          if (forceRow) forceRow.classList.add('is-hidden');
        }
      }

      renderQuickApplyFinopsImpact();
    }

    function selectQuickApplyGateway(gwId) {
      quickApplyTargetProvider = canonicalizeGatewaySlug(gwId);
      renderQuickApplyGatewayCards();
    }

    function renderQuickApplyFinopsImpact() {
      const box = document.getElementById('quick-apply-cost-impact');
      if (!box) return;
      if (quickApplyIsLocal || quickApplyTargetProvider === 'custom' || (quickApplyTargetModel || '').endsWith(':free')) {
        box.classList.remove('is-hidden');
        box.innerHTML = `
          <div class="u-fw-700 u-text-emerald">${uiIcon('dollar', 'icon-xs')} Simulação FinOps Mensal: $0.00 / mês</div>
          <div class="u-text-slate u-mt-1">Modelo de custo zero (${quickApplyIsLocal ? 'execução soberana local' : 'tier gratuito :free'}) — sem consumo adicional em dólar no gateway selecionado.</div>
        `;
        return;
      }

      const m = quickApplyModelObj;
      if (!m) {
        box.classList.add('is-hidden');
        return;
      }
      const fin = window.cachedHermesFinops?.periods || {};
      const inTok = Number(fin.monthly_input_tokens_estimate || 500000);
      const outTok = Number(fin.monthly_output_tokens_estimate || 150000);
      const cacheTok = Number(fin.monthly_cache_read_tokens_estimate || 0);
      const pRate = quickApplyTargetProvider === 'openrouter'
        ? Number(m.or_prompt_price ?? m.nous_prompt_price ?? m.blended_cost ?? 0)
        : Number(m.nous_prompt_price ?? m.or_prompt_price ?? m.blended_cost ?? 0);
      const cRate = quickApplyTargetProvider === 'openrouter'
        ? Number(m.or_completion_price ?? m.nous_completion_price ?? m.blended_cost ?? 0)
        : Number(m.nous_completion_price ?? m.or_completion_price ?? m.blended_cost ?? 0);
      const estMonthUsd = (inTok * pRate + outTok * cRate + cacheTok * (pRate * 0.20)) / 1000000.0;
      const curRunRate = Number(fin.projected_monthly_run_rate_usd || 0);
      const tokVolLabel = formatContextTokens(Math.round(inTok + outTok + cacheTok));
      box.classList.remove('is-hidden');
      box.innerHTML = `
        <div class="u-fw-700 u-text-cyan">${uiIcon('trending-up', 'icon-xs')} Simulador FinOps Mensal: ~$${estMonthUsd.toFixed(2)} / mês</div>
        <div class="u-text-slate u-mt-1">Baseado no seu volume real no Hermes (~${tokVolLabel} tokens/mês • tarifa $${pRate.toFixed(2)} ent / $${cRate.toFixed(2)} saí por 1M). ${curRunRate > 0 ? `Projeção atual: $${curRunRate.toFixed(2)}/mês.` : ''}</div>
      `;
    }

    async function refreshModalCustomsStatus() {
      await fetchHermesCustoms();
      renderQuickApplyGatewayCards();
    }

    async function saveModalInlineApiKey(envKey) {
      const inp = document.getElementById('modal-inline-api-key');
      const val = inp ? inp.value.trim() : '';
      if (!val) {
        showToast('Cole uma chave válida antes de salvar.', 'warning');
        return;
      }
      try {
        const res = await fetch('/api/v1/system/credentials/save', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ key: envKey, value: val })
        });
        const data = await res.json();
        if (res.ok && data.status === 'success') {
          showToast(data.message || `Chave ${envKey} ativada no Hermes!`, 'success');
          if (inp) inp.value = '';
          await refreshModalCustomsStatus();
        } else {
          showToast(data.message || 'Falha ao salvar chave.', 'error');
        }
      } catch (e) {
        showToast(`Erro ao salvar credencial: ${e.message}`, 'error');
      }
    }

    function openQuickApplyModal(modelId, provider, isLocal = false) {
      quickApplyTargetModel = modelId;
      quickApplyIsLocal = Boolean(isLocal);
      quickApplyModelObj = (!isLocal && Array.isArray(cachedCloudRankedModels))
        ? cachedCloudRankedModels.find(x => (x.canonical_id || '').toLowerCase() === (modelId || '').toLowerCase()) || null
        : null;

      let chosenProv = canonicalizeGatewaySlug(provider || (isLocal ? 'custom' : 'nous'));
      if (!isLocal && quickApplyModelObj) {
        if (currentCloudProviderFilter === 'openrouter' && quickApplyModelObj.has_openrouter) {
          chosenProv = 'openrouter';
        } else if (currentCloudProviderFilter === 'nous' && quickApplyModelObj.has_nous) {
          chosenProv = 'nous';
        } else if (currentCloudProviderFilter !== 'all' && currentCloudProviderFilter !== 'free'
            && Array.isArray(quickApplyModelObj.available_gateways)
            && quickApplyModelObj.available_gateways.includes(currentCloudProviderFilter)) {
          chosenProv = currentCloudProviderFilter;
        }
      }
      quickApplyTargetProvider = chosenProv;

      const nameEl = document.getElementById('quick-apply-model-name');
      if (nameEl) nameEl.innerText = modelId;

      const sel = document.getElementById('quick-apply-profile-select');
      if (sel) {
        let opts = '';
        if (profilesData && profilesData.length > 0) {
          opts = profilesData.map(p => `
            <option value="${p.id}">${p.name} (${p.role === 'orchestrator' ? 'Master' : 'Subagente'})</option>
          `).join('');
        } else {
          opts = '<option value="custom_subagent">Subagente Customizado (Default)</option>';
        }
        sel.innerHTML = opts;
      }

      const radioMaster = document.querySelector('input[name="apply-target"][value="master"]');
      if (radioMaster) radioMaster.checked = true;
      const forceChk = document.getElementById('quick-apply-force-unauth');
      if (forceChk) forceChk.checked = false;
      toggleApplyTarget();
      renderQuickApplyGatewayCards();

      const modal = document.getElementById('modal-quick-apply');
      if (modal) modal.classList.add('active');
    }

    function closeQuickApplyModal() {
      const modal = document.getElementById('modal-quick-apply');
      if (modal) modal.classList.remove('active');
    }

    function toggleApplyTarget() {
      const val = document.querySelector('input[name="apply-target"]:checked')?.value;
      const fieldDomain = document.getElementById('field-select-domain');
      const fieldProfile = document.getElementById('field-select-custom-profile');
      const hermesOpts = document.getElementById('quick-apply-hermes-options');
      if (fieldDomain) fieldDomain.classList.toggle('is-hidden', val !== 'domain');
      if (fieldProfile) fieldProfile.classList.toggle('is-hidden', val !== 'custom_profile' && val !== 'profile');
      if (hermesOpts) hermesOpts.classList.toggle('is-hidden', val !== 'master');
    }

    function recordRecentModel(modelId, providerId) {
      const id = String(modelId || '').trim();
      if (!id) return;
      const provider = String(providerId || 'nous').trim() || 'nous';
      try {
        const raw = localStorage.getItem('souls.recent_models');
        const list = raw ? JSON.parse(raw) : [];
        const clean = Array.isArray(list) ? list.filter((x) => x && x.id && x.id !== id) : [];
        clean.unshift({ id, provider, usedAt: Date.now() });
        localStorage.setItem('souls.recent_models', JSON.stringify(clean.slice(0, 4)));
      } catch (_) {}
    }
    window.recordRecentModel = recordRecentModel;

    async function submitQuickApply() {
      if (!quickApplyTargetModel) return;
      const val = document.querySelector('input[name="apply-target"]:checked')?.value;

      if (val === 'master') {
        const applyAll = Boolean(document.getElementById('quick-apply-all-profiles')?.checked);
        const unpinSess = Boolean(document.getElementById('quick-apply-unpin-sessions')?.checked);
        const forceUnauth = Boolean(document.getElementById('quick-apply-force-unauth')?.checked);
        const ok = await setHermesMasterModel(quickApplyTargetModel, quickApplyTargetProvider, activePreset, {
          applyAllProfiles: applyAll,
          unpinFallbackSessions: unpinSess,
          strictAuth: true,
          forceUnauthenticated: forceUnauth
        });
        if (ok) {
          recordRecentModel(quickApplyTargetModel, quickApplyTargetProvider);
          closeQuickApplyModal();
        }
      } else if (val === 'domain') {
        const domSelect = document.getElementById('quick-apply-domain-select');
        const domId = domSelect ? domSelect.value : 'coding';
        closeQuickApplyModal();
        const prevOverridesRaw = localStorage.getItem('souls_domain_overrides') || '{}';
        try {
          const overrides = JSON.parse(prevOverridesRaw);
          if (!overrides[domId]) overrides[domId] = {};
          if (quickApplyIsLocal) {
            overrides[domId].local_model = quickApplyTargetModel;
          } else {
            overrides[domId].cloud_model = quickApplyTargetModel;
            overrides[domId].cloud_provider = quickApplyTargetProvider;
          }
          localStorage.setItem('souls_domain_overrides', JSON.stringify(overrides));

          const matrixItem = (window.cachedRouterMatrix || []).find(m => m.id === domId || m.arena_category === domId);
          const profId = domId === 'agentic'
            ? 'agentic_dispatcher'
            : ((matrixItem && matrixItem.profile_id) || `domain_${domId}`);
          const profRes = await fetch('/api/v1/profiles', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              id: profId,
              name: (matrixItem && matrixItem.category) || domId,
              description: (matrixItem && matrixItem.description) || `Domínio ${domId}`,
              role: domId === 'executive' ? 'orchestrator' : 'subagent',
              arena_category: domId,
              target_model: quickApplyTargetModel,
              provider: quickApplyIsLocal ? 'custom' : quickApplyTargetProvider
            })
          });
          if (!profRes.ok) {
            throw new Error(`HTTP ${profRes.status}`);
          }
          await syncMcpGovernanceToServer(getDisabledToolsSet(), overrides);
          if (typeof fetchRouterMatrix === 'function') await fetchRouterMatrix();
          showToast(`Modelo ${quickApplyTargetModel} (${quickApplyTargetProvider}) atribuído para [${domId.toUpperCase()}]!`, 'green');
        } catch(e) {
          localStorage.setItem('souls_domain_overrides', prevOverridesRaw);
          showToast(`Erro ao salvar domínio (alteração revertida): ${e.message}`, 'red');
        }
      } else {
        const profSelect = document.getElementById('quick-apply-profile-select');
        const profId = profSelect ? profSelect.value : activePreset;
        closeQuickApplyModal();
        await saveSubagentProfilePreset(profId, quickApplyTargetModel, quickApplyTargetProvider);
      }
    }

    let localModelFilterQuery = '';
    let localModelSiliconFilter = 'all';
    let localModelSortKey = 'tier';
    let localModelSortAsc = true;

    function getTierRank(tier) {
      if (!tier) return 99;
      const t = tier.toLowerCase();
      if (t.includes('tier 0.5') || t.includes('tier 05')) return 1;
      if (t.includes('tier 0')) return 0;
      if (t.includes('tier 1')) return 2;
      if (t.includes('tier 2')) return 3;
      if (t.includes('tier 3')) return 4;
      if (t.includes('tier 4')) return 5;
      return 10;
    }

    function renderTierBadge(tier) {
      if (!tier) return '<span class="u-mono u-text-muted" style="font-size:0.72rem;">Tier 1</span>';
      const t = tier.trim();
      const lower = t.toLowerCase();
      let subtitle = 'Master Coder';
      if (lower.includes('tier 0.5') || lower.includes('tier 05')) subtitle = 'Epistemic Probing';
      else if (lower.includes('tier 0')) subtitle = 'Fast Triage';
      else if (lower.includes('tier 1')) subtitle = 'Master dGPU';
      else if (lower.includes('tier 2')) subtitle = 'MoE Offload';
      else if (lower.includes('tier 3')) subtitle = 'Vision';
      else if (lower.includes('tier 4')) subtitle = 'Draft';
      return `
        <div class="u-d-flex u-flex-col u-items-center u-s-43638e">
          <span class="badge u-fw-600 u-mono">${t}</span>
          <span class="u-nowrap u-text-muted" style="font-size:0.66rem;">${subtitle}</span>
        </div>
      `;
    }

    function renderTierBadges(m) {
      const tiers = (m.tiers && m.tiers.length > 0) ? m.tiers : (m.tier ? [m.tier] : ['Tier 1']);
      return `
        <div class="u-d-flex u-flex-col u-gap-1 u-items-center u-justify-center">
          ${tiers.map(t => renderTierBadge(t)).join('')}
        </div>
      `;
    }

    function copyMcpConfigSnippet() {
      const snippet = JSON.stringify({
        "mcpServers": {
          "souls_engine": {
            "url": "http://127.0.0.1:9123/mcp",
            "transport": "http"
          }
        }
      }, null, 2);
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(snippet).then(() => {
          showToast("Configuração MCP copiada para a área de transferência!");
        }).catch(() => {
          appPrompt("Copie a configuração MCP abaixo:", snippet, { title: "Configuração MCP", icon: "list" });
        });
      } else {
        appPrompt("Copie a configuração MCP abaixo:", snippet, { title: "Configuração MCP", icon: "list" });
      }
    }

    function renderTagBadge(tag) {
      if (!tag) return '';
      return `<span class="u-text-muted u-mono" style="font-size:0.68rem;">#${tag.trim()}</span>`;
    }

    function resolveAgenticProfile(m) {
      const tiers = (m.tiers && m.tiers.length > 0) ? m.tiers : (m.tier ? [m.tier] : []);
      const t = tiers.join(' ').toLowerCase();
      const name = `${m.model || ''} ${m.name || ''} ${(m.tags || []).join(' ')}`.toLowerCase();

      if (t.includes('tier 3') || name.includes('vl') || name.includes('vision') || name.includes('multimodal')) {
        return { icon: 'eye', title: 'Multimodal Vision', color: '#fb7185' };
      }
      if ((name.includes('agentic') && name.includes('coder')) || (name.includes('coder') && name.includes('tool'))) {
        return { icon: 'code', title: 'Agentic Coder', color: '#34d399' };
      }
      if (name.includes('function') || name.includes('tool') || name.includes('fc') || name.includes('xlam')) {
        return { icon: 'wrench', title: 'Tool Specialist', color: '#38bdf8' };
      }
      if (name.includes('mtp') || t.includes('tier 4') || name.includes('draft')) {
        return { icon: 'rocket', title: 'Speculative Draft', color: '#60a5fa' };
      }
      if (name.includes('reasoning') || name.includes('r1') || t.includes('tier 0.5') || name.includes('socratic')) {
        return { icon: 'search', title: 'Intent Probing', color: '#34d399' };
      }
      if (t.includes('tier 0') || name.includes('135m')) {
        return { icon: 'zap', title: 'Fast Triage', color: '#38bdf8' };
      }
      if (name.includes('coder') || name.includes('code') || name.includes('temper')) {
        return { icon: 'bot', title: 'Code Surgeon', color: '#c084fc' };
      }
      if (name.includes('hermes') || name.includes('nemotron')) {
        return { icon: 'crown', title: 'Master Candidate', color: '#fbbf24' };
      }
      return { icon: 'bot', title: 'General Subagent', color: '#A1A1AA' };
    }

    function sortLocalModels(key) {
      if (localModelSortKey === key) {
        localModelSortAsc = !localModelSortAsc;
      } else {
        localModelSortKey = key;
        localModelSortAsc = true;
      }
      renderLocalTable(localModelsList);
    }

    function handleLocalModelsSearch(query) {
      localModelFilterQuery = (query || '').toLowerCase().trim();
      renderLocalTable(localModelsList);
    }

    function setLocalSiliconFilter(filter) {
      localModelSiliconFilter = filter;
      ['all', 'dgpu', 'cpu'].forEach(f => {
        const btn = document.getElementById('btn-filter-local-' + f);
        if (btn) btn.classList.toggle('active', f === filter);
      });
      renderLocalTable(localModelsList);
    }

    function renderLocalTable(models) {
      const tbody = document.getElementById('local-arena-tbody');
      if (!models || models.length === 0) {
        tbody.innerHTML = '<tr><td class="u-text-center u-text-muted u-s-0acd09" colspan="13">Nenhum modelo físico encontrado.</td></tr>';
        return;
      }

      // Atualiza contadores dos pills de filtro e cabeçalho dinamicamente
      const dgpuCount = models.filter(m => m.target && m.target.includes('dGPU')).length;
      const cpuCount = models.filter(m => !(m.target && m.target.includes('dGPU'))).length;
      const elAll = document.getElementById('count-local-all');
      const elDgpu = document.getElementById('count-local-dgpu');
      const elCpu = document.getElementById('count-local-cpu');
      const badgeSubtab = document.getElementById('badge-subtab-installed-count');
      const totalHeader = document.getElementById('local-total-models');

      if (elAll) elAll.innerText = models.length;
      if (elDgpu) elDgpu.innerText = dgpuCount;
      if (elCpu) elCpu.innerText = cpuCount;
      if (badgeSubtab) badgeSubtab.innerText = models.length;
      if (totalHeader) totalHeader.innerText = `${models.length} modelos físicos`;

      // Filtragem
      let filtered = models.filter(m => {
        const isGpu = m.target && m.target.includes('dGPU');
        if (localModelSiliconFilter === 'dgpu' && !isGpu) return false;
        if (localModelSiliconFilter === 'cpu' && isGpu) return false;

        if (localModelFilterQuery) {
          const prof = resolveAgenticProfile(m);
          const tiersStr = (m.tiers || [m.tier]).join(' ');
          const capsStr = (m.capabilities || []).join(' ');
          const hay = `${m.model || ''} ${m.name || ''} ${tiersStr} ${capsStr} ${prof.title} ${m.quantization || ''} ${(m.tags || []).join(' ')} ${m.file_path || ''}`.toLowerCase();
          if (!hay.includes(localModelFilterQuery)) return false;
        }
        return true;
      });

      // Ordenação dinâmica
      filtered.sort((a, b) => {
        let cmp = 0;
        if (localModelSortKey === 'tier') {
          const tA = (a.tiers && a.tiers.length > 0) ? a.tiers[0] : a.tier;
          const tB = (b.tiers && b.tiers.length > 0) ? b.tiers[0] : b.tier;
          cmp = getTierRank(tA) - getTierRank(tB);
          if (cmp === 0) cmp = (a.model || a.name || '').localeCompare(b.model || b.name || '');
        } else if (localModelSortKey === 'name') {
          cmp = (a.model || a.name || '').localeCompare(b.model || b.name || '');
        } else if (localModelSortKey === 'profile') {
          cmp = resolveAgenticProfile(a).title.localeCompare(resolveAgenticProfile(b).title);
        } else if (localModelSortKey === 'size') {
          cmp = (a.size_mb || 0) - (b.size_mb || 0);
        } else if (localModelSortKey === 'vram') {
          const vA = parseFloat(a.vram) || 0;
          const vB = parseFloat(b.vram) || 0;
          cmp = vA - vB;
        } else if (localModelSortKey === 'tps') {
          const tA = a.tps || 0;
          const tB = b.tps || 0;
          cmp = tA - tB;
        } else if (localModelSortKey === 'e3') {
          cmp = (a.e3_score || 0) - (b.e3_score || 0);
        } else if (localModelSortKey === 'context') {
          cmp = (a.context_window || 0) - (b.context_window || 0);
        } else if (localModelSortKey === 'freshness') {
          cmp = (a.freshness_days !== undefined ? a.freshness_days : 999) - (b.freshness_days !== undefined ? b.freshness_days : 999);
        }
        return localModelSortAsc ? cmp : -cmp;
      });

      if (filtered.length === 0) {
        tbody.innerHTML = '<tr><td class="u-text-center u-text-muted u-s-0acd09" colspan="13">Nenhum modelo corresponde aos filtros aplicados.</td></tr>';
        return;
      }

      tbody.innerHTML = filtered.map(m => {
        const tagsHtml = `<div class="u-d-flex u-flex-wrap u-items-center u-s-4c5172">` +
          (m.tags || []).map(t => renderTagBadge(t)).join('') +
          `</div>`;
        const isGpu = m.target && m.target.includes('dGPU');
        const statusBadge = isGpu
          ? `<span class="badge badge-champion u-nowrap u-s-263c8b">${uiIcon('gamepad', 'icon-xs')} dGPU (${escapeHtml((window.soulsTelemetryState && window.soulsTelemetryState.gpuName) || 'Local')})</span>`
          : `<span class="badge badge-value u-nowrap u-s-263c8b">${uiIcon('zap', 'icon-xs')} Host CPU (AVX2)</span>`;
        const sizeMb = m.size_mb ? (m.size_mb > 1024 ? (m.size_mb / 1024).toFixed(2) + ' GB' : m.size_mb.toFixed(0) + ' MB') : '--';
        const modelId = m.model || m.name;
        const rowSlug = (modelId || '').toLowerCase().replace(/[^a-z0-9]/g, '-');

        // Perfil Agêntico
        const prof = resolveAgenticProfile(m);
        const profileHtml = `
          <div class="u-d-flex u-items-center u-gap-6p u-nowrap">
            <span class="u-d-inline-flex u-items-center u-s-933a8e">${uiIcon(prof.icon, 'icon-sm')}</span>
            <span class="u-fw-600 u-s-d3bc8d" style="color: ${prof.color};">${prof.title}</span>
          </div>
        `;

        // Capacidades do Modelo (VLM, Code, Reasoning, Chat)
        const caps = m.capabilities || ['chat'];
        let capsHtml = '<div class="u-d-flex u-gap-1 u-flex-wrap u-justify-center u-items-center">';
        if (m.has_mmproj || caps.includes('vision')) {
          capsHtml += `<span class="badge u-text-cyan u-s-339d3b" title="Suporta Visão Multimodal com projetor mmproj">${uiIcon('eye', 'icon-xs')} VLM</span>`;
        }
        if (caps.includes('code')) {
          capsHtml += `<span class="badge u-text-emerald u-s-6a81bf" title="Especialista em Código & AST">${uiIcon('code', 'icon-xs')} Code</span>`;
        }
        if (caps.includes('reasoning')) {
          capsHtml += `<span class="badge u-s-d8176c" title="Raciocínio Lógico & CoT">${uiIcon('brain', 'icon-xs')} CoT</span>`;
        }
        if (caps.length === 1 && caps[0] === 'chat') {
          capsHtml += `<span class="badge u-text-slate u-s-e4c8ed" title="Conversacional Geral">${uiIcon('message-square', 'icon-xs')} Chat</span>`;
        }
        capsHtml += '</div>';

        // VRAM & Margem WDDM (teto dinâmico via NVML)
        let vramHtml = '';
        if (isGpu) {
          const vramGb = m.size_mb ? (m.size_mb / 1024).toFixed(1) : '0';
          const vramLimitGb = (window.soulsTelemetryState && window.soulsTelemetryState.vramLimitMb) ? (window.soulsTelemetryState.vramLimitMb / 1024) : 4.0;
          const headroom = Math.max(0, (vramLimitGb - (m.size_mb / 1024))).toFixed(1);
          let folgaColor = '#34d399';
          let folgaLabel = `${uiIcon('check-circle', 'icon-xs')} Folga ${headroom} GB`;
          if (headroom < 0.6) {
            folgaColor = '#ef4444';
            folgaLabel = `${uiIcon('alert-triangle', 'icon-xs')} Folga ${headroom} GB (Risco)`;
          } else if (headroom < 1.2) {
            folgaColor = '#fbbf24';
            folgaLabel = `${uiIcon('info', 'icon-xs')} Folga ${headroom} GB`;
          }
          vramHtml = `
            <div class="mono text-center u-text-cyan u-fw-600 u-s-a768c1">${vramGb} GB</div>
            <div class="u-mt-2p u-nowrap u-fw-500 u-s-f6a7a6" style="color: ${folgaColor};">${folgaLabel}</div>
          `;
        } else {
          vramHtml = `
            <div class="mono text-center u-text-muted u-s-a768c1">0 MB</div>
            <div class="u-text-green u-mt-2p u-nowrap u-fw-500 u-s-f6a7a6">${uiIcon('zap', 'icon-xs')} Host RAM</div>
          `;
        }

        // Velocidade Empírica (Throughput, TTFT e TPOT)
        let speedHtml = '';
        if (m.tps && m.tps > 0) {
          const ttftStr = m.ttft_ms ? `${m.ttft_ms.toFixed(0)}ms` : '--';
          const tpotStr = m.tpot_ms ? `${m.tpot_ms.toFixed(0)}ms` : (m.tps > 0 ? (1000 / m.tps).toFixed(0) + 'ms' : '--');
          speedHtml = `
            <div class="mono text-center u-text-green u-fw-600 u-s-c79ecd">${uiIcon('zap', 'icon-xs')} ${m.tps.toFixed(1)} tok/s</div>
            <div class="u-text-muted u-mt-2p u-s-f6a7a6" title="TTFT: Tempo de resposta inicial • TPOT: Tempo por token gerado">
              TTFT: <strong class="u-text-cyan">${ttftStr}</strong> <span class="u-s-815433">•</span> TPOT: <strong class="u-text-slate">${tpotStr}</strong>
            </div>
          `;
        } else {
          const estVal = (m.estimated_tps && Number(m.estimated_tps) > 0)
            ? Number(m.estimated_tps).toFixed(1)
            : (isGpu ? '42.0' : '24.0');
          speedHtml = `
            <div class="u-text-muted u-text-center u-s-923ef2" title="Estimativa física calculada pela largura de banda do hardware vs tamanho da quantização">~${estVal} tok/s <span class="u-text-dark">(Est. Banda)</span></div>
            <div class="u-text-center u-mt-2p">
              <button class="btn u-text-cyan u-nowrap u-s-129880" data-lm-action="test-arena" data-model-id="${escapeHtml(modelId)}" title="Aferir velocidade real na Local Silicon Arena">
                Aferir ${uiIcon('trophy', 'icon-xs')}
              </button>
            </div>
          `;
        }

        // Eficiência E³ e Homologação
        let e3Html = '';
        if (m.e3_score && m.e3_score > 0) {
          const dateTitle = m.last_benchmarked_at ? `Último ensaio: ${m.last_benchmarked_at}` : 'Aferido no silício';
          e3Html = `
            <div class="text-center" title="${dateTitle} • Eficiência E³: ${m.e3_score.toFixed(1)}">
              <span class="badge u-fw-700 u-s-7ab53a">
                ${uiIcon('zap', 'icon-xs')} ${m.e3_score > 9000 ? '9999' : m.e3_score.toFixed(1)} E³
              </span>
              <div class="u-text-green u-mt-2p u-fw-600 u-s-778b43">${uiIcon('check-circle', 'icon-xs')} Homologado</div>
            </div>
          `;
        } else {
          e3Html = `
            <div class="text-center">
              <span class="badge u-s-eccd6d" title="Execute a prova na Silicon Arena para calcular a eficiência física e homologar o modelo.">
                ${uiIcon('clock', 'icon-xs')} Pendente
              </span>
            </div>
          `;
        }

        // Freshness ("Há X dias")
        const freshnessLabel = m.freshness || 'Hoje';
        const freshnessHtml = `
          <div class="text-center u-text-slate u-nowrap u-s-dbc8d1">
            ${uiIcon('calendar', 'icon-xs')} ${freshnessLabel}
          </div>
        `;

        const rawFileName = m.filename || ((m.file_path || '').split(/[\\/]/).pop()) || modelId;
        const displayArg = m.name || modelId;
        return `
          <tr id="local-row-${rowSlug}" data-model-id="${escapeHtml(modelId)}">
            <td>
              ${formatModelDisplayName(modelId, true)}
              <div class="u-text-muted u-overflow-hidden u-nowrap u-mt-2p u-s-25de43" title="${escapeHtml(m.file_path || '')}">
                ${escapeHtml(m.file_path || '')}
              </div>
            </td>
            <td class="text-center u-s-da57c5">
              <div class="u-d-flex u-gap-1 u-justify-center u-items-center">
                <button class="btn-apply-model local-btn u-s-96e357" data-lm-action="quick-apply" data-model-id="${escapeHtml(modelId)}" title="Aplicar este modelo local no Hermes">
                  ${uiIcon('zap', 'icon-sm')} Usar
                </button>
                <button class="btn u-nowrap u-s-fbea82" data-lm-action="test-arena" data-model-id="${escapeHtml(modelId)}" title="Aferir este modelo na Local Silicon Arena">
                  ${uiIcon('trophy', 'icon-sm')} Aferir
                </button>
                <button class="btn u-text-red u-nowrap u-s-fbea82" data-lm-action="delete-local" data-file-name="${escapeHtml(rawFileName)}" data-display-name="${escapeHtml(displayArg)}" title="Excluir arquivo GGUF do disco e liberar espaço">
                  ${uiIcon('trash', 'icon-sm')}
                </button>
              </div>
            </td>
            <td class="text-center u-s-da57c5">${renderTierBadges(m)}</td>
            <td class="u-s-da57c5">${profileHtml}</td>
            <td class="text-center u-s-da57c5">${capsHtml}</td>
            <td class="mono text-center u-nowrap u-s-da57c5">${sizeMb} <span class="u-text-cyan u-fw-700 u-s-a50fcb">•</span> <strong class="u-text-white">${m.quantization || 'Q4_K_M'}</strong></td>
            <td class="text-center u-s-da57c5">${vramHtml}</td>
            <td class="text-center u-s-da57c5">${speedHtml}</td>
            <td class="text-center u-s-da57c5">${e3Html}</td>
            <td class="mono text-center u-s-da57c5">${(m.context_window || 8192).toLocaleString()}</td>
            <td class="u-s-da57c5">${tagsHtml}</td>
            <td class="u-s-da57c5">${freshnessHtml}</td>
            <td class="text-center u-s-da57c5">${statusBadge}</td>
          </tr>
        `;
      }).join('');
    }

    async function deletePhysicalLocalModel(filename, displayName) {
      if (!filename) return;
      const confirmed = await appConfirm(
        `Deseja remover permanentemente o arquivo GGUF "${filename}" do disco para liberar espaço?\n\nEsta ação apaga os pesos físicos de ${displayName || filename}.`,
        {
          title: 'Excluir Modelo GGUF do Disco',
          icon: 'trash',
          confirmText: 'Excluir Arquivo GGUF',
          danger: true
        }
      );
      if (!confirmed) return;

      try {
        const res = await fetch(`/api/v1/inventory/models/${encodeURIComponent(filename)}`, {
          method: 'DELETE'
        });
        const data = await res.json();
        if (res.ok && (data.status === 'deleted' || data.status === 'success')) {
          showToast(`Modelo "${filename}" removido do disco com sucesso!`, 'success');
          await fetchLocalModels();
          if (typeof fetchModelHubRecommendations === 'function') fetchModelHubRecommendations();
        } else {
          showToast(`Não foi possível excluir "${filename}": ${data.message || 'erro desconhecido'}`, 'error');
        }
      } catch (err) {
        showToast(`Erro de rede ao excluir modelo: ${err.message}`, 'error');
      }
    }
    window.deletePhysicalLocalModel = deletePhysicalLocalModel;

    function extractQuantTagFromName(str) {
      if (!str) return '';
      const low = str.toLowerCase().replace(/-/g, '_');
      const tags = [
        'iq4_xs', 'iq4_nl', 'q4_k_l', 'q4_k_m', 'q4_k_s', 'q4_0', 'q4_1',
        'q5_k_l', 'q5_k_m', 'q5_k_s', 'q5_0', 'q5_1',
        'q6_k_l', 'q6_k', 'q8_0', 'q8_1',
        'iq3_m', 'iq3_xs', 'q3_k_l', 'q3_k_m', 'q3_k_s',
        'q2_k', 'fp16', 'bf16', 'f16'
      ];
      for (const t of tags) {
        if (low.includes(t)) return t.toUpperCase();
      }
      return '';
    }

    function stripQuantFromNameStem(str) {
      if (!str) return '';
      let s = str.toLowerCase().replace(/\.(gguf|bin)$/i, '').replace(/[-.]/g, '_');
      const markers = [
        '_iq4_xs', '_iq4_nl', '_q4_k_l', '_q4_k_m', '_q4_k_s', '_q4_0', '_q4_1',
        '_q5_k_l', '_q5_k_m', '_q5_k_s', '_q5_0', '_q5_1',
        '_q6_k_l', '_q6_k', '_q8_0', '_q8_1',
        '_iq3_m', '_iq3_xs', '_q3_k_l', '_q3_k_m', '_q3_k_s',
        '_q2_k', '_fp16', '_bf16', '_f16', '_imatrix', '_i1'
      ];
      for (const mk of markers) {
        const idx = s.indexOf(mk);
        if (idx !== -1) s = s.slice(0, idx) + s.slice(idx + mk.length);
      }
      return s.replace(/_/g, '');
    }

    function findArenaMatchForHubModel(model, activeFile, variantFile) {
      if (!arenaModelsData || arenaModelsData.length === 0) return null;
      return arenaModelsData.find(am =>
        (am.file_name && (
          (variantFile && am.file_name.toLowerCase() === variantFile.toLowerCase()) ||
          (activeFile && (am.file_name.toLowerCase() === activeFile.toLowerCase() || activeFile.toLowerCase().includes(am.file_name.toLowerCase())))
        )) ||
        (am.name && model && model.model_name && (
          am.name.toLowerCase() === model.model_name.toLowerCase() ||
          stripQuantFromNameStem(am.file_name || '') === stripQuantFromNameStem(variantFile || model.local_file_path || '')
        ))
      ) || null;
    }

    // Correspondência estrita com modelos reais baixados em disco (respeitando quantização)
    function findInstalledModelMatch(targetFileName, repoId = '', modelName = '', requiredQuantTag = '') {
      if (!localModelsList || localModelsList.length === 0) return null;
      const targetLower = (targetFileName || '').toLowerCase().replace(/\.gguf$/, '');
      const targetQuant = (requiredQuantTag || extractQuantTagFromName(targetFileName)).toUpperCase();
      const targetBase = stripQuantFromNameStem(targetFileName);

      for (const m of localModelsList) {
        const filePath = m.file_path || '';
        const realFileName = filePath.split(/[\\/]/).pop() || m.model || m.name || '';
        const fnLower = realFileName.toLowerCase().replace(/\.gguf$/, '');
        const mQuant = (m.quantization && m.quantization !== 'UNKNOWN'
          ? m.quantization
          : extractQuantTagFromName(realFileName)).toUpperCase();

        // 1. Match exato de nome de arquivo GGUF (sempre soberano)
        if (targetLower && fnLower === targetLower) {
          return { ...m, realFileName };
        }

        // 2. Match de Stem limpo + igualdade estrita de quantização
        if (targetLower && fnLower) {
          const cleanTarget = targetLower.replace(/[-_.]/g, '');
          const cleanFn = fnLower.replace(/[-_.]/g, '');
          if (cleanTarget === cleanFn) {
            return { ...m, realFileName };
          }
          const fnBase = stripQuantFromNameStem(realFileName);
          if (targetBase.length >= 6 && fnBase.length >= 6 && (fnBase === targetBase || fnBase.includes(targetBase) || targetBase.includes(fnBase))) {
            const quantMatches = !targetQuant
              || mQuant === targetQuant
              || (!mQuant && targetQuant === 'Q4_K_M');
            if (quantMatches) {
              return { ...m, realFileName };
            }
          }
        }
      }
      return null;
    }

    let targetArenaModelId = null;

    function testModelInArena(modelId) {
      targetArenaModelId = modelId;
      switchTab('tab-local');
      switchLocalSubtab('installed');
      if (arenaModelsData && arenaModelsData.length > 0) {
        selectModelInArenaRunner(modelId);
      }
      setTimeout(() => {
        const runner = document.getElementById('arena-runner-card');
        if (runner) {
          runner.scrollIntoView({ behavior: 'smooth', block: 'start' });
          runner.classList.remove('editor-line-flash');
          void runner.offsetWidth;
          runner.classList.add('editor-line-flash');
          setTimeout(() => runner.classList.remove('editor-line-flash'), 1800);
        }
      }, 80);
      showToast(`Modelo ${modelId} preparado na Silicon Arena. Pronto para aferição!`, 'success');
    }

    function selectModelInArenaRunner(targetId) {
      const select = document.getElementById('arena-runner-model-select');
      if (!select || !arenaModelsData || arenaModelsData.length === 0) return;

      const cleanTarget = (targetId || '').toLowerCase().replace(/\.gguf$/, '').replace(/[-_]/g, '');
      let foundIndex = -1;

      for (let i = 0; i < arenaModelsData.length; i++) {
        const m = arenaModelsData[i];
        const mid = (m.model_id || '').toLowerCase().replace(/[-_]/g, '');
        const mname = (m.name || '').toLowerCase().replace(/\.gguf$/, '').replace(/[-_]/g, '');
        const mpath = (m.file_path || '').toLowerCase().replace(/[-_]/g, '');
        if (mid === cleanTarget || mname === cleanTarget || mpath.includes(cleanTarget) || cleanTarget.includes(mid)) {
          foundIndex = i;
          break;
        }
      }

      if (foundIndex >= 0) {
        select.selectedIndex = foundIndex;
      }

      // Atualiza preview de compatibilidade e opções do select de tipo
      onArenaModelSelectChange(select.value);

      // Scroll suave até o runner e highlight visual
      setTimeout(() => {
        const card = document.getElementById('arena-runner-card');
        if (card) {
          card.scrollIntoView({ behavior: 'smooth', block: 'center' });
          card.classList.add('highlight-pulse');
          setTimeout(() => card.classList.remove('highlight-pulse'), 2200);
        }
        // Destaque na tabela se o elemento existir
        const rowId = 'arena-row-' + (select.value || '').toLowerCase().replace(/[^a-z0-9]/g, '-');
        const rowEl = document.getElementById(rowId);
        if (rowEl) {
          rowEl.classList.add('highlight-row');
          setTimeout(() => rowEl.classList.remove('highlight-row'), 2500);
        }
      }, 100);
    }

    function onArenaModelSelectChange(modelId) {
      if (!arenaModelsData || arenaModelsData.length === 0) return;
      const model = arenaModelsData.find(m => m.model_id === modelId) || arenaModelsData[0];
      if (!model) return;

      // 1. Atualiza Card de Preview
      const tierBadge = document.getElementById('arena-preview-tier-badge');
      const previewTitle = document.getElementById('arena-preview-title');
      const previewSub = document.getElementById('arena-preview-sub');
      const pillsContainer = document.getElementById('arena-preview-capabilities-pills');

      if (tierBadge) tierBadge.innerText = model.tier || 'Tier 1';
      if (previewTitle) {
        const isBench = model.status === 'BENCHMARKED';
        const tpsStr = model.latest_tps ? ` (${model.latest_tps.toFixed(1)} tok/s)` : '';
        previewTitle.innerHTML = `<strong>${model.name}</strong> • <span style="color: ${isBench ? 'var(--emerald)' : '#facc15'};">${isBench ? uiIcon('check-circle', 'icon-xs') + ' Homologado' + tpsStr : uiIcon('clock', 'icon-xs') + ' Pendente de Aferição'}</span>`;
      }
      if (previewSub) {
        const sizeGb = (model.size_mb / 1024).toFixed(1);
        const isGpu = model.size_mb < 5120;
        const targetStr = isGpu ? 'dGPU Dedicada (CUDA)' : 'Host CPU (AVX2)';
        const vramLimitGb = (window.soulsTelemetryState && window.soulsTelemetryState.vramLimitMb) ? (window.soulsTelemetryState.vramLimitMb / 1024) : 4.0;
        const vramFree = Math.max(0, vramLimitGb - (model.size_mb / 1024)).toFixed(1);
        previewSub.innerText = `${model.quantization || 'GGUF'} • ${sizeGb} GB • Silício Ideal: ${targetStr} • Folga WDDM: ~${vramFree} GB`;
      }

      if (pillsContainer) {
        let pillsHtml = '';
        if (model.has_mmproj) {
          pillsHtml += `<span class="badge u-text-cyan u-s-945e20">${uiIcon('eye', 'icon-xs')} Visão Multimodal (mmproj ${uiIcon('check-circle', 'icon-xs')})</span>`;
        } else {
          pillsHtml += `<span class="badge u-text-muted u-s-5ade7a">${uiIcon('file-text', 'icon-xs')} LLM Texto Puro</span>`;
        }
        if ((model.name || '').toLowerCase().includes('coder') || (model.model_id || '').toLowerCase().includes('coder')) {
          pillsHtml += `<span class="badge u-text-emerald u-s-7de9d2">${uiIcon('code', 'icon-xs')} Code & AST</span>`;
        }
        if ((model.name || '').toLowerCase().includes('reasoning') || (model.tier || '').includes('0')) {
          pillsHtml += `<span class="badge u-s-5f9dc5">${uiIcon('brain', 'icon-xs')} Raciocínio CoT</span>`;
        }
        const sInfo = model.speculative_info;
        if (sInfo) {
          if (sInfo.status === 'PairedAvailable') {
            pillsHtml += `<span class="badge u-text-emerald u-s-705c98" title="${escapeHtml(sInfo.reason || '')}">${uiIcon('zap', 'icon-xs')} Par Draft: ${escapeHtml(sInfo.companion_id || '0.5B')}</span>`;
          } else if (sInfo.status === 'NativeMtp') {
            pillsHtml += `<span class="badge u-s-762314" title="${escapeHtml(sInfo.reason || '')}">${uiIcon('zap', 'icon-xs')} MTP Embutido</span>`;
          } else if (sInfo.status === 'Sub1bExempt') {
            pillsHtml += `<span class="badge u-text-muted u-s-f3a75f" title="${escapeHtml(sInfo.reason || '')}">${uiIcon('zap', 'icon-xs')} Sub-1B (Isento)</span>`;
          } else if (sInfo.status === 'CompanionMissing') {
            pillsHtml += `<span class="badge u-s-8bb761" title="${escapeHtml(sInfo.reason || '')}">${uiIcon('zap', 'icon-xs')} Par Draft Ausente</span>`;
          }
        }
        pillsContainer.innerHTML = pillsHtml;
      }

      // 2. Adapta o Select de Tipos de Prova
      const typeSelect = document.getElementById('arena-runner-type-select');
      const optVlm = document.getElementById('opt-arena-type-vlm');
      if (typeSelect && optVlm) {
        if (model.has_mmproj) {
          optVlm.disabled = false;
          optVlm.innerText = 'Visão Multimodal (Pareamento de Projetor VLM mmproj - Ativo)';
          optVlm.style.color = 'var(--cyan)';
        } else {
          optVlm.disabled = true;
          optVlm.innerText = 'Visão Multimodal (Indisponível: sem projetor mmproj)';
          optVlm.style.color = 'var(--text-muted)';
          if (typeSelect.value === '3') {
            typeSelect.value = '1';
          }
        }
      }

      const optSpec = document.getElementById('opt-arena-type-speculative');
      if (typeSelect && optSpec) {
        const sInfo = model.speculative_info;
        if (sInfo && sInfo.status === 'PairedAvailable') {
          optSpec.disabled = false;
          optSpec.innerText = `Aceleração Especulativa (Par Ativo: ${sInfo.companion_id || 'Draft'})`;
          optSpec.style.color = 'var(--emerald)';
        } else if (sInfo && sInfo.status === 'NativeMtp') {
          optSpec.disabled = false;
          optSpec.innerText = 'Aceleração Especulativa (MTP Nativo Embutido)';
          optSpec.style.color = '#c084fc';
        } else if (sInfo && sInfo.status === 'Sub1bExempt') {
          optSpec.disabled = true;
          optSpec.innerText = 'Aceleração Especulativa (Indisponível: Modelos < 1B já operam no limite do silício)';
          optSpec.style.color = 'var(--text-muted)';
          if (typeSelect.value === '4') typeSelect.value = '1';
        } else {
          optSpec.disabled = true;
          const recStr = sInfo?.recommended_companion ? ` - ex: ${sInfo.recommended_companion}` : '';
          optSpec.innerText = `Aceleração Especulativa (Requer par draft no disco${recStr})`;
          optSpec.style.color = 'var(--text-muted)';
          if (typeSelect.value === '4') typeSelect.value = '1';
        }
      }

      // 3. Adapta sugestão de acelerador
      const engineSelect = document.getElementById('arena-runner-engine-select');
      if (engineSelect) {
        if (model.size_mb > 5120 || (model.tier && (model.tier.includes('0') && !model.tier.includes('1')))) {
          engineSelect.value = 'llama-cpu';
        } else {
          engineSelect.value = 'llama-cuda';
        }
      }
    }

    function onArenaBenchmarkTypeChange() {
      const modelId = document.getElementById('arena-runner-model-select')?.value;
      const typeSelect = document.getElementById('arena-runner-type-select');
      if (!typeSelect || !modelId) return;

      const model = (arenaModelsData || []).find(m => m.model_id === modelId);
      if (typeSelect.value === '3' && model && !model.has_mmproj) {
        showToast('Este modelo não possui projetor multimodal (mmproj). Selecionando teste de velocidade.', 'warning');
        typeSelect.value = '1';
      }
      if (typeSelect.value === '4' && model) {
        const sInfo = model.speculative_info;
        if (!sInfo || (sInfo.status !== 'PairedAvailable' && sInfo.status !== 'NativeMtp')) {
          showToast(`Aceleração especulativa indisponível: ${sInfo?.reason || 'Requer par rascunho compatível'}`, 'warning');
          typeSelect.value = '1';
        }
      }
    }

    function setArenaStep(stepNumber) {
      for (let i = 1; i <= 4; i++) {
        const el = document.getElementById('arena-step-' + i);
        if (!el) continue;
        const labelEl = el.querySelector('div:first-child');
        if (i < stepNumber) {
          el.style.background = 'rgba(16, 185, 129, 0.15)';
          el.style.borderColor = 'rgba(16, 185, 129, 0.5)';
          if (labelEl) {
            labelEl.style.color = 'var(--emerald)';
            labelEl.innerHTML = 'FASE ' + i + ' ' + uiIcon('check-circle', 'icon-xs');
          }
        } else if (i === stepNumber) {
          el.style.background = 'rgba(6, 182, 212, 0.2)';
          el.style.borderColor = 'var(--cyan)';
          if (labelEl) {
            labelEl.style.color = 'var(--cyan)';
            labelEl.innerHTML = 'FASE ' + i + ' ' + uiIcon('clock', 'icon-xs');
          }
        } else {
          el.style.background = 'rgba(17, 17, 19, 0.5)';
          el.style.borderColor = 'rgba(255, 255, 255, 0.08)';
          if (labelEl) {
            labelEl.style.color = 'var(--text-muted)';
            labelEl.innerText = 'FASE ' + i;
          }
        }
      }
    }

    // ==========================================
    // 3.0.1 BATCH BENCHMARK RUNNER (HOMOLOGAÇÃO SEQUENCIAL EM LOTE)
    // ==========================================
    let batchBenchmarkAborted = false;
    let isBatchBenchmarkRunning = false;

    function openBatchBenchmarkModal() {
      if (!arenaModelsData || arenaModelsData.length === 0) {
        showToast('Nenhum modelo detectado para homologação em lote.', 'warning');
        return;
      }
      const modal = document.getElementById('arena-batch-modal');
      const listEl = document.getElementById('arena-batch-models-list');
      const badge = document.getElementById('arena-batch-summary-badge');
      if (!modal || !listEl) return;

      let totalTests = 0;
      let listHtml = '';

      arenaModelsData.forEach((m, idx) => {
        const tests = ['1. Velocidade', '2. Cognitivo'];
        if (m.has_mmproj) tests.push('3. Visão (mmproj)');
        const sInfo = m.speculative_info;
        if (sInfo && (sInfo.status === 'PairedAvailable' || sInfo.status === 'NativeMtp')) {
          tests.push('4. Especulativo');
        }
        totalTests += tests.length;

        const isGpu = m.size_mb < 5120;
        const targetStr = isGpu ? `${uiIcon('gamepad', 'icon-xs')} dGPU` : `${uiIcon('zap', 'icon-xs')} CPU`;
        listHtml += `
          <div class="u-d-flex u-justify-between u-items-center u-gap-2 u-s-4ec25a">
            <div class="u-fw-600 u-text-white u-overflow-hidden u-nowrap u-s-fcf835">
              ${idx + 1}. ${escapeHtml(m.name)} <span class="u-text-muted u-s-3b4cd3">(${targetStr})</span>
            </div>
            <div class="u-d-flex u-gap-1 u-flex-wrap">
              ${tests.map(t => `<span class="badge u-text-cyan u-s-fb1661">${t}</span>`).join('')}
            </div>
          </div>
        `;
      });

      listEl.innerHTML = listHtml;
      const estMin = Math.max(1, Math.ceil(totalTests * 0.45));
      if (badge) badge.innerText = `${arenaModelsData.length} Modelos • ${totalTests} Provas (~${estMin} min)`;

      modal.classList.add('active');
    }

    async function closeBatchBenchmarkModal() {
      if (isBatchBenchmarkRunning) {
        const ok = await appConfirm('A homologação sequencial está em andamento. Deseja realmente interromper e fechar?', {
          title: 'Interromper Homologação',
          icon: 'square',
          confirmText: 'Sim, Interromper',
          danger: true
        });
        if (!ok) {
          return;
        }
        abortBatchBenchmark();
      }
      const modal = document.getElementById('arena-batch-modal');
      if (modal) modal.classList.remove('active');
    }

    function abortBatchBenchmark() {
      batchBenchmarkAborted = true;
      const cancelBtn = document.getElementById('btn-cancel-batch-benchmark');
      if (cancelBtn) {
        cancelBtn.disabled = true;
        cancelBtn.innerHTML = `${uiIcon('square', 'icon-xs')} Interrompendo...`;
      }
      appendBatchLog('[AVISO] Sinal de cancelamento recebido. Finalizando ensaio atual...');
    }

    function appendBatchLog(text) {
      const logsEl = document.getElementById('arena-batch-logs');
      if (!logsEl) return;
      const now = new Date().toLocaleTimeString();
      logsEl.innerHTML += `<div><span class="u-text-muted">${now}</span> ${escapeHtml(text)}</div>`;
      logsEl.scrollTop = logsEl.scrollHeight;
    }

    async function startBatchBenchmark() {
      if (isBatchBenchmarkRunning || !arenaModelsData || arenaModelsData.length === 0) return;
      isBatchBenchmarkRunning = true;
      batchBenchmarkAborted = false;

      const startBtn = document.getElementById('btn-start-batch-benchmark');
      const cancelBtn = document.getElementById('btn-cancel-batch-benchmark');
      const closeBtn = document.getElementById('btn-close-batch-modal');
      const progressSec = document.getElementById('arena-batch-progress-section');
      const progressBar = document.getElementById('arena-batch-progress-bar');
      const progressPercent = document.getElementById('arena-batch-progress-percent');
      const currentTask = document.getElementById('arena-batch-current-task');
      const logsEl = document.getElementById('arena-batch-logs');

      if (startBtn) startBtn.style.display = 'none';
      if (cancelBtn) {
        cancelBtn.style.display = 'inline-block';
        cancelBtn.disabled = false;
        cancelBtn.innerHTML = `${uiIcon('square', 'icon-xs')} Interromper Fila`;
      }
      if (closeBtn) closeBtn.disabled = true;
      if (progressSec) progressSec.style.display = 'block';
      if (logsEl) logsEl.innerHTML = '';

      // Build task queue
      const taskQueue = [];
      arenaModelsData.forEach(m => {
        taskQueue.push({ modelId: m.model_id, name: m.name, type: 1, typeName: 'Velocidade & Memória' });
        taskQueue.push({ modelId: m.model_id, name: m.name, type: 2, typeName: 'Avaliação Cognitiva' });
        if (m.has_mmproj) {
          taskQueue.push({ modelId: m.model_id, name: m.name, type: 3, typeName: 'Visão Multimodal' });
        }
        const sInfo = m.speculative_info;
        if (sInfo && (sInfo.status === 'PairedAvailable' || sInfo.status === 'NativeMtp')) {
          taskQueue.push({ modelId: m.model_id, name: m.name, type: 4, typeName: 'Aceleração Especulativa' });
        }
      });

      appendBatchLog(`[INÍCIO] Iniciando bateria para ${arenaModelsData.length} modelos (${taskQueue.length} provas sequenciais).`);

      let completedCount = 0;
      const totalTasks = taskQueue.length;

      for (let i = 0; i < totalTasks; i++) {
        if (batchBenchmarkAborted) {
          appendBatchLog('[CANCELADO] Fila de homologação interrompida pelo operador.');
          break;
        }

        const task = taskQueue[i];
        const pct = Math.round((i / totalTasks) * 100);
        if (progressBar) progressBar.style.width = pct + '%';
        if (progressPercent) progressPercent.innerText = pct + '%';
        if (currentTask) currentTask.innerText = `[${i + 1}/${totalTasks}] ${task.name} • ${task.typeName}`;

        appendBatchLog(`[${i + 1}/${totalTasks}] Executando ${task.typeName} em '${task.name}'...`);

        try {
          const res = await fetch('/api/v1/arena/benchmark/run', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              model_id: task.modelId,
              benchmark_type: task.type
            })
          });

          if (!res.ok) {
            const err = await res.json().catch(() => ({}));
            appendBatchLog(`  [ERRO] ${err.message || res.statusText}`);
          } else {
            const data = await res.json();
            const metrics = data.metrics || {};
            let metricSummary = '';
            if (metrics.tps) metricSummary += `${metrics.tps.toFixed(1)} tok/s`;
            if (metrics.ttft_ms) metricSummary += ` | TTFT: ${metrics.ttft_ms.toFixed(0)}ms`;
            if (metrics.speedup_ratio) metricSummary += `Speedup: ${metrics.speedup_ratio.toFixed(2)}x`;
            if (metrics.cognitive_score) metricSummary += `Score: ${metrics.cognitive_score.toFixed(1)}`;
            appendBatchLog(`  [OK] Concluído! [${metricSummary || 'Auditado'}]`);
            completedCount++;
          }
        } catch (err) {
          appendBatchLog(`  [FALHA] Falha de rede/execução: ${err.message}`);
        }

        // Delay between physical allocations to guarantee WDDM VRAM garbage collection
        await new Promise(r => setTimeout(r, 600));
      }

      if (progressBar) progressBar.style.width = '100%';
      if (progressPercent) progressPercent.innerText = '100%';
      if (currentTask) currentTask.innerText = `Homologação concluída (${completedCount}/${totalTasks} testes)`;
      appendBatchLog(`[FIM] Fila finalizada. Atualizando registros do Heuristic Vault...`);

      // Refresh live telemetry & models
      await Promise.all([fetchLocalArenaData(), fetchLocalModels()]);

      showToast(`Homologação em lote concluída: ${completedCount} de ${totalTasks} testes auditados com sucesso!`, 'success');

      isBatchBenchmarkRunning = false;
      if (startBtn) {
        startBtn.style.display = 'inline-block';
        startBtn.innerHTML = `${uiIcon('refresh', 'icon-xs')} Re-executar Homologação Completa`;
      }
      if (cancelBtn) cancelBtn.style.display = 'none';
      if (closeBtn) closeBtn.disabled = false;
    }

    // ==========================================
    // 3.1 MODEL HUB & HARDWARE PROFILER (RFC-007)
    // ==========================================
    let currentLocalSubtab = 'installed';
    let hubHardwareData = null;
    let hubRecommendationsData = null;
    let curatedCatalogData = [];
    let currentCuratedProfileFilter = 'all';
    let downloadEventSource = null;

    function switchLocalSubtab(subtab) {
      if (subtab === 'arena') {
        switchLocalSubtab('installed');
        const runner = document.getElementById('arena-runner-card');
        if (runner) runner.scrollIntoView({ behavior: 'smooth', block: 'start' });
        return;
      }
      if (subtab === 'switchboard') {
        switchTab('tab-skills');
        if (typeof switchSkillsSubtab === 'function') switchSkillsSubtab('switchboard');
        return;
      }

      currentLocalSubtab = subtab;
      document.querySelectorAll('#tab-local .subtab-btn').forEach(btn => btn.classList.remove('active'));
      const activeBtn = document.getElementById('btn-subtab-' + subtab);
      if (activeBtn) activeBtn.classList.add('active');

      const panelInstalled = document.getElementById('panel-local-installed');
      const panelCloud = document.getElementById('panel-local-cloud');
      const panelHub = document.getElementById('panel-local-hub');
      const panelFleet = document.getElementById('panel-local-fleet');
      const panelFallback = document.getElementById('panel-local-fallback');

      if (subtab !== 'hub') {
        disconnectDownloadsSSE();
      }
      if (panelFleet) {
        panelFleet.classList.toggle('is-hidden', subtab !== 'fleet');
        panelFleet.style.display = subtab === 'fleet' ? 'block' : 'none';
      }

      if (subtab === 'installed') {
        if (panelInstalled) panelInstalled.style.display = 'block';
        if (panelCloud) panelCloud.style.display = 'none';
        if (panelHub) panelHub.style.display = 'none';
        if (panelFallback) panelFallback.style.display = 'none';
        fetchLocalModels();
        fetchLocalArenaData();
      } else if (subtab === 'cloud') {
        if (panelInstalled) panelInstalled.style.display = 'none';
        if (panelCloud) panelCloud.style.display = 'block';
        if (panelHub) panelHub.style.display = 'none';
        if (panelFallback) panelFallback.style.display = 'none';
        fetchCloudChampions();
      } else if (subtab === 'hub') {
        if (panelInstalled) panelInstalled.style.display = 'none';
        if (panelCloud) panelCloud.style.display = 'none';
        if (panelHub) panelHub.style.display = 'block';
        if (panelFallback) panelFallback.style.display = 'none';
        fetchHardwareAndRecommendations();
        fetchInventoryDownloads();
        connectDownloadsSSE();
      } else if (subtab === 'fleet') {
        if (panelInstalled) panelInstalled.style.display = 'none';
        if (panelCloud) panelCloud.style.display = 'none';
        if (panelHub) panelHub.style.display = 'none';
        if (panelFallback) panelFallback.style.display = 'none';
        if (typeof window.loadHermesFleetStrategy === 'function') {
          window.loadHermesFleetStrategy();
        }
      } else if (subtab === 'fallback') {
        if (panelInstalled) panelInstalled.style.display = 'none';
        if (panelCloud) panelCloud.style.display = 'none';
        if (panelHub) panelHub.style.display = 'none';
        if (panelFallback) panelFallback.style.display = 'block';
        fetchFallbackQuarantines();
        fetchFallbackProviders();
      }
    }

    // ==========================================
    // 3.1.5 UNIVERSAL CLOUD GATEWAY & FALLBACK (v0.7.3)
    // ==========================================
    async function fetchFallbackQuarantines() {
      try {
        const resp = await fetch('/api/v1/router/quarantines');
        const data = await resp.json();
        const statusEl = document.getElementById('circuit-breaker-status');
        const detailEl = document.getElementById('circuit-breaker-detail');
        const sectionEl = document.getElementById('quarantine-section');
        const tbodyEl = document.getElementById('quarantine-tbody');

        if (data.status === 'success') {
          const count = data.count || 0;
          const badgeEl = document.getElementById('badge-subtab-fallback-count');
          if (badgeEl) {
            if (count === 0) {
              badgeEl.innerText = 'Ativo';
              badgeEl.style.background = 'rgba(16, 185, 129, 0.2)';
              badgeEl.style.color = 'var(--emerald)';
            } else {
              badgeEl.innerHTML = `${count} ${uiIcon('alert-triangle', 'icon-xs')}`;
              badgeEl.style.background = 'rgba(245, 158, 11, 0.2)';
              badgeEl.style.color = 'var(--amber)';
            }
          }

          if (count === 0) {
            if (statusEl) {
              statusEl.innerText = '● 100% Nominal (0 Quarentenas)';
              statusEl.style.color = 'var(--emerald)';
            }
            if (detailEl) detailEl.innerText = 'Nenhum provedor sob rate limit (429) ou indisponibilidade (500).';
            if (sectionEl) sectionEl.style.display = 'none';
          } else {
            if (statusEl) {
              statusEl.innerHTML = `${uiIcon('alert-triangle', 'icon-xs')} ${count} Modelo(s) em Quarentena`;
              statusEl.style.color = 'var(--amber)';
            }
            if (detailEl) detailEl.innerText = 'Desvio automático ativo para o próximo modelo da Fronteira de Pareto.';
            if (sectionEl) sectionEl.style.display = 'block';
            if (tbodyEl) {
              tbodyEl.innerHTML = (data.active_quarantines || []).map(q => `
                <tr>
                  <td><code class="mono u-text-amber u-fw-700">${escapeHtml(q.model_id)}</code></td>
                  <td><span class="chip chip-amber u-s-dbc8d1">${escapeHtml(q.incident)}</span></td>
                  <td>${escapeHtml(q.remaining_secs)}s restantes</td>
                  <td>
                    <button class="btn btn-sm btn-cyan u-s-d2340c" data-reset-quarantine="${escapeHtml(q.model_id)}">
                      ${uiIcon('refresh', 'icon-sm')} Resetar
                    </button>
                  </td>
                </tr>
              `).join('');
            }
          }
        }
      } catch (err) {
        console.warn('Erro ao carregar quarentenas:', err);
      }
    }

    async function resetFallbackQuarantines(modelId) {
      try {
        const resp = await fetch('/api/v1/router/quarantines', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ model_id: modelId || 'all' })
        });
        const res = await resp.json();
        if (res.status === 'success') {
          showToast(res.message || 'Quarentenas resetadas', 'success');
          fetchFallbackQuarantines();
        } else {
          showToast(res.message || 'Erro ao resetar quarentenas', 'error');
        }
      } catch (err) {
        showToast('Falha na requisição de reset: ' + err, 'error');
      }
    }

    async function fetchFallbackProviders() {
      try {
        const resp = await fetch('/api/v1/router/providers');
        const data = await resp.json();
        const gridEl = document.getElementById('fallback-providers-grid');
        if (data.status === 'success' && gridEl) {
          gridEl.innerHTML = (data.providers || []).map(p => `
            <div class="u-d-flex u-flex-col u-justify-between u-s-ffbb36">
              <div>
                <div class="u-d-flex u-justify-between u-items-center u-mb-6p">
                  <strong class="u-s-5b3e83">${escapeHtml(p.name)}</strong>
                  <span class="chip chip-cyan u-s-6262d0">${escapeHtml(p.tier)}</span>
                </div>
                <div class="u-text-muted u-mb-2 u-s-d3bc8d">
                  Modelos: <span class="u-s-058a53">${escapeHtml((p.models || []).join(', '))}</span>
                </div>
                <div class="u-text-cyan u-mb-6p u-s-7d0f7b">
                  ${uiIcon('lightbulb', 'icon-xs')} <strong>Cache:</strong> ${escapeHtml(p.cache_discount)}
                </div>
                <div class="u-text-muted u-s-dbc8d1">
                  ${uiIcon('zap', 'icon-xs')} <strong>Latência:</strong> ${escapeHtml(p.latency_factor)}
                </div>
              </div>
              <div class="u-mt-10p u-text-green u-fw-700 u-s-dbc8d1">
                ● ${escapeHtml(p.status)}
              </div>
            </div>
          `).join('');
        }
      } catch (err) {
        console.warn('Erro ao carregar provedores:', err);
      }
    }

    async function simulateFallbackChain() {
      const category = document.getElementById('sim-task-category').value;
      const inputTokens = parseInt(document.getElementById('sim-input-tokens').value || '4000', 10);
      const cachedTokens = parseInt(document.getElementById('sim-cached-tokens').value || '0', 10);
      const budgetCapVal = document.getElementById('sim-budget-cap').value;
      const budgetCap = budgetCapVal ? parseFloat(budgetCapVal) : null;

      const payload = {
        task_id: 'sim_' + Date.now(),
        category,
        estimated_input_tokens: inputTokens,
        estimated_cached_input_tokens: cachedTokens,
        estimated_output_tokens: 1000,
        max_budget_usd: budgetCap,
        max_fallbacks: 4
      };

      try {
        const resp = await fetch('/api/v1/router/fallback/chain', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(payload)
        });
        const data = await resp.json();
        const resultsEl = document.getElementById('sim-chain-results');
        const timeEl = document.getElementById('sim-resolution-time');
        const cardsEl = document.getElementById('sim-chain-cards');

        if (data.status === 'success') {
          if (resultsEl) resultsEl.style.display = 'block';
          if (timeEl) timeEl.innerText = `${data.resolution_ms.toFixed(2)} ms (SLA <150ms)`;

          const p = data.primary;
          let html = `
            <div class="u-s-fb7d5a">
              <div class="u-d-flex u-justify-between u-items-center">
                <div>
                  <span class="chip chip-emerald u-s-ce21ba">1º CANDIDATO PRINCIPAL</span>
                  <strong class="u-text-green u-s-27895a">${p.model_id}</strong>
                  <span class="u-text-muted u-s-78b0f8">(Provedor: ${p.provider})</span>
                </div>
                <div class="u-fw-700 u-text-green u-s-933a8e">
                  Utilidade U: ${p.utility_score.toFixed(3)}
                </div>
              </div>
              <div class="u-d-flex u-gap-4 u-text-muted u-mt-6p u-s-d3bc8d">
                <span>Custo Projetado: <strong class="u-s-058a53">$${p.projected_cost_usd.toFixed(5)}</strong></span>
                <span>Latência Projetada: <strong class="u-s-058a53">${p.projected_latency_ms.toFixed(0)} ms</strong></span>
                <span>Tier: <strong class="u-s-058a53">${p.tier_name}</strong></span>
              </div>
            </div>
          `;

          (data.fallbacks || []).forEach((fb, idx) => {
            const cdBadge = fb.in_cooldown ? `<span class="chip chip-amber u-s-60c951">QUARENTENA (${fb.cooldown_remaining_secs}s)</span>` : '';
            html += `
              <div class="u-s-e818b6">
                <div class="u-d-flex u-justify-between u-items-center">
                  <div>
                    <span class="chip chip-purple u-s-ce21ba">${idx + 2}º FALLBACK</span>
                    <strong class="u-s-2ee5b5">${fb.model_id}</strong>
                    ${cdBadge}
                    <span class="u-text-muted u-s-78b0f8">(Provedor: ${fb.provider})</span>
                  </div>
                  <div class="u-text-purple u-s-22b62c">
                    Utilidade U: ${fb.utility_score.toFixed(3)}
                  </div>
                </div>
                <div class="u-d-flex u-gap-4 u-text-muted u-mt-1 u-s-dbc8d1">
                  <span>Custo: $${fb.projected_cost_usd.toFixed(5)}</span>
                  <span>Latência: ${fb.projected_latency_ms.toFixed(0)} ms</span>
                </div>
              </div>
            `;
          });

          if (cardsEl) cardsEl.innerHTML = html;
        } else {
          showToast(data.message || 'Erro na simulação', 'error');
        }
      } catch (err) {
        showToast('Falha na simulação: ' + err, 'error');
      }
    }

    // ==========================================
    // 3.2 LOCAL SILICON ARENA (ADR-007)
    // ==========================================
    let arenaModelsData = [];
    let arenaTelemetryData = [];
    let currentArenaModelsFilter = 'all';
    let currentArenaSearchQuery = '';
    let currentArenaSortKey = 'tier';
    let currentArenaSortAsc = true;

    async function fetchLocalArenaData() {
      try {
        const [resModels, resBench] = await Promise.all([
          fetch('/api/v1/arena/models'),
          fetch('/api/v1/arena/benchmarks')
        ]);

        if (resModels.ok) {
          const dataModels = await resModels.json();
          arenaModelsData = dataModels.models || [];
          renderArenaModelsTable(arenaModelsData);
          populateArenaRunnerModelSelect(arenaModelsData);

          const benchmarkedCount = arenaModelsData.filter(m => m.status === 'BENCHMARKED').length;
          const badge = document.getElementById('badge-subtab-arena-benchmarks');
          if (badge) {
            badge.innerText = benchmarkedCount;
            badge.style.display = benchmarkedCount > 0 ? 'inline-block' : 'none';
          }
          const sumBadge = document.getElementById('arena-models-summary-badge');
          if (sumBadge) {
            sumBadge.innerText = `${arenaModelsData.length} Modelos Mapeados • ${benchmarkedCount} Homologados`;
          }
        }

        if (resBench.ok) {
          const dataBench = await resBench.json();
          arenaTelemetryData = dataBench.history || [];
          renderArenaTelemetryTable(arenaTelemetryData);
        }
      } catch (err) {
        console.error('Falha ao carregar dados da Arena Local:', err);
      }
    }

    function populateArenaRunnerModelSelect(models) {
      const select = document.getElementById('arena-runner-model-select');
      if (!select) return;
      if (!models || models.length === 0) {
        select.innerHTML = '<option value="">Nenhum modelo disponível</option>';
        return;
      }
      const currentVal = select.value;
      select.innerHTML = models.map(m => {
        const isBenchmarked = m.status === 'BENCHMARKED';
        const prefix = isBenchmarked ? '[Homologado]' : '[Pendente]';
        const tpsStr = m.latest_tps ? ` • ${m.latest_tps.toFixed(0)} tok/s` : '';
        const paramsStr = m.parameters ? ` • ${m.parameters}` : '';
        return `<option value="${m.model_id}">${prefix} ${m.name} (${m.tier}${paramsStr} • ${m.quantization || 'GGUF'}${tpsStr})</option>`;
      }).join('');

      if (targetArenaModelId) {
        selectModelInArenaRunner(targetArenaModelId);
        targetArenaModelId = null;
      } else if (currentVal && models.some(m => m.model_id === currentVal)) {
        select.value = currentVal;
        onArenaModelSelectChange(select.value);
      } else if (models.length > 0) {
        onArenaModelSelectChange(models[0].model_id);
      }
    }

    function filterArenaModels(filter) {
      currentArenaModelsFilter = filter;
      document.querySelectorAll('#arena-filter-pills .profile-pill').forEach(b => b.classList.remove('active'));
      const activeBtn = document.getElementById('btn-arena-filter-' + filter.replace('.', '_'));
      if (activeBtn) activeBtn.classList.add('active');
      renderArenaModelsTable(arenaModelsData);
    }

    function onArenaModelsSearchInput() {
      const input = document.getElementById('arena-models-search');
      currentArenaSearchQuery = input ? input.value.trim().toLowerCase() : '';
      renderArenaModelsTable(arenaModelsData);
    }

    function sortArenaTable(key) {
      if (currentArenaSortKey === key) {
        currentArenaSortAsc = !currentArenaSortAsc;
      } else {
        currentArenaSortKey = key;
        currentArenaSortAsc = true;
      }
      updateArenaSortIndicators();
      renderArenaModelsTable(arenaModelsData);
    }

    function updateArenaSortIndicators() {
      const keys = ['tier', 'name', 'quant', 'tps', 'ttft', 'tpot', 'vram', 'e3', 'status'];
      keys.forEach(k => {
        const el = document.getElementById('sort-ind-' + k);
        if (el) {
          if (k === currentArenaSortKey) {
            el.innerText = currentArenaSortAsc ? '▲' : '▼';
            el.style.color = 'var(--cyan)';
          } else {
            el.innerText = '';
          }
        }
      });
    }

    function renderArenaModelsTable(models) {
      const tbody = document.getElementById('arena-models-tbody');
      if (!tbody) return;

      const filtered = (models || []).filter(m => {
        if (currentArenaModelsFilter === 'benchmarked' && m.status !== 'BENCHMARKED') return false;
        if (currentArenaModelsFilter === 'pending' && m.status === 'BENCHMARKED') return false;
        
        const tierLower = (m.tier || '').toLowerCase();
        if (currentArenaModelsFilter === 'tier0' && !(tierLower === 'tier 0' || (tierLower.includes('tier 0') && !tierLower.includes('0.5')))) return false;
        if (currentArenaModelsFilter === 'tier0_5' && !(tierLower.includes('tier 0.5') || tierLower.includes('tier 05'))) return false;
        if (currentArenaModelsFilter === 'tier1' && !(tierLower.includes('tier 1'))) return false;
        if (currentArenaModelsFilter === 'tier2' && !(tierLower.includes('tier 2'))) return false;

        if (currentArenaSearchQuery) {
          const q = currentArenaSearchQuery;
          const nameMatch = (m.name || '').toLowerCase().includes(q);
          const idMatch = (m.model_id || '').toLowerCase().includes(q);
          const quantMatch = (m.quantization || '').toLowerCase().includes(q);
          if (!nameMatch && !idMatch && !quantMatch) return false;
        }
        return true;
      });

      // Ordenação dinâmica
      filtered.sort((a, b) => {
        let cmp = 0;
        if (currentArenaSortKey === 'tier') {
          cmp = getTierRank(a.tier) - getTierRank(b.tier);
          if (cmp === 0) cmp = (a.name || a.model_id || '').localeCompare(b.name || b.model_id || '');
        } else if (currentArenaSortKey === 'name') {
          cmp = (a.name || a.model_id || '').localeCompare(b.name || b.model_id || '');
        } else if (currentArenaSortKey === 'quant') {
          cmp = (a.quantization || '').localeCompare(b.quantization || '');
        } else if (currentArenaSortKey === 'tps') {
          cmp = (a.latest_tps || 0) - (b.latest_tps || 0);
        } else if (currentArenaSortKey === 'ttft') {
          cmp = (a.latest_ttft_ms || 99999) - (b.latest_ttft_ms || 99999);
        } else if (currentArenaSortKey === 'tpot') {
          const tpA = a.latest_tpot_ms || (a.latest_tps > 0 ? 1000 / a.latest_tps : 99999);
          const tpB = b.latest_tpot_ms || (b.latest_tps > 0 ? 1000 / b.latest_tps : 99999);
          cmp = tpA - tpB;
        } else if (currentArenaSortKey === 'vram') {
          cmp = (a.latest_vram_peak_mb || 0) - (b.latest_vram_peak_mb || 0);
        } else if (currentArenaSortKey === 'e3') {
          cmp = (a.e3_score || 0) - (b.e3_score || 0);
        } else if (currentArenaSortKey === 'status') {
          cmp = (a.status || '').localeCompare(b.status || '');
        }
        return currentArenaSortAsc ? cmp : -cmp;
      });

      if (filtered.length === 0) {
        tbody.innerHTML = '<tr><td class="u-text-center u-text-muted u-s-0acd09" colspan="12">Nenhum modelo corresponde aos filtros aplicados.</td></tr>';
        return;
      }

      tbody.innerHTML = filtered.map(m => {
        const isBenchmarked = m.status === 'BENCHMARKED';
        const statusBadge = isBenchmarked
          ? `<span class="badge u-text-green u-s-52c49d">${uiIcon('check-circle', 'icon-xs')} Homologado</span>`
          : `<span class="badge u-s-038898">${uiIcon('clock', 'icon-xs')} Pendente</span>`;

        const tpsHtml = m.latest_tps
          ? `<div class="u-s-973ba1"><strong class="u-text-green u-s-604fde">${m.latest_tps.toFixed(1)}</strong><div class="u-text-muted u-s-3b4cd3">tok/s</div></div>`
          : '<span class="u-text-muted">--</span>';

        const ttftHtml = m.latest_ttft_ms
          ? `<div class="u-s-973ba1"><span class="mono u-text-cyan u-fw-600 u-s-5b9d54">${m.latest_ttft_ms.toFixed(0)}</span><div class="u-text-muted u-s-3b4cd3">ms</div></div>`
          : '<span class="u-text-muted">--</span>';

        const tpotVal = m.latest_tpot_ms || (m.latest_tps ? (1000 / m.latest_tps) : null);
        const tpotHtml = tpotVal
          ? `<div class="u-s-973ba1"><span class="mono u-text-slate u-fw-600 u-s-5b9d54">${tpotVal.toFixed(0)}</span><div class="u-text-muted u-s-3b4cd3">ms/tok</div></div>`
          : '<span class="u-text-muted">--</span>';

        const vramHtml = m.latest_vram_peak_mb
          ? `<div class="u-s-973ba1"><span class="mono u-fw-600 u-s-6b3520">${m.latest_vram_peak_mb.toFixed(0)}</span><div class="u-text-muted u-s-3b4cd3">MB</div></div>`
          : `<div class="u-s-973ba1"><span class="mono u-text-muted u-s-a2b44b">${m.size_mb ? (m.size_mb + 36).toFixed(0) : '--'}</span><div class="u-text-muted u-s-3b4cd3">MB (est)</div></div>`;

        const e3Html = m.e3_score
          ? `<span class="badge u-fw-700 u-s-825ef1" title="Eficiência Empírica E³: ${m.e3_score.toFixed(1)} (Throughput / [VRAM × Latência])">${m.e3_score > 9000 ? '9999' : m.e3_score.toFixed(1)}</span>`
          : '<span class="u-text-muted u-s-a2b44b" title="Score não calculado ainda. Execute o teste Type 1 para aferir Throughput, TTFT e VRAM.">--</span>';

        const activeFile = m.file_path || m.model_id;
        const rowSlug = (m.model_id || '').toLowerCase().replace(/[^a-z0-9]/g, '-');

        // Capacidades
        const caps = m.capabilities || ['chat'];
        let capsHtml = '<div class="u-d-flex u-gap-1 u-flex-wrap u-justify-center u-items-center">';
        if (m.has_mmproj || caps.includes('vision')) {
          capsHtml += `<span class="badge u-text-cyan u-s-339d3b" title="Suporta Visão Multimodal com projetor mmproj">${uiIcon('eye', 'icon-xs')} VLM</span>`;
        }
        if (caps.includes('code')) {
          capsHtml += `<span class="badge u-text-emerald u-s-6a81bf" title="Especialista em Código & AST">${uiIcon('code', 'icon-xs')} Code</span>`;
        }
        if (caps.includes('reasoning')) {
          capsHtml += `<span class="badge u-s-d8176c" title="Raciocínio Lógico & CoT">${uiIcon('brain', 'icon-xs')} CoT</span>`;
        }
        if (caps.length === 1 && caps[0] === 'chat') {
          capsHtml += `<span class="badge u-text-slate u-s-e4c8ed" title="Conversacional Geral">${uiIcon('message-square', 'icon-xs')} Chat</span>`;
        }
        capsHtml += '</div>';

        // Silício Recomendado
        const isGpu = m.size_mb < 5120;
        const targetBadge = isGpu
          ? `<span class="badge badge-champion u-s-77d53f">${uiIcon('gamepad', 'icon-xs')} dGPU (CUDA)</span>`
          : `<span class="badge badge-value u-s-77d53f">${uiIcon('zap', 'icon-xs')} Host CPU</span>`;

        return `
          <tr id="arena-row-${rowSlug}">
            <td class="text-center u-s-da57c5">
              ${renderTierBadge(m.tier)}
            </td>
            <td>
              <div class="u-fw-600 u-text-white u-s-5b9d54">${m.name}</div>
              <div class="mono u-text-muted u-mt-2p u-s-923ef2">${m.model_id}</div>
            </td>
            <td class="text-center u-s-da57c5">${capsHtml}</td>
            <td class="text-center mono u-s-a768c1">${m.quantization || 'GGUF'}</td>
            <td class="text-center">${tpsHtml}</td>
            <td class="text-center">${ttftHtml}</td>
            <td class="text-center">${tpotHtml}</td>
            <td class="text-center">${vramHtml}</td>
            <td class="text-center">${e3Html}</td>
            <td class="text-center u-s-da57c5">${targetBadge}</td>
            <td class="text-center">${statusBadge}</td>
            <td class="text-center">
              <div class="u-d-flex u-justify-center u-items-center u-s-0880e8">
                <button class="btn btn-emerald u-s-177395" data-lm-action="test-arena" data-model-id="${escapeHtml(m.model_id)}" title="Selecionar e Testar na Silicon Arena">
                  ${uiIcon('zap', 'icon-sm')} Testar
                </button>
                ${isBenchmarked ? `
                  <button class="btn btn-green u-s-177395" data-lm-action="quick-apply" data-model-id="${escapeHtml(activeFile)}" title="Definir no Hermes Agent">
                    ${uiIcon('zap', 'icon-sm')} Usar
                  </button>
                ` : ''}
              </div>
            </td>
          </tr>
        `;
      }).join('');
    }

    function renderArenaTelemetryTable(history) {
      const tbody = document.getElementById('arena-telemetry-tbody');
      const badge = document.getElementById('arena-telemetry-summary-badge');
      if (badge && history) {
        badge.innerText = `${history.length} Provas Registradas`;
      }
      if (!tbody) return;
      if (!history || history.length === 0) {
        tbody.innerHTML = '<tr><td class="u-text-center u-text-muted u-s-ede515" colspan="11">Nenhum ensaio registrado no SQLite Vault.</td></tr>';
        return;
      }

      tbody.innerHTML = history.slice(0, 30).map(h => {
        let statusBadge = '<span class="badge badge-champion u-s-3b4cd3">NOMINAL</span>';
        const st = (h.status || '').toUpperCase();
        if (st.includes('NOMINAL') || st.includes('SUCCESS') || st.includes('VERIFIED')) {
          statusBadge = '<span class="badge u-text-green u-s-116cda">NOMINAL</span>';
        } else if (st.includes('WARN') || st.includes('THROTTLE')) {
          statusBadge = '<span class="badge u-s-bf352d">THROTTLED</span>';
        } else if (st.includes('FAIL') || st.includes('ERR')) {
          statusBadge = '<span class="badge u-s-9640a5">FALHA</span>';
        }

        const bt = (h.benchmark_type || '').toLowerCase();
        let typeBadge = '';
        if (bt.includes('hardeval') || bt.includes('hardware') || bt.includes('profile')) {
          typeBadge = `<span class="badge u-text-emerald u-s-21e397">${uiIcon('zap', 'icon-xs')} Velocidade &amp; VRAM</span>`;
        } else if (bt.includes('cognitive') || bt.includes('eval') || bt.includes('cot')) {
          typeBadge = `<span class="badge u-s-006ab2">${uiIcon('brain', 'icon-xs')} Avaliação Cognitiva</span>`;
        } else if (bt.includes('vision') || bt.includes('multimodal') || bt.includes('vlm')) {
          typeBadge = `<span class="badge u-text-cyan u-s-1c59c5">${uiIcon('eye', 'icon-xs')} Visão Multimodal</span>`;
        } else if (bt.includes('speculative') || bt.includes('draft')) {
          typeBadge = `<span class="badge u-text-amber-light u-s-11f801">${uiIcon('rocket', 'icon-xs')} Especulativa</span>`;
        } else if (bt.includes('context') || bt.includes('pressure') || bt.includes('needle')) {
          typeBadge = `<span class="badge u-s-e34a85">${uiIcon('archive', 'icon-xs')} Pressão Contexto</span>`;
        } else {
          typeBadge = `<span class="badge u-s-d24a57">${uiIcon('microscope', 'icon-xs')} ${h.benchmark_type || 'Geral'}</span>`;
        }

        const tpotVal = h.tpot_ms > 0 ? h.tpot_ms : (h.tps > 0 ? (1000 / h.tps) : 0);

        return `
          <tr id="telemetry-row-${h.id}">
            <td class="text-center mono u-text-muted u-s-dbc8d1">#${h.id}</td>
            <td>
              <div class="u-fw-600 u-text-white u-s-22b62c">${h.model_id}</div>
            </td>
            <td>${typeBadge}</td>
            <td class="text-center mono u-text-cyan u-s-dbc8d1">${h.engine}</td>
            <td class="text-center mono u-text-green u-fw-600">${h.tps > 0 ? h.tps.toFixed(1) + ' <span class="u-text-muted u-s-3b4cd3">tok/s</span>' : '--'}</td>
            <td class="text-center mono">${h.ttft_ms > 0 ? h.ttft_ms.toFixed(0) + ' <span class="u-text-muted u-s-3b4cd3">ms</span>' : '--'}</td>
            <td class="text-center mono u-text-slate">${tpotVal > 0 ? tpotVal.toFixed(0) + ' <span class="u-text-muted u-s-3b4cd3">ms</span>' : '--'}</td>
            <td class="text-center mono u-s-e6ce75">${h.vram_peak_mb > 0 ? h.vram_peak_mb.toFixed(0) + ' <span class="u-text-muted u-s-3b4cd3">MB</span>' : '--'}</td>
            <td class="text-center mono u-fw-600 u-s-358e52">${h.e3_score > 0 ? (h.e3_score > 9000 ? '9999' : h.e3_score.toFixed(1)) : '--'}</td>
            <td class="text-center">${statusBadge}</td>
            <td class="mono u-text-muted u-s-cb8a8e">${h.created_at || '--'}</td>
          </tr>
        `;
      }).join('');
    }

    async function executeSelectedArenaBenchmark() {
      const modelId = document.getElementById('arena-runner-model-select')?.value;
      if (!modelId) {
        showToast('Selecione um modelo para executar a prova.', 'warning');
        return;
      }

      const benchType = parseInt(document.getElementById('arena-runner-type-select')?.value || '1', 10);
      const engine = document.getElementById('arena-runner-engine-select')?.value || null;

      await runSpecificArenaBenchmark(modelId, benchType, engine);
    }

    async function runSpecificArenaBenchmark(modelId, benchType = 1, engine = null) {
      const btn = document.getElementById('btn-run-arena-benchmark');
      const feedback = document.getElementById('arena-live-feedback');
      const titleEl = document.getElementById('arena-live-title');
      const verdictEl = document.getElementById('arena-live-verdict-badge');
      const gridEl = document.getElementById('arena-live-metrics-grid');

      if (btn) {
        btn.disabled = true;
        btn.innerHTML = '<span class="spin-icon u-d-inline-block u-s-a36b17">' + uiIcon('refresh', 'icon-xs') + '</span> Executando Prova...';
      }

      if (feedback) {
        feedback.style.display = 'block';
        if (titleEl) titleEl.innerHTML = `<span>${uiIcon('zap', 'icon-sm')}</span> Executando Prova no Silício para <strong>${modelId}</strong>...`;
        if (verdictEl) verdictEl.innerHTML = '<span class="badge u-text-cyan u-s-3be721">NVML Watchdog Ativo</span>';
        if (gridEl) gridEl.innerHTML = '<div class="u-text-muted u-s-5874b4"><span class="spin-icon u-d-inline-block u-s-a36b17">' + uiIcon('settings', 'icon-xs') + '</span> Preparando tensores via memmap2 e medindo telemetria física bare-metal...</div>';
      }

      // Ativa Stepper Fase 1
      setArenaStep(1);
      setTimeout(() => setArenaStep(2), 350);
      setTimeout(() => setArenaStep(3), 750);

      try {
        const payload = {
          model_id: modelId,
          benchmark_type: benchType,
          engine: engine
        };

        const res = await fetch('/api/v1/arena/benchmark/run', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(payload)
        });

        const data = await res.json();

        if (res.ok && data.status === 'success') {
          setArenaStep(4);
          showToast(`Prova ${data.benchmark_type} concluída e persistida no Heuristic Vault com sucesso!`, 'success');
          if (titleEl) titleEl.innerHTML = `<span>${uiIcon('check-circle', 'icon-sm')}</span> Resultado da Prova: <strong>${data.model_id}</strong> (${data.benchmark_type})`;
          if (verdictEl) verdictEl.innerHTML = `<span class="badge badge-champion">${data.metrics?.verdict || 'NOMINAL'}</span>`;

          if (gridEl && data.metrics) {
            let cardsHtml = '';
            // Type 1: HardwareProfile
            if (data.metrics.tps !== undefined) {
              cardsHtml += `
                <div class="hw-spec-card">
                  <div class="hw-spec-label">Throughput Real</div>
                  <div class="hw-spec-val u-text-green">${data.metrics.tps.toFixed(1)} <span class="u-s-cb8a8e">tok/s</span></div>
                </div>
              `;
            }
            if (data.metrics.ttft_ms !== undefined) {
              cardsHtml += `
                <div class="hw-spec-card">
                  <div class="hw-spec-label">Tempo Resposta (TTFT)</div>
                  <div class="hw-spec-val u-text-cyan">${data.metrics.ttft_ms.toFixed(0)} <span class="u-s-cb8a8e">ms</span></div>
                </div>
              `;
            }
            if (data.metrics.tpot_ms !== undefined || data.metrics.tps !== undefined) {
              const tp = data.metrics.tpot_ms || (data.metrics.tps > 0 ? (1000 / data.metrics.tps) : 0);
              cardsHtml += `
                <div class="hw-spec-card">
                  <div class="hw-spec-label">Latência por Token (TPOT)</div>
                  <div class="hw-spec-val u-text-slate">${tp.toFixed(0)} <span class="u-s-cb8a8e">ms/tok</span></div>
                </div>
              `;
            }
            if (data.metrics.peak_vram_mb !== undefined) {
              cardsHtml += `
                <div class="hw-spec-card">
                  <div class="hw-spec-label">VRAM Pico NVML</div>
                  <div class="hw-spec-val u-s-e6ce75">${data.metrics.peak_vram_mb.toFixed(0)} <span class="u-s-cb8a8e">MB</span></div>
                </div>
              `;
            }
            if (data.metrics.ram_mb !== undefined) {
              cardsHtml += `
                <div class="hw-spec-card">
                  <div class="hw-spec-label">RAM Host</div>
                  <div class="hw-spec-val">${data.metrics.ram_mb.toFixed(0)} <span class="u-s-cb8a8e">MB</span></div>
                </div>
              `;
            }
            if (data.metrics.e3_score !== undefined) {
              cardsHtml += `
                <div class="hw-spec-card">
                  <div class="hw-spec-label">Eficiência E³</div>
                  <div class="hw-spec-val u-s-189e9a">${data.metrics.e3_score > 9000 ? '9999' : data.metrics.e3_score.toFixed(1)}</div>
                </div>
              `;
            }

            // Type 2: CognitiveEval
            if (data.metrics.accuracy_pct !== undefined) {
              cardsHtml += `
                <div class="hw-spec-card">
                  <div class="hw-spec-label">Acurácia Sintática</div>
                  <div class="hw-spec-val u-text-green">${data.metrics.accuracy_pct.toFixed(1)}%</div>
                </div>
              `;
            }
            if (data.metrics.avg_tps !== undefined) {
              cardsHtml += `
                <div class="hw-spec-card">
                  <div class="hw-spec-label">Throughput Médio</div>
                  <div class="hw-spec-val u-text-green">${data.metrics.avg_tps.toFixed(1)} <span class="u-s-cb8a8e">tok/s</span></div>
                </div>
              `;
            }

            // Type 3: MultimodalVision
            if (data.metrics.multimodal_ttft_ms !== undefined) {
              cardsHtml += `
                <div class="hw-spec-card">
                  <div class="hw-spec-label">Latência Visão VLM</div>
                  <div class="hw-spec-val u-text-cyan">${data.metrics.multimodal_ttft_ms.toFixed(0)} <span class="u-s-cb8a8e">ms</span></div>
                </div>
              `;
            }
            if (data.metrics.projection_latency_ms !== undefined) {
              cardsHtml += `
                <div class="hw-spec-card">
                  <div class="hw-spec-label">Projeção mmproj</div>
                  <div class="hw-spec-val u-s-189e9a">${data.metrics.projection_latency_ms.toFixed(0)} <span class="u-s-cb8a8e">ms</span></div>
                </div>
              `;
            }

            // Type 4: SpeculativeDraft
            if (data.metrics.speedup_ratio !== undefined) {
              cardsHtml += `
                <div class="hw-spec-card">
                  <div class="hw-spec-label">Ganho de Velocidade</div>
                  <div class="hw-spec-val u-text-green">${data.metrics.speedup_ratio.toFixed(2)}x</div>
                </div>
              `;
            }
            if (data.metrics.acceptance_rate_alpha !== undefined) {
              cardsHtml += `
                <div class="hw-spec-card">
                  <div class="hw-spec-label">Taxa Alpha (Aceite)</div>
                  <div class="hw-spec-val u-text-cyan">${(data.metrics.acceptance_rate_alpha * 100).toFixed(1)}%</div>
                </div>
              `;
            }

            // Type 5: ContextPressure
            if (data.metrics.max_effective_context !== undefined) {
              cardsHtml += `
                <div class="hw-spec-card">
                  <div class="hw-spec-label">Janela Máxima Efetiva</div>
                  <div class="hw-spec-val u-text-cyan">${Number(data.metrics.max_effective_context).toLocaleString()} <span class="u-s-cb8a8e">tokens</span></div>
                </div>
              `;
            }
            if (data.metrics.degradation_detected !== undefined) {
              cardsHtml += `
                <div class="hw-spec-card">
                  <div class="hw-spec-label">Degradação</div>
                  <div class="hw-spec-val" style="color: ${data.metrics.degradation_detected ? '#f43f5e' : 'var(--emerald)'};">${data.metrics.degradation_detected ? 'Detectada ' + uiIcon('alert-triangle', 'icon-xs') : 'Zero Queda ' + uiIcon('check-circle', 'icon-xs')}</div>
                </div>
              `;
            }

            // Ação Direta no Feedback: Usar no Hermes
            cardsHtml += `
              <div class="u-mt-10p u-d-flex u-gap-2 u-s-741f8b">
                <button class="btn btn-green u-fw-600 u-s-4aead5" data-lm-action="quick-apply" data-model-id="${escapeHtml(data.model_id)}">
                  ${uiIcon('zap', 'icon-sm')} Usar este Modelo no Hermes Agent
                </button>
              </div>
            `;

            gridEl.innerHTML = cardsHtml;
          }

          // ATUALIZA AMBAS AS TABELAS EM TEMPO REAL
          await Promise.all([fetchLocalArenaData(), fetchLocalModels()]);

          // Highlight na linha testada
          const slug = (modelId || '').toLowerCase().replace(/[^a-z0-9]/g, '-');
          setTimeout(() => {
            const rowArena = document.getElementById('arena-row-' + slug);
            if (rowArena) {
              rowArena.classList.add('highlight-row');
              setTimeout(() => rowArena.classList.remove('highlight-row'), 2800);
            }
            const rowLocal = document.getElementById('local-row-' + slug);
            if (rowLocal) {
              rowLocal.classList.add('highlight-row');
              setTimeout(() => rowLocal.classList.remove('highlight-row'), 2800);
            }
          }, 150);

        } else {
          showToast(data.message || 'Falha ao executar prova no silício.', 'error');
          if (titleEl) titleEl.innerText = 'Falha na Prova de Silício';
          if (verdictEl) verdictEl.innerHTML = '<span class="badge u-s-a6160e">ERRO</span>';
          if (gridEl) gridEl.innerHTML = `<div class="u-s-39e3d0">${data.message || 'Erro desconhecido'}</div>`;
        }
      } catch (err) {
        console.error('Erro ao executar benchmark:', err);
        showToast('Erro de comunicação ao executar benchmark.', 'error');
      } finally {
        if (btn) {
          btn.disabled = false;
          btn.innerHTML = `${uiIcon('zap', 'icon-sm')} Iniciar Teste no Silício`;
        }
      }
    }

    async function syncLocalArenaHermes() {
      const btn = event?.currentTarget;
      if (btn) {
        btn.disabled = true;
        btn.innerHTML = '<span class="spin-icon u-d-inline-block u-s-043e24">' + uiIcon('refresh', 'icon-xs') + '</span> Sincronizando...';
      }
      try {
        const res = await fetch('/api/v1/arena/sync', { method: 'POST' });
        if (res.ok) {
          const data = await res.json();
          const count = data.synced_vault_models || 0;
          showToast(`Sincronizado com sucesso! ${count} modelos no Heuristic Vault e links do Hermes ativos.`, 'success');
          await fetchLocalArenaData();
        } else {
          showToast('Falha ao sincronizar links com o Hermes.', 'error');
        }
      } catch (err) {
        console.error('Falha na sincronização:', err);
        showToast('Erro de conexão ao sincronizar com o Hermes.', 'error');
      } finally {
        if (btn) {
          btn.disabled = false;
          btn.innerHTML = `${uiIcon('link', 'icon-sm')} Sincronizar com Hermes Agent`;
        }
      }
    }


    // ==========================================
    // 3.3 TWO-STAGE SEMANTIC SWITCHBOARD
    // ==========================================
    let switchboardSkillsData = [];
    let switchboardHealthData = null;
    let currentSbSkillCategory = 'all';

    const SKILL_METADATA_MAP = {
      'souls-code-surgeon': {
        icon: 'code',
        category: 'coding',
        categoryLabel: 'Código & AST',
        badgeBg: 'rgba(168, 85, 247, 0.15)',
        badgeColor: '#c084fc',
        samplePrompt: 'extrair outline e substituir symbol na ast de rust'
      },
      'souls-blast-radius': {
        icon: 'zap',
        category: 'coding',
        categoryLabel: 'Código & Impacto',
        badgeBg: 'rgba(168, 85, 247, 0.15)',
        badgeColor: '#c084fc',
        samplePrompt: 'medir frecency gitoxide e blast radius de arquivos modificados'
      },
      'souls-memory-triad': {
        icon: 'brain',
        category: 'memory',
        categoryLabel: 'Memória L2',
        badgeBg: 'rgba(6, 182, 212, 0.15)',
        badgeColor: 'var(--cyan)',
        samplePrompt: 'busca hibrida rrf no lancedb e sqlite strict wal'
      },
      'souls-ontology-graph': {
        icon: 'network',
        category: 'memory',
        categoryLabel: 'Grafo Ontológico',
        badgeBg: 'rgba(6, 182, 212, 0.15)',
        badgeColor: 'var(--cyan)',
        samplePrompt: 'criar entidades e relacoes tipadas no grafo ladybugdb'
      },
      'obsidian-vault-curator': {
        icon: 'book',
        category: 'memory',
        categoryLabel: 'Obsidian Wiki',
        badgeBg: 'rgba(6, 182, 212, 0.15)',
        badgeColor: 'var(--cyan)',
        samplePrompt: 'curadoria de notas no cofre obsidian raw para wiki'
      },
      'souls-hardware-watchdog': {
        icon: 'thermometer',
        category: 'hardware',
        categoryLabel: 'Hardware NVML',
        badgeBg: 'rgba(244, 63, 94, 0.15)',
        badgeColor: '#fb7185',
        samplePrompt: 'telemetria nvml vram temperatura gpu local'
      },
      'souls-context-lean': {
        icon: 'archive',
        category: 'hardware',
        categoryLabel: 'Context Lean CCR',
        badgeBg: 'rgba(56, 189, 248, 0.15)',
        badgeColor: '#38bdf8',
        samplePrompt: 'comprimir tokens e deduplicar contexto em ram'
      },
      'souls-subagent-dispatch': {
        icon: 'bot',
        category: 'hardware',
        categoryLabel: 'Despacho Subagentes',
        badgeBg: 'rgba(56, 189, 248, 0.15)',
        badgeColor: '#38bdf8',
        samplePrompt: 'despachar subagente via paretobandit e handoff'
      },
      'souls-intent-probing': {
        icon: 'target',
        category: 'hardware',
        categoryLabel: 'Intenção Socrática',
        badgeBg: 'rgba(56, 189, 248, 0.15)',
        badgeColor: '#38bdf8',
        samplePrompt: 'classificar intencao e medir entropia shannon tier 0'
      },
      'souls-safe-sandbox': {
        icon: 'shield',
        category: 'security',
        categoryLabel: 'Sandbox NT',
        badgeBg: 'rgba(16, 185, 129, 0.15)',
        badgeColor: '#34d399',
        samplePrompt: 'executar comando shell em jobobject restrito seguro'
      },
      'obsidian-privacy-shield': {
        icon: 'lock',
        category: 'security',
        categoryLabel: 'Privacidade PII',
        badgeBg: 'rgba(16, 185, 129, 0.15)',
        badgeColor: '#34d399',
        samplePrompt: 'higienizar dados confidenciais pii de saude e financas'
      },
      'souls-web-intelligence': {
        icon: 'globe',
        category: 'security',
        categoryLabel: 'Web Intelligence',
        badgeBg: 'rgba(16, 185, 129, 0.15)',
        badgeColor: '#34d399',
        samplePrompt: 'pesquisar documentacao na web e converter markdown'
      },
      'souls-socratic-thinking': {
        icon: 'brain',
        category: 'reasoning',
        categoryLabel: 'Grafo DAG Socrático',
        badgeBg: 'rgba(245, 158, 11, 0.15)',
        badgeColor: '#fbbf24',
        samplePrompt: 'deliberar hipoteses em grafo dag socratico'
      },
      'souls-cloud-arena-advisor': {
        icon: 'crown',
        category: 'reasoning',
        categoryLabel: 'Fronteira Pareto',
        badgeBg: 'rgba(245, 158, 11, 0.15)',
        badgeColor: '#fbbf24',
        samplePrompt: 'consultar precos e campeoes cloud arena pareto'
      },
      'agent-self-learning-loop': {
        icon: 'refresh',
        category: 'reasoning',
        categoryLabel: 'Auto-Aprendizado',
        badgeBg: 'rgba(245, 158, 11, 0.15)',
        badgeColor: '#fbbf24',
        samplePrompt: 'ciclo learn de auto aprendizado e correcao permanente'
      }
    };

    function getSkillMeta(name) {
      return SKILL_METADATA_MAP[name] || {
        icon: 'zap',
        category: 'reasoning',
        categoryLabel: 'Skill Geral',
        badgeBg: 'rgba(148, 163, 184, 0.15)',
        badgeColor: '#A1A1AA',
        samplePrompt: `executar acoes da skill ${name}`
      };
    }

    function getNamespaceBadge(ns) {
      const map = {
        'code': { label: 'code', bg: 'rgba(168, 85, 247, 0.15)', color: '#c084fc', border: 'rgba(168, 85, 247, 0.3)' },
        'memory': { label: 'memory', bg: 'rgba(6, 182, 212, 0.15)', color: 'var(--cyan)', border: 'rgba(6, 182, 212, 0.3)' },
        'think': { label: 'think', bg: 'rgba(245, 158, 11, 0.15)', color: '#fbbf24', border: 'rgba(245, 158, 11, 0.3)' },
        'ops': { label: 'ops', bg: 'rgba(16, 185, 129, 0.15)', color: '#34d399', border: 'rgba(16, 185, 129, 0.3)' },
        'sys': { label: 'sys', bg: 'rgba(244, 63, 94, 0.15)', color: '#fb7185', border: 'rgba(244, 63, 94, 0.3)' },
        'context': { label: 'context', bg: 'rgba(56, 189, 248, 0.15)', color: '#38bdf8', border: 'rgba(56, 189, 248, 0.3)' },
        'core': { label: 'core', bg: 'rgba(148, 163, 184, 0.15)', color: '#A1A1AA', border: 'rgba(148, 163, 184, 0.3)' }
      };
      const item = map[ns] || { label: ns, bg: 'rgba(255,255,255,0.08)', color: '#fff', border: 'rgba(255,255,255,0.15)' };
      return `<span class="badge u-s-77d53f" style="background:${item.bg}; color:${item.color}; border:1px solid ${item.border};">${item.label}</span>`;
    }

    async function fetchSwitchboardSkills() {
      const btn = document.getElementById('btn-refresh-skills');
      if (btn) {
        btn.disabled = true;
        btn.innerHTML = '<span class="spin-icon u-d-inline-block u-s-043e24">' + uiIcon('refresh', 'icon-xs') + '</span> Recarregando...';
      }
      try {
        const [resSkills, resHealth] = await Promise.all([
          fetch('/api/v1/switchboard/skills'),
          fetch('/api/v1/switchboard/health')
        ]);

        if (resHealth.ok) {
          switchboardHealthData = await resHealth.json();
          const totalToolsFallback = (cachedToolsData && cachedToolsData.length) || 109;
          const sbTotalTools = switchboardHealthData.total_tools || totalToolsFallback;
          const sbTotalSkills = switchboardHealthData.total_skills || 19;
          const tabBadge = document.getElementById('badge-switchboard-tools-count');
          if (tabBadge) tabBadge.textContent = sbTotalTools;
          const skillsSbBadge = document.getElementById('badge-skills-switchboard-count');
          if (skillsSbBadge) skillsSbBadge.textContent = `${sbTotalTools} Tools`;
          const catBadge = document.getElementById('sb-catalog-stats-badge');
          if (catBadge) catBadge.innerHTML = `${sbTotalSkills} Habilidades Prontas &bull; ${sbTotalTools} Ferramentas Ativas`;
        }

        if (resSkills.ok) {
          const data = await resSkills.json();
          switchboardSkillsData = data.skills || [];
          filterSwitchboardSkills();
          const skillCount = switchboardSkillsData.length || switchboardHealthData?.total_skills || 0;
          const toolCount = switchboardHealthData?.total_tools || cachedToolsData.length || 0;
          showToast(`Catálogo sincronizado com sucesso: ${skillCount} habilidades e ${toolCount} ferramentas ativas!`, 'success');
        }
      } catch (err) {
        console.error('Erro ao buscar skills do switchboard:', err);
      } finally {
        if (btn) {
          btn.disabled = false;
          btn.innerHTML = `${uiIcon('refresh', 'icon-sm')} Recarregar Skills`;
        }
      }
    }

    function setSwitchboardSkillCategory(cat) {
      currentSbSkillCategory = cat;
      document.querySelectorAll('#sb-skill-category-filters .profile-pill').forEach(btn => btn.classList.remove('active'));
      const activeBtn = document.getElementById(`btn-sb-cat-${cat}`);
      if (activeBtn) activeBtn.classList.add('active');
      filterSwitchboardSkills();
    }

    function filterSwitchboardSkills() {
      const searchInput = document.getElementById('sb-skill-search-input');
      const term = searchInput ? searchInput.value.trim().toLowerCase() : '';

      const filtered = (switchboardSkillsData || []).filter(s => {
        const meta = getSkillMeta(s.name);
        if (currentSbSkillCategory !== 'all' && meta.category !== currentSbSkillCategory) {
          return false;
        }
        if (term) {
          const matchName = s.name.toLowerCase().includes(term);
          const matchDesc = s.description.toLowerCase().includes(term);
          const matchKeywords = (s.keywords || []).some(k => k.toLowerCase().includes(term));
          const matchTools = (s.primary_tools || []).some(t => t.toLowerCase().includes(term));
          if (!matchName && !matchDesc && !matchKeywords && !matchTools) {
            return false;
          }
        }
        return true;
      });

      renderSwitchboardSkillsGrid(filtered);
    }

    function renderSwitchboardSkillsGrid(skills) {
      const grid = document.getElementById('sb-skills-grid');
      if (!grid) return;
      if (!skills || skills.length === 0) {
        grid.innerHTML = `
          <div class="u-text-center u-text-muted u-s-779ea9">
            <div class="u-mb-6p u-s-c2d8f9">${uiIcon('search', 'icon-md')}</div>
            <div class="u-text-slate u-fw-600 u-s-604fde">Nenhuma skill encontrada para o filtro atual.</div>
            <div class="u-mt-10p">
              <button class="btn btn-cyan u-s-918d92" onclick="setSwitchboardSkillCategory('all'); const inp = document.getElementById('sb-skill-search-input'); if(inp) inp.value=''; filterSwitchboardSkills();">
                Limpar Filtros e Ver Todas
              </button>
            </div>
          </div>
        `;
        return;
      }

      grid.innerHTML = skills.map(s => {
        const meta = getSkillMeta(s.name);
        return `
          <div class="skill-card-item u-d-flex u-flex-col u-justify-between u-s-1cbf0c" id="skill-card-${escapeHtml(s.name)}">
            <div>
              <div class="u-d-flex u-justify-between u-items-start u-mb-2 u-gap-2">
                <div class="u-d-flex u-items-center u-s-9dfc9a">
                  <span class="u-d-inline-flex u-items-center u-s-ff0d51">${uiIcon(meta.icon, 'icon-md')}</span>
                  <strong class="u-text-white u-mono u-s-604fde">${escapeHtml(s.name)}</strong>
                </div>
                <span class="badge u-nowrap u-s-44086b" style="background: ${meta.badgeBg}; color: ${meta.badgeColor};">
                  ${escapeHtml(meta.categoryLabel)}
                </span>
              </div>
              <p class="u-text-slate u-mb-3 u-s-9414ca">${escapeHtml(s.description)}</p>
            </div>
            <div>
              <div class="u-mb-2">
                <span class="u-text-muted u-fw-600 u-d-block u-mb-1 u-uppercase u-s-923ef2">Ferramentas Primárias:</span>
                <div class="u-d-flex u-gap-1 u-flex-wrap">
                  ${(s.primary_tools || []).map(t => `<span class="badge badge-lowcost u-s-c5144d">${escapeHtml(t)}</span>`).join('')}
                </div>
              </div>
              <div class="u-mb-10p">
                <span class="u-text-muted u-fw-600 u-d-block u-mb-1 u-uppercase u-s-923ef2">Palavras-Chave:</span>
                <div class="u-d-flex u-gap-1 u-flex-wrap">
                  ${(s.keywords || []).slice(0, 5).map(k => `<span class="u-text-muted u-s-ba0b33">#${escapeHtml(k)}</span>`).join('')}
                </div>
              </div>
              <button class="sb-skill-test-btn" data-sb-preset="${escapeHtml(meta.samplePrompt)}">
                ${uiIcon('zap', 'icon-sm')} Testar no Switchboard
              </button>
            </div>
          </div>
        `;
      }).join('');
    }

    function setSwitchboardPreset(query) {
      const input = document.getElementById('switchboard-query-input');
      if (input) {
        input.value = query;
        input.scrollIntoView({ behavior: 'smooth', block: 'center' });
        input.focus();
        executeSwitchboardEvaluation();
      }
    }

    function highlightSkillInCatalog() {
      const name = document.getElementById('sb-skill-name')?.textContent;
      if (!name) return;
      setSwitchboardSkillCategory('all');
      const searchInput = document.getElementById('sb-skill-search-input');
      if (searchInput) searchInput.value = '';
      filterSwitchboardSkills();

      setTimeout(() => {
        const card = document.getElementById(`skill-card-${name}`);
        if (card) {
          card.scrollIntoView({ behavior: 'smooth', block: 'center' });
          card.style.borderColor = 'var(--cyan)';
          card.style.boxShadow = '0 0 16px rgba(6, 182, 212, 0.4)';
          setTimeout(() => {
            card.style.borderColor = 'rgba(255,255,255,0.08)';
            card.style.boxShadow = 'none';
          }, 2500);
        }
      }, 100);
    }

    function findSkillForTool(toolName) {
      if (!switchboardSkillsData || switchboardSkillsData.length === 0) return null;
      return switchboardSkillsData.find(s => (s.primary_tools || []).includes(toolName));
    }

    function scrollToSkillInCatalog(skillName) {
      if (!skillName) return;
      setSwitchboardSkillCategory('all');
      const searchInput = document.getElementById('sb-skill-search-input');
      if (searchInput) searchInput.value = '';
      filterSwitchboardSkills();

      setTimeout(() => {
        const card = document.getElementById(`skill-card-${skillName}`);
        if (card) {
          card.scrollIntoView({ behavior: 'smooth', block: 'center' });
          card.style.borderColor = 'var(--purple)';
          card.style.boxShadow = '0 0 20px rgba(168, 85, 247, 0.45)';
          setTimeout(() => {
            card.style.borderColor = 'rgba(255,255,255,0.08)';
            card.style.boxShadow = 'none';
          }, 2500);
        }
      }, 100);
    }

    async function executeSwitchboardEvaluation() {
      const input = document.getElementById('switchboard-query-input');
      const nsSelect = document.getElementById('switchboard-ns-select');
      const topkSelect = document.getElementById('switchboard-topk-select');
      const btn = document.getElementById('btn-run-switchboard');
      const container = document.getElementById('switchboard-result-container');

      if (!input || !input.value.trim()) {
        showToast('Digite uma intenção ou prompt para avaliar o Switchboard.', 'info');
        return;
      }

      const query = input.value.trim();
      const namespace = nsSelect ? nsSelect.value : null;
      const top_k = topkSelect ? parseInt(topkSelect.value) : 5;

      try {
        if (btn) {
          btn.disabled = true;
          btn.innerHTML = '<span class="spin-icon u-d-inline-block u-s-043e24">' + uiIcon('refresh', 'icon-xs') + '</span> Roteando...';
        }

        const res = await fetch('/api/v1/switchboard/evaluate', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            query: query,
            namespace: namespace || null,
            top_k: top_k
          })
        });

        const data = await res.json();
        if (res.ok && data.status === 'success') {
          const d = data.decision;
          if (container) container.style.display = 'block';

          // Preenche métricas
          const stageBadge = document.getElementById('sb-stage-badge');
          if (stageBadge) {
            if (d.stage.includes('fast_path')) {
              stageBadge.innerHTML = `${uiIcon('zap', 'icon-xs')} Fast-Path RAM Cosine (&lt; 2ms)`;
              stageBadge.style.background = 'rgba(16, 185, 129, 0.2)';
              stageBadge.style.color = 'var(--emerald)';
            } else {
              stageBadge.innerHTML = `${uiIcon('brain', 'icon-xs')} Stage 2 Entropy Gated`;
              stageBadge.style.background = 'rgba(168, 85, 247, 0.25)';
              stageBadge.style.color = 'var(--purple)';
            }
          }

          const latencyElem = document.getElementById('sb-latency');
          if (latencyElem) latencyElem.textContent = `${d.latency_ms.toFixed(1)} ms`;

          const confElem = document.getElementById('sb-confidence');
          if (confElem) confElem.textContent = `${(d.confidence * 100).toFixed(1)}%`;

          const entElem = document.getElementById('sb-entropy');
          if (entElem) entElem.textContent = d.entropy.toFixed(2);

          const summaryElem = document.getElementById('sb-summary-text');
          if (summaryElem) summaryElem.textContent = `${d.matched_count} ferramentas projetadas para o contexto`;

          // Economia estimada de tokens
          const totalTools = (switchboardHealthData && switchboardHealthData.total_tools) || (cachedToolsData && cachedToolsData.length) || 109;
          const count = d.matched_count || (d.tools ? d.tools.length : 5);
          const savedCount = Math.max(0, totalTools - count);
          const tokensSaved = savedCount * 110;
          const pctSaved = Math.round((savedCount / totalTools) * 100);
          const tokensSavedElem = document.getElementById('sb-tokens-saved');
          if (tokensSavedElem) {
            tokensSavedElem.textContent = `~${tokensSaved.toLocaleString()} tokens (${pctSaved}%)`;
          }

          // Skill recomendada
          const skillCard = document.getElementById('sb-skill-card');
          if (d.recommended_skill) {
            if (skillCard) skillCard.style.display = 'block';
            const meta = getSkillMeta(d.recommended_skill.name);
            const iconElem = document.getElementById('sb-skill-icon');
            if (iconElem) iconElem.innerHTML = uiIcon(meta.icon, 'icon-md');
            const skName = document.getElementById('sb-skill-name');
            if (skName) skName.textContent = d.recommended_skill.name;
            const skScore = document.getElementById('sb-skill-score-badge');
            if (skScore) skScore.textContent = `Afinidade: ${(d.recommended_skill.score * 100).toFixed(0)}%`;
            const skDesc = document.getElementById('sb-skill-desc');
            if (skDesc) skDesc.textContent = d.recommended_skill.description;
            const skTools = document.getElementById('sb-skill-primary-tools');
            if (skTools) {
              skTools.innerHTML = (d.recommended_skill.primary_tools || []).map(t => `<span class="badge badge-lowcost u-s-77d53f">${t}</span>`).join('');
            }
          } else {
            if (skillCard) skillCard.style.display = 'none';
          }

          // Ferramentas projetadas
          const tbody = document.getElementById('sb-projected-tools-tbody');
          if (tbody) {
            if (!d.tools || d.tools.length === 0) {
              tbody.innerHTML = '<tr><td class="u-text-center u-text-muted u-s-0af041" colspan="4">Nenhuma ferramenta projetada para o filtro selecionado.</td></tr>';
            } else {
              tbody.innerHTML = d.tools.map(t => {
                const pct = Math.round(t.score * 100);
                const barColor = pct >= 80 ? 'var(--emerald)' : pct >= 50 ? 'var(--cyan)' : 'var(--amber)';
                
                const parentSkill = findSkillForTool(t.name);
                const skillBadge = parentSkill ? `
                  <div class="u-mt-1">
                    <span class="badge u-pointer u-d-inline-flex u-items-center u-gap-1 u-s-5e7224" data-lm-action="scroll-skill" data-skill-name="${escapeHtml(parentSkill.name)}" title="Clique para localizar esta Skill no Catálogo">
                      ${uiIcon('target', 'icon-xs')} ${parentSkill.name}
                    </span>
                  </div>
                ` : '';

                let schemaParamsHtml = '';
                if (t.schema && t.schema.properties && Object.keys(t.schema.properties).length > 0) {
                  const props = Object.keys(t.schema.properties);
                  const req = Array.isArray(t.schema.required) ? t.schema.required : (typeof t.schema.required === 'string' ? t.schema.required.split(' ') : []);
                  const propList = props.map(p => {
                    const isReq = req.includes(p);
                    const propType = (t.schema.properties[p] && t.schema.properties[p].type) || 'string';
                    return `<span class="u-d-inline-flex u-items-center u-mono u-s-579406"><strong class="u-text-white">${p}</strong>: <span class="u-text-cyan">${propType}</span>${isReq ? ' <span class="u-fw-700 u-s-006447" title="Obrigatório">*</span>' : ''}</span>`;
                  }).join(' ');
                  schemaParamsHtml = `
                    <div class="u-mt-6p u-d-flex u-items-center u-gap-6p u-flex-wrap">
                      <span class="u-text-muted u-fw-600 u-uppercase u-s-fa7df8">Parâmetros:</span>
                      ${propList}
                    </div>
                  `;
                }

                return `
                  <tr>
                    <td>
                      <div class="u-d-flex u-flex-col u-items-start">
                        <strong class="mono u-text-cyan u-s-933a8e">${t.name}</strong>
                        ${skillBadge}
                      </div>
                    </td>
                    <td class="text-center">
                      ${getNamespaceBadge(t.namespace)}
                    </td>
                    <td class="text-center">
                      <div class="u-d-flex u-items-center u-justify-center u-gap-2">
                        <div class="u-overflow-hidden u-s-463a03">
                          <div class="u-s-cabe4a" style="width: ${pct}%; background: ${barColor};"></div>
                        </div>
                        <span class="mono u-fw-700 u-s-5c41e7" style="color: ${barColor};">${pct}%</span>
                      </div>
                    </td>
                    <td>
                      <div class="u-text-slate u-s-3a74a8">${t.description}</div>
                      ${schemaParamsHtml}
                    </td>
                  </tr>
                `;
              }).join('');
            }
          }
        } else {
          showToast(data.message || 'Falha ao avaliar switchboard.', 'error');
        }
      } catch (err) {
        console.error('Erro ao avaliar switchboard:', err);
        showToast('Erro de comunicação com o Switchboard.', 'error');
      } finally {
        if (btn) {
          btn.disabled = false;
          btn.innerHTML = `${uiIcon('zap', 'icon-sm')} Simular Seleção de Ferramentas`;
        }
      }
    }

    async function fetchHardwareAndRecommendations() {
      const btn = document.getElementById('btn-recalibrate-hw');
      if (btn) btn.innerHTML = `${uiIcon('clock', 'icon-sm')} Recalibrando...`;
      try {
        const fetches = [
          fetch('/api/v1/inventory/recommendations'),
          fetch('/api/v1/inventory/hardware'),
          fetch('/api/v1/runtime/status'),
          fetch('/api/v1/inventory/starter-pack'),
        ];
        if (!arenaModelsData || arenaModelsData.length === 0) {
          fetches.push(fetch('/api/v1/arena/models'));
        }
        if (!localModelsList || localModelsList.length === 0) {
          fetches.push(fetch('/api/v1/models/local'));
        }
        const responses = await Promise.all(fetches);
        const res = responses[0];
        const hwRes = responses[1];
        const rtRes = responses[2];
        const spRes = responses[3];
        let idx = 4;
        if (hwRes && hwRes.ok) {
          const hwPayload = await hwRes.json();
          if (hwPayload && hwPayload.hardware) {
            renderHardwareV2Extras(hwPayload.hardware);
          }
        }
        if (rtRes && rtRes.ok) {
          const rtPayload = await rtRes.json();
          if (rtPayload && rtPayload.runtime) {
            renderRuntimeStatusCard(rtPayload.runtime);
          }
        }
        if (spRes && spRes.ok) {
          const spPayload = await spRes.json();
          if (spPayload && spPayload.pack) {
            renderStarterPackCard(spPayload.pack);
          }
        }
        if (!arenaModelsData || arenaModelsData.length === 0) {
          const aRes = responses[idx++];
          if (aRes && aRes.ok) {
            const aData = await aRes.json();
            arenaModelsData = aData.models || [];
          }
        }
        if (!localModelsList || localModelsList.length === 0) {
          const lRes = responses[idx++];
          if (lRes && lRes.ok) {
            const lData = await lRes.json();
            localModelsList = lData.models || [];
          }
        }

        if (res && res.ok) {
          const data = await res.json();
          hubHardwareData = data.hardware;
          hubRecommendationsData = data.triad;
          curatedCatalogData = data.catalog || [];

          renderHardwareDiagnostic(data.hardware);
          renderRecommendedTriad(data.triad);
          if (currentCuratedViewMode === 'trending' && trendingCatalogData.length > 0) {
            renderCuratedCatalog(trendingCatalogData, data.hardware);
          } else {
            renderCuratedCatalog(curatedCatalogData, data.hardware);
          }
        }
      } catch (e) {
        console.error('Erro ao buscar recomendações de hardware:', e);
        showToast('Falha ao obter diagnóstico de hardware.', 'error');
      } finally {
        if (btn) btn.innerHTML = `${uiIcon('refresh', 'icon-sm')} Recalibrar Hardware`;
      }
    }

    function renderHardwareDiagnostic(hw) {
      if (!hw) return;
      const tele = window.soulsTelemetryState || {};
      const elGpu = document.getElementById('hw-gpu-name');
      const elVram = document.getElementById('hw-vram-usable');
      const elRam = document.getElementById('hw-host-ram');
      const elCpu = document.getElementById('hw-cpu-features');
      const elCtx = document.getElementById('hw-context-ceiling');

      if (elGpu) elGpu.innerText = hw.gpu_name || tele.gpuName || 'dGPU Local Dedicada';
      const gpuSub = document.getElementById('hw-gpu-sub');
      if (gpuSub) {
        const arch = hw.gpu_architecture || 'Arquitetura dGPU';
        const ccPart = hw.gpu_compute_capability ? ` • CC ${hw.gpu_compute_capability}` : '';
        const details = hw.gpu_details || 'CUDA / Tensor';
        gpuSub.innerText = `${arch}${ccPart} • ${details}`;
      }

      const usableMb = hw.vram_safe_usable_mb || tele.vramLimitMb;
      const totalMb = hw.vram_total_mb || tele.vramTotalMb;
      if (elVram) {
        const usableGb = usableMb ? (usableMb / 1024).toFixed(2) : '--';
        const totalGb = totalMb ? (totalMb / 1024).toFixed(2) : '--';
        elVram.innerText = `${usableGb} GB (${totalGb} GB Total)`;
      }
      const vramSub = document.getElementById('hw-vram-sub');
      if (vramSub) {
        const weights = hw.weights_budget_gb !== undefined ? hw.weights_budget_gb : (usableMb ? ((usableMb / 1024) * 0.74).toFixed(1) : '--');
        const kv = hw.kv_cache_budget_gb !== undefined ? hw.kv_cache_budget_gb : (usableMb ? ((usableMb / 1024) * 0.26).toFixed(1) : '--');
        vramSub.innerHTML = `<div>${uiIcon('archive', 'icon-xs')} Teto Pesos: ~${weights} GB (Q4_K_M)</div><div class="u-mt-2p">${uiIcon('brain', 'icon-xs')} Margem KV Cache: ~${kv} GB</div>`;
      }

      if (elRam) {
        const ramGb = hw.host_ram_total_mb ? (hw.host_ram_total_mb / 1024).toFixed(1) : '--';
        elRam.innerText = `${ramGb} GB RAM`;
      }
      const ramSub = document.getElementById('hw-host-ram-sub');
      if (ramSub) {
        ramSub.innerHTML = `${uiIcon('zap', 'icon-xs')} Memória Host • Swap Segura NVMe`;
      }

      if (elCpu) {
        const rawCpu = hw.cpu_instructions_extended || (hw.has_avx2 ? 'AVX2 • FMA • BMI2 • SSE4.2 • AES-NI' : 'x86_64');
        const instList = rawCpu.split('•').map(s => s.trim()).filter(Boolean);
        elCpu.innerHTML = `<div class="u-d-flex u-gap-1 u-flex-wrap u-mt-3p">` +
          instList.map(inst => `<span class="badge u-text-cyan u-fw-700 u-nowrap u-s-1e70fe">${inst}</span>`).join('') +
          `</div>`;
      }
      const cpuSub = document.getElementById('hw-cpu-sub');
      if (cpuSub) {
        cpuSub.innerText = hw.cpu_name || tele.cpuName || 'Host CPU AVX2';
      }

      if (elCtx) {
        const tokensVal = hw.context_ceiling_tokens ? `${hw.context_ceiling_tokens.toLocaleString()} tokens` : '16.384 tokens';
        elCtx.innerText = hw.context_ceiling_display && !hw.context_ceiling_display.includes('(') ? hw.context_ceiling_display : tokensVal;
      }
      const elCtxSub = document.getElementById('hw-context-ceiling-sub');
      if (elCtxSub) {
        elCtxSub.innerText = hw.context_ceiling_sub || '(até 32k c/ KV Q4)';
      }
      const ctxSub = document.getElementById('hw-context-sub');
      if (ctxSub) {
        ctxSub.innerText = hw.context_formula_subtitle || 'Cálculo dinâmico sobre a VRAM útil sob WDDM: garante estabilidade em contextos estendidos sem spillover PCIe.';
      }
      updateDynamicParamFitPills(hw);
    }

    function renderProfileTagBadge(profile) {
      if (!profile) return '';
      const p = profile.toLowerCase();
      let color = '#A1A1AA';
      let bg = 'rgba(148, 163, 184, 0.12)';
      let border = 'rgba(148, 163, 184, 0.3)';
      let icon = 'tag';
      let label = profile;

      if (p.includes('coding') || p.includes('código')) {
        color = '#c084fc';
        bg = 'rgba(168, 85, 247, 0.15)';
        border = 'rgba(168, 85, 247, 0.4)';
        icon = 'code';
        label = 'Coding Specialist';
      } else if (p.includes('reasoning') || p.includes('socratic') || p.includes('r1')) {
        color = '#818cf8';
        bg = 'rgba(99, 102, 241, 0.15)';
        border = 'rgba(99, 102, 241, 0.4)';
        icon = 'brain';
        label = 'Deep Reasoning (R1 CoT)';
      } else if (p.includes('agentic') || p.includes('tool') || p.includes('mcp')) {
        color = '#38bdf8';
        bg = 'rgba(6, 182, 212, 0.15)';
        border = 'rgba(6, 182, 212, 0.4)';
        icon = 'bot';
        label = 'Agentic & Tool Calling';
      } else if (p.includes('vision') || p.includes('vlm') || p.includes('multimodal')) {
        color = '#fb7185';
        bg = 'rgba(244, 63, 94, 0.15)';
        border = 'rgba(244, 63, 94, 0.4)';
        icon = 'eye';
        label = 'Vision Multimodal (VLM)';
      } else if (p.includes('fast') || p.includes('triagem') || p.includes('reflex')) {
        color = '#34d399';
        bg = 'rgba(16, 185, 129, 0.15)';
        border = 'rgba(16, 185, 129, 0.4)';
        icon = 'zap';
        label = 'Fast Reflex & Triage';
      } else if (p.includes('design') || p.includes('frontend') || p.includes('ui')) {
        color = '#fbbf24';
        bg = 'rgba(245, 158, 11, 0.15)';
        border = 'rgba(245, 158, 11, 0.4)';
        icon = 'palette';
        label = 'UI/UX & Frontend Design';
      }

      return `<span class="u-d-inline-flex u-items-center u-gap-1 u-fw-700 u-mono u-s-fbe4db" style="background: ${bg}; color: ${color}; border: 1px solid ${border};">
        <span>${uiIcon(icon, 'icon-xs')}</span> <span>${label}</span>
      </span>`;
    }

    function getFitBadgeHtml(fitStatus) {
      if (!fitStatus) return '<span class="fit-badge tight">Compatível</span>';
      const status = typeof fitStatus === 'string' ? fitStatus : (fitStatus.status || 'OptimalVram');
      switch (status) {
        case 'OptimalVram':
          return `<span class="fit-badge optimal" title="100% dos pesos e KV-cache cabem com folga na dGPU">${uiIcon('zap', 'icon-xs')} 100% VRAM</span>`;
        case 'TightVram':
          return `<span class="fit-badge tight" title="Cabe na VRAM aproveitando o headroom do WDDM">${uiIcon('check', 'icon-xs')} VRAM Completa</span>`;
        case 'PartialCpuOffload':
          return `<span class="fit-badge offload" title="Offload parcial para CPU RAM">${uiIcon('alert-triangle', 'icon-xs')} CPU Offload</span>`;
        case 'CpuOnly':
          return `<span class="fit-badge offload" title="Execução integral na CPU Intel via AVX2">${uiIcon('terminal', 'icon-xs')} Modo CPU (AVX2)</span>`;
        case 'Incompatible':
          return `<span class="fit-badge incompatible" title="Excede a memória combinada VRAM + RAM">${uiIcon('x-circle', 'icon-xs')} Memória Insuficiente</span>`;
        default:
          return `<span class="fit-badge tight">${status}</span>`;
      }
    }

    function escapeJsSingleQuote(str) {
      return String(str || '').replace(/\\/g, '\\\\').replace(/'/g, "\\'");
    }

    function getCategoryRoleBadgeHtml(role) {
      const r = (role || '').toLowerCase();
      if (r === 'featherweight') {
        return `<span class="badge" style="background: rgba(56, 189, 248, 0.14); color: #38bdf8;">${uiIcon('rocket', 'icon-xs')} Featherweight (&lt;1.5 GB)</span>`;
      }
      if (r === 'sweetspot') {
        return `<span class="badge" style="background: rgba(16, 185, 129, 0.15); color: #34d399;">${uiIcon('zap', 'icon-xs')} Sweet Spot (1.5–3.6 GB)</span>`;
      }
      return `<span class="badge" style="background: rgba(168, 85, 247, 0.15); color: var(--purple-light);">${uiIcon('crown', 'icon-xs')} Heavyweight (Teto VRAM)</span>`;
    }

    function renderRecommendedTriad(triad) {
      const container = document.getElementById('triad-cards-grid');
      if (!container || !triad) return;

      const items = [
        { tierLabel: 'Tier 0 — Fast Reflex & Triage', tierColor: 'var(--green)', icon: 'zap', data: triad.tier0_velocista, role: 'Triagem ultra-rápida, guardrails e classificação de intenção com zero latência.' },
        { tierLabel: 'Tier 0.5 — Socratic Thinking & Intent', tierColor: 'var(--cyan)', icon: 'brain', data: triad.tier05_socratico, role: 'Raciocínio socrático, cadeia de pensamento (CoT) e deliberação epistêmica.' },
        { tierLabel: 'Tier 1 — Workhorse / Code & Logic', tierColor: 'var(--purple)', icon: 'code', data: triad.tier1_coder, role: 'Cavalo de batalha na dGPU para cirurgia de código, AST e agentes autônomos.' },
      ];

      container.innerHTML = items.map(item => {
        const model = item.data;
        if (!model) return '';
        const variants = model.variants || [];
        const variant = variants.find(v => v.is_installed) || variants.find(v => v.is_recommended_fit) || variants[0];
        if (!variant) return '';

        const matched = findInstalledModelMatch(variant.file_name, model.repo_id, model.model_name, variant.quant_tag);
        const isDown = Boolean(variant.is_installed || model.is_downloaded || matched);
        const activeFile = variant.installed_file_name || (matched && matched.realFileName) || model.local_file_path || variant.file_name;

        const sizeBytes = (matched && matched.size_mb) ? matched.size_mb * 1024 * 1024 : variant.size_bytes;
        const sizeGb = sizeBytes > 0 ? (sizeBytes / (1024 ** 3)).toFixed(2) : (variant.size_gb ? variant.size_gb.toFixed(2) : '--');
        const arenaMatch = findArenaMatchForHubModel(model, activeFile, variant.file_name);
        const hasRealBench = Boolean(isDown && arenaMatch && arenaMatch.latest_tps > 0);
        const rawEstTps = variant.estimated_tps || (model.benchmark_scores && model.benchmark_scores.speed_tokens_sec_estimate) || 0;
        const tpsDisplay = hasRealBench
          ? `${uiIcon('zap', 'icon-xs')} ${arenaMatch.latest_tps.toFixed(1)} tps <span class="badge u-text-emerald u-s-3fefe0" style="font-size:0.62rem;padding:1px 5px;">Aferido</span>`
          : (rawEstTps > 0 ? `~${rawEstTps.toFixed(0)} tps` : '--');

        const alt = model.upgrade_candidate;
        let upgradeHtml = '';
        if (alt) {
          const altVariants = alt.variants || [];
          const altVar = altVariants.find(v => v.is_recommended_fit) || altVariants[0];
          if (altVar) {
            const altSizeGb = altVar.size_gb ? altVar.size_gb.toFixed(2) : (altVar.size_bytes / (1024 ** 3)).toFixed(2);
            const altTps = (altVar.estimated_tps || (alt.benchmark_scores && alt.benchmark_scores.speed_tokens_sec_estimate) || 0).toFixed(0);
            upgradeHtml = `
              <div class="triad-upgrade-box">
                <div class="triad-upgrade-header">
                  <span>${uiIcon('sparkles', 'icon-xs')} Próximo Upgrade / Alternativa</span>
                  <span>${escapeHtml(altVar.quant_tag)} &bull; ${altSizeGb} GB &bull; ~${altTps} tps</span>
                </div>
                <div class="u-d-flex u-items-center u-justify-between u-gap-2 u-mt-4p">
                  <div class="u-text-white u-fw-600 u-mono" style="font-size:0.78rem;" title="${escapeHtml(alt.why_recommended || alt.model_name)}">${escapeHtml(alt.model_name)}</div>
                  <button class="btn btn-cyan u-s-918d92 u-nowrap"
                          data-lm-action="curated-variant-download"
                          data-repo="${escapeHtml(alt.repo_id)}"
                          data-url="${escapeHtml(altVar.download_url || '')}"
                          data-file="${escapeHtml(altVar.file_name)}"
                          data-size="${altVar.size_bytes || 0}"
                          data-sha="${escapeHtml(altVar.sha256 || '')}"
                          data-proj-file="${escapeHtml(altVar.projector_file || '')}"
                          data-proj-url="${escapeHtml(altVar.projector_url || '')}"
                          data-quant="${escapeHtml(altVar.quant_tag)}">
                    ${uiIcon('download', 'icon-xs')} Baixar (${altSizeGb} GB)
                  </button>
                </div>
              </div>
            `;
          }
        }

        return `
          <div class="triad-card ${isDown ? 'is-installed-card' : ''} u-d-flex u-flex-col u-justify-between u-s-7c2e41">
            <div>
              <div class="u-d-flex u-items-center u-justify-between u-mb-10p u-flex-wrap u-gap-6p">
                <div class="u-d-flex u-items-center u-gap-2">
                  <span class="u-fw-700 u-mono u-uppercase u-s-85ebd3" style="color: ${item.tierColor};">
                    ${item.tierLabel}
                  </span>
                  ${isDown ? '<span class="badge u-text-emerald u-fw-700 u-s-3fefe0">' + uiIcon('check', 'icon-xs') + ' Instalado</span>' : ''}
                </div>
                <div>
                  ${getFitBadgeHtml(variant.hardware_fit)}
                </div>
              </div>

              <div class="u-fw-700 u-text-white u-mono u-s-66e304">
                ${escapeHtml(model.model_name)}
              </div>

              <p class="u-text-muted u-mt-6p u-s-68e8c4">
                ${item.role}
              </p>

              <div class="u-d-grid u-gap-2 u-mt-3 u-mono u-s-85e1ad">
                <div><span class="u-text-muted">Quantização:</span> <strong class="u-text-cyan">${escapeHtml(variant.quant_tag)}</strong></div>
                <div><span class="u-text-muted">Tamanho:</span> <strong class="u-text-white">${sizeGb} GB</strong></div>
                <div><span class="u-text-muted">Throughput:</span> <strong class="u-text-emerald">${tpsDisplay}</strong></div>
                <div><span class="u-text-muted">Silício:</span> <strong class="u-text-white">${variant.hardware_fit === 'OptimalVram' ? 'dGPU RTX' : 'CPU Host'}</strong></div>
              </div>
            </div>

            <div class="u-mt-4 u-s-6355ee">
              ${isDown ? `
                <div class="u-d-flex u-gap-6p u-items-center">
                  <button class="btn btn-green u-justify-center u-fw-600 u-s-a84808" data-lm-action="quick-apply" data-model-id="${escapeHtml(activeFile)}" title="Definir como cérebro no Hermes Agent">
                    ${uiIcon('zap', 'icon-sm')} Usar no Hermes
                  </button>
                  <button class="btn btn-cyan u-flex-1 u-justify-center u-s-c5a735" data-lm-action="test-arena" data-model-id="${escapeHtml(activeFile)}" title="Testar na Local Silicon Arena">
                    ${uiIcon('trophy', 'icon-sm')} Arena
                  </button>
                  <button class="btn u-justify-center u-s-195416" title="Baixar novamente"
                          data-lm-action="curated-variant-download"
                          data-repo="${escapeHtml(model.repo_id)}"
                          data-url="${escapeHtml(variant.download_url || '')}"
                          data-file="${escapeHtml(variant.file_name)}"
                          data-size="${variant.size_bytes || 0}"
                          data-sha="${escapeHtml(variant.sha256 || '')}"
                          data-proj-file="${escapeHtml(variant.projector_file || '')}"
                          data-proj-url="${escapeHtml(variant.projector_url || '')}"
                          data-quant="${escapeHtml(variant.quant_tag)}">
                    ${uiIcon('refresh', 'icon-sm')}
                  </button>
                </div>
              ` : `
                <button class="btn btn-cyan u-w-full u-justify-center u-fw-600 u-s-40d5e9"
                        data-lm-action="curated-variant-download"
                        data-repo="${escapeHtml(model.repo_id)}"
                        data-url="${escapeHtml(variant.download_url || '')}"
                        data-file="${escapeHtml(variant.file_name)}"
                        data-size="${variant.size_bytes || 0}"
                        data-sha="${escapeHtml(variant.sha256 || '')}"
                        data-proj-file="${escapeHtml(variant.projector_file || '')}"
                        data-proj-url="${escapeHtml(variant.projector_url || '')}"
                        data-quant="${escapeHtml(variant.quant_tag)}">
                  ${uiIcon('download', 'icon-sm')} 1-Click Download (${sizeGb} GB)
                </button>
              `}
              ${upgradeHtml}
            </div>
          </div>
        `;
      }).join('');
    }

    let currentCuratedViewMode = 'trusted';
    let trendingCatalogData = [];

    function setCuratedViewMode(mode) {
      currentCuratedViewMode = mode;
      const btnTrusted = document.getElementById('btn-curated-mode-trusted');
      const btnTrending = document.getElementById('btn-curated-mode-trending');
      if (btnTrusted && btnTrending) {
        const isTrusted = mode === 'trusted';
        btnTrusted.classList.toggle('active', isTrusted);
        btnTrending.classList.toggle('active', !isTrusted);
        [btnTrusted, btnTrending].forEach(b => {
          b.style.background = '';
          b.style.color = '';
          b.style.fontWeight = '';
        });
      }

      if (mode === 'trending') {
        if (!trendingCatalogData || trendingCatalogData.length === 0) {
          loadTrendingCatalog();
        } else {
          renderCuratedCatalog(trendingCatalogData, hubHardwareData);
        }
      } else {
        renderCuratedCatalog(curatedCatalogData, hubHardwareData);
      }
    }

    function calculateFitFromParamEstimate(paramSize, isMoe = false) {
      const safeVramGb = hubHardwareData && hubHardwareData.vram_safe_usable_mb ? (hubHardwareData.vram_safe_usable_mb / 1024) : ((window.soulsTelemetryState && window.soulsTelemetryState.vramLimitMb) ? (window.soulsTelemetryState.vramLimitMb / 1024) : 4.0);
      const estVramGb = paramSize * 0.65;
      if (isMoe) {
        return paramSize <= 35 ? 'PartialCpuOffload' : 'Incompatible';
      }
      if (estVramGb + 0.8 <= safeVramGb * 0.75) {
        return 'OptimalVram';
      } else if (estVramGb + 0.5 <= safeVramGb) {
        return 'TightVram';
      } else if (paramSize <= 35) {
        return 'PartialCpuOffload';
      } else {
        return 'Incompatible';
      }
    }

    async function loadTrendingCatalog() {
      const container = document.getElementById('curated-models-grid');
      if (container) {
        container.innerHTML = `<div class="u-text-cyan u-text-center u-s-c20f1a"><span class="spin-icon u-d-inline-block u-s-d1cc57">${uiIcon('refresh', 'icon-xs')}</span> Buscando tendências e lançamentos GGUF no Hugging Face para o seu hardware...</div>`;
      }
      try {
        const res = await fetch('/api/v1/inventory/recommendations?mode=trending');
        if (res.ok) {
          const data = await res.json();
          if (data.hardware) hubHardwareData = data.hardware;
          trendingCatalogData = data.trending_catalog || [];
          renderCuratedCatalog(trendingCatalogData, hubHardwareData);
        } else {
          if (container) container.innerHTML = '<div class="u-text-muted u-text-center u-s-720583">Não foi possível buscar as novidades da nuvem agora.</div>';
        }
      } catch (err) {
        console.error('Erro ao carregar novidades:', err);
        if (container) container.innerHTML = '<div class="u-text-muted u-text-center u-s-720583">Falha de conexão ao buscar novidades da nuvem.</div>';
      }
    }

    async function syncCuratedCatalogLive() {
      const btn = document.getElementById('btn-sync-catalog');
      const syncBadge = document.getElementById('catalog-last-sync-badge');
      if (btn) {
        btn.disabled = true;
        btn.innerHTML = '<span class="spin-icon u-d-inline-block u-s-043e24">' + uiIcon('refresh', 'icon-xs') + '</span> Sincronizando HF...';
      }
      try {
        const recUrl = currentCuratedViewMode === 'trending'
          ? '/api/v1/inventory/recommendations?sync=true&mode=trending'
          : '/api/v1/inventory/recommendations?sync=true';

        const [recRes, arenaRes] = await Promise.all([
          fetch(recUrl),
          fetch('/api/v1/arena/models')
        ]);

        let syncedLiveCount = 0;
        if (recRes.ok) {
          const data = await recRes.json();
          curatedCatalogData = data.catalog || [];
          hubHardwareData = data.hardware;
          hubRecommendationsData = data.triad;
          if (data.trending_catalog && data.trending_catalog.length > 0) {
            trendingCatalogData = data.trending_catalog;
          }
          syncedLiveCount = curatedCatalogData.length;
        }

        if (arenaRes.ok) {
          const dataArena = await arenaRes.json();
          arenaModelsData = dataArena.models || [];
        }

        if (currentCuratedViewMode === 'trending') {
          if (!trendingCatalogData || trendingCatalogData.length === 0) {
            await loadTrendingCatalog();
          } else {
            renderCuratedCatalog(trendingCatalogData, hubHardwareData);
          }
        } else {
          renderCuratedCatalog(curatedCatalogData, hubHardwareData);
        }
        renderRecommendedTriad(hubRecommendationsData);

        if (syncBadge) {
          const now = new Date();
          const timeStr = now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
          syncBadge.innerHTML = `${uiIcon('check-circle', 'icon-xs')} Sincronizado às ${timeStr}`;
          syncBadge.style.display = 'inline-flex';
          syncBadge.classList.remove('is-hidden');
        }
        showToast(`Catálogo vivo sincronizado (${syncedLiveCount || 'catálogo'} modelos avaliados na GPU)!`, 'success');
      } catch (err) {
        console.error('Falha ao sincronizar catálogo:', err);
        showToast('Catálogo mantido no baseline seguro.', 'warning');
      } finally {
        if (btn) {
          btn.disabled = false;
          btn.innerHTML = `<span id="btn-sync-catalog-icon">${uiIcon('sparkles', 'icon-sm')}</span> Sincronizar Catálogo`;
        }
      }
    }

    function filterCuratedProfile(profile) {
      currentCuratedProfileFilter = profile;
      document.querySelectorAll('#curated-profile-filters .profile-pill').forEach(btn => btn.classList.remove('active'));
      const activeBtn = Array.from(document.querySelectorAll('#curated-profile-filters .profile-pill')).find(b => {
        if (profile === 'all') return b.innerText.includes('Todos');
        return b.getAttribute('onclick') && b.getAttribute('onclick').includes(`'${profile}'`);
      });
      if (activeBtn) activeBtn.classList.add('active');
      renderCuratedCatalog(currentCuratedViewMode === 'trending' ? trendingCatalogData : curatedCatalogData, hubHardwareData);
    }

    let filteredCuratedModels = [];

    function renderCuratedCatalog(catalog, hw) {
      const container = document.getElementById('curated-models-grid');
      if (!container) return;

      const sourceList = (catalog && catalog.length > 0) ? catalog : (currentCuratedViewMode === 'trending' ? trendingCatalogData : curatedCatalogData);

      filteredCuratedModels = (sourceList || []).filter(m => {
        if (currentCuratedProfileFilter === 'all') return true;
        const prof = (m.cognitive_profile || '').toLowerCase();
        return prof === currentCuratedProfileFilter.toLowerCase();
      });

      const getInstalledVariant = (m) => {
        const variants = m.variants || [];
        return variants.find(v => Boolean(v.is_installed || findInstalledModelMatch(v.file_name, m.repo_id, m.model_name, v.quant_tag)));
      };

      const fitRank = (fit) => {
        if (fit === 'OptimalVram') return 1;
        if (fit === 'TightVram') return 2;
        if (fit === 'PartialCpuOffload') return 3;
        if (fit === 'Incompatible' || fit === 'IncompatibleSpillover') return 5;
        return 4;
      };

      // Ordenação: (1) Instalado no disco, (2) Cabe 100% na VRAM, (3) Score/downloads
      filteredCuratedModels.sort((a, b) => {
        const downA = Boolean(a.is_downloaded || getInstalledVariant(a));
        const downB = Boolean(b.is_downloaded || getInstalledVariant(b));
        if (downA !== downB) return downA ? -1 : 1;

        const vA = (a.variants || []).find(v => v.is_recommended_fit) || (a.variants && a.variants[0]) || {};
        const vB = (b.variants || []).find(v => v.is_recommended_fit) || (b.variants && b.variants[0]) || {};
        const rankA = fitRank(vA.hardware_fit);
        const rankB = fitRank(vB.hardware_fit);
        if (rankA !== rankB) return rankA - rankB;

        return (b.downloads || b.likes || 0) - (a.downloads || a.likes || 0);
      });

      if (filteredCuratedModels.length === 0) {
        container.innerHTML = '<div class="u-text-muted u-text-center u-s-720583">Nenhum modelo encontrado para este filtro.</div>';
        return;
      }

      container.innerHTML = filteredCuratedModels.map((m, idx) => {
        const variants = m.variants || [];
        const selectedVariant = variants.find(v => v.is_installed)
          || variants.find(v => findInstalledModelMatch(v.file_name, m.repo_id, m.model_name, v.quant_tag))
          || variants.find(v => v.is_recommended_fit)
          || variants[0]
          || {};

        const matched = findInstalledModelMatch(selectedVariant.file_name, m.repo_id, m.model_name, selectedVariant.quant_tag);
        const isDown = Boolean(selectedVariant.is_installed || matched);
        const activeFile = selectedVariant.installed_file_name || (matched && matched.realFileName) || m.local_file_path || selectedVariant.file_name || '';

        const hasVariants = variants.length > 0;
        const quantOptions = hasVariants ? variants.map(v => {
          const isVDown = Boolean(v.is_installed || findInstalledModelMatch(v.file_name, m.repo_id, m.model_name, v.quant_tag));
          const isSel = v === selectedVariant;
          const vGb = (v.size_bytes / (1024 ** 3)).toFixed(2);
          return `
            <option value="${escapeHtml(v.quant_tag)}" ${isSel ? 'selected' : ''} data-size="${v.size_bytes || 0}" data-url="${escapeHtml(v.download_url || '')}" data-file="${escapeHtml(v.file_name)}" data-fit="${v.hardware_fit || 'OptimalVram'}" data-tps="${v.estimated_tps || ''}" data-sha256="${escapeHtml(v.sha256 || '')}" data-proj-file="${escapeHtml(v.projector_file || '')}" data-proj-url="${escapeHtml(v.projector_url || '')}" data-installed="${isVDown ? '1' : '0'}" data-installed-file="${escapeHtml(v.installed_file_name || '')}">
              ${escapeHtml(v.quant_tag)} (${vGb} GB)${isVDown ? ' \u{2713} No Disco' : ''}
            </option>
          `;
        }).join('') : '';

        const fitBadge = getFitBadgeHtml(selectedVariant.hardware_fit || (m.paramSize ? calculateFitFromParamEstimate(m.paramSize, false) : 'OptimalVram'));
        const arenaMatch = findArenaMatchForHubModel(m, activeFile, selectedVariant.file_name);
        const hasRealBench = Boolean(isDown && arenaMatch && arenaMatch.latest_tps > 0);
        const estTpsVal = selectedVariant.estimated_tps || (m.benchmark_scores && m.benchmark_scores.speed_tokens_sec_estimate) || 0;
        const speedDisplay = hasRealBench
          ? `${arenaMatch.latest_tps.toFixed(1)} tps (Aferido)`
          : (estTpsVal > 0 ? `~${estTpsVal.toFixed(0)} tps` : '--');

        const selSizeGb = selectedVariant.size_bytes ? (selectedVariant.size_bytes / (1024 ** 3)).toFixed(2) : '--';
        const downloadLabel = m.is_multimodal_vlm
          ? `Baixar Bundle VLM ${selectedVariant.quant_tag || ''} (${selSizeGb} GB)`
          : `Baixar ${selectedVariant.quant_tag || 'GGUF'} (${selSizeGb} GB)`;

        return `
          <div class="curated-card ${isDown ? 'is-installed-card' : ''}" id="curated-card-${idx}">
            <div>
              <div class="u-d-flex u-items-center u-justify-between u-mb-10p u-flex-wrap u-gap-2">
                <div class="u-d-flex u-gap-6p u-items-center u-flex-wrap">
                  ${m.is_trending ? `
                    <span class="badge u-fw-700 u-s-7559ef">
                      ${uiIcon('flame', 'icon-xs')} Novidade em Alta
                    </span>
                  ` : `
                    <span class="badge u-fw-700 u-s-a40b84">
                      ${uiIcon('sparkles', 'icon-xs')} ${(m.downloads && !m.upgrade_recommendation) ? 'Catálogo Vivo HF' : 'Mais Confiável'}
                    </span>
                  `}
                  ${getCategoryRoleBadgeHtml(m.category_role)}
                  ${m.is_multimodal_vlm ? '<span class="badge u-text-cyan u-s-b8e4da">' + uiIcon('eye', 'icon-xs') + ' VLM Visão</span>' : ''}
                </div>
                <div class="u-d-flex u-items-center u-gap-10p">
                  <span id="curated-fit-${idx}">${fitBadge}</span>
                  <span id="curated-badge-installed-${idx}">
                    ${isDown ? '<span class="badge u-text-emerald u-fw-700 u-s-3e3280">' + uiIcon('check', 'icon-xs') + ' Instalado</span>' : ''}
                  </span>
                </div>
              </div>
              <div class="u-fw-700 u-text-white u-mono u-mt-1 u-s-38f55e">
                ${escapeHtml(m.model_name)}
              </div>

              <div class="u-d-flex u-flex-col u-gap-1 u-mono u-mt-6p u-s-402265">
                <div>${uiIcon('users', 'icon-xs')} <span class="u-text-muted">Autor:</span> <strong class="u-text-white">${escapeHtml(m.author || '--')}</strong></div>
                <div>${uiIcon('archive', 'icon-xs')} <span class="u-text-muted">Repo:</span> <span class="u-text-cyan">${escapeHtml(m.repo_id)}</span></div>
                <div class="u-d-flex u-items-center u-gap-6p u-mt-2p">
                  <span>${uiIcon('target', 'icon-xs')}</span> <span class="u-text-muted">Perfil Indicado:</span> ${renderProfileTagBadge(m.cognitive_profile)}
                </div>
              </div>

              <p class="u-text-slate u-mt-2 u-s-e197f7">
                ${escapeHtml(m.why_recommended || '')}
              </p>

              <div class="u-mt-2 u-d-flex u-flex-wrap u-gap-1">
                ${(m.highlights || []).map(h => `<span class="badge u-text-muted u-s-1ee417">${escapeHtml(h)}</span>`).join('')}
              </div>

              <div class="u-mt-10p u-d-grid u-gap-6p u-mono u-s-50efb0">
                <div>Coding: <strong class="u-text-cyan">${m.benchmark_scores && m.benchmark_scores.coding_score ? m.benchmark_scores.coding_score.toFixed(1) : '--'}</strong></div>
                <div>MMLU: <strong class="u-text-white">${m.benchmark_scores && m.benchmark_scores.mmlu_score ? m.benchmark_scores.mmlu_score.toFixed(1) : '--'}</strong></div>
                <div>IFEval: <strong class="u-text-white">${m.benchmark_scores && m.benchmark_scores.ifeval_score ? m.benchmark_scores.ifeval_score.toFixed(1) : '--'}</strong></div>
                <div>Speed: <strong class="u-text-emerald" id="curated-speed-${idx}">${speedDisplay}</strong></div>
                ${(m.downloads || m.likes) ? `
                  <div class="u-text-muted u-mt-2p" style="grid-column: 1 / -1; font-size:0.74rem;">
                    ${uiIcon('download', 'icon-xs')} ${Number(m.downloads || 0).toLocaleString()} downloads &bull; ${uiIcon('sparkles', 'icon-xs')} ${Number(m.likes || 0).toLocaleString()} curtidas no HF
                  </div>
                ` : ''}
                ${hasRealBench ? `
                  <div class="u-text-green u-fw-700 u-mt-3p u-d-flex u-justify-between u-items-center u-s-297f26" style="grid-column: 1 / -1;">
                    <span>${uiIcon('trophy', 'icon-xs')} Silício Local Medido (Arena):</span>
                    <span>${arenaMatch.latest_tps.toFixed(1)} tok/s</span>
                  </div>
                ` : ''}
              </div>
            </div>

            <div class="u-mt-3 u-s-7c24ed">
              ${hasVariants ? `
                <div class="u-d-flex u-items-center u-justify-between u-mb-2 u-gap-2">
                  <label class="u-text-muted u-s-dbc8d1">Quantização:</label>
                  <div class="u-d-flex u-items-center u-gap-1">
                    <select id="curated-select-${idx}" class="setting-input u-s-41c5fe" data-lm-change="curated-quant" data-idx="${idx}">
                      ${quantOptions}
                    </select>
                    <button class="btn u-s-918d92" title="Verificar arquivos GGUF ao vivo no Hugging Face" data-lm-action="inspect-repo-files" data-repo="${escapeHtml(m.repo_id)}">
                      ${uiIcon('folder', 'icon-xs')}
                    </button>
                  </div>
                </div>
              ` : `
                <div class="u-d-flex u-items-center u-justify-between u-mb-2 u-text-muted u-s-dbc8d1">
                  <span>Quants GGUF:</span>
                  <span class="u-text-cyan u-pointer u-s-744734" data-lm-action="inspect-repo-files" data-repo="${escapeHtml(m.repo_id)}">Inspecionar Arquivos</span>
                </div>
              `}

              <div id="curated-actions-${idx}">
                ${isDown ? `
                  <div class="u-d-flex u-gap-6p u-flex-wrap">
                    <button class="btn btn-green u-flex-1 u-justify-center u-s-6d9f18" data-lm-action="quick-apply" data-model-id="${escapeHtml(activeFile)}" title="Definir no Hermes Agent">
                      ${uiIcon('zap', 'icon-sm')} Usar no Hermes
                    </button>
                    <button class="btn btn-cyan u-s-84fa0e" data-lm-action="test-arena" data-model-id="${escapeHtml(activeFile)}" title="Testar na Local Silicon Arena">
                      ${uiIcon('trophy', 'icon-sm')} Arena
                    </button>
                    <button class="btn u-s-84fa0e" title="Baixar esta quantização novamente" data-lm-action="curated-download" data-idx="${idx}" data-repo="${escapeHtml(m.repo_id)}">
                      ${uiIcon('refresh', 'icon-sm')}
                    </button>
                  </div>
                ` : `
                  <button class="btn btn-cyan u-w-full u-justify-center" data-lm-action="curated-download" data-idx="${idx}" data-repo="${escapeHtml(m.repo_id)}">
                    ${uiIcon('download', 'icon-sm')} ${downloadLabel}
                  </button>
                `}
              </div>
            </div>
          </div>
        `;
      }).join('');
    }

    function onCuratedQuantChange(idx) {
      const select = document.getElementById(`curated-select-${idx}`);
      if (!select) return;
      const opt = select.options[select.selectedIndex];
      const quantTag = opt.value || 'Q4_K_M';
      const fitStatus = opt.getAttribute('data-fit') || 'OptimalVram';
      const fileName = opt.getAttribute('data-file') || '';
      const sizeBytes = parseInt(opt.getAttribute('data-size') || '0', 10);
      const sizeGb = sizeBytes > 0 ? (sizeBytes / (1024 ** 3)).toFixed(2) : '--';
      const optTps = parseFloat(opt.getAttribute('data-tps') || '0');
      const optInstalled = opt.getAttribute('data-installed') === '1';
      const optInstalledFile = opt.getAttribute('data-installed-file') || '';

      const fitEl = document.getElementById(`curated-fit-${idx}`);
      if (fitEl) {
        fitEl.innerHTML = getFitBadgeHtml(fitStatus);
      }

      const model = filteredCuratedModels[idx] || curatedCatalogData[idx];
      const repoId = model ? model.repo_id : '';
      const modelName = model ? model.model_name : '';
      const matched = findInstalledModelMatch(fileName, repoId, modelName, quantTag);
      const isDown = Boolean(optInstalled || matched);
      const activeFile = optInstalledFile || (matched && matched.realFileName) || fileName;

      const speedEl = document.getElementById(`curated-speed-${idx}`);
      if (speedEl) {
        const arenaMatch = findArenaMatchForHubModel(model, activeFile, fileName);
        if (isDown && arenaMatch && arenaMatch.latest_tps > 0) {
          speedEl.textContent = `${arenaMatch.latest_tps.toFixed(1)} tps (Aferido)`;
        } else if (optTps > 0) {
          speedEl.textContent = `~${optTps.toFixed(0)} tps`;
        }
      }

      const cardEl = document.getElementById(`curated-card-${idx}`);
      if (cardEl) {
        cardEl.classList.toggle('is-installed-card', isDown);
      }

      const badgeContainer = document.getElementById(`curated-badge-installed-${idx}`);
      const actionContainer = document.getElementById(`curated-actions-${idx}`);

      if (badgeContainer) {
        badgeContainer.innerHTML = isDown ? '<span class="badge u-text-emerald u-fw-700 u-s-3e3280">' + uiIcon('check', 'icon-xs') + ' Instalado</span>' : '';
      }

      if (actionContainer) {
        if (isDown) {
          actionContainer.innerHTML = `
            <div class="u-d-flex u-gap-6p u-flex-wrap">
              <button class="btn btn-green u-flex-1 u-justify-center u-s-6d9f18" data-lm-action="quick-apply" data-model-id="${escapeHtml(activeFile)}" title="Definir no Hermes Agent">
                ${uiIcon('zap', 'icon-sm')} Usar no Hermes
              </button>
              <button class="btn btn-cyan u-s-84fa0e" data-lm-action="test-arena" data-model-id="${escapeHtml(activeFile)}" title="Testar na Local Silicon Arena">
                ${uiIcon('trophy', 'icon-sm')} Arena
              </button>
              <button class="btn u-s-84fa0e" title="Baixar esta quantização novamente" data-lm-action="curated-download" data-idx="${idx}" data-repo="${escapeHtml(repoId)}">
                ${uiIcon('refresh', 'icon-sm')}
              </button>
            </div>
          `;
        } else {
          const dlText = model && model.is_multimodal_vlm
            ? `Baixar Bundle VLM ${quantTag} (${sizeGb} GB)`
            : `Baixar ${quantTag} (${sizeGb} GB)`;
          actionContainer.innerHTML = `
            <button class="btn btn-cyan u-w-full u-justify-center" data-lm-action="curated-download" data-idx="${idx}" data-repo="${escapeHtml(repoId)}">
              ${uiIcon('download', 'icon-sm')} ${dlText}
            </button>
          `;
        }
      }
    }

    async function requestCuratedVariantDownload(repoId, url, filename, sizeBytes, sha256, projFile, projUrl, quantTag = '') {
      if (url && url.startsWith('http')) {
        return requestModelDownload(url, filename, sizeBytes, sha256, repoId, projFile, projUrl);
      }

      // Dynamic item lacked verified tree URL: resolve live from HF before queueing
      showToast(`Resolvendo arquivo ${quantTag || 'GGUF'} real em ${repoId}...`, 'info');
      try {
        const res = await fetch(`/api/v1/inventory/repo-files?repo_id=${encodeURIComponent(repoId)}`);
        if (!res.ok) throw new Error('HTTP ' + res.status);
        const data = await res.json();
        const files = (data.files || []).filter(f => !(f.file_name || '').toLowerCase().includes('mmproj'));
        const proj = (data.files || []).find(f => (f.file_name || '').toLowerCase().includes('mmproj'));
        if (files.length === 0) {
          showToast(`Nenhum arquivo GGUF encontrado diretamente em ${repoId}.`, 'warning');
          return inspectRepoFiles(repoId);
        }
        const matchFile = files.find(f => f.quant_tag && quantTag && f.quant_tag.toUpperCase() === quantTag.toUpperCase())
          || files.find(f => (f.quant_tag || '').toUpperCase() === 'Q4_K_M')
          || files[0];
        return requestModelDownload(
          matchFile.download_url,
          matchFile.file_name,
          matchFile.size_bytes,
          matchFile.sha256 || '',
          repoId,
          proj ? proj.file_name : projFile,
          proj ? proj.download_url : projUrl
        );
      } catch (err) {
        console.error('Erro ao resolver arquivo HF:', err);
        showToast('Falha ao resolver arquivos no Hugging Face.', 'error');
      }
    }

    function triggerCuratedDownload(idx, repoIdOverride) {
      const select = document.getElementById(`curated-select-${idx}`);
      if (!select) {
        return inspectRepoFiles(repoIdOverride);
      }
      const opt = select.options[select.selectedIndex];
      const quantTag = opt.value || '';
      const url = opt.getAttribute('data-url') || '';
      const filename = opt.getAttribute('data-file') || '';
      const sizeBytes = parseInt(opt.getAttribute('data-size') || '0', 10);
      const sha256 = opt.getAttribute('data-sha256') || '';
      const projFile = opt.getAttribute('data-proj-file') || '';
      const projUrl = opt.getAttribute('data-proj-url') || '';

      requestCuratedVariantDownload(repoIdOverride, url, filename, sizeBytes, sha256, projFile, projUrl, quantTag);
    }

    async function inspectRepoFiles(repoId) {
      if (!repoId) return;
      const input = document.getElementById('hf-search-input');
      if (input) {
        input.value = repoId;
        input.scrollIntoView({ behavior: 'smooth', block: 'center' });
      }
      currentHfParamFilter = 'all';
      currentHfTaskFilter = 'all';
      document.querySelectorAll('#hf-param-filters .profile-pill, #hf-task-filters .profile-pill').forEach(btn => btn.classList.remove('active'));
      const allBtn = document.getElementById('btn-hf-param-all');
      if (allBtn) allBtn.classList.add('active');
      await searchHuggingFaceHub();
      setTimeout(() => {
        const idx = (currentRawHfResults || []).findIndex(r => (r.repo_id || '').toLowerCase() === repoId.toLowerCase());
        if (idx >= 0) {
          inspectHfRepo(repoId, idx);
        }
      }, 80);
    }

    // Global alias to ensure single-click activation in Hermes
    window.applyModelToHermes = function(fileName) {
      if (typeof openQuickApplyModal === 'function') {
        openQuickApplyModal(fileName, 'local_silicon', true);
      } else if (typeof setHermesMasterModel === 'function') {
        setHermesMasterModel(fileName, 'local_silicon', 'local_sovereign');
      }
    };

    async function requestModelDownload(url, filename, sizeBytes, sha256, repoId = null, projFile = '', projUrl = '') {
      try {
        const payload = {
          repo_id: repoId || filename,
          file_name: filename,
          download_url: url,
          expected_size_bytes: sizeBytes,
          expected_sha256: sha256 ? sha256 : null,
          projector_file: projFile ? projFile : null,
          projector_url: projUrl ? projUrl : null,
        };
        const res = await fetch('/api/v1/inventory/download', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(payload)
        });
        if (res.ok) {
          const msg = projFile ? 
            `Bundle VLM adicionado à fila: ${filename} + ${projFile}!` : 
            `Download de ${filename} adicionado à fila!`;
          showToast(msg, 'success');
          fetchInventoryDownloads();
        } else {
          const err = await res.text();
          showToast(`Erro ao iniciar download: ${err}`, 'error');
        }
      } catch (e) {
        showToast('Erro de conexão ao solicitar download.', 'error');
      }
    }

    // ==========================================
    // 3.2 GERENCIADOR DE DOWNLOADS RESILIENTE
    // ==========================================
    async function fetchInventoryDownloads() {
      try {
        const res = await fetch('/api/v1/inventory/downloads');
        if (res.ok) {
          const state = await res.json();
          renderDownloadsState(state);
        }
      } catch (e) {
        console.error('Erro ao buscar downloads:', e);
      }
    }

    function renderDownloadsState(state) {
      const container = document.getElementById('downloads-content-area');
      const badgeCount = document.getElementById('badge-active-downloads-count');
      if (!container) return;

      const active = state.active;
      const queue = state.queue || [];
      const totalPending = (active ? 1 : 0) + queue.length;

      if (badgeCount) {
        badgeCount.innerText = totalPending;
        badgeCount.style.display = totalPending > 0 ? 'inline-block' : 'none';
      }

      if (!active && queue.length === 0) {
        container.innerHTML = `
          <div class="u-text-center u-text-muted u-s-c89d66">
            Nenhum download ativo no momento. A fila de silício está ociosa.
          </div>
        `;
        return;
      }

      let activeHtml = '';
      if (active) {
        const pct = active.progress_pct.toFixed(1);
        const downloadedGb = (active.downloaded_bytes / (1024 ** 3)).toFixed(2);
        const totalGb = (active.total_bytes / (1024 ** 3)).toFixed(2);
        const speedMb = active.speed_bytes_sec ? (active.speed_bytes_sec / (1024 ** 2)).toFixed(2) + ' MB/s' : '--';
        const eta = active.eta_seconds ? formatEta(active.eta_seconds) : '--';
        const isPaused = active.status === 'Paused';

        activeHtml = `
          <div class="download-progress-box">
            <div class="u-d-flex u-items-center u-justify-between">
              <div>
                <strong class="u-text-cyan u-mono u-s-e1fb4b">${active.filename}</strong>
                <div class="u-text-muted u-mt-2p u-s-dbc8d1">
                  Status: <span class="u-fw-600" style="color: ${isPaused ? '#fbbf24' : '#34d399'};">${active.status}</span> &bull; Velocidade: <strong>${speedMb}</strong> &bull; ETA: <strong>${eta}</strong>
                </div>
              </div>
              <div class="u-d-flex u-gap-2">
                ${isPaused ? 
                  `<button class="btn btn-green u-s-c07599" data-lm-action="resume-download" data-dl-id="${escapeHtml(active.id)}">${uiIcon('play', 'icon-xs')} Retomar</button>` :
                  `<button class="btn u-s-c07599" data-lm-action="pause-download" data-dl-id="${escapeHtml(active.id)}">${uiIcon('pause', 'icon-xs')} Pausar</button>`
                }
                <button class="btn u-s-eaf987" data-lm-action="cancel-download" data-dl-id="${escapeHtml(active.id)}">${uiIcon('x', 'icon-xs')} Cancelar</button>
              </div>
            </div>

            <div class="download-progress-bar">
              <div class="download-progress-fill" style="width: ${pct}%;"></div>
            </div>

            <div class="u-d-flex u-justify-between u-text-muted u-mono u-s-dbc8d1">
              <span>${downloadedGb} GB / ${totalGb} GB (${pct}%)</span>
              <span>SHA-256 Incremental: <span class="u-text-emerald">Ativo</span></span>
            </div>
          </div>
        `;
      }

      let queueHtml = '';
      if (queue.length > 0) {
        queueHtml = `
          <div class="u-mt-14p">
            <div class="u-text-muted u-mono u-uppercase u-s-a2b44b">Próximos na Fila Sequencial (${queue.length}):</div>
            <div class="u-mt-6p u-d-flex u-flex-col u-gap-6p">
              ${queue.map(q => `
                <div class="u-d-flex u-justify-between u-items-center u-s-f1166c">
                  <span class="mono u-text-slate-light">${q.filename}</span>
                  <div class="u-d-flex u-gap-2 u-items-center">
                    <span class="mono u-text-muted">${(q.total_bytes / (1024**3)).toFixed(2)} GB</span>
                    <button class="btn u-s-c8911f" data-lm-action="cancel-download" data-dl-id="${escapeHtml(q.id)}">${uiIcon('x', 'icon-xs')}</button>
                  </div>
                </div>
              `).join('')}
            </div>
          </div>
        `;
      }

      container.innerHTML = activeHtml + queueHtml;
    }

    function formatEta(seconds) {
      if (seconds < 60) return `${Math.round(seconds)}s`;
      const mins = Math.floor(seconds / 60);
      const secs = Math.round(seconds % 60);
      return `${mins}m ${secs}s`;
    }

    async function pauseActiveDownload(id) {
      try {
        await fetch(`/api/v1/inventory/download/${id}/pause`, { method: 'POST' });
        showToast('Download pausado com sucesso.', 'info');
        fetchInventoryDownloads();
      } catch (e) {
        showToast('Erro ao pausar download.', 'error');
      }
    }

    async function resumeActiveDownload(id) {
      try {
        await fetch(`/api/v1/inventory/download/${id}/resume`, { method: 'POST' });
        showToast('Download retomado via HTTP Range.', 'success');
        fetchInventoryDownloads();
      } catch (e) {
        showToast('Erro ao retomar download.', 'error');
      }
    }

    async function cancelActiveDownload(id) {
      try {
        await fetch(`/api/v1/inventory/download/${id}/cancel`, { method: 'POST' });
        showToast('Download cancelado e arquivo parcial descartado.', 'info');
        fetchInventoryDownloads();
      } catch (e) {
        showToast('Erro ao cancelar download.', 'error');
      }
    }

    function disconnectDownloadsSSE() {
      if (downloadEventSource) {
        try { downloadEventSource.close(); } catch (_) {}
        downloadEventSource = null;
      }
      const sseStatus = document.getElementById('download-sse-status');
      if (sseStatus) sseStatus.innerHTML = '<span class="u-text-muted">○ Pausado</span>';
    }
    window.disconnectDownloadsSSE = disconnectDownloadsSSE;

    function connectDownloadsSSE() {
      if (window.location.search.includes('no_sse') || document.hidden) {
        return;
      }
      if (downloadEventSource && downloadEventSource.readyState !== EventSource.CLOSED) {
        return;
      }
      const sseStatus = document.getElementById('download-sse-status');
      downloadEventSource = new EventSource('/api/v1/inventory/downloads/stream');

      downloadEventSource.onopen = () => {
        if (sseStatus) sseStatus.innerHTML = '<span class="u-text-emerald">● Ativo</span>';
      };

      const handleDownloadProgress = (event) => {
        try {
          const data = JSON.parse(event.data);
          const pct = Number(data.progress_pct);
          const activeProgressFill = document.querySelector('.download-progress-fill');
          if (activeProgressFill && Number.isFinite(pct)) {
            activeProgressFill.style.width = pct.toFixed(1) + '%';
          }
          if (data.status === 'completed' || data.status === 'failed' || data.status === 'cancelled') {
            fetchInventoryDownloads();
          }
        } catch (e) {}
      };

      downloadEventSource.addEventListener('download_progress', handleDownloadProgress);
      downloadEventSource.onmessage = handleDownloadProgress;

      downloadEventSource.onerror = () => {
        if (sseStatus) sseStatus.innerHTML = '<span class="u-text-amber">○ Reconectando</span>';
      };
    }

    // ==========================================
    // 3.3 EXPLORADOR HUGGING FACE HUB (BUSCA COMBINADA + AUTOCOMPLETE)
    // ==========================================
    let currentHfParamFilter = 'all';
    let currentHfTaskFilter = 'all';
    let currentRawHfResults = [];
    let hfAutocompleteTimer = null;
    let hfAutocompleteAbortCtrl = null;

    const HF_QUICK_SUGGESTIONS = [
      { label: 'Qwen3 (Nova Geração Híbrida)', query: 'Qwen3', badge: '1.7B–8B • Sweet Spot' },
      { label: 'Qwen2.5-Coder (Cirurgia de Código)', query: 'Qwen2.5-Coder', badge: '3B–7B • Coding' },
      { label: 'DeepSeek-R1-Distill (Raciocínio CoT)', query: 'DeepSeek-R1', badge: '1.5B–8B • R1' },
      { label: 'Phi-4 Mini (Microsoft 128k)', query: 'Phi-4-mini', badge: '3.8B • Optimal VRAM' },
      { label: 'Gemma 3 IT (Google Design & Geral)', query: 'gemma-3', badge: '1B–12B • 128k' },
      { label: 'bartowski (Quantizador Imatrix Oficial)', query: 'bartowski', badge: 'Autor Elite' },
      { label: 'unsloth (Quants Dinâmicas Otimizadas)', query: 'unsloth', badge: 'Autor Elite' },
      { label: 'NousResearch / Hermes-3 (Agêntico)', query: 'Hermes-3', badge: 'Tool Calling' },
    ];

    function setHfParamFilter(param) {
      if (currentHfParamFilter === param && param !== 'all') {
        currentHfParamFilter = 'all';
      } else {
        currentHfParamFilter = param;
      }
      document.querySelectorAll('#hf-param-filters .profile-pill').forEach(btn => btn.classList.remove('active'));
      const activeBtn = document.getElementById(`btn-hf-param-${currentHfParamFilter}`);
      if (activeBtn) activeBtn.classList.add('active');

      const input = document.getElementById('hf-search-input');
      const hasText = input && input.value.trim().length > 0;
      if (currentHfParamFilter === 'all' && currentHfTaskFilter === 'all' && !hasText) {
        resetHfExplorerResultsPlaceholder();
        return;
      }
      searchHuggingFaceHub();
    }

    function setHfTaskFilter(task) {
      if (currentHfTaskFilter === task) {
        currentHfTaskFilter = 'all';
      } else {
        currentHfTaskFilter = task;
      }
      document.querySelectorAll('#hf-task-filters .profile-pill').forEach(btn => btn.classList.remove('active'));
      if (currentHfTaskFilter !== 'all') {
        const activeBtn = document.getElementById(`btn-hf-task-${currentHfTaskFilter}`);
        if (activeBtn) activeBtn.classList.add('active');
      }

      const input = document.getElementById('hf-search-input');
      const hasText = input && input.value.trim().length > 0;
      if (currentHfParamFilter === 'all' && currentHfTaskFilter === 'all' && !hasText) {
        resetHfExplorerResultsPlaceholder();
        return;
      }
      searchHuggingFaceHub();
    }

    function resetHfExplorerResultsPlaceholder() {
      currentRawHfResults = [];
      const container = document.getElementById('hf-search-results');
      if (container) {
        container.innerHTML = `
          <div class="u-text-center u-text-muted u-s-40d486">
            Selecione uma faixa de parâmetros ou tipo de tarefa acima, ou digite um termo para explorar arquivos GGUF na nuvem.
          </div>
        `;
      }
    }

    function resetHfExplorerFilters() {
      const input = document.getElementById('hf-search-input');
      if (input) input.value = '';
      currentHfParamFilter = 'all';
      currentHfTaskFilter = 'all';
      document.querySelectorAll('#hf-param-filters .profile-pill').forEach(btn => btn.classList.remove('active'));
      const allBtn = document.getElementById('btn-hf-param-all');
      if (allBtn) allBtn.classList.add('active');
      document.querySelectorAll('#hf-task-filters .profile-pill').forEach(btn => btn.classList.remove('active'));
      hideHfAutocomplete();
      resetHfExplorerResultsPlaceholder();
    }

    function hideHfAutocomplete() {
      const dd = document.getElementById('hf-autocomplete-dropdown');
      if (dd) dd.classList.add('is-hidden');
    }

    function selectHfAutocomplete(val, autoInspect = false) {
      const input = document.getElementById('hf-search-input');
      if (input) input.value = val;
      hideHfAutocomplete();
      searchHuggingFaceHub().then(() => {
        if (autoInspect && currentRawHfResults && currentRawHfResults.length > 0) {
          const idx = currentRawHfResults.findIndex(r => (r.repo_id || '').toLowerCase() === val.toLowerCase());
          if (idx >= 0) inspectHfRepo(val, idx);
        }
      });
    }

    function renderHfAutocompleteItems(term, liveItems = [], isLoading = false) {
      const dd = document.getElementById('hf-autocomplete-dropdown');
      if (!dd) return;
      const lower = (term || '').toLowerCase();
      const quickMatches = HF_QUICK_SUGGESTIONS.filter(s =>
        !lower || s.label.toLowerCase().includes(lower) || s.query.toLowerCase().includes(lower)
      ).slice(0, lower ? 3 : 6);

      let html = '';
      if (quickMatches.length > 0) {
        html += `<div class="hf-ac-section-title">Famílias &amp; Autores Recomendados</div>`;
        html += quickMatches.map(s => `
          <div class="hf-ac-item" data-lm-action="hf-autocomplete" data-query="${escapeHtml(s.query)}" data-is-direct="false">
            <div class="u-d-flex u-items-center u-gap-2">
              <span class="u-text-cyan">${uiIcon('sparkles', 'icon-xs')}</span>
              <span class="u-text-white u-fw-600">${escapeHtml(s.label)}</span>
            </div>
            <span class="badge u-text-muted u-s-1ee417">${escapeHtml(s.badge)}</span>
          </div>
        `).join('');
      }

      if (lower.length >= 2) {
        html += `<div class="hf-ac-section-title">Repositórios GGUF ao Vivo (Hugging Face)</div>`;
        if (isLoading && liveItems.length === 0) {
          html += `<div class="u-text-cyan u-p-2 u-s-dbc8d1"><span class="spin-icon u-d-inline-block u-s-d1cc57">${uiIcon('refresh', 'icon-xs')}</span> Buscando "${escapeHtml(term)}"...</div>`;
        } else if (liveItems.length === 0) {
          html += `<div class="u-text-muted u-p-2 u-s-dbc8d1">Pressione Enter para pesquisa completa por "${escapeHtml(term)}".</div>`;
        } else {
          html += liveItems.map(r => {
            const fit = r.hardware_fit || 'PartialCpuOffload';
            const fitCls = fit === 'OptimalVram' ? 'optimal' : (fit === 'PartialCpuOffload' ? 'offload' : 'incompatible');
            const fitTxt = fit === 'OptimalVram' ? '100% VRAM' : (fit === 'PartialCpuOffload' ? 'CPU Offload' : 'Pesado');
            const tpsTxt = r.estimated_tps ? `~${Number(r.estimated_tps).toFixed(0)} tps` : '';
            const paramB = r.parameter_count ? (r.parameter_count >= 1e9 ? `${(r.parameter_count / 1e9).toFixed(1).replace('.0', '')}B` : `${Math.round(r.parameter_count / 1e6)}M`) : 'GGUF';
            return `
              <div class="hf-ac-item" data-lm-action="hf-autocomplete" data-query="${escapeHtml(r.repo_id)}" data-is-direct="true">
                <div class="u-overflow-hidden">
                  <div class="mono u-text-white u-fw-600" style="font-size:0.78rem; text-overflow:ellipsis; overflow:hidden; white-space:nowrap;">${escapeHtml(r.repo_id)}</div>
                  <div class="u-text-muted" style="font-size:0.7rem;">
                    ${paramB} ${tpsTxt ? '&bull; ' + tpsTxt : ''} &bull; ${Number(r.downloads || 0).toLocaleString()} downloads
                  </div>
                </div>
                <span class="fit-badge ${fitCls}" style="flex-shrink:0;">${fitTxt}</span>
              </div>
            `;
          }).join('');
        }
      }

      if (!html) {
        dd.classList.add('is-hidden');
        return;
      }
      dd.innerHTML = html;
      dd.classList.remove('is-hidden');
    }

    function onHfSearchInputKeyup(event) {
      const input = document.getElementById('hf-search-input');
      if (!input) return;
      const term = input.value.trim();

      renderHfAutocompleteItems(term, [], term.length >= 2);
      if (hfAutocompleteTimer) clearTimeout(hfAutocompleteTimer);
      if (term.length < 2) return;

      hfAutocompleteTimer = setTimeout(async () => {
        try {
          if (hfAutocompleteAbortCtrl) hfAutocompleteAbortCtrl.abort();
          hfAutocompleteAbortCtrl = new AbortController();
          const res = await fetch(`/api/v1/inventory/search?q=${encodeURIComponent(term)}&autocomplete=true&limit=6`, {
            signal: hfAutocompleteAbortCtrl.signal
          });
          if (res.ok) {
            const data = await res.json();
            if (document.activeElement === input || term === input.value.trim()) {
              renderHfAutocompleteItems(term, data.results || [], false);
            }
          }
        } catch (err) {
          if (err.name !== 'AbortError') {
            renderHfAutocompleteItems(term, [], false);
          }
        }
      }, 250);
    }

    document.addEventListener('click', (e) => {
      const wrap = document.querySelector('.hf-autocomplete-wrap');
      if (wrap && !wrap.contains(e.target)) {
        hideHfAutocomplete();
      }
    });

    function updateDynamicParamFitPills(hw) {
      const safeVramGb = hw && hw.vram_safe_usable_mb ? (hw.vram_safe_usable_mb / 1024) : ((window.soulsTelemetryState && window.soulsTelemetryState.vramLimitMb) ? (window.soulsTelemetryState.vramLimitMb / 1024) : 4.0);
      const gpuName = hw && hw.gpu_name ? hw.gpu_name : 'dGPU';
      const legend = document.getElementById('hf-vram-fit-legend');
      if (legend) {
        legend.innerHTML = `(${uiIcon('check-circle', 'icon-xs')} Cabem na ${gpuName.includes('RTX') ? gpuName : 'GPU ' + gpuName})`;
      }

      const fitGpuBtn = document.getElementById('btn-hf-param-fit_gpu');
      if (fitGpuBtn) {
        fitGpuBtn.style.borderColor = 'rgba(16, 185, 129, 0.5)';
        fitGpuBtn.style.color = '#34d399';
        fitGpuBtn.title = `Filtrar modelos que rodam 100% na VRAM da ${gpuName} (~${safeVramGb.toFixed(1)} GB úteis)`;
      }

      const paramPillSizes = [
        { id: 'btn-hf-param-sub1b', size: 0.5 },
        { id: 'btn-hf-param-1b', size: 1.5 },
        { id: 'btn-hf-param-2b', size: 2.5 },
        { id: 'btn-hf-param-3b', size: 3.5 },
        { id: 'btn-hf-param-4b', size: 4.5 },
        { id: 'btn-hf-param-5b', size: 5.5 },
        { id: 'btn-hf-param-6b', size: 6.5 },
        { id: 'btn-hf-param-7b', size: 7.5 },
        { id: 'btn-hf-param-8b', size: 8.5 },
        { id: 'btn-hf-param-9b', size: 9.5 },
        { id: 'btn-hf-param-10b_12b', size: 11.0 },
        { id: 'btn-hf-param-14b', size: 14.0 },
        { id: 'btn-hf-param-32b', size: 32.0 },
        { id: 'btn-hf-param-70b_plus', size: 70.0 }
      ];

      paramPillSizes.forEach(item => {
        const btn = document.getElementById(item.id);
        if (!btn) return;
        const estVram = item.size * 0.65;
        if (estVram + 0.8 <= safeVramGb * 0.75) {
          btn.style.borderColor = 'rgba(16, 185, 129, 0.45)';
          btn.style.color = '#34d399';
          btn.title = `Cabe com 100% de folga na VRAM da ${gpuName} (~${estVram.toFixed(1)} GB VRAM)`;
        } else if (estVram + 0.5 <= safeVramGb) {
          btn.style.borderColor = 'rgba(6, 182, 212, 0.45)';
          btn.style.color = 'var(--cyan)';
          btn.title = `Cabe no teto da VRAM da ${gpuName} (~${estVram.toFixed(1)} GB VRAM)`;
        } else {
          btn.style.borderColor = 'var(--border-subtle)';
          btn.style.color = 'var(--text-muted)';
          btn.title = `Demanda CPU Host RAM (~${estVram.toFixed(1)} GB de pesos Q4; excede ${safeVramGb.toFixed(1)} GB de VRAM útil)`;
        }
      });
    }

    function parseRepoModelDetails(repoId, tags = []) {
      if (!repoId) return { total_b: null, active_b: null, is_moe: false, fit_label: 'Formato GGUF', fit_class: 'default', specialties: [] };
      const r = repoId.toLowerCase();
      const tagsStr = (Array.isArray(tags) ? tags.join(' ') : '').toLowerCase();

      let total_b = null;
      let active_b = null;
      let is_moe = false;
      let fit_label = 'Formato GGUF (Ver Arquivos)';
      let fit_class = 'default';

      const moeMatch = r.match(/(\d+(?:\.\d+)?)\s*b\s*[-_]a(\d+(?:\.\d+)?)\s*b/i);
      if (moeMatch) {
        total_b = parseFloat(moeMatch[1]);
        active_b = parseFloat(moeMatch[2]);
        is_moe = true;
        fit_label = total_b <= 35 ? `MoE ${total_b}B (${active_b}B Ativos) • CPU RAM` : `Datacenter Only (>${total_b}B MoE)`;
        fit_class = total_b <= 35 ? 'offload' : 'incompatible';
      } else if (r.match(/(\d+)\s*x\s*(\d+(?:\.\d+)?)\s*b/i)) {
        const mx = r.match(/(\d+)\s*x\s*(\d+(?:\.\d+)?)\s*b/i);
        const experts = parseInt(mx[1], 10);
        const size = parseFloat(mx[2]);
        total_b = experts * size;
        active_b = size;
        is_moe = true;
        fit_label = total_b <= 45 ? `MoE ${experts}x${size}B (~${total_b}B) • CPU RAM` : `Datacenter Only (>${total_b}B MoE)`;
        fit_class = total_b <= 45 ? 'offload' : 'incompatible';
      } else if (r.match(/(?:^|[^0-9a-z])(\d+)\s*m(?:[^0-9a-z]|$)/i)) {
        const m = r.match(/(?:^|[^0-9a-z])(\d+)\s*m(?:[^0-9a-z]|$)/i);
        total_b = parseInt(m[1], 10) / 1000.0;
        active_b = total_b;
        fit_label = 'Ultra-Leve (<1B • 100% VRAM)';
        fit_class = 'optimal';
      } else {
        const bMatches = [...r.matchAll(/(?:^|[^0-9a-z])(\d+(?:\.\d+)?)\s*b(?:[^0-9a-z]|$)/gi)];
        if (bMatches && bMatches.length > 0) {
          const bValues = bMatches.map(m => parseFloat(m[1])).filter(v => !isNaN(v) && v > 0);
          if (bValues.length > 0) {
            total_b = Math.max(...bValues);
            active_b = total_b;
            if (total_b <= 4.5) {
              fit_label = `Sweet Spot dGPU (100% VRAM • ${total_b}B)`;
              fit_class = 'optimal';
            } else if (total_b <= 8.5) {
              fit_label = `Teto Seguro dGPU (Q4_K_M • ${total_b}B)`;
              fit_class = 'tight';
            } else if (total_b <= 35.0) {
              fit_label = `Modo CPU Host RAM (${total_b}B)`;
              fit_class = 'offload';
            } else {
              fit_label = `Datacenter Only (>${total_b}B)`;
              fit_class = 'incompatible';
            }
          }
        } else if (r.includes('phi-4-mini') || r.includes('phi-3.5-mini')) {
          total_b = 3.8;
          active_b = 3.8;
          fit_label = 'Sweet Spot dGPU (100% VRAM • 3.8B)';
          fit_class = 'optimal';
        }
      }

      const specialties = [];
      if (r.includes('code') || r.includes('coder') || tagsStr.includes('code') || tagsStr.includes('coder')) {
        specialties.push({ icon: 'code', label: 'Coding', color: '#c084fc', bg: 'rgba(168, 85, 247, 0.15)', border: 'rgba(168, 85, 247, 0.3)' });
      }
      if (r.includes('vision') || r.includes('vlm') || r.includes('-vl') || r.includes('multimodal') || tagsStr.includes('image') || tagsStr.includes('vision')) {
        specialties.push({ icon: 'eye', label: 'Vision/VLM', color: '#fb7185', bg: 'rgba(244, 63, 94, 0.15)', border: 'rgba(244, 63, 94, 0.3)' });
      }
      if (r.includes('r1') || r.includes('reasoning') || r.includes('think') || r.includes('cot') || tagsStr.includes('reasoning')) {
        specialties.push({ icon: 'brain', label: 'Reasoning', color: '#818cf8', bg: 'rgba(99, 102, 241, 0.15)', border: 'rgba(99, 102, 241, 0.3)' });
      }
      if (r.includes('agent') || r.includes('tool') || r.includes('hermes') || r.includes('xlam') || tagsStr.includes('function-calling')) {
        specialties.push({ icon: 'bot', label: 'Agentic', color: '#38bdf8', bg: 'rgba(6, 182, 212, 0.15)', border: 'rgba(6, 182, 212, 0.3)' });
      }

      return { total_b, active_b, is_moe, fit_label, fit_class, specialties };
    }

    async function searchHuggingFaceHub() {
      const input = document.getElementById('hf-search-input');
      const resultsContainer = document.getElementById('hf-search-results');
      if (!input || !resultsContainer) return;

      const query = input.value.trim();
      if (!query && currentHfParamFilter === 'all' && currentHfTaskFilter === 'all') {
        showToast('Digite um termo ou selecione um filtro acima para pesquisar.', 'info');
        return;
      }

      resultsContainer.innerHTML = `<div class="u-text-cyan u-text-center u-s-a2a79e"><span class="spin-icon u-d-inline-block u-s-d1cc57">${uiIcon('refresh', 'icon-xs')}</span> Consultando repositórios GGUF combinados no Hugging Face...</div>`;

      try {
        const params = new URLSearchParams();
        if (query) params.set('query', query);
        params.set('param_filter', currentHfParamFilter);
        params.set('task_filter', currentHfTaskFilter);
        params.set('limit', '30');

        const res = await fetch(`/api/v1/inventory/search?${params.toString()}`);
        if (res.ok) {
          const data = await res.json();
          currentRawHfResults = data.results || [];
          renderHfSearchResults(currentRawHfResults);
        } else {
          resultsContainer.innerHTML = '<div class="u-text-red u-text-center u-s-872b66">Erro ao consultar repositórios no Hugging Face. Verifique a conexão com a internet.</div>';
        }
      } catch (e) {
        resultsContainer.innerHTML = '<div class="u-text-red u-text-center u-s-872b66">Falha de rede ao conectar com a API do Hugging Face.</div>';
      }
    }

    function renderHfSearchResults(repos) {
      const container = document.getElementById('hf-search-results');
      if (!container) return;

      if (!repos || repos.length === 0) {
        const paramPill = document.querySelector('#hf-param-filters .profile-pill.active')?.innerText || currentHfParamFilter;
        const taskPill = document.querySelector('#hf-task-filters .profile-pill.active')?.innerText;
        const activeFilterDesc = [paramPill !== 'Todos' ? paramPill : '', taskPill || ''].filter(Boolean).join(' • ');
        container.innerHTML = `
          <div class="u-text-center u-text-muted u-s-cc6502">
            <div class="u-mb-6p u-s-c2d8f9">${uiIcon('search', 'icon-md')}</div>
            <div class="u-text-slate u-fw-600 u-s-604fde">Nenhum repositório GGUF encontrado${activeFilterDesc ? ` para "${escapeHtml(activeFilterDesc)}"` : ''}.</div>
            <div class="u-mt-3 u-d-flex u-gap-2 u-justify-center">
              <button class="btn btn-cyan u-s-918d92" onclick="resetHfExplorerFilters()">
                Limpar Filtros e Recomeçar
              </button>
            </div>
          </div>
        `;
        return;
      }

      container.innerHTML = repos.map((r, i) => {
        const d = parseRepoModelDetails(r.repo_id, r.tags || []);
        const backendFit = r.hardware_fit;
        const fitBadge = backendFit
          ? getFitBadgeHtml(backendFit)
          : `<span class="fit-badge ${d.fit_class}" title="${d.fit_label}">${d.fit_label}</span>`;

        const paramCount = r.parameter_count || (d.total_b ? d.total_b * 1e9 : 0);
        const paramBadge = paramCount > 0
          ? `<span class="badge u-text-muted u-s-1ee417">${paramCount >= 1e9 ? (paramCount / 1e9).toFixed(1).replace('.0', '') + 'B' : Math.round(paramCount / 1e6) + 'M'}</span>`
          : '';
        const tpsBadge = r.estimated_tps
          ? `<span class="badge u-text-emerald u-s-3fefe0">~${Number(r.estimated_tps).toFixed(0)} tok/s</span>`
          : '';

        const specialtyBadges = (d.specialties || []).map(s => `
          <span class="badge u-s-7f12b7" style="background: ${s.bg}; color: ${s.color}; border: 1px solid ${s.border};">
            ${uiIcon(s.icon, 'icon-xs')} ${s.label}
          </span>
        `).join('');

        return `
          <div class="hf-repo-item u-mb-10p u-s-5d32a8" id="hf-repo-${i}">
            <div class="u-flex-1">
              <div class="u-d-flex u-items-center u-gap-2 u-flex-wrap">
                <span class="u-fw-700 u-text-white u-mono u-s-13ccaf">
                  ${escapeHtml(r.repo_id)}
                </span>
                ${fitBadge}
                ${paramBadge}
                ${tpsBadge}
                ${r.is_downloaded ? '<span class="badge u-text-emerald u-fw-700 u-s-3e3280">' + uiIcon('check', 'icon-xs') + ' Instalado</span>' : ''}
                ${specialtyBadges}
              </div>
              <div class="u-text-muted u-mt-6p u-mono u-s-6444dd">
                ${uiIcon('users', 'icon-xs')} Autor: <strong class="u-text-slate">${escapeHtml(r.author || '--')}</strong> &bull; ${uiIcon('download', 'icon-xs')} Downloads: <strong class="u-text-cyan">${(r.downloads || 0).toLocaleString()}</strong> &bull; ${uiIcon('sparkles', 'icon-xs')} Likes: <strong class="u-s-23cce7">${(r.likes || 0).toLocaleString()}</strong>
              </div>
            </div>
            <div>
              <button class="btn btn-cyan u-fw-600 u-s-205356" data-lm-action="inspect-hf-repo" data-repo="${escapeHtml(r.repo_id)}" data-idx="${i}">
                ${uiIcon('folder', 'icon-sm')} Ver Arquivos GGUF
              </button>
            </div>
          </div>
          <div class="is-hidden" id="hf-repo-files-${i}"></div>
        `;
      }).join('');
    }

    async function inspectHfRepo(repoId, idx) {
      const container = document.getElementById(`hf-repo-files-${idx}`);
      if (!container) return;

      if (container.style.display === 'block') {
        container.style.display = 'none';
        return;
      }

      container.style.display = 'block';
      container.innerHTML = '<div class="u-text-muted u-s-8d2332">Carregando arquivos GGUF e hashes SHA-256 reais do repositório...</div>';

      try {
        const res = await fetch(`/api/v1/inventory/repo-files?repo_id=${encodeURIComponent(repoId)}`);
        if (res.ok) {
          const data = await res.json();
          const files = data.files || [];
          if (files.length === 0) {
            container.innerHTML = '<div class="u-text-muted u-s-8d2332">Nenhum arquivo .gguf encontrado na raiz deste repositório.</div>';
            return;
          }
          const proj = files.find(f => (f.file_name || '').toLowerCase().includes('mmproj'));

          container.innerHTML = `
            <div class="hf-files-container">
              <div class="u-text-muted u-mono u-mb-2 u-uppercase u-s-cb8a8e">Arquivos GGUF Disponíveis (${files.length}):</div>
              <div class="u-d-flex u-flex-col u-gap-6p">
                ${files.map(f => {
                  const sizeGb = f.size_gb ? f.size_gb.toFixed(2) : (f.size_bytes / (1024 ** 3)).toFixed(2);
                  const fileName = f.file_name || f.filename;
                  const fitBadge = getFitBadgeHtml(f.hardware_fit);
                  const matched = f.is_installed ? { realFileName: f.installed_file_name || fileName } : findInstalledModelMatch(fileName, repoId, '', f.quant_tag);
                  const isDown = Boolean(f.is_installed || matched);
                  const activeFile = (matched && matched.realFileName) ? matched.realFileName : fileName;
                  const estTps = f.estimated_tps ? `&bull; Vel: <strong class="u-text-emerald">~${Number(f.estimated_tps).toFixed(0)} tps</strong>` : '';
                  const isMmproj = fileName.toLowerCase().includes('mmproj');

                  return `
                    <div class="u-d-flex u-justify-between u-items-center u-s-659226">
                      <div>
                        <div class="u-d-flex u-items-center u-gap-2 u-flex-wrap">
                          <span class="mono u-fw-600 u-text-white u-s-22b62c">${escapeHtml(fileName)}</span>
                          ${isDown ? '<span class="badge u-text-emerald u-fw-700 u-s-4a274a">' + uiIcon('check-circle', 'icon-xs') + ' Já Instalado no Silício</span>' : ''}
                          ${fitBadge}
                        </div>
                        <div class="u-text-muted u-mt-2p u-s-923ef2">
                          Quant: <strong class="u-text-cyan">${escapeHtml(f.quant_tag || '--')}</strong> &bull; Tamanho: <strong class="u-text-white">${sizeGb} GB</strong> ${estTps} ${f.sha256 ? '&bull; LFS SHA-256 verificado' : ''}
                        </div>
                      </div>
                      <div>
                        ${isDown ? `
                          <div class="u-d-flex u-gap-1">
                            ${!isMmproj ? `
                              <button class="btn btn-green u-s-513c8c" data-lm-action="quick-apply" data-model-id="${escapeHtml(activeFile)}" title="Definir no Hermes Agent">
                                ${uiIcon('zap', 'icon-sm')} Usar
                              </button>
                              <button class="btn btn-cyan u-s-44e27c" data-lm-action="test-arena" data-model-id="${escapeHtml(activeFile)}" title="Testar na Local Silicon Arena">
                                ${uiIcon('trophy', 'icon-sm')}
                              </button>
                            ` : ''}
                            <button class="btn u-s-44e27c" title="Baixar novamente"
                                    data-lm-action="model-download"
                                    data-url="${escapeHtml(f.download_url)}"
                                    data-file="${escapeHtml(fileName)}"
                                    data-size="${f.size_bytes}"
                                    data-sha="${escapeHtml(f.sha256 || '')}"
                                    data-repo="${escapeHtml(repoId)}">
                              ${uiIcon('refresh', 'icon-sm')}
                            </button>
                          </div>
                        ` : `
                          <button class="btn btn-cyan u-s-a20e80"
                                  data-lm-action="model-download"
                                  data-url="${escapeHtml(f.download_url)}"
                                  data-file="${escapeHtml(fileName)}"
                                  data-size="${f.size_bytes}"
                                  data-sha="${escapeHtml(f.sha256 || '')}"
                                  data-repo="${escapeHtml(repoId)}"
                                  data-proj-file="${escapeHtml(!isMmproj && proj ? proj.file_name : '')}"
                                  data-proj-url="${escapeHtml(!isMmproj && proj ? proj.download_url : '')}">
                            ${uiIcon('download', 'icon-sm')} Baixar${!isMmproj && proj ? ' + VLM' : ''}
                          </button>
                        `}
                      </div>
                    </div>
                  `;
                }).join('')}
              </div>
            </div>
          `;
        } else {
          container.innerHTML = '<div class="u-text-red u-s-8d2332">Falha ao listar arquivos GGUF.</div>';
        }
      } catch (e) {
        container.innerHTML = '<div class="u-text-red u-s-8d2332">Erro de conexão.</div>';
      }
    }

    if (!window.__localModelsDelegated) {
      window.__localModelsDelegated = true;
      document.addEventListener('click', (ev) => {
        const target = ev.target && ev.target.closest ? ev.target.closest('[data-lm-action]') : null;
        if (!target) return;
        const action = target.getAttribute('data-lm-action');
        if (action === 'select-gateway') {
          selectQuickApplyGateway(target.getAttribute('data-gw-id') || '');
        } else if (action === 'save-modal-api-key') {
          saveModalInlineApiKey(target.getAttribute('data-env-key') || '');
        } else if (action === 'test-arena') {
          testModelInArena(target.getAttribute('data-model-id') || '');
        } else if (action === 'quick-apply') {
          openQuickApplyModal(target.getAttribute('data-model-id') || '', 'local_silicon', true);
        } else if (action === 'delete-local') {
          deletePhysicalLocalModel(
            target.getAttribute('data-file-name') || '',
            target.getAttribute('data-display-name') || ''
          );
        } else if (action === 'scroll-skill') {
          scrollToSkillInCatalog(target.getAttribute('data-skill-name') || '');
        } else if (action === 'curated-variant-download') {
          requestCuratedVariantDownload(
            target.getAttribute('data-repo') || '',
            target.getAttribute('data-url') || '',
            target.getAttribute('data-file') || '',
            Number(target.getAttribute('data-size') || '0'),
            target.getAttribute('data-sha') || '',
            target.getAttribute('data-proj-file') || '',
            target.getAttribute('data-proj-url') || '',
            target.getAttribute('data-quant') || ''
          );
        } else if (action === 'inspect-repo-files') {
          inspectRepoFiles(target.getAttribute('data-repo') || '');
        } else if (action === 'curated-download') {
          triggerCuratedDownload(
            Number(target.getAttribute('data-idx') || '0'),
            target.getAttribute('data-repo') || ''
          );
        } else if (action === 'resume-download') {
          resumeActiveDownload(target.getAttribute('data-dl-id') || '');
        } else if (action === 'pause-download') {
          pauseActiveDownload(target.getAttribute('data-dl-id') || '');
        } else if (action === 'cancel-download') {
          cancelActiveDownload(target.getAttribute('data-dl-id') || '');
        } else if (action === 'hf-autocomplete') {
          selectHfAutocomplete(
            target.getAttribute('data-query') || '',
            target.getAttribute('data-is-direct') === 'true'
          );
        } else if (action === 'inspect-hf-repo') {
          inspectHfRepo(
            target.getAttribute('data-repo') || '',
            Number(target.getAttribute('data-idx') || '0')
          );
        } else if (action === 'model-download') {
          const pf = target.getAttribute('data-proj-file');
          const pu = target.getAttribute('data-proj-url');
          if (pf !== null || pu !== null) {
            requestModelDownload(
              target.getAttribute('data-url') || '',
              target.getAttribute('data-file') || '',
              Number(target.getAttribute('data-size') || '0'),
              target.getAttribute('data-sha') || '',
              target.getAttribute('data-repo') || '',
              pf || '',
              pu || ''
            );
          } else {
            requestModelDownload(
              target.getAttribute('data-url') || '',
              target.getAttribute('data-file') || '',
              Number(target.getAttribute('data-size') || '0'),
              target.getAttribute('data-sha') || '',
              target.getAttribute('data-repo') || ''
            );
          }
        }
      });
      document.addEventListener('change', (ev) => {
        const target = ev.target && ev.target.closest ? ev.target.closest('[data-lm-change]') : null;
        if (!target) return;
        if (target.getAttribute('data-lm-change') === 'curated-quant') {
          onCuratedQuantChange(Number(target.getAttribute('data-idx') || '0'));
        }
      });
    }

