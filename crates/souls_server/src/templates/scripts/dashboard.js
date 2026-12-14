    // ESTADO GLOBAL DA APLICAÇÃO
    let activePreset = 'balanced';
    let currentProfile = 'executive';
    let cloudChampionsData = [];
    let currentCloudProviderFilter = 'nous';
    let cachedCloudRankedModels = [];
    window.cachedHermesCustoms = null;
    window.cachedHermesFinops = null;
    window.currentHermesMasterModel = 'deepseek/deepseek-chat';
    window.currentHermesMasterProvider = 'nous';

    // HELPER CANÔNICO DE ÍCONES VETORIAIS SVG DUOTONE (v0.9.1-B)
    const EMOJI_TO_ICON_MAP = {
      '\u{26A0}\u{FE0F}': 'alert-triangle', '\u{26A0}': 'alert-triangle', '\u{2705}': 'check-circle', '\u{274C}': 'x-circle', 'ℹ\u{FE0F}': 'info',
      '\u{270F}\u{FE0F}': 'edit', '\u{270F}': 'edit', '\u{1F5D1}\u{FE0F}': 'trash', '\u{1F5D1}': 'trash', '\u{1F504}': 'refresh', '\u{26A1}': 'zap',
      '\u{1F9E0}': 'brain', '\u{1F6E1}\u{FE0F}': 'shield', '\u{1F6E1}': 'shield', '\u{2728}': 'sparkles', '\u{1F50D}': 'search', '\u{1F50E}': 'search',
      '\u{1F916}': 'bot', '\u{1F4BE}': 'database', '\u{1F4BB}': 'terminal', '\u{1F3AF}': 'target', '\u{1F4E6}': 'archive',
      '\u{1F4A1}': 'lightbulb', '\u{1F441}\u{FE0F}': 'eye', '\u{1F441}': 'eye', '\u{1F451}': 'crown', '\u{2699}\u{FE0F}': 'settings', '\u{2699}': 'settings',
      '\u{1F680}': 'rocket', '\u{1F4CB}': 'list', '\u{1F512}': 'lock', '⏳': 'clock', '\u{1F310}': 'globe', '⏱\u{FE0F}': 'clock', '⏱': 'clock',
      '\u{1F9E9}': 'puzzle', '\u{1F500}': 'git-branch', '\u{1F50C}': 'plug', '\u{1F4C8}': 'trending-up', '\u{1F4C9}': 'trending-down',
      '\u{1F3AD}': 'masks', '\u{2696}\u{FE0F}': 'scale', '\u{1F48E}': 'sparkles', '\u{1F3A8}': 'palette', '\u{1F4C4}': 'file-text',
      '⏸\u{FE0F}': 'pause', '⏸': 'pause', '\u{1FA7A}': 'stethoscope', '\u{1F4DD}': 'edit', '\u{1F3DF}\u{FE0F}': 'trophy', '\u{1F4B0}': 'dollar',
      '\u{1F4D1}': 'file-text', '\u{1F3AE}': 'gamepad', '\u{1F4DA}': 'book', '\u{1F321}\u{FE0F}': 'thermometer', '\u{1F321}': 'thermometer',
      '\u{1F4CA}': 'bar-chart', '⏪': 'history', '\u{1F9EC}': 'dna', '\u{1F9ED}': 'compass', '\u{1F4E5}': 'inbox', '\u{1F9EA}': 'flask',
      '\u{1F578}\u{FE0F}': 'network', '\u{1F3C6}': 'trophy', '\u{2795}': 'plus', '\u{1F52C}': 'microscope', '\u{1F3DB}\u{FE0F}': 'layers', '\u{1F4D6}': 'book',
      '\u{1F4DC}': 'file-text', '\u{1F9F0}': 'wrench', '⏹\u{FE0F}': 'square', '▶\u{FE0F}': 'play', '\u{1F6D1}': 'x-circle',
      '\u{1F4D3}': 'book', '\u{1F4CC}': 'pin', '\u{2601}\u{FE0F}': 'cloud', '\u{1F39B}\u{FE0F}': 'sliders', '\u{1F914}': 'brain', '\u{1F6E0}\u{FE0F}': 'wrench',
      '\u{1F5A5}\u{FE0F}': 'cpu', '\u{1F9F9}': 'refresh', '\u{1F31F}': 'sparkles', '\u{1F4C2}': 'folder', '\u{1F30D}': 'globe', '\u{1F517}': 'link',
      '\u{1F525}': 'flame', '\u{1F527}': 'wrench', '\u{1F3F7}\u{FE0F}': 'tag', '\u{1F4CD}': 'pin', '\u{1F9EE}': 'cpu', '\u{1F4A5}': 'zap',
      '\u{1F4E1}': 'radio', '\u{1F552}': 'clock', '\u{1F511}': 'key', '\u{1F3AC}': 'play', '\u{1F399}\u{FE0F}': 'mic', '\u{1F464}': 'users',
      '\u{1F33F}': 'seedling', '\u{1F331}': 'seedling', '\u{1F4AC}': 'message-square', '\u{1F91D}': 'users', '\u{267B}\u{FE0F}': 'refresh',
      '\u{1FA90}': 'globe', '\u{1F4C5}': 'calendar', '\u{2702}\u{FE0F}': 'scissors', '\u{1F4C1}': 'folder', '\u{2753}': 'info', '\u{1F4B8}': 'dollar'
    };

    function uiIcon(name, cls = 'icon-sm') {
      const resolved = EMOJI_TO_ICON_MAP[name] || name || 'info';
      return `<svg class="ui-icon ${cls}" aria-hidden="true"><use href="#icon-${resolved}"></use></svg>`;
    }
    window.uiIcon = uiIcon;

    // SLIDERS COM FEEDBACK TÁTIL & SNAP MAGNÉTICO AO DEFAULT
    function initSlidersMagneticSnap() {
      document.querySelectorAll('input[type="range"][data-default]').forEach(slider => {
        const defVal = parseFloat(slider.getAttribute('data-default'));
        const snapDelta = parseFloat(slider.getAttribute('data-snap-delta')) || ((parseFloat(slider.max) - parseFloat(slider.min)) * 0.04);
        const tick = document.querySelector(`.slider-default-tick[data-slider="${slider.id}"]`);
        
        const updateTickStyle = (val) => {
          const isDef = Math.abs(val - defVal) <= 0.001;
          if (tick) {
            if (isDef) {
              tick.classList.add('at-default');
            } else {
              tick.classList.remove('at-default');
            }
          }
          const badge = slider.closest('.setting-item')?.querySelector('.range-val-badge .default-indicator');
          if (badge) {
            badge.style.display = isDef ? 'inline' : 'none';
          }
        };

        slider.addEventListener('input', () => {
          let cur = parseFloat(slider.value);
          if (Math.abs(cur - defVal) <= snapDelta) {
            slider.value = defVal;
            cur = defVal;
          }
          updateTickStyle(cur);
        });

        if (tick) {
          tick.addEventListener('click', () => {
            slider.value = defVal;
            slider.dispatchEvent(new Event('input', { bubbles: true }));
            updateTickStyle(defVal);
          });
        }
        updateTickStyle(parseFloat(slider.value));
      });
    }

    // NAVEGAÇÃO ENTRE ABAS: movida para scripts/core_nav.js (v0.9.8 Etapa 0)

    // FEEDBACK VISUAL (TOAST DESDUPLICADO & AUTO-STACK)
    function showToast(msg, type = "success") {
      const c = document.getElementById('toast-container');
      if (!c) return;

      // Normalização de cores e tipos
      if (type === 'green') type = 'success';
      if (type === 'red') type = 'error';
      if (!['success', 'warning', 'error', 'info'].includes(type)) {
        type = 'info';
      }

      // Evita duplicação empilhando mensagens idênticas
      const existing = Array.from(c.querySelectorAll('.toast'));
      const duplicate = existing.find(t => t.dataset.msg === msg);
      if (duplicate) {
        duplicate.style.animation = 'none';
        void duplicate.offsetWidth;
        duplicate.style.animation = 'slideIn 0.25s ease-out';
        return;
      }

      // Limita a 2 notificações ativas para nunca cobrir a tela
      while (c.children.length >= 2) {
        c.firstElementChild.remove();
      }

      const el = document.createElement('div');
      el.className = 'toast ' + type;
      el.dataset.msg = msg;

      const icons = {
        success: uiIcon('check-circle', 'icon-md'),
        warning: uiIcon('alert-triangle', 'icon-md'),
        error: uiIcon('x-circle', 'icon-md'),
        info: uiIcon('info', 'icon-md')
      };
      const icon = icons[type] || uiIcon('info', 'icon-md');

      el.innerHTML = `
        <div class="toast-body-row">
          <span class="toast-icon-wrap">${icon}</span>
          <div class="toast-msg-text"></div>
        </div>
        <button class="toast-close-btn" title="Fechar aviso">${uiIcon('x', 'icon-xs')}</button>
        <span class="toast-progress-bar" aria-hidden="true"></span>
      `;
      const msgTextEl = el.querySelector('.toast-msg-text');
      if (msgTextEl) msgTextEl.textContent = String(msg ?? '');

      let timer = null;
      let remaining = 4000;
      let startedAt = Date.now();
      const removeToast = () => {
        if (timer) clearTimeout(timer);
        el.style.opacity = '0';
        el.style.transform = 'translateY(12px)';
        setTimeout(() => el.remove(), 220);
      };
      const startTimer = () => {
        startedAt = Date.now();
        timer = setTimeout(removeToast, remaining);
      };

      el.addEventListener('mouseenter', () => {
        if (timer) {
          clearTimeout(timer);
          timer = null;
          remaining = Math.max(400, remaining - (Date.now() - startedAt));
        }
      });
      el.addEventListener('mouseleave', () => {
        if (!timer) startTimer();
      });

      const closeBtn = el.querySelector('.toast-close-btn');
      if (closeBtn) {
        closeBtn.onclick = (e) => {
          e.stopPropagation();
          removeToast();
        };
      }
      el.onclick = removeToast;

      c.appendChild(el);
      startTimer();
    }

    // MODAL DIALOGS UNIVERSAIS (SUBSTITUIÇÃO DE ALERT, CONFIRM E PROMPT)
    let _activeConfirmResolver = null;
    let _activePromptResolver = null;

    function appConfirm(message, options = {}) {
      return new Promise((resolve) => {
        const modal = document.getElementById('modal-confirm-dialog');
        const titleEl = document.getElementById('confirm-dialog-title');
        const iconEl = document.getElementById('confirm-dialog-icon');
        const msgEl = document.getElementById('confirm-dialog-message');
        const okBtn = document.getElementById('confirm-dialog-ok-btn');
        const cancelBtn = document.getElementById('confirm-dialog-cancel-btn');

        if (!modal || !msgEl) {
          return resolve(window.confirm(message));
        }

        if (titleEl) titleEl.textContent = options.title || 'Confirmar Ação';
        if (iconEl) iconEl.innerHTML = uiIcon(options.icon || 'alert-triangle', 'icon-md');
        if (okBtn) {
          okBtn.textContent = options.confirmText || 'Confirmar';
          okBtn.className = options.danger ? 'btn btn-danger' : 'btn btn-primary';
        }
        if (cancelBtn) cancelBtn.textContent = options.cancelText || 'Cancelar';
        msgEl.textContent = message;

        _activeConfirmResolver = resolve;
        modal.classList.add('active');
        if (okBtn) okBtn.focus();
      });
    }

    function closeAppConfirm(result) {
      const modal = document.getElementById('modal-confirm-dialog');
      if (modal) modal.classList.remove('active');
      if (_activeConfirmResolver) {
        const r = _activeConfirmResolver;
        _activeConfirmResolver = null;
        r(Boolean(result));
      }
    }

    function appPrompt(message, defaultValue = '', options = {}) {
      return new Promise((resolve) => {
        const modal = document.getElementById('modal-prompt-dialog');
        const titleEl = document.getElementById('prompt-dialog-title');
        const iconEl = document.getElementById('prompt-dialog-icon');
        const msgEl = document.getElementById('prompt-dialog-message');
        const inputEl = document.getElementById('prompt-dialog-input');
        const submitBtn = document.getElementById('prompt-dialog-submit-btn');

        if (!modal || !inputEl) {
          return resolve(window.prompt(message, defaultValue));
        }

        if (titleEl) titleEl.textContent = options.title || 'Entrada Requerida';
        if (iconEl) iconEl.innerHTML = uiIcon(options.icon || 'edit', 'icon-md');
        if (submitBtn) submitBtn.textContent = options.submitText || 'Confirmar';
        if (msgEl) msgEl.textContent = message;
        inputEl.value = defaultValue || '';

        _activePromptResolver = resolve;
        modal.classList.add('active');
        inputEl.focus();
        inputEl.select();
      });
    }

    function closeAppPrompt(result) {
      const modal = document.getElementById('modal-prompt-dialog');
      if (modal) modal.classList.remove('active');
      if (_activePromptResolver) {
        const r = _activePromptResolver;
        _activePromptResolver = null;
        r(result);
      }
    }

    window.appConfirm = appConfirm;
    window.closeAppConfirm = closeAppConfirm;
    window.appPrompt = appPrompt;
    window.closeAppPrompt = closeAppPrompt;
    window.showToast = showToast;

    // 1. TELEMETRIA, PULSO & MÉTRICAS: movidos para scripts/telemetry.js (v0.9.8 Etapa 0)

    // 2. FETCH MATRIZ PREDITIVA DO INTEGRADOR (OVERVIEW & SUBAGENTS)
    async function fetchRouterMatrix() {
      try {
        const res = await fetch('/api/v1/router/matrix');
        if (res.ok) {
          const data = await res.json();
          if (data.cpu_simd) {
            window.detectedCpuSimd = data.cpu_simd;
          }
          window.cachedBareMetalEngines = data.bare_metal_engines || [];
          window.cachedInstalledLocalModels = data.installed_local_models || [];
          const summaryBadge = document.getElementById('matrix-arena-summary-badge');
          if (summaryBadge && data.benchmarked_count !== undefined) {
            summaryBadge.innerText = `${data.benchmarked_count} Homologados • ${data.total_arena_runs || 0} Provas`;
          }
          renderRouterMatrix(data.matrix || []);
          renderBareMetalEnginesStrip(window.cachedBareMetalEngines);
        }
      } catch (e) {
        console.warn("Falha ao carregar matriz do integrador", e);
      }
    }

    function renderBareMetalEnginesStrip(engines) {
      const strip = document.getElementById('router-bare-metal-engines-strip');
      if (!strip) return;
      if (!engines || engines.length === 0) {
        strip.innerHTML = '';
        return;
      }
      strip.innerHTML = `
        <div class="u-d-flex u-justify-between u-items-center u-mb-2 u-flex-wrap u-gap-2">
          <span class="u-mono u-fw-700 u-text-muted u-uppercase u-s-fe2c9f">
            ${uiIcon('cpu', 'icon-xs')} Motores Bare-Metal Determinísticos (0 Custo de Tokens / Execução Nativa Rust)
          </span>
          <span class="u-mono u-text-green u-s-3b4cd3">${engines.length} Subsistemas Ativos</span>
        </div>
        <div class="u-d-grid u-gap-3 u-s-ab1b65">
          ${engines.map(eng => `
            <div class="stat-box u-text-left" style="padding:10px 12px;">
              <div class="u-d-flex u-items-center u-justify-between u-gap-2 u-mb-1">
                <strong class="u-text-white u-d-flex u-items-center u-gap-6p u-s-d3bc8d">
                  ${uiIcon(eng.icon || 'cpu', 'icon-xs')} ${escapeHtml(eng.name)}
                </strong>
              </div>
              <div class="u-text-muted u-mono u-s-923ef2">${escapeHtml(eng.target)}</div>
              <div class="u-d-flex u-justify-between u-items-center u-mt-2 u-s-923ef2">
                <span class="u-text-cyan">${escapeHtml(eng.metric)}</span>
                <span class="u-text-green u-fw-600">${escapeHtml(eng.status)}</span>
              </div>
            </div>
          `).join('')}
        </div>
      `;
    }

    function renderRouterMatrix(matrix) {
      window.cachedRouterMatrix = matrix || [];
      const tbody1 = document.getElementById('integrator-tbody');
      const tbody2 = document.getElementById('subagents-router-tbody');
      if (!matrix || matrix.length === 0) {
        if (tbody1) tbody1.innerHTML = '<tr><td class="u-text-center u-text-muted" colspan="5">Nenhuma regra configurada.</td></tr>';
        if (tbody2) tbody2.innerHTML = '<tr><td class="u-text-center u-text-muted" colspan="5">Nenhuma regra configurada.</td></tr>';
        return;
      }

      const domainOverrides = JSON.parse(localStorage.getItem('souls_domain_overrides') || '{}');

      const rowsHtml = matrix.map(item => {
        const override = domainOverrides[item.id] || {};
        const localModel = override.local_model || item.local_default.model || '';
        const cloudModel = override.cloud_model || item.cloud_fallback.model || '';
        const paretoRule = override.pareto_rule || item.pareto_rule || '';
        const profId = item.profile_id || (item.cloud_fallback && item.cloud_fallback.profile_id) || 'frontier_balanced';
        const isBench = item.local_default.benchmarked;
        const badgeClass = isBench ? 'badge-value' : 'badge-champion';

        return `
        <tr>
          <!-- 1: DOMÍNIO COGNITIVO COM MAIOR ESPAÇO, ÍCONE E HIERARQUIA -->
          <td class="u-s-61fcff">
            <div class="u-fw-700 u-text-white u-d-flex u-items-center u-gap-2 u-nowrap u-s-849ec2">
              <span class="u-d-inline-flex u-items-center u-s-ff0d51">${uiIcon(item.icon, 'icon-sm')}</span>
              <span>${item.category}</span>
            </div>
            <div class="u-text-muted u-mt-1 u-s-14aac2">${item.description}</div>
          </td>

          <!-- 2: SILÍCIO LOCAL: LINHA 1 (MODELO + TROCAR), LINHA 2 (TARGET/ALOCAÇÃO), LINHA 3 DEDICADA P/ VELOCIDADE -->
          <td class="u-s-61fcff">
            <div class="u-d-flex u-items-center u-justify-between u-gap-2 u-mb-1">
              <div class="u-min-w-0 u-flex-1 u-overflow-hidden">
                ${formatModelDisplayName(localModel, true)}
              </div>
              <button class="btn-micro" data-dash-action="configure-domain" data-domain-id="${escapeHtml(item.id)}" data-domain-mode="local" title="Alterar modelo local padrão deste domínio">
                Trocar
              </button>
            </div>
            <div class="u-text-muted u-s-0a2dfa">
              ${item.local_default.target}
            </div>
            <div class="u-text-green u-fw-600 u-mt-1 u-d-flex u-items-center u-gap-1 u-s-cb8a8e">
              <span class="u-text-dark u-s-10ba0c">Velocidade:</span> ${item.local_default.tps}
            </div>
          </td>

          <!-- 2: CLOUD FALLBACK: LINHA 1 (MODELO + TROCAR), LINHA 2 (ROTEAMENTO), LINHA 3 DEDICADA P/ TARIFA -->
          <td class="u-s-61fcff">
            <div class="u-d-flex u-items-center u-justify-between u-gap-2 u-mb-1">
              <div class="u-min-w-0 u-flex-1 u-overflow-hidden">
                ${formatModelDisplayName(cloudModel, false)}
              </div>
              <button class="btn-micro" data-dash-action="configure-domain" data-domain-id="${escapeHtml(item.id)}" data-domain-mode="cloud" title="Alterar modelo cloud fallback deste domínio">
                Trocar
              </button>
            </div>
            <div class="u-text-muted u-s-0a2dfa">
              ${item.cloud_fallback.provider}
            </div>
            <div class="u-text-cyan u-fw-600 u-mt-1 u-d-flex u-items-center u-gap-1 u-s-cb8a8e">
              <span class="u-text-dark u-s-10ba0c">Tarifa:</span> ${item.cloud_fallback.cost}
            </div>
          </td>

          <!-- REGRA PARETO -->
          <td class="u-s-61fcff">
            <div class="u-text-slate u-s-fdae4f">${paretoRule}</div>
          </td>

          <!-- AÇÕES COM BOTÃO DE CONFIGURAÇÃO DIRETA -->
          <td class="text-center u-s-c59a48">
            <div class="u-d-flex u-flex-col u-items-center u-gap-6p">
              <span class="badge ${badgeClass} u-w-full u-justify-center u-text-center">${item.status}</span>
              <div class="u-d-flex u-gap-1 u-w-full u-mt-2p">
                <button class="btn u-flex-1 u-justify-center u-s-fbea82" data-dash-action="configure-domain" data-domain-id="${escapeHtml(item.id)}" title="Configurar modelos local e cloud deste domínio">
                  ${uiIcon('settings', 'icon-xs')} Ajustar
                </button>
                <button class="btn u-flex-1 u-justify-center u-s-fbea82" data-dash-action="test-local-arena" data-local-model="${escapeHtml(localModel)}" title="Aferir este modelo local na Silicon Arena">
                  ${uiIcon('trophy', 'icon-xs')} Aferir
                </button>
              </div>
            </div>
          </td>
        </tr>
      `;
      }).join('');

      if (tbody1) tbody1.innerHTML = rowsHtml;
      if (tbody2) tbody2.innerHTML = rowsHtml;
    }


    function escapeHtml(str) {
      if (!str) return '';
      return String(str)
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;')
        .replace(/'/g, '&#039;');
    }

        // =========================================================
    // SISTEMA UNIVERSAL DE TOOLTIP PORTAL (Todos os 62 ícones "i")
    // =========================================================
    function initGlobalPortalTooltips() {
      const portal = document.getElementById('global-portal-tooltip');
      if (!portal) return;

      let currentIcon = null;

      document.addEventListener('mouseover', (e) => {
        const icon = e.target.closest('.info-icon');
        if (!icon) return;
        if (icon === currentIcon) return;

        const box = icon.querySelector('.tooltip-box');
        if (!box) return;

        currentIcon = icon;
        portal.innerHTML = box.innerHTML;
        portal.style.display = 'block';

        const rect = icon.getBoundingClientRect();
        const portalWidth = Math.min(320, window.innerWidth - 32);

        let left = rect.right + 10;
        if (left + portalWidth > window.innerWidth - 16) {
          left = rect.left - portalWidth - 10;
        }
        if (left < 16) {
          left = Math.max(16, Math.min(rect.left, window.innerWidth - portalWidth - 16));
        }

        let top = rect.top - 6;
        portal.style.left = `${left}px`;
        portal.style.top = `${top}px`;

        requestAnimationFrame(() => {
          const portalHeight = portal.offsetHeight;
          if (top + portalHeight > window.innerHeight - 16) {
            top = Math.max(16, window.innerHeight - portalHeight - 16);
            portal.style.top = `${top}px`;
          }
          portal.classList.add('visible');
        });
      });

      document.addEventListener('mouseout', (e) => {
        const icon = e.target.closest('.info-icon');
        if (!icon) return;

        const related = e.relatedTarget ? e.relatedTarget.closest('.info-icon') : null;
        if (related === icon) return;

        currentIcon = null;
        portal.classList.remove('visible');
        portal.style.display = 'none';
      });

      window.addEventListener('scroll', () => {
        if (currentIcon) {
          currentIcon = null;
          portal.classList.remove('visible');
          portal.style.display = 'none';
        }
      }, { passive: true });
    }

    // ==========================================
    // ERGONOMIC TEXT EDITOR WITH SYNCHRONIZED GUTTER & JUMP-TO-LINE
    // ==========================================
    function setupErgonomicEditor(textareaId, gutterId, statusId) {
      const textarea = document.getElementById(textareaId);
      const gutter = document.getElementById(gutterId);
      const status = document.getElementById(statusId);
      if (!textarea || !gutter) return;

      function updateGutter() {
        const val = textarea.value || '';
        const lineCount = Math.max(1, val.split('\n').length);
        let gutterText = '';
        for (let i = 1; i <= lineCount; i++) {
          gutterText += i + '\n';
        }
        gutter.textContent = gutterText;
      }

      function updateCursor() {
        if (!status) return;
        const val = textarea.value || '';
        const selStart = textarea.selectionStart || 0;
        const line = val.substring(0, selStart).split('\n').length;
        const lastNl = val.lastIndexOf('\n', selStart - 1);
        const col = selStart - (lastNl === -1 ? 0 : lastNl + 1) + 1;
        status.textContent = `Ln ${line}, Col ${col}`;
      }

      textarea.addEventListener('scroll', () => {
        gutter.scrollTop = textarea.scrollTop;
      });

      textarea.addEventListener('input', () => {
        updateGutter();
        updateCursor();
      });

      textarea.addEventListener('click', updateCursor);
      textarea.addEventListener('keyup', updateCursor);
      textarea.addEventListener('select', updateCursor);

      textarea.addEventListener('update-editor-gutter', () => {
        updateGutter();
        updateCursor();
      });

      // Observer para quando o textarea for preenchido enquanto estava oculto
      const observer = new MutationObserver(() => updateGutter());
      observer.observe(textarea, { attributes: true, childList: true, characterData: true });

      updateGutter();
      updateCursor();
    }

    function jumpEditorToLine(textareaId, lineNum) {
      const textarea = document.getElementById(textareaId);
      if (!textarea) return;
      const num = parseInt(lineNum, 10);
      if (isNaN(num) || num < 1) return;

      const lines = textarea.value.split('\n');
      let charOffset = 0;
      for (let i = 0; i < Math.min(num - 1, lines.length); i++) {
        charOffset += lines[i].length + 1;
      }

      textarea.focus();
      textarea.setSelectionRange(charOffset, charOffset + (lines[num - 1] ? lines[num - 1].length : 0));

      const lineHeight = 19;
      textarea.scrollTop = Math.max(0, (num - 5) * lineHeight);

      const container = textarea.closest('.editor-container-with-lines') || textarea;
      container.classList.remove('editor-line-flash');
      void container.offsetWidth;
      container.classList.add('editor-line-flash');
      setTimeout(() => container.classList.remove('editor-line-flash'), 1800);
    }

    // INICIALIZAÇÃO NO CARREGAMENTO DA PÁGINA
    window.addEventListener('DOMContentLoaded', () => {
      initGlobalPortalTooltips();
      fetchTelemetry();
      fetchEcosystemPulse();
      fetchRouterMatrix();
      fetchLocalModels();
      fetchSubAgentSessions();
      fetchCloudChampions().then(() => {
        fetchProfiles();
      });
      fetchConfigToml();
      if (typeof fetchSkillsCountBadgeOnly === 'function') {
        fetchSkillsCountBadgeOnly();
      }
      if (typeof fetchPersonasCountBadgeOnly === 'function') {
        fetchPersonasCountBadgeOnly();
      }
      if (typeof refreshInboxBadgeCount === 'function') {
        refreshInboxBadgeCount();
      }
      if (typeof refreshAnthropophagyOverviewBadge === 'function') {
        refreshAnthropophagyOverviewBadge();
      }

      // Inicialização dos editores ergonômicos com régua de linhas e indicador Ln/Col
      setupErgonomicEditor('raw-toml-editor', 'raw-toml-gutter', 'footer-toml-cursor');
      setupErgonomicEditor('pwb-soul-editor', 'pwb-soul-gutter', 'pwb-soul-status');
      setupErgonomicEditor('pstudio-soul-preview', 'pstudio-soul-gutter', 'pstudio-soul-status');
      setupErgonomicEditor('insp-skill-editor', 'insp-skill-gutter', 'insp-skill-status');
      setupErgonomicEditor('forge-output-editor', 'forge-output-gutter', 'forge-output-status');

      // Delegação Reativa de Auto-Save (400ms debounce) para controles visuais de #tab-settings (ignora TOML bruto e simuladores)
      const settingsContainer = document.getElementById('tab-settings');
      if (settingsContainer) {
        const delegateSettingsAutoSave = (e) => {
          const target = e.target;
          if (!target || target.id === 'raw-toml-editor' || target.closest('#subtab-raw') || target.closest('.lab-drawer')) return;
          if (!(target.id && target.id.startsWith('cfg-'))) return;
          const inlineHandlers = `${target.getAttribute('oninput') || ''} ${target.getAttribute('onchange') || ''}`;
          if (!inlineHandlers.includes('markSettingsUnsaved')) {
            markSettingsUnsaved(false);
          }
        };
        settingsContainer.addEventListener('input', delegateSettingsAutoSave);
        settingsContainer.addEventListener('change', delegateSettingsAutoSave);
      }

      // Barramento de Eventos Reativo Global (Zero CTRL+R)
      window.addEventListener('souls-state-changed', (e) => {
        const detail = e.detail || {};
        fetchTelemetry();
        if (detail.model) {
          const topBrain = document.getElementById('top-brain-name');
          if (topBrain) topBrain.innerText = detail.model;
          const heroBrain = document.getElementById('hero-brain-model');
          if (heroBrain) heroBrain.innerText = detail.model;
          const activeModelName = document.getElementById('active-hermes-model-name');
          if (activeModelName) activeModelName.innerText = detail.model;
          const quickActive = document.getElementById('cloud-quick-active-model');
          if (quickActive) quickActive.innerText = detail.model;
        }
        if (currentLocalSubtab === 'cloud' || detail.scope === 'master_brain') {
          fetchCloudChampions();
        }
        if (currentLocalSubtab === 'installed' || detail.scope === 'arena_benchmark') {
          fetchLocalModels();
          fetchLocalArenaData();
        }
      });

      // Suporte a Deep Linking via Hash (ex: #tab-local, #tab-cloud, #tab-skills/forge, #tab-personas/governance, #tab-settings/subtab-sandbox)
      if (window.location.hash) {
        const fullHash = window.location.hash.replace('#', '').split('?')[0];
        const parts = fullHash.split('/');
        const mainTab = parts[0];
        const subTab = parts[1];
        if (mainTab === 'tab-cloud') {
          switchTab('tab-local');
          switchLocalSubtab('cloud');
        } else if (document.getElementById(mainTab)) {
          switchTab(mainTab);
          if (subTab && mainTab === 'tab-settings' && typeof switchSettingsSubtab === 'function') {
            switchSettingsSubtab(subTab);
          } else if (subTab && mainTab === 'tab-skills' && typeof switchSkillsSubtab === 'function') {
            switchSkillsSubtab(subTab);
          } else if (subTab && mainTab === 'tab-personas' && typeof switchPersonasSubtab === 'function') {
            switchPersonasSubtab(subTab);
          } else if (subTab && mainTab === 'tab-local' && typeof switchLocalSubtab === 'function') {
            switchLocalSubtab(subTab);
          } else if (subTab && mainTab === 'tab-subagents' && typeof switchSubagentsSubtab === 'function') {
            switchSubagentsSubtab(subTab);
          } else if (subTab && mainTab === 'tab-anthropophagy' && typeof switchAnthroSubtab === 'function') {
            switchAnthroSubtab(subTab);
          }
        }
      }

    function closeAllOpenModalsOnEscape() {
      const cmdModal = document.getElementById('cmd-palette-modal');
      if (cmdModal && cmdModal.classList.contains('active') && typeof closeCommandPalette === 'function') {
        closeCommandPalette();
        return;
      }
      const confirmModal = document.getElementById('modal-confirm-dialog');
      if (confirmModal && confirmModal.classList.contains('active')) {
        closeAppConfirm(false);
        return;
      }
      const promptModal = document.getElementById('modal-prompt-dialog');
      if (promptModal && promptModal.classList.contains('active')) {
        closeAppPrompt(null);
        return;
      }
      const batchModal = document.getElementById('arena-batch-modal');
      if (batchModal && batchModal.classList.contains('active') && typeof closeBatchBenchmarkModal === 'function') {
        closeBatchBenchmarkModal();
        return;
      }
      document.querySelectorAll('.modal-backdrop.active').forEach(el => {
        el.classList.remove('active');
      });
    }

    document.addEventListener('keydown', (ev) => {
      if (ev.key === 'Escape') {
        closeAllOpenModalsOnEscape();
      }
    });

    document.addEventListener('click', (ev) => {
      const target = ev.target;
      if (!target || !target.closest) return;
      const toggleBtn = target.closest('[data-mcp-toggle-tool]');
      if (toggleBtn) {
        const toolName = toggleBtn.getAttribute('data-mcp-toggle-tool');
        if (toolName) toggleToolEnabledState(toolName);
        return;
      }
      const schemaBtn = target.closest('[data-mcp-open-schema]');
      if (schemaBtn) {
        const toolName = schemaBtn.getAttribute('data-mcp-open-schema');
        if (toolName) openToolSchemaModal(toolName);
        return;
      }
      const copyBtn = target.closest('[data-mcp-copy-tool]');
      if (copyBtn) {
        const toolName = copyBtn.getAttribute('data-mcp-copy-tool');
        if (toolName) copyToolName(toolName);
        return;
      }
      const presetBtn = target.closest('[data-sb-preset]');
      if (presetBtn) {
        const q = presetBtn.getAttribute('data-sb-preset');
        if (q) setSwitchboardPreset(q);
        return;
      }
      const resetQuarBtn = target.closest('[data-reset-quarantine]');
      if (resetQuarBtn) {
        const modelId = resetQuarBtn.getAttribute('data-reset-quarantine');
        if (modelId) resetFallbackQuarantines(modelId);
        return;
      }
      const nsBtn = target.closest('[data-tools-ns]');
      if (nsBtn) {
        const ns = nsBtn.getAttribute('data-tools-ns') || 'all';
        setToolsNamespaceFilter(ns, nsBtn);
      }
    });

    let telemetryEventSource = null;
    let telemetryChannel = null;
    if (typeof window.BroadcastChannel !== 'undefined') {
      try {
        telemetryChannel = new BroadcastChannel('souls_telemetry_v1');
        telemetryChannel.onmessage = (evt) => {
          if (evt && evt.data && document.hidden) {
            try { updateDashboardMetrics(evt.data); } catch (_) {}
          }
        };
      } catch (_) {}
    }

    function disconnectTelemetrySSE() {
      if (telemetryEventSource) {
        try { telemetryEventSource.close(); } catch (_) {}
        telemetryEventSource = null;
      }
    }

    function connectTelemetrySSE() {
      if (!window.EventSource || window.location.search.includes('no_sse') || document.hidden) {
        return;
      }
      if (telemetryEventSource && telemetryEventSource.readyState !== EventSource.CLOSED) {
        return;
      }
      try {
        telemetryEventSource = new EventSource('/api/v1/telemetry/stream');
        telemetryEventSource.onmessage = (e) => {
          try {
            const data = JSON.parse(e.data);
            updateDashboardMetrics(data);
            if (telemetryChannel) {
              try { telemetryChannel.postMessage(data); } catch (_) {}
            }
          } catch (err) {}
        };
      } catch (err) {}
    }

    window.addEventListener('beforeunload', () => {
      disconnectDownloadsSSE();
      disconnectTelemetrySSE();
      if (telemetryChannel) {
        try { telemetryChannel.close(); } catch (_) {}
        telemetryChannel = null;
      }
    });

    // SSE Telemetria em tempo real apenas quando aba estiver visível
    connectTelemetrySSE();

      if (!window.location.search.includes('no_sse')) {
        const telemetryPollMs = telemetryEventSource ? 30000 : 10000;
        setInterval(() => { if (!document.hidden) fetchTelemetry(); }, telemetryPollMs);
        setInterval(() => { if (!document.hidden) fetchSubAgentSessions(); }, 15000);
        document.addEventListener('visibilitychange', () => {
          if (document.hidden) {
            disconnectTelemetrySSE();
            disconnectDownloadsSSE();
          } else {
            connectTelemetrySSE();
            if (document.getElementById('tab-local')?.classList.contains('active')
              && typeof currentLocalSubtab !== 'undefined' && currentLocalSubtab === 'hub') {
              connectDownloadsSSE();
            }
            fetchTelemetry(true);
            fetchSubAgentSessions(true);
          }
        });
      }
    });


    // ========================================================
    // MILESTONE v0.9.1-A: GLOBAL COMMAND PALETTE (CTRL+K / CMD+K)
    // ========================================================
    const COMMAND_PALETTE_ITEMS = [
      { id: 'act-home-model-picker', title: 'Trocar Assistente Padrão (Favoritos & Recentes)', desc: 'Alterar o modelo padrão de novas conversas em 1 clique', category: 'Ação Rápida', action: () => { switchTab('tab-overview'); if (typeof openHomeModelPickerModal === 'function') openHomeModelPickerModal(); } },
      { id: 'act-soul-identity', title: 'Personalizar nome e tom do Soul', desc: 'Ajustar apelido, tom da voz e modo visual Vivo/Sóbrio', category: 'Personalização', action: () => { switchTab('tab-overview'); if (typeof openSoulIdentityPopover === 'function') openSoulIdentityPopover(); } },
      { id: 'act-toggle-ui-mode', title: 'Alternar Modo Simples / Avançado', desc: 'Mostrar ou recolher o Laboratório e ferramentas avançadas', category: 'Interface', action: () => { if (typeof setSoulsUiMode === 'function' && typeof getSoulsUiMode === 'function') setSoulsUiMode(getSoulsUiMode() === 'simple' ? 'advanced' : 'simple'); } },
      { id: 'act-toggle-motion', title: 'Alternar Intensidade Visual (Vivo / Sóbrio)', desc: 'Ativar ou reduzir brilhos e animações contínuas (2e/TDAH)', category: 'Personalização', action: () => { if (typeof setSoulsMotionLevel === 'function' && typeof getSoulsMotionLevel === 'function') { const next = getSoulsMotionLevel() === 'vivo' ? 'sobrio' : 'vivo'; setSoulsMotionLevel(next); showToast(next === 'sobrio' ? 'Modo Sóbrio ativado.' : 'Modo Vivo ativado!', 'info'); } } },
      { id: 'act-quick-note', title: 'Capturar Nota Rápida no Cofre', desc: 'Focar a barra rápida do Início para anotar uma ideia', category: 'Ação Rápida', action: () => { switchTab('tab-overview'); setTimeout(() => document.getElementById('home-quick-input')?.focus(), 50); } },
      { id: 'nav-overview', title: 'Ir para Início (Painel Vivo)', desc: 'Pulso pessoal, agenda, assistente padrão e telemetria real', category: 'Navegação', action: () => switchTab('tab-overview') },
      { id: 'nav-google-hub', title: 'Ir para Google Life Hub', desc: 'Resumo diário, Gmail, Agenda, previsão de trânsito, Docs, Sheets, Tarefas e YouTube', category: 'Navegação', action: () => switchTab('tab-google-hub') },
      { id: 'nav-agent-inbox', title: 'Ir para Central de Aprovações', desc: 'Revisar alterações com destaque visual e confirmar envios com segurança', category: 'Navegação', action: () => switchTab('tab-agent-inbox') },
      { id: 'nav-multimodal', title: 'Ir para Voz & Visão Híbrida', desc: 'Modos de parceria, áudio local em português e leitura de tela', category: 'Navegação', action: () => switchTab('tab-multimodal') },
      { id: 'nav-research', title: 'Ir para Pesquisa & Conhecimento', desc: 'Missões STORM, Deep Research e biblioteca verificada', category: 'Navegação', action: () => switchTab('tab-research') },
      { id: 'act-new-research', title: 'Iniciar Nova Pesquisa Profunda', desc: 'Abrir formulário de scoping STORM com preview FinOps', category: 'Ação Rápida', action: () => { switchTab('tab-research'); if (typeof switchResearchSubtab === 'function') switchResearchSubtab('new-mission'); } },
      { id: 'nav-gemini-notebooks', title: 'Ir para Gemini Notebooks', desc: 'Cadernos NotebookLM, Drive, perguntas com fontes citadas e player de áudio', category: 'Navegação', action: () => switchTab('tab-gemini-notebooks') },
      { id: 'nav-anthropophagy', title: 'Ir para Antropofagia Digital', desc: 'Super-Tabela, Firewall de licenças, Dossiê 360° e triagem de repositórios', category: 'Navegação', action: () => switchTab('tab-anthropophagy') },
      { id: 'act-anthropophagy-intake', title: 'Adicionar Repositórios na Antropofagia', desc: 'Abrir ingestão em lote, importação CSV/Sheets e estimativa de custo', category: 'Ação Rápida', action: () => { switchTab('tab-anthropophagy'); if (typeof switchAnthroSubtab === 'function') switchAnthroSubtab('intake'); } },
      { id: 'act-anthropophagy-hitl', title: 'Revisar Fila Aguardando Veredito (Antropofagia)', desc: 'Filtrar repositórios prontos para sua decisão humana', category: 'Ação Rápida', action: () => { switchTab('tab-anthropophagy'); if (typeof switchAnthroSubtab === 'function') switchAnthroSubtab('table'); if (typeof setAnthroView === 'function') setAnthroView('hitl2_decision'); } },
      { id: 'act-anthropophagy-focus', title: 'Iniciar Triagem Relâmpago (Antropofagia)', desc: 'Decidir repositórios pendentes com atalhos de teclado A/W/I/R', category: 'Ação Rápida', action: () => { switchTab('tab-anthropophagy'); if (typeof openAnthroFocusTriage === 'function') openAnthroFocusTriage(); } },
      { id: 'nav-personas', title: 'Ir para Personas & Governança', desc: 'Gerenciar assistentes Hermes, SOUL.md e privacidade', category: 'Navegação', action: () => switchTab('tab-personas') },
      { id: 'nav-evolutive-harness', title: 'Ir para Auto-Evolução & Aprendizado', desc: 'Otimizações reversíveis, memórias substituídas, habilidades aprendidas e tempo ocioso', category: 'Navegação', action: () => switchTab('tab-evolutive-harness') },
      { id: 'act-catnap-pulse', title: 'Executar Ciclo de Aprendizado Agora', desc: 'Rodar micro-tarefa cooperativa (<1ms preempção) e registrar experiência', category: 'Ação Rápida', action: () => { switchTab('tab-evolutive-harness'); if (typeof triggerHarnessCatnapCycle === 'function') triggerHarnessCatnapCycle(); } },
      { id: 'act-verify-c1-pins', title: 'Auditar Integridade de Regras Base (SHA-256)', desc: 'Abrir diagnósticos do Aprendizado Contínuo e conferir hashes c1', category: 'Diagnóstico', action: () => { switchTab('tab-evolutive-harness'); const dr = document.getElementById('drawer-lab-evolutive-harness'); if (dr) dr.open = true; if (typeof loadEvolutiveHarnessTab === 'function') loadEvolutiveHarnessTab(); } },
      { id: 'nav-subagents', title: 'Ir para Subagentes & Fila', desc: 'Monitorar sessões Pareto e handoffs L3', category: 'Navegação', action: () => switchTab('tab-subagents') },
      { id: 'nav-skills', title: 'Ir para Skills & MCP Tools', desc: 'Catálogo local, marketplace 101k+ e Forge', category: 'Navegação', action: () => switchTab('tab-skills') },
      { id: 'nav-local', title: 'Ir para Modelos & Arena', desc: 'Silício local, Cloud Arena, Model Hub e Provedores', category: 'Navegação', action: () => switchTab('tab-local') },
      { id: 'nav-fallback', title: 'Ver Provedores Cloud & Fallback Chains', desc: 'Circuit breaker, quarentenas 429 e resolução <150ms', category: 'Navegação', action: () => { switchTab('tab-local'); if (typeof switchLocalSubtab === 'function') switchLocalSubtab('fallback'); } },
      { id: 'nav-connections', title: 'Ir para Conexões, Conta Google & Chaves de IA', desc: 'Conectar NotebookLM, Google Workspace, provedores de IA e assistentes locais', category: 'Navegação', action: () => switchTab('tab-connections') },
      { id: 'act-google-doctor', title: 'Verificar Diagnóstico Google & NotebookLM', desc: 'Checar conexão com Google, NotebookLM, Gemini e chaves configuradas', category: 'Diagnóstico', action: () => { switchTab('tab-connections'); if (typeof loadGoogleConnectionsVault === 'function') loadGoogleConnectionsVault(true); } },
      { id: 'nav-set-brain', title: 'Configurar Master Brain & Presets', desc: 'Alternar modelo mestre e tríade Pareto', category: 'Settings', action: () => { switchTab('tab-settings'); switchSettingsSubtab('subtab-brain'); } },
      { id: 'nav-set-router', title: 'Configurar Roteador ParetoBandit', desc: 'Thresholds e priors bayesianas de despacho', category: 'Settings', action: () => { switchTab('tab-settings'); switchSettingsSubtab('subtab-router'); } },
      { id: 'nav-set-reasoning', title: 'Configurar Raciocínio & Modo Socrático', desc: 'Thinking budget e detecção de entropia', category: 'Settings', action: () => { switchTab('tab-settings'); switchSettingsSubtab('subtab-reasoning'); } },
      { id: 'nav-set-memory', title: 'Configurar Memória L2/L3 & LadybugDB', desc: 'Retenção, decay e cofre híbrido', category: 'Settings', action: () => { switchTab('tab-settings'); switchSettingsSubtab('subtab-memory'); } },
      { id: 'nav-set-obsidian', title: 'Configurar Cofre de Conhecimentos (Obsidian)', desc: 'Curadoria raw/ -> wiki/ e Privacy Shield', category: 'Settings', action: () => { switchTab('tab-settings'); switchSettingsSubtab('subtab-obsidian'); } },
      { id: 'nav-set-finops', title: 'Configurar Aceleração Local & FinOps', desc: 'Teto WDDM, proteção térmica NVML e CPU AVX2', category: 'Settings', action: () => { switchTab('tab-settings'); switchSettingsSubtab('subtab-finops'); } },
      { id: 'nav-set-sandbox', title: 'Configurar Segurança & Sandbox', desc: 'Confinamento de caminhos e guardrails', category: 'Settings', action: () => { switchTab('tab-settings'); switchSettingsSubtab('subtab-sandbox'); } },
      { id: 'nav-set-tools', title: 'Inspecionar Ferramentas MCP', desc: 'Permissões, schemas e catálogo switchboard', category: 'Settings', action: () => { switchTab('tab-settings'); switchSettingsSubtab('subtab-tools'); } },
      { id: 'nav-set-raw', title: 'Abrir Editor TOML (souls_config.toml)', desc: 'Edição direta da configuração persistida', category: 'Settings', action: () => { switchTab('tab-settings'); switchSettingsSubtab('subtab-raw'); } },
      { id: 'act-sync-pulse', title: 'Sincronizar Pulso do Ecossistema', desc: 'Atualizar KPIs de evolução, FinOps e telemetria', category: 'Ação Rápida', action: () => { if (typeof fetchEcosystemPulse === 'function') fetchEcosystemPulse(); if (typeof fetchTelemetry === 'function') fetchTelemetry(); showToast('Telemetria e pulso sincronizados!', 'success'); } },
      { id: 'act-ping-silicon', title: 'Testar Latência do Motor (Ping Loopback)', desc: 'Medir resposta HTTP em 127.0.0.1:9123/health', category: 'Ação Rápida', action: () => testSiliconPing() },
      { id: 'act-doctor-research', title: 'Executar Diagnóstico Doctor (Pesquisa)', desc: 'Verificar prontidão de perfis e motor Research Hub', category: 'Diagnóstico', action: () => { switchTab('tab-research'); if (typeof switchResearchSubtab === 'function') switchResearchSubtab('doctor'); } },
      { id: 'act-open-agents-md', title: 'Ler Hermes AGENTS.md (Invariantes)', desc: 'Visualizar regras constitucionais e prompt caching', category: 'Documentação', action: () => { if (typeof openAgentsMdModal === 'function') openAgentsMdModal('hermes'); } }
    ];

    let cmdPaletteFiltered = COMMAND_PALETTE_ITEMS.slice();
    let cmdPaletteSelectedIndex = 0;

    function openCommandPalette() {
      const modal = document.getElementById('cmd-palette-modal');
      const input = document.getElementById('cmd-palette-input');
      if (!modal) return;
      modal.classList.add('active');
      if (input) {
        input.value = '';
        filterCommandPalette('');
        setTimeout(() => input.focus(), 30);
      }
    }

    function closeCommandPalette() {
      const modal = document.getElementById('cmd-palette-modal');
      if (modal) modal.classList.remove('active');
      document.getElementById('cmd-palette-input')?.blur();
    }

    function filterCommandPalette(query) {
      const q = (query || '').trim().toLowerCase();
      cmdPaletteFiltered = !q
        ? COMMAND_PALETTE_ITEMS.slice()
        : COMMAND_PALETTE_ITEMS.filter(item =>
            item.title.toLowerCase().includes(q) ||
            item.desc.toLowerCase().includes(q) ||
            item.category.toLowerCase().includes(q)
          );
      cmdPaletteSelectedIndex = 0;
      renderCommandPaletteResults();
    }

    function renderCommandPaletteResults() {
      const container = document.getElementById('cmd-palette-results');
      if (!container) return;
      if (cmdPaletteFiltered.length === 0) {
        container.innerHTML = '<div class="cmd-palette-empty">Nenhum comando correspondente encontrado.</div>';
        return;
      }
      container.innerHTML = cmdPaletteFiltered.map((item, idx) => `
        <button class="cmd-palette-item ${idx === cmdPaletteSelectedIndex ? 'is-selected' : ''}" data-dash-action="cmd-palette-exec" data-cmd-idx="${idx}">
          <div class="cmd-palette-item-left">
            <div>
              <div class="cmd-palette-item-title">${item.title}</div>
              <div class="cmd-palette-item-desc">${item.desc}</div>
            </div>
          </div>
          <span class="cmd-palette-item-cat">${item.category}</span>
        </button>
      `).join('');
    }

    function executeCommandPaletteIndex(idx) {
      const item = cmdPaletteFiltered[idx];
      if (!item) return;
      closeCommandPalette();
      if (typeof item.action === 'function') item.action();
    }

    function handleCommandPaletteKey(e) {
      if (e.key === 'Escape') {
        e.preventDefault();
        closeCommandPalette();
        return;
      }
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        if (cmdPaletteFiltered.length > 0) {
          cmdPaletteSelectedIndex = (cmdPaletteSelectedIndex + 1) % cmdPaletteFiltered.length;
          renderCommandPaletteResults();
        }
        return;
      }
      if (e.key === 'ArrowUp') {
        e.preventDefault();
        if (cmdPaletteFiltered.length > 0) {
          cmdPaletteSelectedIndex = (cmdPaletteSelectedIndex - 1 + cmdPaletteFiltered.length) % cmdPaletteFiltered.length;
          renderCommandPaletteResults();
        }
        return;
      }
      if (e.key === 'Enter') {
        e.preventDefault();
        executeCommandPaletteIndex(cmdPaletteSelectedIndex);
      }
    }

    document.addEventListener('keydown', (e) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        const modal = document.getElementById('cmd-palette-modal');
        if (modal && modal.classList.contains('active')) {
          closeCommandPalette();
        } else {
          openCommandPalette();
        }
      }
    });

    window.openCommandPalette = openCommandPalette;
    window.closeCommandPalette = closeCommandPalette;
    window.filterCommandPalette = filterCommandPalette;
    window.executeCommandPaletteIndex = executeCommandPaletteIndex;
    window.handleCommandPaletteKey = handleCommandPaletteKey;

    function formatBackendLabelPt(backend) {
      const b = String(backend || '').toLowerCase();
      if (b === 'cuda') return 'Placa NVIDIA (CUDA)';
      if (b === 'vulkan') return 'Placa Gráfica Universal (Vulkan)';
      if (b === 'cpu_avx2') return 'Processador (AVX2)';
      return b || 'Automático';
    }

    function renderHardwareV2Extras(hw) {
      const tierBadge = document.getElementById('hw-tier-badge');
      const diskBadge = document.getElementById('hw-disk-badge');
      const npuBadge = document.getElementById('hw-npu-badge');
      const banner = document.getElementById('hw-ultraleve-banner');
      const detail = document.getElementById('hw-v2-adapters-detail');

      if (tierBadge) {
        const label = (hw.tier_policy && hw.tier_policy.tier_label_ptbr) || hw.hardware_tier || 'Detectado';
        tierBadge.textContent = `Perfil: ${label}`;
      }
      if (diskBadge && hw.disk) {
        const freeGb = Number(hw.disk.free_gb || 0).toFixed(1);
        diskBadge.textContent = hw.disk.meets_minimum_15gb
          ? `Disco livre: ${freeGb} GB`
          : `Disco livre: ${freeGb} GB (abaixo de 15 GB)`;
      }
      if (npuBadge && hw.npu) {
        npuBadge.textContent = hw.npu.detected && hw.npu.name
          ? `NPU: ${hw.npu.name}`
          : 'NPU: Não detectada';
      }
      if (banner) {
        const warnText = hw.minimum_spec_warning_ptbr || (hw.tier_policy && hw.tier_policy.minimum_spec_warning_ptbr);
        if (warnText) {
          banner.textContent = warnText;
          banner.classList.remove('is-hidden');
        } else {
          banner.textContent = '';
          banner.classList.add('is-hidden');
        }
      }
      if (detail) {
        const gpus = Array.isArray(hw.gpus) ? hw.gpus : [];
        const lines = gpus.map((g) => {
          const vram = g.dedicated_vram_mb ? `${(g.dedicated_vram_mb / 1024).toFixed(1)} GB dedicada` : 'Sem VRAM dedicada';
          const shared = g.shared_memory_mb ? `${(g.shared_memory_mb / 1024).toFixed(1)} GB compartilhada` : '0 GB compartilhada';
          return `<div><strong>${escapeHtml(g.name)}</strong> (${escapeHtml(g.vendor)} • ${escapeHtml(g.kind)}) — ${escapeHtml(vram)} / ${escapeHtml(shared)}</div>`;
        });
        const npuNote = hw.npu && hw.npu.status_note ? `<div>${escapeHtml(hw.npu.status_note)}</div>` : '';
        detail.innerHTML = (lines.join('') || '<div>Nenhum adaptador gráfico dedicado listado.</div>') + npuNote;
      }
    }

    function renderRuntimeStatusCard(rt) {
      const body = document.getElementById('runtime-manager-body');
      if (!body || !rt) return;
      const statusPill = rt.installed
        ? `<span class="badge badge-champion">Instalado (${escapeHtml(rt.installed_tag || 'ativo')})</span>`
        : '<span class="badge badge-warning">Não instalado ainda</span>';
      const activeText = rt.active_backend ? formatBackendLabelPt(rt.active_backend) : 'Nenhum';
      const recText = formatBackendLabelPt(rt.recommended_backend);
      const latestNote = rt.update_available
        ? `Nova versão disponível: <strong>${escapeHtml(rt.latest_tag || '')}</strong>`
        : rt.latest_tag
          ? `Mais recente verificado: ${escapeHtml(rt.latest_tag)}`
          : 'Clique em "Verificar atualização" para conferir novas versões.';

      body.innerHTML = `
        <div class="hw-v2-summary">
          ${statusPill}
          <span class="badge">Ativo: ${escapeHtml(activeText)}</span>
          <span class="badge">Recomendado: ${escapeHtml(recText)}</span>
        </div>
        <p class="u-mt-2 u-mb-0">${latestNote}</p>
        <details class="lab-drawer hw-lab-drawer">
          <summary>Detalhes técnicos da instalação</summary>
          <div class="hw-v2-adapters-detail">
            <div>Origem: ${escapeHtml(rt.source || '')}</div>
            <div>Caminho: ${escapeHtml(rt.binary_path || 'Será instalado no diretório de runtime do Souls Engine')}</div>
          </div>
        </details>
      `;
    }

    function renderStarterPackCard(pack) {
      const body = document.getElementById('starter-pack-body');
      const sub = document.getElementById('starter-pack-subtitle');
      if (sub && pack.tier_label_ptbr) {
        sub.textContent = `Conjunto recomendado para: ${pack.tier_label_ptbr} (${pack.total_required_mb} MB essenciais • ${pack.disk_free_mb} MB livres).`;
      }
      if (!body) return;
      const comps = Array.isArray(pack.components) ? pack.components : [];
      if (comps.length === 0) {
        body.innerHTML = '<div class="u-text-muted">Nenhum componente listado no pacote atual.</div>';
        return;
      }
      body.innerHTML = `<div class="starter-pack-grid">${comps.map((c) => {
        const badge = c.is_installed
          ? '<span class="badge badge-champion">Instalado</span>'
          : (c.optional ? '<span class="badge">Opcional</span>' : '<span class="badge badge-cyan">Recomendado</span>');
        const safeUrl = safeHttpUrl(c.download_url || '');
        const linkPart = safeUrl ? `<a href="${escapeHtml(safeUrl)}" target="_blank" rel="noopener noreferrer">Origem</a>` : '';
        return `
          <div class="starter-pack-item">
            <div class="starter-pack-item-head">
              <strong>${escapeHtml(c.title_ptbr)}</strong>
              ${badge}
            </div>
            <div class="u-text-muted">${escapeHtml(c.description_ptbr)}</div>
            <div class="starter-pack-meta">
              <span>${escapeHtml(c.quant_tag)}</span>
              <span>${escapeHtml(String(c.size_mb))} MB</span>
              <span>Licença ${escapeHtml(c.license_spdx)}</span>
              ${linkPart}
            </div>
          </div>
        `;
      }).join('')}</div>`;
    }

    async function handleCheckRuntimeUpdate() {
      const btn = document.getElementById('btn-runtime-check-update');
      if (btn) btn.disabled = true;
      try {
        const res = await fetch('/api/v1/runtime/check-update');
        const data = await res.json();
        if (data && data.status === 'success' && data.current) {
          const merged = Object.assign({}, data.current, {
            update_available: Boolean(data.update_available),
            latest_tag: data.release && data.release.tag_name,
          });
          renderRuntimeStatusCard(merged);
          showToast(
            data.update_available
              ? `Atualização ${data.release.tag_name} disponível (${data.release.total_download_mb} MB).`
              : 'Seu motor local já está atualizado.',
            'info'
          );
        } else {
          showToast(data.message || 'Não foi possível verificar atualizações agora.', 'error');
        }
      } catch (e) {
        console.error('Erro check-update runtime:', e);
        showToast('Erro de conexão ao verificar atualização do motor.', 'error');
      } finally {
        if (btn) btn.disabled = false;
      }
    }

    async function handleInstallRuntime() {
      const btn = document.getElementById('btn-runtime-install');
      if (btn) btn.disabled = true;
      showToast('Baixando e verificando o motor de IA local com fallback automático...', 'info');
      try {
        const res = await fetch('/api/v1/runtime/install', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({}),
        });
        const data = await res.json();
        if (data && data.status === 'success' && data.runtime) {
          renderRuntimeStatusCard(data.runtime);
          showToast(`Motor local pronto (${data.runtime.installed_tag || 'ativo'}).`, 'success');
        } else {
          showToast(data.message || 'Falha ao instalar motor local.', 'error');
        }
      } catch (e) {
        console.error('Erro instalar runtime:', e);
        showToast('Falha ao instalar motor local.', 'error');
      } finally {
        if (btn) btn.disabled = false;
      }
    }

    async function handleInstallStarterPack() {
      const btn = document.getElementById('btn-starter-pack-install');
      const chk = document.getElementById('chk-starter-include-optional');
      if (btn) btn.disabled = true;
      try {
        const res = await fetch('/api/v1/inventory/starter-pack/install', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ include_optional: Boolean(chk && chk.checked) }),
        });
        const data = await res.json();
        if (data && (data.status === 'enqueued' || data.status === 'success')) {
          showToast(`${data.queued_count || 0} download(s) adicionados à fila.`, 'success');
          if (typeof fetchDownloadsList === 'function') fetchDownloadsList();
        } else {
          showToast(data.message || 'Não foi possível iniciar o download do pacote.', 'error');
        }
      } catch (e) {
        console.error('Erro instalar starter pack:', e);
        showToast('Falha ao enfileirar o Pacote Inicial.', 'error');
      } finally {
        if (btn) btn.disabled = false;
      }
    }

    document.addEventListener('click', (e) => {
      const dashTarget = e.target && e.target.closest ? e.target.closest('[data-dash-action]') : null;
      if (dashTarget) {
        const dashAction = dashTarget.getAttribute('data-dash-action');
        if (dashAction === 'configure-domain') {
          const domId = dashTarget.getAttribute('data-domain-id') || '';
          const mode = dashTarget.getAttribute('data-domain-mode') || undefined;
          openConfigureDomainModal(domId, mode);
        } else if (dashAction === 'test-local-arena') {
          const localModel = dashTarget.getAttribute('data-local-model') || '';
          switchTab('tab-local');
          testModelInArena(localModel);
        } else if (dashAction === 'cmd-palette-exec') {
          const idx = parseInt(dashTarget.getAttribute('data-cmd-idx') || '0', 10);
          if (Number.isFinite(idx)) executeCommandPaletteIndex(idx);
        }
        return;
      }
      const actionBtn = e.target.closest('[data-action]');
      if (!actionBtn) return;
      const action = actionBtn.getAttribute('data-action');
      if (action === 'runtime-check-update') {
        handleCheckRuntimeUpdate();
      } else if (action === 'runtime-install') {
        handleInstallRuntime();
      } else if (action === 'starter-pack-install') {
        handleInstallStarterPack();
      }
    });
