    // 4. FETCH CLOUD ARENA (llm_cloud), ALFÂNDEGA HERMES & FINOPS REAL
    let cloudSearchQuery = '';
    let cloudSortOrder = 'score_desc';
    let currentSortCol = 'score';
    let currentSortAsc = false;
    let cloudTableVisibleLimit = 40;

    window.showMoreCloudModels = function(showAll) {
      cloudTableVisibleLimit = showAll ? 10000 : cloudTableVisibleLimit + 60;
      renderCloudRankedTable();
    };

    const GATEWAY_KEY_URLS = {
      OPENROUTER_API_KEY: 'https://openrouter.ai/settings/keys',
      DEEPSEEK_API_KEY: 'https://platform.deepseek.com/api_keys',
      ANTHROPIC_API_KEY: 'https://console.anthropic.com/settings/keys',
      OPENAI_API_KEY: 'https://platform.openai.com/api-keys',
      GEMINI_API_KEY: 'https://aistudio.google.com/apikey',
      ZAI_API_KEY: 'https://z.ai/manage-apikey/apikey-list',
      XAI_API_KEY: 'https://console.x.ai/',
      NVIDIA_API_KEY: 'https://build.nvidia.com/settings/api-keys'
    };

    function updateCustomsInlineKeyLink() {
      const sel = document.getElementById('customs-inline-key-env');
      const lnk = document.getElementById('customs-inline-key-link');
      if (sel && lnk) {
        lnk.href = GATEWAY_KEY_URLS[sel.value] || 'https://openrouter.ai/settings/keys';
      }
    }

    function toggleCustomsAuthDrawer(forceOpen = null) {
      const drawer = document.getElementById('customs-inline-key-drawer');
      if (!drawer) return;
      if (forceOpen === true) drawer.classList.remove('is-hidden');
      else if (forceOpen === false) drawer.classList.add('is-hidden');
      else drawer.classList.toggle('is-hidden');
    }

    async function saveCustomsInlineCredential() {
      const sel = document.getElementById('customs-inline-key-env');
      const inp = document.getElementById('customs-inline-key-val');
      const key = sel ? sel.value : '';
      const val = inp ? inp.value.trim() : '';
      if (!key || !val) {
        showToast('Selecione o gateway e cole a chave antes de ativar.', 'warning');
        return;
      }
      try {
        const res = await fetch('/api/v1/system/credentials/save', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ key, value: val })
        });
        const data = await res.json();
        if (res.ok && data.status === 'success') {
          showToast(data.message || `Chave ${key} salva no Hermes e perfis!`, 'success');
          if (inp) inp.value = '';
          await fetchHermesCustoms();
          renderCloudTable();
          renderCloudRankedTable();
        } else {
          showToast(data.message || 'Erro ao salvar credencial.', 'error');
        }
      } catch (e) {
        showToast(`Falha de rede ao salvar credencial: ${e.message}`, 'error');
      }
    }

    async function launchHermesOauthLogin(provider = 'nous') {
      showToast(`Abrindo janela do terminal para login no Hermes (${provider})...`, 'info');
      try {
        const res = await fetch('/api/v1/hermes/customs/repair', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ launch_login_provider: provider, repair_configs: false, unpin_sessions: false })
        });
        const data = await res.json();
        if (data.login_launched) {
          showToast(`Terminal aberto! Conclua o login no navegador e clique em "Reparar Alfândega" se necessário.`, 'success');
        } else {
          showToast(`Execute no terminal: ${data.login_command || 'hermes login --provider nous'}`, 'warning');
        }
      } catch (e) {
        showToast(`Execute no terminal: hermes login --provider ${provider}`, 'warning');
      }
    }

    async function repairHermesCustoms(repairConfigs = true, unpinSessions = true, moaEnabled = null) {
      showToast('Executando reparo da Alfândega Hermes ↔ Souls...', 'warning');
      try {
        const res = await fetch('/api/v1/hermes/customs/repair', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            repair_configs: repairConfigs,
            unpin_sessions: unpinSessions,
            moa_enabled: moaEnabled
          })
        });
        const data = await res.json();
        if (res.ok && data.status === 'success') {
          const msgs = [];
          if ((data.repaired_configs || []).length > 0) msgs.push(`${data.repaired_configs.length} config(s) normalizados`);
          if (data.unpinned_sessions > 0) msgs.push(`${data.unpinned_sessions} sessão(ões) destravadas`);
          if ((data.moa_updated_profiles || []).length > 0) msgs.push(`MoA atualizado`);
          showToast(`Alfândega concluída: ${msgs.join(' • ') || 'Tudo verificado e alinhado!'}`, 'success');
          if (data.customs) applyCustomsBannerData(data.customs);
          else await fetchHermesCustoms();
          await fetchTelemetry();
        } else {
          showToast(data.message || 'Falha no reparo da Alfândega.', 'error');
        }
      } catch (e) {
        showToast(`Erro no reparo: ${e.message}`, 'error');
      }
    }

    async function toggleHermesMoa() {
      const currentlyEnabled = Boolean(window.cachedHermesCustoms?.moa_enabled_anywhere);
      await repairHermesCustoms(false, false, !currentlyEnabled);
    }

    async function hardenHermesDelegationPreview() {
      showToast('Gerando prévia das alterações por perfil...', 'info');
      try {
        const previewRes = await fetch('/api/v1/hermes/customs/repair', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            dry_run: true,
            repair_delegation_and_kanban: true,
            repair_configs: false,
            unpin_sessions: false
          })
        });
        const previewData = await previewRes.json();
        if (!previewRes.ok || previewData.status !== 'success') {
          showToast(previewData.message || 'Falha ao gerar prévia de blindagem.', 'error');
          return;
        }
        const changed = (previewData.diffs || []).filter(d => d.changed);
        if (changed.length === 0) {
          showToast('Todos os perfis já estão protegidos no silício local ($0,00)!', 'success');
          await fetchHermesCustoms();
          return;
        }
        const summary = changed.map(d => `[${d.profile_id}]\n${(d.diff || '').slice(0, 700)}`).join('\n\n');
        const confirmed = await appConfirm(
          `Serão protegidos ${changed.length} perfil(is) com backup automático (.yaml.bak):\n\n${summary}`,
          {
            title: 'Blindar Subagentes & Tarefas Locais',
            confirmText: 'Aplicar Proteção com Backup',
            cancelText: 'Cancelar'
          }
        );
        if (!confirmed) return;

        const applyRes = await fetch('/api/v1/hermes/customs/repair', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            dry_run: false,
            repair_delegation_and_kanban: true,
            repair_configs: false,
            unpin_sessions: false
          })
        });
        const applyData = await applyRes.json();
        if (applyRes.ok && applyData.status === 'success') {
          const count = (applyData.hardened_delegation_profiles || []).length;
          showToast(`Proteção aplicada em ${count} perfil(is) com backup seguro.`, 'success');
          if (applyData.customs) applyCustomsBannerData(applyData.customs);
          else await fetchHermesCustoms();
        } else {
          showToast(applyData.message || 'Falha ao aplicar proteção.', 'error');
        }
      } catch (e) {
        showToast(`Erro ao blindar perfis: ${e.message}`, 'error');
      }
    }

    function renderDynamicActiveGatewayPills(customs) {
      const slot = document.getElementById('cloud-dynamic-gateways-pills');
      if (!slot || !customs || !Array.isArray(customs.active_gateway_ids)) return;
      const extras = customs.active_gateway_ids.filter(g => g !== 'nous' && g !== 'openrouter' && g !== 'custom');
      slot.innerHTML = extras.map(gwId => {
        const gwMeta = (customs.gateways || []).find(g => g.id === gwId);
        const label = gwMeta ? gwMeta.label : humanizeProviderName(gwId);
        const activeCls = currentCloudProviderFilter === gwId ? 'active' : '';
        return `<button class="filter-provider-btn ${activeCls}" id="btn-cloud-prov-${escapeHtml(gwId)}" data-cloud-action="provider-filter" data-provider-id="${escapeHtml(gwId)}">${uiIcon('plug', 'icon-xs')} ${escapeHtml(label)}</button>`;
      }).join('');
      if (typeof updateCloudProviderPillCounts === 'function') {
        updateCloudProviderPillCounts();
      }
    }

    function applyCustomsBannerData(report) {
      if (!report) return;
      window.cachedHermesCustoms = report;
      const banner = document.getElementById('active-hermes-brain-banner');
      const badgeEl = document.getElementById('active-hermes-customs-badge');
      const alertEl = document.getElementById('active-hermes-customs-alert');
      const btnRepair = document.getElementById('btn-hermes-repair-customs');
      const btnMoa = document.getElementById('btn-hermes-moa-toggle');
      const lblMoa = document.getElementById('btn-hermes-moa-label');
      const moaBadge = document.getElementById('active-hermes-moa-badge');
      const stuckBadge = document.getElementById('active-hermes-stuck-badge');
      const kanbanBadge = document.getElementById('active-hermes-kanban-badge');
      const btnReauth = document.getElementById('btn-hermes-reconnect-nous');
      const auditGrid = document.getElementById('customs-profiles-audit-grid');
      const provEl = document.getElementById('active-hermes-provider-tag');

      if (report.active_profile_model) {
        window.currentHermesMasterModel = report.active_profile_model;
        window.currentHermesMasterProvider = report.active_profile_provider || 'nous';
        const nameEl = document.getElementById('active-hermes-model-name');
        const quickModelEl = document.getElementById('cloud-quick-active-model');
        if (nameEl) nameEl.innerText = report.active_profile_model;
        if (quickModelEl) quickModelEl.innerText = report.active_profile_model;
      }

      if (provEl) {
        const p = report.active_profile_provider || 'nous';
        const gw = (report.gateways || []).find(g => g.id === p);
        const label = gw ? gw.label : humanizeProviderName(p);
        const authTxt = p === 'custom' ? 'Local' : (report.active_provider_authenticated ? 'Conectado' : 'Sem Credencial');
        provEl.innerHTML = `${uiIcon(p === 'nous' ? 'brain' : 'git-branch', 'icon-xs')} ${escapeHtml(label)} (${authTxt})`;
      }

      if (banner) {
        banner.classList.remove('customs-warn', 'customs-crit');
        if (report.health === 'critical') banner.classList.add('customs-crit');
        else if (report.health === 'warning') banner.classList.add('customs-warn');
      }

      if (badgeEl) {
        badgeEl.className = 'customs-status-pill ' + (report.health === 'critical' ? 'customs-pill-crit' : (report.health === 'warning' ? 'customs-pill-warn' : 'customs-pill-ok'));
        badgeEl.innerText = report.health === 'critical'
          ? 'Alfândega: Ação Necessária'
          : (report.health === 'warning' ? 'Alfândega: Atenção' : 'Alfândega: Liberada');
      }

      if (moaBadge) {
        moaBadge.classList.toggle('is-hidden', !report.moa_enabled_anywhere);
        if (report.moa_enabled_anywhere) {
          moaBadge.innerText = report.nous_needs_reauth ? 'MoA Ativo (Usando Nous expirado)' : 'MoA Paralelo Ativo';
        }
      }
      if (btnMoa && lblMoa) {
        btnMoa.classList.remove('is-hidden');
        lblMoa.innerText = report.moa_enabled_anywhere ? 'Desligar MoA' : 'Ligar MoA';
      }

      const stuckCount = Number(report.total_stuck_fallback_sessions || 0);
      if (stuckBadge) {
        stuckBadge.classList.toggle('is-hidden', stuckCount === 0);
        if (stuckCount > 0) {
          stuckBadge.innerText = `${stuckCount} conversa(s) presas no modelo local`;
        }
      }

      const kb = report.kanban_db_audit;
      if (kanbanBadge) {
        if (kb && kb.readable) {
          const byStatus = kb.counts_by_status || {};
          const archivedCount = Number(byStatus.archived ?? kb.archived_tasks ?? 0);
          const blockedCount = Number(byStatus.blocked ?? kb.blocked_tasks ?? 0);
          const residualCount = Number(kb.archived_with_residual_block_kind || 0);
          const hasRisk = Boolean(kb.stale_echo_risk);
          kanbanBadge.classList.remove('is-hidden', 'customs-pill-ok', 'customs-pill-warn', 'customs-pill-crit');
          kanbanBadge.classList.add(hasRisk ? 'customs-pill-warn' : 'customs-pill-ok');
          kanbanBadge.innerText = hasRisk
            ? `Kanban: ${archivedCount} arq / ${blockedCount} bloq (${residualCount} eco residual)`
            : `Kanban: ${archivedCount} arq / ${blockedCount} bloq`;
          kanbanBadge.title = hasRisk
            ? 'Existem tarefas arquivadas no Kanban com block_kind residual (risco de eco antigo).'
            : 'Auditoria somente-leitura do kanban.db do Hermes concluída.';
        } else {
          kanbanBadge.classList.add('is-hidden');
        }
      }

      if (btnRepair) {
        const showRepair = Boolean(report.needs_config_repair || stuckCount > 0);
        btnRepair.classList.toggle('is-hidden', !showRepair);
      }

      const btnHarden = document.getElementById('btn-hermes-harden-delegation');
      if (btnHarden) {
        btnHarden.classList.toggle('is-hidden', !Boolean(report.needs_delegation_kanban_hardening));
      }

      if (btnReauth) {
        btnReauth.classList.remove('is-hidden');
        btnReauth.innerHTML = report.nous_needs_reauth
          ? `${uiIcon('key', 'icon-xs')} Reconectar Nous / Chaves`
          : `${uiIcon('key', 'icon-xs')} Chaves & Gateways`;
      }

      if (alertEl) {
        const issues = [...(report.issues || [])];
        if (Array.isArray(report.profiles)) {
          report.profiles.forEach(p => {
            if (Array.isArray(p.delegation_issues)) {
              p.delegation_issues.forEach(msg => issues.push(msg));
            }
          });
        }
        if (issues.length > 0) {
          alertEl.classList.remove('is-hidden');
          alertEl.innerHTML = issues.map(msg => `<div>${uiIcon('alert-triangle', 'icon-xs')} ${escapeHtml(msg)}</div>`).join('');
        } else {
          alertEl.classList.add('is-hidden');
          alertEl.innerHTML = '';
        }
      }

      if (auditGrid && Array.isArray(report.profiles)) {
        auditGrid.innerHTML = report.profiles.map(p => {
          const allAlerts = [...(p.issues || []), ...(p.delegation_issues || [])];
          const pillCls = allAlerts.length > 0 ? 'customs-pill-warn' : 'customs-pill-ok';
          const pillTxt = allAlerts.length > 0 ? `${allAlerts.length} alerta(s)` : 'OK';
          const delTxt = p.delegation_is_local_pinned ? 'Local ($0)' : 'Nuvem/Herdado';
          const privTxt = p.privacy_sensitive ? ' • Privacidade Estrita' : '';
          return `
            <div class="customs-profile-chip">
              <div class="u-d-flex u-justify-between u-items-center u-mb-1">
                <strong class="u-text-white">${escapeHtml(p.profile_id)}${privTxt}</strong>
                <span class="customs-status-pill ${pillCls}">${pillTxt}</span>
              </div>
              <div class="u-text-cyan u-mono u-s-6262d0">${escapeHtml(p.default_model || '--')}</div>
              <div class="u-text-muted u-mt-1">Provedor: <code>${escapeHtml(p.raw_provider)}</code> • Subagentes: ${delTxt} • Presas: ${p.stuck_fallback_sessions || 0}</div>
            </div>
          `;
        }).join('');
      }

      renderDynamicActiveGatewayPills(report);
    }

    async function fetchHermesCustoms() {
      try {
        const res = await fetch('/api/v1/hermes/customs');
        if (res.ok) {
          const data = await res.json();
          applyCustomsBannerData(data);
        }
      } catch (e) {}
    }

    function renderCloudFinopsData(fin) {
      if (!fin || !fin.periods) return;
      window.cachedHermesFinops = fin;
      const p = fin.periods;
      const fmtUsd = (v) => {
        const n = Number(v || 0);
        return n > 0 && n < 0.01 ? `$${n.toFixed(4)}` : `$${n.toFixed(3)}`;
      };
      const setTxt = (id, val) => {
        const el = document.getElementById(id);
        if (el) el.innerText = val;
      };

      const td = p.today || {};
      const w7 = p.last_7d || {};
      const m30 = p.last_30d || {};
      const all = p.all_time || {};
      const proj = Number(p.projected_monthly_run_rate_usd || 0);

      setTxt('hermes-finops-sync-meta', `${fin.synced_rows || 0} registros auditados`);
      setTxt('hfin-today-spend', fmtUsd(td.spend_usd));
      setTxt('hfin-today-tokens', `${formatContextTokens(td.total_tokens || 0)} tokens (${td.sessions || 0} sessões)`);
      setTxt('hfin-7d-spend', fmtUsd(w7.spend_usd));
      setTxt('hfin-7d-sessions', `${w7.sessions || 0} sessões • ${formatContextTokens(w7.total_tokens || 0)} tokens`);
      setTxt('hfin-30d-spend', fmtUsd(m30.spend_usd));
      setTxt('hfin-30d-tokens', `${formatContextTokens(m30.total_tokens || 0)} tokens`);
      setTxt('hfin-projected-month', `$${proj.toFixed(2)} / mês`);
      const basisLabel = p.projection_basis === 'last_7d_run_rate' ? 'Ritmo 7d' : 'Base 30d real';
      setTxt('hfin-alltime-spend', `${basisLabel} • Acumulado: ${fmtUsd(all.spend_usd)}`);
      setTxt('hfin-cache-saved', fmtUsd(all.cache_saved_usd));
      const cacheHitEl = document.getElementById('hfin-cache-hit');
      if (cacheHitEl) {
        cacheHitEl.innerHTML = `<span class="kpi-sub-line">${Number(all.cache_hit_pct || 0).toFixed(1)}% cache hit</span><span class="kpi-sub-line">${escapeHtml(formatContextTokens(all.zero_cost_tokens || 0))} tokens $0</span>`;
      }

      const gwBox = document.getElementById('hfin-by-gateway');
      if (gwBox) {
        const rows = fin.by_gateway || [];
        gwBox.innerHTML = '<div class="u-fw-700 u-text-white u-mb-1">Por Gateway</div>' + (rows.length > 0
          ? rows.map(r => `<div class="finops-mini-row"><span>${escapeHtml(humanizeProviderName(r.gateway))} (${r.sessions} sess.)</span><strong class="u-text-cyan u-mono">${fmtUsd(r.spend_usd)}</strong></div>`).join('')
          : '<div class="u-text-muted">Sem registros ainda.</div>');
      }

      const modBox = document.getElementById('hfin-by-model');
      if (modBox) {
        const rows = (fin.by_model || []).slice(0, 6);
        modBox.innerHTML = '<div class="u-fw-700 u-text-white u-mb-1">Top Modelos Usados</div>' + (rows.length > 0
          ? rows.map(r => `<div class="finops-mini-row"><span title="${escapeHtml(r.model_id)}">${escapeHtml(humanizeModelName(r.model_id))}</span><strong class="u-mono">${fmtUsd(r.spend_usd)}</strong></div>`).join('')
          : '<div class="u-text-muted">Sem registros ainda.</div>');
      }

      const sessBox = document.getElementById('hfin-recent-sessions');
      if (sessBox) {
        const rows = (fin.recent_sessions || []).slice(0, 6);
        sessBox.innerHTML = '<div class="u-fw-700 u-text-white u-mb-1">Sessões Recentes</div>' + (rows.length > 0
          ? rows.map(r => `<div class="finops-mini-row"><span>[${escapeHtml(r.profile_name)}] ${escapeHtml(humanizeModelName(r.model_id))}</span><strong class="u-mono">${fmtUsd(r.cost_usd)}</strong></div>`).join('')
          : '<div class="u-text-muted">Sem sessões registradas.</div>');
      }
    }

    async function fetchCloudFinops(notify = false) {
      try {
        const res = await fetch('/api/v1/cloud/finops');
        if (res.ok) {
          const data = await res.json();
          renderCloudFinopsData(data);
          if (notify) showToast('Ledger FinOps sincronizado com histórico do Hermes!', 'success');
        }
      } catch (e) {}
    }

    async function updateActiveHermesBanner() {
      try {
        const res = await fetch('/api/v1/telemetry');
        if (res.ok) {
          const data = await res.json();
          if (data.hermes_customs) applyCustomsBannerData(data.hermes_customs);
          if (data.hermes_finops) renderCloudFinopsData(data.hermes_finops);
          const mb = data.master_brain;
          if (mb) {
            window.currentHermesMasterModel = mb.model || 'deepseek/deepseek-chat';
            window.currentHermesMasterProvider = canonicalizeGatewaySlug(mb.provider || 'nous');
            const nameEl = document.getElementById('active-hermes-model-name');
            const presetEl = document.getElementById('active-hermes-preset-tag');
            const metaEl = document.getElementById('active-hermes-meta-line');
            if (nameEl) nameEl.innerText = mb.model || 'deepseek/deepseek-chat';
            const quickModelEl = document.getElementById('cloud-quick-active-model');
            if (quickModelEl) quickModelEl.innerText = mb.model || 'deepseek/deepseek-chat';
            if (presetEl) presetEl.innerText = `Preset: ${mb.active_profile_name || 'Frontier Balanced'}`;
            if (metaEl) {
              const ctx = mb.context_window ? formatContextTokens(mb.context_window) : '64k';
              const authTxt = mb.is_local ? 'Local Soberano' : (mb.provider_authenticated === false ? 'Autenticação Pendente' : 'Credencial OK');
              metaEl.innerText = `Gateway: ${humanizeProviderName(mb.provider)} (${authTxt}) • Contexto: ${ctx} tokens • Alvo: ${mb.target_type || 'Cloud API'}`;
            }
          }
        } else {
          await fetchHermesCustoms();
          await fetchCloudFinops();
        }
      } catch(e) {}
    }

    function formatContextTokens(tokens) {
      if (!tokens || tokens <= 0) return '--';
      if (tokens >= 1000000) {
        const m = (tokens / 1000000).toFixed(1);
        return (m.endsWith('.0') ? m.slice(0, -2) : m) + 'M';
      }
      if (tokens >= 1000) {
        return Math.round(tokens / 1000) + 'k';
      }
      return tokens.toLocaleString();
    }

    function humanizeProviderName(p) {
      if (!p) return 'Cloud';
      const low = p.toLowerCase();
      if (low === 'nous' || low.includes('nous')) return 'Nous Portal';
      if (low === 'openrouter' || low.includes('openrouter')) return 'OpenRouter';
      if (low === 'copilot') return 'GitHub Copilot';
      if (low === 'anthropic') return 'Anthropic Direct';
      if (low === 'openai-api' || low === 'openai') return 'OpenAI Direct';
      if (low === 'deepseek') return 'DeepSeek Direct';
      if (low === 'gemini' || low === 'google') return 'Google AI Studio';
      if (low === 'zai') return 'Z.AI / GLM';
      if (low === 'xai') return 'xAI / Grok';
      if (low === 'alibaba') return 'Qwen Cloud';
      if (low === 'custom' || low === 'llamacpp' || low.includes('local')) return 'Silício Local';
      return p;
    }

    function copyCloudModelId(id) {
      if (!id) return;
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(id).then(() => {
          showToast(`ID copiado: ${id}`, 'success');
        }).catch(() => {
          showToast(`ID: ${id}`, 'info');
        });
      } else {
        showToast(`ID: ${id}`, 'info');
      }
    }

    function handleCloudSearch(val) {
      cloudSearchQuery = (val || '').trim().toLowerCase();
      cloudTableVisibleLimit = 40;
      renderCloudTable();
      renderCloudRankedTable();
    }

    let activeCloudPolicyFilters = new Set();

    window.toggleCloudPolicyFilter = function(policyKey) {
      const key = String(policyKey || '').toLowerCase();
      if (!key) return;
      if (activeCloudPolicyFilters.has(key)) activeCloudPolicyFilters.delete(key);
      else activeCloudPolicyFilters.add(key);

      const btn = document.getElementById(`btn-cloud-policy-${key}`);
      if (btn) {
        const active = activeCloudPolicyFilters.has(key);
        btn.classList.toggle('active', active);
        btn.setAttribute('aria-pressed', active ? 'true' : 'false');
      }
      cloudTableVisibleLimit = 40;
      renderCloudTable();
      renderCloudRankedTable();
    };

    function resetCloudFilters() {
      currentCloudProviderFilter = 'nous';
      currentCloudModalityFilter = 'all';
      activeCloudPolicyFilters.clear();
      selectedManufacturers.clear();
      cloudSearchQuery = '';
      cloudTableVisibleLimit = 40;
      const searchEl = document.getElementById('cloud-search-input');
      if (searchEl) searchEl.value = '';
      document.querySelectorAll('#cloud-provider-filter-pills .filter-provider-btn').forEach(btn => btn.classList.remove('active'));
      const nousBtn = document.getElementById('btn-cloud-prov-nous');
      if (nousBtn) nousBtn.classList.add('active');
      document.querySelectorAll('#cloud-policy-filter-pills .filter-provider-btn').forEach(btn => {
        btn.classList.remove('active');
        btn.setAttribute('aria-pressed', 'false');
      });
      document.querySelectorAll('#cloud-modality-filter-pills .filter-provider-btn').forEach(btn => btn.classList.remove('active'));
      const modalAll = document.getElementById('btn-cloud-modal-all');
      if (modalAll) modalAll.classList.add('active');
      document.querySelectorAll('#mfg-checkboxes-container input[type="checkbox"]').forEach(c => c.checked = false);
      updateMfgLabel();
      updateCloudProviderPillCounts();
      renderCloudTable();
      renderCloudRankedTable();
    }

    // Column Visibility State & Preferences
    const defaultCloudColVisibility = {
      status: true,
      score: true,
      roi: true,
      nous: true,
      or: true,
      intel: true,
      coding: true,
      bfcl: true,
      reasoning: true,
      design: true,
      vision: true,
      ifeval: true,
      ttft: true,
      tps: true,
      ctx: true,
      prov: true
    };
    let currentCloudModalityFilter = 'all'; // 'all', 'multimodal', 'text'
    let selectedManufacturers = new Set(); // vazio significa todos

    function setCloudModalityFilter(modality) {
      currentCloudModalityFilter = modality;
      cloudTableVisibleLimit = 40;
      document.querySelectorAll('#cloud-modality-filter-pills .filter-provider-btn').forEach(btn => btn.classList.remove('active'));
      const btnId = `btn-cloud-modal-${modality === 'multimodal' ? 'vision' : modality}`;
      const activeBtn = document.getElementById(btnId) || document.getElementById('btn-cloud-modal-all');
      if (activeBtn) activeBtn.classList.add('active');
      renderCloudTable();
      renderCloudRankedTable();
    }

    function toggleMfgMenu(e) {
      if (e) e.stopPropagation();
      const menu = document.getElementById('mfg-dropdown-menu');
      if (!menu) return;
      const isOpen = menu.style.display === 'block';
      menu.style.display = isOpen ? 'none' : 'block';
      if (!isOpen) {
        menu.classList.remove('dropdown-animated');
        void menu.offsetWidth;
        menu.classList.add('dropdown-animated');
      }
    }

    function toggleMfg(mfg, isChecked) {
      if (isChecked) {
        selectedManufacturers.add(mfg.toLowerCase());
      } else {
        selectedManufacturers.delete(mfg.toLowerCase());
      }
      updateMfgLabel();
      renderCloudTable();
      renderCloudRankedTable();
    }

    function toggleAllMfgs(selectAll) {
      const checkboxes = document.querySelectorAll('#mfg-checkboxes-container input[type="checkbox"]');
      checkboxes.forEach(chk => {
        chk.checked = selectAll;
        const mfg = chk.getAttribute('data-mfg');
        if (selectAll) {
          selectedManufacturers.add(mfg.toLowerCase());
        } else {
          selectedManufacturers.delete(mfg.toLowerCase());
        }
      });
      if (!selectAll) {
        selectedManufacturers.clear();
      }
      updateMfgLabel();
      renderCloudTable();
      renderCloudRankedTable();
    }

    function updateMfgLabel() {
      const label = document.getElementById('mfg-filter-label');
      if (!label) return;
      if (selectedManufacturers.size === 0) {
        label.innerText = 'Todos';
      } else {
        label.innerText = `(${selectedManufacturers.size}) Filtrados`;
      }
    }

    function initMfgCheckboxes() {
      const container = document.getElementById('mfg-checkboxes-container');
      if (!container) return;
      const knownMfgs = [
        { id: 'openai', name: 'OpenAI' },
        { id: 'anthropic', name: 'Anthropic' },
        { id: 'google', name: 'Google (Gemini)' },
        { id: 'deepseek', name: 'DeepSeek' },
        { id: 'qwen', name: 'Qwen (Alibaba)' },
        { id: 'meta', name: 'Meta (Llama)' },
        { id: 'mistralai', name: 'Mistral AI' },
        { id: 'cohere', name: 'Cohere' },
        { id: 'xai', name: 'xAI (Grok)' },
        { id: 'moonshot', name: 'Moonshot AI' }
      ];
      container.innerHTML = knownMfgs.map(m => `
        <label class="mfg-checkbox-item">
          <input type="checkbox" data-cloud-change="toggle-mfg" data-mfg="${escapeHtml(m.id)}" ${selectedManufacturers.has(m.id) ? 'checked' : ''}>
          <span>${m.name}</span>
        </label>
      `).join('');
    }

    document.addEventListener('click', (e) => {
      const menu = document.getElementById('mfg-dropdown-menu');
      const btn = document.getElementById('btn-mfg-toggle');
      if (menu && menu.style.display !== 'none') {
        if (!menu.contains(e.target) && !btn.contains(e.target)) {
          menu.style.display = 'none';
        }
      }
    });
    let cloudColVisibility = { ...defaultCloudColVisibility };

    function initCloudColumnVisibility() {
      try {
        const saved = localStorage.getItem('souls_cloud_cols_pref_v1');
        if (saved) {
          cloudColVisibility = { ...defaultCloudColVisibility, ...JSON.parse(saved) };
        }
      } catch (e) {}
      applyColumnVisibility();
    }

    function toggleColumn(colKey, isVisible) {
      cloudColVisibility[colKey] = isVisible;
      try {
        localStorage.setItem('souls_cloud_cols_pref_v1', JSON.stringify(cloudColVisibility));
      } catch (e) {}
      applyColumnVisibility();
    }

    function toggleAllColumns(show) {
      Object.keys(cloudColVisibility).forEach(k => {
        cloudColVisibility[k] = show;
        const chk = document.getElementById(`chk-col-${k}`);
        if (chk) chk.checked = show;
      });
      try {
        localStorage.setItem('souls_cloud_cols_pref_v1', JSON.stringify(cloudColVisibility));
      } catch (e) {}
      applyColumnVisibility();
    }

    function resetDefaultColumns() {
      cloudColVisibility = { ...defaultCloudColVisibility };
      activeColumnOrder = [...defaultColumnKeys];
      Object.keys(cloudColVisibility).forEach(k => {
        const chk = document.getElementById(`chk-col-${k}`);
        if (chk) chk.checked = defaultCloudColVisibility[k];
      });
      try {
        localStorage.removeItem('souls_cloud_cols_order_v1');
        localStorage.setItem('souls_cloud_cols_pref_v1', JSON.stringify(cloudColVisibility));
      } catch (e) {}
      renderCloudTableHeader();
      applyColumnVisibility();
      renderCloudRankedTable();
    }

    function applyColumnVisibility() {
      const root = document.getElementById('panel-cloud-arena') || document;
      const keys = Object.keys(cloudColVisibility);
      let visibleCount = 0;
      keys.forEach(k => {
        const isVisible = cloudColVisibility[k];
        if (isVisible) visibleCount++;
        const chk = document.getElementById(`chk-col-${k}`);
        if (chk) chk.checked = isVisible;

        root.querySelectorAll(`.th-col-${k}, .td-col-${k}`).forEach(el => {
          if (isVisible) {
            el.classList.remove('col-hidden');
          } else {
            el.classList.add('col-hidden');
          }
        });
      });

      const badge = document.getElementById('col-count-badge');
      if (badge) badge.innerText = `${visibleCount}/${keys.length}`;
    }

    function toggleColumnMenu(e) {
      if (e) e.stopPropagation();
      const menu = document.getElementById('col-dropdown-menu');
      if (!menu) return;
      const isOpen = menu.style.display === 'block';
      menu.style.display = isOpen ? 'none' : 'block';
      if (!isOpen) {
        menu.classList.remove('dropdown-animated');
        void menu.offsetWidth;
        menu.classList.add('dropdown-animated');
      }
    }

    document.addEventListener('click', (e) => {
      const menu = document.getElementById('col-dropdown-menu');
      const btn = document.getElementById('btn-col-toggle');
      if (menu && menu.style.display !== 'none') {
        if (!menu.contains(e.target) && !btn.contains(e.target)) {
          menu.style.display = 'none';
        }
      }
    });

    const defaultColumnKeys = [
      'status', 'action', 'score', 'roi', 'nous', 'or', 'intel', 'coding', 'bfcl',
      'reasoning', 'design', 'vision', 'ifeval', 'ttft', 'tps', 'ctx', 'prov'
    ];
    let activeColumnOrder = [...defaultColumnKeys];
    try {
      const savedOrder = localStorage.getItem('souls_cloud_cols_order_v1');
      if (savedOrder) {
        const parsedOrder = JSON.parse(savedOrder);
        if (Array.isArray(parsedOrder) && parsedOrder.length > 0) {
          activeColumnOrder = parsedOrder.filter(k => defaultColumnKeys.includes(k));
          defaultColumnKeys.forEach(k => {
            if (!activeColumnOrder.includes(k)) activeColumnOrder.push(k);
          });
          if (activeColumnOrder.indexOf('action') !== activeColumnOrder.indexOf('status') + 1) {
            activeColumnOrder = activeColumnOrder.filter(k => k !== 'action');
            const stIdx = activeColumnOrder.indexOf('status');
            activeColumnOrder.splice(stIdx >= 0 ? stIdx + 1 : 0, 0, 'action');
          }
        }
      }
    } catch (e) {}
    let draggedColKey = null;

    // Badges exclusivas de fabricante por laboratório com paletas proprietárias
    function getDevBrandBadge(dev, canonicalId) {
      const d = (dev || '').toLowerCase();
      const c = (canonicalId || '').toLowerCase();
      let brand = 'CLOUD';
      let bg = 'rgba(255, 255, 255, 0.08)';
      let color = '#E4E4E7';
      let border = 'rgba(255, 255, 255, 0.15)';

      if (d.includes('anthropic') || c.includes('claude') || c.startsWith('anthropic/')) {
        brand = 'ANTHROPIC';
        bg = 'rgba(234, 88, 12, 0.18)';
        color = '#fb923c';
        border = 'rgba(234, 88, 12, 0.45)';
      } else if (d.includes('openai') || c.includes('gpt') || c.includes('o3-') || c.includes('o1-') || c.startsWith('openai/')) {
        brand = 'OPENAI';
        bg = 'rgba(16, 185, 129, 0.18)';
        color = '#34d399';
        border = 'rgba(16, 185, 129, 0.45)';
      } else if (d.includes('google') || c.includes('gemini') || c.startsWith('google/')) {
        brand = 'GOOGLE';
        bg = 'rgba(59, 130, 246, 0.18)';
        color = '#60a5fa';
        border = 'rgba(59, 130, 246, 0.45)';
      } else if (d.includes('deepseek') || c.includes('deepseek') || c.startsWith('deepseek/')) {
        brand = 'DEEPSEEK';
        bg = 'rgba(6, 182, 212, 0.18)';
        color = '#22d3ee';
        border = 'rgba(6, 182, 212, 0.45)';
      } else if (d.includes('qwen') || d.includes('alibaba') || c.includes('qwen') || c.startsWith('qwen/')) {
        brand = 'QWEN';
        bg = 'rgba(168, 85, 247, 0.18)';
        color = '#c084fc';
        border = 'rgba(168, 85, 247, 0.45)';
      } else if (d.includes('meta') || c.includes('llama') || c.startsWith('meta/')) {
        brand = 'META';
        bg = 'rgba(37, 99, 235, 0.18)';
        color = '#93c5fd';
        border = 'rgba(37, 99, 235, 0.45)';
      } else if (d.includes('mistral') || c.includes('mistral') || c.startsWith('mistralai/')) {
        brand = 'MISTRAL';
        bg = 'rgba(245, 158, 11, 0.18)';
        color = '#fbbf24';
        border = 'rgba(245, 158, 11, 0.45)';
      } else if (d.includes('xai') || c.includes('grok') || c.startsWith('xai/')) {
        brand = 'xAI';
        bg = 'rgba(255, 255, 255, 0.12)';
        color = '#f8fafc';
        border = 'rgba(255, 255, 255, 0.35)';
      } else if (d.includes('cohere') || c.includes('command') || c.startsWith('cohere/')) {
        brand = 'COHERE';
        bg = 'rgba(244, 63, 94, 0.18)';
        color = '#fb7185';
        border = 'rgba(244, 63, 94, 0.45)';
      } else if (d.includes('moonshot') || c.includes('kimi') || c.startsWith('moonshot/')) {
        brand = 'MOONSHOT';
        bg = 'rgba(217, 70, 239, 0.18)';
        color = '#f0abfc';
        border = 'rgba(217, 70, 239, 0.45)';
      } else if (d.includes('inclusion') || c.includes('ling')) {
        brand = 'INCLUSION';
        bg = 'rgba(20, 184, 166, 0.18)';
        color = '#2dd4bf';
        border = 'rgba(20, 184, 166, 0.45)';
      } else if (d.includes('tencent') || c.startsWith('tencent/') || c.includes('hy4') || c.includes('hunyuan')) {
        brand = 'TENCENT';
        bg = 'rgba(14, 165, 233, 0.18)';
        color = '#38bdf8';
        border = 'rgba(14, 165, 233, 0.45)';
      } else if (d.includes('upstage') || c.startsWith('upstage/') || c.includes('solar')) {
        brand = 'UPSTAGE';
        bg = 'rgba(139, 92, 246, 0.18)';
        color = '#a78bfa';
        border = 'rgba(139, 92, 246, 0.45)';
      } else if (d.includes('meituan') || c.startsWith('meituan/') || c.includes('longcat')) {
        brand = 'MEITUAN';
        bg = 'rgba(234, 179, 8, 0.18)';
        color = '#facc15';
        border = 'rgba(234, 179, 8, 0.45)';
      } else if (d.includes('z-ai') || d.includes('zhipu') || c.startsWith('z-ai/') || c.includes('glm-')) {
        brand = 'Z.AI';
        bg = 'rgba(99, 102, 241, 0.18)';
        color = '#818cf8';
        border = 'rgba(99, 102, 241, 0.45)';
      } else if (d.includes('minimax') || c.startsWith('minimax/')) {
        brand = 'MINIMAX';
        bg = 'rgba(236, 72, 153, 0.18)';
        color = '#f472b6';
        border = 'rgba(236, 72, 153, 0.45)';
      } else if (d.includes('xiaomi') || c.startsWith('xiaomi/') || c.includes('mimo')) {
        brand = 'XIAOMI';
        bg = 'rgba(249, 115, 22, 0.18)';
        color = '#fb923c';
        border = 'rgba(249, 115, 22, 0.45)';
      } else if (d.includes('nvidia') || c.startsWith('nvidia/') || c.includes('nemotron')) {
        brand = 'NVIDIA';
        bg = 'rgba(132, 204, 22, 0.18)';
        color = '#a3e635';
        border = 'rgba(132, 204, 22, 0.45)';
      } else if (d.includes('bytedance') || c.startsWith('bytedance') || c.includes('seed-') || c.includes('doubao')) {
        brand = 'BYTEDANCE';
        bg = 'rgba(56, 189, 248, 0.18)';
        color = '#7dd3fc';
        border = 'rgba(56, 189, 248, 0.45)';
      } else if (d.includes('amazon') || c.startsWith('amazon/') || c.includes('nova-')) {
        brand = 'AMAZON';
        bg = 'rgba(245, 158, 11, 0.18)';
        color = '#fbbf24';
        border = 'rgba(245, 158, 11, 0.45)';
      } else if (d.includes('perplexity') || c.startsWith('perplexity/') || c.includes('sonar')) {
        brand = 'PERPLEXITY';
        bg = 'rgba(45, 212, 191, 0.18)';
        color = '#5eead4';
        border = 'rgba(45, 212, 191, 0.45)';
      } else if (d.includes('stepfun') || c.startsWith('stepfun/')) {
        brand = 'STEPFUN';
        bg = 'rgba(192, 132, 252, 0.18)';
        color = '#d8b4fe';
        border = 'rgba(192, 132, 252, 0.45)';
      } else if (d.includes('nous') || c.startsWith('nousresearch/')) {
        brand = 'NOUS';
        bg = 'rgba(34, 211, 238, 0.18)';
        color = '#22d3ee';
        border = 'rgba(34, 211, 238, 0.45)';
      } else if (d.includes('allenai') || c.startsWith('allenai/') || c.includes('olmo')) {
        brand = 'ALLENAI';
        bg = 'rgba(244, 63, 94, 0.16)';
        color = '#fda4af';
        border = 'rgba(244, 63, 94, 0.40)';
      } else if (d.includes('ibm') || c.startsWith('ibm-granite/')) {
        brand = 'IBM';
        bg = 'rgba(59, 130, 246, 0.16)';
        color = '#93c5fd';
        border = 'rgba(59, 130, 246, 0.40)';
      } else if (d.includes('ai21') || c.startsWith('ai21/')) {
        brand = 'AI21';
        bg = 'rgba(217, 70, 239, 0.16)';
        color = '#e879f9';
        border = 'rgba(217, 70, 239, 0.40)';
      } else if (d.includes('arcee') || c.startsWith('arcee-ai/')) {
        brand = 'ARCEE';
        bg = 'rgba(16, 185, 129, 0.16)';
        color = '#6ee7b7';
        border = 'rgba(16, 185, 129, 0.40)';
      } else {
        const slashIdx = c.indexOf('/');
        brand = (dev || (slashIdx !== -1 ? c.substring(0, slashIdx) : 'CLOUD')).toUpperCase();
        let hash = 0;
        for (let i = 0; i < brand.length; i++) hash = (hash * 31 + brand.charCodeAt(i)) >>> 0;
        const hue = (hash * 47) % 360;
        bg = `hsla(${hue}, 68%, 48%, 0.18)`;
        color = `hsl(${hue}, 82%, 74%)`;
        border = `hsla(${hue}, 68%, 54%, 0.42)`;
      }

      return `<span class="model-brand-pill u-fw-700 u-mono u-s-809218" style="background: ${bg}; color: ${color}; border: 1px solid ${border};">${brand}</span>`;
    }

    const cloudColumnDefs = {
      status: {
        plainName: 'Status Pareto',
        label: 'Status',
        width: '135px',
        sortKey: 'status',
        title: 'Status de Otimização na Fronteira de Pareto (recalculado sobre o filtro ativo).&#10;Líder Qualidade: Ponto ótimo de máxima capacidade.&#10;Melhor ROI: Maior razão inteligência por dólar.&#10;Ultra Econômico: Menor tarifa competitiva.',
        renderCell: (m, idx, isActive, h) => `<td class="td-col-status text-center u-nowrap">${h.statusBadge}</td>`
      },
      action: {
        plainName: 'Ação (Usar)',
        label: 'Ação',
        width: '92px',
        sortKey: null,
        title: 'Selecionar Gateway e aplicar modelo no Hermes Desktop ou Domínio/Perfil.',
        renderCell: (m, idx, isActive, h) => `
          <td class="td-col-action text-center u-nowrap cloud-td-action-sticky">
            <button class="btn-apply-model" data-cloud-action="quick-apply" data-model-id="${escapeHtml(m.canonical_id)}" data-provider="${escapeHtml(h.effProvider)}" title="Aplicar ${escapeHtml(m.canonical_id)} no Hermes (${humanizeProviderName(h.effProvider)})">
              ${uiIcon('zap', 'icon-sm')} Usar
            </button>
          </td>`
      },
      score: {
        plainName: 'Score Geral',
        label: 'Score Geral',
        width: '105px',
        sortKey: 'score',
        title: 'Score Multiobjetivo Geral Ponderado (0 a 100) para o perfil cognitivo selecionado. Clique para abrir o Raio-X.',
        renderCell: (m, idx, isActive, h) => `<td class="td-col-score mono text-center u-nowrap u-s-5fc6fa"><button type="button" class="cloud-score-xray-btn" data-score-xray-id="${escapeHtml(m.canonical_id)}" title="Clique para ver o Raio-X do Score, benchmarks, preços e privacidade">${h.effScore.toFixed(1)}<span class="cloud-score-xray-ico" aria-hidden="true">i</span></button></td>`
      },
      roi: {
        plainName: 'ROI Index',
        label: 'ROI Index',
        width: '105px',
        sortKey: 'roi',
        title: 'Índice de Retorno sobre Investimento calculado com a tarifa real do Gateway selecionado.',
        renderCell: (m, idx, isActive, h) => `<td class="td-col-roi mono text-center u-text-green u-fw-700 u-nowrap">${h.effRoi.toFixed(1)}x</td>`
      },
      nous: {
        plainName: 'Tarifa Nous ($/1M)',
        label: `${uiIcon('brain', 'icon-xs')} Tarifa Nous ($/1M)`,
        width: '145px',
        sortKey: 'nous_cost',
        title: 'Tarifa da API do Nous Portal por 1M de tokens (Blended: 25% Entrada + 75% Saída).&#10;Como Interpretar: Quanto MENOR, melhor.&#10;* Indica menor tarifa entre provedores homologados. Consome créditos do Nous.',
        renderCell: (m, idx, isActive, h) => `<td class="td-col-nous mono text-center u-nowrap">${h.nousCostStr}</td>`
      },
      or: {
        plainName: 'Tarifa OpenRouter ($/1M)',
        label: `${uiIcon('git-branch', 'icon-xs')} Tarifa OR ($/1M)`,
        width: '145px',
        sortKey: 'or_cost',
        title: 'Tarifa da API do OpenRouter por 1M de tokens (Blended: 25% Entrada + 75% Saída).&#10;Como Interpretar: Quanto MENOR, melhor.&#10;* Indica menor tarifa entre provedores homologados.',
        renderCell: (m, idx, isActive, h) => `<td class="td-col-or mono text-center u-nowrap">${h.orCostStr}</td>`
      },
      intel: {
        plainName: 'Inteligência (Arena ELO)',
        label: 'Inteligência',
        width: '115px',
        sortKey: 'intel',
        title: 'Inteligência Geral e Discernimento Cognitivo (LMSYS Arena ELO / Hard Prompts).&#10;Como Interpretar: Quanto MAIOR, melhor.&#10;Avalia capacidade geral de síntese, julgamento e resolução de problemas abertos.',
        renderCell: (m, idx, isActive, h) => `<td class="td-col-intel mono text-center u-nowrap">${h.intelScoreStr}</td>`
      },
      coding: {
        plainName: 'Coding (SWE-bench)',
        label: 'Coding',
        width: '110px',
        sortKey: 'coding',
        title: 'Capacidade em Engenharia de Software e Programação (SWE-bench / Code ELO).&#10;Como Interpretar: Quanto MAIOR, melhor.&#10;Mede resolução real de bugs em repositórios e refatoração de código.',
        renderCell: (m, idx, isActive, h) => `<td class="td-col-coding mono text-center u-nowrap">${h.codingScoreStr}</td>`
      },
      bfcl: {
        plainName: 'Tools (BFCL)',
        label: 'Tools (BFCL)',
        width: '115px',
        sortKey: 'bfcl',
        title: 'Berkeley Function Calling Leaderboard (Chamada de Ferramentas e MCP).&#10;Como Interpretar: Quanto MAIOR, melhor.&#10;Mede precisão sintática e semântica no disparo de tools.',
        renderCell: (m, idx, isActive, h) => `<td class="td-col-bfcl mono text-center u-nowrap">${h.bfclScoreStr}</td>`
      },
      reasoning: {
        plainName: 'Reasoning (GPQA)',
        label: 'Reasoning',
        width: '115px',
        sortKey: 'reasoning',
        title: 'Raciocínio Lógico e Científico (GPQA Diamond / Hard Math).&#10;Como Interpretar: Quanto MAIOR, melhor.&#10;Avalia deduções complexas e cadeias lógicas profundas.',
        renderCell: (m, idx, isActive, h) => `<td class="td-col-reasoning mono text-center u-nowrap">${h.reasoningScoreStr}</td>`
      },
      design: {
        plainName: 'Design UI/UX',
        label: 'Design UI/UX',
        width: '120px',
        sortKey: 'design',
        title: 'Capacidade de Frontend, Design UI/UX e Estética de Código.&#10;Como Interpretar: Quanto MAIOR, melhor.&#10;Mede refinamento visual, geração CSS/Tailwind, acessibilidade e componentes interativos.',
        renderCell: (m, idx, isActive, h) => `<td class="td-col-design mono text-center u-nowrap">${h.designScoreStr}</td>`
      },
      vision: {
        plainName: 'Visão (VQA)',
        label: 'Visão (VQA)',
        width: '115px',
        sortKey: 'vision',
        title: 'Visão Computacional e Entendimento Multimodal (MMMU / ChartQA / MathVista).&#10;Como Interpretar: Quanto MAIOR, melhor.&#10;Avalia compreensão de prints de tela, diagramas técnicos e dados visuais.',
        renderCell: (m, idx, isActive, h) => `<td class="td-col-vision mono text-center u-nowrap">${h.visionScoreStr}</td>`
      },
      ifeval: {
        plainName: 'Instrução (IFEval)',
        label: 'Instrução',
        width: '115px',
        sortKey: 'ifeval',
        title: 'Fidelidade a Instruções e Restrições de Formato (IFEval).&#10;Como Interpretar: Quanto MAIOR, melhor.&#10;Mede cumprimento estrito de JSON schemas, delimitadores e contagens.',
        renderCell: (m, idx, isActive, h) => `<td class="td-col-ifeval mono text-center u-nowrap">${h.ifevalScoreStr}</td>`
      },
      ttft: {
        plainName: 'Latência (TTFT)',
        label: 'TTFT',
        width: '115px',
        sortKey: 'ttft',
        title: 'Time to First Token (Latência de Resposta Inicial em milissegundos).&#10;Como Interpretar: Quanto MENOR, melhor.&#10;Impacta diretamente a reatividade do diálogo e início do streaming.',
        renderCell: (m, idx, isActive, h) => `<td class="td-col-ttft mono text-center u-nowrap">${h.ttftStr}</td>`
      },
      tps: {
        plainName: 'Throughput (TPS)',
        label: 'TPS',
        width: '110px',
        sortKey: 'tps',
        title: 'Velocidade média em tokens por segundo (Throughput).&#10;Como Interpretar: Quanto MAIOR, melhor.&#10;Indica velocidade de streaming e geração em lote para subagentes.',
        renderCell: (m, idx, isActive, h) => `<td class="td-col-tps mono text-center u-nowrap">${h.tpsStr}</td>`
      },
      ctx: {
        plainName: 'Janela & RULER',
        label: 'Janela & RULER',
        width: '160px',
        sortKey: 'ctx',
        title: 'Capacidade máxima de janela de contexto e retenção Needle-in-a-Haystack / RULER.&#10;Como Interpretar: Quanto MAIOR, melhor.&#10;Exibe o tamanho máximo e a taxa de retenção de fatos no contexto.',
        renderCell: (m, idx, isActive, h) => `<td class="td-col-ctx mono text-center u-nowrap">${h.ctxStr}</td>`
      },
      prov: {
        plainName: 'Provedores',
        label: 'Provedores',
        width: '125px',
        sortKey: 'prov',
        title: 'Provedores com modelo indexado e pronto para consumo via API.&#10;Nous: Disponível com créditos do Nous Portal.&#10;OR: Disponível via API OpenRouter.',
        renderCell: (m, idx, isActive, h) => `<td class="td-col-prov text-center u-nowrap">${h.provBadgesStr}</td>`
      }
    };

    function handleColDragStart(e, key, thEl) {
      draggedColKey = key;
      e.dataTransfer.effectAllowed = 'move';
      e.dataTransfer.setData('text/plain', key);
      const target = thEl || e.currentTarget;
      if (target && target.classList) target.classList.add('col-dragging');
    }

    function handleColDragOver(e) {
      e.preventDefault();
      e.dataTransfer.dropEffect = 'move';
    }

    function handleColDragEnter(e, th) {
      if (draggedColKey && th.getAttribute('data-col-key') !== draggedColKey) {
        th.classList.add('col-drag-target');
      }
    }

    function handleColDragLeave(e, th) {
      th.classList.remove('col-drag-target');
    }

    function handleColDragEnd(e) {
      draggedColKey = null;
      document.querySelectorAll('.col-dragging, .col-drag-target').forEach(el => {
        el.classList.remove('col-dragging', 'col-drag-target');
      });
    }

    function moveColumnOrder(fromKey, targetKey) {
      if (!fromKey || !targetKey || fromKey === targetKey) return;
      const fromIdx = activeColumnOrder.indexOf(fromKey);
      const toIdx = activeColumnOrder.indexOf(targetKey);
      if (fromIdx === -1 || toIdx === -1) return;
      activeColumnOrder.splice(fromIdx, 1);
      activeColumnOrder.splice(toIdx, 0, fromKey);
      try {
        localStorage.setItem('souls_cloud_cols_order_v1', JSON.stringify(activeColumnOrder));
      } catch (err) {}
      renderCloudTableHeader();
      renderCloudRankedTable();
    }
    window.moveColumnOrder = moveColumnOrder;

    function handleColDrop(e, targetKey) {
      e.preventDefault();
      document.querySelectorAll('.col-dragging, .col-drag-target').forEach(el => {
        el.classList.remove('col-dragging', 'col-drag-target');
      });
      if (!draggedColKey || draggedColKey === targetKey) return;
      moveColumnOrder(draggedColKey, targetKey);
      draggedColKey = null;
    }

    function renderCloudTableHeader() {
      const thead = document.getElementById('cloud-ranked-thead');
      if (!thead) return;

      let thCols = activeColumnOrder.map(key => {
        const colDef = cloudColumnDefs[key];
        if (!colDef) return '';
        const isAction = key === 'action' || !colDef.sortKey;
        const isHidden = !isAction && cloudColVisibility[key] === false;
        const hiddenClass = isHidden ? 'col-hidden' : '';

        if (isAction) {
          return `
            <th class="text-center th-col-${key} ${hiddenClass} u-nowrap u-s-d275b3"
                data-col-key="${key}"
                title="${colDef.title}">
              ${colDef.label}
            </th>
          `;
        }

        const isSorted = (currentSortCol === colDef.sortKey);
        const sortIcon = isSorted ? (currentSortAsc ? '▲' : '▼') : '↕';
        const activeSortClass = isSorted ? 'active-sort' : '';

        return `
          <th class="text-center sortable-th th-col-${escapeHtml(key)} th-guide ${activeSortClass} ${hiddenClass} u-nowrap u-s-afa7d1"
              data-col-key="${escapeHtml(key)}"
              data-cloud-action="sort-col"
              data-sort-key="${escapeHtml(colDef.sortKey)}"
              draggable="true"
              title="${colDef.title}&#10;↔ Dica: Arraste para reposicionar esta coluna na tabela.">
            <span class="u-s-c63fe2" title="Arraste para mover">⋮⋮</span>
            ${colDef.label}
            <span class="sort-icon" id="sort-icon-${colDef.sortKey}">${sortIcon}</span>
          </th>
        `;
      }).join('');

      thead.innerHTML = `
        <tr>
          <th class="text-center sortable-th sticky-col-1 th-guide u-s-da4d32" onclick="setTableSort('rank')" title="Posição no ranking filtrado pelo perfil ativo.">
            # <span class="sort-icon" id="sort-icon-rank">↕</span>
          </th>
          <th class="sortable-th sticky-col-2 th-guide u-s-5f5daf" onclick="setTableSort('name')" title="Identificador do modelo, fabricante e capacidades multimodais.">
            Modelo / Identificador <span class="sort-icon" id="sort-icon-name">↕</span>
          </th>
          ${thCols}
        </tr>
      `;
    }

    function syncSortSelectFromTable() {
      const sel = document.getElementById('cloud-sort-select');
      if (!sel) return;
      const map = {
        'score:false': 'score_desc',
        'usage:false': 'usage_desc',
        'newest:false': 'newest_desc',
        'status:true': 'status_asc',
        'roi:false': 'roi_desc',
        'nous_cost:true': 'nous_asc',
        'or_cost:true': 'or_asc',
        'intel:false': 'intel_desc',
        'coding:false': 'coding_desc',
        'bfcl:false': 'bfcl_desc',
        'reasoning:false': 'reasoning_desc',
        'design:false': 'design_desc',
        'vision:false': 'vision_desc',
        'ifeval:false': 'ifeval_desc',
        'ttft:true': 'ttft_asc',
        'tps:false': 'tps_desc',
        'ctx:false': 'ctx_desc'
      };
      const candidate = map[`${currentSortCol}:${currentSortAsc}`];
      if (candidate) sel.value = candidate;
    }

    function handleCloudSort(val) {
      cloudSortOrder = val || 'score_desc';
      cloudTableVisibleLimit = 40;
      if (val === 'score_desc') { currentSortCol = 'score'; currentSortAsc = false; }
      else if (val === 'usage_desc') { currentSortCol = 'usage'; currentSortAsc = false; }
      else if (val === 'newest_desc') { currentSortCol = 'newest'; currentSortAsc = false; }
      else if (val === 'status_asc') { currentSortCol = 'status'; currentSortAsc = true; }
      else if (val === 'roi_desc') { currentSortCol = 'roi'; currentSortAsc = false; }
      else if (val === 'nous_asc') { currentSortCol = 'nous_cost'; currentSortAsc = true; }
      else if (val === 'or_asc') { currentSortCol = 'or_cost'; currentSortAsc = true; }
      else if (val === 'intel_desc') { currentSortCol = 'intel'; currentSortAsc = false; }
      else if (val === 'coding_desc') { currentSortCol = 'coding'; currentSortAsc = false; }
      else if (val === 'bfcl_desc') { currentSortCol = 'bfcl'; currentSortAsc = false; }
      else if (val === 'reasoning_desc') { currentSortCol = 'reasoning'; currentSortAsc = false; }
      else if (val === 'design_desc') { currentSortCol = 'design'; currentSortAsc = false; }
      else if (val === 'vision_desc') { currentSortCol = 'vision'; currentSortAsc = false; }
      else if (val === 'ifeval_desc') { currentSortCol = 'ifeval'; currentSortAsc = false; }
      else if (val === 'ttft_asc') { currentSortCol = 'ttft'; currentSortAsc = true; }
      else if (val === 'tps_desc') { currentSortCol = 'tps'; currentSortAsc = false; }
      else if (val === 'ctx_desc') { currentSortCol = 'ctx'; currentSortAsc = false; }
      updateHeaderSortIcons();
      renderCloudRankedTable();
    }

    function setTableSort(col) {
      if (!col) return;
      cloudTableVisibleLimit = 40;
      if (currentSortCol === col) {
        currentSortAsc = !currentSortAsc;
      } else {
        currentSortCol = col;
        currentSortAsc = (col === 'nous_cost' || col === 'or_cost' || col === 'name' || col === 'rank' || col === 'ttft' || col === 'status');
      }
      updateHeaderSortIcons();
      syncSortSelectFromTable();
      renderCloudRankedTable();
    }

    function updateHeaderSortIcons() {
      const cols = ['rank', 'name', 'status', 'score', 'roi', 'nous_cost', 'or_cost', 'intel', 'coding', 'bfcl', 'reasoning', 'design', 'vision', 'ifeval', 'ttft', 'tps', 'ctx', 'prov'];
      cols.forEach(c => {
        const icon = document.getElementById(`sort-icon-${c}`);
        const th = icon ? icon.closest('th') : null;
        if (icon) {
          if (c === currentSortCol) {
            icon.innerText = currentSortAsc ? '▲' : '▼';
            if (th) th.classList.add('active-sort');
          } else {
            icon.innerText = '↕';
            if (th) th.classList.remove('active-sort');
          }
        }
      });
    }

    async function fetchCloudChampions() {
      const container = document.getElementById('cloud-podium-cards');
      if (container) {
        container.innerHTML = '<div class="u-text-center u-text-muted u-s-8d8b30">Carregando campeões da Cloud Arena...</div>';
      }

      await updateActiveHermesBanner();

      try {
        const res = await fetch('/api/v1/cloud/champions');
        if (res.ok) {
          const data = await res.json();
          cloudChampionsData = data.champions || [];
          renderCloudTableHeader();
          initCloudColumnVisibility();
          await fetchCloudRankedModels(currentProfile);
        }
      } catch (e) {
        if (container) {
          container.innerHTML = '<div class="u-text-center u-text-red u-s-8d8b30">Erro ao carregar Cloud Arena.</div>';
        }
      }
    }

    function selectProfile(profile) {
      const normalized = (profile || 'executive').toLowerCase();
      cloudTableVisibleLimit = 40;
      currentProfile = (normalized === 'orchestrator' || normalized === 'maestro' || normalized === 'brain')
        ? 'executive'
        : normalized;

      document.querySelectorAll('#profile-pill-container .profile-pill').forEach(btn => {
        const dp = (btn.getAttribute('data-profile') || '').toLowerCase();
        btn.classList.toggle('active', dp === currentProfile);
      });

      const descBar = document.getElementById('cloud-profile-description-bar');
      if (descBar) {
        const descMap = {
          executive: uiIcon('crown', 'icon-xs') + ' <strong>Executive / Maestro (Master Brain):</strong> O modelo de fronteira all-around que orquestra o diálogo mestre, planeja cadeias agênticas e toma decisões executivas com raciocínio balanceado.',
          coding: uiIcon('code', 'icon-xs') + ' <strong>Coding / SWE:</strong> Otimizado para engenharia de software, refatoração de código bare-metal, testes automatizados e resolução de problemas complexos.',
          agentic: uiIcon('bot', 'icon-xs') + ' <strong>Agentic / Tools:</strong> Otimizado para chamada de ferramentas (MCP/Tool Calling), planejamento autônomo e orquestração de subagentes.',
          reasoning: uiIcon('brain', 'icon-xs') + ' <strong>Reasoning / Math:</strong> Otimizado para raciocínio analítico profundo, lógica formal, matemática avançada e auditoria minuciosa.',
          fast: uiIcon('zap', 'icon-xs') + ' <strong>Fast / Triage:</strong> Otimizado para altíssima velocidade (TPS), triagem de intenções em milissegundos e processamento em lote com custo irrisório.',
          design: uiIcon('palette', 'icon-xs') + ' <strong>Design / Frontend:</strong> Otimizado para interfaces modernas, arquitetura de componentes frontend, CSS sofisticado e compreensão multimodal.',
          research: uiIcon('microscope', 'icon-xs') + ' <strong>Research / RAG:</strong> Otimizado para síntese profunda em janelas longas (>= 200k tokens), ingestão de repositórios e extração rigorosa sem perda de atenção.',
          security: uiIcon('shield', 'icon-xs') + ' <strong>Security / Audit:</strong> Otimizado para auditoria estática de vulnerabilidades, análise de race conditions, segurança de memória e validação de guardrails.',
          curation: uiIcon('book', 'icon-xs') + ' <strong>Curation / Wiki:</strong> Otimizado para escrita técnica bilingue, aderência estrita a formatos (IFEval) e curadoria do cofre Obsidian.'
        };
        descBar.innerHTML = descMap[currentProfile] || `Perfil cognitivo selecionado: <strong>${currentProfile}</strong>`;
      }

      fetchCloudRankedModels(currentProfile);
    }

    function setCloudProviderFilter(provider) {
      currentCloudProviderFilter = (provider || 'nous').toLowerCase();
      cloudTableVisibleLimit = 40;
      document.querySelectorAll('#cloud-provider-filter-pills .filter-provider-btn').forEach(btn => btn.classList.remove('active'));
      const activeBtn = document.getElementById(`btn-cloud-prov-${currentCloudProviderFilter}`);
      if (activeBtn) activeBtn.classList.add('active');

      renderCloudTable();
      renderCloudRankedTable();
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

    function toggleCloudFavorite(modelId, ev) {
      if (ev) ev.stopPropagation();
      const id = String(modelId || '').trim();
      if (!id) return;
      const favs = getCloudFavoritesSet();
      const added = !favs.has(id);
      if (added) favs.add(id);
      else favs.delete(id);
      try {
        localStorage.setItem('souls.cloud_favorites', JSON.stringify(Array.from(favs)));
      } catch (_) {}
      updateCloudProviderPillCounts();
      renderCloudTable();
      renderCloudRankedTable();
      showToast(added ? `Favorito adicionado: ${id}` : `Removido dos favoritos: ${id}`, 'info');
    }
    window.toggleCloudFavorite = toggleCloudFavorite;

    function getAuthedCloudGatewaySet() {
      const set = new Set();
      const gws = (window.cachedHermesCustoms && Array.isArray(window.cachedHermesCustoms.gateways))
        ? window.cachedHermesCustoms.gateways
        : [];
      gws.forEach((g) => {
        if (g.authenticated && g.id && g.id !== 'custom') set.add(String(g.id).toLowerCase());
      });
      return set;
    }

    function modelMatchesProviderFilter(m, provFilter) {
      if (!provFilter || provFilter === 'all') return true;
      if (provFilter === 'deals') return Boolean(m.is_deal && Number(m.discount_pct || 0) >= 5);
      if (provFilter === 'zdr') return Boolean(m.zdr_available);
      if (provFilter === 'open_weight') return Boolean(m.is_open_weight);
      if (provFilter === 'favorites') return getCloudFavoritesSet().has(m.canonical_id);
      if (provFilter === 'ready') {
        const authed = getAuthedCloudGatewaySet();
        if (authed.size === 0) return Boolean(m.has_nous);
        const gws = Array.isArray(m.available_gateways) ? m.available_gateways : [m.provider];
        return gws.some((g) => authed.has(String(g).toLowerCase()));
      }
      if (provFilter === 'nous') return Boolean(m.has_nous);
      if (provFilter === 'openrouter') return Boolean(m.has_openrouter);
      if (provFilter === 'free') {
        return Boolean(m.is_free || m.is_free_nous || m.is_free_openrouter);
      }
      if (Array.isArray(m.available_gateways)) {
        return m.available_gateways.includes(provFilter);
      }
      return canonicalizeGatewaySlug(m.provider) === provFilter;
    }

    function updateCloudProviderPillCounts() {
      const list = cachedCloudRankedModels || [];
      const setCount = (btnId, iconName, label, count) => {
        const btn = document.getElementById(btnId);
        if (!btn) return;
        const iconCls = btnId === 'btn-cloud-prov-free' || btnId === 'btn-cloud-prov-ready'
          ? 'icon-xs u-text-emerald'
          : ((btnId === 'btn-cloud-prov-favorites' || btnId === 'btn-cloud-prov-deals') ? 'icon-xs u-text-amber' : (btnId === 'btn-cloud-prov-zdr' ? 'icon-xs u-text-cyan' : 'icon-xs'));
        btn.innerHTML = `${uiIcon(iconName, iconCls)} ${label} <span class="u-mono u-text-muted">(${count})</span>`;
      };
      setCount('btn-cloud-prov-nous', 'brain', 'Nous Portal', list.filter(m => modelMatchesProviderFilter(m, 'nous')).length);
      setCount('btn-cloud-prov-deals', 'zap', 'Ofertas', list.filter(m => modelMatchesProviderFilter(m, 'deals')).length);
      setCount('btn-cloud-prov-ready', 'check-circle', 'Prontos', list.filter(m => modelMatchesProviderFilter(m, 'ready')).length);
      setCount('btn-cloud-prov-favorites', 'star', 'Favoritos', list.filter(m => modelMatchesProviderFilter(m, 'favorites')).length);
      setCount('btn-cloud-prov-zdr', 'shield', 'Sem Retenção (ZDR)', list.filter(m => modelMatchesProviderFilter(m, 'zdr')).length);
      setCount('btn-cloud-prov-open_weight', 'code', 'Pesos Abertos', list.filter(m => modelMatchesProviderFilter(m, 'open_weight')).length);
      setCount('btn-cloud-prov-openrouter', 'git-branch', 'OpenRouter', list.filter(m => modelMatchesProviderFilter(m, 'openrouter')).length);
      setCount('btn-cloud-prov-free', 'sparkles', 'Gratuitos ($0)', list.filter(m => modelMatchesProviderFilter(m, 'free')).length);
      setCount('btn-cloud-prov-all', 'globe', 'Todos', list.length);

      const customs = window.cachedHermesCustoms;
      if (customs && Array.isArray(customs.active_gateway_ids)) {
        customs.active_gateway_ids
          .filter(g => g !== 'nous' && g !== 'openrouter' && g !== 'custom')
          .forEach(gwId => {
            const gwMeta = (customs.gateways || []).find(g => g.id === gwId);
            const lbl = gwMeta ? gwMeta.label : humanizeProviderName(gwId);
            setCount(`btn-cloud-prov-${gwId}`, 'plug', escapeHtml(lbl), list.filter(m => modelMatchesProviderFilter(m, gwId)).length);
          });
      }
    }

    function getEffectiveCloudModelMetrics(m, provFilter = currentCloudProviderFilter) {
      const nousVal = (m.has_nous && m.nous_blended !== null && m.nous_blended !== undefined)
        ? Number(m.nous_blended)
        : null;
      const orVal = (m.has_openrouter && m.or_blended !== null && m.or_blended !== undefined)
        ? Number(m.or_blended)
        : null;

      const effScore = Number(m.composite_score || 0);
      const isFree = provFilter === 'nous'
        ? Boolean(m.is_free_nous)
        : (provFilter === 'openrouter'
            ? Boolean(m.is_free_openrouter)
            : Boolean(m.is_free || m.is_free_nous || m.is_free_openrouter));

      let effCost = Number(m.blended_cost ?? nousVal ?? orVal ?? 0);
      if (isFree || provFilter === 'free') {
        effCost = 0.0;
      } else if (provFilter === 'nous' && nousVal !== null) {
        effCost = nousVal;
      } else if (provFilter === 'openrouter' && orVal !== null) {
        effCost = orVal;
      }

      const effRoi = isFree
        ? Number(effScore.toFixed(1))
        : ((provFilter === 'nous' || provFilter === 'openrouter')
            ? (effScore / (1.0 + Math.log(1.0 + Math.max(effCost, 0.001))))
            : Number(m.roi_index || 0));

      let effProvider = m.has_nous ? 'nous' : canonicalizeGatewaySlug(m.provider || 'openrouter');
      if (provFilter === 'nous' && m.has_nous) effProvider = 'nous';
      else if (provFilter === 'openrouter' && m.has_openrouter) effProvider = 'openrouter';
      else if (provFilter && provFilter !== 'all' && provFilter !== 'free'
          && Array.isArray(m.available_gateways) && m.available_gateways.includes(provFilter)) {
        effProvider = provFilter;
      } else if (provFilter === 'free') {
        effProvider = m.has_nous ? 'nous' : (m.has_openrouter ? 'openrouter' : effProvider);
      }

      const intelVal = Number(m.general_elo || m.eval_executive || m.hard_prompts_elo || effScore);
      const codingVal = Number(m.coding_elo || m.eval_coding || (effScore * 0.96));
      const bfclVal = Number(m.bfcl_score || m.eval_agentic || (effScore * 0.92));
      const reasoningVal = Number(m.gpqa_score || m.hard_prompts_elo || m.eval_reasoning || (effScore * 0.95));
      const designVal = Number(m.eval_design || (effScore * 0.94));
      const visionVal = Number(m.vqa_multimodal_score || (m.is_multimodal ? effScore * 0.93 : 0));
      const ifevalVal = Number(m.ifeval_score || (Math.round(((bfclVal * 0.5) + (codingVal * 0.5)) * 10) / 10));
      const ttftVal = (m.ttft_ms && m.ttft_ms > 0) ? Number(m.ttft_ms) : null;
      const tpsVal = (m.throughput_tps && m.throughput_tps > 0) ? Number(m.throughput_tps) : null;
      const ctxVal = Number(m.context_window || 0);
      const usageCalls = Number(m.usage_calls || 0);
      const usageTokens = Number(m.usage_tokens || 0);
      const releasedAt = (m.released_at !== null && m.released_at !== undefined && Number(m.released_at) > 0)
        ? Number(m.released_at)
        : null;
      const isActive = Boolean(
        window.currentHermesMasterModel
        && (m.canonical_id === window.currentHermesMasterModel || window.currentHermesMasterModel.includes(m.canonical_id))
      );

      return {
        isFree,
        nousBlendedVal: nousVal,
        orBlendedVal: orVal,
        effScore,
        effCost,
        effRoi,
        effProvider,
        intelVal,
        codingVal,
        bfclVal,
        reasoningVal,
        designVal,
        visionVal,
        ifevalVal,
        ttftVal,
        tpsVal,
        ctxVal,
        usageCalls,
        usageTokens,
        releasedAt,
        isActive,
        provLabel: humanizeProviderName(effProvider)
      };
    }

    function computeDynamicParetoTags(rawList, targetProf, provFilter = currentCloudProviderFilter) {
      const decorated = (rawList || []).map(m => {
        const eff = getEffectiveCloudModelMetrics(m, provFilter);
        return { ...m, _eff: eff, _dynamicTag: m.pareto_tag || 'Dominated', _statusRank: 4 };
      });

      const verified = decorated.filter(d => d.pareto_tag !== 'Estimated' && d.is_verified !== false);
      let leader = null;
      let bestRoi = null;
      let lowestCost = null;

      if (verified.length > 0) {
        const sortedQuality = [...verified].sort((a, b) => (b._eff.effScore - a._eff.effScore) || (a._eff.effCost - b._eff.effCost));
        leader = (targetProf === 'executive' ? sortedQuality.find(d => d._eff.effScore >= 85.0) : null) || sortedQuality[0];

        const distinctFromLeader = verified.filter(d => d.canonical_id !== leader.canonical_id);
        const roiPool = distinctFromLeader
          .filter(d => d._eff.effScore >= 78.0)
          .sort((a, b) => (b._eff.effRoi - a._eff.effRoi) || (b._eff.effScore - a._eff.effScore));
        bestRoi = roiPool[0] || null;

        const remaining = distinctFromLeader.filter(d => !bestRoi || d.canonical_id !== bestRoi.canonical_id);
        const lowCostPool = remaining
          .filter(d => d._eff.effScore >= 72.0)
          .sort((a, b) => (a._eff.effCost - b._eff.effCost) || (b._eff.effRoi - a._eff.effRoi));
        lowestCost = lowCostPool[0] || remaining[0] || null;
      }

      decorated.forEach(d => {
        if (d.pareto_tag === 'Estimated' || d.is_verified === false) {
          d._dynamicTag = 'Estimated';
          d._statusRank = d._eff.isActive ? 0 : 5;
        } else if (leader && d.canonical_id === leader.canonical_id) {
          d._dynamicTag = 'Leader';
          d._statusRank = d._eff.isActive ? 0 : 1;
        } else if (bestRoi && d.canonical_id === bestRoi.canonical_id) {
          d._dynamicTag = 'BestValue';
          d._statusRank = d._eff.isActive ? 0 : 2;
        } else if (lowestCost && d.canonical_id === lowestCost.canonical_id) {
          d._dynamicTag = 'UltraLowCost';
          d._statusRank = d._eff.isActive ? 0 : 3;
        } else {
          d._dynamicTag = 'Dominated';
          d._statusRank = d._eff.isActive ? 0 : 4;
        }
      });

      return { decoratedList: decorated, podium: { leader, bestRoi, lowestCost } };
    }

    function getFilteredCloudModelsList(includeSearch = true) {
      let list = cachedCloudRankedModels || [];
      if (list.length === 0) return [];

      // 1. Filtrar por Gateway
      list = list.filter(m => modelMatchesProviderFilter(m, currentCloudProviderFilter));

      // 1b. Filtrar por Políticas combináveis (ZDR, Pesos Abertos, Sem Moderação)
      if (activeCloudPolicyFilters && activeCloudPolicyFilters.size > 0) {
        list = list.filter(m => {
          if (activeCloudPolicyFilters.has('zdr') && !m.zdr_available) return false;
          if (activeCloudPolicyFilters.has('open_weight') && !m.is_open_weight) return false;
          if (activeCloudPolicyFilters.has('unmoderated') && m.is_moderated !== false) return false;
          return true;
        });
      }

      // 2. Filtrar por Modalidade Expandida
      if (currentCloudModalityFilter && currentCloudModalityFilter !== 'all') {
        list = list.filter(m => {
          const cidLower = (m.canonical_id || '').toLowerCase();
          const modLower = (m.modality || '').toLowerCase();
          const isVision = Boolean(m.is_multimodal || modLower.includes('vision') || modLower.includes('image'));
          const isImgGen = Boolean(modLower.includes('image_gen') || cidLower.includes('flux') || cidLower.includes('dall-e') || cidLower.includes('midjourney') || cidLower.includes('imagen') || cidLower.includes('janus'));
          const isAudio = Boolean(modLower.includes('audio') || modLower.includes('speech') || modLower.includes('voice') || cidLower.includes('audio') || cidLower.includes('realtime'));
          const isVideo = Boolean(modLower.includes('video') || cidLower.includes('video') || cidLower.includes('sora') || cidLower.includes('wan') || cidLower.includes('kling'));
          const isWorld = Boolean(modLower.includes('world') || cidLower.includes('world') || cidLower.includes('genie') || cidLower.includes('cosmos') || cidLower.includes('oasis') || cidLower.includes('marble'));
          const isDecision = Boolean(modLower.includes('decision') || cidLower.includes('jev') || cidLower.includes('routing'));

          if (currentCloudModalityFilter === 'vision' || currentCloudModalityFilter === 'multimodal') return isVision;
          if (currentCloudModalityFilter === 'image_gen') return isImgGen;
          if (currentCloudModalityFilter === 'audio') return isAudio;
          if (currentCloudModalityFilter === 'video') return isVideo;
          if (currentCloudModalityFilter === 'world') return isWorld;
          if (currentCloudModalityFilter === 'decision') return isDecision;
          if (currentCloudModalityFilter === 'text') return !isVision && !isImgGen && !isAudio && !isVideo && !isWorld;
          return true;
        });
      }

      // 3. Filtrar por Fabricantes (Multi-Select)
      if (selectedManufacturers && selectedManufacturers.size > 0) {
        list = list.filter(m => {
          const dev = (m.developer || '').toLowerCase();
          const slashIdx = (m.canonical_id || '').indexOf('/');
          const brandPrefix = slashIdx !== -1 ? m.canonical_id.substring(0, slashIdx).toLowerCase() : '';
          for (let sm of selectedManufacturers) {
            if (dev.includes(sm) || brandPrefix.includes(sm)) return true;
          }
          return false;
        });
      }

      // 4. Filtrar por Termo de Busca
      if (includeSearch && cloudSearchQuery) {
        list = list.filter(m => {
          const idMatch = (m.canonical_id || '').toLowerCase().includes(cloudSearchQuery);
          const nameMatch = (m.display_name || '').toLowerCase().includes(cloudSearchQuery);
          const humanMatch = humanizeModelName(m.canonical_id, m.display_name).toLowerCase().includes(cloudSearchQuery);
          const provMatch = (m.provider || '').toLowerCase().includes(cloudSearchQuery);
          const devMatch = (m.developer || '').toLowerCase().includes(cloudSearchQuery);
          return idMatch || nameMatch || humanMatch || provMatch || devMatch;
        });
      }

      return list;
    }

    function formatSpotlightShortDate(epochSec) {
      if (!epochSec || Number(epochSec) <= 0) return '';
      try {
        const d = new Date(Number(epochSec) * 1000);
        if (Number.isNaN(d.getTime())) return '';
        return d.toLocaleDateString('pt-BR', { day: '2-digit', month: 'short' }).replace('.', '');
      } catch (_) {
        return '';
      }
    }

    function formatSpotlightPairCost(m) {
      if (m.is_free_nous || m.is_free_openrouter || m.is_free) return '<span class="badge-free-tier">Grátis ($0)</span>';
      const p = m.has_nous && m.nous_prompt_price !== null && m.nous_prompt_price !== undefined
        ? Number(m.nous_prompt_price)
        : (m.has_openrouter && m.or_prompt_price !== null && m.or_prompt_price !== undefined ? Number(m.or_prompt_price) : null);
      const c = m.has_nous && m.nous_completion_price !== null && m.nous_completion_price !== undefined
        ? Number(m.nous_completion_price)
        : (m.has_openrouter && m.or_completion_price !== null && m.or_completion_price !== undefined ? Number(m.or_completion_price) : null);
      if (p === null || c === null) {
        const b = Number(m.blended_cost || 0);
        return b > 0 ? `$${b < 0.01 ? b.toFixed(4) : b.toFixed(2)}/1M` : '--';
      }
      const fp = p < 0.01 && p > 0 ? p.toFixed(3) : p.toFixed(2);
      const fc = c < 0.01 && c > 0 ? c.toFixed(3) : c.toFixed(2);
      return `in $${fp} · out $${fc}/1M`;
    }

    function renderCloudSpotlightStrip() {
      const el = document.getElementById('cloud-spotlight-strip');
      if (!el) return;
      const list = Array.isArray(cachedCloudRankedModels) ? cachedCloudRankedModels : [];
      if (list.length === 0) {
        el.classList.add('is-hidden');
        el.innerHTML = '';
        return;
      }

      const newest = list
        .filter(m => m.released_at && Number(m.released_at) > 0)
        .sort((a, b) => Number(b.released_at) - Number(a.released_at))
        .slice(0, 3);

      const freeNous = list.filter(m => Boolean(m.is_free_nous));
      const freeOther = list.filter(m => !m.is_free_nous && Boolean(m.is_free_openrouter));
      const freeModels = (freeNous.length > 0 ? freeNous : freeOther)
        .sort((a, b) => Number(b.composite_score || 0) - Number(a.composite_score || 0))
        .slice(0, 3);

      const promos = list
        .filter(m => m.is_deal && Number(m.discount_pct || 0) >= 5)
        .sort((a, b) => Number(b.discount_pct || 0) - Number(a.discount_pct || 0))
        .slice(0, 3);

      const groups = [];
      if (newest.length > 0) {
        groups.push({
          title: 'Novos Lançamentos',
          icon: 'sparkles',
          badge: `${newest.length} recentes`,
          cardsHtml: newest.map((m) => {
            const cid = m.canonical_id || '';
            const fname = humanizeModelName(cid, m.display_name);
            const dt = formatSpotlightShortDate(m.released_at);
            return `
              <button type="button" class="cloud-spotlight-card" data-score-xray-id="${escapeHtml(cid)}" title="${escapeHtml(cid)}">
                <div class="cloud-spotlight-card-top">
                  <span class="cloud-spotlight-name">${escapeHtml(fname)}</span>
                  ${dt ? `<span class="cloud-spotlight-meta">${escapeHtml(dt)}</span>` : ''}
                </div>
                <div class="cloud-spotlight-card-sub">${formatSpotlightPairCost(m)}</div>
              </button>
            `;
          }).join('')
        });
      }

      if (freeModels.length > 0) {
        const freeTotal = freeNous.length > 0 ? freeNous.length : freeOther.length;
        const freeSub = freeNous.length > 0 ? 'Nous Portal' : 'OpenRouter';
        groups.push({
          title: `Gratuitos ($0) · ${freeTotal}`,
          icon: 'zap',
          badge: freeSub,
          cardsHtml: freeModels.map((m) => {
            const cid = m.canonical_id || '';
            const fname = humanizeModelName(cid, m.display_name);
            const gwLbl = m.is_free_nous ? 'Nous Portal' : 'OpenRouter';
            return `
              <button type="button" class="cloud-spotlight-card is-free" data-score-xray-id="${escapeHtml(cid)}" title="${escapeHtml(cid)}">
                <div class="cloud-spotlight-card-top">
                  <span class="cloud-spotlight-name">${escapeHtml(fname)}</span>
                  <span class="badge-free-tier">FREE</span>
                </div>
                <div class="cloud-spotlight-card-sub">${escapeHtml(gwLbl)} · Score ${Number(m.composite_score || 0).toFixed(1)}</div>
              </button>
            `;
          }).join('')
        });
      }

      if (promos.length > 0) {
        groups.push({
          title: 'Promoções Ativas',
          icon: 'crown',
          badge: `${list.filter(m => m.is_deal && Number(m.discount_pct || 0) >= 5).length} ofertas`,
          cardsHtml: promos.map((m) => {
            const cid = m.canonical_id || '';
            const fname = humanizeModelName(cid, m.display_name);
            const disc = Math.round(Number(m.discount_pct || 0));
            const origB = Number(m.nous_original_blended || 0);
            const curB = Number(m.nous_blended || m.blended_cost || 0);
            const origTxt = origB > 0 ? `<span class="deal-orig-price">$${origB < 0.01 ? origB.toFixed(4) : origB.toFixed(2)}</span>` : '';
            const curTxt = `$${curB < 0.01 ? curB.toFixed(4) : curB.toFixed(2)}/1M`;
            return `
              <button type="button" class="cloud-spotlight-card is-promo" data-score-xray-id="${escapeHtml(cid)}" title="${escapeHtml(cid)}">
                <div class="cloud-spotlight-card-top">
                  <span class="cloud-spotlight-name">${escapeHtml(fname)}</span>
                  <span class="deal-discount-badge">-${disc}%</span>
                </div>
                <div class="cloud-spotlight-card-sub">${origTxt} <strong>${curTxt}</strong></div>
              </button>
            `;
          }).join('')
        });
      }

      if (groups.length === 0) {
        el.classList.add('is-hidden');
        el.innerHTML = '';
        return;
      }

      el.innerHTML = groups.map((g) => `
        <div class="cloud-spotlight-group">
          <div class="cloud-spotlight-head">
            <span class="cloud-spotlight-title">${uiIcon(g.icon, 'icon-xs')} ${escapeHtml(g.title)}</span>
            <span class="cloud-spotlight-badge">${escapeHtml(g.badge)}</span>
          </div>
          <div class="cloud-spotlight-cards">${g.cardsHtml}</div>
        </div>
      `).join('');
      el.classList.remove('is-hidden');
    }

    function renderCloudTable() {
      renderCloudSpotlightStrip();
      const container = document.getElementById('cloud-podium-cards');
      if (!container) return;
      const targetProf = (currentProfile === 'orchestrator') ? 'executive' : currentProfile;
      const profileReport = cloudChampionsData.find(c => c.profile.toLowerCase() === targetProf);
      const filteredList = getFilteredCloudModelsList(true);

      const sublabel = document.getElementById('cloud-triad-sublabel');
      if (sublabel) {
        let filterParts = [];
        if (currentCloudProviderFilter !== 'all') {
          filterParts.push(currentCloudProviderFilter === 'free'
            ? `${uiIcon('sparkles', 'icon-xs')} Gratuitos ($0)`
            : `${uiIcon('plug', 'icon-xs')} ${humanizeProviderName(currentCloudProviderFilter)}`);
        }
        if (currentCloudModalityFilter !== 'all') {
          filterParts.push(`${uiIcon('eye', 'icon-xs')} ${currentCloudModalityFilter}`);
        }
        if (selectedManufacturers && selectedManufacturers.size > 0) {
          filterParts.push(`${uiIcon('layers', 'icon-xs')} ${selectedManufacturers.size} Fabricante(s)`);
        }
        if (activeCloudPolicyFilters && activeCloudPolicyFilters.size > 0) {
          const pNames = Array.from(activeCloudPolicyFilters).map(p => (p === 'zdr' ? 'ZDR' : (p === 'open_weight' ? 'Pesos Abertos' : 'Sem Moderação')));
          filterParts.push(`${uiIcon('shield', 'icon-xs')} ${pNames.join(' + ')}`);
        }
        const filterStr = filterParts.length > 0 ? ` • Escopo: ${filterParts.join(' | ')}` : '';
        sublabel.innerHTML = `Líderes recalculados dinamicamente para qualidade, melhor ROI e menor custo${filterStr}`;
      }

      let cards = [];
      if (filteredList.length > 0) {
        const { podium } = computeDynamicParetoTags(filteredList, targetProf, currentCloudProviderFilter);
        if (podium.leader) {
          cards.push({
            roleType: 'quality',
            badgeText: 'Máxima Inteligência',
            badgeIcon: 'trophy',
            roleSubtitle: targetProf === 'executive' ? 'Líder Maestro' : 'Líder Filtrado',
            data: podium.leader,
            eff: podium.leader._eff,
            defaultDesc: 'Maior pontuação técnica verificada dentro do gateway e filtros selecionados.'
          });
        }
        if (podium.bestRoi) {
          cards.push({
            roleType: 'value',
            badgeText: 'Melhor Custo-Benefício',
            badgeIcon: 'sparkles',
            roleSubtitle: 'Maior ROI Filtrado',
            data: podium.bestRoi,
            eff: podium.bestRoi._eff,
            defaultDesc: 'Melhor equilíbrio de capacidade cognitiva e economia real por dólar no gateway.'
          });
        }
        if (podium.lowestCost) {
          cards.push({
            roleType: 'lowcost',
            badgeText: 'Ultra Econômico',
            badgeIcon: 'zap',
            roleSubtitle: 'Menor Tarifa Filtrada',
            data: podium.lowestCost,
            eff: podium.lowestCost._eff,
            defaultDesc: 'Opção verificada mais econômica ou gratuita (:free) dentro dos critérios ativos.'
          });
        }
      } else if ((cachedCloudRankedModels || []).length === 0 && profileReport) {
        if (profileReport.quality_leader) cards.push({ roleType: 'quality', badgeText: 'Máxima Inteligência', badgeIcon: 'trophy', roleSubtitle: 'Líder Absoluto', data: profileReport.quality_leader, eff: null, defaultDesc: 'Líder global no perfil.' });
        if (profileReport.best_value) cards.push({ roleType: 'value', badgeText: 'Melhor Custo-Benefício', badgeIcon: 'sparkles', roleSubtitle: 'Melhor ROI', data: profileReport.best_value, eff: null, defaultDesc: 'Melhor equilíbrio custo/inteligência.' });
        if (profileReport.ultra_low_cost) cards.push({ roleType: 'lowcost', badgeText: 'Ultra Econômico', badgeIcon: 'zap', roleSubtitle: 'Menor Tarifa', data: profileReport.ultra_low_cost, eff: null, defaultDesc: 'Menor custo operacional.' });
      }

      if (cards.length === 0) {
        container.innerHTML = `
          <div class="u-text-center u-text-muted u-s-1e3b82">
            Nenhum campeão verificado encontrado para esta combinação de filtros.<br>
            <button type="button" class="btn btn-sm u-mt-2" onclick="resetCloudFilters()">Restaurar Filtros Padrão</button>
          </div>
        `;
        return;
      }

      container.innerHTML = cards.map(c => {
        const m = c.data;
        const eff = c.eff || getEffectiveCloudModelMetrics(m, currentCloudProviderFilter);
        const cid = m.canonical_id || m.display_name || '--';
        const friendlyName = humanizeModelName(cid, m.display_name);
        const provClean = eff.provLabel || humanizeProviderName(m.provider);
        const score = eff.effScore;
        const cost = eff.effCost;
        const costStr = cost === 0 ? '0.00' : (cost < 0.01 ? cost.toFixed(4) : cost.toFixed(2));
        const costHint = eff.isFree || cost === 0 ? 'Grátis (:free)' : (cost < 0.10 ? 'Ultra Baixo Custo' : (cost < 1.00 ? 'Econômico' : (cost < 5.00 ? 'Equilibrado' : 'Fronteira Premium')));
        const roi = eff.effRoi;
        const tpsStr = eff.tpsVal ? eff.tpsVal.toFixed(0) + ' TPS' : '-- TPS';
        const ctxStr = formatContextTokens(eff.ctxVal);
        const isActive = eff.isActive;

        const isFav = getCloudFavoritesSet().has(cid);
        const dealBadge = (m.is_deal && Number(m.discount_pct || 0) >= 5)
          ? `<span class="deal-discount-badge">-${Math.round(Number(m.discount_pct))}%</span>`
          : '';
        const origBlended = Number(m.nous_original_blended || 0);
        const origHint = (m.is_deal && origBlended > 0)
          ? `<span class="deal-orig-price">$${origBlended < 0.01 ? origBlended.toFixed(4) : origBlended.toFixed(2)}</span> `
          : '';
        const zdrBadge = m.zdr_available ? '<span class="cap-tag cap-zdr" title="Zero Data Retention">ZDR</span>' : '';

        return `
          <div class="cloud-champion-card ${c.roleType} ${isActive ? 'active-hermes-card' : ''}">
            <div>
              <div class="champion-card-top">
                <span class="champion-badge ${c.roleType}">${uiIcon(c.badgeIcon, 'icon-xs')} ${c.badgeText}</span>
                <div class="u-d-flex u-items-center u-gap-6p">
                  ${dealBadge}
                  <button type="button" class="cloud-fav-btn ${isFav ? 'is-fav' : ''}" data-cloud-action="toggle-fav" data-model-id="${escapeHtml(cid)}" title="${isFav ? 'Remover dos favoritos' : 'Salvar nos favoritos'}" aria-pressed="${isFav ? 'true' : 'false'}">${isFav ? '★' : '☆'}</button>
                  ${isActive ? '<span class="badge badge-active-hermes">' + uiIcon('check-circle', 'icon-xs') + ' Ativo no Hermes</span>' : ''}
                  <span class="champion-role-tag">${c.roleSubtitle}</span>
                </div>
              </div>

              <div class="champion-card-model">
                <div class="champion-model-brand-row">
                  ${getDevBrandBadge(m.developer, cid)}
                  <span class="champion-provider-pill">${escapeHtml(provClean)}</span>
                  ${zdrBadge}
                </div>
                <div class="champion-model-name" title="${escapeHtml(cid)}">${escapeHtml(friendlyName)}</div>
                <div class="champion-model-id-row">
                  <code class="mono u-s-7ef263">${escapeHtml(cid)}</code>
                  <button class="btn u-text-muted u-pointer u-s-7932db" data-cloud-action="copy-id" data-model-id="${escapeHtml(cid)}" title="Copiar ID do Modelo">
                    ${uiIcon("list", "icon-xs")}
                  </button>
                </div>
              </div>

              <div class="champion-desc">${c.defaultDesc}</div>

              <div class="champion-metrics-grid">
                <div class="champion-metric-box">
                  <div class="metric-label">Pontuação (Score)</div>
                  <div class="metric-value">
                    <button type="button" class="cloud-score-xray-btn is-podium" data-score-xray-id="${escapeHtml(cid)}" title="Abrir Raio-X completo do Score">${score.toFixed(1)}<span class="cloud-score-xray-ico" aria-hidden="true">i</span></button> <span class="metric-sub">/100</span>
                  </div>
                </div>
                <div class="champion-metric-box">
                  <div class="metric-label">Tarifa Blended</div>
                  <div class="metric-value">${origHint}$${costStr} <span class="metric-sub">/1M</span></div>
                  <div class="metric-hint">${m.is_deal ? `Oferta ativa (${dealBadge})` : costHint}</div>
                </div>
                <div class="champion-metric-box">
                  <div class="metric-label">Custo-Benefício (ROI)</div>
                  <div class="metric-value u-text-green">${roi.toFixed(1)}x</div>
                  <div class="metric-hint">Retorno no Gateway</div>
                </div>
                <div class="champion-metric-box">
                  <div class="metric-label">Velocidade & Janela</div>
                  <div class="metric-value">${tpsStr}</div>
                  <div class="metric-hint">${ctxStr} tokens</div>
                </div>
              </div>
            </div>

            <div class="champion-card-footer">
              <button class="btn-apply-champion" data-cloud-action="quick-apply" data-model-id="${escapeHtml(cid)}" data-provider="${escapeHtml(eff.effProvider)}">
                ${uiIcon('zap', 'icon-sm')} ${isActive ? 'Reconfigurar no Hermes' : 'Usar este Modelo no Hermes'}
              </button>
            </div>
          </div>
        `;
      }).join('');
    }

    // 4.1 FETCH RANKING EXPANDIDO DA CLOUD ARENA (ATE 500 MODELOS)
    async function fetchCloudRankedModels(profile) {
      const tbody = document.getElementById('cloud-ranked-tbody');
      if (!tbody) return;

      tbody.innerHTML = '<tr><td class="u-text-center u-text-muted u-s-0acd09" colspan="19">Consultando catálogo da Cloud Arena com benchmarks, latências e tarifas comparadas...</td></tr>';

      try {
        const res = await fetch(`/api/v1/cloud/models?profile=${profile || currentProfile}&limit=500`);
        if (res.ok) {
          const data = await res.json();
          cachedCloudRankedModels = data.models || [];
          initMfgCheckboxes();
          updateCloudProviderPillCounts();
          renderCloudTableHeader();
          renderCloudTable();
          renderCloudRankedTable(cachedCloudRankedModels);
        } else {
          tbody.innerHTML = '<tr><td class="u-text-center u-text-red u-s-f8d354" colspan="19">Falha ao carregar ranking da Cloud Arena.</td></tr>';
        }
      } catch (e) {
        tbody.innerHTML = `<tr><td class="u-text-center u-text-red u-s-f8d354" colspan="19">Erro de rede: ${escapeHtml(e.message)}</td></tr>`;
      }
    }

    function getCloudSortValue(d, col) {
      const e = d._eff;
      if (col === 'rank') return d.rank || 0;
      if (col === 'status') return d._statusRank;
      if (col === 'score') return e.effScore;
      if (col === 'usage') return (e.usageCalls > 0 || e.usageTokens > 0) ? (e.usageCalls * 1e9 + e.usageTokens) : -1;
      if (col === 'newest') return e.releasedAt;
      if (col === 'roi') return e.effRoi;
      if (col === 'intel') return e.intelVal;
      if (col === 'coding') return e.codingVal;
      if (col === 'bfcl') return e.bfclVal;
      if (col === 'reasoning') return e.reasoningVal;
      if (col === 'design') return e.designVal;
      if (col === 'vision') return e.visionVal;
      if (col === 'ifeval') return e.ifevalVal;
      if (col === 'tps') return e.tpsVal !== null ? e.tpsVal : -1;
      if (col === 'ctx') return e.ctxVal;
      if (col === 'nous_cost') return e.nousBlendedVal;
      if (col === 'or_cost') return e.orBlendedVal;
      if (col === 'ttft') return e.ttftVal;
      return e.effScore;
    }

    function renderCloudRankedTable(models) {
      const tbody = document.getElementById('cloud-ranked-tbody');
      if (!tbody) return;

      if (models) {
        cachedCloudRankedModels = models;
      }
      const targetProf = (currentProfile === 'orchestrator') ? 'executive' : currentProfile;
      const filteredRaw = getFilteredCloudModelsList(true);
      const { decoratedList } = computeDynamicParetoTags(filteredRaw, targetProf, currentCloudProviderFilter);

      // Ordenação monotônica 100% consistente com os valores exibidos em cada célula
      const list = [...decoratedList].sort((a, b) => {
        if (currentSortCol === 'name') {
          const nA = humanizeModelName(a.canonical_id, a.display_name).toLowerCase();
          const nB = humanizeModelName(b.canonical_id, b.display_name).toLowerCase();
          return currentSortAsc ? nA.localeCompare(nB) : nB.localeCompare(nA);
        }
        if (currentSortCol === 'prov') {
          return currentSortAsc
            ? a._eff.provLabel.localeCompare(b._eff.provLabel)
            : b._eff.provLabel.localeCompare(a._eff.provLabel);
        }

        const valA = getCloudSortValue(a, currentSortCol);
        const valB = getCloudSortValue(b, currentSortCol);

        // Valores ausentes (null) sempre ficam ao final em custos/latência
        if (valA === null && valB === null) return b._eff.effScore - a._eff.effScore;
        if (valA === null) return 1;
        if (valB === null) return -1;

        const diff = currentSortAsc ? (valA - valB) : (valB - valA);
        if (Math.abs(diff) > 1e-6) return diff;
        return b._eff.effScore - a._eff.effScore;
      });

      const countEl = document.getElementById('cloud-ranked-count');
      if (countEl) {
        const provLabelMap = {
          all: 'Mercado Global',
          deals: 'Em Oferta',
          zdr: 'Sem Retenção (ZDR)',
          open_weight: 'Pesos Abertos',
          favorites: 'Favoritos',
          ready: 'Prontos no Hermes',
          free: 'Gratuitos ($0)'
        };
        const provLabel = provLabelMap[currentCloudProviderFilter] || humanizeProviderName(currentCloudProviderFilter);
        const totalCount = (cachedCloudRankedModels || []).length;
        countEl.innerText = `Exibindo ${list.length} de ${totalCount} modelos homologados (${provLabel})`;
      }

      if (list.length === 0) {
        tbody.innerHTML = `<tr><td class="u-text-center u-text-muted u-s-0acd09" colspan="19">Nenhum modelo encontrado para o filtro selecionado. <button class="btn btn-sm u-ml-2" onclick="resetCloudFilters()">Limpar Filtros</button></td></tr>`;
        return;
      }

      const favSet = getCloudFavoritesSet();
      const visibleRows = list.slice(0, cloudTableVisibleLimit);

      const rowsHtml = visibleRows.map((m, idx) => {
        const eff = m._eff;
        const isTop3 = idx < 3;
        const isActive = eff.isActive;
        const dTag = m._dynamicTag;

        let statusBadge = '';
        if (isActive) {
          statusBadge = '<span class="badge badge-active-hermes">' + uiIcon('check-circle', 'icon-xs') + ' Ativo no Hermes</span>';
        } else if (dTag === 'Leader') {
          statusBadge = '<span class="badge badge-champion" title="Líder de Qualidade no conjunto filtrado">' + uiIcon('crown', 'icon-xs') + ' Líder Qualidade</span>';
        } else if (dTag === 'BestValue') {
          statusBadge = '<span class="badge badge-value" title="Melhor Custo-Benefício (ROI) no conjunto filtrado">' + uiIcon('sparkles', 'icon-xs') + ' Melhor ROI</span>';
        } else if (dTag === 'UltraLowCost') {
          statusBadge = '<span class="badge u-text-emerald u-s-a7da15" title="Ultra Econômico no conjunto filtrado">' + uiIcon('zap', 'icon-xs') + ' Ultra Econômico</span>';
        } else if (dTag === 'Estimated') {
          statusBadge = '<span class="badge badge-alternative" title="Estimado por heurística até publicação de benchmarks auditados">' + uiIcon('clock', 'icon-xs') + ' Estimado</span>';
        } else {
          statusBadge = '<span class="badge badge-alternative" title="Modelo homologado disponível">' + uiIcon('sparkles', 'icon-xs') + ' Homologado</span>';
        }

        const ctxNum = eff.ctxVal;
        let retentionPct = 99.8;
        if (ctxNum >= 1000000) retentionPct = 98.9;
        else if (ctxNum >= 200000) retentionPct = 99.4;
        else if (ctxNum >= 128000) retentionPct = 99.7;
        const ctxStr = `<span class="u-nowrap u-fw-600">${formatContextTokens(ctxNum)}</span> <span class="u-text-emerald u-fw-600 u-nowrap u-s-923ef2">(${retentionPct.toFixed(1)}%)</span>`;

        const intelScoreStr = `<span class="u-fw-600 u-nowrap u-s-aba882" title="Inteligência Geral: ${eff.intelVal.toFixed(1)}">${eff.intelVal.toFixed(1)}</span>`;
        const codingScoreStr = `<span class="u-text-cyan u-fw-600 u-nowrap" title="Coding (SWE): ${eff.codingVal.toFixed(1)}">${eff.codingVal.toFixed(1)}</span>`;
        const bfclScoreStr = `<span class="u-fw-600 u-nowrap u-s-2dc335" title="Tools (BFCL): ${eff.bfclVal.toFixed(1)}">${eff.bfclVal.toFixed(1)}</span>`;
        const reasoningScoreStr = `<span class="u-fw-600 u-nowrap u-s-23cce7" title="Reasoning (GPQA): ${eff.reasoningVal.toFixed(1)}">${eff.reasoningVal.toFixed(1)}</span>`;
        const designScoreStr = `<span class="u-fw-600 u-nowrap u-s-1d1159" title="Design UI/UX: ${eff.designVal.toFixed(1)}">${eff.designVal.toFixed(1)}</span>`;
        const visionScoreStr = eff.visionVal > 0
          ? `<span class="u-fw-600 u-nowrap u-s-358e52" title="Visão (VQA): ${eff.visionVal.toFixed(1)}">${eff.visionVal.toFixed(1)}</span>`
          : '<span class="u-text-muted u-nowrap u-s-dbc8d1">--</span>';
        const ifevalScoreStr = `<span class="u-text-emerald u-fw-600 u-nowrap" title="Instrução (IFEval): ${eff.ifevalVal.toFixed(1)}">${eff.ifevalVal.toFixed(1)}</span>`;

        let ttftStr = '<span class="u-text-muted u-nowrap u-s-dbc8d1">--</span>';
        if (eff.ttftVal !== null) {
          const ttftCls = eff.ttftVal < 400 ? 'u-text-emerald' : (eff.ttftVal < 1000 ? 'u-text-cyan' : 'u-text-amber');
          ttftStr = `<span class="u-fw-600 u-nowrap ${ttftCls}">${eff.ttftVal.toFixed(0)} ms</span>`;
        }
        const tpsStr = eff.tpsVal !== null
          ? `<span class="u-text-main u-fw-600 u-nowrap">${eff.tpsVal.toFixed(0)} TPS</span>`
          : '<span class="u-text-muted u-nowrap u-s-dbc8d1">--</span>';

        const nousVal = eff.nousBlendedVal;
        const orVal = eff.orBlendedVal;
        const bothValid = (nousVal !== null && orVal !== null && nousVal > 0 && orVal > 0);
        const formatCost = (v, isFreeFlag, isCheaper, cls, titlePrefix) => {
          if (v === null) return '<span class="u-text-muted u-nowrap u-s-dbc8d1">--</span>';
          if (v === 0 || isFreeFlag) return '<span class="badge-free-tier">Grátis ($0)</span>';
          const s = v < 0.01 ? '$' + v.toFixed(4) : '$' + v.toFixed(2);
          const star = isCheaper ? '<span class="badge-cheaper" title="Menor tarifa entre gateways">*</span>' : '';
          return `<span class="u-fw-700 u-nowrap ${cls}" title="${titlePrefix}: ${s} / 1M blended">${s}</span>${star}`;
        };
        const baseNousStr = formatCost(nousVal, Boolean(m.is_free_nous), bothValid && nousVal < orVal, 'u-s-59b283', 'Nous Portal');
        const nousOrigNum = Number(m.nous_original_blended || 0);
        const dealSuffix = (m.is_deal && Number(m.discount_pct || 0) >= 5 && !m.is_free_nous)
          ? `<div class="u-d-flex u-items-center u-justify-end u-gap-1 u-mt-1">${nousOrigNum > 0 ? `<span class="deal-orig-price">$${nousOrigNum < 0.01 ? nousOrigNum.toFixed(4) : nousOrigNum.toFixed(2)}</span>` : ''}<span class="deal-discount-badge">-${Math.round(Number(m.discount_pct))}%</span></div>`
          : '';
        const nousCostStr = `<div class="u-d-flex u-flex-col u-items-end">${baseNousStr}${dealSuffix}</div>`;
        const orCostStr = formatCost(orVal, Boolean(m.is_free_openrouter), bothValid && orVal < nousVal, 'u-s-dd4993', 'OpenRouter');

        let provBadges = [];
        if (m.has_nous) provBadges.push('<span class="badge badge-nous">' + uiIcon('brain', 'icon-xs') + ' Nous</span>');
        if (m.has_openrouter) provBadges.push('<span class="badge badge-openrouter">' + uiIcon('git-branch', 'icon-xs') + ' OR</span>');
        if (Array.isArray(m.available_gateways)) {
          m.available_gateways.filter(g => g !== 'nous' && g !== 'openrouter').slice(0, 1).forEach(g => {
            provBadges.push(`<span class="badge u-s-99cb54">${escapeHtml(humanizeProviderName(g))}</span>`);
          });
        }
        const provBadgesStr = `<div class="u-d-flex u-gap-1 u-justify-center u-flex-wrap">${provBadges.join('')}</div>`;

        let capTags = [];
        const cidLower = (m.canonical_id || '').toLowerCase();
        if (eff.usageCalls > 0) capTags.push(`<span class="badge-usage-hot" title="${eff.usageCalls} chamadas registradas no seu Hermes">🔥 ${eff.usageCalls}x usado</span>`);
        if (m.is_deal && Number(m.discount_pct || 0) >= 5) capTags.push(`<span class="deal-discount-badge">-${Math.round(Number(m.discount_pct))}%</span>`);
        if (m.zdr_available) capTags.push('<span class="cap-tag cap-zdr" title="Zero Data Retention">ZDR</span>');
        if (m.is_open_weight) capTags.push('<span class="cap-tag cap-openweight" title="Modelo Open-Weight">Aberto</span>');
        if (eff.isFree) capTags.push('<span class="badge-free-tier">Grátis (:free)</span>');
        if (m.is_multimodal) capTags.push('<span class="cap-tag cap-vision">' + uiIcon('eye', 'icon-xs') + ' Visão</span>');
        if (m.supports_caching) capTags.push('<span class="cap-tag cap-caching">' + uiIcon('zap', 'icon-xs') + ' Cache</span>');
        if (m.supports_tools) capTags.push('<span class="cap-tag cap-tools">' + uiIcon('bot', 'icon-xs') + ' Tools</span>');
        if (m.supports_structured_outputs) capTags.push('<span class="cap-tag cap-schema">' + uiIcon('file-text', 'icon-xs') + ' JSON</span>');

        const helpers = {
          isTop3,
          effScore: eff.effScore,
          effRoi: eff.effRoi,
          effProvider: eff.effProvider,
          statusBadge,
          ctxStr,
          intelScoreStr,
          codingScoreStr,
          bfclScoreStr,
          reasoningScoreStr,
          designScoreStr,
          visionScoreStr,
          ifevalScoreStr,
          ttftStr,
          tpsStr,
          nousCostStr,
          orCostStr,
          provBadgesStr
        };

        const friendlyName = humanizeModelName(m.canonical_id, m.display_name);
        const brandBadge = getDevBrandBadge(m.developer, m.canonical_id);
        const dynamicTds = activeColumnOrder.map(colKey => {
          const colDef = cloudColumnDefs[colKey];
          return colDef ? colDef.renderCell(m, idx, isActive, helpers) : '';
        }).join('');

        return `
          <tr class="${isActive ? 'active-hermes-row' : ''}">
            <td class="sticky-col-1 rank-cell ${isTop3 ? 'top3' : ''} text-center ${isTop3 ? 'u-text-amber u-fw-700' : ''}">#${idx + 1}</td>
            <td class="sticky-col-2">
              <div class="u-d-flex u-items-start u-justify-between u-gap-2 u-w-full u-min-w-0">
                <div class="u-min-w-0 u-flex-1 u-overflow-hidden">
                  <div class="u-d-flex u-items-center u-flex-wrap u-mb-1 u-s-0880e8">
                    ${capTags.join('')}
                  </div>
                  <div class="model-name-title u-d-flex u-items-center u-gap-6p u-fw-600 u-text-white u-overflow-hidden u-s-505f7e" title="${escapeHtml(m.canonical_id)}">
                    ${brandBadge}
                    <span class="u-overflow-hidden u-nowrap u-s-9f3798">${escapeHtml(friendlyName)}</span>
                  </div>
                  <div class="mono u-text-muted u-overflow-hidden u-nowrap u-s-154d96" title="${escapeHtml(m.canonical_id)}">
                    ${escapeHtml(m.canonical_id)}
                  </div>
                </div>
                <div class="u-d-flex u-items-center u-gap-1">
                  <button type="button" class="cloud-fav-btn ${favSet.has(m.canonical_id) ? 'is-fav' : ''}" data-cloud-action="toggle-fav" data-model-id="${escapeHtml(m.canonical_id)}" title="Favoritar modelo (sincronizado com a Tela Início)">${favSet.has(m.canonical_id) ? '★' : '☆'}</button>
                  <button class="btn u-text-muted u-pointer u-shrink-0 u-mt-2p u-s-0385fb" data-cloud-action="copy-id" data-model-id="${escapeHtml(m.canonical_id)}" title="Copiar ID do Modelo">
                    ${uiIcon("list", "icon-xs")}
                  </button>
                </div>
              </div>
            </td>
            ${dynamicTds}
          </tr>
        `;
      }).join('');

      const remainingCount = list.length - visibleRows.length;
      const paginationHtml = remainingCount > 0
        ? `<tr><td class="u-text-center u-p-3" colspan="19"><div class="u-d-flex u-items-center u-justify-center u-gap-3 u-flex-wrap"><span class="u-text-muted u-fs-xs">Mostrando ${visibleRows.length} de ${list.length} modelos</span><button type="button" class="btn btn-sm btn-outline" onclick="showMoreCloudModels(false)">Mostrar mais ${Math.min(60, remainingCount)}</button><button type="button" class="btn btn-sm btn-outline" onclick="showMoreCloudModels(true)">Mostrar todos (${list.length})</button></div></td></tr>`
        : '';

      tbody.innerHTML = rowsHtml + paginationHtml;

      applyColumnVisibility();
    }

    // 5. SINCRONIZAR TARIFAS DA NUVEM
    async function syncCloudArena() {
      const btn = document.getElementById('btn-sync-cloud-arena');
      const originalHtml = btn ? btn.innerHTML : '';
      if (btn) {
        btn.disabled = true;
        btn.innerHTML = '<span class="spin-icon u-d-inline-block u-s-043e24">' + uiIcon('refresh', 'icon-xs') + '</span> Sincronizando...';
      }

      showToast("Sincronizando tarifas do Nous Portal e OpenRouter na nuvem...", "warning");
      try {
        const res = await fetch('/api/v1/cloud/sync?force=true', { method: 'POST' });
        if (res.ok) {
          showToast("Cloud Arena atualizada com sucesso! Tarifas e scores recalculados.", "success");
          await fetchCloudChampions();
          if (typeof renderTriadCards === 'function') renderTriadCards();
        } else {
          showToast(`Falha ao sincronizar Cloud Arena (HTTP ${res.status}).`, "error");
        }
      } catch (e) {
        showToast(`Erro de rede ao sincronizar Cloud Arena: ${e.message}`, "error");
      } finally {
        if (btn) {
          btn.disabled = false;
          btn.innerHTML = originalHtml || `${uiIcon('zap', 'icon-sm')} Sincronizar Tarifas na Nuvem`;
        }
      }
    }

    function closeCloudScoreXrayModal() {
      const modal = document.getElementById('cloud-score-xray-modal');
      if (modal) modal.classList.remove('active');
    }
    window.closeCloudScoreXrayModal = closeCloudScoreXrayModal;

    function formatXrayNumber(val, digits = 1) {
      if (val === null || val === undefined || val === '') return null;
      const num = Number(val);
      if (!Number.isFinite(num) || num <= 0) return null;
      return num.toFixed(digits);
    }

    function openCloudScoreXrayModal(canonicalId) {
      const modal = document.getElementById('cloud-score-xray-modal');
      const bodyEl = document.getElementById('cloud-score-xray-body');
      const titleEl = document.getElementById('cloud-score-xray-title');
      const subEl = document.getElementById('cloud-score-xray-subtitle');
      const applyBtn = document.getElementById('btn-xray-apply-model');
      if (!modal || !bodyEl) return;

      const model = (cachedCloudRankedModels || []).find(item => item.canonical_id === canonicalId);
      if (!model) {
        if (typeof showToast === 'function') showToast('Modelo não encontrado no catálogo ativo.', 'warning');
        return;
      }

      const eff = getEffectiveCloudModelMetrics(model, currentCloudProviderFilter);
      const friendly = humanizeModelName(model.canonical_id, model.display_name);
      if (titleEl) titleEl.textContent = `Raio-X do Score — ${friendly}`;
      if (subEl) subEl.textContent = `${model.canonical_id} · Perfil: ${(currentProfile || 'executive').toUpperCase()}`;

      const fmtPrice = (val) => {
        if (val === null || val === undefined) return 'Não publicado';
        const n = Number(val);
        if (!Number.isFinite(n)) return 'Não publicado';
        if (n === 0) return '$0.00 (Gratuito)';
        return `$${n < 0.01 ? n.toFixed(4) : n.toFixed(2)} / 1M`;
      };

      const isDeal = Boolean(model.is_deal && Number(model.discount_pct || 0) >= 5);
      const dealHtml = isDeal
        ? `<span class="deal-discount-badge">-${Math.round(Number(model.discount_pct))}%</span>`
        : '';
      const origPriceHtml = (isDeal && model.nous_original_blended > 0)
        ? `<span class="deal-orig-price">${escapeHtml(fmtPrice(model.nous_original_blended))}</span> `
        : '';

      const benchmarks = [
        ['Inteligência Geral (ELO)', formatXrayNumber(model.general_elo, 0)],
        ['Engenharia & Código', formatXrayNumber(model.coding_elo || model.eval_coding, 1)],
        ['Uso de Ferramentas (BFCL)', formatXrayNumber(model.bfcl_score || model.eval_agentic, 1)],
        ['Instruções (IFEval)', formatXrayNumber(model.ifeval_score, 1)],
        ['Raciocínio Científico (GPQA)', formatXrayNumber(model.gpqa_score || model.eval_reasoning, 1)],
        ['Hard Prompts (ELO)', formatXrayNumber(model.hard_prompts_elo, 0)],
        ['Visão Multimodal (VQA)', formatXrayNumber(model.vqa_multimodal_score, 1)]
      ];

      const gatewaysList = Array.isArray(model.available_gateways) && model.available_gateways.length > 0
        ? model.available_gateways.map(g => humanizeProviderName(g)).join(', ')
        : humanizeProviderName(eff.effProvider);

      const modPolicy = model.is_moderated === false
        ? 'Sem moderação adicional'
        : (model.is_moderated === true ? 'Moderado na API' : 'Padrão do provedor');

      bodyEl.innerHTML = `
        <div class="cloud-xray-summary-grid">
          <div class="cloud-xray-kpi">
            <span class="cloud-xray-kpi-lbl">Score Composto</span>
            <strong class="cloud-xray-kpi-val u-text-cyan">${eff.effScore.toFixed(1)} / 100</strong>
            <span class="cloud-xray-kpi-sub">ROI: ${eff.effRoi.toFixed(1)}x</span>
          </div>
          <div class="cloud-xray-kpi">
            <span class="cloud-xray-kpi-lbl">Preço Efetivo (Blended)</span>
            <strong class="cloud-xray-kpi-val">${origPriceHtml}${escapeHtml(eff.isFree ? 'Gratuito ($0)' : fmtPrice(eff.effCost))} ${dealHtml}</strong>
            <span class="cloud-xray-kpi-sub">Nous: ${escapeHtml(fmtPrice(eff.nousBlendedVal))} · OR: ${escapeHtml(fmtPrice(eff.orBlendedVal))}</span>
          </div>
          <div class="cloud-xray-kpi">
            <span class="cloud-xray-kpi-lbl">Velocidade &amp; Janela</span>
            <strong class="cloud-xray-kpi-val">${eff.tpsVal ? eff.tpsVal.toFixed(0) + ' TPS' : '-- TPS'}</strong>
            <span class="cloud-xray-kpi-sub">TTFT: ${eff.ttftVal ? eff.ttftVal.toFixed(0) + ' ms' : '--'} · Janela: ${escapeHtml(formatContextTokens(eff.ctxVal))}</span>
          </div>
        </div>

        <div class="cloud-xray-section-title">Composição por Benchmarks Publicados</div>
        <div class="cloud-xray-bench-grid">
          ${benchmarks.map(([lbl, val]) => `
            <div class="cloud-xray-bench-row">
              <span class="cloud-xray-bench-lbl">${escapeHtml(lbl)}</span>
              <strong class="cloud-xray-bench-val ${val === null ? 'is-missing' : ''}">${val === null ? 'Não publicado' : escapeHtml(val)}</strong>
            </div>
          `).join('')}
        </div>

        <div class="cloud-xray-section-title">Privacidade, Pesos &amp; Gateways</div>
        <div class="cloud-xray-policy-grid">
          <div class="cloud-xray-policy-item">
            <span>Zero Data Retention (ZDR)</span>
            <strong>${model.zdr_available ? 'Sim (sem retenção)' : 'Padrão do gateway'}</strong>
          </div>
          <div class="cloud-xray-policy-item">
            <span>Pesos do Modelo</span>
            <strong>${model.is_open_weight ? 'Pesos Abertos' : 'Proprietário / Fechado'}</strong>
          </div>
          <div class="cloud-xray-policy-item">
            <span>Moderação de API</span>
            <strong>${escapeHtml(modPolicy)}</strong>
          </div>
          <div class="cloud-xray-policy-item">
            <span>Gateways Disponíveis</span>
            <strong>${escapeHtml(gatewaysList)}</strong>
          </div>
        </div>
      `;

      if (applyBtn) {
        applyBtn.onclick = () => {
          closeCloudScoreXrayModal();
          openQuickApplyModal(model.canonical_id, eff.effProvider, false);
        };
      }
      modal.classList.add('active');
    }
    window.openCloudScoreXrayModal = openCloudScoreXrayModal;

    if (!window._cloudScoreXrayBound) {
      window._cloudScoreXrayBound = true;
      document.addEventListener('click', (e) => {
        const trigger = e.target.closest('[data-score-xray-id]');
        if (trigger) {
          e.stopPropagation();
          openCloudScoreXrayModal(trigger.getAttribute('data-score-xray-id'));
          return;
        }
        const modal = document.getElementById('cloud-score-xray-modal');
        if (modal && modal.classList.contains('active') && e.target === modal) {
          closeCloudScoreXrayModal();
        }
        if (e.target.closest('#btn-close-cloud-score-xray') || e.target.closest('#btn-xray-cancel')) {
          closeCloudScoreXrayModal();
        }
      });
      document.addEventListener('keydown', (e) => {
        if (e.key === 'Escape') closeCloudScoreXrayModal();
      });
    }

    if (!window._cloudArenaDelegated) {
      window._cloudArenaDelegated = true;
      document.addEventListener('click', (ev) => {
        const target = ev.target && ev.target.closest ? ev.target.closest('[data-cloud-action]') : null;
        if (!target) return;
        const action = target.getAttribute('data-cloud-action');
        if (action === 'provider-filter') {
          setCloudProviderFilter(target.getAttribute('data-provider-id') || 'all');
        } else if (action === 'quick-apply') {
          openQuickApplyModal(
            target.getAttribute('data-model-id') || '',
            target.getAttribute('data-provider') || 'nous',
            false
          );
        } else if (action === 'sort-col') {
          const sortKey = target.getAttribute('data-sort-key');
          if (sortKey && sortKey !== 'null') setTableSort(sortKey);
        } else if (action === 'toggle-fav') {
          toggleCloudFavorite(target.getAttribute('data-model-id') || '', ev);
        } else if (action === 'copy-id') {
          copyCloudModelId(target.getAttribute('data-model-id') || '');
        }
      });
      document.addEventListener('change', (ev) => {
        const target = ev.target && ev.target.closest ? ev.target.closest('[data-cloud-change]') : null;
        if (!target) return;
        if (target.getAttribute('data-cloud-change') === 'toggle-mfg') {
          toggleMfg(target.getAttribute('data-mfg') || '', Boolean(target.checked));
        }
      });
      document.addEventListener('dragstart', (ev) => {
        const th = ev.target && ev.target.closest ? ev.target.closest('th[data-col-key]') : null;
        if (!th) return;
        handleColDragStart(ev, th.getAttribute('data-col-key') || '', th);
      });
      document.addEventListener('dragover', (ev) => {
        const th = ev.target && ev.target.closest ? ev.target.closest('th[data-col-key]') : null;
        if (th) handleColDragOver(ev);
      });
      document.addEventListener('dragenter', (ev) => {
        const th = ev.target && ev.target.closest ? ev.target.closest('th[data-col-key]') : null;
        if (th) handleColDragEnter(ev, th);
      });
      document.addEventListener('dragleave', (ev) => {
        const th = ev.target && ev.target.closest ? ev.target.closest('th[data-col-key]') : null;
        if (th) handleColDragLeave(ev, th);
      });
      document.addEventListener('dragend', (ev) => {
        const th = ev.target && ev.target.closest ? ev.target.closest('th[data-col-key]') : null;
        if (th) handleColDragEnd(ev);
      });
      document.addEventListener('drop', (ev) => {
        const th = ev.target && ev.target.closest ? ev.target.closest('th[data-col-key]') : null;
        if (!th) return;
        handleColDrop(ev, th.getAttribute('data-col-key') || '');
      });
    }

