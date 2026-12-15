    // =========================================================================
    // FROTA & ESTRATÉGIA (WAVE 2B + WAVE 3) — AUXILIARES, FALLBACK, SUBAGENTES & MOA
    // =========================================================================

    let fleetState = {
      profileId: 'default',
      privacyMode: 'standard',
      data: null,
      fallbackDraft: [],
      auxDraft: {},
      delegationBackend: 'default',
      delegationDefaultModel: 'souls/auto-worker',
      delegationDefaultProvider: 'custom',
      previewPayload: null
    };

    function escFleet(val) {
      if (typeof window.escapeHtml === 'function') return window.escapeHtml(val);
      return String(val == null ? '' : val)
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;')
        .replace(/'/g, '&#39;');
    }

    async function loadHermesFleetStrategy(profileOverride = null) {
      const targetProfile = profileOverride || fleetState.profileId || 'default';
      try {
        const res = await fetch(`/api/v1/hermes/fleet?profile=${encodeURIComponent(targetProfile)}`);
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        const data = await res.json();
        fleetState.data = data;
        fleetState.profileId = data.profile_id || targetProfile;
        fleetState.privacyMode = data.privacy_mode || 'standard';
        fleetState.fallbackDraft = Array.isArray(data.fallback_providers)
          ? data.fallback_providers.map((fb) => ({
              provider: fb.provider || 'custom',
              model: fb.model || '',
              base_url: fb.base_url || null,
              api_mode: fb.api_mode || 'chat_completions'
            }))
          : [];
        fleetState.auxDraft = {};
        (data.auxiliary_slots || []).forEach((s) => {
          fleetState.auxDraft[s.slot] = {
            provider: s.provider || 'auto',
            model: s.model || '',
            base_url: s.base_url || null,
            is_inherited: Boolean(s.is_inherited)
          };
        });
        const del = data.delegation || {};
        fleetState.delegationBackend = del.backend || 'default';
        fleetState.delegationDefaultProvider = del.provider || 'custom';
        fleetState.delegationDefaultModel = del.model || 'souls/auto-worker';

        renderFleetHeaderControls(data);
        renderFleetFallbackChain(data);
        renderFleetAuxiliaryGroups(data);
        renderFleetSubagentRouting(data);
        if (typeof window.renderVisualMoaComposer === 'function') {
          window.renderVisualMoaComposer(data);
        }
      } catch (err) {
        const container = document.getElementById('fleet-auxiliary-groups');
        if (container) {
          container.innerHTML = `<div class="u-text-amber">Falha ao carregar frota do Hermes: ${escFleet(err.message)}</div>`;
        }
      }
    }
    window.loadHermesFleetStrategy = loadHermesFleetStrategy;

    function openFleetStrategySubtab(sectionHint = 'overview') {
      if (typeof window.switchLocalSubtab === 'function') {
        window.switchLocalSubtab('fleet');
      }
      setTimeout(() => {
        if (sectionHint === 'btn-home-fleet-fallback') {
          document.getElementById('fleet-fallback-card')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
        } else if (sectionHint === 'btn-home-fleet-workers') {
          document.getElementById('fleet-subagents-card')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
        } else if (sectionHint === 'home-moa-active-badge') {
          document.getElementById('fleet-moa-composer-host')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
        }
      }, 90);
    }
    window.openFleetStrategySubtab = openFleetStrategySubtab;

    function renderFleetHeaderControls(data) {
      const sel = document.getElementById('fleet-profile-select');
      const privacyChk = document.getElementById('fleet-privacy-toggle');
      const privacyPill = document.getElementById('fleet-privacy-badge');
      const mainLbl = document.getElementById('fleet-main-model-label');

      if (sel) {
        const profiles = Array.isArray(data.profiles) && data.profiles.length > 0
          ? data.profiles
          : [{ id: 'default', label: 'Padrão' }];
        sel.innerHTML = profiles.map((p) => {
          const selected = p.id === fleetState.profileId ? 'selected' : '';
          const privTag = p.privacy_mode === 'local_only' ? ' [100% Local]' : '';
          return `<option value="${escFleet(p.id)}" ${selected}>${escFleet((p.label || p.id) + privTag)}</option>`;
        }).join('');
      }
      if (privacyChk) privacyChk.checked = fleetState.privacyMode === 'local_only';
      if (privacyPill) {
        const isLocalOnly = fleetState.privacyMode === 'local_only';
        privacyPill.textContent = isLocalOnly ? 'Cerca Local Ativa (100% Offline)' : 'Padrão (Local + Nuvem)';
        privacyPill.className = `badge ${isLocalOnly ? 'badge-champion' : 'badge-lowcost'}`;
      }
      if (mainLbl) {
        const mm = data.main_model || {};
        mainLbl.textContent = mm.model ? `${mm.model} (${mm.provider || 'nous'})` : '--';
      }
    }

    function renderFleetFallbackChain(data) {
      const list = document.getElementById('fleet-fallback-list');
      const provSel = document.getElementById('fleet-fb-add-provider');
      const modelInp = document.getElementById('fleet-fb-add-model');
      if (!list) return;

      if (provSel) {
        const gws = Array.isArray(data.authenticated_gateways) ? data.authenticated_gateways : [];
        const options = gws.filter((g) => !(fleetState.privacyMode === 'local_only' && g.id !== 'custom'));
        provSel.innerHTML = options.map((g) => `<option value="${escFleet(g.id)}">${escFleet(g.label || g.id)}</option>`).join('');
      }
      if (modelInp && !modelInp.value) {
        const firstLocal = (data.local_models || [])[0];
        if (firstLocal) modelInp.placeholder = `Ex.: ${firstLocal.id}`;
      }

      if (fleetState.fallbackDraft.length === 0) {
        list.innerHTML = '<div class="fleet-empty-hint">Nenhum modelo de reserva configurado. Use <strong>Otimizar Tudo com Arena</strong> ou adicione um GGUF local abaixo para garantir rede de segurança offline.</div>';
        return;
      }

      list.innerHTML = fleetState.fallbackDraft.map((fb, idx) => {
        const isLocal = String(fb.provider || '').toLowerCase() === 'custom' || String(fb.provider || '').toLowerCase() === 'llamacpp';
        return `
          <div class="fleet-fallback-row" data-fb-index="${idx}">
            <div class="fleet-fb-left">
              <span class="fleet-fb-step tabular">#${idx + 1}</span>
              <div>
                <div class="fleet-fb-model mono">${escFleet(fb.model || '--')}</div>
                <div class="fleet-fb-meta">Provedor: <strong>${escFleet(fb.provider || 'custom')}</strong> ${isLocal ? '&bull; <span class="u-text-green">$0 Offline</span>' : ''}</div>
              </div>
            </div>
            <div class="fleet-fb-controls">
              <button type="button" class="btn btn-sm" data-fleet-fb-up="${idx}" ${idx === 0 ? 'disabled' : ''} title="Mover para cima">&uarr;</button>
              <button type="button" class="btn btn-sm" data-fleet-fb-down="${idx}" ${idx === fleetState.fallbackDraft.length - 1 ? 'disabled' : ''} title="Mover para baixo">&darr;</button>
              <button type="button" class="btn btn-sm" data-fleet-fb-del="${idx}" title="Remover">&times;</button>
            </div>
          </div>
        `;
      }).join('');
    }

    function buildSlotChoicesHtml(slotInfo, data) {
      const localModels = Array.isArray(data.local_models) ? data.local_models : [];
      const cur = fleetState.auxDraft[slotInfo.slot] || { provider: 'auto', model: '', is_inherited: true };
      const curVal = cur.is_inherited ? 'auto::' : `${cur.provider}::${cur.model}`;

      const opts = [
        `<option value="auto::" ${curVal === 'auto::' ? 'selected' : ''}>Herda Assistente Padrão (auto)</option>`,
        `<option value="custom::souls/auto-worker" ${curVal === 'custom::souls/auto-worker' ? 'selected' : ''}>Local Auto-Worker ($0 Soberano)</option>`
      ];
      localModels.forEach((lm) => {
        const val = `custom::${lm.id}`;
        opts.push(`<option value="${escFleet(val)}" ${curVal === val ? 'selected' : ''}>Local: ${escFleet(lm.id)} (${escFleet(lm.target)})</option>`);
      });

      if (fleetState.privacyMode !== 'local_only') {
        const recVal = `${slotInfo.recommended_provider}::${slotInfo.recommended_model}`;
        if (slotInfo.recommended_provider !== 'auto' && slotInfo.recommended_provider !== 'custom') {
          opts.push(`<option value="${escFleet(recVal)}" ${curVal === recVal ? 'selected' : ''}>Sugerido (${escFleet(slotInfo.recommended_provider)}): ${escFleet(slotInfo.recommended_model)}</option>`);
        }
        if (curVal !== 'auto::' && !opts.some((o) => o.includes(`value="${escFleet(curVal)}"`))) {
          opts.push(`<option value="${escFleet(curVal)}" selected>Atual (${escFleet(cur.provider)}): ${escFleet(cur.model)}</option>`);
        }
      } else if (curVal !== 'auto::' && cur.provider === 'custom' && !opts.some((o) => o.includes(`value="${escFleet(curVal)}"`))) {
        opts.push(`<option value="${escFleet(curVal)}" selected>Atual (Local): ${escFleet(cur.model)}</option>`);
      }

      return opts.join('');
    }

    function renderFleetAuxiliaryGroups(data) {
      const container = document.getElementById('fleet-auxiliary-groups');
      if (!container) return;
      const slots = Array.isArray(data.auxiliary_slots) ? data.auxiliary_slots : [];
      const groupOrder = [
        { key: 'Olhos & Voz', desc: 'Leitura visual e conversa falada com baixa latência' },
        { key: 'Memória & Contexto', desc: 'Títulos e resumos em rajada — mantidos em $0 no PC para evitar erro 429' },
        { key: 'Automação & Tarefas', desc: 'Ferramentas MCP, aprovações e decomposição de trabalho' },
        { key: 'Qualidade & Curadoria', desc: 'Revisão crítica e melhoria contínua de habilidades' }
      ];

      container.innerHTML = groupOrder.map((grp) => {
        const items = slots.filter((s) => s.group === grp.key);
        if (items.length === 0) return '';
        const rowsHtml = items.map((s) => `
          <div class="fleet-aux-row">
            <div class="fleet-aux-info">
              <div class="fleet-aux-title-row">
                <strong>${escFleet(s.human_label)}</strong>
                <span class="fleet-reason-badge" title="${escFleet(s.reason_detail)}">${escFleet(s.reason_badge)}</span>
                ${s.is_high_frequency_burst ? '<span class="fleet-burst-tag" title="Chamado frequentemente em segundo plano">Alta frequência</span>' : ''}
              </div>
              <div class="fleet-aux-why">${escFleet(s.reason_detail)}</div>
            </div>
            <div class="fleet-aux-select-wrap">
              <select class="setting-input fleet-aux-select" data-fleet-aux-slot="${escFleet(s.slot)}" aria-label="${escFleet(s.human_label)}">
                ${buildSlotChoicesHtml(s, data)}
              </select>
            </div>
          </div>
        `).join('');

        return `
          <div class="fleet-aux-group-card">
            <div class="fleet-aux-group-head">
              <h4>${escFleet(grp.key)}</h4>
              <span class="home-section-sub">${escFleet(grp.desc)}</span>
            </div>
            <div class="fleet-aux-list">${rowsHtml}</div>
          </div>
        `;
      }).join('');
    }

    function renderFleetSubagentRouting(data) {
      const routesEl = document.getElementById('fleet-subagent-routes-list');
      const modeRadios = document.querySelectorAll('input[name="fleet-delegation-backend"]');
      modeRadios.forEach((r) => {
        r.checked = r.value === fleetState.delegationBackend;
      });
      if (!routesEl) return;

      const existingOpts = (data.delegation && Array.isArray(data.delegation.model_map_options) && data.delegation.model_map_options.length > 0)
        ? data.delegation.model_map_options
        : null;
      const recRoutes = Array.isArray(data.recommended_subagent_routes) ? data.recommended_subagent_routes : [];
      const rows = existingOpts
        ? existingOpts.map((o) => ({
            alias: o.alias,
            human_purpose: o.alias,
            provider: o.provider,
            model: o.model,
            description: o.description || 'Rota configurada no Hermes',
            reason_badge: o.model === 'souls/auto-worker' ? 'Via B Soberana' : 'Ativa no Hermes'
          }))
        : recRoutes;

      routesEl.innerHTML = rows.map((rt) => `
        <div class="fleet-route-card">
          <div class="fleet-route-top">
            <span class="fleet-route-alias mono">${escFleet(rt.alias)}</span>
            <span class="fleet-reason-badge">${escFleet(rt.reason_badge || rt.provider)}</span>
          </div>
          <div class="fleet-route-model mono">${escFleet(rt.provider)} / ${escFleet(rt.model)}</div>
          <div class="home-section-sub">${escFleet(rt.description || '')}</div>
        </div>
      `).join('');
    }

    function closeFleetOptimizeModal() {
      const modal = document.getElementById('fleet-optimize-modal');
      if (modal) modal.classList.remove('active');
    }

    async function openFleetOptimizePreviewModal() {
      const modal = document.getElementById('fleet-optimize-modal');
      const body = document.getElementById('fleet-optimize-diff-list');
      const profList = document.getElementById('fleet-optimize-profiles-list');
      if (!modal || !body) return;

      modal.classList.add('active');
      body.innerHTML = '<div class="home-section-sub">Consultando Arena Local e Cloud Arena para montar o plano ótimo...</div>';

      try {
        const res = await fetch('/api/v1/hermes/fleet/optimize-preview', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            profile: fleetState.profileId,
            privacy_mode: fleetState.privacyMode
          })
        });
        const data = await res.json();
        if (!res.ok || data.status !== 'success') throw new Error(data.message || `HTTP ${res.status}`);
        fleetState.previewPayload = data;

        const diffs = Array.isArray(data.diff) ? data.diff : [];
        body.innerHTML = diffs.map((d) => `
          <div class="fleet-diff-row ${d.changed ? 'is-changed' : ''}">
            <div class="fleet-diff-head">
              <strong>${escFleet(d.human_label)}</strong>
              <span class="fleet-reason-badge">${escFleet(d.reason_badge)}</span>
            </div>
            <div class="fleet-diff-transition mono">
              <span class="fleet-diff-before">${escFleet(d.before)}</span>
              <span>&rarr;</span>
              <span class="fleet-diff-after">${escFleet(d.after)}</span>
            </div>
            <div class="home-section-sub">${escFleet(d.reason_detail)}</div>
          </div>
        `).join('');

        if (profList) {
          const profiles = (fleetState.data && Array.isArray(fleetState.data.profiles)) ? fleetState.data.profiles : [{ id: fleetState.profileId, label: fleetState.profileId }];
          profList.innerHTML = profiles.map((p) => `
            <label class="fleet-profile-chk">
              <input type="checkbox" data-fleet-apply-profile="${escFleet(p.id)}" ${p.id === fleetState.profileId ? 'checked' : ''} />
              <span>${escFleet(p.label || p.id)}${p.privacy_mode === 'local_only' ? ' (Cerca Local)' : ''}</span>
            </label>
          `).join('');
        }
      } catch (err) {
        body.innerHTML = `<div class="u-text-amber">Falha ao gerar preview de otimização: ${escFleet(err.message)}</div>`;
      }
    }

    async function applyFleetMutations(payload) {
      const res = await fetch('/api/v1/hermes/fleet/apply', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload)
      });
      const data = await res.json();
      if (!res.ok || data.status !== 'success') {
        throw new Error(data.message || `HTTP ${res.status}`);
      }
      if (typeof window.showToast === 'function') {
        window.showToast(data.message || 'Frota atualizada no Hermes!', 'success');
      }
      await loadHermesFleetStrategy(fleetState.profileId);
      if (typeof window.fetchTelemetry === 'function') await window.fetchTelemetry(true);
    }

    function initFleetStrategySurface() {
      const panel = document.getElementById('panel-local-fleet');
      if (!panel) return;

      const profSel = document.getElementById('fleet-profile-select');
      if (profSel) {
        profSel.addEventListener('change', (e) => {
          loadHermesFleetStrategy(e.target.value);
        });
      }

      const privChk = document.getElementById('fleet-privacy-toggle');
      if (privChk) {
        privChk.addEventListener('change', async (e) => {
          const mode = e.target.checked ? 'local_only' : 'standard';
          try {
            const res = await fetch('/api/v1/hermes/profile-privacy', {
              method: 'POST',
              headers: { 'Content-Type': 'application/json' },
              body: JSON.stringify({ profile_id: fleetState.profileId, privacy_mode: mode })
            });
            const data = await res.json();
            if (!res.ok || data.status !== 'success') throw new Error(data.message || `HTTP ${res.status}`);
            if (typeof window.showToast === 'function') window.showToast(data.message, 'success');
            await loadHermesFleetStrategy(fleetState.profileId);
          } catch (err) {
            if (typeof window.showToast === 'function') window.showToast(err.message, 'error');
            e.target.checked = fleetState.privacyMode === 'local_only';
          }
        });
      }

      const optBtn = document.getElementById('btn-fleet-optimize-1click');
      if (optBtn) optBtn.addEventListener('click', openFleetOptimizePreviewModal);

      const closeOptBtn = document.getElementById('btn-close-fleet-optimize-modal');
      const cancelOptBtn = document.getElementById('btn-fleet-optimize-cancel');
      const confirmOptBtn = document.getElementById('btn-fleet-optimize-confirm');
      const optModal = document.getElementById('fleet-optimize-modal');
      if (closeOptBtn) closeOptBtn.addEventListener('click', closeFleetOptimizeModal);
      if (cancelOptBtn) cancelOptBtn.addEventListener('click', closeFleetOptimizeModal);
      if (optModal) {
        optModal.addEventListener('click', (e) => {
          if (e.target === optModal) closeFleetOptimizeModal();
        });
      }
      if (confirmOptBtn) {
        confirmOptBtn.addEventListener('click', async () => {
          if (!fleetState.previewPayload || !fleetState.previewPayload.mutations) return;
          const profChecks = Array.from(document.querySelectorAll('#fleet-optimize-profiles-list input[data-fleet-apply-profile]:checked'))
            .map((el) => el.getAttribute('data-fleet-apply-profile'))
            .filter(Boolean);
          const targets = profChecks.length > 0 ? profChecks : [fleetState.profileId];
          confirmOptBtn.disabled = true;
          try {
            await applyFleetMutations({
              profiles: targets,
              ...fleetState.previewPayload.mutations
            });
            closeFleetOptimizeModal();
          } catch (err) {
            if (typeof window.showToast === 'function') window.showToast(err.message, 'error');
          } finally {
            confirmOptBtn.disabled = false;
          }
        });
      }

      panel.addEventListener('click', async (e) => {
        const upBtn = e.target.closest('[data-fleet-fb-up]');
        if (upBtn) {
          const idx = Number(upBtn.getAttribute('data-fleet-fb-up'));
          if (idx > 0 && idx < fleetState.fallbackDraft.length) {
            const tmp = fleetState.fallbackDraft[idx - 1];
            fleetState.fallbackDraft[idx - 1] = fleetState.fallbackDraft[idx];
            fleetState.fallbackDraft[idx] = tmp;
            renderFleetFallbackChain(fleetState.data || {});
          }
          return;
        }
        const downBtn = e.target.closest('[data-fleet-fb-down]');
        if (downBtn) {
          const idx = Number(downBtn.getAttribute('data-fleet-fb-down'));
          if (idx >= 0 && idx + 1 < fleetState.fallbackDraft.length) {
            const tmp = fleetState.fallbackDraft[idx + 1];
            fleetState.fallbackDraft[idx + 1] = fleetState.fallbackDraft[idx];
            fleetState.fallbackDraft[idx] = tmp;
            renderFleetFallbackChain(fleetState.data || {});
          }
          return;
        }
        const delBtn = e.target.closest('[data-fleet-fb-del]');
        if (delBtn) {
          const idx = Number(delBtn.getAttribute('data-fleet-fb-del'));
          fleetState.fallbackDraft.splice(idx, 1);
          renderFleetFallbackChain(fleetState.data || {});
          return;
        }
        if (e.target.closest('#btn-fleet-fb-add')) {
          const prov = document.getElementById('fleet-fb-add-provider')?.value || 'custom';
          const model = (document.getElementById('fleet-fb-add-model')?.value || '').trim();
          if (!model) {
            if (typeof window.showToast === 'function') window.showToast('Informe o ID do modelo para adicionar ao Plano B.', 'warning');
            return;
          }
          fleetState.fallbackDraft.push({
            provider: prov,
            model,
            base_url: prov === 'custom' ? 'http://127.0.0.1:9123/v1' : null,
            api_mode: 'chat_completions'
          });
          const inp = document.getElementById('fleet-fb-add-model');
          if (inp) inp.value = '';
          renderFleetFallbackChain(fleetState.data || {});
          return;
        }
        if (e.target.closest('#btn-fleet-save-fallback')) {
          try {
            await applyFleetMutations({
              profiles: [fleetState.profileId],
              fallback_providers: fleetState.fallbackDraft
            });
          } catch (err) {
            if (typeof window.showToast === 'function') window.showToast(err.message, 'error');
          }
          return;
        }
        if (e.target.closest('#btn-fleet-test-fallback')) {
          const outEl = document.getElementById('fleet-fallback-test-result');
          if (outEl) {
            outEl.classList.remove('is-hidden');
            outEl.textContent = 'Testando cadeia de fallback...';
          }
          try {
            const res = await fetch('/api/v1/hermes/fleet/test-fallback', {
              method: 'POST',
              headers: { 'Content-Type': 'application/json' },
              body: JSON.stringify({ profile: fleetState.profileId, fallback_providers: fleetState.fallbackDraft })
            });
            const data = await res.json();
            if (outEl) {
              const items = Array.isArray(data.results) ? data.results : [];
              outEl.innerHTML = items.length === 0
                ? 'Nenhum degrau na cadeia.'
                : items.map((r) => `<div><strong>#${r.step} ${escFleet(r.provider)} / ${escFleet(r.model)}</strong> &mdash; ${escFleet(r.detail)}</div>`).join('');
            }
          } catch (err) {
            if (outEl) outEl.textContent = 'Falha ao testar cadeia: ' + err.message;
          }
          return;
        }
        if (e.target.closest('#btn-fleet-save-aux')) {
          const auxUpdates = {};
          panel.querySelectorAll('.fleet-aux-select').forEach((sel) => {
            const slot = sel.getAttribute('data-fleet-aux-slot');
            if (!slot) return;
            const [prov, ...rest] = String(sel.value || 'auto::').split('::');
            const model = rest.join('::');
            if (prov === 'auto' || !model) {
              auxUpdates[slot] = null;
            } else {
              auxUpdates[slot] = {
                provider: prov,
                model,
                base_url: prov === 'custom' ? 'http://127.0.0.1:9123/v1' : null,
                api_mode: 'chat_completions'
              };
            }
          });
          try {
            await applyFleetMutations({
              profiles: [fleetState.profileId],
              auxiliary_updates: auxUpdates
            });
          } catch (err) {
            if (typeof window.showToast === 'function') window.showToast(err.message, 'error');
          }
          return;
        }
        if (e.target.closest('#btn-fleet-save-subagents')) {
          const chosen = panel.querySelector('input[name="fleet-delegation-backend"]:checked')?.value || 'model_map';
          const routes = (fleetState.data && Array.isArray(fleetState.data.recommended_subagent_routes))
            ? fleetState.data.recommended_subagent_routes.map((rt) => ({
                alias: rt.alias,
                provider: rt.provider,
                model: rt.model,
                base_url: rt.base_url || null,
                description: rt.description || null
              }))
            : null;
          try {
            await applyFleetMutations({
              profiles: [fleetState.profileId],
              delegation_backend: chosen,
              delegation_default: {
                provider: 'custom',
                model: 'souls/auto-worker',
                base_url: 'http://127.0.0.1:9123/v1',
                api_mode: 'chat_completions'
              },
              delegation_model_map: chosen === 'model_map' ? routes : null
            });
          } catch (err) {
            if (typeof window.showToast === 'function') window.showToast(err.message, 'error');
          }
        }
      });
    }

    // =========================================================================
    // COMPOSITOR VISUAL DE CONSELHO DE AGENTES (MOA — WAVE 3)
    // =========================================================================
    let moaComposerState = {
      presets: [],
      activePreset: null,
      selectedName: 'self_moa_fast',
      archetype: 'full_local',
      localMode: 'self_moa',
      aggProvider: 'nous',
      aggModel: 'deepseek/deepseek-chat',
      makeActive: true
    };

    async function renderVisualMoaComposer(fleetData) {
      const host = document.getElementById('fleet-moa-composer-host');
      if (!host) return;
      try {
        const res = await fetch(`/api/v1/hermes/moa?profile=${encodeURIComponent(fleetState.profileId)}`);
        const moaData = res.ok ? await res.json() : {};
        moaComposerState.presets = Array.isArray(moaData.presets) ? moaData.presets : [];
        moaComposerState.activePreset = moaData.active_preset || fleetData?.moa_active_preset || null;
      } catch (_) {}

      const current = moaComposerState.presets.find((p) => p.name === moaComposerState.selectedName)
        || moaComposerState.presets[0]
        || {
          name: 'self_moa_fast',
          label: 'Relâmpago Self-MoA (0-Swap GPU)',
          archetype: 'full_local',
          local_mode: 'self_moa',
          enabled: true,
          advisors: [],
          aggregator_provider: 'custom',
          aggregator_model: 'souls/auto-worker'
        };

      moaComposerState.archetype = current.archetype || 'full_local';
      moaComposerState.localMode = current.local_mode || 'self_moa';
      moaComposerState.aggProvider = (current.aggregator_provider && current.aggregator_provider !== 'custom')
        ? current.aggregator_provider
        : 'nous';
      moaComposerState.aggModel = (current.aggregator_model && !String(current.aggregator_model).startsWith('souls/'))
        ? current.aggregator_model
        : (fleetData?.main_model?.model || 'deepseek/deepseek-chat');

      const localDisabled = fleetState.privacyMode === 'local_only';
      const presetsHtml = moaComposerState.presets.map((p) => {
        const isSel = p.name === current.name;
        const isActive = p.name === moaComposerState.activePreset;
        const archBadge = p.archetype === 'hybrid' ? 'Híbrido' : (p.archetype === 'full_cloud' ? 'Cloud' : 'Local $0');
        return `
          <div class="moa-preset-card ${isSel ? 'is-selected' : ''}" data-moa-select="${escFleet(p.name)}">
            <div class="moa-preset-top">
              <strong>${escFleet(p.label || p.name)}</strong>
              <div class="u-d-flex u-gap-1">
                <span class="fleet-reason-badge">${escFleet(archBadge)}</span>
                ${isActive ? '<span class="fleet-burst-tag">Padrão ativo</span>' : ''}
              </div>
            </div>
            <div class="home-section-sub mono">souls/moa:${escFleet(p.name)}</div>
          </div>
        `;
      }).join('');

      const gws = Array.isArray(fleetData?.authenticated_gateways) ? fleetData.authenticated_gateways : [];
      const cloudGws = gws.filter((g) => g.id !== 'custom');
      const aggProvOpts = cloudGws.length > 0
        ? cloudGws.map((g) => `<option value="${escFleet(g.id)}" ${g.id === moaComposerState.aggProvider ? 'selected' : ''}>${escFleet(g.label || g.id)}</option>`).join('')
        : '<option value="nous">Nous Portal</option><option value="openrouter">OpenRouter</option><option value="gemini">Google AI Studio</option>';

      host.innerHTML = `
        <div class="card" id="fleet-moa-card">
          <div class="card-header">
            <div class="card-title">
              <div class="card-icon icon-purple"><svg class="ui-icon icon-md" aria-hidden="true"><use href="#icon-users"></use></svg></div>
              <div>
                <span>Conselho de Agentes (Mixture of Agents &mdash; MoA)</span>
                <div class="home-section-sub">Combine m&uacute;ltiplas perspectivas no seu PC (0-Swap sem estourar VRAM) ou integre um agregador em nuvem direto no Hermes.</div>
              </div>
            </div>
            <button type="button" class="btn btn-sm btn-cyan" id="btn-moa-save-sync">Salvar &amp; Sincronizar Conselho</button>
          </div>

          <div class="moa-presets-strip" id="moa-presets-strip">${presetsHtml}</div>

          <div class="moa-archetypes-grid">
            <label class="moa-arch-card ${moaComposerState.archetype === 'full_local' ? 'is-active' : ''}">
              <input type="radio" name="moa-archetype" value="full_local" ${moaComposerState.archetype === 'full_local' ? 'checked' : ''} />
              <div>
                <strong>Conselho Local ($0 Privado)</strong>
                <div class="home-section-sub">Exp&otilde;e <span class="mono">souls/moa:${escFleet(current.name)}</span> em :9123/v1 sob trava WDDM.</div>
              </div>
            </label>
            <label class="moa-arch-card ${moaComposerState.archetype === 'hybrid' ? 'is-active' : ''} ${localDisabled ? 'is-disabled' : ''}">
              <input type="radio" name="moa-archetype" value="hybrid" ${moaComposerState.archetype === 'hybrid' ? 'checked' : ''} ${localDisabled ? 'disabled' : ''} />
              <div>
                <strong>Conselho H&iacute;brido (Refs $0 + Agregador Direto)</strong>
                <div class="home-section-sub">Conselheiros locais em :9123 + agregador direto no provedor cloud (zero proxy L7).</div>
              </div>
            </label>
            <label class="moa-arch-card ${moaComposerState.archetype === 'full_cloud' ? 'is-active' : ''} ${localDisabled ? 'is-disabled' : ''}">
              <input type="radio" name="moa-archetype" value="full_cloud" ${moaComposerState.archetype === 'full_cloud' ? 'checked' : ''} ${localDisabled ? 'disabled' : ''} />
              <div>
                <strong>Conselho Cloud (Nativo Hermes)</strong>
                <div class="home-section-sub">Grava preset nativo em <span class="mono">moa.presets</span> s&oacute; com provedores conectados.</div>
              </div>
            </label>
          </div>

          <div class="moa-editor-grid">
            <div>
              <label class="modal-label" for="moa-preset-name-input">Identificador do Conselho</label>
              <input type="text" id="moa-preset-name-input" class="setting-input u-w-full" value="${escFleet(current.name)}" />
            </div>
            <div>
              <label class="modal-label" for="moa-preset-label-input">Nome Humano</label>
              <input type="text" id="moa-preset-label-input" class="setting-input u-w-full" value="${escFleet(current.label || current.name)}" />
            </div>
            <div class="${moaComposerState.archetype !== 'full_local' ? 'is-hidden' : ''}" id="moa-local-mode-wrap">
              <label class="modal-label" for="moa-local-mode-select">Estrat&eacute;gia de Sil&iacute;cio Local</label>
              <select id="moa-local-mode-select" class="setting-input u-w-full">
                <option value="self_moa" ${moaComposerState.localMode === 'self_moa' ? 'selected' : ''}>Self-MoA Rel&acirc;mpago (0-Swap &bull; Recomendado)</option>
                <option value="dual_silicon" ${moaComposerState.localMode === 'dual_silicon' ? 'selected' : ''}>Dual-Silicon (GPU + CPU AVX2 &bull; 0-Swap)</option>
                <option value="sequential" ${moaComposerState.localMode === 'sequential' ? 'selected' : ''}>Conselho Profundo (Multi-Modelo Sequencial)</option>
              </select>
            </div>
            <div class="${moaComposerState.archetype === 'full_local' ? 'is-hidden' : ''}" id="moa-cloud-agg-wrap">
              <label class="modal-label" for="moa-agg-provider-select">Agregador Cloud Direto</label>
              <div class="u-d-flex u-gap-2">
                <select id="moa-agg-provider-select" class="setting-input">${aggProvOpts}</select>
                <input type="text" id="moa-agg-model-input" class="setting-input u-flex-1" value="${escFleet(moaComposerState.aggModel)}" placeholder="deepseek/deepseek-chat" />
              </div>
            </div>
          </div>

          <div class="moa-composer-foot">
            <label class="fleet-privacy-switch">
              <input type="checkbox" id="moa-make-active-chk" ${moaComposerState.makeActive ? 'checked' : ''} />
              <span>Ativar como Conselho padr&atilde;o no Hermes</span>
            </label>
            <button type="button" class="btn btn-sm" id="btn-moa-delete-preset" data-moa-delete="${escFleet(current.name)}">Excluir Preset</button>
          </div>
        </div>
      `;
    }
    window.renderVisualMoaComposer = renderVisualMoaComposer;

    async function handleMoaHostAction(e) {
      const host = document.getElementById('fleet-moa-composer-host');
      if (!host) return;

      const card = e.target.closest('[data-moa-select]');
      if (card) {
        moaComposerState.selectedName = card.getAttribute('data-moa-select') || 'self_moa_fast';
        renderVisualMoaComposer(fleetState.data || {});
        return;
      }

      if (e.target.closest('#btn-moa-save-sync')) {
        const name = (document.getElementById('moa-preset-name-input')?.value || '').trim();
        const label = (document.getElementById('moa-preset-label-input')?.value || '').trim() || name;
        const archetype = host.querySelector('input[name="moa-archetype"]:checked')?.value || 'full_local';
        const localMode = document.getElementById('moa-local-mode-select')?.value || 'self_moa';
        const aggProv = document.getElementById('moa-agg-provider-select')?.value || 'nous';
        const aggModel = (document.getElementById('moa-agg-model-input')?.value || 'deepseek/deepseek-chat').trim();
        const makeActive = Boolean(document.getElementById('moa-make-active-chk')?.checked);
        const existing = moaComposerState.presets.find((p) => p.name === name);
        const advisors = existing && Array.isArray(existing.advisors) && existing.advisors.length > 0
          ? existing.advisors
          : [
              { role: 'Pragmático', provider: 'custom', model: 'souls/auto-worker', temperature: 0.2, base_url: 'http://127.0.0.1:9123/v1', enabled: true },
              { role: 'Crítico', provider: 'custom', model: 'souls/auto-worker', temperature: 0.6, base_url: 'http://127.0.0.1:9123/v1', enabled: true }
            ];

        try {
          const res = await fetch('/api/v1/hermes/moa', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              profile: fleetState.profileId,
              make_active: makeActive,
              preset: {
                name,
                label,
                archetype,
                local_mode: localMode,
                enabled: true,
                advisors,
                aggregator_provider: archetype === 'full_local' ? 'custom' : aggProv,
                aggregator_model: archetype === 'full_local' ? `souls/moa:${name}` : aggModel,
                aggregator_base_url: null
              }
            })
          });
          const data = await res.json();
          if (!res.ok || data.status !== 'success') throw new Error(data.message || `HTTP ${res.status}`);
          moaComposerState.selectedName = name;
          if (typeof window.showToast === 'function') window.showToast(data.message, 'success');
          await renderVisualMoaComposer(fleetState.data || {});
          if (typeof window.fetchTelemetry === 'function') await window.fetchTelemetry(true);
        } catch (err) {
          if (typeof window.showToast === 'function') window.showToast(err.message, 'error');
        }
        return;
      }

      const delBtn = e.target.closest('#btn-moa-delete-preset');
      if (delBtn) {
        const name = delBtn.getAttribute('data-moa-delete') || '';
        if (!name) return;
        try {
          const res = await fetch(`/api/v1/hermes/moa/${encodeURIComponent(name)}?profile=${encodeURIComponent(fleetState.profileId)}`, { method: 'DELETE' });
          const data = await res.json();
          if (!res.ok || data.status !== 'success') throw new Error(data.message || `HTTP ${res.status}`);
          if (typeof window.showToast === 'function') window.showToast(data.message, 'success');
          await renderVisualMoaComposer(fleetState.data || {});
        } catch (err) {
          if (typeof window.showToast === 'function') window.showToast(err.message, 'error');
        }
      }
    }

    function wireMoaHostEvents() {
      const host = document.getElementById('fleet-moa-composer-host');
      if (!host) return;
      host.addEventListener('click', handleMoaHostAction);
      host.addEventListener('change', (e) => {
        if (e.target && e.target.name === 'moa-archetype') {
          const arch = e.target.value;
          document.getElementById('moa-local-mode-wrap')?.classList.toggle('is-hidden', arch !== 'full_local');
          document.getElementById('moa-cloud-agg-wrap')?.classList.toggle('is-hidden', arch === 'full_local');
        }
      });
    }

    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', () => {
        initFleetStrategySurface();
        wireMoaHostEvents();
      }, { once: true });
    } else {
      initFleetStrategySurface();
      wireMoaHostEvents();
    }
