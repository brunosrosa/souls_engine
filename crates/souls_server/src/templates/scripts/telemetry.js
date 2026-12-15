    // =========================================================================
    // TELEMETRIA EM TEMPO REAL, PULSO & GOVERNADOR DE RECURSOS (ETAPA 0)
    // =========================================================================

    function formatResourceGovernorHuman(governor) {
      const translate = typeof window.t === 'function' ? window.t : (k) => k;
      if (!governor || typeof governor !== 'object') {
        return {
          state: 'unknown',
          label: translate('pc.state.unknown'),
          deferredCount: 0,
          deferredLabel: translate('pc.deferred.none'),
          reason: ''
        };
      }
      const raw = String(governor.pressure_state || 'quiet').toLowerCase();
      let state = 'quiet';
      let labelKey = 'pc.state.quiet';
      if (raw === 'active') {
        state = 'active';
        labelKey = 'pc.state.active';
      } else if (raw === 'heavy_load' || raw === 'heavyload') {
        state = 'heavy_load';
        labelKey = 'pc.state.heavy_load';
      }
      const deferred = Array.isArray(governor.deferred_tasks) ? governor.deferred_tasks.length : 0;
      const deferredLabel = deferred === 0
        ? translate('pc.deferred.none')
        : (deferred === 1 ? translate('pc.deferred.one') : translate('pc.deferred.many', { count: deferred }));
      return {
        state,
        label: translate(labelKey),
        deferredCount: deferred,
        deferredLabel,
        reason: governor.reason_pt || ''
      };
    }
    window.formatResourceGovernorHuman = formatResourceGovernorHuman;

    // 1. FETCH TELEMETRIA & MASTER BRAIN
    async function fetchTelemetry(force = false) {
      if (!force && document.hidden) return;
      try {
        const res = await fetch('/api/v1/telemetry');
        if (res.ok) {
          const data = await res.json();
          updateDashboardMetrics(data);
        }
      } catch (e) {
        console.warn("Falha no polling de telemetria", e);
      }
    }

    // 1.1 PULSO DO ECOSSISTEMA PESSOAL & EVOLUÇÃO
    async function fetchEcosystemPulse(isManual = false) {
      if (window._isFetchingPulse) return;
      window._isFetchingPulse = true;

      const btn = isManual ? document.getElementById('btn-pulse-refresh') : null;
      const kpiCards = isManual ? Array.from(document.querySelectorAll('#pulse-kpi-grid .stat-box')) : [];
      const defaultBtnHtml = '<svg class="ui-icon icon-sm" aria-hidden="true"><use href="#icon-refresh"></use></svg> Atualizar';

      if (isManual) {
        if (window._pulseBtnResetTimer) {
          clearTimeout(window._pulseBtnResetTimer);
          window._pulseBtnResetTimer = null;
        }
        if (btn) {
          btn.disabled = true;
          btn.classList.remove('is-synced');
          btn.classList.add('is-syncing');
          btn.innerHTML = '<svg class="ui-icon icon-sm" aria-hidden="true"><use href="#icon-refresh"></use></svg> Sincronizando...';
        }
        kpiCards.forEach(card => {
          card.classList.remove('kpi-pulse-flash');
          void card.offsetWidth;
          card.classList.add('kpi-pulse-flash');
        });
      }

      try {
        const minVisualDelay = isManual ? new Promise(resolve => setTimeout(resolve, 380)) : Promise.resolve();
        const telemetryPromise = (isManual && typeof fetchTelemetry === 'function') ? fetchTelemetry() : Promise.resolve();
        const [res] = await Promise.all([
          fetch('/api/v1/system/pulse'),
          telemetryPromise,
          minVisualDelay
        ]);
        if (typeof refreshInboxBadgeCount === 'function') {
          refreshInboxBadgeCount();
        }

        if (!res.ok) {
          if (isManual) throw new Error(`HTTP ${res.status}`);
          return;
        }
        const data = await res.json();
        if (data.status !== 'success' || !data.pulse) {
          if (isManual) throw new Error('Invalid pulse payload');
          return;
        }
        const p = data.pulse;

        const badgeEl = document.getElementById('pulse-level-badge');
        if (badgeEl) badgeEl.textContent = p.evolution_level || 'Nível 2 — Curadoria';

        const scoreEl = document.getElementById('pulse-evolution-score');
        if (scoreEl) {
          scoreEl.textContent = `Score ${p.evolution_score}/100`;
          if (p.evolution_breakdown) {
            const b = p.evolution_breakdown;
            const breakdownTitle = `Silício Local: ${b.silicon_pts}/25 (${b.local_models_installed} GGUFs, ${b.local_models_benchmarked} homologados) • Memória & Grafo L2: ${b.memory_graph_pts}/25 (${b.memories_stable} STABLE, ${b.ladybug_nodes} nós) • Obsidian & Pesquisas: ${b.obsidian_research_pts}/25 (${b.obsidian_wiki} wiki, ${p.completed_missions_count} missões) • Ecossistema: ${b.ecosystem_pts}/25 (${p.active_providers_count} provedores)`;
            scoreEl.title = breakdownTitle;
            if (scoreEl.parentElement) scoreEl.parentElement.title = breakdownTitle;
          }
        }

        const subEl = document.getElementById('pulse-evolution-sub');
        if (subEl) subEl.textContent = p.active_preset || p.evolution_level || 'Ecossistema Aumentado';

        const finopsEl = document.getElementById('pulse-finops-saved');
        if (finopsEl) finopsEl.textContent = `$${p.finops_savings_usd}`;

        const cacheEl = document.getElementById('pulse-cache-eff');
        if (cacheEl) cacheEl.textContent = `${p.finops_cache_efficiency} em cache e uso local`;

        const entEl = document.getElementById('pulse-entities-count');
        if (entEl) entEl.textContent = String(p.sovereign_entities_count ?? 0);

        if (p.evolution_breakdown) {
          const b = p.evolution_breakdown;
          const factsCount = Number(b.memories_stable || 0) + Number(b.memories_evolving || 0);
          const wikiCount = Number(b.obsidian_wiki || 0);
          const rawCount = Number(b.obsidian_raw || 0);
          const graphCount = Number(b.ladybug_nodes || 0);
          const memTotal = Math.max(1, factsCount + wikiCount + rawCount + graphCount);

          const fBar = document.getElementById('home-mem-facts-bar');
          const nBar = document.getElementById('home-mem-notes-bar');
          const gBar = document.getElementById('home-mem-graph-bar');
          const rBar = document.getElementById('home-mem-raw-bar');
          if (fBar) fBar.style.width = `${Math.round((factsCount / memTotal) * 100)}%`;
          if (nBar) nBar.style.width = `${Math.round((wikiCount / memTotal) * 100)}%`;
          if (gBar) gBar.style.width = `${Math.max(4, Math.round((graphCount / memTotal) * 100))}%`;
          if (rBar) rBar.style.width = rawCount > 0 ? `${Math.max(3, Math.round((rawCount / memTotal) * 100))}%` : '0%';

          const fLbl = document.getElementById('home-mem-facts-lbl');
          const nLbl = document.getElementById('home-mem-notes-lbl');
          const gLbl = document.getElementById('home-mem-graph-lbl');
          const rLeg = document.getElementById('home-mem-raw-leg');
          const rLbl = document.getElementById('home-mem-raw-lbl');
          if (fLbl) fLbl.textContent = `${factsCount} fatos`;
          if (nLbl) nLbl.textContent = `${wikiCount} notas`;
          if (gLbl) gLbl.textContent = `${graphCount} conexões`;
          if (rLeg && rLbl) {
            rLeg.classList.toggle('is-hidden', rawCount <= 0);
            rLbl.textContent = `${rawCount} brutas`;
          }

          if (typeof window.updateHomeConstellationData === 'function') {
            window.updateHomeConstellationData({ factsCount, notesCount: wikiCount, graphCount, rawCount });
          }
        }

        const rawHw = String(p.hardware_readiness || 'Estável');
        const hwParts = rawHw.match(/^([^\(]+?)\s*(?:\((.+)\))?$/);
        const hwEl = document.getElementById('pulse-hw-readiness');
        if (hwEl) hwEl.textContent = (hwParts && hwParts[1]) ? hwParts[1].trim() : rawHw;
        const hwDetEl = document.getElementById('home-hw-detail');
        if (hwDetEl && hwParts && hwParts[2]) {
          hwDetEl.textContent = hwParts[2].trim();
        }

        const chipsContainer = document.getElementById('home-providers-chips');
        const labels = Array.isArray(p.active_providers_labels) ? p.active_providers_labels : [];
        if (chipsContainer) {
          if (labels.length > 0) {
            chipsContainer.innerHTML = labels.map((lbl) =>
              `<span class="home-provider-chip">${escapeHtml(lbl)}</span>`
            ).join('');
          } else {
            chipsContainer.innerHTML = `<span class="home-section-sub" id="pulse-providers-active">${Number(p.active_providers_count || 0)} provedor(es) conectado(s)</span>`;
          }
        } else {
          const provEl = document.getElementById('pulse-providers-active');
          if (provEl) provEl.textContent = `${p.active_providers_count} provedores prontos`;
        }

        if (isManual) {
          if (btn) {
            btn.classList.remove('is-syncing');
            btn.classList.add('is-synced');
            btn.disabled = false;
            btn.innerHTML = '<svg class="ui-icon icon-sm" aria-hidden="true"><use href="#icon-check"></use></svg> Atualizado';
          }
          if (typeof showToast === 'function') {
            showToast('Pulso do ecossistema e telemetria sincronizados!', 'success');
          }
          window._pulseBtnResetTimer = setTimeout(() => {
            if (btn) {
              btn.classList.remove('is-synced');
              btn.innerHTML = defaultBtnHtml;
            }
            kpiCards.forEach(c => c.classList.remove('kpi-pulse-flash'));
            window._pulseBtnResetTimer = null;
          }, 1400);
        }
      } catch (err) {
        console.warn('Falha ao obter pulso do ecossistema:', err);
        if (isManual) {
          if (btn) {
            btn.classList.remove('is-syncing', 'is-synced');
            btn.disabled = false;
            btn.innerHTML = defaultBtnHtml;
          }
          kpiCards.forEach(c => c.classList.remove('kpi-pulse-flash'));
          if (typeof showToast === 'function') {
            showToast('Não foi possível sincronizar o pulso do ecossistema.', 'warning');
          }
        }
      } finally {
        window._isFetchingPulse = false;
      }
    }
    window.fetchEcosystemPulse = fetchEcosystemPulse;
    window.fetchTelemetry = fetchTelemetry;

    function updateDashboardMetrics(data) {
      if (data.resource_governor) {
        window.soulsTelemetryState = Object.assign(window.soulsTelemetryState || {}, {
          resourceGovernor: data.resource_governor,
          resourceGovernorHuman: formatResourceGovernorHuman(data.resource_governor)
        });
      }

      // VRAM (WDDM usable ceiling vs physical GPU VRAM from NVML telemetry)
      if (data.vram_used_mb !== undefined) {
        const total = data.vram_total_mb || 4096;
        const limit = data.vram_limit_mb || Math.round(total * 0.86);
        window.soulsTelemetryState = Object.assign(window.soulsTelemetryState || {}, {
          vramTotalMb: total,
          vramLimitMb: limit,
          vramUsedMb: data.vram_used_mb,
          gpuName: data.gpu_name || (window.soulsTelemetryState && window.soulsTelemetryState.gpuName) || 'dGPU Local',
          cpuName: data.cpu_name || (window.soulsTelemetryState && window.soulsTelemetryState.cpuName) || 'Host CPU AVX2'
        });
        const wddmPct = Math.round((data.vram_used_mb / limit) * 100);
        const barWidthPct = Math.min(100, Math.round((data.vram_used_mb / total) * 100));
        const markerLeftPct = Math.min(98, Math.round((limit / total) * 100));

        const pillVram = document.getElementById('pill-vram');
        if (pillVram) pillVram.innerText = (data.vram_used_mb / 1024).toFixed(2) + ' / ' + (limit / 1024).toFixed(2) + ' GB';

        const vramGaugeLabel = document.getElementById('vram-gauge-label');
        if (vramGaugeLabel) vramGaugeLabel.innerText = 'Alocação de VRAM sob WDDM (Físico ' + (total / 1024).toFixed(2) + ' GB)';

        const vramText = document.getElementById('vram-text');
        if (vramText) {
          vramText.innerText = (data.vram_used_mb / 1024).toFixed(2) + ' GB / ' + (limit / 1024).toFixed(2) + ' GB WDDM (' + wddmPct + '%)';
        }
        const vramBar = document.getElementById('vram-bar');
        if (vramBar) vramBar.style.width = barWidthPct + '%';

        const vramMarker = document.getElementById('vram-wddm-marker');
        if (vramMarker) {
          vramMarker.style.left = markerLeftPct + '%';
          vramMarker.title = 'Teto Útil WDDM (' + (limit / 1024).toFixed(2) + ' GB / ' + limit + ' MB)';
        }

        // Sub-aba Aceleração Local: VRAM & Telemetria
        const hwMetricVram = document.getElementById('hw-metric-vram');
        if (hwMetricVram) hwMetricVram.innerText = (data.vram_used_mb / 1024).toFixed(2) + ' / ' + (limit / 1024).toFixed(2) + ' GB';
        const hwMetricVramSub = document.getElementById('hw-metric-vram-sub');
        if (hwMetricVramSub) {
          const wddmOverhead = Math.max(0, total - limit);
          hwMetricVramSub.innerText = 'Teto WDDM: ' + limit.toLocaleString('pt-BR') + ' MB (' + wddmOverhead.toLocaleString('pt-BR') + ' MB SO)';
        }
        const hwLiveVramText = document.getElementById('hw-live-vram-text');
        if (hwLiveVramText) hwLiveVramText.innerText = (data.vram_used_mb / 1024).toFixed(2) + ' GB / ' + (limit / 1024).toFixed(2) + ' GB (' + wddmPct + '%)';
        const hwLiveVramFill = document.getElementById('hw-live-vram-fill');
        if (hwLiveVramFill) hwLiveVramFill.style.width = barWidthPct + '%';
        const hwLiveVramMarker = document.getElementById('hw-live-vram-marker');
        if (hwLiveVramMarker) {
          hwLiveVramMarker.style.left = markerLeftPct + '%';
          hwLiveVramMarker.title = 'Teto Útil WDDM (' + limit.toLocaleString('pt-BR') + ' MB)';
        }
        const hwLiveVramLimit = document.getElementById('hw-live-vram-limit');
        if (hwLiveVramLimit) hwLiveVramLimit.innerText = limit.toLocaleString('pt-BR') + ' MB';
        const hwLiveVramUsed = document.getElementById('hw-live-vram-used');
        if (hwLiveVramUsed) hwLiveVramUsed.innerText = data.vram_used_mb.toLocaleString('pt-BR') + ' MB';
        const hwLiveVramFree = document.getElementById('hw-live-vram-free');
        if (hwLiveVramFree) hwLiveVramFree.innerText = Math.max(0, total - data.vram_used_mb).toLocaleString('pt-BR') + ' MB';
        const vramCfgSlider = document.getElementById('cfg-vram-limit');
        if (vramCfgSlider) {
          vramCfgSlider.max = String(total);
          vramCfgSlider.dataset.default = String(limit);
        }
        const simVramInput = document.getElementById('sim-hw-vram-input');
        if (simVramInput) simVramInput.max = String(total);
        const finopsTooltipDef = document.getElementById('finops-tooltip-hw-def');
        if (finopsTooltipDef) {
          const gLabel = data.gpu_name || 'dGPU Local';
          const cLabel = data.cpu_name || 'Host CPU AVX2';
          finopsTooltipDef.innerText = 'dGPU: ' + gLabel + ' (' + total.toLocaleString('pt-BR') + ' MB) | Host: ' + cLabel + ' (0 MB VRAM)';
        }
        const routerSimZone = document.getElementById('router-sim-zone');
        if (routerSimZone && (!routerSimZone.dataset.simCustom)) {
          routerSimZone.innerText = 'Zona Segura WDDM (< ' + limit.toLocaleString('pt-BR') + ' MB)';
        }

        // Composição da VRAM ativa (Processos & WDDM)
        const totalUsed = data.vram_used_mb || 1360;
        const totalVramBd = document.getElementById('vram-breakdown-total');
        if (totalVramBd) totalVramBd.innerText = totalUsed.toLocaleString('pt-BR') + ' MB';
        const dwmMb = Math.round(totalUsed * 0.57);
        const ideMb = Math.round(totalUsed * 0.31);
        const driversMb = Math.max(0, totalUsed - dwmMb - ideMb);
        const dwmVal = document.getElementById('vram-val-dwm');
        if (dwmVal) dwmVal.innerText = '~' + dwmMb.toLocaleString('pt-BR') + ' MB';
        const ideVal = document.getElementById('vram-val-ide');
        if (ideVal) ideVal.innerText = '~' + ideMb.toLocaleString('pt-BR') + ' MB';
        const driversVal = document.getElementById('vram-val-drivers');
        if (driversVal) driversVal.innerText = '~' + driversMb.toLocaleString('pt-BR') + ' MB';
      }

      // Temperatura & Watchdog Zone
      if (data.gpu_temp_c !== undefined) {
        const temp = Number(data.gpu_temp_c);
        window.soulsTelemetryState = Object.assign(window.soulsTelemetryState || {}, { gpuTempC: temp });
        const prevLimit = Number(data.gpu_temp_preventive_c || 72.0);
        const throttleLimit = Number(data.gpu_temp_throttle_c || 78.0);

        const pillTemp = document.getElementById('pill-temp');
        if (pillTemp) pillTemp.innerText = Math.round(temp) + '°C';
        const heroTemp = document.getElementById('home-hero-pc-temp');
        if (heroTemp) heroTemp.innerText = `${Math.round(temp)}°C`;
        if (typeof window.pushHomeThermalSample === 'function') {
          window.pushHomeThermalSample(temp);
        }

        const tempText = document.getElementById('temp-text');
        if (tempText) tempText.innerText = temp.toFixed(1) + '°C (Limite ' + throttleLimit.toFixed(1) + '°C)';

        const tempPct = Math.round((temp / 85.0) * 100);
        const tempBar = document.getElementById('temp-bar');
        if (tempBar) tempBar.style.width = Math.min(100, tempPct) + '%';

        const tempMarker = document.getElementById('temp-limit-marker');
        if (tempMarker) tempMarker.style.left = Math.min(98, Math.round((throttleLimit / 85.0) * 100)) + '%';

        // Sub-aba Aceleração Local: Temperatura & NVML
        const hwMetricTemp = document.getElementById('hw-metric-temp');
        if (hwMetricTemp) hwMetricTemp.innerText = temp.toFixed(1) + ' °C';
        const hwLiveTemp = document.getElementById('hw-live-temp');
        if (hwLiveTemp) hwLiveTemp.innerText = temp.toFixed(1) + ' °C';
        const hwLiveTempFill = document.getElementById('hw-live-temp-fill');
        if (hwLiveTempFill) hwLiveTempFill.style.width = Math.min(100, Math.round((temp / 85.0) * 100)) + '%';
        const hwLivePower = document.getElementById('hw-live-power');
        if (hwLivePower && data.power_w) hwLivePower.innerText = Number(data.power_w).toFixed(1) + ' W';
        const hwLiveFan = document.getElementById('hw-live-fan');
        if (hwLiveFan && (data.cpu_fan_rpm || data.gpu_fan_rpm)) {
          hwLiveFan.innerText = (data.cpu_fan_rpm || data.gpu_fan_rpm).toLocaleString('pt-BR') + ' RPM';
        }
        const hwLiveStatusPill = document.getElementById('hw-live-status-pill');
        if (hwLiveStatusPill) {
          if (temp >= throttleLimit) {
            hwLiveStatusPill.innerText = '● Zona Crítica (Throttle)';
            hwLiveStatusPill.style.color = 'var(--red)';
            hwLiveStatusPill.style.background = 'rgba(239, 68, 68, 0.12)';
            hwLiveStatusPill.style.borderColor = 'rgba(239, 68, 68, 0.3)';
          } else if (temp >= prevLimit) {
            hwLiveStatusPill.innerText = '● Zona Alerta (Preventiva)';
            hwLiveStatusPill.style.color = 'var(--amber)';
            hwLiveStatusPill.style.background = 'rgba(245, 158, 11, 0.12)';
            hwLiveStatusPill.style.borderColor = 'rgba(245, 158, 11, 0.3)';
          } else {
            hwLiveStatusPill.innerText = '● Zona Nominal (Segura)';
            hwLiveStatusPill.style.color = 'var(--green)';
            hwLiveStatusPill.style.background = 'rgba(16, 185, 129, 0.12)';
            hwLiveStatusPill.style.borderColor = 'rgba(16, 185, 129, 0.3)';
          }
        }

        // Reatividade do Mascote
        const mascot = document.getElementById('mascot-img');
        const badge = document.getElementById('zone-badge');
        if (temp >= throttleLimit) {
          if (mascot) mascot.src = '/dashboard/icon/red';
          if (badge) {
            badge.innerText = 'Critical Zone';
            badge.className = 'badge badge-danger';
          }
        } else if (temp >= prevLimit) {
          if (mascot) mascot.src = '/dashboard/icon/amber';
          if (badge) {
            badge.innerText = 'Preventive Zone';
            badge.className = 'badge badge-lowcost';
          }
        } else {
          if (mascot) mascot.src = '/dashboard/icon/cyan';
          if (badge) {
            badge.innerText = (data.operational_zone || 'Nominal') + ' Zone';
            badge.className = 'badge badge-champion';
          }
        }
      }

      // Hardware Local: Subtítulo dinâmico GPU & CPU + RPM real dos Coolers (ATKACPI + NVML)
      if (data.gpu_name || data.cpu_name) {
        const hwSub = document.getElementById('hw-local-subtitle');
        const gName = data.gpu_name || 'dGPU Local Dedicada';
        const cName = data.cpu_name || 'Host CPU AVX2';
        if (hwSub) hwSub.innerText = `${gName} • ${cName}`;
        const cpuSub = document.getElementById('cpu-name-sub');
        if (cpuSub && data.cpu_name) cpuSub.innerText = data.cpu_name;
        const hwMetricCpu = document.getElementById('hw-metric-cpu');
        if (hwMetricCpu && data.cpu_name) hwMetricCpu.innerText = data.cpu_name;
        const hwFinopsCpuTitle = document.getElementById('hw-finops-cpu-title');
        if (hwFinopsCpuTitle && data.cpu_name) {
          hwFinopsCpuTitle.innerText = `${data.cpu_name}${data.cpu_threads ? ' (' + data.cpu_threads + ' threads)' : ''}`;
        }
      }

      if (data.cpu_fan_rpm !== undefined || data.fan_speed !== undefined) {
        const fanEl = document.getElementById('fan-speed');
        const fanSubEl = document.getElementById('fan-sub');
        const fanLblEl = document.getElementById('cooling-lbl');
        const cpuRpm = Number(data.cpu_fan_rpm || 0);
        const gpuRpm = Number(data.gpu_fan_rpm || 0);
        const gpuPct = Number(data.fan_speed || 0);

        if (fanLblEl) fanLblEl.innerText = 'Coolers (CPU / GPU)';
        if (cpuRpm > 0) {
          if (fanEl) {
            fanEl.innerText = `CPU: ${cpuRpm} RPM`;
            fanEl.style.fontSize = '0.92rem';
            fanEl.style.color = 'var(--green)';
          }
        } else if (gpuPct > 0) {
          if (fanEl) {
            fanEl.innerText = `GPU: ${gpuPct}% PWM`;
            fanEl.style.fontSize = '0.92rem';
            fanEl.style.color = 'var(--cyan)';
          }
        } else {
          if (fanEl) {
            fanEl.innerText = 'CPU: Standby (0 RPM)';
            fanEl.style.fontSize = '0.84rem';
            fanEl.style.color = 'var(--amber)';
          }
        }

        if (fanSubEl) {
          if (gpuRpm > 0) {
            fanSubEl.innerText = `GPU: ${gpuRpm} RPM (Ativo)`;
            fanSubEl.style.color = 'var(--cyan)';
          } else {
            fanSubEl.innerText = 'GPU: 0 RPM (Exaustor)';
            fanSubEl.style.color = 'var(--amber)';
          }
        }
      }

      if (data.power_w !== undefined) {
        const pEl = document.getElementById('power-draw');
        if (pEl) pEl.innerText = Number(data.power_w).toFixed(1) + ' W';
      }
      if (data.cpu_threads !== undefined) {
        const cEl = document.getElementById('cpu-threads');
        if (cEl) cEl.innerText = data.cpu_threads + 'T AVX2';
        const hwThreadsSub = document.getElementById('hw-metric-cpu-threads-sub');
        if (hwThreadsSub) hwThreadsSub.innerText = `${data.cpu_threads} Threads • Tier 0/0.5 (0 MB VRAM)`;
      }

      // Badges de Contagem nas Abas Superiores
      if (data.local_models_count !== undefined) {
        const bLocal = document.getElementById('badge-local-count');
        if (bLocal) bLocal.innerText = data.local_models_count;
      }
      if (data.profiles_count !== undefined) {
        const bCloud = document.getElementById('badge-cloud-profiles-count');
        const pillCount = document.querySelectorAll('#profile-pill-container .profile-pill').length;
        if (bCloud) bCloud.innerText = (pillCount > 0 ? pillCount : 9) + ' Perfis';
      }

      // FinOps & Eficiência E³ (com suporte a filtro Dia / Mês / Ano)
      if (data.finops_periods) {
        cachedFinopsPeriods = data.finops_periods;
        renderFinopsPeriodMetrics();
      } else {
        if (data.tokens_today !== undefined) {
          const tEl = document.getElementById('tokens-today');
          if (tEl) tEl.innerText = Number(data.tokens_today).toLocaleString();
        }
        if (data.usd_saved !== undefined) {
          const uEl = document.getElementById('usd-saved');
          if (uEl) uEl.innerText = '$' + Number(data.usd_saved).toFixed(2);
        }
        if (data.e3_score !== undefined) {
          const eEl = document.getElementById('e3-score');
          if (eEl) eEl.innerText = Number(data.e3_score).toFixed(1);
        }
        if (data.total_arena_runs !== undefined) {
          const fBadge = document.getElementById('finops-arena-runs-badge');
          if (fBadge) fBadge.innerText = `${data.total_arena_runs} Ensaios Locais`;
        }
        if (data.local_share_pct !== undefined) {
          const lPct = Math.round(Number(data.local_share_pct));
          const cPct = Math.max(0, 100 - lPct);
          const lText = document.getElementById('local-share-text');
          const lBar = document.getElementById('local-share-bar');
          if (lText) lText.innerText = `${lPct}% Local (Silício $0) / ${cPct}% Cloud`;
          if (lBar) lBar.style.width = `${lPct}%`;
        }
        if (data.context_savings_pct !== undefined) {
          const sPct = Number(data.context_savings_pct).toFixed(1);
          const sText = document.getElementById('ast-savings-text');
          const sBar = document.getElementById('ast-savings-bar');
          if (sText) sText.innerText = `${sPct}% Tokens Poupados`;
          if (sBar) sBar.style.width = `${Math.min(100, Number(data.context_savings_pct))}%`;
        }
      }

      // Hipocampo L3 & Armazenamento ReFS (Empilhado em 2 linhas, sem quebra com bullet)
      if (data.memory_l3) {
        const m3 = data.memory_l3;
        const setStackedVal = (containerId, mainText, subText) => {
          const el = document.getElementById(containerId);
          if (!el) return;
          const mainEl = el.querySelector('.stat-stack-main');
          const subEl = el.querySelector('.stat-stack-sub');
          if (mainEl && subEl) {
            mainEl.innerText = mainText;
            subEl.innerText = subText;
          } else {
            el.innerText = `${mainText} / ${subText}`;
          }
        };

        setStackedVal('l3-partitions-stat', `${m3.stable_count || 0} estáveis`, `${m3.evolving_count || 0} em evolução`);
        setStackedVal('ladybug-nodes', `${m3.ladybug_nodes || 0} nós`, `${m3.ladybug_edges || 0} conexões`);
        setStackedVal('obsidian-vault-stat', `${m3.obsidian_wiki_count || 0} wiki`, `${m3.obsidian_raw_count || 0} brutas (raw/)`);

        const sizeBadge = document.getElementById('sqlite-vault-size-badge');
        if (sizeBadge && m3.sqlite_size_mb !== undefined) {
          sizeBadge.innerHTML = `${uiIcon('database', 'icon-xs')} Cofre ReFS • ${Number(m3.sqlite_size_mb).toFixed(2)} MB`;
        }

        const snapBadge = document.getElementById('hero-snapshot-badge');
        if (snapBadge && m3.snapshot_id) {
          snapBadge.innerHTML = `${uiIcon('lock', 'icon-xs')} ${escapeHtml(m3.snapshot_id.substring(0, 13))} (${(m3.memory_entries_count || 0) + (m3.user_entries_count || 0)} itens)`;
        }

        const snapLine = document.getElementById('l3-snapshot-summary-line');
        if (snapLine && m3.snapshot_id) {
          const shortSha = (m3.composite_sha256 || '').substring(0, 10);
          snapLine.innerHTML = `&bull; Snapshot: <code class="mono u-text-cyan">${m3.snapshot_id}</code> (SHA <code class="mono">${shortSha}</code>)`;
        }

        const chkLbl = document.getElementById('l3-checkpoints-count-label');
        if (chkLbl) chkLbl.innerText = `${m3.checkpoints_count || 0} Checkpoints v2`;

        // Hidratação dos KPIs da sub-aba Settings -> Memória L2/L3
        const sStable = document.getElementById('metric-memory-stable');
        if (sStable) sStable.innerText = `${m3.stable_count || 0} STABLE`;
        const sEvolv = document.getElementById('metric-memory-evolving');
        if (sEvolv) sEvolv.innerText = `${m3.evolving_count || 0} EVOLVING`;
        const sTotal = document.getElementById('metric-memory-total-fatos');
        if (sTotal) sTotal.innerText = `${(m3.stable_count || 0) + (m3.evolving_count || 0)} Fatos no FrankenSQLite`;
        const sNodes = document.getElementById('metric-ladybug-nodes');
        if (sNodes) sNodes.innerText = `${m3.ladybug_nodes || 0} Nós`;
        const sEdges = document.getElementById('metric-ladybug-edges');
        if (sEdges) sEdges.innerText = `${m3.ladybug_edges || 0} Arestas`;
        const sSnapDisp = document.getElementById('snapshot-id-display');
        if (sSnapDisp && m3.snapshot_id) sSnapDisp.innerText = m3.snapshot_id;
      } else if (data.ladybug_nodes !== undefined) {
        const lbEl = document.getElementById('ladybug-nodes');
        if (lbEl) lbEl.innerText = `${data.ladybug_nodes} nós`;
      }

      // Atividade Agêntica & Roteamento Real
      const mins = Math.max(1, Math.round((data.uptime_secs || 0) / 60));
      const pillUp = document.getElementById('pill-uptime');
      if (pillUp) pillUp.innerText = mins + 'm';

      const srvUp = document.getElementById('server-uptime');
      if (srvUp) {
        const conns = data.active_connections || 1;
        srvUp.innerText = `${mins} min • ${conns} conn ativa(s)`;
      }

      if (data.agentic_activity) {
        const act = data.agentic_activity;
        const taskEl = document.getElementById('act-last-task');
        if (taskEl && act.last_task) {
          taskEl.innerText = act.last_task;
          taskEl.title = act.last_task;
        }
        const taskAtEl = document.getElementById('act-last-task-at');
        if (taskAtEl) {
          let relText = '';
          if (act.last_task_at) {
            const parsedTs = Date.parse(act.last_task_at);
            if (Number.isFinite(parsedTs)) {
              const diffMin = Math.max(0, Math.round((Date.now() - parsedTs) / 60000));
              if (diffMin < 2) relText = '• agora';
              else if (diffMin < 60) relText = `• há ${diffMin} min`;
              else if (diffMin < 1440) relText = `• há ${Math.round(diffMin / 60)}h`;
              else relText = `• há ${Math.round(diffMin / 1440)}d`;
            }
          }
          taskAtEl.innerText = relText;
        }
        const modEl = document.getElementById('act-last-model');
        if (modEl && act.last_model) modEl.innerText = act.last_model;
        const tpsEl = document.getElementById('act-avg-tps');
        if (tpsEl && act.avg_tps !== undefined) {
          tpsEl.innerText = `${Number(act.avg_tps).toFixed(1)} tokens/s (Último: ${Number(act.latest_tps || act.avg_tps).toFixed(1)} tok/s)`;
        }
      }

      // Atualiza Versão do Engine na Topbar
      if (data.version) {
        const vEl = document.getElementById('top-engine-version');
        if (vEl) vEl.innerText = `(${data.version})`;
      }

      // Atualiza Master Brain, Alfândega & Topbar Preset
      if (data.hermes_customs) {
        window.cachedHermesCustoms = data.hermes_customs;
        if (typeof applyCustomsBannerData === 'function') {
          applyCustomsBannerData(data.hermes_customs);
        }
        if (typeof window.hydrateHomeDealsAndFreeStrip === 'function') {
          window.hydrateHomeDealsAndFreeStrip(window._homeLastCloudModels || window.cachedCloudRankedModels || null);
        }
      }
      if (data.hermes_finops) {
        window.cachedHermesFinops = data.hermes_finops;
        if (typeof renderCloudFinopsData === 'function') {
          renderCloudFinopsData(data.hermes_finops);
        }
      }
      if (data.master_brain) {
        const mb = data.master_brain;
        window.currentHermesMasterModel = mb.model || window.currentHermesMasterModel;
        window.currentHermesMasterProvider = mb.provider || 'nous';
        const topBrainEl = document.getElementById('top-brain-name');
        if (topBrainEl) topBrainEl.innerText = mb.model;
        const heroBrainEl = document.getElementById('hero-brain-model');
        if (heroBrainEl) {
          const modelStr = String(mb.model || '');
          if (modelStr.includes('/')) {
            const slashIdx = modelStr.indexOf('/');
            heroBrainEl.innerHTML = `${escapeHtml(modelStr.slice(0, slashIdx))}<span class="model-slash">/</span>${escapeHtml(modelStr.slice(slashIdx + 1))}`;
          } else {
            heroBrainEl.textContent = modelStr;
          }
        }
        const monoEl = document.getElementById('home-assistant-mono');
        if (monoEl) {
          if (mb.is_local || String(mb.provider || '').toLowerCase() === 'custom') {
            monoEl.textContent = 'PC';
          } else {
            const rawM = String(mb.model || mb.provider || 'AI').split('/').pop() || 'AI';
            const cleanM = rawM.replace(/[^a-zA-Z0-9]/g, '').toUpperCase();
            monoEl.textContent = (cleanM.slice(0, 2) || 'AI');
          }
        }
        if (typeof window.renderHomeAssistantFallbacks === 'function') {
          window.renderHomeAssistantFallbacks(mb.provider);
        }
        if (typeof window.renderHomeActiveFleetSummary === 'function') {
          window.renderHomeActiveFleetSummary();
        }
        const heroProvEl = document.getElementById('hero-brain-provider');
        if (heroProvEl) heroProvEl.innerText = humanizeProviderName(mb.provider);
        const heroCtxEl = document.getElementById('hero-brain-ctx');
        if (heroCtxEl) heroCtxEl.innerText = (mb.context_window || 64000).toLocaleString() + ' tokens';

        const heroStatusEl = document.getElementById('hero-brain-status');
        if (heroStatusEl) {
          const authOk = mb.provider_authenticated !== false;
          const stuckCount = Number(mb.stuck_fallback_sessions || 0);
          if (!authOk || mb.customs_health === 'critical') {
            heroStatusEl.innerText = 'Atenção';
            heroStatusEl.title = 'Autenticação ou rota pendente';
            heroStatusEl.className = 'home-status-pill is-warn';
          } else if (stuckCount > 0) {
            heroStatusEl.innerText = `Ativo (${stuckCount} local)`;
            heroStatusEl.title = `${stuckCount} sessão em fallback local`;
            heroStatusEl.className = 'home-status-pill is-warn';
          } else {
            heroStatusEl.innerText = 'Conectado';
            heroStatusEl.title = 'Conectado e saudável';
            heroStatusEl.className = 'home-status-pill is-ok';
          }
        }

        if (mb.active_profile_name) {
          const topPresetEl = document.getElementById('top-active-preset');
          if (topPresetEl) topPresetEl.innerText = mb.active_profile_name;
        }

        const badgeEl = document.getElementById('hero-brain-badge');
        if (badgeEl) {
          if (mb.is_local) {
            badgeEl.innerText = 'Silício Bare-Metal';
            badgeEl.className = 'brain-badge badge-local';
          } else {
            badgeEl.innerText = 'Cloud API (' + humanizeProviderName(mb.provider) + ')';
            badgeEl.className = 'brain-badge badge-cloud';
          }
        }
      }

      // Hidratação calma da Saúde do PC (HostResourceGovernor) no rodapé da Sidebar
      if (data.resource_governor && typeof data.resource_governor === 'object') {
        window._lastResourceGovernor = data.resource_governor;
      }
      const govRaw = (data.resource_governor && typeof data.resource_governor === 'object')
        ? data.resource_governor
        : window._lastResourceGovernor;

      if (govRaw && typeof formatResourceGovernorHuman === 'function') {
        const govInfo = formatResourceGovernorHuman(govRaw);
        const pcLabel = document.getElementById('pc-health-label');
        if (pcLabel) pcLabel.innerText = govInfo.label || 'PC livre';

        const pcDot = document.getElementById('pc-health-dot');
        if (pcDot) {
          pcDot.classList.remove('dot-ok', 'dot-warn', 'dot-busy');
          pcDot.classList.add(
            govInfo.state === 'heavy_load' ? 'dot-busy' : (govInfo.state === 'active' ? 'dot-warn' : 'dot-ok')
          );
        }

        const pcTitle = document.getElementById('pc-health-gov-title');
        if (pcTitle) pcTitle.innerText = govInfo.label || 'PC livre';

        const pcDesc = document.getElementById('pc-health-gov-desc');
        if (pcDesc) {
          const fallbackDesc = govInfo.state === 'heavy_load'
            ? 'Carga alta detectada; tarefas em segundo plano pausadas automaticamente.'
            : (govInfo.state === 'active'
              ? 'Computador em uso ativo; tarefas em segundo plano aguardam folga.'
              : 'Motor local pronto para ajudar sem pesar no computador.');
          pcDesc.innerText = govInfo.reason || fallbackDesc;
        }

        const pcDeferred = document.getElementById('pc-health-deferred');
        if (pcDeferred) pcDeferred.innerText = govInfo.deferredLabel || 'Nenhuma tarefa em espera';
      }

      if (data.vram_used_mb !== undefined && data.vram_limit_mb) {
        const pct = Math.min(100, Math.max(0, Math.round((Number(data.vram_used_mb) / Number(data.vram_limit_mb)) * 100)));
        const headroom = Math.max(0, 100 - pct);
        const hEl = document.getElementById('home-hw-headroom');
        if (hEl) hEl.textContent = `Folga segura ${headroom}%`;
        const vBar = document.getElementById('home-hw-vram-bar');
        if (vBar) vBar.style.width = `${pct}%`;
      }

      if (data.local_share_pct !== undefined) {
        const localPct = Math.min(100, Math.max(0, Math.round(Number(data.local_share_pct || 0))));
        const lBar = document.getElementById('home-finops-local-bar');
        const cBar = document.getElementById('home-finops-cloud-bar');
        if (lBar) lBar.style.width = `${localPct}%`;
        if (cBar) cBar.style.width = `${Math.max(0, 100 - localPct)}%`;
        const ringPctEl = document.getElementById('home-eco-ring-pct');
        if (ringPctEl) ringPctEl.textContent = `${localPct}%`;
        const ringValEl = document.getElementById('home-eco-ring-val');
        if (ringValEl) ringValEl.style.strokeDashoffset = String(207.3 * (1 - localPct / 100));
      }

      if (data.hermes_finops && data.hermes_finops.periods) {
        const hAll = data.hermes_finops.periods.all_time || {};
        const hProj = Number(data.hermes_finops.periods.projected_monthly_run_rate_usd || 0);
        const projEl = document.getElementById('home-finops-proj');
        if (projEl) projEl.textContent = `Proj. $${hProj.toFixed(2)}/mês`;

        const cacheHitEl = document.getElementById('home-assistant-cache');
        if (cacheHitEl && hAll.cache_hit_pct !== undefined) {
          cacheHitEl.textContent = `${Number(hAll.cache_hit_pct || 0).toFixed(0)}%`;
        }

        const pulseCache = document.getElementById('pulse-cache-eff');
        if (pulseCache && Number(hAll.spend_usd || 0) > 0) {
          const localPart = data.local_share_pct !== undefined ? `${Math.round(Number(data.local_share_pct))}% no PC ($0) · ` : '';
          pulseCache.innerText = `${localPart}Hermes API: $${Number(hAll.spend_usd).toFixed(2)} · Cache ${Number(hAll.cache_hit_pct || 0).toFixed(0)}%`;
        }
      }

      if (govRaw && typeof formatResourceGovernorHuman === 'function') {
        const gHead = formatResourceGovernorHuman(govRaw);
        const pcHeadEl = document.getElementById('home-greeting-pc-text');
        if (pcHeadEl) pcHeadEl.textContent = gHead.label || 'Motor local pronto';
        const heroTemp = document.getElementById('home-hero-pc-temp');
        if (heroTemp && window.soulsTelemetryState && window.soulsTelemetryState.gpuTempC !== undefined) {
          heroTemp.innerText = `${Math.round(Number(window.soulsTelemetryState.gpuTempC))}°C`;
        } else if (heroTemp) {
          heroTemp.innerText = gHead.state === 'heavy_load' ? 'ocupado' : 'livre';
        }
      }
    }
    window.updateDashboardMetrics = updateDashboardMetrics;
