(function () {
  'use strict';
  const STUDIO_MARKER = 'SOULS_DEV_STUDIO_OVERLAY';
  if (window.SoulsStudio && window.SoulsStudio.__marker === STUDIO_MARKER) {
    window.SoulsStudio.open();
    return;
  }

  function esc(val) {
    if (typeof window.escapeHtml === 'function') return window.escapeHtml(val);
    return String(val == null ? '' : val)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function activeTabId() {
    const pane = document.querySelector('.tab-pane.active');
    return (pane && pane.id) || (window.location.hash ? window.location.hash.replace('#', '') : 'tab-overview');
  }

  function resolveOpenModalId() {
    const backdrops = Array.from(document.querySelectorAll('.modal-backdrop, .modal-overlay'));
    for (let i = backdrops.length - 1; i >= 0; i--) {
      const el = backdrops[i];
      if (!el.id || el.id.startsWith('souls-studio-')) continue;
      if (el.classList.contains('active') || el.classList.contains('show') || el.classList.contains('is-open')) {
        return el.id;
      }
      try {
        const cs = getComputedStyle(el);
        const opacity = Number.parseFloat(cs.opacity || '1');
        if (cs.display && cs.display !== 'none' && cs.visibility !== 'hidden' && opacity > 0.01) {
          return el.id;
        }
      } catch (_) {}
    }
    return null;
  }

  function resolveActiveSubtab(tabId) {
    const tabEl = document.getElementById(tabId);
    if (!tabEl) return null;
    if (tabId === 'tab-settings') {
      const pane = tabEl.querySelector('.settings-pane.active');
      if (pane && pane.id) return pane.id;
    }
    if (tabId === 'tab-local') {
      const btn = tabEl.querySelector('.subtabs-bar .subtab-btn.active');
      if (btn && btn.id) return btn.id.replace(/^btn-subtab-/, '');
    }
    const dataSelectors = [
      ['.subtab-btn.active[data-gh-view]', 'data-gh-view'],
      ['.anthro-subnav-btn.active[data-anthro-subtab]', 'data-anthro-subtab'],
      ['.subtab-btn.active[data-status]', 'data-status']
    ];
    for (let i = 0; i < dataSelectors.length; i++) {
      const [sel, attr] = dataSelectors[i];
      const match = tabEl.querySelector(sel);
      if (match) return match.getAttribute(attr);
    }
    const activeSubBtn = tabEl.querySelector('.subtabs-bar .subtab-btn.active');
    if (activeSubBtn) {
      return activeSubBtn.id || (activeSubBtn.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 32) || null;
    }
    return null;
  }

  function resolveStudioContext() {
    const tab = activeTabId();
    return {
      tab,
      subtab: resolveActiveSubtab(tab),
      modal: resolveOpenModalId(),
      ui_mode: typeof window.getSoulsUiMode === 'function' ? window.getSoulsUiMode() : 'simple'
    };
  }

  const STUDIO_DRAFT_KEY = 'souls.studio_draft_v2';

  function saveDraftToStorage() {
    try {
      const notesEl = document.getElementById('souls-studio-notes');
      const draft = {
        pinSeq: state.pinSeq,
        pins: state.pins.map((p) => ({
          id: p.id,
          tab: p.tab,
          subtab: p.subtab || null,
          modal: p.modal || null,
          ui_mode: p.ui_mode || 'simple',
          selector: p.selector,
          text_preview: p.text_preview,
          note: p.note,
          rect: p.rect || null,
          anchor: p.anchor || null
        })),
        reorders: state.reorders,
        text_edits: Array.from(state.textEdits.entries()),
        notes: notesEl ? notesEl.value : '',
        saved_at_utc: new Date().toISOString()
      };
      localStorage.setItem(STUDIO_DRAFT_KEY, JSON.stringify(draft));
    } catch (_) {}
  }

  function restoreDraftFromStorage() {
    try {
      const raw = localStorage.getItem(STUDIO_DRAFT_KEY);
      if (!raw) return;
      const draft = JSON.parse(raw);
      if (!draft || typeof draft !== 'object') return;
      if (Array.isArray(draft.pins)) {
        state.pins = draft.pins.map((p) => Object.assign({}, p, { element: null }));
      }
      if (typeof draft.pinSeq === 'number' && draft.pinSeq >= 1) {
        state.pinSeq = draft.pinSeq;
      }
      if (Array.isArray(draft.reorders)) {
        state.reorders = draft.reorders;
      }
      if (Array.isArray(draft.text_edits)) {
        state.textEdits = new Map(draft.text_edits);
      }
      const notesEl = document.getElementById('souls-studio-notes');
      if (notesEl && typeof draft.notes === 'string') {
        notesEl.value = draft.notes;
      }
    } catch (_) {}
  }

  function formatPinContextBadge(p) {
    const tabShort = String(p.tab || '').replace(/^tab-/, '');
    const parts = [tabShort];
    if (p.subtab) parts.push(String(p.subtab).replace(/^subtab-/, ''));
    if (p.modal) parts.push('modal');
    return parts.filter(Boolean).join(' › ');
  }

  function navigateToPinContext(pin) {
    if (!pin) return;
    const ctx = resolveStudioContext();
    if (pin.tab && pin.tab !== ctx.tab && typeof window.switchTab === 'function') {
      window.switchTab(pin.tab);
    }
    if (pin.subtab) {
      if (pin.tab === 'tab-settings' && typeof window.switchSettingsSubtab === 'function') {
        window.switchSettingsSubtab(pin.subtab);
      } else if (pin.tab === 'tab-local' && typeof window.switchLocalSubtab === 'function') {
        window.switchLocalSubtab(pin.subtab);
      } else {
        const subBtn = document.getElementById(pin.subtab)
          || document.querySelector(`#${CSS.escape(pin.tab)} [data-gh-view="${CSS.escape(pin.subtab)}"]`)
          || document.querySelector(`#${CSS.escape(pin.tab)} [data-anthro-subtab="${CSS.escape(pin.subtab)}"]`)
          || document.querySelector(`#${CSS.escape(pin.tab)} [data-status="${CSS.escape(pin.subtab)}"]`);
        if (subBtn && typeof subBtn.click === 'function') subBtn.click();
      }
    }
    setTimeout(() => {
      const target = (pin.element && document.body.contains(pin.element))
        ? pin.element
        : document.querySelector(pin.selector);
      if (target) {
        pin.element = target;
        target.scrollIntoView({ behavior: 'smooth', block: 'center' });
      }
      renderPins();
    }, 80);
  }

  function computeSelector(el) {
    if (!el || el.nodeType !== 1) return '';
    if (el.id) return '#' + el.id;
    const parts = [];
    let cur = el;
    let depth = 0;
    while (cur && cur.nodeType === 1 && depth < 5) {
      if (cur.id) {
        parts.unshift('#' + cur.id);
        break;
      }
      let seg = cur.tagName.toLowerCase();
      if (cur.dataset && cur.dataset.tab) {
        seg += `[data-tab="${cur.dataset.tab}"]`;
      } else if (cur.classList && cur.classList.length > 0) {
        const cls = Array.from(cur.classList)
          .filter(c => !c.startsWith('souls-studio-'))
          .slice(0, 2);
        if (cls.length) seg += '.' + cls.join('.');
      }
      if (cur.parentElement) {
        const siblings = Array.from(cur.parentElement.children).filter(c => c.tagName === cur.tagName);
        if (siblings.length > 1) {
          seg += `:nth-of-type(${siblings.indexOf(cur) + 1})`;
        }
      }
      parts.unshift(seg);
      cur = cur.parentElement;
      depth++;
    }
    return parts.join(' > ');
  }

  function isStudioEl(el) {
    return !!(el && el.closest && (el.closest('#souls-studio-dock') || el.closest('#souls-studio-pin-layer') || el.closest('#souls-studio-note-modal') || el.closest('#souls-studio-move-bar')));
  }

  const state = {
    isOpen: false,
    minimized: false,
    tool: 'navigate', // 'navigate' | 'pin' | 'move' | 'edit'
    pins: [],
    pinSeq: 1,
    reorders: [],
    textEdits: new Map(), // key = selector -> { tab, selector, before, after }
    selectedMoveBlock: null,
    dragSrcBlock: null,
    pendingPinTarget: null,
    dockOffset: { x: 20, y: 20 }
  };

  function injectStyles() {
    if (document.getElementById('souls-studio-style')) return;
    const style = document.createElement('style');
    style.id = 'souls-studio-style';
    style.textContent = `
      .souls-studio-dock {
        position: fixed;
        right: 20px;
        bottom: 20px;
        width: 348px;
        max-width: calc(100vw - 24px);
        background: #16161b;
        color: #f3f1ec;
        border: 1px solid rgba(216, 155, 82, 0.36);
        border-radius: 12px;
        box-shadow: 0 18px 42px rgba(0, 0, 0, 0.65);
        z-index: 9500;
        font-family: 'Segoe UI Variable', 'Inter', system-ui, sans-serif;
        font-size: 12px;
        line-height: 1.4;
      }
      .souls-studio-head {
        display: flex;
        align-items: center;
        justify-content: space-between;
        padding: 9px 12px;
        background: #1d1d23;
        border-bottom: 1px solid rgba(245, 240, 232, 0.09);
        border-radius: 12px 12px 0 0;
        cursor: move;
        user-select: none;
      }
      .souls-studio-badge {
        display: inline-flex;
        align-items: center;
        gap: 6px;
        font-weight: 600;
        color: #f3f1ec;
      }
      .souls-studio-dot {
        width: 8px;
        height: 8px;
        border-radius: 999px;
        background: #d89b52;
      }
      .souls-studio-body {
        padding: 10px 12px 12px;
        display: flex;
        flex-direction: column;
        gap: 10px;
      }
      .souls-studio-dock.is-minimized .souls-studio-body {
        display: none;
      }
      .souls-studio-tools {
        display: grid;
        grid-template-columns: repeat(3, 1fr);
        gap: 6px;
      }
      .souls-studio-btn {
        background: #1d1d23;
        color: #a7a49e;
        border: 1px solid rgba(245, 240, 232, 0.1);
        border-radius: 7px;
        padding: 6px 8px;
        font-size: 11px;
        font-weight: 500;
        cursor: pointer;
        text-align: center;
        transition: background-color 120ms ease, color 120ms ease, border-color 120ms ease;
      }
      .souls-studio-btn:hover {
        background: #25252d;
        color: #f3f1ec;
      }
      .souls-studio-btn.is-active {
        background: rgba(216, 155, 82, 0.16);
        border-color: rgba(216, 155, 82, 0.45);
        color: #f3f1ec;
      }
      .souls-studio-btn-primary {
        background: #d89b52;
        color: #18130d;
        border-color: #d89b52;
        font-weight: 600;
      }
      .souls-studio-btn-primary:hover {
        background: #e2a963;
        color: #18130d;
      }
      .souls-studio-icon-btn {
        background: transparent;
        border: 1px solid rgba(245, 240, 232, 0.12);
        color: #a7a49e;
        border-radius: 6px;
        width: 24px;
        height: 24px;
        cursor: pointer;
        font-size: 12px;
        line-height: 1;
      }
      .souls-studio-icon-btn:hover {
        color: #f3f1ec;
        background: rgba(255, 255, 255, 0.06);
      }
      .souls-studio-hint {
        color: #a7a49e;
        font-size: 11px;
        background: #111115;
        border: 1px solid rgba(245, 240, 232, 0.07);
        border-radius: 7px;
        padding: 7px 9px;
      }
      .souls-studio-list {
        max-height: 150px;
        overflow-y: auto;
        display: flex;
        flex-direction: column;
        gap: 5px;
      }
      .souls-studio-list-item {
        display: flex;
        align-items: flex-start;
        justify-content: space-between;
        gap: 8px;
        background: #1d1d23;
        border: 1px solid rgba(245, 240, 232, 0.08);
        border-radius: 7px;
        padding: 6px 8px;
        font-size: 11px;
      }
      .souls-studio-pin-layer {
        position: fixed;
        inset: 0;
        pointer-events: none;
        z-index: 9400;
      }
      .souls-studio-pin-badge {
        position: fixed;
        width: 22px;
        height: 22px;
        border-radius: 999px;
        background: #d89b52;
        color: #18130d;
        border: 2px solid #0e0e11;
        font-weight: 700;
        font-size: 11px;
        display: flex;
        align-items: center;
        justify-content: center;
        box-shadow: 0 4px 12px rgba(0, 0, 0, 0.55);
        pointer-events: auto;
        cursor: grab;
        transform: translate(-50%, -50%);
      }
      .souls-studio-pin-badge:active {
        cursor: grabbing;
      }
      .souls-studio-save-status {
        font-size: 11px;
        color: #55a583;
        min-height: 16px;
        display: none;
      }
      .souls-studio-save-status.is-visible {
        display: block;
      }
      .souls-studio-move-bar {
        position: fixed;
        display: none;
        align-items: center;
        gap: 6px;
        background: #1d1d23;
        border: 1px solid rgba(103, 184, 205, 0.45);
        border-radius: 8px;
        padding: 4px 8px;
        z-index: 9450;
        box-shadow: 0 8px 24px rgba(0, 0, 0, 0.55);
      }
      .souls-studio-move-selected {
        outline: 2px dashed #67b8cd !important;
        outline-offset: 3px;
      }
      .souls-studio-edited-text {
        outline: 1px solid rgba(216, 155, 82, 0.65) !important;
        outline-offset: 2px;
        border-radius: 4px;
      }
      .souls-studio-modal-backdrop {
        position: fixed;
        inset: 0;
        background: rgba(0, 0, 0, 0.62);
        display: flex;
        align-items: center;
        justify-content: center;
        z-index: 9600;
      }
      .souls-studio-modal-card {
        width: 420px;
        max-width: calc(100vw - 24px);
        background: #16161b;
        color: #f3f1ec;
        border: 1px solid rgba(245, 240, 232, 0.16);
        border-radius: 12px;
        padding: 16px;
        box-shadow: 0 22px 50px rgba(0, 0, 0, 0.72);
        font-family: 'Segoe UI Variable', 'Inter', system-ui, sans-serif;
      }
      .souls-studio-textarea {
        width: 100%;
        min-height: 82px;
        background: #0e0e11;
        color: #f3f1ec;
        border: 1px solid rgba(245, 240, 232, 0.14);
        border-radius: 8px;
        padding: 8px 10px;
        font-size: 12px;
        resize: vertical;
      }
    `;
    document.head.appendChild(style);
  }

  function createDom() {
    if (!document.getElementById('souls-studio-pin-layer')) {
      const layer = document.createElement('div');
      layer.id = 'souls-studio-pin-layer';
      layer.className = 'souls-studio-pin-layer';
      document.body.appendChild(layer);
    }

    if (!document.getElementById('souls-studio-move-bar')) {
      const bar = document.createElement('div');
      bar.id = 'souls-studio-move-bar';
      bar.className = 'souls-studio-move-bar';
      bar.innerHTML = `
        <span style="font-size:11px;color:#67b8cd;font-weight:600;">Bloco</span>
        <button type="button" class="souls-studio-btn" data-studio-move="up">↑ Subir</button>
        <button type="button" class="souls-studio-btn" data-studio-move="down">↓ Descer</button>
      `;
      bar.addEventListener('click', (e) => {
        const btn = e.target.closest('[data-studio-move]');
        if (!btn) return;
        moveSelectedBlock(btn.getAttribute('data-studio-move'));
      });
      document.body.appendChild(bar);
    }

    if (!document.getElementById('souls-studio-dock')) {
      const dock = document.createElement('aside');
      dock.id = 'souls-studio-dock';
      dock.className = 'souls-studio-dock';
      dock.setAttribute('aria-label', 'Modo Estúdio de Interface');
      dock.innerHTML = `
        <div class="souls-studio-head" id="souls-studio-drag-handle">
          <div class="souls-studio-badge">
            <span class="souls-studio-dot"></span>
            <span>Modo Estúdio</span>
            <span id="souls-studio-counts" style="font-size:11px;color:#a7a49e;font-weight:400;"></span>
          </div>
          <div style="display:flex;gap:4px;">
            <button type="button" class="souls-studio-icon-btn" id="souls-studio-min-btn" title="Minimizar">_</button>
            <button type="button" class="souls-studio-icon-btn" id="souls-studio-close-btn" title="Fechar Estúdio (Esc)">×</button>
          </div>
        </div>
        <div class="souls-studio-body">
          <div class="souls-studio-tools">
            <button type="button" class="souls-studio-btn is-active" data-studio-tool="navigate">Navegar</button>
            <button type="button" class="souls-studio-btn" data-studio-tool="pin">Pino direto</button>
            <button type="button" class="souls-studio-btn" data-studio-tool="move">Mover</button>
            <button type="button" class="souls-studio-btn" data-studio-tool="edit">Editar</button>
          </div>
          <div class="souls-studio-hint" id="souls-studio-hint"></div>
          <div class="souls-studio-list" id="souls-studio-pin-list"></div>
          <textarea class="souls-studio-textarea" id="souls-studio-notes" placeholder="Observações gerais sobre esta tela (opcional)..."></textarea>
          <div class="souls-studio-save-status" id="souls-studio-save-status"></div>
          <div style="display:flex;gap:6px;">
            <button type="button" class="souls-studio-btn" id="souls-studio-clear-btn">Limpar</button>
            <button type="button" class="souls-studio-btn" id="souls-studio-copy-btn">Copiar JSON</button>
            <button type="button" class="souls-studio-btn souls-studio-btn-primary" id="souls-studio-save-btn" style="flex:1;">Salvar p/ Agente</button>
          </div>
        </div>
      `;
      document.body.appendChild(dock);
      wireDockEvents(dock);
    }
  }

  function wireDockEvents(dock) {
    dock.querySelectorAll('[data-studio-tool]').forEach((btn) => {
      btn.addEventListener('click', () => {
        state.tool = btn.getAttribute('data-studio-tool') || 'pin';
        clearMoveSelection();
        renderDock();
      });
    });

    const minBtn = document.getElementById('souls-studio-min-btn');
    if (minBtn) {
      minBtn.addEventListener('click', () => {
        state.minimized = !state.minimized;
        dock.classList.toggle('is-minimized', state.minimized);
      });
    }

    const closeBtn = document.getElementById('souls-studio-close-btn');
    if (closeBtn) {
      closeBtn.addEventListener('click', closeStudio);
    }

    const clearBtn = document.getElementById('souls-studio-clear-btn');
    if (clearBtn) {
      clearBtn.addEventListener('click', clearAllEdits);
    }

    const copyBtn = document.getElementById('souls-studio-copy-btn');
    if (copyBtn) {
      copyBtn.addEventListener('click', copySnapshotSync);
    }

    const saveBtn = document.getElementById('souls-studio-save-btn');
    if (saveBtn) {
      saveBtn.addEventListener('click', saveSnapshot);
    }

    const notesEl = document.getElementById('souls-studio-notes');
    if (notesEl) {
      notesEl.addEventListener('input', saveDraftToStorage);
    }

    const pinList = document.getElementById('souls-studio-pin-list');
    if (pinList) {
      pinList.addEventListener('click', (e) => {
        const rmBtn = e.target.closest('[data-pin-remove]');
        if (rmBtn) {
          const pid = Number(rmBtn.getAttribute('data-pin-remove'));
          state.pins = state.pins.filter(p => p.id !== pid);
          saveDraftToStorage();
          renderPins();
          renderDock();
          return;
        }
        const goBtn = e.target.closest('[data-pin-focus]');
        if (goBtn) {
          const pid = Number(goBtn.getAttribute('data-pin-focus'));
          const pin = state.pins.find(p => p.id === pid);
          if (pin) {
            navigateToPinContext(pin);
          }
        }
      });
    }

    // Draggable dock by header
    const handle = document.getElementById('souls-studio-drag-handle');
    if (handle) {
      let dragging = false;
      let startX = 0;
      let startY = 0;
      let origLeft = 0;
      let origTop = 0;
      handle.addEventListener('mousedown', (e) => {
        if (e.target.closest('button')) return;
        dragging = true;
        const rect = dock.getBoundingClientRect();
        startX = e.clientX;
        startY = e.clientY;
        origLeft = rect.left;
        origTop = rect.top;
        dock.style.right = 'auto';
        dock.style.bottom = 'auto';
        dock.style.left = origLeft + 'px';
        dock.style.top = origTop + 'px';
      });
      document.addEventListener('mousemove', (e) => {
        if (!dragging) return;
        const dx = e.clientX - startX;
        const dy = e.clientY - startY;
        const nextLeft = Math.max(8, Math.min(window.innerWidth - 120, origLeft + dx));
        const nextTop = Math.max(8, Math.min(window.innerHeight - 60, origTop + dy));
        dock.style.left = nextLeft + 'px';
        dock.style.top = nextTop + 'px';
      });
      document.addEventListener('mouseup', () => {
        dragging = false;
      });
    }
  }

  function renderDock() {
    const dock = document.getElementById('souls-studio-dock');
    if (!dock) return;

    dock.querySelectorAll('[data-studio-tool]').forEach((btn) => {
      btn.classList.toggle('is-active', btn.getAttribute('data-studio-tool') === state.tool);
    });

    const countsEl = document.getElementById('souls-studio-counts');
    if (countsEl) {
      countsEl.textContent = `${state.reorders.length} mov · ${state.textEdits.size} txt · ${state.pins.length} pinos`;
    }

    const hintEl = document.getElementById('souls-studio-hint');
    if (hintEl) {
      if (state.tool === 'navigate') {
        hintEl.textContent = 'Cliques normais funcionam livremente (abas, botões, modais). Segure Alt+Clique em qualquer elemento para fixar um pino.';
      } else if (state.tool === 'pin') {
        hintEl.textContent = 'Clique no ponto exato para fixar um pino numerado. Arraste qualquer pino para ajustar ou clique nele para editar.';
      } else if (state.tool === 'move') {
        hintEl.textContent = 'Clique em um card ou bloco para subir (↑), descer (↓) ou arrastar para outra posição.';
      } else {
        hintEl.textContent = 'Dê duplo-clique em qualquer título, botão ou texto para editar ao vivo e testar o tamanho.';
      }
    }

    const listEl = document.getElementById('souls-studio-pin-list');
    if (listEl) {
      if (state.pins.length === 0) {
        listEl.innerHTML = '<div style="font-size:11px;color:#8a867f;padding:2px 0;">Nenhum pino marcado nesta sessão ainda.</div>';
      } else {
        listEl.innerHTML = state.pins.map((p) => `
          <div class="souls-studio-list-item">
            <button type="button" data-pin-focus="${p.id}" style="background:none;border:none;color:inherit;text-align:left;cursor:pointer;flex:1;min-width:0;padding:0;">
              <div style="display:flex;align-items:center;gap:6px;flex-wrap:wrap;margin-bottom:2px;">
                <strong style="color:#d89b52;">#${p.id}</strong>
                <span style="font-size:10px;padding:1px 5px;border-radius:4px;background:rgba(103,184,205,0.14);color:#67b8cd;">${esc(formatPinContextBadge(p))}</span>
              </div>
              <div style="color:#f3f1ec;">${esc(p.note || p.text_preview || p.selector)}</div>
              <div style="font-size:10px;color:#8a867f;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${esc(p.selector)}</div>
            </button>
            <button type="button" class="souls-studio-icon-btn" data-pin-remove="${p.id}" title="Remover pino">×</button>
          </div>
        `).join('');
      }
    }
  }

  function clampNum(v, min, max) {
    return Math.min(max, Math.max(min, v));
  }

  function renderPins() {
    const layer = document.getElementById('souls-studio-pin-layer');
    if (!layer) return;
    layer.innerHTML = '';
    const ctx = resolveStudioContext();
    state.pins.forEach((pin) => {
      if (pin.tab !== ctx.tab) return;
      if (pin.subtab && ctx.subtab && pin.subtab !== ctx.subtab) return;
      if (ctx.modal) {
        if (pin.modal !== ctx.modal) return;
      } else if (pin.modal) {
        return;
      }
      const target = (pin.element && document.body.contains(pin.element))
        ? pin.element
        : document.querySelector(pin.selector);
      if (!target) return;
      pin.element = target;
      const r = target.getBoundingClientRect();
      if (r.width === 0 && r.height === 0) return;
      try {
        const st = getComputedStyle(target);
        if (st.visibility === 'hidden' || st.display === 'none') return;
      } catch (_) {}

      const anchor = pin.anchor && typeof pin.anchor.rel_x === 'number' && typeof pin.anchor.rel_y === 'number'
        ? pin.anchor
        : { rel_x: 0.5, rel_y: 0.5 };

      const badge = document.createElement('button');
      badge.type = 'button';
      badge.className = 'souls-studio-pin-badge';
      badge.textContent = String(pin.id);
      badge.title = `#${pin.id}: ${pin.note || pin.selector} (arraste para mover)`;
      badge.style.left = clampNum(r.left + r.width * anchor.rel_x, 16, window.innerWidth - 16) + 'px';
      badge.style.top = clampNum(r.top + r.height * anchor.rel_y, 16, window.innerHeight - 16) + 'px';

      let dragged = false;
      badge.addEventListener('mousedown', (downEv) => {
        if (downEv.button !== 0) return;
        downEv.stopPropagation();
        downEv.preventDefault();
        const startX = downEv.clientX;
        const startY = downEv.clientY;
        dragged = false;

        const onMove = (moveEv) => {
          const dx = moveEv.clientX - startX;
          const dy = moveEv.clientY - startY;
          if (!dragged && Math.hypot(dx, dy) > 4) {
            dragged = true;
          }
          if (!dragged) return;
          const nx = clampNum(moveEv.clientX, 16, window.innerWidth - 16);
          const ny = clampNum(moveEv.clientY, 16, window.innerHeight - 16);
          badge.style.left = nx + 'px';
          badge.style.top = ny + 'px';
        };

        const onUp = (upEv) => {
          document.removeEventListener('mousemove', onMove);
          document.removeEventListener('mouseup', onUp);
          if (dragged) {
            const tr = target.getBoundingClientRect();
            pin.anchor = {
              rel_x: Number(clampNum((upEv.clientX - tr.left) / Math.max(1, tr.width), 0.01, 0.99).toFixed(4)),
              rel_y: Number(clampNum((upEv.clientY - tr.top) / Math.max(1, tr.height), 0.02, 0.98).toFixed(4))
            };
            pin.rect = {
              x: Math.round(tr.left),
              y: Math.round(tr.top),
              w: Math.round(tr.width),
              h: Math.round(tr.height)
            };
            saveDraftToStorage();
            setTimeout(() => { dragged = false; }, 0);
          }
        };

        document.addEventListener('mousemove', onMove);
        document.addEventListener('mouseup', onUp);
      });

      badge.addEventListener('click', (e) => {
        e.stopPropagation();
        if (dragged) return;
        openPinModal(pin.element || target, pin, null);
      });
      layer.appendChild(badge);
    });
  }

  function openPinModal(targetEl, existingPin, clickPt) {
    const prev = document.getElementById('souls-studio-note-modal');
    if (prev) prev.remove();

    const selector = existingPin ? existingPin.selector : computeSelector(targetEl);
    const previewText = existingPin
      ? existingPin.text_preview
      : (targetEl.innerText || targetEl.value || targetEl.getAttribute('aria-label') || '').trim().replace(/\s+/g, ' ').slice(0, 80);

    let pendingAnchor = existingPin && existingPin.anchor
      ? existingPin.anchor
      : { rel_x: 0.5, rel_y: 0.5 };
    if (!existingPin && clickPt && typeof clickPt.clientX === 'number' && typeof clickPt.clientY === 'number') {
      const rClick = targetEl.getBoundingClientRect();
      pendingAnchor = {
        rel_x: Number(clampNum((clickPt.clientX - rClick.left) / Math.max(1, rClick.width), 0.01, 0.99).toFixed(4)),
        rel_y: Number(clampNum((clickPt.clientY - rClick.top) / Math.max(1, rClick.height), 0.02, 0.98).toFixed(4))
      };
    }

    const backdrop = document.createElement('div');
    backdrop.id = 'souls-studio-note-modal';
    backdrop.className = 'souls-studio-modal-backdrop';
    backdrop.setAttribute('role', 'dialog');
    backdrop.setAttribute('aria-modal', 'true');
    backdrop.setAttribute('aria-label', existingPin ? `Editar pino #${existingPin.id}` : 'Novo pino de revisão');

    const card = document.createElement('div');
    card.className = 'souls-studio-modal-card';
    card.innerHTML = `
      <div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:8px;">
        <strong style="font-size:13px;color:#f3f1ec;">${existingPin ? `Editar Pino #${existingPin.id}` : `Novo Pino #${state.pinSeq}`}</strong>
        <button type="button" class="souls-studio-icon-btn" id="souls-studio-modal-cancel-x" aria-label="Fechar">×</button>
      </div>
      <div style="font-size:11px;color:#a7a49e;margin-bottom:8px;word-break:break-all;">
        Seletor: <code style="color:#67b8cd;">${esc(selector)}</code>
      </div>
      <textarea class="souls-studio-textarea" id="souls-studio-modal-input" placeholder="Descreva o ajuste desejado neste ponto..."></textarea>
      <div style="display:flex;justify-content:flex-end;gap:8px;margin-top:10px;">
        <button type="button" class="souls-studio-btn" id="souls-studio-modal-cancel">Cancelar</button>
        <button type="button" class="souls-studio-btn souls-studio-btn-primary" id="souls-studio-modal-confirm">Salvar Pino</button>
      </div>
    `;
    backdrop.appendChild(card);
    document.body.appendChild(backdrop);

    const input = document.getElementById('souls-studio-modal-input');
    if (input) {
      input.value = existingPin ? (existingPin.note || '') : '';
      input.focus();
    }

    const closeModal = () => {
      backdrop.remove();
      document.removeEventListener('keydown', onModalEsc);
    };
    const onModalEsc = (ev) => {
      if (ev.key === 'Escape') {
        ev.stopPropagation();
        closeModal();
      }
    };
    document.addEventListener('keydown', onModalEsc);

    backdrop.addEventListener('click', (e) => {
      if (e.target === backdrop) closeModal();
    });
    document.getElementById('souls-studio-modal-cancel-x')?.addEventListener('click', closeModal);
    document.getElementById('souls-studio-modal-cancel')?.addEventListener('click', closeModal);
    document.getElementById('souls-studio-modal-confirm')?.addEventListener('click', () => {
      const note = (input ? input.value : '').trim();
      const rectObj = targetEl.getBoundingClientRect();
      const rect = {
        x: Math.round(rectObj.left),
        y: Math.round(rectObj.top),
        w: Math.round(rectObj.width),
        h: Math.round(rectObj.height)
      };
      if (existingPin) {
        existingPin.note = note;
        existingPin.rect = rect;
        if (!existingPin.anchor) existingPin.anchor = pendingAnchor;
      } else {
        const ctxNow = resolveStudioContext();
        state.pins.push({
          id: state.pinSeq++,
          tab: ctxNow.tab,
          subtab: ctxNow.subtab,
          modal: ctxNow.modal,
          ui_mode: ctxNow.ui_mode,
          selector,
          text_preview: previewText,
          note,
          rect,
          anchor: pendingAnchor,
          element: targetEl
        });
      }
      saveDraftToStorage();
      closeModal();
      renderPins();
      renderDock();
    });
  }

  function findMovableBlock(el) {
    if (!el || isStudioEl(el)) return null;
    const pane = document.querySelector('.tab-pane.active');
    if (!pane || !pane.contains(el)) return null;
    const candidate = el.closest('.card, .brain-hero, .stat-box, .grid-2x2 > *, .tab-pane.active > div');
    if (!candidate || !pane.contains(candidate) || !candidate.parentElement) return null;
    return candidate;
  }

  function positionMoveBar(block) {
    const bar = document.getElementById('souls-studio-move-bar');
    if (!bar || !block) return;
    const r = block.getBoundingClientRect();
    bar.style.display = 'flex';
    bar.style.left = Math.max(10, Math.min(window.innerWidth - 180, r.left)) + 'px';
    bar.style.top = Math.max(10, r.top - 34) + 'px';
  }

  function clearMoveSelection() {
    if (state.selectedMoveBlock) {
      state.selectedMoveBlock.classList.remove('souls-studio-move-selected');
      state.selectedMoveBlock.removeAttribute('draggable');
      state.selectedMoveBlock = null;
    }
    const bar = document.getElementById('souls-studio-move-bar');
    if (bar) bar.style.display = 'none';
  }

  function selectMoveBlock(block) {
    clearMoveSelection();
    state.selectedMoveBlock = block;
    block.classList.add('souls-studio-move-selected');
    block.setAttribute('draggable', 'true');
    positionMoveBar(block);
  }

  function moveSelectedBlock(direction) {
    const block = state.selectedMoveBlock;
    if (!block || !block.parentElement) return;
    const parent = block.parentElement;
    const children = Array.from(parent.children);
    const fromIdx = children.indexOf(block);
    if (fromIdx === -1) return;

    const toIdx = direction === 'up' ? fromIdx - 1 : fromIdx + 1;
    if (toIdx < 0 || toIdx >= children.length) return;

    if (direction === 'up') {
      parent.insertBefore(block, children[toIdx]);
    } else {
      parent.insertBefore(children[toIdx], block);
    }

    const ctxNow = resolveStudioContext();
    state.reorders.push({
      tab: ctxNow.tab,
      subtab: ctxNow.subtab,
      selector: computeSelector(block),
      from_index: fromIdx,
      to_index: toIdx,
      label: (block.innerText || '').trim().replace(/\s+/g, ' ').slice(0, 60)
    });
    saveDraftToStorage();
    positionMoveBar(block);
    renderPins();
    renderDock();
  }

  function handleDocumentClick(e) {
    if (!state.isOpen || isStudioEl(e.target)) return;
    if (document.getElementById('souls-studio-note-modal')) return;

    // Alt+Click always drops a numbered pin regardless of selected tool
    if (e.altKey || state.tool === 'pin') {
      e.preventDefault();
      e.stopPropagation();
      openPinModal(e.target, null, { clientX: e.clientX, clientY: e.clientY });
      return;
    }

    if (state.tool === 'move') {
      const block = findMovableBlock(e.target);
      if (block) {
        e.preventDefault();
        e.stopPropagation();
        selectMoveBlock(block);
      }
    }
  }

  function handleDocumentDblClick(e) {
    if (!state.isOpen || isStudioEl(e.target)) return;
    if (state.tool !== 'edit' && !e.shiftKey) return;

    const target = e.target.closest('h1, h2, h3, h4, p, span, label, button, a, .card-subtitle, .stat-lbl, .stat-num');
    if (!target || isStudioEl(target)) return;
    if (target.children.length > 0 && target.tagName !== 'BUTTON') return;

    e.preventDefault();
    e.stopPropagation();

    const selector = computeSelector(target);
    const prevRecord = state.textEdits.get(selector);
    const originalBefore = prevRecord ? prevRecord.before : (target.textContent || '').trim();

    target.setAttribute('contenteditable', 'true');
    target.classList.add('souls-studio-edited-text');
    target.focus();

    const commitEdit = () => {
      target.removeAttribute('contenteditable');
      const after = (target.textContent || '').trim();
      if (after !== originalBefore) {
        const ctxNow = resolveStudioContext();
        state.textEdits.set(selector, {
          tab: ctxNow.tab,
          subtab: ctxNow.subtab,
          selector,
          before: originalBefore,
          after
        });
      } else {
        target.classList.remove('souls-studio-edited-text');
        state.textEdits.delete(selector);
      }
      saveDraftToStorage();
      renderDock();
      target.removeEventListener('blur', commitEdit);
      target.removeEventListener('keydown', onKey);
    };
    const onKey = (ev) => {
      if (ev.key === 'Enter' && !ev.shiftKey) {
        ev.preventDefault();
        target.blur();
      } else if (ev.key === 'Escape') {
        target.textContent = originalBefore;
        target.blur();
      }
    };
    target.addEventListener('blur', commitEdit);
    target.addEventListener('keydown', onKey);
  }

  function handleDragStart(e) {
    if (!state.isOpen || state.tool !== 'move') return;
    const block = findMovableBlock(e.target);
    if (!block) return;
    state.dragSrcBlock = block;
    if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move';
  }

  function handleDragOver(e) {
    if (!state.isOpen || state.tool !== 'move' || !state.dragSrcBlock) return;
    const block = findMovableBlock(e.target);
    if (block && block !== state.dragSrcBlock && block.parentElement === state.dragSrcBlock.parentElement) {
      e.preventDefault();
    }
  }

  function handleDrop(e) {
    if (!state.isOpen || state.tool !== 'move' || !state.dragSrcBlock) return;
    const target = findMovableBlock(e.target);
    const src = state.dragSrcBlock;
    state.dragSrcBlock = null;
    if (!target || target === src || target.parentElement !== src.parentElement) return;

    e.preventDefault();
    const parent = src.parentElement;
    const children = Array.from(parent.children);
    const fromIdx = children.indexOf(src);
    const toIdx = children.indexOf(target);
    if (fromIdx === -1 || toIdx === -1) return;

    if (fromIdx < toIdx) {
      parent.insertBefore(src, target.nextSibling);
    } else {
      parent.insertBefore(src, target);
    }

    const ctxNow = resolveStudioContext();
    state.reorders.push({
      tab: ctxNow.tab,
      subtab: ctxNow.subtab,
      selector: computeSelector(src),
      from_index: fromIdx,
      to_index: toIdx,
      label: (src.innerText || '').trim().replace(/\s+/g, ' ').slice(0, 60)
    });
    saveDraftToStorage();
    selectMoveBlock(src);
    renderPins();
    renderDock();
  }

  function handleGlobalEscape(e) {
    if (!state.isOpen || e.key !== 'Escape') return;
    if (document.getElementById('souls-studio-note-modal')) return;
    if (document.activeElement && document.activeElement.getAttribute('contenteditable') === 'true') return;
    closeStudio();
  }

  function buildSnapshotPayload() {
    const notesEl = document.getElementById('souls-studio-notes');
    const ctxNow = resolveStudioContext();
    return {
      schema_version: 2,
      active_tab: ctxNow.tab,
      active_subtab: ctxNow.subtab,
      active_modal: ctxNow.modal,
      ui_mode: ctxNow.ui_mode,
      viewport: {
        width: window.innerWidth,
        height: window.innerHeight
      },
      reorders: state.reorders,
      text_edits: Array.from(state.textEdits.values()),
      pins: state.pins.map((p) => ({
        id: p.id,
        tab: p.tab,
        subtab: p.subtab || null,
        modal: p.modal || null,
        ui_mode: p.ui_mode || 'simple',
        selector: p.selector,
        text_preview: p.text_preview,
        note: p.note,
        rect: p.rect || null,
        anchor: p.anchor || null
      })),
      notes: notesEl ? notesEl.value.trim() : '',
      created_at_utc: new Date().toISOString()
    };
  }

  function copySnapshotSync() {
    const text = JSON.stringify(buildSnapshotPayload(), null, 2);
    let copied = false;
    try {
      const ta = document.createElement('textarea');
      ta.value = text;
      ta.setAttribute('readonly', '');
      ta.style.position = 'fixed';
      ta.style.left = '-9999px';
      ta.style.top = '0';
      document.body.appendChild(ta);
      ta.select();
      copied = document.execCommand('copy');
      ta.remove();
    } catch (_) {}
    if (!copied && navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).catch(() => {});
      copied = true;
    }
    const copyBtn = document.getElementById('souls-studio-copy-btn');
    if (copyBtn) {
      copyBtn.textContent = copied ? '✓ Copiado!' : 'Copie manualmente';
      setTimeout(() => { copyBtn.textContent = 'Copiar JSON'; }, 2200);
    }
    const statusEl = document.getElementById('souls-studio-save-status');
    if (statusEl && copied) {
      statusEl.textContent = '✓ JSON copiado para a área de transferência.';
      statusEl.classList.add('is-visible');
    }
  }

  async function saveSnapshot() {
    const payload = buildSnapshotPayload();
    const saveBtn = document.getElementById('souls-studio-save-btn');
    const statusEl = document.getElementById('souls-studio-save-status');

    try {
      const res = await fetch('/api/v1/dev/studio/snapshot', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload)
      });
      if (!res.ok) throw new Error('HTTP ' + res.status);
      const data = await res.json();
      const stamp = new Date().toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit', second: '2-digit' });
      if (saveBtn) {
        saveBtn.textContent = '✓ Salvo!';
        setTimeout(() => { saveBtn.textContent = 'Salvar p/ Agente'; }, 2800);
      }
      if (statusEl) {
        statusEl.textContent = `✓ Salvo em latest.json às ${stamp} — pode avisar o agente no chat.`;
        statusEl.classList.add('is-visible');
      }
      const msg = typeof window.t === 'function' ? window.t('studio.saved') : 'Revisão salva!';
      if (typeof window.showToast === 'function') {
        window.showToast(msg + ` (${data.latest_path || 'latest.json'})`, 'success');
      }
    } catch (err) {
      const msg = typeof window.t === 'function' ? window.t('studio.error') : 'Erro ao salvar revisão.';
      if (statusEl) {
        statusEl.textContent = 'Erro ao salvar: ' + err.message;
        statusEl.style.color = '#d96b6b';
        statusEl.classList.add('is-visible');
      }
      if (typeof window.showToast === 'function') {
        window.showToast(msg + ' ' + err.message, 'error');
      }
    }
  }

  function clearAllEdits() {
    state.pins = [];
    state.pinSeq = 1;
    state.reorders = [];
    state.textEdits.clear();
    const notesEl = document.getElementById('souls-studio-notes');
    if (notesEl) notesEl.value = '';
    try { localStorage.removeItem(STUDIO_DRAFT_KEY); } catch (_) {}
    document.querySelectorAll('.souls-studio-edited-text').forEach((el) => el.classList.remove('souls-studio-edited-text'));
    clearMoveSelection();
    renderPins();
    renderDock();
  }

  let studioDomObserver = null;
  let studioRenderRafPending = false;
  function schedulePinsRefresh() {
    if (studioRenderRafPending || !state.isOpen) return;
    studioRenderRafPending = true;
    requestAnimationFrame(() => {
      studioRenderRafPending = false;
      renderPins();
    });
  }

  function openStudio() {
    if (state.isOpen) {
      state.minimized = false;
      const dock = document.getElementById('souls-studio-dock');
      if (dock) dock.classList.remove('is-minimized');
      renderPins();
      renderDock();
      return;
    }
    injectStyles();
    createDom();
    restoreDraftFromStorage();
    state.isOpen = true;
    document.addEventListener('click', handleDocumentClick, true);
    document.addEventListener('dblclick', handleDocumentDblClick, true);
    document.addEventListener('dragstart', handleDragStart, true);
    document.addEventListener('dragover', handleDragOver, true);
    document.addEventListener('drop', handleDrop, true);
    document.addEventListener('keydown', handleGlobalEscape, false);
    window.addEventListener('scroll', schedulePinsRefresh, true);
    window.addEventListener('resize', schedulePinsRefresh, true);
    window.addEventListener('hashchange', schedulePinsRefresh);
    if (typeof MutationObserver !== 'undefined' && !studioDomObserver) {
      studioDomObserver = new MutationObserver((mutations) => {
        for (let i = 0; i < mutations.length; i++) {
          const m = mutations[i];
          if (m.target && isStudioEl(m.target)) continue;
          schedulePinsRefresh();
          break;
        }
      });
      studioDomObserver.observe(document.body, {
        attributes: true,
        attributeFilter: ['class', 'style', 'hidden'],
        subtree: true
      });
    }
    renderPins();
    renderDock();
  }

  function closeStudio() {
    if (!state.isOpen) return;
    state.isOpen = false;
    clearMoveSelection();
    if (studioDomObserver) {
      studioDomObserver.disconnect();
      studioDomObserver = null;
    }
    document.removeEventListener('click', handleDocumentClick, true);
    document.removeEventListener('dblclick', handleDocumentDblClick, true);
    document.removeEventListener('dragstart', handleDragStart, true);
    document.removeEventListener('dragover', handleDragOver, true);
    document.removeEventListener('drop', handleDrop, true);
    document.removeEventListener('keydown', handleGlobalEscape, false);
    window.removeEventListener('scroll', schedulePinsRefresh, true);
    window.removeEventListener('resize', schedulePinsRefresh, true);
    window.removeEventListener('hashchange', schedulePinsRefresh);
    document.getElementById('souls-studio-dock')?.remove();
    document.getElementById('souls-studio-pin-layer')?.remove();
    document.getElementById('souls-studio-move-bar')?.remove();
    document.getElementById('souls-studio-note-modal')?.remove();
  }

  window.SoulsStudio = {
    __marker: STUDIO_MARKER,
    open: openStudio,
    close: closeStudio,
    toggle: () => (state.isOpen ? closeStudio() : openStudio())
  };

  openStudio();
})();
