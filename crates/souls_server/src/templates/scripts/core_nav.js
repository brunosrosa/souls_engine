    // =========================================================================
    // NAVEGAÇÃO PRINCIPAL, MODO SIMPLES/AVANÇADO & CONTEXTO HERMES (ETAPA 1)
    // =========================================================================

    const SOULS_AREA_META = {
      'tab-overview':          { title: 'Início',               icon: 'icon-target',     colorClass: 'item-cyan',   sidebarBtnId: 'btn-tab-overview' },
      'tab-google-hub':        { title: 'Minha Vida',           icon: 'icon-compass',    colorClass: 'item-sage',   sidebarBtnId: 'btn-tab-google-hub' },
      'tab-agent-inbox':       { title: 'Aprovações',           icon: 'icon-inbox',      colorClass: 'item-amber',  sidebarBtnId: 'pill-agent-inbox' },
      'tab-multimodal':        { title: 'Voz & Visão',          icon: 'icon-mic',        colorClass: 'item-cyan',   sidebarBtnId: 'btn-tab-overview' },
      'tab-research':          { title: 'Pesquisa',             icon: 'icon-microscope', colorClass: 'item-violet', sidebarBtnId: 'btn-tab-research' },
      'tab-gemini-notebooks':  { title: 'Meus Cadernos',        icon: 'icon-book',       colorClass: 'item-violet', sidebarBtnId: 'btn-tab-research' },
      'tab-local':             { title: 'Meus Modelos',         icon: 'icon-cpu',        colorClass: 'item-amber',  sidebarBtnId: 'btn-tab-local' },
      'tab-settings':          { title: 'Configurações',        icon: 'icon-settings',   colorClass: 'item-pewter', sidebarBtnId: 'btn-tab-settings' },
      'tab-connections':       { title: 'Contas & Conexões',    icon: 'icon-plug',       colorClass: 'item-pewter', sidebarBtnId: 'btn-tab-settings' },
      'tab-anthropophagy':     { title: 'Referências',          icon: 'icon-scissors',   colorClass: 'item-rose',   sidebarBtnId: 'btn-tab-anthropophagy' },
      'tab-personas':          { title: 'Personalidades',       icon: 'icon-masks',      colorClass: 'item-violet', sidebarBtnId: 'btn-tab-personas' },
      'tab-skills':            { title: 'Habilidades & MCP',    icon: 'icon-puzzle',     colorClass: 'item-amber',  sidebarBtnId: 'btn-tab-skills' },
      'tab-evolutive-harness': { title: 'Auto-Aprendizado',     icon: 'icon-dna',        colorClass: 'item-sage',   sidebarBtnId: 'btn-tab-evolutive-harness' },
      'tab-subagents':         { title: 'Subagentes',           icon: 'icon-bot',        colorClass: 'item-cyan',   sidebarBtnId: 'btn-tab-subagents' }
    };

    const SOULS_LAB_ONLY_TABS = new Set([
      'tab-anthropophagy',
      'tab-personas',
      'tab-skills',
      'tab-evolutive-harness',
      'tab-subagents'
    ]);

    const SOULS_ADVANCED_SETTINGS_SUBTABS = new Set([
      'subtab-router',
      'subtab-reasoning',
      'subtab-sandbox',
      'subtab-tools',
      'subtab-raw'
    ]);

    function getCurrentActiveTabId() {
      const pane = document.querySelector('.tab-pane.active');
      return (pane && pane.id) || 'tab-overview';
    }

    function getSoulsUiMode() {
      try {
        const stored = localStorage.getItem('souls.ui_mode');
        if (stored === 'simple' || stored === 'advanced') return stored;
      } catch (_) {}
      return 'simple';
    }

    function getSoulsMotionLevel() {
      try {
        const stored = localStorage.getItem('souls.motion_level');
        if (stored === 'vivo' || stored === 'sobrio') return stored;
      } catch (_) {}
      return 'vivo';
    }

    function setSoulsMotionLevel(level) {
      const resolved = level === 'sobrio' ? 'sobrio' : 'vivo';
      try {
        localStorage.setItem('souls.motion_level', resolved);
      } catch (_) {}
      document.documentElement.setAttribute('data-motion-level', resolved);
      document.querySelectorAll('[data-motion-target]').forEach((btn) => {
        const on = btn.getAttribute('data-motion-target') === resolved;
        btn.classList.toggle('is-active', on);
        btn.setAttribute('aria-pressed', on ? 'true' : 'false');
      });
      try {
        window.dispatchEvent(new CustomEvent('souls:motion-change', { detail: { level: resolved } }));
      } catch (_) {}
      return resolved;
    }

    function syncUiModeControls(resolved) {
      const toggleBtn = document.getElementById('btn-ui-mode-toggle');
      const lbl = document.getElementById('ui-mode-toggle-label');
      const iconUse = document.getElementById('ui-mode-toggle-icon-use');
      const isAdv = resolved === 'advanced';
      if (toggleBtn) {
        toggleBtn.classList.toggle('is-advanced', isAdv);
        toggleBtn.setAttribute('aria-pressed', isAdv ? 'true' : 'false');
        toggleBtn.title = isAdv
          ? 'Modo Avançado ativo (Laboratório liberado) — clique para voltar ao modo Essencial'
          : 'Modo Essencial ativo — clique para revelar Laboratório e controles avançados';
      }
      if (lbl) lbl.textContent = isAdv ? 'Avançado' : 'Essencial';
      if (iconUse) iconUse.setAttribute('href', isAdv ? '#icon-cpu' : '#icon-sparkles');
    }

    function toggleSoulsUiMode() {
      const next = getSoulsUiMode() === 'advanced' ? 'simple' : 'advanced';
      return setSoulsUiMode(next);
    }
    window.toggleSoulsUiMode = toggleSoulsUiMode;

    function updateContextualSubnavVisibility(tabId, uiMode) {
      const resolvedTab = tabId || getCurrentActiveTabId();
      const mode = uiMode || getSoulsUiMode();

      const cockpitSubnav = document.getElementById('pillar-subnav-cockpit');
      const researchSubnav = document.getElementById('pillar-subnav-research');
      const agentsSubnav = document.getElementById('pillar-subnav-agents');
      const systemSubnav = document.getElementById('pillar-subnav-system');

      if (cockpitSubnav) {
        const isCockpitGroup = resolvedTab === 'tab-overview' || resolvedTab === 'tab-google-hub' || resolvedTab === 'tab-agent-inbox' || resolvedTab === 'tab-multimodal';
        const showInCurrentMode = mode === 'advanced' ? isCockpitGroup : (resolvedTab === 'tab-multimodal');
        cockpitSubnav.classList.toggle('is-hidden', !showInCurrentMode);
      }
      if (researchSubnav) {
        researchSubnav.classList.toggle('is-hidden', resolvedTab !== 'tab-research' && resolvedTab !== 'tab-gemini-notebooks');
      }
      if (agentsSubnav) {
        agentsSubnav.classList.toggle('is-hidden', resolvedTab !== 'tab-personas' && resolvedTab !== 'tab-subagents' && resolvedTab !== 'tab-evolutive-harness');
      }
      if (systemSubnav) {
        systemSubnav.classList.toggle('is-hidden', resolvedTab !== 'tab-connections' && resolvedTab !== 'tab-settings');
      }
    }

    function updateTopbarBreadcrumb(tabId) {
      const meta = SOULS_AREA_META[tabId] || SOULS_AREA_META['tab-overview'];
      const titleEl = document.getElementById('topbar-area-title');
      if (titleEl) titleEl.textContent = meta.title;

      const iconSvg = document.getElementById('topbar-area-icon');
      const iconUse = document.getElementById('topbar-area-icon-use');
      if (iconUse) {
        iconUse.setAttribute('href', '#' + meta.icon);
      }
      if (iconSvg) {
        iconSvg.classList.remove('item-cyan', 'item-sage', 'item-violet', 'item-amber', 'item-rose', 'item-pewter');
        iconSvg.classList.add(meta.colorClass || 'item-cyan');
      }
    }

    function setSoulsUiMode(mode) {
      const prev = document.documentElement.getAttribute('data-ui-mode') || getSoulsUiMode();
      const resolved = mode === 'advanced' ? 'advanced' : 'simple';
      try {
        localStorage.setItem('souls.ui_mode', resolved);
      } catch (_) {}
      document.documentElement.setAttribute('data-ui-mode', resolved);
      syncUiModeControls(resolved);

      const labGroup = document.getElementById('sidebar-lab-group');
      if (labGroup && resolved === 'advanced' && prev !== 'advanced') {
        labGroup.classList.remove('is-entering');
        void labGroup.offsetWidth;
        labGroup.classList.add('is-entering');
      }

      const activeTab = getCurrentActiveTabId();
      if (resolved === 'simple') {
        if (SOULS_LAB_ONLY_TABS.has(activeTab)) {
          switchTab('tab-overview');
          return resolved;
        }
        if (activeTab === 'tab-local' && window.currentLocalSubtab === 'fallback' && typeof window.switchLocalSubtab === 'function') {
          window.switchLocalSubtab('installed');
        }
        if (activeTab === 'tab-settings' && typeof window.switchSettingsSubtab === 'function') {
          const activeSettingsBtn = document.querySelector('.settings-subtab-btn.active');
          const subId = activeSettingsBtn ? activeSettingsBtn.id.replace('btn-', '') : '';
          if (SOULS_ADVANCED_SETTINGS_SUBTABS.has(subId)) {
            window.switchSettingsSubtab('subtab-brain');
          }
        }
      }

      updateContextualSubnavVisibility(activeTab, resolved);
      return resolved;
    }

    function getStoredSidebarCollapsed() {
      try {
        return localStorage.getItem('souls.sidebar_collapsed') === 'true';
      } catch (_) {}
      return false;
    }

    function applySidebarCollapsedState() {
      const isNarrow = window.innerWidth < 1180;
      const collapsed = isNarrow ? true : getStoredSidebarCollapsed();
      document.documentElement.setAttribute('data-sidebar-collapsed', collapsed ? 'true' : 'false');
      const toggleBtn = document.getElementById('btn-sidebar-toggle');
      if (toggleBtn) {
        toggleBtn.setAttribute('aria-expanded', collapsed ? 'false' : 'true');
      }
    }

    function toggleSoulsSidebar() {
      if (window.innerWidth < 1180) {
        const cur = document.documentElement.getAttribute('data-sidebar-collapsed') === 'true';
        document.documentElement.setAttribute('data-sidebar-collapsed', cur ? 'false' : 'true');
        return;
      }
      const next = !getStoredSidebarCollapsed();
      try {
        localStorage.setItem('souls.sidebar_collapsed', next ? 'true' : 'false');
      } catch (_) {}
      applySidebarCollapsedState();
    }

    function initSoulsSidebar() {
      applySidebarCollapsedState();
      let resizeTimer = null;
      window.addEventListener('resize', () => {
        if (resizeTimer) clearTimeout(resizeTimer);
        resizeTimer = setTimeout(applySidebarCollapsedState, 100);
      });
    }

    function closePcHealthPopover() {
      const pop = document.getElementById('pc-health-popover');
      const btn = document.getElementById('btn-pc-health-pill');
      if (pop) pop.classList.add('is-hidden');
      if (btn) btn.setAttribute('aria-expanded', 'false');
    }

    function togglePcHealthPopover(ev) {
      if (ev) ev.stopPropagation();
      const pop = document.getElementById('pc-health-popover');
      const btn = document.getElementById('btn-pc-health-pill');
      if (!pop || !btn) return;
      const willOpen = pop.classList.contains('is-hidden');
      pop.classList.toggle('is-hidden', !willOpen);
      btn.setAttribute('aria-expanded', willOpen ? 'true' : 'false');
    }

    function openSoulsExternal() {
      const url = window.location.origin + '/';
      if (window.parent && window.parent !== window) {
        try {
          window.parent.postMessage({ type: 'souls:openExternal', url }, '*');
          return;
        } catch (_) {}
      }
      window.open(url, '_blank', 'noopener,noreferrer');
    }

    function detectHermesEmbedContext() {
      try {
        const params = new URLSearchParams(window.location.search || '');
        const embed = params.get('embed');
        const wcoRightRaw = params.get('wcoRight');
        if (embed === 'hermes') {
          document.documentElement.setAttribute('data-embed', 'hermes');
          const parsed = Number(wcoRightRaw);
          const safePx = Number.isFinite(parsed) && parsed > 0 && parsed <= 320 ? Math.round(parsed) : 152;
          document.documentElement.style.setProperty('--hermes-wco-right', safePx + 'px');
          return { embedded: true, wcoRightPx: safePx };
        }
        document.documentElement.removeAttribute('data-embed');
        document.documentElement.style.removeProperty('--hermes-wco-right');
      } catch (_) {}
      return { embedded: false, wcoRightPx: 0 };
    }

    document.documentElement.setAttribute('data-ui-mode', getSoulsUiMode());
    document.documentElement.setAttribute('data-motion-level', getSoulsMotionLevel());
    detectHermesEmbedContext();

    // NAVEGAÇÃO ENTRE ABAS (SIDEBAR ADAPTATIVA + SUBNAVS CONTEXTUAIS)
    function switchTab(tabId) {
      if (tabId === 'tab-cloud') {
        switchTab('tab-local');
        if (typeof switchLocalSubtab === 'function') switchLocalSubtab('cloud');
        return;
      }

      if (SOULS_LAB_ONLY_TABS.has(tabId) && getSoulsUiMode() === 'simple') {
        setSoulsUiMode('advanced');
      }

      closePcHealthPopover();

      if (tabId !== 'tab-anthropophagy') {
        if (typeof closeAnthroOverlays === 'function') closeAnthroOverlays();
        if (typeof disconnectAnthroSse === 'function') disconnectAnthroSse();
      }
      if (tabId !== 'tab-research' && typeof disconnectResearchSse === 'function') {
        disconnectResearchSse();
      }
      if (tabId !== 'tab-google-hub' && typeof disconnectGooglePulseSse === 'function') {
        disconnectGooglePulseSse();
      }
      if (tabId !== 'tab-local' && typeof disconnectDownloadsSSE === 'function') {
        disconnectDownloadsSSE();
      }

      document.querySelectorAll('.tab-pane').forEach(el => el.classList.remove('active'));
      document.querySelectorAll('.tab-btn, .nav-item, .sidebar-item, .pillar-subnav-btn').forEach(el => el.classList.remove('active'));

      const pane = document.getElementById(tabId);
      if (pane) pane.classList.add('active');

      const uiMode = getSoulsUiMode();
      const meta = SOULS_AREA_META[tabId] || SOULS_AREA_META['tab-overview'];
      let sidebarTargetId = meta.sidebarBtnId;
      if (tabId === 'tab-connections' && uiMode === 'advanced') {
        sidebarTargetId = 'btn-tab-connections';
      }

      const btn = document.getElementById(sidebarTargetId) || document.querySelector(`.nav-item[data-tab="${tabId}"]`);
      if (btn) btn.classList.add('active');

      updateTopbarBreadcrumb(tabId);
      updateContextualSubnavVisibility(tabId, uiMode);

      if (tabId === 'tab-overview') document.getElementById('btn-pillar-overview')?.classList.add('active');
      if (tabId === 'tab-google-hub') document.getElementById('btn-pillar-google-hub')?.classList.add('active');
      if (tabId === 'tab-agent-inbox') document.getElementById('btn-pillar-agent-inbox')?.classList.add('active');
      if (tabId === 'tab-multimodal') document.getElementById('btn-pillar-multimodal')?.classList.add('active');
      if (tabId === 'tab-research') document.getElementById('btn-pillar-research')?.classList.add('active');
      if (tabId === 'tab-gemini-notebooks') document.getElementById('btn-pillar-notebooks')?.classList.add('active');
      if (tabId === 'tab-personas') document.getElementById('btn-pillar-personas')?.classList.add('active');
      if (tabId === 'tab-subagents') document.getElementById('btn-pillar-subagents')?.classList.add('active');
      if (tabId === 'tab-evolutive-harness') document.getElementById('btn-pillar-evolutive-harness')?.classList.add('active');
      if (tabId === 'tab-connections') document.getElementById('btn-pillar-connections')?.classList.add('active');
      if (tabId === 'tab-settings') document.getElementById('btn-pillar-settings')?.classList.add('active');

      if (window.location.hash !== '#' + tabId) {
        try { history.replaceState(null, '', '#' + tabId); } catch(e) {}
      }

      if (tabId === 'tab-local') {
        if (typeof currentLocalSubtab !== 'undefined' && currentLocalSubtab === 'hub') {
          fetchHardwareAndRecommendations();
          fetchInventoryDownloads();
          connectDownloadsSSE();
        } else if (typeof currentLocalSubtab !== 'undefined' && currentLocalSubtab === 'cloud') {
          fetchCloudChampions();
        } else {
          fetchLocalModels();
          fetchLocalArenaData();
        }
      } else if (tabId === 'tab-subagents') {
        fetchSubAgentSessions();
        fetchRouterMatrix();
      } else if (tabId === 'tab-overview') {
        fetchEcosystemPulse();
        fetchTelemetry();
        if (typeof loadHomeDailySurface === 'function') {
          loadHomeDailySurface();
        }
        if (typeof refreshAnthropophagyOverviewBadge === 'function') {
          refreshAnthropophagyOverviewBadge();
        }
      } else if (tabId === 'tab-google-hub') {
        if (typeof loadGoogleHubTab === 'function') {
          loadGoogleHubTab();
        }
      } else if (tabId === 'tab-agent-inbox') {
        if (typeof loadAgentInboxTab === 'function') {
          loadAgentInboxTab();
        }
      } else if (tabId === 'tab-multimodal') {
        if (typeof loadMultimodalHubTab === 'function') {
          loadMultimodalHubTab();
        }
      } else if (tabId === 'tab-evolutive-harness') {
        if (typeof loadEvolutiveHarnessTab === 'function') {
          loadEvolutiveHarnessTab();
        }
      } else if (tabId === 'tab-gemini-notebooks') {
        if (typeof loadGeminiNotebooksTab === 'function') {
          loadGeminiNotebooksTab();
        }
      } else if (tabId === 'tab-skills') {
        if (typeof initSkillsHubTab === 'function') {
          initSkillsHubTab();
        }
      } else if (tabId === 'tab-personas') {
        if (typeof initPersonasHubTab === 'function') {
          initPersonasHubTab();
        }
      } else if (tabId === 'tab-research') {
        if (typeof loadResearchHubMissions === 'function') {
          loadResearchHubMissions();
        }
        if (typeof loadResearchDoctorReport === 'function') {
          loadResearchDoctorReport();
        }
        if (typeof initResearchSseStream === 'function') {
          initResearchSseStream();
        }
      } else if (tabId === 'tab-anthropophagy') {
        if (typeof loadAnthropophagyTab === 'function') {
          loadAnthropophagyTab();
        }
      } else if (tabId === 'tab-connections') {
        if (typeof fetchConnectionsData === 'function') {
          fetchConnectionsData();
        }
        if (typeof loadGoogleConnectionsVault === 'function') {
          loadGoogleConnectionsVault();
        }
      } else if (tabId === 'tab-settings') {
        fetchConfigToml();
        initSlidersMagneticSnap();
        fetchProfiles();
      }
    }

    function initCardCursorSpotlight() {
      let rafPending = false;
      let lastTarget = null;
      let lastX = 0;
      let lastY = 0;
      document.addEventListener('mousemove', (e) => {
        if (document.documentElement.getAttribute('data-motion-level') === 'sobrio') return;
        const card = e.target && e.target.closest ? e.target.closest('.card, .home-studio-card, .home-instrument-panel') : null;
        if (!card) return;
        lastTarget = card;
        lastX = e.clientX;
        lastY = e.clientY;
        if (rafPending) return;
        rafPending = true;
        requestAnimationFrame(() => {
          rafPending = false;
          if (!lastTarget) return;
          const r = lastTarget.getBoundingClientRect();
          lastTarget.style.setProperty('--mx', (lastX - r.left) + 'px');
          lastTarget.style.setProperty('--my', (lastY - r.top) + 'px');
        });
      }, { passive: true });
    }

    function initNavigationShell() {
      syncUiModeControls(getSoulsUiMode());
      setSoulsMotionLevel(getSoulsMotionLevel());
      initSoulsSidebar();
      initCardCursorSpotlight();
      const activeId = getCurrentActiveTabId();
      updateTopbarBreadcrumb(activeId);
      updateContextualSubnavVisibility(activeId, getSoulsUiMode());
      requestAnimationFrame(() => syncUiModeControls(getSoulsUiMode()));
      window.addEventListener('resize', () => syncUiModeControls(getSoulsUiMode()), { passive: true });

      document.addEventListener('click', (e) => {
        const pop = document.getElementById('pc-health-popover');
        const btn = document.getElementById('btn-pc-health-pill');
        if (!pop || pop.classList.contains('is-hidden')) return;
        if (pop.contains(e.target) || (btn && btn.contains(e.target))) return;
        closePcHealthPopover();
      });

      document.addEventListener('keydown', (e) => {
        if (e.key === 'Escape') {
          closePcHealthPopover();
        }
      });
    }

    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', initNavigationShell, { once: true });
    } else {
      initNavigationShell();
    }

    function initDevStudioLoader() {
      let loading = false;
      const activateStudio = async () => {
        if (window.SoulsStudio && typeof window.SoulsStudio.toggle === 'function') {
          window.SoulsStudio.toggle();
          return;
        }
        if (loading) return;
        loading = true;
        try {
          const res = await fetch('/api/v1/dev/studio/status');
          if (!res.ok) return;
          const data = await res.json();
          if (!data || data.enabled !== true) return;
          if (!document.getElementById('souls-dev-studio-script')) {
            const s = document.createElement('script');
            s.id = 'souls-dev-studio-script';
            s.src = '/dev/studio.js';
            document.body.appendChild(s);
          }
        } catch (_) {
        } finally {
          loading = false;
        }
      };

      try {
        const params = new URLSearchParams(window.location.search || '');
        if (params.get('studio') === '1') {
          if (document.readyState === 'loading') {
            document.addEventListener('DOMContentLoaded', activateStudio, { once: true });
          } else {
            activateStudio();
          }
        }
      } catch (_) {}

      document.addEventListener('keydown', (e) => {
        if (e.ctrlKey && e.shiftKey && !e.altKey && (e.key === 'e' || e.key === 'E')) {
          e.preventDefault();
          activateStudio();
        }
      });
    }
    initDevStudioLoader();

    window.getSoulsUiMode = getSoulsUiMode;
    window.setSoulsUiMode = setSoulsUiMode;
    window.getSoulsMotionLevel = getSoulsMotionLevel;
    window.setSoulsMotionLevel = setSoulsMotionLevel;
    window.toggleSoulsSidebar = toggleSoulsSidebar;
    window.togglePcHealthPopover = togglePcHealthPopover;
    window.closePcHealthPopover = closePcHealthPopover;
    window.openSoulsExternal = openSoulsExternal;
    window.detectHermesEmbedContext = detectHermesEmbedContext;
    window.switchTab = switchTab;
