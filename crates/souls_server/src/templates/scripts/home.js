    // =========================================================================
    // TELA INÍCIO — MONOLITH NOIR ESTÚDIO (COMMAND DECK, SEU DIA, PICKER, (i))
    // =========================================================================

    let homeQuickMode = 'note';
    let homeInlineProposalId = null;
    let homeModelPickerCatalog = { cloud: [], local: [], authedSlugs: new Set() };

    function escHome(val) {
      if (typeof window.escapeHtml === 'function') return window.escapeHtml(val);
      return String(val == null ? '' : val)
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;')
        .replace(/'/g, '&#39;');
    }

    function updateHomeClockAndGreeting() {
      const now = new Date();
      const hour = now.getHours();
      const greeting = hour < 12 ? 'Bom dia' : (hour < 18 ? 'Boa tarde' : 'Boa noite');
      const titleEl = document.getElementById('home-greeting-title');
      if (titleEl) titleEl.textContent = greeting;

      const kickerEl = document.getElementById('home-date-kicker');
      if (kickerEl) {
        try {
          const dateFmt = now.toLocaleDateString('pt-BR', {
            weekday: 'long',
            day: 'numeric',
            month: 'long'
          }).toUpperCase();
          const timeFmt = now.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
          kickerEl.textContent = `${dateFmt} · ${timeFmt}`;
        } catch (_) {}
      }

      const nowMarker = document.getElementById('home-timeline-now');
      if (nowMarker) {
        try {
          const timeFmt = now.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
          nowMarker.textContent = `Agora · ${timeFmt}`;
        } catch (_) {}
      }
    }

    function setHomeQuickFeedback(message, isError = false) {
      const fb = document.getElementById('home-quick-feedback');
      if (!fb) return;
      fb.textContent = message || '';
      fb.style.color = isError ? 'var(--status-danger)' : 'var(--status-ok)';
      fb.classList.toggle('is-visible', Boolean(message));
    }

    function setHomeQuickMode(nextMode) {
      homeQuickMode = ['note', 'research', 'cmd'].includes(nextMode) ? nextMode : 'note';
      const placeholders = {
        note: 'Anote uma ideia ou crie uma tarefa...',
        research: 'O que você quer pesquisar a fundo hoje?',
        cmd: 'Digite um termo para abrir a paleta (Ctrl+K)...'
      };
      const labels = {
        note: 'Salvar nota',
        research: 'Iniciar pesquisa',
        cmd: 'Abrir comandos'
      };
      document.querySelectorAll('[data-home-quick-mode]').forEach((btn) => {
        btn.classList.toggle('is-active', btn.getAttribute('data-home-quick-mode') === homeQuickMode);
      });
      const input = document.getElementById('home-quick-input');
      if (input) input.placeholder = placeholders[homeQuickMode];
      const submitBtn = document.getElementById('home-quick-submit');
      if (submitBtn) submitBtn.textContent = labels[homeQuickMode];
    }

    async function handleHomeCommandSubmit(ev) {
      ev.preventDefault();
      const input = document.getElementById('home-quick-input');
      if (!input) return;
      const text = input.value.trim();

      if (homeQuickMode === 'cmd') {
        if (typeof window.openCommandPalette === 'function') {
          window.openCommandPalette();
          const palInput = document.getElementById('cmd-palette-input');
          if (palInput && text) {
            palInput.value = text;
            if (typeof window.filterCommandPalette === 'function') {
              window.filterCommandPalette(text);
            }
          }
        }
        return;
      }

      if (!text) {
        input.focus();
        return;
      }

      const submitBtn = document.getElementById('home-quick-submit');
      if (submitBtn) submitBtn.disabled = true;

      try {
        if (homeQuickMode === 'note') {
          const shortTitle = text.length > 56 ? text.slice(0, 56).trim() : text;
          const res = await fetch('/api/v1/google/quick-capture', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              title: shortTitle,
              body: text,
              tags: ['home', 'quick-capture']
            })
          });
          const data = await res.json();
          if (!res.ok || data.status !== 'success') {
            throw new Error(data.message || ('HTTP ' + res.status));
          }
          input.value = '';
          setHomeQuickFeedback(`Nota salva no cofre local (${shortTitle}).`);
          if (typeof window.showToast === 'function') {
            window.showToast('Anotação salva no cofre local!', 'success');
          }
        } else if (homeQuickMode === 'research') {
          const res = await fetch('/api/v1/research/missions', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ question: text })
          });
          const data = await res.json();
          if (!res.ok || data.status !== 'success') {
            throw new Error(data.message || ('HTTP ' + res.status));
          }
          input.value = '';
          setHomeQuickFeedback(`Pesquisa iniciada: "${text}". Abrindo Pesquisa...`);
          loadHomeDailySurface();
          if (typeof window.switchTab === 'function') {
            setTimeout(() => window.switchTab('tab-research'), 450);
          }
        }
      } catch (err) {
        setHomeQuickFeedback(`Não foi possível concluir: ${err.message}`, true);
        if (typeof window.showToast === 'function') {
          window.showToast('Erro: ' + err.message, 'error');
        }
      } finally {
        if (submitBtn) submitBtn.disabled = false;
      }
    }

    function renderHomeTimelineAndTasks(briefing) {
      const timelineList = document.getElementById('home-timeline-list');
      const tasksList = document.getElementById('home-tasks-list');
      const tasksCounter = document.getElementById('home-tasks-counter');
      const tasksFill = document.getElementById('home-tasks-progress-fill');

      const events = Array.isArray(briefing.upcoming_events) ? briefing.upcoming_events : [];
      const tasks = Array.isArray(briefing.pending_tasks) ? briefing.pending_tasks : [];

      if (timelineList) {
        const nowMarker = timelineList.querySelector('.home-now-marker');
        timelineList.innerHTML = '';
        if (nowMarker) timelineList.appendChild(nowMarker);

        if (events.length === 0) {
          const emptyEl = document.createElement('div');
          emptyEl.className = 'home-clean-row';
          emptyEl.innerHTML = '<span class="home-section-sub">Nenhum compromisso restante na agenda de hoje.</span>';
          timelineList.appendChild(emptyEl);
        } else {
          events.slice(0, 5).forEach((ev) => {
            const rawStart = String(ev.start_time || ev.start || '').trim();
            const timeMatch = rawStart.match(/(\d{2}:\d{2})/);
            const timeStr = timeMatch ? timeMatch[1] : (rawStart.slice(0, 8) || 'Hoje');
            const titleStr = ev.summary || ev.title || 'Compromisso';
            const row = document.createElement('div');
            row.className = 'home-timeline-event';
            row.innerHTML = `
              <div class="home-ev-main">
                <span class="home-ev-time">${escHome(timeStr)}</span>
                <span class="home-ev-title">${escHome(titleStr)}</span>
              </div>
              <span class="home-ev-meta">Google Agenda</span>
            `;
            timelineList.appendChild(row);
          });
        }
      }

      if (tasksList) {
        if (tasks.length === 0) {
          tasksList.innerHTML = '<div class="home-clean-row"><span class="home-section-sub">Nenhuma tarefa pendente no momento.</span></div>';
          if (tasksCounter) tasksCounter.textContent = 'Tudo em dia';
          if (tasksFill) tasksFill.style.width = '100%';
        } else {
          let doneCount = 0;
          tasksList.innerHTML = tasks.slice(0, 6).map((tk) => {
            const isDone = String(tk.status || '').toLowerCase() === 'completed';
            if (isDone) doneCount++;
            const due = tk.due ? String(tk.due).slice(0, 10) : 'Hoje';
            return `
              <div class="home-clean-row">
                <span class="home-ev-title">${escHome(tk.title || 'Tarefa')}</span>
                <span class="home-ev-meta tabular">${escHome(isDone ? 'Concluída' : due)}</span>
              </div>
            `;
          }).join('');
          const pct = Math.round((doneCount / tasks.length) * 100);
          if (tasksCounter) tasksCounter.textContent = `${tasks.length} pendente(s)`;
          if (tasksFill) tasksFill.style.width = `${pct}%`;
        }
      }
    }

    function renderHomeRecentResearch(missionsPayload) {
      const container = document.getElementById('home-recent-research-list');
      if (!container) return;
      const missions = (missionsPayload && Array.isArray(missionsPayload.missions))
        ? missionsPayload.missions
        : [];
      if (missions.length === 0) {
        container.innerHTML = '<div class="home-clean-row"><span class="home-section-sub">Nenhuma pesquisa salva ainda — selecione Pesquisar acima para iniciar.</span></div>';
        return;
      }
      container.innerHTML = missions.slice(0, 4).map((m) => {
        const title = m.question || m.title || m.run_id || 'Pesquisa';
        const status = m.status || 'concluída';
        return `
          <button type="button" class="home-clean-row-btn" data-open-research="true">
            <span class="home-ev-title">${escHome(title)}</span>
            <span class="home-ev-meta">${escHome(status)}</span>
          </button>
        `;
      }).join('');
    }

    function renderHomeInlineApproval(proposalsPayload, briefingPendingCount) {
      const proposals = (proposalsPayload && Array.isArray(proposalsPayload.proposals))
        ? proposalsPayload.proposals.filter((p) => String(p.status || 'pending').toLowerCase() === 'pending')
        : [];
      const count = proposals.length || Number(briefingPendingCount || 0);

      const topSep = document.getElementById('home-greeting-inbox-sep');
      const topPill = document.getElementById('home-greeting-inbox-pill');
      const banner = document.getElementById('home-inline-approval');

      if (count <= 0) {
        homeInlineProposalId = null;
        if (topSep) topSep.classList.add('is-hidden');
        if (topPill) topPill.classList.add('is-hidden');
        if (banner) banner.classList.add('is-hidden');
        return;
      }

      if (topSep) topSep.classList.remove('is-hidden');
      if (topPill) {
        topPill.classList.remove('is-hidden');
        topPill.textContent = count === 1 ? '1 ação esperando aprovação' : `${count} ações esperando aprovação`;
      }

      if (banner && proposals.length > 0) {
        const first = proposals[0];
        homeInlineProposalId = first.id || first.proposal_id || null;
        const titleEl = document.getElementById('home-inline-approval-title');
        const subEl = document.getElementById('home-inline-approval-sub');
        if (titleEl) titleEl.textContent = first.summary || first.title || first.action || 'Ação aguardando sua aprovação';
        if (subEl) subEl.textContent = first.account_email ? `Conta: ${first.account_email}` : 'Revise ou aprove diretamente.';
        banner.classList.remove('is-hidden');
      } else if (banner) {
        banner.classList.add('is-hidden');
      }
    }

    async function loadHomeDailySurface() {
      updateHomeClockAndGreeting();
      try {
        const [briefRes, inboxRes, researchRes] = await Promise.allSettled([
          fetch('/api/v1/google/briefing'),
          fetch('/api/v1/inbox/proposals'),
          fetch('/api/v1/research/missions')
        ]);

        let briefing = {};
        if (briefRes.status === 'fulfilled' && briefRes.value.ok) {
          briefing = await briefRes.value.json();
        }
        let inboxData = {};
        if (inboxRes.status === 'fulfilled' && inboxRes.value.ok) {
          inboxData = await inboxRes.value.json();
        }
        let researchData = {};
        if (researchRes.status === 'fulfilled' && researchRes.value.ok) {
          researchData = await researchRes.value.json();
        }

        const connectedEl = document.getElementById('home-day-connected');
        const disconnectedEl = document.getElementById('home-day-disconnected');
        const greetingDayEl = document.getElementById('home-greeting-day-text');

        const isConnected = Boolean(briefing && briefing.oauth_connected);
        if (connectedEl) connectedEl.classList.toggle('is-hidden', !isConnected);
        if (disconnectedEl) disconnectedEl.classList.toggle('is-hidden', isConnected);

        if (isConnected) {
          const evCount = Array.isArray(briefing.upcoming_events) ? briefing.upcoming_events.length : 0;
          const tkCount = Array.isArray(briefing.pending_tasks) ? briefing.pending_tasks.length : 0;
          if (greetingDayEl) {
            greetingDayEl.textContent = `${evCount} compromisso(s) hoje · ${tkCount} tarefa(s)`;
          }
          renderHomeTimelineAndTasks(briefing);
        } else {
          const missionsCount = Array.isArray(researchData.missions) ? researchData.missions.length : 0;
          if (greetingDayEl) {
            greetingDayEl.textContent = missionsCount > 0
              ? `${missionsCount} pesquisa(s) no histórico · conta Google desconectada`
              : 'Dia livre · conecte sua conta Google quando quiser';
          }
          renderHomeRecentResearch(researchData);
        }

        renderHomeInlineApproval(inboxData, briefing.pending_inbox_count);
      } catch (err) {
        console.warn('Falha ao atualizar painel Seu Dia', err);
      }
    }

    async function approveHomeInlineProposal() {
      if (!homeInlineProposalId) {
        if (typeof window.switchTab === 'function') window.switchTab('tab-agent-inbox');
        return;
      }
      try {
        const res = await fetch(`/api/v1/inbox/proposals/${encodeURIComponent(homeInlineProposalId)}/approve`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({})
        });
        const data = await res.json();
        if (res.ok && data.status === 'approved') {
          if (typeof window.showToast === 'function') window.showToast('Ação aprovada com sucesso!', 'success');
          loadHomeDailySurface();
          if (typeof window.refreshInboxBadgeCount === 'function') window.refreshInboxBadgeCount();
          return;
        }
        // If Gravity Lock or extra confirmation is needed, route cleanly to Aprovações tab
        if (typeof window.switchTab === 'function') window.switchTab('tab-agent-inbox');
      } catch (_) {
        if (typeof window.switchTab === 'function') window.switchTab('tab-agent-inbox');
      }
    }

    function renderHomeModelPickerList(filterQuery = '') {
      const listEl = document.getElementById('home-model-picker-list');
      if (!listEl) return;

      const q = String(filterQuery || '').trim().toLowerCase();
      const currentModel = String(window.currentHermesMasterModel || '').trim();
      const favorites = (() => {
        try {
          const raw = localStorage.getItem('souls.cloud_favorites');
          const parsed = raw ? JSON.parse(raw) : [];
          return Array.isArray(parsed) ? new Set(parsed) : new Set();
        } catch (_) {
          return new Set();
        }
      })();

      const authed = homeModelPickerCatalog.authedSlugs;
      const cloudItems = (homeModelPickerCatalog.cloud || []).filter((m) => {
        const id = String(m.canonical_id || '').toLowerCase();
        const name = String(m.display_name || '').toLowerCase();
        const prov = String(m.provider || '').toLowerCase();
        if (q && !id.includes(q) && !name.includes(q) && !prov.includes(q)) return false;
        if (authed.size === 0) return true;
        const gws = Array.isArray(m.available_gateways) ? m.available_gateways : [m.provider];
        return favorites.has(m.canonical_id) || gws.some((g) => authed.has(String(g).toLowerCase())) || m.canonical_id === currentModel;
      });

      const localItems = (homeModelPickerCatalog.local || []).filter((m) => {
        const id = String(m.name || m.model || '').toLowerCase();
        return !q || id.includes(q) || 'local'.includes(q);
      });

      let html = '';

      if (cloudItems.length > 0) {
        html += '<div class="home-model-group-lbl">Provedores Conectados &amp; Recomendados</div>';
        cloudItems.slice(0, 14).forEach((m) => {
          const cid = m.canonical_id || '';
          const gws = Array.isArray(m.available_gateways) ? m.available_gateways : [m.provider || 'nous'];
          const preferredProv = gws.find((g) => authed.has(String(g).toLowerCase())) || m.provider || 'nous';
          const isCur = cid === currentModel;
          const cost = m.is_free ? 'Gratuito' : (Number.isFinite(Number(m.blended_cost)) ? `$${Number(m.blended_cost).toFixed(2)}/1M` : '--');
          const tag = favorites.has(cid) ? 'Favorito' : (m.pareto_tag || 'Recomendado');
          html += `
            <button type="button" class="home-model-opt ${isCur ? 'is-selected' : ''}" data-pick-home-model="${escHome(cid)}" data-pick-home-provider="${escHome(preferredProv)}">
              <div>
                <div class="home-model-opt-id">${escHome(cid)}</div>
                <div class="home-model-opt-sub">${escHome(preferredProv)} &bull; ${escHome(tag)}</div>
              </div>
              <span class="home-model-opt-cost">${isCur ? 'Padrão atual' : escHome(cost)}</span>
            </button>
          `;
        });
      }

      if (localItems.length > 0) {
        html += '<div class="home-model-group-lbl">Modelos no Meu PC ($0 Local)</div>';
        localItems.slice(0, 10).forEach((m) => {
          const id = m.name || m.model || '';
          const isCur = id === currentModel;
          const hw = m.target || 'Local';
          const sz = m.size_mb ? `${(Number(m.size_mb) / 1024).toFixed(1)} GB` : '';
          html += `
            <button type="button" class="home-model-opt ${isCur ? 'is-selected' : ''}" data-pick-home-model="${escHome(id)}" data-pick-home-provider="custom">
              <div>
                <div class="home-model-opt-id">${escHome(id)}</div>
                <div class="home-model-opt-sub">${escHome(hw)}${sz ? ' · ' + escHome(sz) : ''}</div>
              </div>
              <span class="home-model-opt-cost u-text-green">${isCur ? 'Padrão atual' : '$0 local'}</span>
            </button>
          `;
        });
      }

      if (!html) {
        html = '<div class="home-section-sub">Nenhum modelo encontrado para esse filtro.</div>';
      }

      listEl.innerHTML = html;
    }

    async function openHomeModelPickerModal() {
      const modal = document.getElementById('home-model-picker-modal');
      const listEl = document.getElementById('home-model-picker-list');
      const searchEl = document.getElementById('home-model-search');
      if (!modal || !listEl) return;

      modal.style.display = 'flex';
      modal.classList.add('is-open');
      listEl.innerHTML = '<div class="home-section-sub">Carregando modelos disponíveis...</div>';
      if (searchEl) {
        searchEl.value = '';
        setTimeout(() => searchEl.focus(), 40);
      }

      try {
        const [cloudRes, localRes] = await Promise.allSettled([
          fetch('/api/v1/cloud/models?limit=40'),
          fetch('/api/v1/models/local')
        ]);

        let cloudModels = [];
        if (cloudRes.status === 'fulfilled' && cloudRes.value.ok) {
          const cData = await cloudRes.value.json();
          cloudModels = Array.isArray(cData.models) ? cData.models : [];
        }
        let localModels = [];
        if (localRes.status === 'fulfilled' && localRes.value.ok) {
          const lData = await localRes.value.json();
          localModels = Array.isArray(lData.models) ? lData.models : [];
        }

        const authedSlugs = new Set();
        const gateways = window.cachedHermesCustoms && Array.isArray(window.cachedHermesCustoms.gateways)
          ? window.cachedHermesCustoms.gateways
          : [];
        gateways.forEach((g) => {
          if (g.authenticated && g.id && g.id !== 'custom') {
            authedSlugs.add(String(g.id).toLowerCase());
          }
        });

        homeModelPickerCatalog = { cloud: cloudModels, local: localModels, authedSlugs };
        renderHomeModelPickerList('');
      } catch (err) {
        listEl.innerHTML = `<div class="home-section-sub">Erro ao carregar catálogo: ${escHome(err.message)}</div>`;
      }
    }

    function closeHomeModelPickerModal() {
      const modal = document.getElementById('home-model-picker-modal');
      if (!modal) return;
      modal.classList.remove('is-open');
      modal.style.display = 'none';
    }

    async function applyHomeDefaultModelSelection(modelId, providerId) {
      if (!modelId) return;
      try {
        const res = await fetch('/api/v1/settings/hermes-preset', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            preset_id: 'frontier_balanced',
            model_override: modelId,
            provider: providerId || 'nous',
            unpin_fallback_sessions: true
          })
        });
        const data = await res.json();
        if (!res.ok || (data.status && data.status !== 'success')) {
          throw new Error(data.message || ('HTTP ' + res.status));
        }
        closeHomeModelPickerModal();
        if (typeof window.showToast === 'function') {
          window.showToast(`Assistente padrão atualizado para ${modelId} (novas sessões).`, 'success');
        }
        if (typeof window.fetchTelemetry === 'function') {
          window.fetchTelemetry(true);
        }
      } catch (err) {
        if (typeof window.showToast === 'function') {
          window.showToast('Falha ao atualizar modelo padrão: ' + err.message, 'error');
        }
      }
    }

    function initHomeStudioSurface() {
      updateHomeClockAndGreeting();
      setHomeQuickMode('note');

      const form = document.getElementById('home-command-deck');
      if (form) form.addEventListener('submit', handleHomeCommandSubmit);

      const quickInput = document.getElementById('home-quick-input');
      if (quickInput) {
        quickInput.addEventListener('keydown', (e) => {
          if (e.key === 'Tab') {
            e.preventDefault();
            const order = ['note', 'research', 'cmd'];
            const idx = order.indexOf(homeQuickMode);
            setHomeQuickMode(order[(idx + 1) % order.length]);
          }
        });
      }

      document.querySelectorAll('[data-home-quick-mode]').forEach((btn) => {
        btn.addEventListener('click', () => {
          setHomeQuickMode(btn.getAttribute('data-home-quick-mode'));
          if (quickInput) quickInput.focus();
        });
      });

      document.querySelectorAll('[data-home-chip-fill]').forEach((chip) => {
        chip.addEventListener('click', () => {
          const mode = chip.getAttribute('data-home-chip-mode') || 'note';
          setHomeQuickMode(mode);
          if (quickInput) {
            quickInput.value = chip.getAttribute('data-home-chip-fill') || '';
            quickInput.focus();
          }
        });
      });

      const approveBtn = document.getElementById('btn-home-inline-approve');
      if (approveBtn) approveBtn.addEventListener('click', approveHomeInlineProposal);

      const openPickerBtn = document.getElementById('btn-open-home-model-picker');
      if (openPickerBtn) openPickerBtn.addEventListener('click', openHomeModelPickerModal);

      const closePickerBtn = document.getElementById('btn-close-home-model-picker');
      if (closePickerBtn) closePickerBtn.addEventListener('click', closeHomeModelPickerModal);

      const modal = document.getElementById('home-model-picker-modal');
      if (modal) {
        modal.addEventListener('click', (e) => {
          if (e.target === modal) closeHomeModelPickerModal();
        });
      }

      const searchEl = document.getElementById('home-model-search');
      if (searchEl) {
        searchEl.addEventListener('input', (e) => {
          renderHomeModelPickerList(e.target.value);
        });
      }

      const listEl = document.getElementById('home-model-picker-list');
      if (listEl) {
        listEl.addEventListener('click', (e) => {
          const opt = e.target.closest('[data-pick-home-model]');
          if (!opt) return;
          applyHomeDefaultModelSelection(
            opt.getAttribute('data-pick-home-model'),
            opt.getAttribute('data-pick-home-provider')
          );
        });
      }

      const researchList = document.getElementById('home-recent-research-list');
      if (researchList) {
        researchList.addEventListener('click', (e) => {
          const btn = e.target.closest('[data-open-research]');
          if (btn && typeof window.switchTab === 'function') {
            window.switchTab('tab-research');
          }
        });
      }

      // Shared accessible (i) popovers
      const infoPopover = document.getElementById('shared-info-popover');
      let activeInfoBtn = null;
      const closeInfoPopover = () => {
        if (infoPopover) infoPopover.classList.remove('is-open');
        if (activeInfoBtn) activeInfoBtn.setAttribute('aria-expanded', 'false');
        activeInfoBtn = null;
      };

      document.addEventListener('click', (e) => {
        const infoBtn = e.target.closest('.home-info-btn');
        if (infoBtn && infoPopover) {
          e.stopPropagation();
          if (activeInfoBtn === infoBtn && infoPopover.classList.contains('is-open')) {
            closeInfoPopover();
            return;
          }
          if (activeInfoBtn) activeInfoBtn.setAttribute('aria-expanded', 'false');
          activeInfoBtn = infoBtn;
          infoBtn.setAttribute('aria-expanded', 'true');
          const tEl = document.getElementById('shared-info-popover-title');
          const bEl = document.getElementById('shared-info-popover-body');
          if (tEl) tEl.textContent = infoBtn.getAttribute('data-info-title') || '';
          if (bEl) bEl.textContent = infoBtn.getAttribute('data-info-body') || '';
          infoPopover.classList.add('is-open');
          const r = infoBtn.getBoundingClientRect();
          const left = Math.min(window.innerWidth - 314, Math.max(12, r.left - 12));
          const top = Math.min(window.innerHeight - 165, r.bottom + 8);
          infoPopover.style.left = left + 'px';
          infoPopover.style.top = top + 'px';
          return;
        }
        if (infoPopover && !infoPopover.contains(e.target)) {
          closeInfoPopover();
        }
      });

      document.addEventListener('keydown', (e) => {
        if (e.key === 'Escape') {
          closeInfoPopover();
          closeHomeModelPickerModal();
        }
      });

      setInterval(updateHomeClockAndGreeting, 30000);
      loadHomeDailySurface();
    }

    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', initHomeStudioSurface, { once: true });
    } else {
      initHomeStudioSurface();
    }

    window.loadHomeDailySurface = loadHomeDailySurface;
    window.openHomeModelPickerModal = openHomeModelPickerModal;
    window.closeHomeModelPickerModal = closeHomeModelPickerModal;
