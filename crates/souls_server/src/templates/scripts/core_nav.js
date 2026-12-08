    // =========================================================================
    // NAVEGAÇÃO PRINCIPAL, MODO SIMPLES/AVANÇADO & CONTEXTO HERMES (ETAPA 0)
    // =========================================================================

    function getSoulsUiMode() {
      try {
        const stored = localStorage.getItem('souls.ui_mode');
        if (stored === 'simple' || stored === 'advanced') return stored;
      } catch (_) {}
      return 'simple';
    }

    function setSoulsUiMode(mode) {
      const resolved = mode === 'advanced' ? 'advanced' : 'simple';
      try {
        localStorage.setItem('souls.ui_mode', resolved);
      } catch (_) {}
      document.documentElement.setAttribute('data-ui-mode', resolved);
      return resolved;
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
    detectHermesEmbedContext();

    // NAVEGAÇÃO ENTRE ABAS (7 PILARES DE PRODUTO + SUBNAVS CONTEXTUAIS)
    function switchTab(tabId) {
      if (tabId === 'tab-cloud') {
        switchTab('tab-local');
        switchLocalSubtab('cloud');
        return;
      }

      if (tabId !== 'tab-anthropophagy') {
        if (typeof closeAnthroOverlays === 'function') closeAnthroOverlays();
        if (typeof disconnectAnthroSse === 'function') disconnectAnthroSse();
      }

      document.querySelectorAll('.tab-pane').forEach(el => el.classList.remove('active'));
      document.querySelectorAll('.tab-btn, .nav-item, .pillar-subnav-btn').forEach(el => el.classList.remove('active'));

      const pane = document.getElementById(tabId);
      if (pane) pane.classList.add('active');

      // Mapeamento de pilar para botão do topo (6 pilares canônicos)
      let topBtnId = 'btn-' + tabId;
      if (tabId === 'tab-google-hub' || tabId === 'tab-agent-inbox' || tabId === 'tab-multimodal') topBtnId = 'btn-tab-overview';
      if (tabId === 'tab-gemini-notebooks') topBtnId = 'btn-tab-research';
      if (tabId === 'tab-subagents' || tabId === 'tab-evolutive-harness') topBtnId = 'btn-tab-personas';
      if (tabId === 'tab-connections') topBtnId = 'btn-tab-settings';

      const btn = document.querySelector(`.nav-item[data-tab="${tabId}"]`) || document.getElementById(topBtnId);
      if (btn) btn.classList.add('active');

      // Sub-navegação contextual dos pilares compostos
      const cockpitSubnav = document.getElementById('pillar-subnav-cockpit');
      const researchSubnav = document.getElementById('pillar-subnav-research');
      const agentsSubnav = document.getElementById('pillar-subnav-agents');
      const systemSubnav = document.getElementById('pillar-subnav-system');
      if (cockpitSubnav) {
        cockpitSubnav.classList.toggle('is-hidden', tabId !== 'tab-overview' && tabId !== 'tab-google-hub' && tabId !== 'tab-agent-inbox' && tabId !== 'tab-multimodal');
      }
      if (researchSubnav) {
        researchSubnav.classList.toggle('is-hidden', tabId !== 'tab-research' && tabId !== 'tab-gemini-notebooks');
      }
      if (agentsSubnav) {
        agentsSubnav.classList.toggle('is-hidden', tabId !== 'tab-personas' && tabId !== 'tab-subagents' && tabId !== 'tab-evolutive-harness');
      }
      if (systemSubnav) {
        systemSubnav.classList.toggle('is-hidden', tabId !== 'tab-connections' && tabId !== 'tab-settings');
      }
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
        if (currentLocalSubtab === 'hub') {
          fetchHardwareAndRecommendations();
          fetchInventoryDownloads();
          connectDownloadsSSE();
        } else if (currentLocalSubtab === 'cloud') {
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
    window.detectHermesEmbedContext = detectHermesEmbedContext;
    window.switchTab = switchTab;
