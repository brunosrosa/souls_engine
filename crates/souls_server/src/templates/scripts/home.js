    // =========================================================================
    // TELA INÍCIO — MONOLITH NOIR VIVO (SOUL VOICE, DECK, PICKER, CANVASES)
    // =========================================================================

    let homeQuickMode = 'note';
    let homeInlineProposalId = null;
    let homeModelPickerCatalog = { cloud: [], local: [], authedSlugs: new Set() };
    let homeModelActiveTab = 'all';
    let homeModelKbdIdx = 0;
    let homeFreeIncludeUnauthed = false;
    let homeCmdMatches = [];
    let homeCmdAcIdx = 0;

    const HOME_QUICK_COMMANDS = [
      { cmd: 'trocar modelo', hint: 'Escolher assistente padrão, favoritos e ofertas', run: () => openHomeModelPickerModal('all') },
      { cmd: 'ver modelos gratuitos', hint: 'Listar modelos em nuvem $0 ordenados por qualidade', run: () => openHomeModelPickerModal('free') },
      { cmd: 'ver ofertas na nuvem', hint: 'Filtrar modelos com desconto ativo (ex.: -80%)', run: () => { if (typeof switchTab === 'function') switchTab('tab-local'); if (typeof switchLocalSubtab === 'function') switchLocalSubtab('cloud'); if (typeof setCloudProviderFilter === 'function') setTimeout(() => setCloudProviderFilter('deals'), 80); } },
      { cmd: 'abrir cloud arena', hint: 'Comparar preços, benchmarks e projeção mensal', run: () => { if (typeof switchTab === 'function') switchTab('tab-local'); if (typeof switchLocalSubtab === 'function') switchLocalSubtab('cloud'); } },
      { cmd: 'modelos sem retenção zdr', hint: 'Filtrar rotas Zero Data Retention na nuvem', run: () => { if (typeof switchTab === 'function') switchTab('tab-local'); if (typeof switchLocalSubtab === 'function') switchLocalSubtab('cloud'); if (typeof setCloudProviderFilter === 'function') setTimeout(() => setCloudProviderFilter('zdr'), 80); } },
      { cmd: 'sincronizar tarifas', hint: 'Atualizar catálogo, ofertas e benchmarks agora', run: () => { if (typeof switchTab === 'function') switchTab('tab-local'); if (typeof switchLocalSubtab === 'function') switchLocalSubtab('cloud'); if (typeof syncCloudArena === 'function') syncCloudArena(); } },
      { cmd: 'nova pesquisa', hint: 'Abrir Pesquisa Profunda com plano editável', run: () => { if (typeof switchTab === 'function') switchTab('tab-research'); } },
      { cmd: 'abrir minha vida', hint: 'Agenda, e-mails, tarefas e resumo diário Google', run: () => { if (typeof switchTab === 'function') switchTab('tab-google-hub'); } },
      { cmd: 'ver aprovações', hint: 'Revisar ações pendentes antes do envio', run: () => { if (typeof switchTab === 'function') switchTab('tab-agent-inbox'); } },
      { cmd: 'abrir configurações', hint: 'Personalizar voz, perfil padrão e hardware', run: () => { if (typeof switchTab === 'function') switchTab('tab-settings'); } },
      { cmd: 'alternar modo avançado', hint: 'Revelar ou ocultar o grupo Laboratório', run: () => { if (typeof toggleSoulsUiMode === 'function') toggleSoulsUiMode(); } },
      { cmd: 'abrir conexões', hint: 'Conectar Conta Google e chaves de IA', run: () => { if (typeof switchTab === 'function') switchTab('tab-connections'); } },
      { cmd: 'saúde do pc', hint: 'Ver temperatura, memória livre e tarefas em espera', run: () => { if (typeof togglePcHealthPopover === 'function') togglePcHealthPopover(); } }
    ];

    let homeVoiceLines = [];
    let homeVoiceIdx = 0;
    let homeDetectedName = null;
    let homeVoiceTypeTimer = null;

    const HOME_CONSTEL_PTS = [];
    let homeConstelCounts = { facts: 0, notes: 0, graph: 0, raw: 0 };
    let homeConstelRafStarted = false;
    window._soulsTempHistory = window._soulsTempHistory || [];

    function escHome(val) {
      if (typeof window.escapeHtml === 'function') return window.escapeHtml(val);
      return String(val == null ? '' : val)
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;')
        .replace(/'/g, '&#39;');
    }

    function getStoredNickname() {
      try {
        return (localStorage.getItem('souls.user_nickname') || '').trim();
      } catch (_) {
        return '';
      }
    }

    function getStoredVoiceTone() {
      try {
        const t = localStorage.getItem('souls.voice_tone');
        if (t === 'parceiro' || t === 'direto' || t === 'calmo') return t;
      } catch (_) {}
      return 'parceiro';
    }

    function getCloudFavoritesSet() {
      try {
        const raw = localStorage.getItem('souls.cloud_favorites');
        const parsed = raw ? JSON.parse(raw) : [];
        return Array.isArray(parsed) ? new Set(parsed.filter(Boolean)) : new Set();
      } catch (_) {
        return new Set();
      }
    }

    function saveCloudFavoritesSet(favSet) {
      try {
        localStorage.setItem('souls.cloud_favorites', JSON.stringify(Array.from(favSet)));
      } catch (_) {}
    }

    function getRecentModelsList() {
      try {
        const raw = localStorage.getItem('souls.recent_models');
        const parsed = raw ? JSON.parse(raw) : [];
        return Array.isArray(parsed) ? parsed.filter((x) => x && x.id).slice(0, 4) : [];
      } catch (_) {
        return [];
      }
    }

    function fireHomeSoulRipple() {
      const ripple = document.getElementById('home-soul-ripple');
      if (!ripple) return;
      ripple.classList.remove('is-firing');
      void ripple.offsetWidth;
      ripple.classList.add('is-firing');
    }
    window.fireHomeSoulRipple = fireHomeSoulRipple;

    function updateHomeClockAndGreeting() {
      const now = new Date();
      const hour = now.getHours();
      const greeting = hour < 12 ? 'Bom dia' : (hour < 18 ? 'Boa tarde' : 'Boa noite');
      const prefixEl = document.getElementById('home-greeting-prefix');
      const nickBtn = document.getElementById('home-greeting-nick-btn');
      const effectiveName = getStoredNickname() || homeDetectedName || '';

      if (prefixEl) {
        prefixEl.textContent = effectiveName ? `${greeting},` : greeting;
      }
      if (nickBtn) {
        if (effectiveName) {
          nickBtn.textContent = effectiveName;
          nickBtn.classList.remove('is-hidden');
        } else {
          nickBtn.textContent = '';
          nickBtn.classList.add('is-hidden');
        }
      }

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

    function renderHomeSoulVoiceLine(instant = false) {
      const voiceEl = document.getElementById('home-soul-voice-text');
      if (!voiceEl) return;
      if (homeVoiceTypeTimer) {
        clearTimeout(homeVoiceTypeTimer);
        homeVoiceTypeTimer = null;
      }
      const text = (homeVoiceLines.length > 0
        ? homeVoiceLines[homeVoiceIdx % homeVoiceLines.length]
        : '') || 'Motor local pronto para ajudar no que precisar.';

      const isSobrio = document.documentElement.getAttribute('data-motion-level') === 'sobrio';
      if (instant || isSobrio) {
        voiceEl.textContent = text;
        return;
      }

      let cursor = 0;
      voiceEl.textContent = '';
      const step = () => {
        cursor += 3;
        voiceEl.textContent = text.slice(0, cursor);
        if (cursor < text.length) {
          homeVoiceTypeTimer = setTimeout(step, 16);
        } else {
          homeVoiceTypeTimer = null;
        }
      };
      homeVoiceTypeTimer = setTimeout(step, 90);
    }

    async function loadHomeSoulVoice(options = {}) {
      const tone = getStoredVoiceTone();
      const nick = getStoredNickname();
      const params = new URLSearchParams();
      params.set('tone', tone);
      if (nick) params.set('nickname', nick);
      if (options.refresh) params.set('refresh', 'true');
      if (options.useSlm) params.set('use_slm', 'true');

      try {
        const res = await fetch(`/api/v1/system/soul-voice?${params.toString()}`);
        if (!res.ok) return;
        const data = await res.json();
        const v = data && data.voice;
        if (!v) return;

        homeDetectedName = v.detected_name || null;
        homeVoiceLines = Array.isArray(v.lines) && v.lines.length > 0
          ? v.lines
          : (v.active_line ? [v.active_line] : []);
        homeVoiceIdx = 0;

        const srcTag = document.getElementById('home-voice-source-tag');
        if (srcTag) {
          srcTag.classList.toggle('is-hidden', v.source !== 'local_slm_cpu');
        }
        const metaEl = document.getElementById('soul-pop-source-meta');
        if (metaEl) {
          if (v.source === 'local_slm_cpu') {
            metaEl.textContent = 'Frase via SLM CPU (0 MB VRAM)';
          } else if (v.detected_name) {
            metaEl.textContent = `Perfil local (${v.detected_name})`;
          } else {
            metaEl.textContent = 'Voz local instantânea';
          }
        }

        updateHomeClockAndGreeting();
        renderHomeSoulVoiceLine(Boolean(options.instant));
      } catch (err) {
        console.warn('Falha ao carregar voz do Soul:', err);
      }
    }
    window.loadHomeSoulVoice = loadHomeSoulVoice;

    function syncSoulIdentityControls() {
      const nick = getStoredNickname();
      const nickInput = document.getElementById('soul-nick-input');
      if (nickInput && nickInput.value !== nick) nickInput.value = nick;
      const cfgNickInput = document.getElementById('cfg-soul-nickname');
      if (cfgNickInput && cfgNickInput.value !== nick) cfgNickInput.value = nick;

      const tone = getStoredVoiceTone();
      document.querySelectorAll('#soul-tone-pills [data-soul-tone]').forEach((btn) => {
        btn.classList.toggle('is-active', btn.getAttribute('data-soul-tone') === tone);
      });
      document.querySelectorAll('#cfg-soul-tone [data-cfg-soul-tone]').forEach((btn) => {
        btn.classList.toggle('is-active', btn.getAttribute('data-cfg-soul-tone') === tone);
      });

      const motion = typeof window.getSoulsMotionLevel === 'function'
        ? window.getSoulsMotionLevel()
        : (document.documentElement.getAttribute('data-motion-level') || 'vivo');
      document.querySelectorAll('#soul-motion-pills [data-motion-target]').forEach((btn) => {
        btn.classList.toggle('is-active', btn.getAttribute('data-motion-target') === motion);
      });
      document.querySelectorAll('#cfg-soul-motion [data-cfg-motion-target]').forEach((btn) => {
        btn.classList.toggle('is-active', btn.getAttribute('data-cfg-motion-target') === motion);
      });
    }

    function closeSoulIdentityPopover() {
      const pop = document.getElementById('soul-identity-popover');
      const coreBtn = document.getElementById('home-soul-core');
      if (pop) pop.classList.remove('is-open');
      if (coreBtn) coreBtn.setAttribute('aria-expanded', 'false');
    }

    function openSoulIdentityPopover(anchorEl) {
      const pop = document.getElementById('soul-identity-popover');
      const infoPop = document.getElementById('shared-info-popover');
      if (infoPop) infoPop.classList.remove('is-open');
      if (!pop) return;

      const wasOpen = pop.classList.contains('is-open');
      if (wasOpen && !anchorEl) {
        closeSoulIdentityPopover();
        return;
      }

      syncSoulIdentityControls();
      const anchor = anchorEl || document.getElementById('home-soul-core') || document.getElementById('home-editorial-header');
      if (anchor) {
        const r = anchor.getBoundingClientRect();
        const left = Math.min(window.innerWidth - 344, Math.max(12, r.left));
        const top = Math.min(window.innerHeight - 285, r.bottom + 10);
        pop.style.left = left + 'px';
        pop.style.top = top + 'px';
      }
      pop.classList.add('is-open');
      const coreBtn = document.getElementById('home-soul-core');
      if (coreBtn) coreBtn.setAttribute('aria-expanded', 'true');
    }
    window.openSoulIdentityPopover = openSoulIdentityPopover;

    function setHomeQuickFeedback(message, isError = false) {
      const fb = document.getElementById('home-quick-feedback');
      if (!fb) return;
      fb.textContent = message || '';
      fb.style.color = isError ? 'var(--status-danger)' : 'var(--status-ok)';
      fb.classList.toggle('is-visible', Boolean(message));
    }

    function positionHomeDeckSlider() {
      const wrap = document.getElementById('home-deck-modes');
      const slider = document.getElementById('home-deck-mode-slider');
      if (!wrap || !slider) return;
      const active = wrap.querySelector('.home-deck-mode-btn.is-active');
      if (active && active.offsetWidth > 0) {
        slider.style.width = active.offsetWidth + 'px';
        slider.style.transform = `translateX(${active.offsetLeft - 3}px)`;
      }
    }

    function updateHomeCommandAutocomplete() {
      const input = document.getElementById('home-quick-input');
      const ghost = document.getElementById('home-quick-ghost');
      const box = document.getElementById('home-cmd-autocomplete');
      if (!input || !box) return;

      if (homeQuickMode !== 'cmd') {
        homeCmdMatches = [];
        box.classList.add('is-hidden');
        box.innerHTML = '';
        if (ghost) {
          ghost.textContent = '';
          ghost.classList.add('is-hidden');
        }
        return;
      }

      const raw = input.value || '';
      const q = raw.trim().toLowerCase();
      homeCmdMatches = q
        ? HOME_QUICK_COMMANDS.filter((c) => c.cmd.includes(q) || c.hint.toLowerCase().includes(q))
        : HOME_QUICK_COMMANDS.slice(0, 6);

      if (homeCmdAcIdx >= homeCmdMatches.length) homeCmdAcIdx = 0;

      if (ghost) {
        const prefixMatch = q
          ? homeCmdMatches.find((c) => c.cmd.startsWith(q) && c.cmd.length > q.length)
          : null;
        if (prefixMatch && raw === raw.trimStart()) {
          ghost.textContent = raw + prefixMatch.cmd.slice(q.length);
          ghost.classList.remove('is-hidden');
        } else {
          ghost.textContent = '';
          ghost.classList.add('is-hidden');
        }
      }

      const focused = document.activeElement === input;
      if ((!focused && !q) || homeCmdMatches.length === 0) {
        box.classList.add('is-hidden');
        box.innerHTML = '';
        return;
      }

      box.innerHTML = homeCmdMatches.slice(0, 6).map((c, idx) => `
        <button type="button" class="home-cmd-ac-item ${idx === homeCmdAcIdx ? 'is-active' : ''}" role="option" data-cmd-ac-idx="${idx}">
          <span class="home-cmd-ac-name">${escHome(c.cmd)}</span>
          <span class="home-cmd-ac-hint">${escHome(c.hint)}</span>
        </button>
      `).join('') + '<div class="home-cmd-ac-foot"><span><kbd class="kbd-chip">Tab</kbd> completar</span><span><kbd class="kbd-chip">Enter</kbd> executar</span></div>';
      box.classList.remove('is-hidden');
    }

    function setHomeQuickMode(nextMode) {
      homeQuickMode = ['note', 'research', 'cmd'].includes(nextMode) ? nextMode : 'note';
      const placeholders = {
        note: 'Anote uma ideia ou tarefa...',
        research: 'O que você quer pesquisar hoje?',
        cmd: 'Digite um comando (ex.: ver ofertas, trocar modelo)...'
      };
      const labels = {
        note: 'Salvar nota',
        research: 'Iniciar pesquisa',
        cmd: 'Executar'
      };
      const icons = {
        note: '#icon-edit',
        research: '#icon-microscope',
        cmd: '#icon-command'
      };
      document.querySelectorAll('[data-home-quick-mode]').forEach((btn) => {
        btn.classList.toggle('is-active', btn.getAttribute('data-home-quick-mode') === homeQuickMode);
      });
      positionHomeDeckSlider();

      const input = document.getElementById('home-quick-input');
      if (input) input.placeholder = placeholders[homeQuickMode];
      const submitBtn = document.getElementById('home-quick-submit');
      if (submitBtn && !submitBtn.classList.contains('is-saved')) {
        submitBtn.textContent = labels[homeQuickMode];
      }
      const glyph = document.getElementById('home-deck-glyph');
      const glyphUse = document.getElementById('home-deck-glyph-use');
      if (glyph && glyphUse) {
        glyph.classList.add('is-swapping');
        setTimeout(() => {
          glyphUse.setAttribute('href', icons[homeQuickMode]);
          glyph.classList.remove('is-swapping');
        }, 120);
      }
      updateHomeCommandAutocomplete();
    }

    function spawnHomeMemoryStar() {
      HOME_CONSTEL_PTS.push({
        x: 142 + (Math.random() - 0.5) * 40,
        y: 66 + (Math.random() - 0.5) * 20,
        vx: (Math.random() - 0.5) * 0.3,
        vy: (Math.random() - 0.5) * 0.3,
        r: 3.1,
        col: '#22D3EE',
        glow: 1.0
      });
      if (HOME_CONSTEL_PTS.length > 64) {
        HOME_CONSTEL_PTS.shift();
      }
    }

    function incrementHomeMemoryVisual() {
      const countEl = document.getElementById('pulse-entities-count');
      if (countEl) {
        const cur = Number.parseInt(String(countEl.textContent || '0').replace(/\D+/g, ''), 10) || 0;
        countEl.textContent = String(cur + 1);
      }
      const wrap = document.getElementById('home-mem-figure-wrap');
      if (wrap) {
        wrap.classList.add('is-pulsing');
        setTimeout(() => wrap.classList.remove('is-pulsing'), 900);
      }
      const notesLbl = document.getElementById('home-mem-notes-lbl');
      if (notesLbl) {
        const curNotes = Number.parseInt(String(notesLbl.textContent || '0').replace(/\D+/g, ''), 10);
        if (Number.isFinite(curNotes)) notesLbl.textContent = `${curNotes + 1} notas`;
      }
    }

    function flySparkToConstellation(originEl) {
      const targetEl = document.getElementById('home-mem-constellation');
      const isSobrio = document.documentElement.getAttribute('data-motion-level') === 'sobrio';
      if (!originEl || !targetEl || isSobrio) {
        spawnHomeMemoryStar();
        incrementHomeMemoryVisual();
        return;
      }
      const a = originEl.getBoundingClientRect();
      const b = targetEl.getBoundingClientRect();
      if (b.width <= 0 || b.height <= 0) {
        spawnHomeMemoryStar();
        incrementHomeMemoryVisual();
        return;
      }
      const x0 = a.left + a.width / 2;
      const y0 = a.top + a.height / 2;
      const x2 = b.left + b.width * 0.55;
      const y2 = b.top + b.height * 0.5;
      const cx = (x0 + x2) / 2;
      const cy = Math.min(y0, y2) - 86;

      const dot = document.createElement('div');
      dot.className = 'souls-fly-spark';
      document.body.appendChild(dot);
      const t0 = performance.now();
      const dur = 560;
      const step = (now) => {
        const p = Math.min(1, (now - t0) / dur);
        const u = 1 - p;
        dot.style.left = (u * u * x0 + 2 * u * p * cx + p * p * x2) + 'px';
        dot.style.top = (u * u * y0 + 2 * u * p * cy + p * p * y2) + 'px';
        dot.style.opacity = String(1 - p * 0.25);
        if (p < 1) {
          requestAnimationFrame(step);
        } else {
          dot.remove();
          spawnHomeMemoryStar();
          incrementHomeMemoryVisual();
        }
      };
      requestAnimationFrame(step);
    }

    async function handleHomeCommandSubmit(ev) {
      ev.preventDefault();
      const input = document.getElementById('home-quick-input');
      if (!input) return;
      const text = input.value.trim();

      if (homeQuickMode === 'cmd') {
        const q = text.toLowerCase();
        const picked = homeCmdMatches[homeCmdAcIdx]
          || HOME_QUICK_COMMANDS.find((c) => c.cmd === q || c.cmd.startsWith(q));
        if (picked && text) {
          input.value = '';
          updateHomeCommandAutocomplete();
          picked.run();
          return;
        }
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
          fireHomeSoulRipple();
          flySparkToConstellation(submitBtn);
          if (submitBtn) {
            submitBtn.classList.add('is-saved');
            submitBtn.textContent = '✓ Salva no cofre';
            setTimeout(() => {
              submitBtn.classList.remove('is-saved');
              setHomeQuickMode(homeQuickMode);
            }, 1600);
          }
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
          fireHomeSoulRipple();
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

    function updateHomeTasksProgress() {
      const rows = Array.from(document.querySelectorAll('#home-tasks-list .home-task-row'));
      const tasksCounter = document.getElementById('home-tasks-counter');
      const tasksFill = document.getElementById('home-tasks-progress-fill');
      if (rows.length === 0) {
        if (tasksCounter) tasksCounter.textContent = 'Tudo em dia';
        if (tasksFill) tasksFill.style.width = '100%';
        return;
      }
      const doneCount = rows.filter((r) => r.classList.contains('is-done')).length;
      const pct = Math.round((doneCount / rows.length) * 100);
      if (tasksCounter) tasksCounter.textContent = `${doneCount}/${rows.length} feitas`;
      if (tasksFill) tasksFill.style.width = `${pct}%`;
    }

    function renderHomeTimelineAndTasks(briefing) {
      const timelineList = document.getElementById('home-timeline-list');
      const tasksList = document.getElementById('home-tasks-list');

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
        } else {
          tasksList.innerHTML = tasks.slice(0, 6).map((tk) => {
            const isDone = String(tk.status || '').toLowerCase() === 'completed';
            const due = tk.due ? String(tk.due).slice(0, 10) : 'Hoje';
            const tid = tk.id || tk.task_id || '';
            const title = tk.title || 'Tarefa';
            return `
              <button type="button" class="home-task-row ${isDone ? 'is-done' : ''}" data-home-task-id="${escHome(tid)}" data-home-task-title="${escHome(title)}">
                <span class="home-task-left">
                  <span class="home-task-chk" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3"><polyline points="20 6 9 17 4 12"/></svg></span>
                  <span class="home-ev-title">${escHome(title)}</span>
                </span>
                <span class="home-ev-meta tabular">${escHome(isDone ? 'Concluída' : due)}</span>
              </button>
            `;
          }).join('');
        }
        updateHomeTasksProgress();
      }
    }

    async function handleHomeTaskClick(btn) {
      const wasDone = btn.classList.contains('is-done');
      const taskId = btn.getAttribute('data-home-task-id') || '';
      const taskTitle = btn.getAttribute('data-home-task-title') || 'Tarefa';
      btn.classList.toggle('is-done', !wasDone);
      updateHomeTasksProgress();
      fireHomeSoulRipple();

      if (!wasDone && taskId) {
        try {
          const res = await fetch('/api/v1/google/tasks', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              action: 'complete',
              task_id: taskId,
              title: taskTitle
            })
          });
          const data = await res.json();
          if (data.status === 'queued_for_approval') {
            if (typeof window.showToast === 'function') {
              window.showToast('Conclusão enviada para Aprovações.', 'info');
            }
          } else if (res.ok && typeof window.showToast === 'function') {
            window.showToast(`Tarefa concluída: ${taskTitle}`, 'success');
          }
        } catch (_) {}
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

      const heroCountEl = document.getElementById('home-hero-approvals-num');
      if (heroCountEl) heroCountEl.textContent = String(count);
      const heroPill = document.getElementById('home-greeting-inbox-pill');
      if (heroPill) heroPill.classList.toggle('has-pending', count > 0);

      const banner = document.getElementById('home-inline-approval');
      if (count <= 0) {
        homeInlineProposalId = null;
        if (banner) banner.classList.add('is-hidden');
        return;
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
          fireHomeSoulRipple();
          if (typeof window.showToast === 'function') window.showToast('Ação aprovada com sucesso!', 'success');
          loadHomeDailySurface();
          loadHomeSoulVoice({ refresh: true });
          if (typeof window.refreshInboxBadgeCount === 'function') window.refreshInboxBadgeCount();
          return;
        }
        if (typeof window.switchTab === 'function') window.switchTab('tab-agent-inbox');
      } catch (_) {
        if (typeof window.switchTab === 'function') window.switchTab('tab-agent-inbox');
      }
    }

    function renderHomeAssistantFallbacks(activeProvider) {
      const container = document.getElementById('home-assistant-fallbacks');
      if (!container) return;
      const gws = (window.cachedHermesCustoms && Array.isArray(window.cachedHermesCustoms.gateways))
        ? window.cachedHermesCustoms.gateways
        : [];
      const activeNorm = String(activeProvider || '').trim().toLowerCase();
      const shortMap = {
        nous: 'NS',
        copilot: 'GH',
        openrouter: 'OR',
        anthropic: 'AN',
        'openai-api': 'OA',
        gemini: 'GM',
        deepseek: 'DS',
        zai: 'ZA',
        custom: 'PC'
      };
      const others = gws.filter((g) => g.authenticated && String(g.id || '').toLowerCase() !== activeNorm);
      if (others.length === 0) {
        container.innerHTML = '';
        return;
      }
      const dots = others.slice(0, 3).map((g) => {
        const gid = String(g.id || '').toLowerCase();
        const code = shortMap[gid] || String(g.label || gid).slice(0, 2).toUpperCase();
        return `<span class="home-fb-dot" title="${escHome(g.label || gid)} conectado">${escHome(code)}</span>`;
      }).join('');
      container.innerHTML = `<span>Outras rotas</span>${dots}`;
    }
    window.renderHomeAssistantFallbacks = renderHomeAssistantFallbacks;

    function positionHomeModelTabSlider() {
      const tabs = document.getElementById('home-model-tabs');
      const slider = document.getElementById('home-model-tab-slider');
      if (!tabs || !slider) return;
      const active = tabs.querySelector('.home-model-tab-btn.is-active');
      if (active && active.offsetWidth > 0) {
        slider.style.width = active.offsetWidth + 'px';
        slider.style.transform = `translateX(${active.offsetLeft - 3}px)`;
      }
    }

    function renderHomeModelRecentsStrip() {
      const wrap = document.getElementById('home-model-recents-wrap');
      const row = document.getElementById('home-model-recents-row');
      if (!wrap || !row) return;

      const combined = [];
      const seen = new Set();
      const topFinops = (window.cachedHermesFinops && Array.isArray(window.cachedHermesFinops.by_model))
        ? [...window.cachedHermesFinops.by_model].sort((a, b) => Number(b.calls || 0) - Number(a.calls || 0)).slice(0, 3)
        : [];
      topFinops.forEach((m) => {
        const id = String(m.model_id || '').trim();
        if (!id || seen.has(id)) return;
        seen.add(id);
        combined.push({ id, provider: m.billing_provider || 'nous', calls: Number(m.calls || 0) });
      });

      getRecentModelsList().forEach((item) => {
        if (!item || !item.id || seen.has(item.id)) return;
        seen.add(item.id);
        combined.push({ id: item.id, provider: item.provider || 'nous', calls: 0 });
      });

      const top3 = combined.slice(0, 3);
      if (top3.length === 0) {
        wrap.classList.add('is-hidden');
        row.innerHTML = '';
        return;
      }
      wrap.classList.remove('is-hidden');
      row.innerHTML = top3.map((item) => {
        const countTag = item.calls > 0 ? ` <em class="u-text-muted">(${item.calls}×)</em>` : '';
        return `
          <button type="button" class="home-recent-model-chip" data-pick-home-model="${escHome(item.id)}" data-pick-home-provider="${escHome(item.provider || 'nous')}" title="Selecionar modelo em 1 clique">
            <span>&#128338; ${escHome(item.id)}${countTag}</span>
          </button>
        `;
      }).join('');
    }

    function getHomeAuthedGatewaysSet() {
      const authed = new Set();
      const gateways = window.cachedHermesCustoms && Array.isArray(window.cachedHermesCustoms.gateways)
        ? window.cachedHermesCustoms.gateways
        : [];
      gateways.forEach((g) => {
        if (g.authenticated && g.id && g.id !== 'custom') {
          authed.add(String(g.id).toLowerCase());
        }
      });
      return authed;
    }

    function classifyHomeFreeModel(m, authedSet) {
      const freeNous = Boolean(m && m.is_free_nous);
      const freeOr = Boolean(m && m.is_free_openrouter);
      const anyFree = freeNous || freeOr || Boolean(m && m.is_free);
      const authed = authedSet instanceof Set ? authedSet : getHomeAuthedGatewaysSet();
      const isFreeConnected = authed.size === 0
        ? anyFree
        : Boolean((freeNous && authed.has('nous')) || (freeOr && authed.has('openrouter')));
      return { anyFree, isFreeConnected, freeNous, freeOr };
    }

    function renderHomeModelPickerList(filterQuery = '') {
      const listEl = document.getElementById('home-model-picker-list');
      if (!listEl) return;

      const q = String(filterQuery || '').trim().toLowerCase();
      const currentModel = String(window.currentHermesMasterModel || '').trim();
      const favorites = getCloudFavoritesSet();

      const favCountEl = document.getElementById('home-fav-tab-count');
      if (favCountEl) favCountEl.textContent = String(favorites.size);
      renderHomeModelRecentsStrip();

      const authed = (homeModelPickerCatalog.authedSlugs instanceof Set && homeModelPickerCatalog.authedSlugs.size > 0)
        ? homeModelPickerCatalog.authedSlugs
        : getHomeAuthedGatewaysSet();
      const cloudItems = (homeModelPickerCatalog.cloud || []).map((m) => {
        const cid = m.canonical_id || '';
        const gws = Array.isArray(m.available_gateways) ? m.available_gateways : [m.provider || 'nous'];
        const freeInfo = classifyHomeFreeModel(m, authed);
        let preferredProv = gws.find((g) => authed.has(String(g).toLowerCase())) || m.provider || 'nous';
        let needsKeyBadge = '';
        if (freeInfo.anyFree && !freeInfo.isFreeConnected) {
          if (freeInfo.freeOr) {
            preferredProv = 'openrouter';
            needsKeyBadge = 'OpenRouter · sem chave';
          } else if (freeInfo.freeNous) {
            preferredProv = 'nous';
            needsKeyBadge = 'Nous · sem chave';
          }
        }
        const isFree = freeInfo.anyFree;
        const compositeScore = Number(m.composite_score || 0);
        const blendedNum = Number(m.blended_cost);
        const cost = isFree
          ? 'Gratuito ($0)'
          : (Number.isFinite(blendedNum) ? `$${blendedNum < 0.01 ? blendedNum.toFixed(4) : blendedNum.toFixed(2)}/1M` : '--');
        const origNum = Number(m.nous_original_blended);
        const origCost = (m.is_deal && Number.isFinite(origNum) && origNum > 0)
          ? `$${origNum < 0.01 ? origNum.toFixed(4) : origNum.toFixed(2)}`
          : null;
        const discountPct = Number(m.discount_pct || 0);
        const isDeal = Boolean(m.is_deal && discountPct >= 5);
        return {
          id: cid,
          displayName: m.display_name || cid,
          kind: 'cloud',
          provider: preferredProv,
          providerLabel: preferredProv,
          tag: favorites.has(cid)
            ? 'Favorito'
            : (isDeal ? `Oferta -${Math.round(discountPct)}%` : (isFree ? 'Gratuito' : (m.pareto_tag || 'Recomendado'))),
          cost,
          origCost,
          discountPct,
          compositeScore,
          isDeal,
          isFree,
          isFreeConnected: freeInfo.isFreeConnected,
          needsKeyBadge,
          isZdr: Boolean(m.zdr_available),
          isOpenWeight: Boolean(m.is_open_weight),
          isLocal: false,
          isCur: cid === currentModel,
          isFav: favorites.has(cid),
          searchable: `${cid} ${m.display_name || ''} ${m.developer || ''} ${m.provider || ''} ${preferredProv} ${needsKeyBadge} ${isDeal ? 'oferta desconto deal' : ''} ${isFree ? 'gratuito free $0' : ''} ${m.zdr_available ? 'zdr privacidade' : ''} ${m.is_open_weight ? 'aberto open-weight' : ''}`.toLowerCase(),
          matchesAuthed: authed.size === 0 || favorites.has(cid) || isDeal || isFree || gws.some((g) => authed.has(String(g).toLowerCase())) || cid === currentModel
        };
      }).filter((m) => m.matchesAuthed);

      const dealsCountEl = document.getElementById('home-deals-tab-count');
      if (dealsCountEl) dealsCountEl.textContent = String(cloudItems.filter((m) => m.isDeal).length);
      const freeConnectedList = cloudItems.filter((m) => m.isFreeConnected);
      const freeOtherList = cloudItems.filter((m) => m.isFree && !m.isFreeConnected);
      const freeCountEl = document.getElementById('home-free-tab-count');
      if (freeCountEl) {
        freeCountEl.textContent = String(homeFreeIncludeUnauthed ? (freeConnectedList.length + freeOtherList.length) : freeConnectedList.length);
      }
      const unauthedWrap = document.getElementById('home-free-unauthed-wrap');
      const unauthedLbl = document.getElementById('home-free-unauthed-label');
      const unauthedChk = document.getElementById('home-free-include-unauthed');
      if (unauthedChk) unauthedChk.checked = homeFreeIncludeUnauthed;
      if (unauthedWrap) {
        const showToggle = homeModelActiveTab === 'free' && freeOtherList.length > 0;
        unauthedWrap.classList.toggle('is-hidden', !showToggle);
        if (showToggle && unauthedLbl) {
          unauthedLbl.textContent = `Mostrar também ${freeOtherList.length} gratuitos em gateways sem chave (ex.: OpenRouter)`;
        }
      }

      const localItems = (homeModelPickerCatalog.local || []).map((m) => {
        const id = m.name || m.model || '';
        const hw = m.target || 'Local';
        const sz = m.size_mb ? `${(Number(m.size_mb) / 1024).toFixed(1)} GB` : '';
        return {
          id,
          displayName: id,
          kind: 'local',
          provider: 'custom',
          providerLabel: `${hw}${sz ? ' · ' + sz : ''}`,
          tag: 'No seu PC',
          cost: '$0 local',
          origCost: null,
          discountPct: 0,
          compositeScore: 0,
          isDeal: false,
          isFree: true,
          isFreeConnected: true,
          needsKeyBadge: '',
          isZdr: true,
          isOpenWeight: true,
          isLocal: true,
          isCur: id === currentModel,
          isFav: favorites.has(id),
          searchable: `${id} ${hw} local`.toLowerCase()
        };
      });

      const allCombined = [...cloudItems, ...localItems];
      if (currentModel && !allCombined.some((m) => m.isCur)) {
        allCombined.unshift({
          id: currentModel,
          displayName: currentModel,
          kind: 'cloud',
          provider: String(window.currentHermesMasterProvider || 'nous'),
          providerLabel: String(window.currentHermesMasterProvider || 'nous'),
          tag: 'Padrão atual',
          cost: 'Ativo',
          origCost: null,
          discountPct: 0,
          compositeScore: 0,
          isDeal: false,
          isFree: false,
          isFreeConnected: false,
          needsKeyBadge: '',
          isZdr: false,
          isOpenWeight: false,
          isLocal: false,
          isCur: true,
          isFav: favorites.has(currentModel),
          searchable: currentModel.toLowerCase()
        });
      }

      const byTab = allCombined.filter((m) => {
        if (homeModelActiveTab === 'favorites') return m.isFav;
        if (homeModelActiveTab === 'deals') return m.isDeal;
        if (homeModelActiveTab === 'free') {
          if (m.kind !== 'cloud' || !m.isFree) return false;
          return homeFreeIncludeUnauthed ? true : m.isFreeConnected;
        }
        if (homeModelActiveTab === 'cloud') return m.kind === 'cloud' && (!m.isFree || m.isFreeConnected || m.isFav || m.isCur);
        if (homeModelActiveTab === 'local') return m.kind === 'local';
        return !m.isFree || m.isFreeConnected || m.isFav || m.isCur;
      }).filter((m) => !q || m.searchable.includes(q));

      // Pin active model at top, then favorites; on Free tab sort by quality score; otherwise prioritize deals
      byTab.sort((a, b) => {
        if (a.isCur !== b.isCur) return a.isCur ? -1 : 1;
        if (a.isFav !== b.isFav) return a.isFav ? -1 : 1;
        if (homeModelActiveTab === 'free') {
          if (b.compositeScore !== a.compositeScore) return b.compositeScore - a.compositeScore;
          return (a.id || '').localeCompare(b.id || '');
        }
        if (a.isDeal !== b.isDeal) return a.isDeal ? -1 : 1;
        if (a.isDeal && b.isDeal) return b.discountPct - a.discountPct;
        return 0;
      });

      const sliced = byTab.slice(0, 36);
      if (sliced.length === 0) {
        const msg = homeModelActiveTab === 'favorites'
          ? 'Você ainda não favoritou nenhum modelo — clique na estrela ★ ao lado de qualquer modelo.'
          : (homeModelActiveTab === 'deals'
            ? 'Nenhuma oferta promocional detectada na última sincronização. Clique em Sincronizar Tarifas na Cloud Arena.'
            : (homeModelActiveTab === 'free'
              ? 'Nenhum modelo gratuito ($0) encontrado no catálogo atual. Sincronize tarifas na Cloud Arena.'
              : 'Nenhum modelo encontrado para esse filtro.'));
        listEl.innerHTML = `<div class="home-section-sub">${msg}</div>`;
        homeModelKbdIdx = 0;
        return;
      }

      if (homeModelKbdIdx >= sliced.length) homeModelKbdIdx = 0;

      const renderRow = (m, idx) => {
        const dealHtml = m.isDeal
          ? `<span class="deal-discount-badge">-${Math.round(m.discountPct)}%</span>${m.origCost ? `<span class="deal-orig-price">${escHome(m.origCost)}</span>` : ''}`
          : '';
        const zdrHtml = (m.isZdr && !m.isLocal) ? '<span class="cap-tag cap-zdr" title="Zero Data Retention">ZDR</span>' : '';
        const unauthedHtml = m.needsKeyBadge
          ? `<span class="badge-unauthed-gw" title="Configure a chave deste gateway em Conexões & CLIs para usar">${escHome(m.needsKeyBadge)}</span>`
          : '';
        const badgeCls = m.isCur ? 'is-cur' : ((m.isLocal || m.isFree) ? 'is-local' : '');
        return `
        <div class="home-model-opt-row ${m.isCur ? 'is-selected' : ''} ${idx === homeModelKbdIdx ? 'is-kbd-focus' : ''}" data-model-row-idx="${idx}">
          <button type="button" class="home-model-fav-btn ${m.isFav ? 'is-fav' : ''}" data-toggle-fav-model="${escHome(m.id)}" aria-label="${m.isFav ? 'Remover dos favoritos' : 'Salvar nos favoritos'}" aria-pressed="${m.isFav ? 'true' : 'false'}" title="${m.isFav ? 'Remover favorito' : 'Favoritar modelo'}">${m.isFav ? '★' : '☆'}</button>
          <button type="button" class="home-model-opt-main" data-pick-home-model="${escHome(m.id)}" data-pick-home-provider="${escHome(m.provider)}">
            <div>
              <div class="home-model-opt-id">${escHome(m.id)}</div>
              <div class="home-model-opt-sub">${escHome(m.providerLabel)} &bull; ${escHome(m.tag)}</div>
            </div>
            <div class="home-model-opt-right">
              ${unauthedHtml}${dealHtml}${zdrHtml}
              <span class="home-model-opt-badge ${badgeCls}">${m.isCur ? 'Padrão atual' : escHome(m.tag)}</span>
              <span class="home-model-opt-cost ${(m.isLocal || m.isFree) ? 'u-text-green' : ''}">${escHome(m.cost)}</span>
            </div>
          </button>
        </div>
      `;
      };

      let html = '';
      if (homeModelActiveTab === 'all') {
        const currentOnes = sliced.filter((m) => m.isCur);
        const cloudOthers = sliced.filter((m) => !m.isCur && !m.isLocal);
        const localOthers = sliced.filter((m) => !m.isCur && m.isLocal);
        let idx = 0;
        if (currentOnes.length > 0) {
          html += '<div class="home-model-group-lbl">Assistente Atual</div>';
          currentOnes.forEach((m) => { html += renderRow(m, idx++); });
        }
        if (cloudOthers.length > 0) {
          html += '<div class="home-model-group-lbl">Provedores Conectados &amp; Favoritos</div>';
          cloudOthers.forEach((m) => { html += renderRow(m, idx++); });
        }
        if (localOthers.length > 0) {
          html += '<div class="home-model-group-lbl">Modelos no Meu PC ($0 Local)</div>';
          localOthers.forEach((m) => { html += renderRow(m, idx++); });
        }
      } else {
        sliced.forEach((m, idx) => { html += renderRow(m, idx); });
      }

      listEl.innerHTML = html;
    }

    function applyHomeDealsAndFreeSummary(summary) {
      const strip = document.getElementById('home-deals-free-strip');
      const dealsBtn = document.getElementById('btn-home-open-deals');
      const freeBtn = document.getElementById('btn-home-open-free');
      const dealsLbl = document.getElementById('home-live-deals-label');
      const freeLbl = document.getElementById('home-live-free-label');
      if (!strip || !summary || typeof summary !== 'object') return;
      const dealsCount = Number(summary.dealsCount || 0);
      const maxDiscount = Number(summary.maxDiscount || 0);
      const freeCount = Number(summary.freeCount || 0);
      const freeOtherCount = Number(summary.freeOtherCount || 0);

      if (dealsBtn && dealsLbl) {
        dealsBtn.classList.toggle('is-hidden', dealsCount === 0);
        dealsLbl.textContent = maxDiscount > 0
          ? `${dealsCount} oferta${dealsCount === 1 ? '' : 's'} · até -${maxDiscount}%`
          : `${dealsCount} oferta${dealsCount === 1 ? '' : 's'}`;
      }
      if (freeBtn && freeLbl) {
        freeBtn.classList.toggle('is-hidden', freeCount === 0 && freeOtherCount === 0);
        if (freeCount > 0) {
          freeLbl.textContent = `${freeCount} gratuito${freeCount === 1 ? '' : 's'} ($0)`;
        } else {
          freeLbl.textContent = `${freeOtherCount} gratuito${freeOtherCount === 1 ? '' : 's'} (outros gateways)`;
        }
        freeBtn.title = freeOtherCount > 0
          ? `Modelos gratuitos prontos no seu gateway conectado (+${freeOtherCount} em outros gateways sem chave, ex.: OpenRouter)`
          : 'Modelos gratuitos ($0) prontos no seu gateway conectado';
      }
      strip.classList.toggle('is-hidden', dealsCount === 0 && freeCount === 0 && freeOtherCount === 0);
    }

    function renderHomeDealsAndFreeStripFromModels(models) {
      if (!Array.isArray(models)) return;

      const authed = getHomeAuthedGatewaysSet();
      let dealsCount = 0;
      let maxDiscount = 0;
      let freeCount = 0;
      let freeOtherCount = 0;
      models.forEach((m) => {
        const disc = Number(m.discount_pct || 0);
        if (m.is_deal && disc >= 5) {
          dealsCount++;
          if (disc > maxDiscount) maxDiscount = Math.round(disc);
        }
        const freeInfo = classifyHomeFreeModel(m, authed);
        if (freeInfo.isFreeConnected) {
          freeCount++;
        } else if (freeInfo.anyFree) {
          freeOtherCount++;
        }
      });

      const summary = { v: 2, dealsCount, maxDiscount, freeCount, freeOtherCount };
      try {
        localStorage.setItem('souls.home_deals_free_summary', JSON.stringify(summary));
      } catch (_) {}
      applyHomeDealsAndFreeSummary(summary);
    }

    async function hydrateHomeDealsAndFreeStrip(preloadedModels = null) {
      if (Array.isArray(preloadedModels) && preloadedModels.length > 0) {
        window._homeLastCloudModels = preloadedModels;
        renderHomeDealsAndFreeStripFromModels(preloadedModels);
        return;
      }
      try {
        const cachedRaw = localStorage.getItem('souls.home_deals_free_summary');
        if (cachedRaw) {
          const parsed = JSON.parse(cachedRaw);
          if (parsed && parsed.v === 2) applyHomeDealsAndFreeSummary(parsed);
        }
      } catch (_) {}
      const cachedMem = Array.isArray(window._homeLastCloudModels) && window._homeLastCloudModels.length > 0
        ? window._homeLastCloudModels
        : (Array.isArray(window.cachedCloudRankedModels) && window.cachedCloudRankedModels.length > 0 ? window.cachedCloudRankedModels : null);
      if (cachedMem) {
        renderHomeDealsAndFreeStripFromModels(cachedMem);
        return;
      }
      try {
        const res = await fetch('/api/v1/cloud/models?limit=500');
        if (!res.ok) return;
        const data = await res.json();
        const list = Array.isArray(data.models) ? data.models : [];
        if (list.length > 0) {
          window._homeLastCloudModels = list;
          renderHomeDealsAndFreeStripFromModels(list);
        }
      } catch (_) {}
    }
    window.hydrateHomeDealsAndFreeStrip = hydrateHomeDealsAndFreeStrip;

    async function openHomeModelPickerModal(initialTab = 'all') {
      const modal = document.getElementById('home-model-picker-modal');
      const listEl = document.getElementById('home-model-picker-list');
      const searchEl = document.getElementById('home-model-search');
      if (!modal || !listEl) return;

      const allowedTabs = ['all', 'deals', 'free', 'favorites', 'cloud', 'local'];
      const targetTab = (typeof initialTab === 'string' && allowedTabs.includes(initialTab)) ? initialTab : 'all';
      homeModelActiveTab = targetTab;
      homeModelKbdIdx = 0;
      document.querySelectorAll('#home-model-tabs [data-model-tab]').forEach((b) => {
        b.classList.toggle('is-active', b.getAttribute('data-model-tab') === targetTab);
      });

      modal.classList.add('active');
      requestAnimationFrame(positionHomeModelTabSlider);
      listEl.innerHTML = '<div class="home-section-sub">Carregando modelos disponíveis...</div>';
      if (searchEl) {
        searchEl.value = '';
        setTimeout(() => {
          searchEl.focus();
          positionHomeModelTabSlider();
        }, 50);
      }

      try {
        const [cloudRes, localRes] = await Promise.allSettled([
          fetch('/api/v1/cloud/models?limit=500'),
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
        hydrateHomeDealsAndFreeStrip(cloudModels);
        renderHomeModelPickerList('');
      } catch (err) {
        listEl.innerHTML = `<div class="home-section-sub">Erro ao carregar catálogo: ${escHome(err.message)}</div>`;
      }
    }

    function closeHomeModelPickerModal() {
      const modal = document.getElementById('home-model-picker-modal');
      if (!modal) return;
      modal.classList.remove('active');
    }

    async function applyHomeDefaultModelSelection(modelId, providerId) {
      if (!modelId) return;
      const modelRow = document.getElementById('home-assistant-model-row');
      if (modelRow) modelRow.classList.add('is-swapping');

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
        if (typeof window.recordRecentModel === 'function') {
          window.recordRecentModel(modelId, providerId || 'nous');
        }
        closeHomeModelPickerModal();
        fireHomeSoulRipple();
        if (typeof window.showToast === 'function') {
          window.showToast(`Assistente padrão atualizado para ${modelId} (novas sessões).`, 'success');
        }
        if (typeof window.fetchTelemetry === 'function') {
          await window.fetchTelemetry(true);
        }
      } catch (err) {
        if (typeof window.showToast === 'function') {
          window.showToast('Falha ao atualizar modelo padrão: ' + err.message, 'error');
        }
      } finally {
        if (modelRow) setTimeout(() => modelRow.classList.remove('is-swapping'), 160);
      }
    }

    // ===== CONSTELAÇÃO REAL DA MEMÓRIA =====
    function rebuildConstellationPoints() {
      HOME_CONSTEL_PTS.length = 0;
      const facts = Math.max(0, homeConstelCounts.facts || 0);
      const notes = Math.max(0, homeConstelCounts.notes || 0);
      const graph = Math.max(0, homeConstelCounts.graph || 0);
      const raw = Math.max(0, homeConstelCounts.raw || 0);
      const total = Math.max(1, facts + notes + graph + raw);

      const groups = [
        [facts, '#22D3EE'],
        [notes, '#818CF8'],
        [graph, '#2DD4BF'],
        [raw, '#F59E0B']
      ];
      groups.forEach(([count, col]) => {
        const k = count > 0 ? Math.max(2, Math.round(42 * count / total)) : 0;
        for (let i = 0; i < k; i++) {
          HOME_CONSTEL_PTS.push({
            x: 8 + Math.random() * 268,
            y: 8 + Math.random() * 116,
            vx: (Math.random() - 0.5) * 0.16,
            vy: (Math.random() - 0.5) * 0.16,
            r: 1.4 + Math.random() * 1.4,
            col,
            glow: 0
          });
        }
      });
      if (HOME_CONSTEL_PTS.length === 0) {
        for (let i = 0; i < 8; i++) {
          HOME_CONSTEL_PTS.push({
            x: 20 + i * 32,
            y: 45 + (i % 3) * 18,
            vx: 0.08,
            vy: 0.06,
            r: 1.8,
            col: '#22D3EE',
            glow: 0
          });
        }
      }
    }

    function drawHomeConstellationFrame() {
      const cv = document.getElementById('home-mem-constellation');
      if (cv && !document.hidden && document.documentElement.getAttribute('data-motion-level') !== 'sobrio') {
        const cx = cv.getContext('2d');
        if (cx) {
          cx.clearRect(0, 0, cv.width, cv.height);
          for (const p of HOME_CONSTEL_PTS) {
            p.x += p.vx;
            p.y += p.vy;
            if (p.x < 6 || p.x > cv.width - 6) p.vx *= -1;
            if (p.y < 6 || p.y > cv.height - 6) p.vy *= -1;
            if (p.glow > 0) p.glow = Math.max(0, p.glow - 0.015);
          }
          for (let i = 0; i < HOME_CONSTEL_PTS.length; i++) {
            for (let j = i + 1; j < HOME_CONSTEL_PTS.length; j++) {
              const a = HOME_CONSTEL_PTS[i];
              const b = HOME_CONSTEL_PTS[j];
              const d = Math.hypot(a.x - b.x, a.y - b.y);
              if (d < 44) {
                cx.strokeStyle = `rgba(161, 161, 170, ${0.18 * (1 - d / 44)})`;
                cx.lineWidth = 1;
                cx.beginPath();
                cx.moveTo(a.x, a.y);
                cx.lineTo(b.x, b.y);
                cx.stroke();
              }
            }
          }
          for (const p of HOME_CONSTEL_PTS) {
            cx.fillStyle = p.col;
            cx.shadowColor = p.col;
            cx.shadowBlur = p.glow ? 18 : 6;
            cx.beginPath();
            cx.arc(p.x, p.y, p.r + p.glow * 2.5, 0, Math.PI * 2);
            cx.fill();
          }
          cx.shadowBlur = 0;
        }
      }
      requestAnimationFrame(drawHomeConstellationFrame);
    }

    function updateHomeConstellationData({ factsCount, notesCount, graphCount, rawCount }) {
      const nextFacts = Number(factsCount || 0);
      const nextNotes = Number(notesCount || 0);
      const nextGraph = Number(graphCount || 0);
      const nextRaw = Number(rawCount || 0);
      const changed = HOME_CONSTEL_PTS.length === 0
        || nextFacts !== homeConstelCounts.facts
        || nextNotes !== homeConstelCounts.notes
        || nextGraph !== homeConstelCounts.graph
        || nextRaw !== homeConstelCounts.raw;
      homeConstelCounts = { facts: nextFacts, notes: nextNotes, graph: nextGraph, raw: nextRaw };
      if (changed) rebuildConstellationPoints();
      if (!homeConstelRafStarted) {
        homeConstelRafStarted = true;
        drawHomeConstellationFrame();
      }
    }
    window.updateHomeConstellationData = updateHomeConstellationData;

    // ===== TRAÇO TÉRMICO REAL (RING BUFFER SSE/TELEMETRIA, ZERO RANDOM) =====
    function drawHomeThermalTrace() {
      const cv = document.getElementById('home-thermal-trace');
      if (!cv) return;
      const tx = cv.getContext('2d');
      if (!tx) return;
      const W = cv.width;
      const H = cv.height;
      tx.clearRect(0, 0, W, H);

      tx.strokeStyle = 'rgba(255, 255, 255, 0.055)';
      tx.lineWidth = 1;
      for (let y = 18; y < H; y += 28) {
        tx.beginPath();
        tx.moveTo(0, y);
        tx.lineTo(W, y);
        tx.stroke();
      }

      const rawBuf = window._soulsTempHistory;
      if (!Array.isArray(rawBuf) || rawBuf.length === 0) return;

      const series = rawBuf.length === 1 ? [rawBuf[0], rawBuf[0]] : rawBuf;
      const minT = Math.min(...series, 38) - 3;
      const maxT = Math.max(...series, 58) + 3;
      const span = Math.max(8, maxT - minT);

      const pts = series.map((v, i) => [
        i * (W / Math.max(1, series.length - 1)),
        H - 10 - ((v - minT) / span) * (H - 22)
      ]);

      const areaGrad = tx.createLinearGradient(0, 0, 0, H);
      areaGrad.addColorStop(0, 'rgba(34, 211, 238, 0.28)');
      areaGrad.addColorStop(1, 'rgba(34, 211, 238, 0)');
      tx.beginPath();
      tx.moveTo(pts[0][0], H);
      pts.forEach(([x, y]) => tx.lineTo(x, y));
      tx.lineTo(W, H);
      tx.closePath();
      tx.fillStyle = areaGrad;
      tx.fill();

      const strokeGrad = tx.createLinearGradient(0, 0, W, 0);
      strokeGrad.addColorStop(0, 'rgba(34, 211, 238, 0.18)');
      strokeGrad.addColorStop(1, '#22D3EE');
      tx.beginPath();
      pts.forEach(([x, y], i) => (i === 0 ? tx.moveTo(x, y) : tx.lineTo(x, y)));
      tx.strokeStyle = strokeGrad;
      tx.lineWidth = 2.2;
      tx.lineJoin = 'round';
      tx.stroke();

      const [lx, ly] = pts[pts.length - 1];
      tx.fillStyle = '#22D3EE';
      tx.shadowColor = '#22D3EE';
      tx.shadowBlur = 12;
      tx.beginPath();
      tx.arc(Math.min(W - 4, lx), ly, 4, 0, Math.PI * 2);
      tx.fill();
      tx.shadowBlur = 0;
    }

    function pushHomeThermalSample(tempC) {
      const val = Number(tempC);
      if (!Number.isFinite(val) || val <= 0) return;
      window._soulsTempHistory.push(val);
      if (window._soulsTempHistory.length > 60) {
        window._soulsTempHistory.shift();
      }
      drawHomeThermalTrace();
    }
    window.pushHomeThermalSample = pushHomeThermalSample;

    function initHomeStudioSurface() {
      updateHomeClockAndGreeting();
      setHomeQuickMode('note');
      requestAnimationFrame(positionHomeDeckSlider);

      if (!homeConstelRafStarted) {
        updateHomeConstellationData({ factsCount: 0, notesCount: 0, graphCount: 0 });
      }

      const form = document.getElementById('home-command-deck');
      if (form) form.addEventListener('submit', handleHomeCommandSubmit);

      const quickInput = document.getElementById('home-quick-input');
      const soulCore = document.getElementById('home-soul-core');
      if (quickInput) {
        quickInput.addEventListener('focus', () => {
          if (soulCore) soulCore.classList.add('is-listening');
          updateHomeCommandAutocomplete();
        });
        quickInput.addEventListener('blur', () => {
          if (soulCore) soulCore.classList.remove('is-listening');
          setTimeout(() => {
            const box = document.getElementById('home-cmd-autocomplete');
            if (box && document.activeElement !== quickInput && !box.contains(document.activeElement)) {
              box.classList.add('is-hidden');
            }
          }, 140);
        });
        quickInput.addEventListener('input', () => {
          homeCmdAcIdx = 0;
          updateHomeCommandAutocomplete();
        });
        quickInput.addEventListener('keydown', (e) => {
          if (homeQuickMode === 'cmd' && !e.shiftKey && e.key === 'Tab') {
            if (homeCmdMatches.length > 0) {
              e.preventDefault();
              const pick = homeCmdMatches[homeCmdAcIdx] || homeCmdMatches[0];
              if (pick && quickInput.value.trim().toLowerCase() !== pick.cmd) {
                quickInput.value = pick.cmd;
                updateHomeCommandAutocomplete();
                return;
              }
            }
          }
          if (homeQuickMode === 'cmd' && homeCmdMatches.length > 0) {
            if (e.key === 'ArrowDown') {
              e.preventDefault();
              homeCmdAcIdx = (homeCmdAcIdx + 1) % Math.min(6, homeCmdMatches.length);
              updateHomeCommandAutocomplete();
              return;
            }
            if (e.key === 'ArrowUp') {
              e.preventDefault();
              const maxLen = Math.min(6, homeCmdMatches.length);
              homeCmdAcIdx = (homeCmdAcIdx - 1 + maxLen) % maxLen;
              updateHomeCommandAutocomplete();
              return;
            }
          }
          if (e.key === 'Tab') {
            e.preventDefault();
            const order = ['note', 'research', 'cmd'];
            const idx = order.indexOf(homeQuickMode);
            setHomeQuickMode(order[(idx + 1) % order.length]);
          }
        });
      }

      const acBox = document.getElementById('home-cmd-autocomplete');
      if (acBox) {
        acBox.addEventListener('mousedown', (e) => {
          const item = e.target.closest('[data-cmd-ac-idx]');
          if (!item) return;
          e.preventDefault();
          const idx = Number(item.getAttribute('data-cmd-ac-idx'));
          const chosen = homeCmdMatches[idx];
          if (chosen) {
            if (quickInput) quickInput.value = '';
            acBox.classList.add('is-hidden');
            chosen.run();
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

      if (soulCore) {
        soulCore.addEventListener('click', (e) => {
          e.stopPropagation();
          openSoulIdentityPopover(soulCore);
        });
      }
      const nickBtn = document.getElementById('home-greeting-nick-btn');
      if (nickBtn) {
        nickBtn.addEventListener('click', (e) => {
          e.stopPropagation();
          openSoulIdentityPopover(nickBtn);
        });
      }

      const cycleVoiceBtn = document.getElementById('btn-home-cycle-voice');
      if (cycleVoiceBtn) {
        cycleVoiceBtn.addEventListener('click', () => {
          homeVoiceIdx++;
          renderHomeSoulVoiceLine(false);
          fireHomeSoulRipple();
        });
      }

      const nickInput = document.getElementById('soul-nick-input');
      if (nickInput) {
        nickInput.addEventListener('input', (e) => {
          const val = String(e.target.value || '').trim().slice(0, 24);
          try {
            if (val) localStorage.setItem('souls.user_nickname', val);
            else localStorage.removeItem('souls.user_nickname');
          } catch (_) {}
          updateHomeClockAndGreeting();
          loadHomeSoulVoice({ instant: true });
        });
      }

      const nickClearBtn = document.getElementById('btn-soul-nick-clear');
      if (nickClearBtn) {
        nickClearBtn.addEventListener('click', () => {
          try { localStorage.removeItem('souls.user_nickname'); } catch (_) {}
          if (nickInput) nickInput.value = '';
          updateHomeClockAndGreeting();
          loadHomeSoulVoice({ refresh: true });
        });
      }

      const tonePills = document.getElementById('soul-tone-pills');
      if (tonePills) {
        tonePills.addEventListener('click', (e) => {
          const btn = e.target.closest('[data-soul-tone]');
          if (!btn) return;
          const tone = btn.getAttribute('data-soul-tone');
          try { localStorage.setItem('souls.voice_tone', tone); } catch (_) {}
          syncSoulIdentityControls();
          loadHomeSoulVoice({ refresh: true });
        });
      }

      const motionPills = document.getElementById('soul-motion-pills');
      if (motionPills) {
        motionPills.addEventListener('click', (e) => {
          const btn = e.target.closest('[data-motion-target]');
          if (!btn) return;
          const level = btn.getAttribute('data-motion-target');
          if (typeof window.setSoulsMotionLevel === 'function') {
            window.setSoulsMotionLevel(level);
          }
          syncSoulIdentityControls();
        });
      }

      // Sincronia bidirecional com Settings > Assistente & Identidade
      const cfgNickInput = document.getElementById('cfg-soul-nickname');
      if (cfgNickInput) {
        cfgNickInput.addEventListener('input', (e) => {
          const val = String(e.target.value || '').trim().slice(0, 24);
          try {
            if (val) localStorage.setItem('souls.user_nickname', val);
            else localStorage.removeItem('souls.user_nickname');
          } catch (_) {}
          syncSoulIdentityControls();
          updateHomeClockAndGreeting();
          loadHomeSoulVoice({ instant: true });
        });
      }

      const cfgNickClearBtn = document.getElementById('btn-cfg-soul-nick-clear');
      if (cfgNickClearBtn) {
        cfgNickClearBtn.addEventListener('click', () => {
          try { localStorage.removeItem('souls.user_nickname'); } catch (_) {}
          syncSoulIdentityControls();
          updateHomeClockAndGreeting();
          loadHomeSoulVoice({ refresh: true });
        });
      }

      const cfgTonePills = document.getElementById('cfg-soul-tone');
      if (cfgTonePills) {
        cfgTonePills.addEventListener('click', (e) => {
          const btn = e.target.closest('[data-cfg-soul-tone]');
          if (!btn) return;
          const tone = btn.getAttribute('data-cfg-soul-tone');
          try { localStorage.setItem('souls.voice_tone', tone); } catch (_) {}
          syncSoulIdentityControls();
          loadHomeSoulVoice({ refresh: true });
        });
      }

      const cfgMotionPills = document.getElementById('cfg-soul-motion');
      if (cfgMotionPills) {
        cfgMotionPills.addEventListener('click', (e) => {
          const btn = e.target.closest('[data-cfg-motion-target]');
          if (!btn) return;
          const level = btn.getAttribute('data-cfg-motion-target');
          if (typeof window.setSoulsMotionLevel === 'function') {
            window.setSoulsMotionLevel(level);
          }
          syncSoulIdentityControls();
        });
      }

      window.addEventListener('souls:motion-change', syncSoulIdentityControls);
      syncSoulIdentityControls();

      const slmBtn = document.getElementById('btn-soul-refresh-slm');
      if (slmBtn) {
        slmBtn.addEventListener('click', async () => {
          slmBtn.disabled = true;
          try {
            await loadHomeSoulVoice({ refresh: true, useSlm: true });
            fireHomeSoulRipple();
          } finally {
            slmBtn.disabled = false;
          }
        });
      }

      const approveBtn = document.getElementById('btn-home-inline-approve');
      if (approveBtn) approveBtn.addEventListener('click', approveHomeInlineProposal);

      const tasksList = document.getElementById('home-tasks-list');
      if (tasksList) {
        tasksList.addEventListener('click', (e) => {
          const taskBtn = e.target.closest('[data-home-task-id]');
          if (taskBtn) handleHomeTaskClick(taskBtn);
        });
      }

      const openPickerBtn = document.getElementById('btn-open-home-model-picker');
      if (openPickerBtn) openPickerBtn.addEventListener('click', () => openHomeModelPickerModal('all'));

      const homeDealsChip = document.getElementById('btn-home-open-deals');
      if (homeDealsChip) homeDealsChip.addEventListener('click', () => openHomeModelPickerModal('deals'));

      const homeFreeChip = document.getElementById('btn-home-open-free');
      if (homeFreeChip) homeFreeChip.addEventListener('click', () => openHomeModelPickerModal('free'));

      const closePickerBtn = document.getElementById('btn-close-home-model-picker');
      if (closePickerBtn) closePickerBtn.addEventListener('click', closeHomeModelPickerModal);

      const modal = document.getElementById('home-model-picker-modal');
      if (modal) {
        modal.addEventListener('click', (e) => {
          if (e.target === modal) closeHomeModelPickerModal();
        });
      }

      const pickerTabs = document.getElementById('home-model-tabs');
      if (pickerTabs) {
        pickerTabs.addEventListener('click', (e) => {
          const btn = e.target.closest('[data-model-tab]');
          if (!btn) return;
          homeModelActiveTab = btn.getAttribute('data-model-tab') || 'all';
          homeModelKbdIdx = 0;
          pickerTabs.querySelectorAll('[data-model-tab]').forEach((b) => {
            b.classList.toggle('is-active', b === btn);
          });
          positionHomeModelTabSlider();
          const searchEl = document.getElementById('home-model-search');
          renderHomeModelPickerList(searchEl ? searchEl.value : '');
        });
      }

      const recentsRow = document.getElementById('home-model-recents-row');
      if (recentsRow) {
        recentsRow.addEventListener('click', (e) => {
          const chip = e.target.closest('[data-pick-home-model]');
          if (!chip) return;
          applyHomeDefaultModelSelection(
            chip.getAttribute('data-pick-home-model'),
            chip.getAttribute('data-pick-home-provider')
          );
        });
      }

      const unauthedChk = document.getElementById('home-free-include-unauthed');
      if (unauthedChk) {
        unauthedChk.addEventListener('change', (e) => {
          homeFreeIncludeUnauthed = Boolean(e.target.checked);
          homeModelKbdIdx = 0;
          const sEl = document.getElementById('home-model-search');
          renderHomeModelPickerList(sEl ? sEl.value : '');
        });
      }

      const searchEl = document.getElementById('home-model-search');
      if (searchEl) {
        searchEl.addEventListener('input', (e) => {
          homeModelKbdIdx = 0;
          renderHomeModelPickerList(e.target.value);
        });
        searchEl.addEventListener('keydown', (e) => {
          const listEl = document.getElementById('home-model-picker-list');
          if (!listEl) return;
          const rows = Array.from(listEl.querySelectorAll('.home-model-opt-row'));
          if (rows.length === 0) return;
          if (e.key === 'ArrowDown') {
            e.preventDefault();
            homeModelKbdIdx = (homeModelKbdIdx + 1) % rows.length;
            renderHomeModelPickerList(searchEl.value);
          } else if (e.key === 'ArrowUp') {
            e.preventDefault();
            homeModelKbdIdx = (homeModelKbdIdx - 1 + rows.length) % rows.length;
            renderHomeModelPickerList(searchEl.value);
          } else if (e.key === 'Enter') {
            e.preventDefault();
            const pickBtn = rows[homeModelKbdIdx]?.querySelector('[data-pick-home-model]');
            if (pickBtn) pickBtn.click();
          }
        });
      }

      const listEl = document.getElementById('home-model-picker-list');
      if (listEl) {
        listEl.addEventListener('click', (e) => {
          const favBtn = e.target.closest('[data-toggle-fav-model]');
          if (favBtn) {
            e.stopPropagation();
            const id = favBtn.getAttribute('data-toggle-fav-model');
            const favSet = getCloudFavoritesSet();
            if (favSet.has(id)) favSet.delete(id);
            else favSet.add(id);
            saveCloudFavoritesSet(favSet);
            const searchVal = document.getElementById('home-model-search')?.value || '';
            renderHomeModelPickerList(searchVal);
            return;
          }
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

      // Shared accessible (i) popovers + Soul Identity popover dismissal
      const infoPopover = document.getElementById('shared-info-popover');
      const soulPopover = document.getElementById('soul-identity-popover');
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
          closeSoulIdentityPopover();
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
          const left = Math.min(window.innerWidth - 334, Math.max(12, r.left - 12));
          const top = Math.min(window.innerHeight - 175, r.bottom + 8);
          infoPopover.style.left = left + 'px';
          infoPopover.style.top = top + 'px';
          return;
        }
        if (infoPopover && !infoPopover.contains(e.target)) {
          closeInfoPopover();
        }
        if (soulPopover && !soulPopover.contains(e.target) && !e.target.closest('#home-soul-core') && !e.target.closest('#home-greeting-nick-btn')) {
          closeSoulIdentityPopover();
        }
      });

      document.addEventListener('keydown', (e) => {
        if (e.key === 'Escape') {
          closeInfoPopover();
          closeSoulIdentityPopover();
          closeHomeModelPickerModal();
        }
      });

      setInterval(updateHomeClockAndGreeting, 30000);
      loadHomeDailySurface();
      loadHomeSoulVoice({ instant: false });
      hydrateHomeDealsAndFreeStrip();
    }

    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', initHomeStudioSurface, { once: true });
    } else {
      initHomeStudioSurface();
    }

    window.loadHomeDailySurface = loadHomeDailySurface;
    window.openHomeModelPickerModal = openHomeModelPickerModal;
    window.closeHomeModelPickerModal = closeHomeModelPickerModal;
