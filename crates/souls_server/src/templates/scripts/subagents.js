    // ==========================================
    // 7. SESSÕES DE SUBAGENTES & CICLO DE HANDOFF (L3)
    // ==========================================
    let cachedSubagentSessions = [];
    let currentSubagentFilter = 'all';
    let currentRecallPreference = 'adaptive';
    let currentFinopsPeriod = 'month';
    let cachedFinopsPeriods = null;

    function setFinopsPeriod(period) {
      currentFinopsPeriod = period;
      ['day', 'month', 'year'].forEach(p => {
        const btn = document.getElementById('btn-finops-' + p);
        if (btn) btn.classList.toggle('active', p === period);
      });
      renderFinopsPeriodMetrics();
    }

    function renderFinopsPeriodMetrics() {
      if (!cachedFinopsPeriods) return;
      const pData = cachedFinopsPeriods[currentFinopsPeriod] || cachedFinopsPeriods.month;
      if (!pData) return;

      const shortLbls = {
        day: 'Tokens (24h)',
        month: 'Tokens (Mês)',
        year: 'Tokens (Ano)'
      };
      const tLbl = document.getElementById('tokens-period-lbl');
      if (tLbl) tLbl.innerText = shortLbls[currentFinopsPeriod] || 'Tokens Processados';

      const subEl = document.getElementById('finops-period-subtitle');
      if (subEl && pData.label) {
        const mainEl = subEl.querySelector('.stat-stack-main');
        const subLineEl = subEl.querySelector('.stat-stack-sub');
        if (mainEl && subLineEl) {
          mainEl.innerText = 'Estimativa local no SQLite';
          subLineEl.innerText = pData.label;
        } else {
          subEl.innerText = `Estimativa local no SQLite — ${pData.label}`;
        }
      }

      const tEl = document.getElementById('tokens-today');
      if (tEl && pData.tokens !== undefined) tEl.innerText = Number(pData.tokens).toLocaleString();

      const uEl = document.getElementById('usd-saved');
      if (uEl && pData.usd_saved !== undefined) uEl.innerText = '$' + Number(pData.usd_saved).toFixed(2);

      const eEl = document.getElementById('e3-score');
      if (eEl && pData.e3_score !== undefined) eEl.innerText = Number(pData.e3_score).toFixed(1);

      const fBadge = document.getElementById('finops-arena-runs-badge');
      if (fBadge) {
        if (currentFinopsPeriod === 'year' && pData.total_ops > pData.arena_runs) {
          fBadge.innerText = `${pData.arena_runs} Ensaios • ${Number(pData.total_ops).toLocaleString()} Ops`;
        } else {
          fBadge.innerText = `${pData.arena_runs || 0} Ensaios Locais`;
        }
      }

      if (pData.local_share_pct !== undefined) {
        const lPct = Math.round(Number(pData.local_share_pct));
        const cPct = Math.max(0, 100 - lPct);
        const lText = document.getElementById('local-share-text');
        const lBar = document.getElementById('local-share-bar');
        if (lText) lText.innerText = `${lPct}% Local ($0) / ${cPct}% Nuvem`;
        if (lBar) lBar.style.width = `${lPct}%`;
      }

      if (pData.context_savings_pct !== undefined) {
        const sPct = Number(pData.context_savings_pct).toFixed(1);
        const sText = document.getElementById('ast-savings-text');
        const sBar = document.getElementById('ast-savings-bar');
        if (sText) sText.innerText = `${sPct}% Tokens Poupados`;
        if (sBar) sBar.style.width = `${Math.min(100, Number(pData.context_savings_pct))}%`;
      }
    }

    let currentAgentsDocSource = 'hermes';

    async function openAgentsMdModal(source = 'hermes') {
      const modal = document.getElementById('modal-agents-md');
      if (!modal) return;
      modal.classList.add('active');
      await loadAgentsMdDoc(source);
    }

    async function loadAgentsMdDoc(source = 'hermes') {
      currentAgentsDocSource = source;
      const titleEl = document.getElementById('agents-md-modal-title');
      const pathEl = document.getElementById('agents-md-modal-path');
      const contentEl = document.getElementById('agents-md-modal-content');
      const btnHermes = document.getElementById('btn-doc-hermes');
      const btnSouls = document.getElementById('btn-doc-souls');

      if (btnHermes) btnHermes.classList.toggle('active', source === 'hermes');
      if (btnSouls) btnSouls.classList.toggle('active', source === 'souls');

      if (contentEl) contentEl.textContent = `Carregando AGENTS.md (${source === 'hermes' ? 'Hermes Agent' : 'Souls Engine'})...`;

      try {
        const res = await fetch(`/api/v1/system/agents-md?source=${encodeURIComponent(source)}`);
        if (res.ok) {
          const data = await res.json();
          if (titleEl && data.title) titleEl.textContent = data.title;
          if (pathEl && data.path) pathEl.textContent = data.path;
          if (contentEl) contentEl.textContent = data.content || 'Arquivo vazio.';
        } else {
          if (contentEl) contentEl.textContent = `Falha ao carregar AGENTS.md (${source}).`;
        }
      } catch (e) {
        if (contentEl) contentEl.textContent = 'Erro de rede ao ler AGENTS.md: ' + e.message;
      }
    }

    function closeAgentsMdModal() {
      const modal = document.getElementById('modal-agents-md');
      if (modal) modal.classList.remove('active');
    }

    function applyRecallModeUiOnly(mode) {
      currentRecallPreference = mode || 'adaptive';
      ['adaptive', 'lean', 'expanded'].forEach(m => {
        const btn = document.getElementById('btn-recall-' + m);
        if (btn) btn.classList.toggle('active', m === currentRecallPreference);
      });
      const heroTxt = document.getElementById('hero-recall-mode-text');
      const labels = {
        adaptive: 'Adaptativo',
        lean: 'Enxuto (800c)',
        expanded: 'Expandido + Grafo (2400c)'
      };
      if (heroTxt) heroTxt.innerText = labels[currentRecallPreference] || labels.adaptive;
      const cfgSel = document.getElementById('cfg-memory-recall-mode');
      if (cfgSel && cfgSel.value !== currentRecallPreference) {
        cfgSel.value = currentRecallPreference;
      }
      return labels;
    }

    async function setRecallModePreference(mode) {
      const labels = applyRecallModeUiOnly(mode);
      const saved = await saveSettings({ silent: true });
      if (saved) {
        showToast(`Modo de Recall L3 ajustado e salvo no souls_config.toml: ${labels[mode] || mode}`, 'success');
      } else {
        showToast(`Modo de Recall L3 ajustado para: ${labels[mode] || mode}`, 'info');
      }
    }

    async function pinOrRefreshSnapshot(forceRefresh = true) {
      try {
        const res = await fetch('/api/v1/memory/snapshot/pin', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            session_id: 'hermes_master_default',
            force_refresh: forceRefresh
          })
        });
        if (res.ok) {
          const data = await res.json();
          if (data.snapshot) {
            showToast(`FrozenMemorySnapshot ${data.snapshot.snapshot_id} sincronizado (${data.stable_count} STABLE / ${data.evolving_count} EVOLVING)!`, 'success');
            fetchTelemetry();
          }
        }
      } catch (err) {
        showToast('Erro ao atualizar FrozenMemorySnapshot: ' + err.message, 'error');
      }
    }

    function setSubagentFilter(filter) {
      currentSubagentFilter = filter;
      ['all', 'active', 'completed'].forEach(f => {
        const btn = document.getElementById('btn-subfilter-' + f);
        if (btn) btn.classList.toggle('active', f === filter);
      });
      renderSubAgentSessions(cachedSubagentSessions);
    }

    async function cleanupOrphanSubagents() {
      try {
        const res = await fetch('/api/v1/sessions/subagents/cleanup', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({})
        });
        if (res.ok) {
          const data = await res.json();
          const purged = data.purged_sessions || 0;
          showToast(`Higiene L3 concluída: ${purged} sessão(ões) órfã(s) de teste removida(s).`, 'success');
          await fetchSubAgentSessions();
          fetchTelemetry();
        }
      } catch (err) {
        showToast('Erro ao limpar sessões órfãs: ' + err.message, 'error');
      }
    }

    async function fetchSubAgentSessions(force = false) {
      if (!force && document.hidden) return;
      try {
        const res = await fetch('/api/v1/sessions/subagents');
        if (!res.ok) return;
        const data = await res.json();
        cachedSubagentSessions = data.subagents || data.sessions || [];
        const statArtifacts = document.getElementById('stat-subagent-prefix-cache');
        if (statArtifacts && data.diaries_count !== undefined) {
          statArtifacts.innerHTML = `<span class="kpi-sub-line">${Number(data.diaries_count || 0)} Diários</span><span class="kpi-sub-line">${Number(data.handoffs_count || 0)} Handoffs</span>`;
        }
        renderSubAgentSessions(cachedSubagentSessions);
      } catch (err) {
        console.error("Erro ao carregar sessões de subagentes:", err);
      }
    }

    function renderSubAgentSessions(sessions) {
      const tbody = document.getElementById('subagent-sessions-tbody');
      const badgeCount = document.getElementById('subagent-sessions-count-badge');
      const statTotal = document.getElementById('stat-subagent-total');
      const statActive = document.getElementById('stat-subagent-active');
      const statCompleted = document.getElementById('stat-subagent-completed');

      if (!tbody) return;

      if (badgeCount) badgeCount.textContent = `${sessions.length} Sessões`;
      if (statTotal) statTotal.textContent = sessions.length;

      let activeCount = 0;
      let completedCount = 0;
      for (const s of sessions) {
        const st = (s.status || 'SPAWNED').toUpperCase();
        if (st === 'COMPLETED') completedCount++;
        else if (st === 'RUNNING' || st === 'SPAWNED') activeCount++;
      }
      if (statActive) statActive.textContent = activeCount;
      if (statCompleted) statCompleted.textContent = completedCount;

      const qBadge = document.getElementById('badge-subagents-queue-count');
      if (qBadge) qBadge.textContent = activeCount;
      const hBadge = document.getElementById('badge-subagents-handoffs-count');
      if (hBadge) hBadge.textContent = completedCount;

      renderSubagentHandoffsFeed();

      const filtered = sessions.filter(s => {
        const st = (s.status || 'SPAWNED').toUpperCase();
        if (currentSubagentFilter === 'completed') return st === 'COMPLETED';
        if (currentSubagentFilter === 'active') return st === 'RUNNING' || st === 'SPAWNED';
        return true;
      });

      if (filtered.length === 0) {
        tbody.innerHTML = `<tr><td class="u-text-center u-text-muted u-s-ede515" colspan="6">Nenhuma sessão encontrada para o filtro selecionado.</td></tr>`;
        return;
      }

      let rowsHtml = '';
      for (const s of filtered) {
        const statusUpper = (s.status || 'SPAWNED').toUpperCase();
        let statusBadge = '<span class="badge u-text-amber u-s-4fddd3">SPAWNED</span>';
        if (statusUpper === 'RUNNING') {
          statusBadge = `<span class="badge u-text-cyan u-s-c6498b">RUNNING ${uiIcon('zap', 'icon-xs')}</span>`;
        } else if (statusUpper === 'COMPLETED') {
          statusBadge = `<span class="badge u-text-green u-s-cd9daa">COMPLETED ${uiIcon('check-circle', 'icon-xs')}</span>`;
        } else if (statusUpper === 'FAILED') {
          statusBadge = `<span class="badge u-text-red u-s-384e35">FAILED ${uiIcon('x-circle', 'icon-xs')}</span>`;
        }

        const rawCreated = s.created_at;
        const ts = typeof rawCreated === 'number' && rawCreated < 10000000000 ? rawCreated * 1000 : rawCreated;
        const dateStr = ts ? new Date(ts).toLocaleString('pt-BR', { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit', second: '2-digit' }) : '--:--';
        const parentId = s.parent_session_id || 'Mestre (Chat)';
        const agentKey = s.agent_id || s.id;
        const friendlyTitle = deriveFriendlySubagentTitle(s);
        const durationStr = formatDuration(s.created_at, s.completed_at);
        const tierBadge = getTierBadgeClass(s.assigned_tier);

        rowsHtml += `
          <tr>
            <td class="mono u-text-cyan u-fw-600 u-nowrap u-s-d3bc8d">
              <div class="u-d-flex u-items-center u-gap-6p">
                <span>${agentKey}</span>
                <button class="btn u-s-705703" data-subagent-action="copy-id" data-agent-id="${escapeHtml(agentKey)}" title="Copiar Session ID">${uiIcon('list', 'icon-xs')}</button>
              </div>
            </td>
            <td>
              <div class="u-fw-600 u-text-white u-d-flex u-items-center u-gap-2 u-s-5b9d54">
                <span>${friendlyTitle}</span>
                <span class="badge ${tierBadge} u-s-3b4cd3">${s.assigned_tier || 'Tier1'}</span>
              </div>
              <div class="u-text-muted u-mt-3p u-s-a3b8c7">
                ${escapeHtml(s.task_description || 'Sessão Bare-Metal L3')}
              </div>
            </td>
            <td>
              ${formatOrchestratorBadge(parentId)}
            </td>
            <td class="text-center">${statusBadge}</td>
            <td>
              <div class="u-fw-600 u-text-slate u-s-c79ecd">${dateStr}</div>
              <div class="u-text-muted u-mt-2p u-s-6262d0">
                ${uiIcon('clock', 'icon-xs')} Duração: <strong class="u-text-cyan">${durationStr}</strong>
              </div>
            </td>
            <td class="text-center">
              <button class="btn btn-purple u-s-245e2b" data-subagent-action="inspect-history" data-agent-id="${escapeHtml(agentKey)}">
                <span>${uiIcon('book', 'icon-xs')}</span> Diário &amp; Handoff
              </button>
            </td>
          </tr>
        `;
      }

      tbody.innerHTML = rowsHtml;
    }

    let currentSubagentsSubtab = 'queue';
    function switchSubagentsSubtab(subtab) {
      currentSubagentsSubtab = subtab;
      document.querySelectorAll('#tab-subagents .subtab-btn').forEach(btn => btn.classList.remove('active'));
      const activeBtn = document.getElementById('btn-subtab-subagents-' + subtab);
      if (activeBtn) activeBtn.classList.add('active');

      const panelQueue = document.getElementById('panel-subagents-queue');
      const panelHandoffs = document.getElementById('panel-subagents-handoffs');
      const panelRouter = document.getElementById('panel-subagents-router');

      if (subtab === 'queue') {
        if (panelQueue) panelQueue.style.display = 'block';
        if (panelHandoffs) panelHandoffs.style.display = 'none';
        if (panelRouter) panelRouter.style.display = 'none';
        fetchSubAgentSessions();
      } else if (subtab === 'handoffs') {
        if (panelQueue) panelQueue.style.display = 'none';
        if (panelHandoffs) panelHandoffs.style.display = 'block';
        if (panelRouter) panelRouter.style.display = 'none';
        renderSubagentHandoffsFeed();
      } else if (subtab === 'router') {
        if (panelQueue) panelQueue.style.display = 'none';
        if (panelHandoffs) panelHandoffs.style.display = 'none';
        if (panelRouter) panelRouter.style.display = 'block';
        fetchRouterMatrix();
      }
    }

    function viewSubagentResult(agentId) {
      if (!agentId) return;
      inspectSubAgentHistory(agentId);
    }
    function viewSubagentDiary(agentId) {
      if (!agentId) return;
      inspectSubAgentHistory(agentId);
    }
    window.viewSubagentResult = viewSubagentResult;
    window.viewSubagentDiary = viewSubagentDiary;

    function renderSubagentHandoffsFeed() {
      const container = document.getElementById('subagents-handoffs-feed');
      if (!container) return;
      const completed = (cachedSubagentSessions || []).filter(s => (s.status || '').toUpperCase() === 'COMPLETED');
      if (completed.length === 0) {
        container.innerHTML = `<div class="u-text-center u-text-muted u-s-e896d8">Nenhum handoff concluído no histórico recente.</div>`;
        return;
      }
      container.innerHTML = completed.map(s => {
        const agentKey = s.agent_id || s.id || '';
        const rawCreated = s.created_at;
        const ts = typeof rawCreated === 'number' && rawCreated < 10000000000 ? rawCreated * 1000 : rawCreated;
        const dateStr = ts ? new Date(ts).toLocaleString('pt-BR') : '--';
        const title = deriveFriendlySubagentTitle(s);
        return `
          <div class="u-d-flex u-justify-between u-items-center u-gap-3 u-flex-wrap u-s-d74c96">
            <div>
              <div class="u-d-flex u-items-center u-gap-2 u-mb-1">
                <span class="badge u-text-green u-s-cd9daa">${uiIcon('check-circle', 'icon-xs')} Concluído</span>
                <strong class="u-text-white u-s-604fde">${title}</strong>
                <span class="u-text-muted u-mono u-s-dbc8d1">${agentKey}</span>
              </div>
              <div class="u-text-muted u-s-a2b44b">
                Origem: <code class="mono">${s.parent_session_id || 'Hermes Chat'}</code> • Entregue em: <strong>${dateStr}</strong>
              </div>
            </div>
            <div class="u-d-flex u-gap-2">
              <button class="btn btn-cyan u-s-71e49c" data-subagent-action="view-result" data-agent-id="${escapeHtml(agentKey)}">
                <span>${uiIcon('archive', 'icon-xs')}</span> Ver Resultado
              </button>
              <button class="btn u-s-71e49c" data-subagent-action="view-diary" data-agent-id="${escapeHtml(agentKey)}">
                <span>${uiIcon('book', 'icon-xs')}</span> Diário L3
              </button>
            </div>
          </div>
        `;
      }).join('');
    }

    function deriveFriendlySubagentTitle(s) {
      const desc = (s.task_description || '').toLowerCase();
      if (desc.includes('curadoria')) return 'Curadoria Semântica AST';
      if (desc.includes('cirurgia') || desc.includes('refatorar')) return 'Cirurgia Sintática AST';
      if (desc.includes('termi') || desc.includes('vram')) return 'Diagnóstico NVML & FinOps';
      if (desc.includes('memoria') || desc.includes('ladybug')) return 'Consulta Hipocampo L2';
      if (desc.includes('triagem') || desc.includes('entropia')) return 'Gating de Entropia';
      if (s.task_description && s.task_description.length > 0) {
        return s.task_description.length > 36 ? s.task_description.substring(0, 34) + '...' : s.task_description;
      }
      return s.agent_id || 'Subagente Especializado';
    }

    function formatOrchestratorBadge(parentId) {
      if (!parentId || parentId === 'Mestre (Chat)') {
        return `
          <div class="u-d-flex u-items-center u-gap-6p">
            <span class="badge u-text-purple u-s-8fb674">${uiIcon('target', 'icon-xs')} Master Brain</span>
          </div>
          <div class="mono u-text-muted u-mt-2p u-s-923ef2">Direto / Local</div>
        `;
      }
      const lower = parentId.toLowerCase();
      if (lower.includes('hermes')) {
        return `
          <div class="u-d-flex u-items-center u-gap-6p">
            <span class="badge u-text-green u-s-1e3100">${uiIcon('bot', 'icon-xs')} Hermes Agent</span>
          </div>
          <div class="mono u-text-muted u-mt-2p u-s-923ef2" title="${parentId}">${parentId}</div>
        `;
      }
      if (lower.includes('antigravity') || lower.includes('cli') || lower.includes('sub_') || lower.includes('agent')) {
        return `
          <div class="u-d-flex u-items-center u-gap-6p">
            <span class="badge u-text-cyan u-s-7d3461">${uiIcon('zap', 'icon-xs')} Antigravity / IDE</span>
          </div>
          <div class="mono u-text-muted u-mt-2p u-s-923ef2" title="${parentId}">${parentId}</div>
        `;
      }
      return `
        <div class="u-d-flex u-items-center u-gap-6p">
          <span class="badge u-text-purple u-s-8fb674">${uiIcon('target', 'icon-xs')} Master Session</span>
        </div>
        <div class="mono u-text-muted u-mt-2p u-s-923ef2" title="${parentId}">${parentId}</div>
      `;
    }

    function formatDuration(created, completed) {
      if (!completed || !created) return 'Em execução...';
      const sec = Math.max(0, completed - created);
      if (sec === 0) return '< 1s';
      if (sec < 60) return `${sec}s`;
      const mins = Math.floor(sec / 60);
      const remSec = sec % 60;
      return `${mins}m ${remSec}s`;
    }

    function getTierBadgeClass(tier) {
      const t = (tier || 'Tier1').toLowerCase();
      if (t.includes('0.5') || t.includes('tier0')) return 'badge-value';
      if (t.includes('2')) return 'badge-champion';
      return 'badge-value';
    }

    async function inspectSubAgentHistory(sessionId) {
      const modal = document.getElementById('modal-subagent-history');
      const titleElem = document.getElementById('subagent-modal-title');
      const subtitleElem = document.getElementById('subagent-modal-subtitle');
      const profileElem = document.getElementById('subagent-modal-profile');
      const statusBadgeElem = document.getElementById('subagent-modal-status-badge');
      const parentElem = document.getElementById('subagent-modal-parent');
      const handoffsElem = document.getElementById('subagent-modal-handoffs');
      const diariesCountElem = document.getElementById('subagent-modal-diaries-count');
      const diariesContainer = document.getElementById('subagent-modal-diaries-container');

      if (!modal) return;

      subtitleElem.textContent = `ID: ${sessionId}`;
      handoffsElem.textContent = 'Carregando envelopes de handoff...';
      diariesContainer.innerHTML = '<div class="u-text-muted u-s-22b62c">Carregando diários...</div>';
      modal.classList.add('active');

      try {
        const res = await fetch(`/api/v1/sessions/subagents/${sessionId}`);
        if (!res.ok) {
          handoffsElem.textContent = 'Falha ao consultar a sessão no banco.';
          return;
        }
        const data = await res.json();
        const s = data.subagent || data.session;
        if (!s) {
          handoffsElem.textContent = 'Dados da sessão não localizados.';
          return;
        }
        const diaries = data.diaries || [];
        const receivedHdf = data.received_handoff;
        const returnHdf = data.return_handoff;

        profileElem.innerHTML = `<strong>${escapeHtml(s.agent_id)}</strong> <span class="u-text-cyan u-s-6e68e7">(${escapeHtml(s.assigned_tier || 'Tier1')})</span><div class="u-text-muted u-mt-2p u-s-d3bc8d">${escapeHtml(s.task_description || '')}</div>`;
        parentElem.textContent = s.parent_session_id || 'Mestre (Chat)';
        titleElem.textContent = `Diário & Handoff: ${s.agent_id}`;

        const statusUpper = (s.status || '').toUpperCase();
        let badgeColor = 'var(--amber)';
        if (statusUpper === 'COMPLETED') badgeColor = 'var(--green)';
        if (statusUpper === 'RUNNING') badgeColor = 'var(--cyan)';
        if (statusUpper === 'FAILED') badgeColor = 'var(--red)';
        statusBadgeElem.innerHTML = `<span class="badge" style="border: 1px solid ${badgeColor}; color: ${badgeColor};">${escapeHtml(statusUpper)}</span>`;

        // Render Handoffs (Recebido do Mestre + Retorno ao Mestre)
        let handoffHtml = '';
        if (returnHdf) {
          const rawTime = returnHdf.created_at;
          const ts = typeof rawTime === 'number' && rawTime < 10000000000 ? rawTime * 1000 : rawTime;
          const timeStr = ts ? new Date(ts).toLocaleTimeString() : '';
          handoffHtml += `
            <div class="u-mb-10p u-s-475e42">
              <div class="u-d-flex u-justify-between u-text-green u-fw-700 u-mb-6p u-s-dbc8d1">
                <span>${uiIcon('check-circle', 'icon-xs')} Envelope de Retorno #${escapeHtml(returnHdf.id)} &bull; Para Mestre: <strong class="u-text-cyan">${escapeHtml(returnHdf.target_agent_id)}</strong></span>
                <span>${escapeHtml(timeStr)}</span>
              </div>
              <div class="u-mono u-pre-wrap u-s-d1e428">${escapeHtml(returnHdf.context_summary || returnHdf.summary_markdown || '')}</div>
            </div>
          `;
        }

        if (receivedHdf) {
          const rawTime = receivedHdf.created_at;
          const ts = typeof rawTime === 'number' && rawTime < 10000000000 ? rawTime * 1000 : rawTime;
          const timeStr = ts ? new Date(ts).toLocaleTimeString() : '';
          handoffHtml += `
            <div class="u-mb-2 u-s-0f11da">
              <div class="u-d-flex u-justify-between u-text-muted u-mb-1 u-s-cb8a8e">
                <span>${uiIcon('inbox', 'icon-xs')} Envelope Inicial Recebido #${escapeHtml(receivedHdf.id)} (De: <strong class="u-text-cyan">${escapeHtml(receivedHdf.source_session_id)}</strong>)</span>
                <span>${escapeHtml(timeStr)}</span>
              </div>
              <div class="u-text-slate u-mono u-pre-wrap u-s-c79ecd">${escapeHtml(receivedHdf.context_summary || '')}</div>
            </div>
          `;
        }

        if (!returnHdf && !receivedHdf) {
          handoffHtml = `<span class="u-text-muted">Nenhum envelope de handoff emitido ainda. A sessão pode estar em andamento ou não ter emitido a ação <code>complete</code>.</span>`;
        }
        handoffsElem.innerHTML = handoffHtml;

        // Render Diários
        diariesCountElem.textContent = diaries.length;
        if (diaries.length === 0) {
          diariesContainer.innerHTML = '<div class="u-text-muted u-s-7cdff0">Nenhum pensamento intermediário registrado nesta sessão.</div>';
        } else {
          diariesContainer.innerHTML = diaries.map((d, idx) => {
            const rawTime = d.created_at;
            const ts = typeof rawTime === 'number' && rawTime < 10000000000 ? rawTime * 1000 : rawTime;
            const timeStr = ts ? new Date(ts).toLocaleTimeString() : '';
            const thoughtText = d.content || d.thought_log || '';
            return `
              <div class="u-s-4a79f0">
                <div class="u-d-flex u-justify-between u-items-center u-mb-6p">
                  <span class="u-fw-700 u-text-amber u-mono u-s-dbc8d1">
                    Passo ${idx + 1} / Entrada #${d.id}
                  </span>
                  <span class="u-text-muted u-s-cb8a8e">${timeStr}</span>
                </div>
                <div class="u-text-slate-light u-pre-wrap u-mono u-s-0b65cf">${escapeHtml(thoughtText)}</div>
              </div>
            `;
          }).join('');
        }

      } catch (e) {
        handoffsElem.textContent = `Erro ao inspecionar histórico: ${e.message}`;
      }
    }

    function closeSubAgentHistoryModal() {
      const modal = document.getElementById('modal-subagent-history');
      if (modal) modal.classList.remove('active');
    }

    function openSimulateDispatchModal() {
      const modal = document.getElementById('modal-simulate-dispatch');
      if (modal) modal.classList.add('active');
      const input = document.getElementById('sim-task-input');
      if (input) input.focus();
    }

    function closeSimulateDispatchModal() {
      const modal = document.getElementById('modal-simulate-dispatch');
      if (modal) modal.classList.remove('active');
    }

    function setSimTask(taskText) {
      const input = document.getElementById('sim-task-input');
      if (input) {
        input.value = taskText;
        runSimulateDispatch();
      }
    }

    // --------------------------------------------------------------------------
    // REFINAMENTOS SUBAGENTS: CONFIGURAÇÃO DE DOMÍNIOS, FILTROS, MCP TOOLS
    // --------------------------------------------------------------------------

    let currentConfiguringDomainId = null;

    function openConfigureDomainModal(domainId, focusField) {
      currentConfiguringDomainId = domainId;
      const modal = document.getElementById('modal-configure-domain');
      if (!modal) return;

      const matrix = window.cachedRouterMatrix || [];
      const domain = matrix.find(d => d.id === domainId) || matrix[0];
      if (!domain) return;

      const overrides = JSON.parse(localStorage.getItem('souls_domain_overrides') || '{}');
      const domainOverride = overrides[domainId] || {};

      document.getElementById('cfg-domain-id').value = domainId;
      const iconEl = document.getElementById('cfg-domain-icon'); if (iconEl) iconEl.innerHTML = uiIcon(domain.icon || 'target', 'icon-md');
      document.getElementById('cfg-domain-title').textContent = `Configurar: ${domain.category}`;
      document.getElementById('cfg-domain-desc').textContent = domain.description;

      // Preenche select de modelos locais a partir do inventário real em disco
      const localSelect = document.getElementById('cfg-select-local-model');
      localSelect.innerHTML = '';

      const defaultLocalModel = domain.local_default.model;
      const currentSelectedLocal = domainOverride.local_model || defaultLocalModel;

      const availableLocals = [];
      const addLocalOpt = (id, name) => {
        if (!id) return;
        if (!availableLocals.some(a => a.id.toLowerCase() === id.toLowerCase())) {
          availableLocals.push({ id, name });
        }
      };

      const scannedLocals = (Array.isArray(localModelsList) && localModelsList.length > 0)
        ? localModelsList
        : (Array.isArray(window.cachedInstalledLocalModels) ? window.cachedInstalledLocalModels : []);

      scannedLocals.forEach(m => {
        const id = m.model || m.id || m.file_name || m.name;
        const friendly = humanizeModelName(id);
        const sizeStr = m.size_mb
          ? (m.size_mb > 1024 ? (m.size_mb / 1024).toFixed(1) + ' GB' : Math.round(m.size_mb) + ' MB')
          : (m.size_gb ? m.size_gb.toFixed(1) + ' GB' : '');
        const quant = m.quantization ? ` • ${m.quantization}` : '';
        const tpsTag = m.tps ? ` • ${Number(m.tps).toFixed(1)} tok/s` : '';
        addLocalOpt(id, `${friendly} (${sizeStr}${quant}${tpsTag} • Instalado)`);
      });

      addLocalOpt(defaultLocalModel, `${humanizeModelName(defaultLocalModel)} (Recomendado Domínio)`);
      addLocalOpt(currentSelectedLocal, `${humanizeModelName(currentSelectedLocal)} (Atual)`);

      availableLocals.forEach(opt => {
        const el = document.createElement('option');
        el.value = opt.id;
        el.textContent = opt.name;
        if (opt.id.toLowerCase() === currentSelectedLocal.toLowerCase()) {
          el.selected = true;
        }
        localSelect.appendChild(el);
      });

      // Preenche select de modelos cloud dinamicamente a partir dos campeões vivos da Cloud Arena
      const cloudSelect = document.getElementById('cfg-select-cloud-model');
      cloudSelect.innerHTML = '';

      const defaultCloudModel = domain.cloud_fallback.model;
      const currentSelectedCloud = domainOverride.cloud_model || defaultCloudModel;

      const availableClouds = [];
      const addCloudOpt = (id, name, provider) => {
        if (!id) return;
        if (!availableClouds.some(a => a.id.toLowerCase() === id.toLowerCase())) {
          availableClouds.push({ id, name, provider: provider || 'nous' });
        }
      };

      addCloudOpt(currentSelectedCloud, `${humanizeModelName(currentSelectedCloud)} (Ativo no Domínio)`, 'nous');
      addCloudOpt(defaultCloudModel, `${humanizeModelName(defaultCloudModel)} (Campeão Recomendado)`, 'nous');

      if (Array.isArray(cloudChampionsData) && cloudChampionsData.length > 0) {
        const arenaCat = (domain.arena_category || domain.id || '').toLowerCase();
        const domainReport = cloudChampionsData.find(c => (c.profile || '').toLowerCase() === arenaCat);
        const orderedReports = domainReport
          ? [domainReport, ...cloudChampionsData.filter(c => c !== domainReport)]
          : cloudChampionsData;
        orderedReports.forEach(rep => {
          [
            { item: rep.quality_leader, tag: 'Quality Leader' },
            { item: rep.best_value, tag: 'Best ROI' },
            { item: rep.ultra_low_cost, tag: 'Ultra Econômico' }
          ].forEach(({ item, tag }) => {
            if (item && item.canonical_id) {
              const costLabel = item.blended_cost ? ` • $${Number(item.blended_cost).toFixed(2)}/1M` : '';
              addCloudOpt(
                item.canonical_id,
                `${item.display_name || humanizeModelName(item.canonical_id)} (${rep.profile} ${tag}${costLabel})`,
                item.provider || 'nous'
              );
            }
          });
        });
      }

      availableClouds.forEach(opt => {
        const el = document.createElement('option');
        el.value = opt.id;
        el.dataset.provider = opt.provider;
        el.textContent = opt.name;
        if (opt.id.toLowerCase() === currentSelectedCloud.toLowerCase()) {
          el.selected = true;
        }
        cloudSelect.appendChild(el);
      });

      // Regra Pareto
      document.getElementById('cfg-pareto-rule-input').value = domainOverride.pareto_rule || domain.pareto_rule || '';

      modal.classList.add('active');

      if (focusField === 'local') {
        localSelect.focus();
      } else if (focusField === 'cloud') {
        cloudSelect.focus();
      }
    }

    function closeConfigureDomainModal() {
      const modal = document.getElementById('modal-configure-domain');
      if (modal) modal.classList.remove('active');
      currentConfiguringDomainId = null;
    }

    async function saveDomainConfiguration() {
      const domainId = document.getElementById('cfg-domain-id').value;
      if (!domainId) return;

      const localModel = document.getElementById('cfg-select-local-model').value;
      const cloudSelect = document.getElementById('cfg-select-cloud-model');
      const cloudModel = cloudSelect.value;
      const selectedOpt = cloudSelect.options[cloudSelect.selectedIndex];
      const cloudProvider = (selectedOpt && selectedOpt.dataset && selectedOpt.dataset.provider) || 'nous';
      const paretoRule = document.getElementById('cfg-pareto-rule-input').value.trim();

      const prevOverridesRaw = localStorage.getItem('souls_domain_overrides') || '{}';
      const overrides = JSON.parse(prevOverridesRaw);
      overrides[domainId] = {
        local_model: localModel,
        cloud_model: cloudModel,
        cloud_provider: cloudProvider,
        pareto_rule: paretoRule,
        updated_at: new Date().toISOString()
      };

      localStorage.setItem('souls_domain_overrides', JSON.stringify(overrides));
      closeConfigureDomainModal();

      // Persist cloud model routing cleanly to backend souls_config.toml via /api/v1/profiles + /api/v1/mcp/governance
      const matrix = window.cachedRouterMatrix || [];
      const domain = matrix.find(d => d.id === domainId);
      const targetProfId = domainId === 'agentic'
        ? 'agentic_dispatcher'
        : ((domain && domain.profile_id) || `domain_${domainId}`);

      try {
        const profRes = await fetch('/api/v1/profiles', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            id: targetProfId,
            name: (domain && domain.category) || domainId,
            description: (domain && domain.description) || `Roteamento ${domainId}`,
            role: domainId === 'executive' ? 'orchestrator' : 'subagent',
            arena_category: (domain && domain.arena_category) || domainId,
            target_model: cloudModel,
            provider: cloudProvider
          })
        });
        if (!profRes.ok) {
          throw new Error(`HTTP ${profRes.status}`);
        }
        await syncMcpGovernanceToServer(getDisabledToolsSet(), overrides);
        await fetchRouterMatrix();
        if (typeof fetchProfiles === 'function') fetchProfiles();
        showToast('Roteamento salvo em souls_config.toml e governança sincronizada!', 'success');
      } catch (e) {
        localStorage.setItem('souls_domain_overrides', prevOverridesRaw);
        if (window.cachedRouterMatrix) renderRouterMatrix(window.cachedRouterMatrix);
        showToast(`Falha ao salvar roteamento (alterações revertidas): ${e.message}`, 'error');
      }
    }

    async function resetDomainDefault() {
      const domainId = document.getElementById('cfg-domain-id').value;
      if (!domainId) return;

      const prevOverridesRaw = localStorage.getItem('souls_domain_overrides') || '{}';
      const overrides = JSON.parse(prevOverridesRaw);
      if (overrides[domainId]) {
        delete overrides[domainId];
        localStorage.setItem('souls_domain_overrides', JSON.stringify(overrides));
      }

      closeConfigureDomainModal();
      try {
        await syncMcpGovernanceToServer(getDisabledToolsSet(), overrides);
        await fetchRouterMatrix();
        showToast('Domínio restaurado para os campeões padrão da Arena.', 'success');
      } catch (e) {
        localStorage.setItem('souls_domain_overrides', prevOverridesRaw);
        await fetchRouterMatrix();
        showToast(`Falha ao restaurar domínio no servidor (revertido): ${e.message}`, 'error');
      }
    }

    // Card 3: Ações Interativas
    async function testLoopbackConnection() {
      const statusEl = document.getElementById('hermes-loopback-status');
      if (statusEl) statusEl.innerHTML = '<span class="u-text-cyan">Sondando...</span>';

      const t0 = performance.now();
      try {
        const res = await fetch('/health');
        const elapsed = (performance.now() - t0).toFixed(1);
        if (res.ok) {
          if (statusEl) {
            statusEl.innerHTML = `<span class="u-text-green u-fw-700">${uiIcon('check-circle', 'icon-xs')} Ativo (${elapsed}ms • 200 OK)</span>`;
          }
          showToast(`Loopback MCP 127.0.0.1:9123 saudável (${elapsed}ms)`, 'success');
        } else {
          if (statusEl) {
            statusEl.innerHTML = `<span class="u-text-red">Falha (${res.status})</span>`;
          }
        }
      } catch (err) {
        if (statusEl) {
          statusEl.innerHTML = `<span class="u-text-red">Offline</span>`;
        }
        showToast(`Erro ao testar loopback: ${err.message}`, 'error');
      }
    }

    function copyMcpConfigSnippet() {
      const config = JSON.stringify({
        "mcpServers": {
          "souls_engine": {
            "url": "http://127.0.0.1:9123/mcp",
            "transport": "http"
          }
        }
      }, null, 2);

      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(config).then(() => {
          showToast('Configuração MCP copiada para o clipboard!', 'success');
        }).catch(() => {
          fallbackExecCopy(config);
        });
      } else {
        fallbackExecCopy(config);
      }
    }

    function fallbackExecCopy(text) {
      try {
        const ta = document.createElement('textarea');
        ta.value = text;
        ta.style.position = 'fixed';
        ta.style.left = '-9999px';
        document.body.appendChild(ta);
        ta.select();
        document.execCommand('copy');
        document.body.removeChild(ta);
        showToast('Configuração copiada!', 'success');
      } catch (e) {
        showToast('Pressione Ctrl+C para copiar a configuração.', 'info');
      }
    }

    function downloadMcpConfigJson() {
      const config = JSON.stringify({
        "$schema": "https://json.schemastore.org/mcp-config.json",
        "mcpServers": {
          "souls_engine": {
            "url": "http://127.0.0.1:9123/mcp",
            "transport": "http",
            "description": "Souls Engine Bare-Metal Infrastructure & AST Engine"
          }
        }
      }, null, 2);

      const blob = new Blob([config], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = 'souls_mcp_config.json';
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      URL.revokeObjectURL(url);
      showToast('Arquivo souls_mcp_config.json descarregado!', 'success');
    }

    // MCP Tools Catalog Modal
    const NATIVE_MCP_TOOLS = [
      // AST & Code
      { name: "souls_ast_outline", domain: "AST & Code", icon: "puzzle", desc: "Extrai esqueleto sintático (classes, traits, funções, assinaturas) poupando 80% dos tokens de contexto.", params: "path, language" },
      { name: "souls_ast_slice", domain: "AST & Code", icon: "puzzle", desc: "Extrai fatias sintáticas contíguas com numeração precisa de linhas para inspeção direcionada.", params: "path, start_line, end_line" },
      { name: "souls_ast_symbol", domain: "AST & Code", icon: "puzzle", desc: "Localiza símbolos e identidades no escopo do arquivo sem precisar ler o arquivo por inteiro.", params: "path, symbol_name" },
      { name: "souls_ast_edit", domain: "AST & Code", icon: "puzzle", desc: "Aplica mutações atômicas de código com verificação sintática pré-commit do Tree-sitter.", params: "path, target, replacement" },
      { name: "souls_ast_delta_diff", domain: "AST & Code", icon: "puzzle", desc: "Calcula e aplica Myers Diff estruturado preservando contagens exatas de bytes LF.", params: "path, patch" },
      { name: "souls_blast_radius", domain: "AST & Code", icon: "zap", desc: "Mede o raio de impacto de alterações entre crates para prevenir quebras arquiteturais colaterais.", params: "crate_name, symbols" },
      { name: "souls_frecency", domain: "AST & Code", icon: "flame", desc: "Calcula mapa de calor de arquivos mais editados e com maior probabilidade de alteração.", params: "limit, days" },

      // Memória L2 & Grafo
      { name: "souls_memory_search", domain: "Memória L2", icon: "brain", desc: "Busca híbrida vetorial RRF (LanceDB + SQLite FTS5) no hipocampo epistêmico do Souls Engine.", params: "query, limit, threshold" },
      { name: "souls_memory_store", domain: "Memória L2", icon: "brain", desc: "Persiste memórias de longo prazo com embeddings locais Qwen2 em FrankenSQLite STRICT WAL.", params: "content, tags, category" },
      { name: "souls_memory_graph_entity", domain: "Memória L2", icon: "network", desc: "Cria e atualiza nós ontológicos e observações clínicas no Grafo LadybugDB.", params: "entity_name, entity_type, props" },
      { name: "souls_memory_graph_query", domain: "Memória L2", icon: "network", desc: "Navega pelas arestas tipadas (depends_on, conflicts_with, implements) do cofre cognitivo.", params: "source_id, relation_type" },
      { name: "souls_vault_query", domain: "Memória L2", icon: "database", desc: "Consulta evidências empíricas de benchmarks TPS e VRAM no Heuristic Vault.", params: "model_id, domain" },
      { name: "souls_obsidian_curate", domain: "Memória L2", icon: "book", desc: "Curadoria automática de notas na pasta wiki/ do Obsidian com desidentificação de dados.", params: "source_path, target_wiki" },

      // Thinking, Silício & FinOps
      { name: "souls_socratic_deliberate", domain: "Thinking & Ops", icon: "shield", desc: "Freio cognitivo socrático: deliberação em grafo DAG antes de tocar em código de alta entropia.", params: "hypothesis, tradeoffs" },
      { name: "souls_metrics", domain: "Thinking & Ops", icon: "bar-chart", desc: "Telemetria bare-metal em tempo real: VRAM alocada (NVML), temperatura e TPS empírico.", params: "detailed" },
      { name: "souls_hardware_watchdog", domain: "Thinking & Ops", icon: "thermometer", desc: "Guardião termodinâmico da dGPU local e margem física sob Windows DWM.", params: "action" },
      { name: "souls_intent_probe", domain: "Thinking & Ops", icon: "compass", desc: "Classificador de intenção e medição de entropia via Tier 0.5 SLM (Host CPU AVX2).", params: "prompt, context" },
      { name: "souls_context_lean_compress", domain: "Thinking & Ops", icon: "archive", desc: "Compressão CCR em memória RAM poupando até 60% da janela de contexto.", params: "text, target_tokens" },
      { name: "souls_switchboard_evaluate", domain: "Thinking & Ops", icon: "zap", desc: "Roteador semântico two-stage: desvia tarefas entre dGPU local e Cloud Fallback em 1.4ms.", params: "query, available_models" }
    ];

    async function openMcpToolsModal() {
      const modal = document.getElementById('modal-mcp-tools');
      if (!modal) return;
      modal.classList.add('active');
      if (!cachedToolsData || cachedToolsData.length === 0) {
        const container = document.getElementById('mcp-tools-list-container');
        if (container) container.innerHTML = `<div class="u-text-center u-text-muted u-s-4c08f4">${uiIcon('zap', 'icon-xs')} Carregando catálogo real de ferramentas MCP...</div>`;
        try {
          const res = await fetch('/api/v1/tools/catalog');
          if (res.ok) {
            const json = await res.json();
            cachedToolsData = json.tools || [];
          }
        } catch (_) {}
      }
      renderMcpToolsCatalog(cachedToolsData && cachedToolsData.length > 0 ? cachedToolsData : NATIVE_MCP_TOOLS);
    }

    function closeMcpToolsModal() {
      const modal = document.getElementById('modal-mcp-tools');
      if (modal) modal.classList.remove('active');
    }

    function renderMcpToolsCatalog(tools) {
      const container = document.getElementById('mcp-tools-list-container');
      if (!container) return;

      const nsIcons = {
        code: 'dna',
        memory: 'database',
        sys: 'zap',
        think: 'brain',
        ops: 'shield',
        context: 'file-text',
        core: 'target'
      };

      container.innerHTML = (tools || []).map(t => {
        const ns = t.namespace || t.domain || 'mcp';
        const icon = t.icon || nsIcons[String(ns).toLowerCase()] || 'wrench';
        const desc = t.description || t.desc || 'Sem descrição.';
        const props = t.input_schema && t.input_schema.properties ? Object.keys(t.input_schema.properties).join(', ') : '';
        const paramsStr = t.params || props || 'sem parâmetros obrigatórios';
        const badgeCls = (ns === 'code' || String(ns).includes('AST')) ? 'badge-champion' : ((ns === 'memory' || String(ns).includes('Memória')) ? 'badge-value' : 'badge');
        return `
        <div class="u-d-flex u-items-start u-justify-between u-gap-3 u-s-2a1093">
          <div class="u-flex-1">
            <div class="u-d-flex u-items-center u-gap-2 u-mb-1">
              <span>${uiIcon(icon, 'icon-md')}</span>
              <code class="mono u-fw-700 u-text-white u-s-5b9d54">${escapeHtml(t.name)}</code>
              <span class="badge ${badgeCls}">${escapeHtml(ns)}${t.is_level_0 ? ' • L0' : ''}</span>
            </div>
            <p class="u-text-muted u-mb-6p u-s-e197f7">${escapeHtml(desc)}</p>
            <div class="u-text-dark u-mono u-s-923ef2">
              Parâmetros: <span class="u-text-slate">${escapeHtml(paramsStr)}</span>
            </div>
          </div>
          <button class="btn-micro" data-mcp-copy-tool="${escapeHtml(t.name)}" title="Copiar identificador da ferramenta MCP">
            ${uiIcon('list', 'icon-xs')} Copiar
          </button>
        </div>
      `;
      }).join('');

      const countLabel = document.getElementById('mcp-tools-count-label');
      if (countLabel) countLabel.textContent = `${(tools || []).length} ferramenta(s) nativa(s) disponíveis no daemon`;
    }

    function filterMcpToolsList() {
      const q = (document.getElementById('mcp-tools-search')?.value || '').toLowerCase().trim();
      const source = (cachedToolsData && cachedToolsData.length > 0) ? cachedToolsData : NATIVE_MCP_TOOLS;
      const filtered = source.filter(t => 
        (t.name || '').toLowerCase().includes(q) ||
        (t.namespace || t.domain || '').toLowerCase().includes(q) ||
        (t.description || t.desc || '').toLowerCase().includes(q)
      );
      renderMcpToolsCatalog(filtered);
    }

    function copyToolName(name) {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(name).then(() => {
          showToast(`Ferramenta '${name}' copiada!`, 'success');
        });
      } else {
        fallbackExecCopy(name);
      }
    }

    async function testSiliconPing() {
      const t0 = performance.now();
      try {
        const res = await fetch('/api/v1/telemetry');
        const elapsed = (performance.now() - t0).toFixed(1);
        if (res.ok) {
          const tel = await res.json();
          const tempStr = tel.gpu_temp_c ? `${Number(tel.gpu_temp_c).toFixed(0)}°C` : 'Nominal';
          showToast(`Silício Ativo: NVML ${tempStr} • VRAM ${tel.vram_used_mb || 0}/${tel.vram_limit_mb || 0} MB • ${elapsed}ms`, 'success');
        } else {
          showToast(`Silício respondeu com status ${res.status} em ${elapsed}ms`, 'info');
        }
      } catch (err) {
        showToast(`Erro ao testar silício: ${err.message}`, 'error');
      }
    }
    window.testSiliconPing = testSiliconPing;

    async function runSimulateDispatch() {
      const input = document.getElementById('sim-task-input');
      const resultBox = document.getElementById('sim-dispatch-result');
      if (!input || !resultBox) return;
      const query = input.value.trim();
      if (!query) {
        resultBox.innerHTML = '<div class="u-text-amber u-s-a768c1">Digite uma tarefa ou clique em uma das sugestões acima.</div>';
        return;
      }

      resultBox.innerHTML = '<div class="u-text-cyan u-s-a768c1">Sondando Two-Stage Semantic Switchboard (Host CPU AVX2)...</div>';

      try {
        const res = await fetch('/api/v1/switchboard/evaluate', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ query: query })
        });
        if (!res.ok) {
          resultBox.innerHTML = `<div class="u-text-red u-s-a768c1">Erro ao consultar switchboard: HTTP ${res.status}</div>`;
          return;
        }
        const data = await res.json();
        const d = data.decision || {};
        const skill = d.recommended_skill || {};
        const tools = d.tools || [];
        const latency = d.latency_ms ? `${d.latency_ms.toFixed(1)}ms` : '< 5ms';
        const conf = d.confidence ? `${(d.confidence * 100).toFixed(0)}%` : '--';
        const entropy = d.entropy !== undefined ? d.entropy.toFixed(2) : '--';
        const stage = d.stage || 'fast_path_ram_cosine';

        let toolsHtml = tools.map(t => `<span class="badge u-text-cyan u-s-dff56c">${escapeHtml(t.name)}</span>`).join(' ');

        resultBox.innerHTML = `
          <div class="u-s-538ff7">
            <div class="u-d-flex u-justify-between u-items-center u-mb-10p u-s-2c1e9f">
              <div>
                <span class="badge badge-champion u-s-dbc8d1">${escapeHtml(stage)}</span>
                <span class="u-text-green u-fw-600 u-s-78b0f8">${uiIcon('zap', 'icon-xs')} Latência: ${escapeHtml(latency)}</span>
              </div>
              <div class="u-text-muted u-s-dbc8d1">
                Confiança: <strong class="u-text-cyan">${escapeHtml(conf)}</strong> &bull; Entropia: <strong class="u-text-amber">${escapeHtml(entropy)}</strong>
              </div>
            </div>

            <div class="u-mb-10p">
              <div class="u-text-muted u-uppercase u-s-6262d0">Skill Canônica Selecionada</div>
              <div class="u-fw-700 u-text-white u-mt-2p u-s-604fde">
                ${uiIcon('target', 'icon-xs')} ${escapeHtml(skill.name || 'souls-general-orchestration')}
              </div>
              <div class="u-text-muted u-mt-2p u-s-d3bc8d">${escapeHtml(skill.description || 'Orquestração de tarefas especializadas no Souls Engine.')}</div>
            </div>

            <div class="u-mb-10p u-s-01b0e7">
              <div class="u-text-cyan u-fw-600 u-s-6262d0">${uiIcon('scale', 'icon-xs')} Decisão de Despacho ParetoBandit:</div>
              <div class="u-text-slate u-mt-3p u-s-c79ecd">
                Despachar no <strong>Silício Local Bare-Metal ($0.00)</strong>. Entropia (${escapeHtml(entropy)}) está abaixo do limiar de desvio para Cloud.
              </div>
            </div>

            <div>
              <div class="u-text-muted u-mb-1 u-s-6262d0">Ferramentas MCP Vinculadas (${tools.length}):</div>
              <div class="u-d-flex u-flex-wrap u-gap-1">
                ${toolsHtml || '<span class="u-text-muted u-s-dbc8d1">Nenhuma ferramenta restrita necessária.</span>'}
              </div>
            </div>
          </div>
        `;
      } catch (err) {
        resultBox.innerHTML = `<div class="u-text-red u-s-a768c1">Falha na consulta: ${escapeHtml(err.message)}</div>`;
      }
    }

    if (!window.__subagentsDelegated) {
      window.__subagentsDelegated = true;
      document.addEventListener('click', (ev) => {
        const target = ev.target && ev.target.closest ? ev.target.closest('[data-subagent-action]') : null;
        if (!target) return;
        const action = target.getAttribute('data-subagent-action');
        const agentId = target.getAttribute('data-agent-id') || '';
        if (action === 'copy-id') {
          if (agentId && navigator.clipboard && navigator.clipboard.writeText) {
            navigator.clipboard.writeText(agentId);
          }
        } else if (action === 'inspect-history') {
          inspectSubAgentHistory(agentId);
        } else if (action === 'view-result') {
          viewSubagentResult(agentId);
        } else if (action === 'view-diary') {
          viewSubagentDiary(agentId);
        }
      });
    }

