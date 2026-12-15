    // =========================================================================
    // TELA INÍCIO — MONOLITH NOIR VIVO (SOUL VOICE, DECK, PICKER, CANVASES)
    // =========================================================================

    let homeQuickMode = 'capture';
    let homeInlineProposalId = null;
    let homeModelPickerCatalog = { cloud: [], local: [], authedSlugs: new Set() };
    let homeModelActiveTab = 'all';
    let homeModelKbdIdx = 0;
    let homeFreeIncludeUnauthed = false;
    let homeGeminiTier = 'free';
    let homeGeminiCatalog = {
      loaded: false,
      loading: false,
      tier: 'free',
      authenticated: false,
      source: 'unconfigured',
      hiddenPaidCount: 0,
      demotedCount: 0,
      message: '',
      models: []
    };
    let homeCmdMatches = [];
    let homeCmdAcIdx = 0;
    let homeDeckMicRecorder = null;
    let homeDeckMicChunks = [];
    let homeDeckMicStream = null;
    let homeDeckPendingPlan = [];
    let homeDeckLastYouTube = null;
    let homeDeckLastCapture = null;
    let homeDeckLastAskQuery = '';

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

    function safeHomeUrl(url) {
      if (typeof window.safeHttpUrl === 'function') return window.safeHttpUrl(url);
      const s = String(url || '').trim();
      return /^https?:\/\//i.test(s) ? s : '#';
    }

    function getTodayDateKey() {
      const d = new Date();
      const y = d.getFullYear();
      const m = String(d.getMonth() + 1).padStart(2, '0');
      const day = String(d.getDate()).padStart(2, '0');
      return `${y}-${m}-${day}`;
    }

    function getLocalTasksToday() {
      try {
        const raw = localStorage.getItem('souls.local_tasks_v1');
        const list = raw ? JSON.parse(raw) : [];
        const today = getTodayDateKey();
        return Array.isArray(list) ? list.filter((t) => t && (!t.date || t.date === today)) : [];
      } catch (_) {
        return [];
      }
    }

    function saveLocalTasksToday(tasks) {
      try {
        const raw = localStorage.getItem('souls.local_tasks_v1');
        const all = raw ? JSON.parse(raw) : [];
        const today = getTodayDateKey();
        const others = Array.isArray(all) ? all.filter((t) => t && t.date && t.date !== today) : [];
        localStorage.setItem('souls.local_tasks_v1', JSON.stringify([...others, ...tasks].slice(-60)));
      } catch (_) {}
    }

    function addLocalTaskToday(title, dueLabel = 'Hoje') {
      const clean = String(title || '').trim();
      if (!clean) return null;
      const tasks = getLocalTasksToday();
      const id = 'loc_task_' + Date.now() + '_' + Math.floor(Math.random() * 1000);
      const entry = { id, title: clean, due: dueLabel, done: false, date: getTodayDateKey() };
      tasks.unshift(entry);
      saveLocalTasksToday(tasks);
      return entry;
    }

    function getLocalEventsToday() {
      try {
        const raw = localStorage.getItem('souls.local_events_v1');
        const list = raw ? JSON.parse(raw) : [];
        const today = getTodayDateKey();
        return Array.isArray(list) ? list.filter((ev) => ev && ev.date === today) : [];
      } catch (_) {
        return [];
      }
    }

    function addLocalEventToday(title, startTime, durationMins = 60, source = 'Bloco local') {
      const clean = String(title || '').trim();
      if (!clean) return null;
      try {
        const raw = localStorage.getItem('souls.local_events_v1');
        const all = raw ? JSON.parse(raw) : [];
        const list = Array.isArray(all) ? all : [];
        const entry = {
          id: 'loc_ev_' + Date.now() + '_' + Math.floor(Math.random() * 1000),
          title: clean,
          start_time: startTime || 'Hoje',
          duration_mins: Number(durationMins || 60),
          source,
          date: getTodayDateKey()
        };
        list.push(entry);
        localStorage.setItem('souls.local_events_v1', JSON.stringify(list.slice(-80)));
        return entry;
      } catch (_) {
        return null;
      }
    }

    function getHomeQuickModeNormalized(mode) {
      if (mode === 'note' || mode === 'cmd') return 'capture';
      if (mode === 'research') return 'ask';
      return ['capture', 'ask', 'plan'].includes(mode) ? mode : 'capture';
    }

    function setHomeQuickFeedback(message, isError = false, extraHtml = '') {
      const fb = document.getElementById('home-quick-feedback');
      if (!fb) return;
      if (!message && !extraHtml) {
        fb.innerHTML = '';
        fb.classList.remove('is-visible');
        return;
      }
      fb.style.color = isError ? 'var(--status-danger)' : 'var(--status-ok)';
      fb.innerHTML = `<span>${escHome(message || '')}</span>${extraHtml ? ' ' + extraHtml : ''}`;
      fb.classList.add('is-visible');
    }

    function closeHomeDeckResultCard() {
      const card = document.getElementById('home-deck-result-card');
      if (!card) return;
      card.classList.add('is-hidden');
      card.innerHTML = '';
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

    function classifyCaptureText(rawText) {
      const t = String(rawText || '').trim();
      if (!t) return { kind: 'empty', label: '' };
      if (/(?:youtube\.com\/(?:watch\?v=|shorts\/)|youtu\.be\/)[A-Za-z0-9_-]{6,}/i.test(t)) {
        return { kind: 'youtube', label: 'YouTube detectado · Buscar transcrição e salvar referência', cls: 'is-youtube' };
      }
      if (/^(?:tarefa:|todo:|fazer:|lembrar:)/i.test(t)
        || /\b(hoje|amanhã|sexta|segunda|terça|quarta|quinta|sábado|domingo|pagar|ligar|enviar|revisar|agendar|marcar|comprar|responder)\b/i.test(t)
        || /\bàs\s+\d{1,2}(?:h|:\d{2})/i.test(t)) {
        return { kind: 'task', label: 'Detectado: Prioridade · vai direto para Seu Dia e para o cofre', cls: 'is-task' };
      }
      return { kind: 'note', label: 'Detectado: Nota local · salva no cofre com confirmação', cls: 'is-note' };
    }

    function updateHomeDeckIntentPill() {
      const input = document.getElementById('home-quick-input');
      const pill = document.getElementById('home-deck-intent-pill');
      if (!input || !pill) return;
      const val = (input.value || '').trim();
      if (!val || val.startsWith('/')) {
        pill.className = 'home-deck-intent-pill is-hidden';
        pill.textContent = '';
        return;
      }
      if (homeQuickMode === 'ask') {
        const yt = /(?:youtube\.com\/(?:watch\?v=|shorts\/)|youtu\.be\/)[A-Za-z0-9_-]{6,}/i.test(val);
        pill.className = `home-deck-intent-pill ${yt ? 'is-youtube' : 'is-ask'}`;
        pill.textContent = yt
          ? 'YouTube detectado · Extrair transcrição com resumo local'
          : 'Busca primeiro na Memória L3 (<1s, $0) · Pesquisa Web opcional sem sair daqui';
        return;
      }
      if (homeQuickMode === 'plan') {
        pill.className = 'home-deck-intent-pill is-plan';
        pill.textContent = 'Preview antes de gravar · separa em blocos de foco e prioridades para você revisar';
        return;
      }
      const det = classifyCaptureText(val);
      pill.className = `home-deck-intent-pill ${det.cls || 'is-note'}`;
      pill.textContent = det.label;
    }

    function updateHomeCommandAutocomplete() {
      const input = document.getElementById('home-quick-input');
      const ghost = document.getElementById('home-quick-ghost');
      const box = document.getElementById('home-cmd-autocomplete');
      if (!input || !box) return;

      const raw = input.value || '';
      const isSlash = raw.trimStart().startsWith('/');
      if (!isSlash) {
        homeCmdMatches = [];
        box.classList.add('is-hidden');
        box.innerHTML = '';
        if (ghost) {
          ghost.textContent = '';
          ghost.classList.add('is-hidden');
        }
        updateHomeDeckIntentPill();
        return;
      }

      const q = raw.trimStart().slice(1).trim().toLowerCase();
      homeCmdMatches = q
        ? HOME_QUICK_COMMANDS.filter((c) => c.cmd.includes(q) || c.hint.toLowerCase().includes(q))
        : HOME_QUICK_COMMANDS.slice(0, 6);

      if (homeCmdAcIdx >= homeCmdMatches.length) homeCmdAcIdx = 0;

      if (ghost) {
        const prefixMatch = q
          ? homeCmdMatches.find((c) => c.cmd.startsWith(q) && c.cmd.length > q.length)
          : null;
        if (prefixMatch) {
          ghost.textContent = '/' + q + prefixMatch.cmd.slice(q.length);
          ghost.classList.remove('is-hidden');
        } else {
          ghost.textContent = '';
          ghost.classList.add('is-hidden');
        }
      }

      const focused = document.activeElement === input;
      if (!focused || homeCmdMatches.length === 0) {
        box.classList.add('is-hidden');
        box.innerHTML = '';
        return;
      }

      box.innerHTML = homeCmdMatches.slice(0, 6).map((c, idx) => `
        <button type="button" class="home-cmd-ac-item ${idx === homeCmdAcIdx ? 'is-active' : ''}" role="option" data-cmd-ac-idx="${idx}">
          <span class="home-cmd-ac-name">/${escHome(c.cmd)}</span>
          <span class="home-cmd-ac-hint">${escHome(c.hint)}</span>
        </button>
      `).join('') + '<div class="home-cmd-ac-foot"><span><kbd class="kbd-chip">Tab</kbd> completar</span><span><kbd class="kbd-chip">Enter</kbd> executar</span></div>';
      box.classList.remove('is-hidden');
      updateHomeDeckIntentPill();
    }

    function setHomeQuickMode(nextMode) {
      homeQuickMode = getHomeQuickModeNormalized(nextMode);
      const deck = document.getElementById('home-command-deck');
      if (deck) deck.setAttribute('data-deck-mode', homeQuickMode);
      const placeholders = {
        capture: 'Anote uma ideia, tarefa (ex.: pagar luz sexta) ou cole um link do YouTube (digite / para comandos)...',
        ask: 'Pergunte à sua memória pessoal ou cole um link do YouTube...',
        plan: 'Descreva o que precisa encaixar hoje (ex.: revisar contrato, treino, responder João)...'
      };
      const labels = {
        capture: 'Salvar',
        ask: 'Perguntar ao Cofre',
        plan: 'Montar plano'
      };
      const icons = {
        capture: '#icon-edit',
        ask: '#icon-microscope',
        plan: '#icon-sparkles'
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

    function stripUntrustedTags(raw) {
      return String(raw || '')
        .replace(/<\/?untrusted_content[^>]*>/gi, '')
        .replace(/\s+/g, ' ')
        .trim();
    }

    function buildStagedPlanFromText(rawText) {
      const parts = String(rawText || '')
        .split(/[\n;]+|,\s*|\s+e\s+/i)
        .map((s) => s.replace(/^(?:tarefa:|todo:|fazer:)\s*/i, '').trim())
        .filter((s) => s.length >= 3)
        .slice(0, 5);
      const list = parts.length > 0 ? parts : [String(rawText || '').trim()];
      const base = new Date();
      base.setMinutes(Math.ceil(base.getMinutes() / 15) * 15, 0, 0);
      let cursor = base.getTime() + 15 * 60000;
      return list.map((title, idx) => {
        const dur = /revisar|estudar|relat|planej|cod|arquitet/i.test(title) ? 60 : 30;
        const slotDate = new Date(cursor);
        const slotStr = slotDate.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
        cursor += (dur + 10) * 60000;
        return {
          idx,
          title,
          slot: slotStr,
          durationMins: dur,
          checked: true
        };
      });
    }

    function renderDeckAskResult(query, recallData) {
      const card = document.getElementById('home-deck-result-card');
      if (!card) return;
      homeDeckLastAskQuery = query;
      const matches = Array.isArray(recallData && recallData.matches) ? recallData.matches : [];
      const rels = Array.isArray(recallData && recallData.ontology_relations) ? recallData.ontology_relations : [];
      const bodyHtml = matches.length > 0
        ? matches.slice(0, 4).map((m) => {
            const snippet = String(m.content || '').trim().slice(0, 220);
            const src = m.source_file || m.category || m.tier || 'Memória local';
            return `<div class="home-deck-result-item"><strong>${escHome(src)}</strong><span>${escHome(snippet)}${(m.content || '').length > 220 ? '…' : ''}</span></div>`;
          }).join('')
        : '<div class="home-deck-result-item"><span>Nenhuma memória direta encontrada no cofre local para essa busca.</span></div>';
      const relHtml = rels.length > 0
        ? `<div class="home-section-sub">Conexões relacionadas: ${escHome(rels.slice(0, 3).map((r) => `${r.src_label} → ${r.dst_label}`).join(' · '))}</div>`
        : '';
      card.innerHTML = `
        <div class="home-deck-result-head">
          <div class="home-deck-result-title">
            <svg class="ui-icon icon-xs u-text-indigo" aria-hidden="true"><use href="#icon-database"></use></svg>
            <span>Cofre L3 (${matches.length} resultado${matches.length === 1 ? '' : 's'})</span>
          </div>
          <button type="button" class="home-ghost-btn" data-deck-close-result="true">Fechar</button>
        </div>
        <div class="home-deck-result-list">${bodyHtml}</div>
        ${relHtml}
        <div class="home-deck-result-actions">
          <span class="home-section-sub">Consultado em memória local ($0). Quer ir além?</span>
          <button type="button" class="home-cta-primary" data-deck-launch-research="true">Aprofundar na Web (Pesquisa Profunda) &rarr;</button>
        </div>
      `;
      card.classList.remove('is-hidden');
    }

    function renderDeckYouTubeResult(summary) {
      const card = document.getElementById('home-deck-result-card');
      if (!card || !summary) return;
      homeDeckLastYouTube = summary;
      const cleanTranscript = stripUntrustedTags(summary.transcript_text || '');
      const preview = cleanTranscript.slice(0, 360);
      const title = summary.title || `Vídeo YouTube (${summary.video_id || ''})`;
      const ch = summary.channel ? ` · ${summary.channel}` : '';
      const safeVidUrl = safeHomeUrl(summary.url || `https://www.youtube.com/watch?v=${summary.video_id || ''}`);
      card.innerHTML = `
        <div class="home-deck-result-head">
          <div class="home-deck-result-title">
            <svg class="ui-icon icon-xs u-text-rose" aria-hidden="true"><use href="#icon-play"></use></svg>
            <span>${escHome(title)}</span>
          </div>
          <button type="button" class="home-ghost-btn" data-deck-close-result="true">Fechar</button>
        </div>
        <div class="home-section-sub">Idioma: ${escHome(summary.language || 'auto')}${escHome(ch)} · ${Number(summary.segment_count || 0)} trechos</div>
        <div class="home-deck-result-list">
          <div class="home-deck-result-item">${escHome(preview || 'Transcrição capturada sem texto visível.')}${cleanTranscript.length > 360 ? '…' : ''}</div>
        </div>
        <div class="home-deck-result-actions">
          <a class="home-ghost-btn" href="${escHome(safeVidUrl)}" target="_blank" rel="noopener noreferrer">Abrir vídeo &#8599;</a>
          <div class="u-d-flex u-gap-2">
            <button type="button" class="home-ghost-btn" data-deck-yt-research="true">Pesquisar sobre o tema</button>
            <button type="button" class="home-cta-primary" data-deck-save-yt="true">Salvar resumo no Cofre</button>
          </div>
        </div>
      `;
      card.classList.remove('is-hidden');
    }

    function renderDeckPlanPreview(items) {
      const card = document.getElementById('home-deck-result-card');
      if (!card) return;
      homeDeckPendingPlan = Array.isArray(items) ? items : [];
      card.innerHTML = `
        <div class="home-deck-result-head">
          <div class="home-deck-result-title">
            <svg class="ui-icon icon-xs u-text-emerald" aria-hidden="true"><use href="#icon-sparkles"></use></svg>
            <span>Prévia do Plano (${homeDeckPendingPlan.length} bloco${homeDeckPendingPlan.length === 1 ? '' : 's'} — nada foi gravado ainda)</span>
          </div>
          <button type="button" class="home-ghost-btn" data-deck-close-result="true">Cancelar</button>
        </div>
        <div class="home-deck-result-list">
          ${homeDeckPendingPlan.map((it) => `
            <label class="home-deck-plan-row">
              <input type="checkbox" data-plan-idx="${it.idx}" ${it.checked ? 'checked' : ''} />
              <span class="home-deck-plan-time">${escHome(it.slot)} · ${it.durationMins}m</span>
              <span>${escHome(it.title)}</span>
            </label>
          `).join('')}
        </div>
        <div class="home-deck-result-actions">
          <span class="home-section-sub">Desmarque o que não quiser encaixar agora.</span>
          <button type="button" class="home-cta-primary" data-deck-apply-plan="true">Aplicar em Seu Dia</button>
        </div>
      `;
      card.classList.remove('is-hidden');
    }

    async function handleHomeCommandSubmit(ev) {
      ev.preventDefault();
      const input = document.getElementById('home-quick-input');
      if (!input) return;
      const text = input.value.trim();

      if (text.startsWith('/')) {
        const q = text.slice(1).trim().toLowerCase();
        const picked = homeCmdMatches[homeCmdAcIdx]
          || HOME_QUICK_COMMANDS.find((c) => c.cmd === q || c.cmd.startsWith(q));
        if (picked) {
          input.value = '';
          updateHomeCommandAutocomplete();
          picked.run();
          return;
        }
        if (typeof window.openCommandPalette === 'function') {
          window.openCommandPalette();
          const palInput = document.getElementById('cmd-palette-input');
          if (palInput && q) {
            palInput.value = q;
            if (typeof window.filterCommandPalette === 'function') {
              window.filterCommandPalette(q);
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
        const isYoutube = /(?:youtube\.com\/(?:watch\?v=|shorts\/)|youtu\.be\/)[A-Za-z0-9_-]{6,}/i.test(text);
        if (isYoutube) {
          setHomeQuickFeedback('Buscando legendas/transcrição do YouTube...');
          const res = await fetch('/api/v1/google/youtube/transcript', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ url_or_id: text, preferred_lang: 'pt' })
          });
          const data = await res.json();
          if (!res.ok || data.status === 'error') {
            throw new Error(data.message || ('HTTP ' + res.status));
          }
          input.value = '';
          updateHomeDeckIntentPill();
          fireHomeSoulRipple();
          renderDeckYouTubeResult(data);
          setHomeQuickFeedback('Transcrição do YouTube pronta para revisão abaixo.');
          return;
        }

        if (homeQuickMode === 'capture') {
          const det = classifyCaptureText(text);
          const cleanTitle = text.replace(/^(?:tarefa:|todo:|fazer:|lembrar:)\s*/i, '').trim();
          const shortTitle = cleanTitle.length > 56 ? cleanTitle.slice(0, 56).trim() : cleanTitle;
          const res = await fetch('/api/v1/google/quick-capture', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              title: shortTitle,
              body: text,
              tags: det.kind === 'task' ? ['home', 'task', 'quick-capture'] : ['home', 'quick-capture']
            })
          });
          const data = await res.json();
          if (!res.ok || data.status !== 'success') {
            throw new Error(data.message || ('HTTP ' + res.status));
          }
          let createdLocalTask = null;
          if (det.kind === 'task') {
            createdLocalTask = addLocalTaskToday(cleanTitle, 'Hoje');
            renderHomeTimelineAndTasks(window._homeLastBriefing || {});
          }
          homeDeckLastCapture = { title: cleanTitle, taskId: createdLocalTask ? createdLocalTask.id : null };
          input.value = '';
          updateHomeDeckIntentPill();
          fireHomeSoulRipple();
          flySparkToConstellation(submitBtn);
          if (submitBtn) {
            submitBtn.classList.add('is-saved');
            submitBtn.textContent = det.kind === 'task' ? '✓ Em Seu Dia' : '✓ No Cofre';
            setTimeout(() => {
              submitBtn.classList.remove('is-saved');
              setHomeQuickMode(homeQuickMode);
            }, 1600);
          }
          const actionBtnHtml = det.kind === 'task'
            ? '<button type="button" class="home-ghost-btn" data-deck-undo-task="true">Desfazer tarefa</button>'
            : '<button type="button" class="home-ghost-btn" data-deck-promote-task="true">+ Colocar em Seu Dia</button>';
          setHomeQuickFeedback(
            det.kind === 'task' ? `Prioridade adicionada em Seu Dia (${shortTitle}).` : `Nota salva no cofre local (${shortTitle}).`,
            false,
            actionBtnHtml
          );
          if (typeof window.showToast === 'function') {
            window.showToast(det.kind === 'task' ? 'Prioridade adicionada em Seu Dia!' : 'Anotação salva no cofre local!', 'success');
          }
        } else if (homeQuickMode === 'ask') {
          setHomeQuickFeedback('Consultando sua Memória L3 local...');
          const res = await fetch('/api/v1/memory/recall', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ query: text, mode: 'adaptive', top_k: 5, redact_pii: false })
          });
          const data = await res.json();
          if (!res.ok || data.status === 'error') {
            throw new Error(data.message || ('HTTP ' + res.status));
          }
          fireHomeSoulRipple();
          renderDeckAskResult(text, data);
          setHomeQuickFeedback(`Consulta local concluída (${Number(data.count || 0)} referência(s)).`);
        } else if (homeQuickMode === 'plan') {
          const items = buildStagedPlanFromText(text);
          fireHomeSoulRipple();
          renderDeckPlanPreview(items);
          setHomeQuickFeedback('Prévia montada abaixo — marque o que deseja aplicar em Seu Dia.');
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

    function computeNextFreeSlot(events) {
      const now = new Date();
      const base = new Date(now);
      base.setMinutes(Math.ceil(base.getMinutes() / 15) * 15, 0, 0);
      const start = new Date(base.getTime() + 15 * 60000);
      const end = new Date(start.getTime() + 60 * 60000);
      const fmt = (d) => d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
      return { start: fmt(start), end: fmt(end), label: `${fmt(start)}–${fmt(end)} livre` };
    }

    function updateHomeDayLoadMeter(allEvents, allTasks) {
      const pill = document.getElementById('home-day-load-pill');
      const txt = document.getElementById('home-day-load-text');
      if (!pill || !txt) return;
      const evMins = (allEvents || []).reduce((acc, ev) => acc + Number(ev.duration_mins || 60), 0);
      const openTasks = (allTasks || []).filter((t) => !t.isDone).length;
      const totalMins = evMins + openTasks * 30;
      const hours = (totalMins / 60);
      const isHeavy = hours > 6.0;
      pill.classList.toggle('is-heavy', isHeavy);
      if (totalMins === 0) {
        txt.textContent = 'Dia livre · pronto para focar';
      } else {
        const hrsFmt = hours >= 1 ? `${hours.toFixed(1).replace('.0', '')}h previstas` : `${totalMins}m previstos`;
        txt.textContent = isHeavy
          ? `${hrsFmt} · ${openTasks} pendente(s) (carga alta)`
          : `${hrsFmt} · ${openTasks} pendente(s)`;
      }
    }

    function renderHomeTimelineAndTasks(briefing) {
      const timelineList = document.getElementById('home-timeline-list');
      const tasksList = document.getElementById('home-tasks-list');
      const srcLbl = document.getElementById('home-calendar-source-lbl');
      const freeBox = document.getElementById('home-free-slot-box');
      const freeLbl = document.getElementById('home-free-slot-label');

      const remoteEvents = Array.isArray(briefing && briefing.upcoming_events) ? briefing.upcoming_events : [];
      const localEvents = getLocalEventsToday();
      const events = [
        ...remoteEvents.map((ev) => ({
          start_time: ev.start_time || ev.start || '',
          title: ev.summary || ev.title || 'Compromisso',
          source: 'Google Agenda',
          duration_mins: 60
        })),
        ...localEvents.map((ev) => ({
          start_time: ev.start_time || 'Hoje',
          title: ev.title || 'Bloco local',
          source: ev.source || 'Agenda local',
          duration_mins: Number(ev.duration_mins || 60)
        }))
      ];

      const remoteTasks = Array.isArray(briefing && briefing.pending_tasks) ? briefing.pending_tasks : [];
      const localTasks = getLocalTasksToday();
      const tasks = [
        ...localTasks.map((tk) => ({
          id: tk.id,
          title: tk.title,
          due: tk.due || 'Hoje',
          isDone: Boolean(tk.done),
          isLocal: true
        })),
        ...remoteTasks.map((tk) => ({
          id: tk.id || tk.task_id || '',
          title: tk.title || 'Tarefa',
          due: tk.due ? String(tk.due).slice(0, 10) : 'Google',
          isDone: String(tk.status || '').toLowerCase() === 'completed',
          isLocal: false
        }))
      ];

      if (srcLbl) {
        srcLbl.textContent = (briefing && briefing.oauth_connected) ? 'Local + Google Agenda' : 'Agenda local (Dia 0)';
      }

      if (timelineList) {
        const nowMarker = timelineList.querySelector('.home-now-marker');
        timelineList.innerHTML = '';
        if (nowMarker) timelineList.appendChild(nowMarker);

        if (events.length === 0) {
          const emptyEl = document.createElement('div');
          emptyEl.className = 'home-clean-row';
          emptyEl.innerHTML = '<span class="home-section-sub">Nenhum compromisso restante hoje — reserve um bloco de foco abaixo.</span>';
          timelineList.appendChild(emptyEl);
        } else {
          events.slice(0, 6).forEach((ev) => {
            const rawStart = String(ev.start_time || '').trim();
            const timeMatch = rawStart.match(/(\d{2}:\d{2})/);
            const timeStr = timeMatch ? timeMatch[1] : (rawStart.slice(0, 8) || 'Hoje');
            const titleStr = ev.title || 'Compromisso';
            const row = document.createElement('div');
            row.className = 'home-timeline-event';
            row.innerHTML = `
              <div class="home-ev-main">
                <span class="home-ev-time">${escHome(timeStr)}</span>
                <span class="home-ev-title">${escHome(titleStr)}</span>
              </div>
              <span class="home-ev-meta">${escHome(ev.source || 'Agenda')}</span>
            `;
            timelineList.appendChild(row);
          });
        }
      }

      if (freeBox && freeLbl) {
        const slots = Array.isArray(briefing && briefing.focus_slots) ? briefing.focus_slots : [];
        const firstSlot = slots[0];
        let slotText = '';
        let slotStart = '';
        if (firstSlot && (firstSlot.start_time || firstSlot.start)) {
          const st = String(firstSlot.start_time || firstSlot.start).match(/(\d{2}:\d{2})/);
          const en = String(firstSlot.end_time || firstSlot.end || '').match(/(\d{2}:\d{2})/);
          slotStart = st ? st[1] : 'Agora';
          slotText = st && en ? `${st[1]}–${en[1]} livre` : `${slotStart} livre`;
        } else {
          const calc = computeNextFreeSlot(events);
          slotStart = calc.start;
          slotText = calc.label;
        }
        window._homeNextFreeSlotStart = slotStart;
        freeLbl.textContent = slotText;
        freeBox.classList.remove('is-hidden');
      }

      if (tasksList) {
        if (tasks.length === 0) {
          tasksList.innerHTML = '<div class="home-clean-row"><span class="home-section-sub">Sem prioridades ainda — adicione uma abaixo ou pelo topo.</span></div>';
        } else {
          tasksList.innerHTML = tasks.slice(0, 6).map((tk) => `
            <button type="button" class="home-task-row ${tk.isDone ? 'is-done' : ''}" data-home-task-id="${escHome(tk.id)}" data-home-task-title="${escHome(tk.title)}" data-home-task-local="${tk.isLocal ? '1' : '0'}">
              <span class="home-task-left">
                <span class="home-task-chk" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3"><polyline points="20 6 9 17 4 12"/></svg></span>
                <span class="home-ev-title">${escHome(tk.title)}</span>
              </span>
              <span class="home-ev-meta tabular">${escHome(tk.isDone ? 'Concluída' : tk.due)}</span>
            </button>
          `).join('');
        }
        updateHomeTasksProgress();
      }

      updateHomeDayLoadMeter(events, tasks);
    }

    async function handleHomeTaskClick(btn) {
      const wasDone = btn.classList.contains('is-done');
      const taskId = btn.getAttribute('data-home-task-id') || '';
      const taskTitle = btn.getAttribute('data-home-task-title') || 'Tarefa';
      const isLocal = btn.getAttribute('data-home-task-local') === '1';
      btn.classList.toggle('is-done', !wasDone);
      updateHomeTasksProgress();
      fireHomeSoulRipple();

      if (isLocal && taskId) {
        const local = getLocalTasksToday().map((t) => (t.id === taskId ? { ...t, done: !wasDone } : t));
        saveLocalTasksToday(local);
        renderHomeDynamicChips();
        return;
      }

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

    function renderHomeDynamicChips() {
      const container = document.getElementById('home-deck-chips');
      if (!container) return;

      const briefing = window._homeLastBriefing || {};
      const pendingInbox = Number(window._homePendingInboxCount || briefing.pending_inbox_count || 0);
      const rawNotes = Number(window._homeLastRawNotes || 0);
      const summary = window._homeLastCloudSummary || {};
      const dealsCount = Number(summary.dealsCount || 0);
      const maxDisc = Number(summary.maxDiscount || 0);
      const openTasksCount = getLocalTasksToday().filter((t) => !t.done).length
        + (Array.isArray(briefing.pending_tasks) ? briefing.pending_tasks.length : 0);

      const chips = [];
      if (pendingInbox > 0) {
        chips.push({
          label: `Revisar ${pendingInbox} aprovação(${pendingInbox === 1 ? 'ão' : 'ões'})`,
          action: 'open-inbox'
        });
      } else if (window._homeNextFreeSlotStart) {
        chips.push({
          label: `Reservar foco (${window._homeNextFreeSlotStart})`,
          action: 'focus-slot'
        });
      } else if (openTasksCount === 0) {
        chips.push({
          label: 'Planejar prioridades de hoje',
          action: 'mode-plan'
        });
      }

      if (rawNotes >= 3) {
        chips.push({
          label: `Organizar ${rawNotes} notas brutas`,
          action: 'open-obsidian'
        });
      } else if (dealsCount > 0) {
        chips.push({
          label: maxDisc > 0 ? `Ver ${dealsCount} ofertas (-${maxDisc}%)` : `Ver ${dealsCount} ofertas`,
          action: 'open-deals'
        });
      } else {
        chips.push({
          label: 'Consultar memória local',
          action: 'mode-ask'
        });
      }

      container.innerHTML = chips.slice(0, 2).map((c) => `
        <button type="button" class="home-deck-chip" data-home-dyn-chip="${escHome(c.action)}">${escHome(c.label)}</button>
      `).join('');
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
        window._homeLastBriefing = briefing;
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
        if (connectedEl) connectedEl.classList.remove('is-hidden');
        if (disconnectedEl) disconnectedEl.classList.toggle('is-hidden', isConnected);

        renderHomeTimelineAndTasks(briefing);
        renderHomeRecentResearch(researchData);

        const evCount = (Array.isArray(briefing.upcoming_events) ? briefing.upcoming_events.length : 0) + getLocalEventsToday().length;
        const tkCount = (Array.isArray(briefing.pending_tasks) ? briefing.pending_tasks.length : 0) + getLocalTasksToday().length;
        if (greetingDayEl) {
          greetingDayEl.textContent = isConnected
            ? `${evCount} compromisso(s) hoje · ${tkCount} tarefa(s)`
            : `${tkCount} prioridade(s) locais · conta Google opcional`;
        }

        const proposals = (inboxData && Array.isArray(inboxData.proposals))
          ? inboxData.proposals.filter((p) => String(p.status || 'pending').toLowerCase() === 'pending')
          : [];
        window._homePendingInboxCount = proposals.length || Number(briefing.pending_inbox_count || 0);
        renderHomeInlineApproval(inboxData, briefing.pending_inbox_count);
        renderHomeDynamicChips();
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
      const nameMap = {
        nous: 'Nous',
        copilot: 'Copilot',
        openrouter: 'OpenRouter',
        anthropic: 'Claude',
        'openai-api': 'OpenAI',
        gemini: 'Gemini',
        deepseek: 'DeepSeek',
        zai: 'Z.AI',
        xai: 'xAI',
        nvidia: 'NIM',
        custom: 'Local'
      };
      const connected = gws.filter((g) => Boolean(g && g.authenticated));
      connected.sort((a, b) => {
        const aCur = String(a.id || '').toLowerCase() === activeNorm ? 1 : 0;
        const bCur = String(b.id || '').toLowerCase() === activeNorm ? 1 : 0;
        return aCur - bCur;
      });
      if (connected.length === 0) {
        container.innerHTML = '';
        return;
      }
      const maxVisible = 4;
      const visible = connected.slice(0, maxVisible);
      const overflow = connected.slice(maxVisible);
      const renderPill = (g) => {
        const gid = String(g.id || '').toLowerCase();
        const shortName = nameMap[gid] || String(g.label || gid).split(/\s+/)[0].slice(0, 10);
        const clsKey = gid.replace('-api', '');
        const gwCls = ['copilot', 'openrouter', 'nous', 'custom', 'anthropic', 'openai', 'gemini', 'deepseek'].includes(clsKey)
          ? clsKey
          : 'default';
        return `<button type="button" class="home-fb-pill is-gw-${escHome(gwCls)}" data-open-picker-provider="${escHome(gid)}" title="Ver modelos de ${escHome(g.label || shortName)}"><span class="home-fb-led" aria-hidden="true"></span>${escHome(shortName)}</button>`;
      };
      const pillsHtml = visible.map(renderPill).join('');
      let overflowHtml = '';
      if (overflow.length > 0) {
        const itemsHtml = overflow.map((g) => {
          const gid = String(g.id || '').toLowerCase();
          const label = nameMap[gid] || String(g.label || gid);
          return `<button type="button" class="home-providers-overflow-item" data-open-picker-provider="${escHome(gid)}"><span>${escHome(label)}</span><span class="home-section-sub">Conectado</span></button>`;
        }).join('');
        overflowHtml = `
          <div class="home-providers-overflow-wrap">
            <button type="button" class="home-fb-pill" id="btn-home-providers-overflow" data-toggle-providers-overflow="1" aria-expanded="false" title="Ver mais ${overflow.length} provedor(es) conectado(s)">+${overflow.length}</button>
            <div class="home-providers-overflow-popover is-hidden" id="home-providers-overflow-popover" role="dialog" aria-modal="false" aria-label="Mais provedores conectados">${itemsHtml}</div>
          </div>
        `;
      }
      container.innerHTML = `<span>Provedores Conectados</span>${pillsHtml}${overflowHtml}`;
    }
    window.renderHomeAssistantFallbacks = renderHomeAssistantFallbacks;

    function renderHomeActiveFleetSummary() {
      const customs = window.cachedHermesCustoms;
      const profiles = customs && Array.isArray(customs.profiles) ? customs.profiles : [];
      const activeProf = profiles.find((p) => p.profile_id === 'default') || profiles[0] || null;

      const fbEl = document.getElementById('home-fleet-fallback-val');
      if (fbEl) {
        const fbLabel = activeProf && activeProf.primary_fallback_label
          ? activeProf.primary_fallback_label
          : (activeProf && Array.isArray(activeProf.fallback_providers) && activeProf.fallback_providers.length > 0
            ? `${activeProf.fallback_providers[0].provider || 'backup'} / ${activeProf.fallback_providers[0].model || '--'}`
            : '');
        fbEl.textContent = fbLabel || 'Configurar reserva';
      }

      const wkEl = document.getElementById('home-fleet-workers-val');
      if (wkEl) {
        const backend = activeProf && activeProf.delegation_backend ? String(activeProf.delegation_backend).toLowerCase() : 'default';
        let label = 'Herda principal';
        if (backend === 'model_map') label = 'Rotas por Tarefa';
        else if (backend === 'profile_routes') label = 'Por Perfil';
        else if (activeProf && activeProf.delegation_model) label = activeProf.delegation_model;
        else if (activeProf && activeProf.delegation_is_local_pinned) label = 'Silício Local ($0)';
        wkEl.textContent = label;
      }

      const moaBadge = document.getElementById('home-moa-active-badge');
      const moaLbl = document.getElementById('home-moa-badge-label');
      if (moaBadge) {
        const moaOn = Boolean((activeProf && activeProf.moa_enabled) || (customs && customs.moa_enabled_anywhere));
        moaBadge.classList.toggle('is-hidden', !moaOn);
        if (moaOn && moaLbl) {
          const presetName = activeProf && activeProf.moa_active_preset ? activeProf.moa_active_preset : '';
          moaLbl.textContent = presetName ? `Conselho · ${presetName}` : 'Conselho (MoA)';
        }
      }
    }
    window.renderHomeActiveFleetSummary = renderHomeActiveFleetSummary;

    function openHomeSyncHermesPopover() {
      const pop = document.getElementById('home-sync-hermes-popover');
      const btn = document.getElementById('btn-home-sync-hermes');
      const list = document.getElementById('home-sync-profiles-list');
      const lbl = document.getElementById('home-sync-target-model-lbl');
      if (!pop || !list) return;

      const curModel = String(window.currentHermesMasterModel || document.getElementById('hero-brain-model')?.textContent || '--').trim();
      const curProv = String(window.currentHermesMasterProvider || 'nous').trim();
      if (lbl) lbl.textContent = `${curModel} (${curProv})`;

      const profiles = (window.cachedHermesCustoms && Array.isArray(window.cachedHermesCustoms.profiles))
        ? window.cachedHermesCustoms.profiles
        : [];
      if (profiles.length === 0) {
        list.innerHTML = '<label class="home-sync-profile-row"><span class="home-sync-profile-left"><input type="checkbox" data-sync-profile-id="default" checked /><span>Padrão</span></span><span class="home-sync-profile-model">config.yaml</span></label>';
      } else {
        const allRow = '<label class="home-sync-profile-row"><span class="home-sync-profile-left"><input type="checkbox" id="chk-home-sync-all" data-sync-select-all="1" /><strong>Selecionar todos</strong></span><span class="home-section-sub">' + profiles.length + ' perfis</span></label>';
        const rows = profiles.map((p) => {
          const pid = String(p.profile_id || 'default');
          const label = pid === 'default' ? 'Padrão' : pid;
          const localTag = p.privacy_mode === 'local_only' ? ' (100% Local)' : '';
          return `
            <label class="home-sync-profile-row">
              <span class="home-sync-profile-left">
                <input type="checkbox" data-sync-profile-id="${escHome(pid)}" ${pid === 'default' ? 'checked' : ''} />
                <span>${escHome(label)}${escHome(localTag)}</span>
              </span>
              <span class="home-sync-profile-model">${escHome(p.default_model || '--')}</span>
            </label>
          `;
        }).join('');
        list.innerHTML = allRow + rows;
      }

      pop.classList.remove('is-hidden');
      if (btn) btn.setAttribute('aria-expanded', 'true');
    }

    function closeHomeSyncHermesPopover() {
      const pop = document.getElementById('home-sync-hermes-popover');
      const btn = document.getElementById('btn-home-sync-hermes');
      if (pop) pop.classList.add('is-hidden');
      if (btn) btn.setAttribute('aria-expanded', 'false');
    }

    async function submitHomeSyncHermes() {
      const list = document.getElementById('home-sync-profiles-list');
      const confirmBtn = document.getElementById('btn-home-sync-confirm');
      if (!list) return;
      const checked = Array.from(list.querySelectorAll('input[data-sync-profile-id]:checked'))
        .map((el) => el.getAttribute('data-sync-profile-id'))
        .filter(Boolean);
      if (checked.length === 0) {
        if (typeof window.showToast === 'function') window.showToast('Selecione ao menos 1 perfil do Hermes.', 'warning');
        return;
      }
      const curModel = String(window.currentHermesMasterModel || '').trim();
      const curProv = String(window.currentHermesMasterProvider || 'nous').trim();
      if (!curModel) return;
      if (confirmBtn) confirmBtn.disabled = true;
      try {
        const res = await fetch('/api/v1/hermes/sync-model', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ model: curModel, provider: curProv, profiles: checked, unpin_fallback_sessions: true })
        });
        const data = await res.json();
        if (!res.ok || data.status !== 'success') {
          throw new Error(data.message || ('HTTP ' + res.status));
        }
        closeHomeSyncHermesPopover();
        fireHomeSoulRipple();
        const updatedCount = Array.isArray(data.profiles_updated) ? data.profiles_updated.length : 0;
        const warnTxt = Array.isArray(data.warnings) && data.warnings.length > 0 ? ` (${data.warnings[0]})` : '';
        if (typeof window.showToast === 'function') {
          window.showToast(`Sincronizado em ${updatedCount} perfil(is) do Hermes.${warnTxt}`, updatedCount > 0 ? 'success' : 'warning');
        }
        if (typeof window.fetchTelemetry === 'function') await window.fetchTelemetry(true);
      } catch (err) {
        if (typeof window.showToast === 'function') window.showToast('Falha ao sincronizar perfis: ' + err.message, 'error');
      } finally {
        if (confirmBtn) confirmBtn.disabled = false;
      }
    }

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

    async function loadHomeGeminiModels(tier = homeGeminiTier, forceRefresh = false) {
      homeGeminiTier = tier === 'paid' ? 'paid' : 'free';
      homeGeminiCatalog = {
        ...homeGeminiCatalog,
        loading: true,
        tier: homeGeminiTier
      };
      const tierBar = document.getElementById('home-gemini-tier-bar');
      const freeBtn = document.getElementById('btn-gemini-tier-free');
      const paidBtn = document.getElementById('btn-gemini-tier-paid');
      const msgEl = document.getElementById('home-gemini-tier-msg');
      if (freeBtn) freeBtn.classList.toggle('is-active', homeGeminiTier === 'free');
      if (paidBtn) paidBtn.classList.toggle('is-active', homeGeminiTier === 'paid');
      if (msgEl) msgEl.textContent = 'Consultando modelos ao vivo no Google AI Studio...';
      if (homeModelActiveTab === 'gemini') {
        if (tierBar) tierBar.classList.remove('is-hidden');
        renderHomeModelPickerList(document.getElementById('home-model-search')?.value || '');
      }
      try {
        const url = `/api/v1/connections/gemini/models?tier=${encodeURIComponent(homeGeminiTier)}&refresh=${forceRefresh ? 'true' : 'false'}`;
        const res = await fetch(url);
        const data = await res.json();
        homeGeminiCatalog = {
          loaded: true,
          loading: false,
          tier: data.tier || homeGeminiTier,
          authenticated: Boolean(data.authenticated),
          source: data.source || 'live_api',
          hiddenPaidCount: Number(data.hidden_paid_count || 0),
          demotedCount: Number(data.demoted_count || 0),
          message: data.message || '',
          models: Array.isArray(data.models) ? data.models : []
        };
        if (msgEl) msgEl.textContent = homeGeminiCatalog.message || 'Catálogo Google AI Studio carregado.';
      } catch (err) {
        homeGeminiCatalog = {
          ...homeGeminiCatalog,
          loaded: true,
          loading: false,
          models: [],
          message: 'Erro ao consultar Google AI Studio: ' + err.message
        };
        if (msgEl) msgEl.textContent = homeGeminiCatalog.message;
      }
      if (homeModelActiveTab === 'gemini') {
        renderHomeModelPickerList(document.getElementById('home-model-search')?.value || '');
      }
    }

    function renderHomeModelPickerList(filterQuery = '') {
      const listEl = document.getElementById('home-model-picker-list');
      if (!listEl) return;

      const geminiBar = document.getElementById('home-gemini-tier-bar');
      if (geminiBar) geminiBar.classList.toggle('is-hidden', homeModelActiveTab !== 'gemini');
      const unauthedWrapEl = document.getElementById('home-free-unauthed-wrap');
      if (homeModelActiveTab === 'gemini') {
        if (unauthedWrapEl) unauthedWrapEl.classList.add('is-hidden');
        const qGem = String(filterQuery || '').trim().toLowerCase();
        const curModel = String(window.currentHermesMasterModel || '').trim();
        const favs = getCloudFavoritesSet();
        if (homeGeminiCatalog.loading) {
          listEl.innerHTML = '<div class="home-section-sub">Consultando modelos disponíveis na sua chave Google AI Studio...</div>';
          return;
        }
        if (!homeGeminiCatalog.authenticated) {
          listEl.innerHTML = '<div class="home-section-sub">Chave do Google AI Studio ainda não configurada. Conecte sua chave gratuita em Contas &amp; Conexões.</div><div class="u-mt-2"><button type="button" class="home-cta-primary" data-go-connections="1">Abrir Contas &amp; Conexões &rarr;</button></div>';
          return;
        }
        const gemFiltered = (homeGeminiCatalog.models || []).filter((m) => {
          const text = `${m.id} ${m.display_name || ''} ${m.description || ''}`.toLowerCase();
          return !qGem || text.includes(qGem);
        });
        if (gemFiltered.length === 0) {
          listEl.innerHTML = `<div class="home-section-sub">${escHome(homeGeminiCatalog.message || 'Nenhum modelo Gemini encontrado nesse plano.')}</div>`;
          return;
        }
        listEl.innerHTML = gemFiltered.map((m, idx) => {
          const isCur = m.id === curModel || `google/${m.id}` === curModel;
          const isFav = favs.has(m.id);
          const ctxTxt = m.input_token_limit ? `${Math.round(Number(m.input_token_limit) / 1000)}k ctx` : 'Gemini API';
          const costTxt = m.is_free ? 'Gratuito (AI Studio)' : 'Plano Pago';
          const badgeCls = isCur ? 'is-cur' : (m.is_free ? 'is-local' : '');
          return `
            <div class="home-model-opt-row ${isCur ? 'is-selected' : ''} ${idx === homeModelKbdIdx ? 'is-kbd-focus' : ''}" data-model-row-idx="${idx}">
              <button type="button" class="home-model-fav-btn ${isFav ? 'is-fav' : ''}" data-toggle-fav-model="${escHome(m.id)}" aria-label="${isFav ? 'Remover dos favoritos' : 'Salvar nos favoritos'}" aria-pressed="${isFav ? 'true' : 'false'}">${isFav ? '★' : '☆'}</button>
              <button type="button" class="home-model-opt-main" data-pick-home-model="${escHome(m.id)}" data-pick-home-provider="gemini">
                <div>
                  <div class="home-model-opt-id">${escHome(m.id)}</div>
                  <div class="home-model-opt-sub">${escHome(m.display_name || m.id)} &bull; ${escHome(ctxTxt)}</div>
                </div>
                <div class="home-model-opt-right">
                  <span class="home-model-opt-badge ${badgeCls}">${isCur ? 'Padrão atual' : (m.is_free ? 'Gratuito' : 'Pago')}</span>
                  <span class="home-model-opt-cost ${m.is_free ? 'u-text-green' : ''}">${escHome(costTxt)}</span>
                </div>
              </button>
            </div>
          `;
        }).join('');
        return;
      }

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
      window._homeLastCloudSummary = summary;
      renderHomeDynamicChips();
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

    async function openHomeModelPickerModal(initialTab = 'all', initialQuery = '') {
      const modal = document.getElementById('home-model-picker-modal');
      const listEl = document.getElementById('home-model-picker-list');
      const searchEl = document.getElementById('home-model-search');
      if (!modal || !listEl) return;

      const allowedTabs = ['all', 'deals', 'free', 'favorites', 'cloud', 'gemini', 'local'];
      const targetTab = (typeof initialTab === 'string' && allowedTabs.includes(initialTab)) ? initialTab : 'all';
      const queryVal = typeof initialQuery === 'string' ? initialQuery.trim() : '';
      homeModelActiveTab = targetTab;
      homeModelKbdIdx = 0;
      document.querySelectorAll('#home-model-tabs [data-model-tab]').forEach((b) => {
        b.classList.toggle('is-active', b.getAttribute('data-model-tab') === targetTab);
      });

      modal.classList.add('active');
      requestAnimationFrame(positionHomeModelTabSlider);
      listEl.innerHTML = '<div class="home-section-sub">Carregando modelos disponíveis...</div>';
      if (searchEl) {
        searchEl.value = queryVal;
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
        if (targetTab === 'gemini') {
          await loadHomeGeminiModels(homeGeminiTier, !homeGeminiCatalog.loaded);
        } else {
          renderHomeModelPickerList(queryVal);
        }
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
      window._homeLastRawNotes = nextRaw;
      if (changed) {
        rebuildConstellationPoints();
        renderHomeDynamicChips();
      }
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

    function openMeteoWeatherDesc(code) {
      const c = Number(code);
      if (c === 0) return 'céu limpo';
      if (c >= 1 && c <= 3) return 'parcialmente nublado';
      if (c === 45 || c === 48) return 'neblina';
      if ((c >= 51 && c <= 67) || (c >= 80 && c <= 82)) return 'chuva';
      if (c >= 95) return 'trovoadas';
      return 'estável';
    }

    async function loadHomeWeather(force = false) {
      const btnText = document.getElementById('home-day-weather-text');
      if (!btnText) return;
      let city = '';
      try { city = (localStorage.getItem('souls.weather_city') || '').trim(); } catch (_) {}
      if (!city) {
        btnText.textContent = 'Clima: definir cidade';
        return;
      }
      if (!force) {
        try {
          const cached = JSON.parse(localStorage.getItem('souls.weather_cache_v1') || 'null');
          if (cached && cached.city === city && (Date.now() - Number(cached.ts || 0)) < 30 * 60000) {
            btnText.textContent = `${cached.city} · ${Math.round(cached.temp)}°C · ${cached.desc}`;
            return;
          }
        } catch (_) {}
      }
      try {
        btnText.textContent = `${city} · atualizando...`;
        const geoRes = await fetch(`https://geocoding-api.open-meteo.com/v1/search?name=${encodeURIComponent(city)}&count=1&language=pt&format=json`);
        if (!geoRes.ok) throw new Error('geo');
        const geo = await geoRes.json();
        const hit = Array.isArray(geo.results) && geo.results[0];
        if (!hit) {
          btnText.textContent = `Cidade não encontrada (${city})`;
          return;
        }
        const fcRes = await fetch(`https://api.open-meteo.com/v1/forecast?latitude=${hit.latitude}&longitude=${hit.longitude}&current=temperature_2m,weather_code&timezone=auto`);
        if (!fcRes.ok) throw new Error('forecast');
        const fc = await fcRes.json();
        const temp = Number(fc?.current?.temperature_2m);
        const desc = openMeteoWeatherDesc(fc?.current?.weather_code);
        const label = hit.name || city;
        if (Number.isFinite(temp)) {
          btnText.textContent = `${label} · ${Math.round(temp)}°C · ${desc}`;
          try {
            localStorage.setItem('souls.weather_city', label);
            localStorage.setItem('souls.weather_cache_v1', JSON.stringify({ city: label, temp, desc, ts: Date.now() }));
          } catch (_) {}
        }
      } catch (_) {
        btnText.textContent = `${city} · offline`;
      }
    }

    async function toggleHomeMicCapture() {
      const btn = document.getElementById('btn-home-deck-mic');
      const input = document.getElementById('home-quick-input');
      if (!btn || !input) return;

      if (homeDeckMicRecorder && homeDeckMicRecorder.state === 'recording') {
        homeDeckMicRecorder.stop();
        return;
      }

      if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia || typeof MediaRecorder === 'undefined') {
        setHomeQuickFeedback('Microfone não suportado neste navegador.', true);
        return;
      }

      try {
        homeDeckMicStream = await navigator.mediaDevices.getUserMedia({ audio: true });
        homeDeckMicChunks = [];
        const recorder = new MediaRecorder(homeDeckMicStream);
        homeDeckMicRecorder = recorder;
        btn.classList.add('is-recording');
        setHomeQuickFeedback('Ouvindo em português... clique novamente no microfone para transcrever.');

        recorder.ondataavailable = (ev) => {
          if (ev.data && ev.data.size > 0) homeDeckMicChunks.push(ev.data);
        };
        recorder.onstop = async () => {
          btn.classList.remove('is-recording');
          if (homeDeckMicStream) {
            homeDeckMicStream.getTracks().forEach((tr) => tr.stop());
            homeDeckMicStream = null;
          }
          const blob = new Blob(homeDeckMicChunks, { type: recorder.mimeType || 'audio/webm' });
          homeDeckMicRecorder = null;
          if (blob.size === 0) return;

          setHomeQuickFeedback('Transcrevendo áudio localmente (CPU)...');
          try {
            const b64 = await new Promise((resolve, reject) => {
              const reader = new FileReader();
              reader.onload = () => {
                const res = String(reader.result || '');
                const idx = res.indexOf(',');
                resolve(idx >= 0 ? res.slice(idx + 1) : res);
              };
              reader.onerror = () => reject(new Error('Falha ao ler áudio gravado.'));
              reader.readAsDataURL(blob);
            });
            const res = await fetch('/api/v1/audio/transcribe', {
              method: 'POST',
              headers: { 'Content-Type': 'application/json' },
              body: JSON.stringify({
                audio_base64: b64,
                mime_type: blob.type || 'audio/webm',
                file_ext: 'webm',
                language: 'pt'
              })
            });
            const data = await res.json();
            if (!res.ok || data.status === 'error') {
              throw new Error(data.message || ('HTTP ' + res.status));
            }
            const spoken = String(data.clean_text || '').trim();
            if (spoken) {
              input.value = spoken;
              input.focus();
              updateHomeCommandAutocomplete();
              setHomeQuickFeedback('Áudio transcrito — revise e aperte Enter para salvar.');
            } else {
              setHomeQuickFeedback('Nenhuma fala detectada no áudio.', true);
            }
          } catch (err) {
            setHomeQuickFeedback(`Não foi possível transcrever: ${err.message}`, true);
          }
        };
        recorder.start();
      } catch (err) {
        btn.classList.remove('is-recording');
        setHomeQuickFeedback(`Permissão de microfone indisponível: ${err.message}`, true);
      }
    }

    function openHomeShutdownModal() {
      const modal = document.getElementById('home-shutdown-modal');
      if (!modal) return;
      const rows = Array.from(document.querySelectorAll('#home-tasks-list .home-task-row'));
      const doneCount = rows.filter((r) => r.classList.contains('is-done')).length;
      const pendingCount = Math.max(0, rows.length - doneCount);
      const doneEl = document.getElementById('shutdown-done-summary');
      const pendEl = document.getElementById('shutdown-pending-summary');
      if (doneEl) doneEl.textContent = `${doneCount} concluída${doneCount === 1 ? '' : 's'}`;
      if (pendEl) pendEl.textContent = `${pendingCount} pendente${pendingCount === 1 ? '' : 's'}`;

      const nextInput = document.getElementById('shutdown-next-step-input');
      if (nextInput) {
        try {
          const saved = JSON.parse(localStorage.getItem('souls.tomorrow_first_step') || 'null');
          nextInput.value = (saved && saved.date === getTodayDateKey()) ? (saved.text || '') : '';
        } catch (_) {}
      }
      modal.classList.add('active');
      if (nextInput) setTimeout(() => nextInput.focus(), 50);
    }

    function closeHomeShutdownModal() {
      const modal = document.getElementById('home-shutdown-modal');
      if (modal) modal.classList.remove('active');
    }

    function initHomeStudioSurface() {
      updateHomeClockAndGreeting();
      setHomeQuickMode('capture');
      requestAnimationFrame(positionHomeDeckSlider);

      if (!homeConstelRafStarted) {
        updateHomeConstellationData({ factsCount: 0, notesCount: 0, graphCount: 0 });
      }

      const form = document.getElementById('home-command-deck');
      if (form) form.addEventListener('submit', handleHomeCommandSubmit);

      const micBtn = document.getElementById('btn-home-deck-mic');
      if (micBtn) micBtn.addEventListener('click', toggleHomeMicCapture);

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
          const isSlash = (quickInput.value || '').trimStart().startsWith('/');
          if (isSlash && !e.shiftKey && e.key === 'Tab') {
            if (homeCmdMatches.length > 0) {
              e.preventDefault();
              const pick = homeCmdMatches[homeCmdAcIdx] || homeCmdMatches[0];
              if (pick && quickInput.value.trim().toLowerCase() !== '/' + pick.cmd) {
                quickInput.value = '/' + pick.cmd;
                updateHomeCommandAutocomplete();
                return;
              }
            }
          }
          if (isSlash && homeCmdMatches.length > 0) {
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
            const order = ['capture', 'ask', 'plan'];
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

      const chipsWrap = document.getElementById('home-deck-chips');
      if (chipsWrap) {
        chipsWrap.addEventListener('click', (e) => {
          const btn = e.target.closest('[data-home-dyn-chip]');
          if (!btn) return;
          const act = btn.getAttribute('data-home-dyn-chip');
          if (act === 'open-inbox' && typeof window.switchTab === 'function') {
            window.switchTab('tab-agent-inbox');
          } else if (act === 'open-deals') {
            openHomeModelPickerModal('deals');
          } else if (act === 'open-obsidian' && typeof window.switchTab === 'function') {
            window.switchTab('tab-settings');
            if (typeof window.switchSettingsSubtab === 'function') {
              setTimeout(() => window.switchSettingsSubtab('obsidian'), 60);
            }
          } else if (act === 'focus-slot') {
            const slotStart = window._homeNextFreeSlotStart || 'Agora';
            addLocalEventToday('Bloco de foco', slotStart, 60, 'Foco protegido');
            renderHomeTimelineAndTasks(window._homeLastBriefing || {});
            renderHomeDynamicChips();
            fireHomeSoulRipple();
            if (typeof window.showToast === 'function') window.showToast(`Bloco de foco reservado às ${slotStart}.`, 'success');
          } else if (act === 'mode-plan') {
            setHomeQuickMode('plan');
            if (quickInput) quickInput.focus();
          } else if (act === 'mode-ask') {
            setHomeQuickMode('ask');
            if (quickInput) quickInput.focus();
          }
        });
      }

      const fbBox = document.getElementById('home-quick-feedback');
      if (fbBox) {
        fbBox.addEventListener('click', (e) => {
          const undoBtn = e.target.closest('[data-deck-undo-task]');
          if (undoBtn && homeDeckLastCapture && homeDeckLastCapture.taskId) {
            const next = getLocalTasksToday().filter((t) => t.id !== homeDeckLastCapture.taskId);
            saveLocalTasksToday(next);
            renderHomeTimelineAndTasks(window._homeLastBriefing || {});
            renderHomeDynamicChips();
            setHomeQuickFeedback('Prioridade removida de Seu Dia (nota preservada no cofre).');
            return;
          }
          const promBtn = e.target.closest('[data-deck-promote-task]');
          if (promBtn && homeDeckLastCapture && homeDeckLastCapture.title) {
            addLocalTaskToday(homeDeckLastCapture.title, 'Hoje');
            renderHomeTimelineAndTasks(window._homeLastBriefing || {});
            renderHomeDynamicChips();
            setHomeQuickFeedback(`"${homeDeckLastCapture.title}" também adicionada às Prioridades.`);
            return;
          }
          const openTabBtn = e.target.closest('[data-open-tab]');
          if (openTabBtn && typeof window.switchTab === 'function') {
            window.switchTab(openTabBtn.getAttribute('data-open-tab'));
          }
        });
      }

      const resultCard = document.getElementById('home-deck-result-card');
      if (resultCard) {
        resultCard.addEventListener('change', (e) => {
          const chk = e.target.closest('[data-plan-idx]');
          if (!chk) return;
          const idx = Number(chk.getAttribute('data-plan-idx'));
          const hit = homeDeckPendingPlan.find((it) => it.idx === idx);
          if (hit) hit.checked = Boolean(chk.checked);
        });
        resultCard.addEventListener('click', async (e) => {
          if (e.target.closest('[data-deck-close-result]')) {
            closeHomeDeckResultCard();
            return;
          }
          if (e.target.closest('[data-deck-launch-research]')) {
            const q = homeDeckLastAskQuery || (quickInput ? quickInput.value.trim() : '');
            if (!q) return;
            try {
              const res = await fetch('/api/v1/research/missions', {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({ question: q })
              });
              const data = await res.json();
              if (!res.ok || data.status !== 'success') throw new Error(data.message || ('HTTP ' + res.status));
              closeHomeDeckResultCard();
              loadHomeDailySurface();
              setHomeQuickFeedback(
                `Pesquisa iniciada em segundo plano ("${q}").`,
                false,
                '<button type="button" class="home-ghost-btn" data-open-tab="tab-research">Abrir Pesquisa &rarr;</button>'
              );
            } catch (err) {
              setHomeQuickFeedback(`Falha ao iniciar pesquisa: ${err.message}`, true);
            }
            return;
          }
          if (e.target.closest('[data-deck-save-yt]') && homeDeckLastYouTube) {
            const yt = homeDeckLastYouTube;
            const cleanText = stripUntrustedTags(yt.transcript_text || '');
            const title = yt.title || `YouTube ${yt.video_id || ''}`;
            try {
              const res = await fetch('/api/v1/google/quick-capture', {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({
                  title: `YouTube: ${title.slice(0, 48)}`,
                  body: `URL: ${yt.url || ''}\nCanal: ${yt.channel || ''}\nIdioma: ${yt.language || ''}\n\n${cleanText.slice(0, 4000)}`,
                  tags: ['youtube', 'reference']
                })
              });
              const data = await res.json();
              if (!res.ok || data.status !== 'success') throw new Error(data.message || ('HTTP ' + res.status));
              fireHomeSoulRipple();
              flySparkToConstellation(resultCard);
              closeHomeDeckResultCard();
              setHomeQuickFeedback(`Referência do YouTube salva no cofre (${title}).`);
            } catch (err) {
              setHomeQuickFeedback(`Erro ao salvar YouTube: ${err.message}`, true);
            }
            return;
          }
          if (e.target.closest('[data-deck-yt-research]') && homeDeckLastYouTube) {
            const topic = homeDeckLastYouTube.title || homeDeckLastYouTube.url || '';
            setHomeQuickMode('ask');
            if (quickInput) {
              quickInput.value = `Resumir e aprofundar: ${topic}`;
              quickInput.focus();
            }
            closeHomeDeckResultCard();
            return;
          }
          if (e.target.closest('[data-deck-apply-plan]')) {
            const chosen = homeDeckPendingPlan.filter((it) => it.checked);
            if (chosen.length === 0) {
              closeHomeDeckResultCard();
              return;
            }
            chosen.forEach((it) => {
              addLocalEventToday(it.title, it.slot, it.durationMins, 'Plano sugerido');
              addLocalTaskToday(it.title, it.slot);
            });
            if (quickInput) quickInput.value = '';
            updateHomeDeckIntentPill();
            closeHomeDeckResultCard();
            renderHomeTimelineAndTasks(window._homeLastBriefing || {});
            renderHomeDynamicChips();
            fireHomeSoulRipple();
            setHomeQuickFeedback(`${chosen.length} bloco(s) aplicados em Seu Dia.`);
          }
        });
      }

      const fallbacksWrap = document.getElementById('home-assistant-fallbacks');
      if (fallbacksWrap) {
        fallbacksWrap.addEventListener('click', (e) => {
          const ovBtn = e.target.closest('[data-toggle-providers-overflow]');
          if (ovBtn) {
            e.stopPropagation();
            const pop = document.getElementById('home-providers-overflow-popover');
            if (pop) {
              const nowHidden = pop.classList.toggle('is-hidden');
              ovBtn.setAttribute('aria-expanded', String(!nowHidden));
            }
            return;
          }
          const btn = e.target.closest('[data-open-picker-provider]');
          if (!btn) return;
          const pop = document.getElementById('home-providers-overflow-popover');
          if (pop) pop.classList.add('is-hidden');
          const gid = btn.getAttribute('data-open-picker-provider') || '';
          if (gid === 'custom') openHomeModelPickerModal('local', '');
          else if (gid === 'gemini') openHomeModelPickerModal('gemini', '');
          else openHomeModelPickerModal('cloud', gid);
        });
      }

      const openFleetDestination = (preferred) => {
        if (typeof window.switchTab === 'function') window.switchTab('tab-local');
        if (typeof window.openFleetStrategySubtab === 'function') {
          window.openFleetStrategySubtab(preferred || 'overview');
        } else if (typeof window.switchLocalSubtab === 'function') {
          const btnFleet = document.getElementById('btn-subtab-fleet');
          window.switchLocalSubtab(btnFleet ? 'fleet' : 'fallback');
        }
      };

      ['btn-home-fleet-fallback', 'btn-home-fleet-workers', 'home-moa-active-badge'].forEach((id) => {
        const el = document.getElementById(id);
        if (el) el.addEventListener('click', () => openFleetDestination(id));
      });

      const syncBtn = document.getElementById('btn-home-sync-hermes');
      const syncPop = document.getElementById('home-sync-hermes-popover');
      const syncCancelBtn = document.getElementById('btn-home-sync-cancel');
      const syncConfirmBtn = document.getElementById('btn-home-sync-confirm');
      if (syncBtn) {
        syncBtn.addEventListener('click', (e) => {
          e.stopPropagation();
          if (syncPop && !syncPop.classList.contains('is-hidden')) closeHomeSyncHermesPopover();
          else openHomeSyncHermesPopover();
        });
      }
      if (syncPop) {
        syncPop.addEventListener('change', (e) => {
          const allChk = e.target.closest('[data-sync-select-all]');
          if (allChk) {
            syncPop.querySelectorAll('input[data-sync-profile-id]').forEach((cb) => {
              cb.checked = allChk.checked;
            });
          }
        });
      }
      if (syncCancelBtn) syncCancelBtn.addEventListener('click', closeHomeSyncHermesPopover);
      if (syncConfirmBtn) syncConfirmBtn.addEventListener('click', submitHomeSyncHermes);

      const geminiTierBar = document.getElementById('home-gemini-tier-bar');
      if (geminiTierBar) {
        geminiTierBar.addEventListener('click', (e) => {
          const tierBtn = e.target.closest('[data-gemini-tier]');
          if (tierBtn) {
            loadHomeGeminiModels(tierBtn.getAttribute('data-gemini-tier') || 'free', false);
            return;
          }
          if (e.target.closest('#btn-gemini-tier-refresh')) {
            loadHomeGeminiModels(homeGeminiTier, true);
          }
        });
      }

      const taskQuickForm = document.getElementById('home-task-quick-form');
      const taskQuickInput = document.getElementById('home-task-quick-input');
      if (taskQuickForm && taskQuickInput) {
        taskQuickForm.addEventListener('submit', (e) => {
          e.preventDefault();
          const val = taskQuickInput.value.trim();
          if (!val) return;
          addLocalTaskToday(val, 'Hoje');
          taskQuickInput.value = '';
          renderHomeTimelineAndTasks(window._homeLastBriefing || {});
          renderHomeDynamicChips();
          fireHomeSoulRipple();
        });
      }

      const addFocusBtn = document.getElementById('btn-home-add-focus-slot');
      if (addFocusBtn) {
        addFocusBtn.addEventListener('click', () => {
          const slotStart = window._homeNextFreeSlotStart || 'Agora';
          addLocalEventToday('Bloco de foco', slotStart, 60, 'Foco protegido');
          renderHomeTimelineAndTasks(window._homeLastBriefing || {});
          renderHomeDynamicChips();
          fireHomeSoulRipple();
        });
      }

      const planDayBtn = document.getElementById('btn-home-plan-day');
      if (planDayBtn) {
        planDayBtn.addEventListener('click', () => {
          setHomeQuickMode('plan');
          if (quickInput) {
            const openTitles = getLocalTasksToday().filter((t) => !t.done).slice(0, 3).map((t) => t.title);
            if (!quickInput.value.trim() && openTitles.length > 0) {
              quickInput.value = openTitles.join(', ');
            }
            quickInput.focus();
            updateHomeDeckIntentPill();
          }
        });
      }

      const weatherBtn = document.getElementById('btn-home-weather');
      const weatherForm = document.getElementById('home-day-weather-form');
      const weatherCityInput = document.getElementById('home-weather-city-input');
      const weatherCancelBtn = document.getElementById('btn-home-weather-cancel');
      if (weatherBtn && weatherForm) {
        weatherBtn.addEventListener('click', () => {
          weatherForm.classList.toggle('is-hidden');
          if (!weatherForm.classList.contains('is-hidden') && weatherCityInput) {
            try { weatherCityInput.value = localStorage.getItem('souls.weather_city') || ''; } catch (_) {}
            weatherCityInput.focus();
          }
        });
      }
      if (weatherCancelBtn && weatherForm) {
        weatherCancelBtn.addEventListener('click', () => weatherForm.classList.add('is-hidden'));
      }
      if (weatherForm && weatherCityInput) {
        weatherForm.addEventListener('submit', (e) => {
          e.preventDefault();
          const c = weatherCityInput.value.trim();
          try {
            if (c) localStorage.setItem('souls.weather_city', c);
            else localStorage.removeItem('souls.weather_city');
            localStorage.removeItem('souls.weather_cache_v1');
          } catch (_) {}
          weatherForm.classList.add('is-hidden');
          loadHomeWeather(true);
        });
      }

      const shutdownBtn = document.getElementById('btn-home-shutdown-day');
      const shutdownCloseBtn = document.getElementById('btn-home-shutdown-close');
      const shutdownCancelBtn = document.getElementById('btn-home-shutdown-cancel');
      const shutdownSaveBtn = document.getElementById('btn-home-shutdown-save');
      const shutdownModal = document.getElementById('home-shutdown-modal');
      if (shutdownBtn) shutdownBtn.addEventListener('click', openHomeShutdownModal);
      if (shutdownCloseBtn) shutdownCloseBtn.addEventListener('click', closeHomeShutdownModal);
      if (shutdownCancelBtn) shutdownCancelBtn.addEventListener('click', closeHomeShutdownModal);
      if (shutdownModal) {
        shutdownModal.addEventListener('click', (e) => {
          if (e.target === shutdownModal) closeHomeShutdownModal();
        });
      }
      if (shutdownSaveBtn) {
        shutdownSaveBtn.addEventListener('click', async () => {
          const nextStepInput = document.getElementById('shutdown-next-step-input');
          const nextStep = (nextStepInput ? nextStepInput.value : '').trim();
          const rows = Array.from(document.querySelectorAll('#home-tasks-list .home-task-row'));
          const doneCount = rows.filter((r) => r.classList.contains('is-done')).length;
          const pendingCount = Math.max(0, rows.length - doneCount);
          try {
            localStorage.setItem('souls.tomorrow_first_step', JSON.stringify({
              date: getTodayDateKey(),
              text: nextStep
            }));
          } catch (_) {}
          shutdownSaveBtn.disabled = true;
          try {
            const res = await fetch('/api/v1/google/quick-capture', {
              method: 'POST',
              headers: { 'Content-Type': 'application/json' },
              body: JSON.stringify({
                title: `Fechamento do dia (${getTodayDateKey()})`,
                body: `Concluídas hoje: ${doneCount}\nPendentes: ${pendingCount}\nPrimeiro passo de amanhã: ${nextStep || '(não definido)'}`,
                tags: ['daily-shutdown', 'tomorrow-first-step']
              })
            });
            const data = await res.json();
            if (!res.ok || data.status !== 'success') throw new Error(data.message || ('HTTP ' + res.status));
            closeHomeShutdownModal();
            fireHomeSoulRipple();
            if (typeof window.showToast === 'function') {
              window.showToast('Fechamento salvo no cofre! Bom descanso.', 'success');
            }
          } catch (err) {
            if (typeof window.showToast === 'function') {
              window.showToast('Erro ao salvar fechamento: ' + err.message, 'error');
            }
          } finally {
            shutdownSaveBtn.disabled = false;
          }
        });
      }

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
          if (homeModelActiveTab === 'gemini' && !homeGeminiCatalog.loaded) {
            loadHomeGeminiModels(homeGeminiTier, false);
          }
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
          if (e.target.closest('[data-go-connections]')) {
            closeHomeModelPickerModal();
            if (typeof window.switchTab === 'function') window.switchTab('tab-connections');
            return;
          }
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
        const syncPopover = document.getElementById('home-sync-hermes-popover');
        if (syncPopover && !syncPopover.classList.contains('is-hidden') && !syncPopover.contains(e.target) && !e.target.closest('#btn-home-sync-hermes')) {
          closeHomeSyncHermesPopover();
        }
        const provPop = document.getElementById('home-providers-overflow-popover');
        if (provPop && !provPop.classList.contains('is-hidden') && !provPop.contains(e.target) && !e.target.closest('#btn-home-providers-overflow')) {
          provPop.classList.add('is-hidden');
          document.getElementById('btn-home-providers-overflow')?.setAttribute('aria-expanded', 'false');
        }
      });

      document.addEventListener('keydown', (e) => {
        if (e.key === 'Escape') {
          closeInfoPopover();
          closeSoulIdentityPopover();
          closeHomeSyncHermesPopover();
          const provPop = document.getElementById('home-providers-overflow-popover');
          if (provPop) provPop.classList.add('is-hidden');
          closeHomeModelPickerModal();
          closeHomeShutdownModal();
        }
      });

      setInterval(updateHomeClockAndGreeting, 30000);
      loadHomeDailySurface();
      loadHomeSoulVoice({ instant: false });
      hydrateHomeDealsAndFreeStrip();
      loadHomeWeather(false);
    }

    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', initHomeStudioSurface, { once: true });
    } else {
      initHomeStudioSurface();
    }

    window.loadHomeDailySurface = loadHomeDailySurface;
    window.openHomeModelPickerModal = openHomeModelPickerModal;
    window.closeHomeModelPickerModal = closeHomeModelPickerModal;
