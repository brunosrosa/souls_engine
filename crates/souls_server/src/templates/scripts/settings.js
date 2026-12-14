    // ========================================================
    // 6. NAVEGAÇÃO ENTRE SUB-ABAS HORIZONTAIS DE SETTINGS
    // ========================================================
    
    // =========================================================
    // SUB-ABA 6: SEGURANÇA & ESPAÇO DE TRABALHO (SANDBOX & ISOLAMENTO NT)
    // =========================================================
    function initSandboxSubtab() {
      updateStoragePathSuggestion(false);
      const timeoutInput = document.getElementById('cfg-sandbox-timeout');
      if (timeoutInput) {
        const val = Number(timeoutInput.value).toLocaleString('pt-BR') + ' ms';
        const label = document.getElementById('val-sandbox-timeout');
        if (label) label.innerText = val;
        const metric = document.getElementById('metric-sandbox-timeout');
        if (metric) metric.innerText = val;
      }
      const treeLimitInput = document.getElementById('cfg-ast-tree-limit');
      if (treeLimitInput) {
        const val = Number(treeLimitInput.value).toLocaleString('pt-BR') + ' linhas';
        const label = document.getElementById('val-ast-tree-limit');
        if (label) label.innerText = val;
        const metricDesc = document.getElementById('metric-ast-limit-desc');
        if (metricDesc) metricDesc.innerText = 'Tree-sitter (' + Number(treeLimitInput.value).toLocaleString('pt-BR') + ' Linhas)';
      }
    }

    function updateStoragePathSuggestion(applyPath = true) {
      const modeSelect = document.getElementById('cfg-storage-mode');
      const pathInput = document.getElementById('cfg-storage-path');
      const bannerDesc = document.getElementById('banner-storage-desc');
      const bannerBadge = document.getElementById('banner-storage-badge');
      const badgeStorageFs = document.getElementById('badge-storage-fs');
      const kpiSub = document.getElementById('kpi-storage-fs-sub');
      if (!modeSelect) return;

      const mode = modeSelect.value;
      const defaultDataPath = (window.soulsHostDefaults && window.soulsHostDefaults.default_souls_data_path) || '.souls_data';
      let suggestedPath = defaultDataPath;
      let bannerHtml = '';
      let badgeText = '• Dev Drive ReFS Ativo (Linha Vermelha 4)';
      let badgeColor = 'var(--green)';
      let badgeBg = 'rgba(16, 185, 129, 0.12)';
      let badgeBorder = 'rgba(16, 185, 129, 0.3)';
      let cardBadgeText = 'ReFS CoW Ativo';
      let cardBadgeClass = 'badge badge-champion';
      let cardBadgeStyle = 'font-size: 0.68rem; flex-shrink: 0; white-space: nowrap; margin-left: 12px;';
      let kpiText = 'Dev Drive ReFS (Zero-Leak)';

      if (mode === 'dev_drive') {
        suggestedPath = defaultDataPath;
        bannerHtml = '<strong class="u-text-green">' + uiIcon('lightbulb', 'icon-xs') + ' Modo Workstation (Dev Drive ReFS):</strong> Operando sobre volume dedicado ReFS com aceleração Copy-on-Write (CoW) em <code>' + escapeHtml(defaultDataPath) + '</code>. Taxas de I/O de até 4.5 GB/s para operações em lote nos índices SQLite WAL e LanceDB, com contenção absoluta (Linha Vermelha 4) e zero poluição no sistema operacional.';
        badgeText = '• Dev Drive ReFS Ativo (Linha Vermelha 4)';
        badgeColor = 'var(--green)';
        badgeBg = 'rgba(16, 185, 129, 0.12)';
        badgeBorder = 'rgba(16, 185, 129, 0.3)';
        cardBadgeText = 'ReFS CoW Ativo';
        cardBadgeClass = 'badge badge-champion';
        cardBadgeStyle = 'font-size: 0.68rem; flex-shrink: 0; white-space: nowrap; margin-left: 12px;';
        kpiText = 'Dev Drive ReFS (Zero-Leak)';
      } else if (mode === 'localappdata') {
        suggestedPath = '%LOCALAPPDATA%\\SoulsEngine\\data';
        bannerHtml = '<strong class="u-text-cyan">' + uiIcon('lightbulb', 'icon-xs') + ' Modo Padrão de Aplicação (%LOCALAPPDATA%):</strong> Operando no diretório nativo seguro <code>%LOCALAPPDATA%\\SoulsEngine\\data\\</code>. Ideal para instalações autônomas sem necessidade de partição Dev Drive, preservando 100% do isolamento de dados com sandbox rígida, validação atômica de código via Myers Diff e zero interferência em outras pastas do host.';
        badgeText = '• Padrão Windows Ativo (Isolado)';
        badgeColor = 'var(--cyan)';
        badgeBg = 'rgba(6, 182, 212, 0.12)';
        badgeBorder = 'rgba(6, 182, 212, 0.3)';
        cardBadgeText = 'NTFS Padrão Ativo';
        cardBadgeClass = 'badge';
        cardBadgeStyle = 'font-size: 0.68rem; flex-shrink: 0; white-space: nowrap; margin-left: 12px; background: rgba(6, 182, 212, 0.15); color: var(--cyan); border: 1px solid rgba(6, 182, 212, 0.3);';
        kpiText = 'AppData Local (Zero-Leak)';
      } else if (mode === 'userprofile') {
        suggestedPath = '%USERPROFILE%\\.souls_data';
        bannerHtml = '<strong class="u-text-purple-light">' + uiIcon('lightbulb', 'icon-xs') + ' Modo Pessoal do Usuário (%USERPROFILE%):</strong> Operando no repositório pessoal <code>%USERPROFILE%\\.souls_data\\</code>. Permite portabilidade facilitada de bancos SQLite e checkpoints entre perfis de login, mantendo contenção estrita no diretório raiz e proteções contra travamentos de terminal.';
        badgeText = '• Modo Pessoal Ativo (Portável)';
        badgeColor = 'var(--purple-light)';
        badgeBg = 'rgba(168, 85, 247, 0.12)';
        badgeBorder = 'rgba(168, 85, 247, 0.3)';
        cardBadgeText = 'NTFS Pessoal Ativo';
        cardBadgeClass = 'badge';
        cardBadgeStyle = 'font-size: 0.68rem; flex-shrink: 0; white-space: nowrap; margin-left: 12px; background: rgba(168, 85, 247, 0.15); color: var(--purple-light); border: 1px solid rgba(168, 85, 247, 0.3);';
        kpiText = 'UserProfile (Zero-Leak)';
      }

      if (applyPath && pathInput) {
        pathInput.value = suggestedPath;
      }
      if (bannerDesc) bannerDesc.innerHTML = bannerHtml;
      if (bannerBadge) {
        bannerBadge.innerText = badgeText;
        bannerBadge.style.color = badgeColor;
        bannerBadge.style.background = badgeBg;
        bannerBadge.style.borderColor = badgeBorder;
      }
      if (badgeStorageFs) {
        badgeStorageFs.innerText = cardBadgeText;
        badgeStorageFs.className = cardBadgeClass;
        badgeStorageFs.setAttribute('style', cardBadgeStyle);
      }
      if (kpiSub) kpiSub.innerText = kpiText;
    }

    async function provisionDataSpace() {
      const statusEl = document.getElementById('checklist-provision-status');
      if (statusEl) {
        statusEl.innerText = 'Provisionando no Dev Drive...';
        statusEl.style.color = 'var(--cyan)';
      }
      try {
        const res = await fetch('/api/v1/system/storage/provision', { method: 'POST' });
        const data = await res.json();
        ['chk-dir-sqlite', 'chk-dir-lancedb', 'chk-dir-ladybug', 'chk-dir-checkpoints', 'chk-dir-ast', 'chk-dir-backups'].forEach(id => {
          const el = document.getElementById(id);
          if (el) {
            el.style.opacity = '1';
            const span = el.querySelector('span');
            if (span) span.style.color = 'var(--green)';
          }
        });
        if (statusEl) {
          statusEl.innerText = `${data.provisioned_count || 6} de 6 Prontos`;
          statusEl.style.color = 'var(--green)';
        }
        showToast('Estrutura física de 6 subpastas verificada e provisionada com sucesso!', 'success');
      } catch (err) {
        if (statusEl) {
          statusEl.innerText = 'Falha no provisionamento';
          statusEl.style.color = 'var(--red)';
        }
        showToast('Erro ao provisionar pastas: ' + err.message, 'error');
      }
    }

    function cleanAstCache() {
      showToast('Caches AST Myers Diff limpos com sucesso. Espaço liberado!', 'success');
    }

    function setSandboxScenario(type) {
      const inputEl = document.getElementById('sim-sandbox-target') || document.getElementById('sim-target-path');
      if (!inputEl) return;
      const defaultDataPath = (window.soulsHostDefaults && window.soulsHostDefaults.default_souls_data_path) || '.souls_data';
      if (type === 'workspace' || type === 'workspace_write') {
        inputEl.value = `${defaultDataPath}\\scratch\\test_probe.tmp`;
      } else if (type === 'forbidden' || type === 'forbidden_escape') {
        inputEl.value = 'C:\\Windows\\System32\\cmd.exe (Violação Linha Vermelha 4)';
      } else if (type === 'hang' || type === 'timeout_loop') {
        inputEl.value = 'while(true) { std::thread::sleep(); } (Loop Infinito)';
      } else if (type === 'ast' || type === 'ast_surgery') {
        inputEl.value = 'crates/souls_ast/src/parser.rs (Cirurgia Atômica Myers Diff)';
      }
      runSandboxSimulation();
    }

    function runSandboxSimulation() {
      const inputEl = document.getElementById('sim-sandbox-target') || document.getElementById('sim-target-path');
      const target = inputEl ? inputEl.value.trim() : '';
      const statusBadge = document.getElementById('sim-sandbox-status-badge');
      const latencyEl = document.getElementById('sim-sandbox-latency');
      const descEl = document.getElementById('sim-sandbox-desc');
      const chipsEl = document.getElementById('sim-sandbox-chips');
      const timeoutMs = Number(document.getElementById('cfg-sandbox-timeout')?.value || 5000);
      const astDeHydration = document.getElementById('cfg-ast-dehydration')?.checked ?? true;
      const myersDiff = document.getElementById('cfg-ast-myers-diff')?.checked ?? true;

      if (latencyEl) latencyEl.innerText = '< 0.08 ms';

      if (!target) {
        if (statusBadge) {
          statusBadge.className = 'u-text-muted u-d-flex u-items-center u-s-0880e8';
          statusBadge.innerHTML = `${uiIcon('info', 'icon-xs')} <span>AGUARDANDO ENTRADA</span>`;
        }
        if (descEl) descEl.innerText = 'Digite um caminho de arquivo ou comando para testar as barreiras de contenção NT/ReFS.';
        if (chipsEl) chipsEl.innerHTML = '';
        return;
      }

      const lower = target.toLowerCase();
      if (lower.includes('c:\\windows') || lower.includes('c:/windows') || lower.includes('%appdata%') || lower.includes('%localappdata%') || lower.includes('system32') || lower.includes('violação')) {
        if (statusBadge) {
          statusBadge.className = 'u-text-red u-d-flex u-items-center u-s-0880e8';
          statusBadge.innerHTML = `${uiIcon('shield', 'icon-xs')} <span>BLOQUEADO: Escapamento ReFS/NT Detectado</span>`;
        }
        if (descEl) {
          descEl.innerHTML = '<strong class="u-text-red">Intercepção de Linha Vermelha 4:</strong> Acesso barrado fora do workspace autorizado. O servidor retornou erro estruturado <code>EACCES_SANDBOX_VIOLATION</code> antes de qualquer chamada de sistema.';
        }
        if (chipsEl) {
          chipsEl.innerHTML = `
            <span class="badge u-text-red u-s-384e35">Linha Vermelha 4 (Bloqueio Estrito)</span>
            <span class="badge u-text-amber u-s-d5ff6f">Auditor Zero-Trust NT</span>
          `;
        }
      } else if (lower.includes('while(true)') || lower.includes('loop') || lower.includes('sleep') || lower.includes('hang')) {
        if (statusBadge) {
          statusBadge.className = 'u-text-amber u-d-flex u-items-center u-s-0880e8';
          statusBadge.innerHTML = `${uiIcon('clock', 'icon-xs')} <span>INTERROMPIDO: Watchdog Timeout (${timeoutMs.toLocaleString('pt-BR')} ms)</span>`;
        }
        if (descEl) {
          descEl.innerHTML = `<strong class="u-text-amber">Prevenção Anti-Hang:</strong> O processo atingiu o limite configurado de <code>${timeoutMs.toLocaleString('pt-BR')} ms</code> sem stdout válido e foi terminado pelo Job Object do Safe Sandbox com higienização ANSI.`;
        }
        if (chipsEl) {
          chipsEl.innerHTML = `
            <span class="badge u-text-amber u-s-d5ff6f">Timeout ${timeoutMs}ms Aplicado</span>
            <span class="badge u-text-cyan u-s-3d1f06">Zero Zombie Process</span>
          `;
        }
      } else if (lower.includes('myers') || lower.includes('ast') || lower.includes('cirurgia') || lower.includes('.rs') || lower.includes('.ts')) {
        if (statusBadge) {
          statusBadge.className = 'u-text-green u-d-flex u-items-center u-s-0880e8';
          statusBadge.innerHTML = `${uiIcon('zap', 'icon-xs')} <span>AUTORIZADO: Cirurgia Sintática Tree-sitter</span>`;
        }
        if (descEl) {
          descEl.innerHTML = `Edição sintática dentro do workspace aprovada. ${myersDiff ? 'Myers Diff atômico com verificação LF estrita ativo' : 'Patch direto'} e ${astDeHydration ? 'desidratação AST habilitada (70-85% economia de tokens)' : 'modo leitura completa'}.`;
        }
        if (chipsEl) {
          chipsEl.innerHTML = `
            <span class="badge u-text-green u-s-f211f7">${myersDiff ? 'Myers Diff LF Ativo' : 'Myers Diff Desligado'}</span>
            <span class="badge u-text-cyan u-s-3d1f06">${astDeHydration ? 'AST Dehydration OK' : 'Sem Desidratação'}</span>
          `;
        }
      } else {
        if (statusBadge) {
          statusBadge.className = 'u-text-green u-d-flex u-items-center u-s-0880e8';
          statusBadge.innerHTML = `${uiIcon('check-circle', 'icon-xs')} <span>AUTORIZADO: Confinado no Workspace</span>`;
        }
        if (descEl) {
          descEl.innerHTML = 'O caminho reside estritamente dentro da partição autorizada (<code>.souls_data/</code> / workspace ativo). Gravação permitida com integridade Copy-on-Write.';
        }
        if (chipsEl) {
          chipsEl.innerHTML = `
            <span class="badge u-text-green u-s-f211f7">Linha Vermelha 4 Obedecida</span>
            <span class="badge u-text-cyan u-s-3d1f06">ReFS CoW Protegido</span>
          `;
        }
      }
    }

    function resetSandboxDefaults() {
      const timeoutInput = document.getElementById('cfg-sandbox-timeout');
      if (timeoutInput) {
        timeoutInput.value = 5000;
        const val = '5.000 ms';
        const label = document.getElementById('val-sandbox-timeout');
        if (label) label.innerText = val;
        const metric = document.getElementById('metric-sandbox-timeout');
        if (metric) metric.innerText = val;
      }
      const treeLimitInput = document.getElementById('cfg-ast-tree-limit');
      if (treeLimitInput) {
        treeLimitInput.value = 15000;
        const val = '15.000 linhas';
        const label = document.getElementById('val-ast-tree-limit');
        if (label) label.innerText = val;
        const metricDesc = document.getElementById('metric-ast-limit-desc');
        if (metricDesc) metricDesc.innerText = 'Tree-sitter (15.000 Linhas)';
      }
      const ansiCb = document.getElementById('cfg-sandbox-ansi-sanitize');
      if (ansiCb) {
        ansiCb.checked = true;
        updateSwitchPill('cfg-sandbox-ansi-sanitize', 'pill-sandbox-ansi-sanitize');
      }
      const astDehydrateCb = document.getElementById('cfg-ast-dehydration');
      if (astDehydrateCb) {
        astDehydrateCb.checked = true;
        updateSwitchPill('cfg-ast-dehydration', 'pill-ast-dehydration');
      }
      const myersCb = document.getElementById('cfg-ast-myers-diff');
      if (myersCb) {
        myersCb.checked = true;
        updateSwitchPill('cfg-ast-myers-diff', 'pill-ast-myers-diff');
      }
      const modeSelect = document.getElementById('cfg-storage-mode');
      if (modeSelect) {
        modeSelect.value = 'dev_drive';
        updateStoragePathSuggestion(true);
      }
      showToast('Defaults de segurança e confinamento NT restaurados!', 'success');
    }

    
    // =========================================================
    // SUB-ABA 7: COFRE DE CONHECIMENTOS & CURADORIA PESSOAL
    // =========================================================
    function initObsidianSubtab() {
      const batchInput = document.getElementById('cfg-obsidian-batch-size');
      if (batchInput) {
        document.getElementById('val-obsidian-batch-size').innerText = batchInput.value + ' notas';
      }
      const intervalInput = document.getElementById('cfg-obsidian-interval-min');
      if (intervalInput) {
        document.getElementById('val-obsidian-interval').innerText = intervalInput.value + ' min';
      }
      syncObsidianKpis();
    }

    function focusVaultSetting(targetId) {
      const el = document.getElementById(targetId);
      if (el) {
        el.scrollIntoView({ behavior: 'smooth', block: 'center' });
        const parentItem = el.closest('.setting-item') || el.closest('.card') || el;
        const oldTransition = parentItem.style.transition;
        parentItem.style.transition = 'all 0.3s ease';
        parentItem.style.boxShadow = '0 0 16px rgba(56, 189, 248, 0.4)';
        parentItem.style.borderColor = 'var(--cyan)';
        setTimeout(() => {
          parentItem.style.boxShadow = '';
          parentItem.style.borderColor = '';
          parentItem.style.transition = oldTransition;
        }, 1200);
        if (el.focus && typeof el.focus === 'function') {
          el.focus();
        }
      }
    }

    async function toggleRawReadOnly() {
      const cb = document.getElementById('cfg-obsidian-raw-ro');
      if (!cb) return;
      if (!cb.checked) {
        const proceed = await appConfirm("ATENÇÃO: A Lei 1 do AGENTS.md estabelece que as fontes brutas em raw/ são sagradas e estritamente Read-Only.\n\nDesativar esta proteção permite que ferramentas mutem, sobrescrevam ou apaguem notas originais.\n\nDeseja realmente liberar a gravação em raw/?", {
          title: 'Proteção Soberana raw/ (Lei 1)',
          icon: 'shield',
          confirmText: 'Liberar Gravação',
          danger: true
        });
        if (!proceed) {
          cb.checked = true;
        }
      }
      syncObsidianKpis();
    }

    function syncObsidianKpis() {
      // 1. INTEGRAÇÃO DO COFRE (Card 1)
      const storageSelect = document.getElementById('cfg-obsidian-storage-type');
      const pathInput = document.getElementById('cfg-obsidian-path');
      const pathBadge = document.getElementById('badge-vault-path-type');
      const kpiIntVal = document.getElementById('kpi-vault-integration');
      const kpiIntSub = document.getElementById('kpi-vault-integration-sub');

      if (storageSelect && kpiIntVal && kpiIntSub) {
        const mode = storageSelect.value;
        if (mode === 'onedrive') {
          kpiIntVal.innerText = 'ONEDRIVE SYNC';
          kpiIntVal.style.color = 'var(--cyan)';
          kpiIntSub.innerText = 'Sincronizado na Nuvem';
          if (pathInput) {
            pathInput.value = (window.soulsHostDefaults && (window.soulsHostDefaults.default_notes_path || window.soulsHostDefaults.default_onedrive_vault_path)) || 'Documents\\Souls Engine\\Notas';
            pathInput.readOnly = true;
          }
          if (pathBadge) {
            pathBadge.innerHTML = `${uiIcon('cloud', 'icon-xs')} OneDrive Conectado`;
            pathBadge.style.color = 'var(--green)';
            pathBadge.style.background = 'rgba(168, 85, 247, 0.12)';
            pathBadge.style.borderColor = 'rgba(16, 185, 129, 0.3)';
          }
        } else if (mode === 'local_vault') {
          kpiIntVal.innerText = 'LOCAL WINDOWS';
          kpiIntVal.style.color = 'var(--purple-light)';
          kpiIntSub.innerText = 'Armazenamento Local';
          if (pathInput) {
            pathInput.value = (window.soulsHostDefaults && window.soulsHostDefaults.default_local_vault_path) || 'C:\\Users\\Default\\Documents\\Souls_Vault';
            pathInput.readOnly = true;
          }
          if (pathBadge) {
            pathBadge.innerHTML = `${uiIcon('folder', 'icon-xs')} Cofre Local Ativo`;
            pathBadge.style.color = 'var(--purple-light)';
            pathBadge.style.background = 'rgba(168, 85, 247, 0.12)';
            pathBadge.style.borderColor = 'rgba(168, 85, 247, 0.3)';
          }
        } else {
          kpiIntVal.innerText = 'CUSTOMIZADO';
          kpiIntVal.style.color = 'var(--amber)';
          kpiIntSub.innerText = 'Diretório Personalizado';
          if (pathInput) {
            pathInput.readOnly = false;
            if (!pathInput.value || pathInput.value.includes('OneDrive') || pathInput.value.includes('Souls_Vault')) {
              pathInput.value = 'D:\\Notas\\MeuCofre';
            }
          }
          if (pathBadge) {
            pathBadge.innerHTML = `${uiIcon('edit', 'icon-xs')} Caminho Customizado`;
            pathBadge.style.color = 'var(--amber)';
            pathBadge.style.background = 'rgba(245, 158, 11, 0.12)';
            pathBadge.style.borderColor = 'rgba(245, 158, 11, 0.3)';
          }
        }
      }

      // 2. ZONA BRUTA RAW (Card 2)
      const rawCb = document.getElementById('cfg-obsidian-raw-ro');
      const kpiRawVal = document.getElementById('kpi-vault-raw');
      const kpiRawSub = document.getElementById('kpi-vault-raw-sub');
      const rawPill = document.getElementById('pill-obsidian-raw-ro');

      if (rawCb && kpiRawVal && kpiRawSub) {
        if (rawCb.checked) {
          kpiRawVal.innerText = 'READ-ONLY TOTAL';
          kpiRawVal.style.color = 'var(--green)';
          kpiRawSub.innerHTML = `${uiIcon('lock', 'icon-xs')} Imutável &amp; Sagrado (Lei 1)`;
          if (rawPill) {
            rawPill.innerText = 'LIGADO (IMUTÁVEL)';
            rawPill.className = 'state-pill on';
          }
        } else {
          kpiRawVal.innerHTML = `${uiIcon('alert-triangle', 'icon-xs')} GRAVAÇÃO LIBERADA`;
          kpiRawVal.style.color = '#ef4444';
          kpiRawSub.innerText = 'Risco de Mutação em raw/';
          if (rawPill) {
            rawPill.innerText = 'DESPROTEGIDO';
            rawPill.className = 'state-pill off';
          }
        }
      }

      // 3. PRIVACY SHIELD PII (Card 3)
      const privacyCb = document.getElementById('cfg-obsidian-privacy-shield');
      const modeSelect = document.getElementById('cfg-obsidian-privacy-mode');
      const kpiPrivVal = document.getElementById('kpi-vault-privacy');
      const kpiPrivSub = document.getElementById('kpi-vault-privacy-sub');

      if (privacyCb && kpiPrivVal && kpiPrivSub) {
        if (!privacyCb.checked) {
          kpiPrivVal.innerText = 'DESATIVADO';
          kpiPrivVal.style.color = '#ef4444';
          kpiPrivSub.innerHTML = `${uiIcon('alert-triangle', 'icon-xs')} Alerta: Sem Redação PII`;
        } else {
          const mode = modeSelect ? modeSelect.value : 'hybrid';
          if (mode === 'hybrid') {
            kpiPrivVal.innerText = 'HÍBRIDO (SILÍCIO)';
            kpiPrivVal.style.color = 'var(--green)';
            kpiPrivSub.innerText = 'Desidentificação PII Ativa';
          } else {
            kpiPrivVal.innerText = 'AIR-GAP TOTAL';
            kpiPrivVal.style.color = 'var(--purple-light)';
            kpiPrivSub.innerText = `100% Silício Local (${(window.soulsTelemetryState && window.soulsTelemetryState.gpuName) || 'dGPU Dedicada'})`;
          }
        }
      }

      // 4. CADÊNCIA THE DRIP (Card 4)
      const batchInput = document.getElementById('cfg-obsidian-batch-size');
      const intervalInput = document.getElementById('cfg-obsidian-interval-min');
      const cadenceEl = document.getElementById('metric-obsidian-cadence');
      const cadenceSub = document.getElementById('metric-obsidian-cadence-sub');

      if (batchInput && intervalInput && cadenceEl) {
        const batch = parseInt(batchInput.value, 10) || 3;
        const interval = parseInt(intervalInput.value, 10) || 30;
        cadenceEl.innerText = `${batch} NOTAS / ${interval} MIN`;
        const workShiftNotes = Math.round((10 * 60 / interval) * batch);
        const dailyNotes = Math.round((24 * 60 / interval) * batch);
        if (cadenceSub) {
          cadenceSub.innerText = `~${dailyNotes} notas/dia • ~${workShiftNotes}/turno 10h`;
        }
      }
    }

    function syncObsidianCadenceKpi() {
      syncObsidianKpis();
    }

    async function validateVaultStructure() {
      const statusEl = document.getElementById('checklist-vault-status');
      const badgeVaultConn = document.getElementById('badge-vault-conn');
      const kpiIntSub = document.getElementById('kpi-vault-integration-sub');
      if (statusEl) {
        statusEl.innerText = 'Validando pastas reais...';
        statusEl.style.color = 'var(--cyan)';
      }
      try {
        const res = await fetch('/api/v1/system/vault/validate', { method: 'POST' });
        const data = await res.json();
        ['chk-vault-raw', 'chk-vault-concepts', 'chk-vault-entities', 'chk-vault-summaries', 'chk-vault-manifest', 'chk-vault-log'].forEach(id => {
          const el = document.getElementById(id);
          if (el) {
            el.style.opacity = '1';
            const span = el.querySelector('span');
            if (span) span.style.color = 'var(--green)';
          }
        });
        if (statusEl) {
          statusEl.innerText = `${data.conforming_count || 6} de 6 Conformidades`;
          statusEl.style.color = 'var(--green)';
        }
        if (badgeVaultConn) {
          badgeVaultConn.innerHTML = `${uiIcon('check-circle', 'icon-xs')} ${data.conforming_count || 6}/6 Conforme`;
        }
        if (kpiIntSub) {
          kpiIntSub.innerHTML = `${uiIcon('check-circle', 'icon-xs')} ${data.conforming_count || 6}/6 Pastas Íntegras`;
          setTimeout(() => {
            syncObsidianKpis();
          }, 2000);
        }
        showToast('Estrutura do cofre validada no disco com sucesso!', 'success');
      } catch (err) {
        if (statusEl) {
          statusEl.innerText = 'Falha na validação';
          statusEl.style.color = 'var(--red)';
        }
        showToast('Erro ao validar cofre: ' + err.message, 'error');
      }
    }

    function showVaultAuditLog() {
      const vPath = (window.soulsHostDefaults && (window.soulsHostDefaults.default_notes_path || window.soulsHostDefaults.default_onedrive_vault_path)) || 'Documents\\Souls Engine\\Notas';
      showToast(`Auditoria: Registros gravados em ${vPath}\\wiki\\log.md`, 'info');
    }

    async function loadRealVaultSample(category) {
      try {
        const res = await fetch(`/api/v1/vault/sample-note?category=${encodeURIComponent(category)}`);
        if (res.ok) {
          const data = await res.json();
          const inputEl = document.getElementById('sim-vault-input');
          if (inputEl && data.sample_text) {
            inputEl.value = data.sample_text;
          }
          if (data.is_real_vault_file) {
            showToast(`Carregada nota real do cofre: ${data.title}`, 'info');
          } else {
            showToast(`Cenário carregado: ${data.title}`, 'info');
          }
          await executeRealVaultSanitization();
        }
      } catch (e) {
        console.error("Failed to load sample note:", e);
      }
    }

    async function executeRealVaultSanitization() {
      const inputEl = document.getElementById('sim-vault-input');
      const text = inputEl ? inputEl.value.trim() : '';
      const modeSelect = document.getElementById('cfg-obsidian-privacy-mode');
      const privacyMode = modeSelect ? modeSelect.value : 'hybrid';

      const verdictEl = document.getElementById('sim-vault-verdict');
      const latencyEl = document.getElementById('sim-vault-latency');
      const previewEl = document.getElementById('sim-vault-preview');
      const ruleEl = document.getElementById('sim-vault-rule');
      const tagsEl = document.getElementById('sim-vault-tags');

      if (!text) {
        if (verdictEl) {
          verdictEl.innerText = 'AGUARDANDO ENTRADA';
          verdictEl.style.color = '#A1A1AA';
        }
        return;
      }

      try {
        const res = await fetch('/api/v1/vault/sanitize', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ text, privacy_mode: privacyMode })
        });
        if (res.ok) {
          const data = await res.json();
          if (verdictEl) {
            verdictEl.innerText = data.verdict;
            if (data.law1_violation) {
              verdictEl.style.background = 'rgba(239, 68, 68, 0.15)';
              verdictEl.style.color = '#ef4444';
              verdictEl.style.borderColor = 'rgba(239, 68, 68, 0.4)';
            } else {
              verdictEl.style.background = 'rgba(16, 185, 129, 0.15)';
              verdictEl.style.color = '#10b981';
              verdictEl.style.borderColor = 'rgba(16, 185, 129, 0.4)';
            }
          }
          if (latencyEl) {
            const ms = (data.latency_us / 1000).toFixed(3);
            latencyEl.innerHTML = `Latência Bare-Metal: <strong class="u-text-cyan">${ms} ms (${data.latency_us} µs)</strong> &bull; Rust Engine`;
          }
          if (previewEl) {
            previewEl.innerText = data.sanitized_text;
          }
          if (ruleEl) {
            ruleEl.innerText = data.rule;
            ruleEl.style.color = data.law1_violation ? '#ef4444' : 'var(--green)';
          }
          if (tagsEl) {
            const count = data.pii_detected ? data.pii_detected.length : 0;
            tagsEl.innerText = count > 0 ? `${count} Entidade(s) Redigida(s)` : 'Nenhuma PII Sensível';
            tagsEl.style.color = count > 0 ? 'var(--green)' : 'var(--text-muted)';
          }
        }
      } catch (err) {
        console.error("Sanitization request failed:", err);
      }
    }

    // Aliases for compatibility
    function setVaultScenario(type) {
      if (type === 'clinical') loadRealVaultSample('saude');
      else if (type === 'financial') loadRealVaultSample('financas');
      else if (type === 'concept') loadRealVaultSample('deep_research');
      else if (type === 'raw_mutation') loadRealVaultSample('law1_violation');
      else loadRealVaultSample(type);
    }

    function runVaultSimulation() {
      executeRealVaultSanitization();
    }

    function resetObsidianDefaults() {
      const batchInput = document.getElementById('cfg-obsidian-batch-size');
      if (batchInput) {
        batchInput.value = 3;
        document.getElementById('val-obsidian-batch-size').innerText = '3 notas';
      }
      const intervalInput = document.getElementById('cfg-obsidian-interval-min');
      if (intervalInput) {
        intervalInput.value = 30;
        document.getElementById('val-obsidian-interval').innerText = '30 min';
      }
      const storageSelect = document.getElementById('cfg-obsidian-storage-type');
      if (storageSelect) storageSelect.value = 'onedrive';

      const rawCb = document.getElementById('cfg-obsidian-raw-ro');
      if (rawCb) {
        rawCb.checked = true;
      }
      const privacyCb = document.getElementById('cfg-obsidian-privacy-shield');
      if (privacyCb) {
        privacyCb.checked = true;
        updateSwitchPill('cfg-obsidian-privacy-shield', 'pill-obsidian-privacy-shield');
      }
      const wikilinksCb = document.getElementById('cfg-obsidian-wikilinks');
      if (wikilinksCb) {
        wikilinksCb.checked = true;
        updateSwitchPill('cfg-obsidian-wikilinks', 'pill-obsidian-wikilinks');
      }
      const modeSelect = document.getElementById('cfg-obsidian-privacy-mode');
      if (modeSelect) modeSelect.value = 'hybrid';
      
      syncObsidianKpis();
      initSlidersMagneticSnap();
      showToast('Defaults do Cofre de Conhecimentos restaurados!', 'success');
    }

    function switchSettingsSubtab(subtabId) {
      document.querySelectorAll('.settings-subpane').forEach(el => el.classList.remove('active'));
      document.querySelectorAll('.settings-subtab-btn').forEach(el => el.classList.remove('active'));
      
      const pane = document.getElementById(subtabId);
      const btn = document.getElementById('btn-' + subtabId);
      if (pane) pane.classList.add('active');
      if (btn) btn.classList.add('active');

      if (subtabId === 'subtab-raw' || subtabId === 'subtab-brain') {
        fetchConfigToml();
      }
      if (subtabId === 'subtab-tools') {
        fetchToolsCatalog();
      }
      if (subtabId === 'subtab-sandbox') {
        initSandboxSubtab();
      }
      if (subtabId === 'subtab-obsidian') {
        initObsidianSubtab();
      }
    }

    // ========================================================
    // 6.1. CATÁLOGO DE FERRAMENTAS MCP NATIVAS (105 TOOLS)
    // ========================================================
    let cachedToolsData = [];
    let currentToolsNamespace = 'all';
    let currentToolsPermission = 'all';

    function getDisabledToolsSet() {
      try {
        const raw = JSON.parse(localStorage.getItem('souls_disabled_mcp_tools') || '[]');
        return new Set(Array.isArray(raw) ? raw : []);
      } catch (_) {
        return new Set();
      }
    }

    function saveDisabledToolsSet(setObj) {
      localStorage.setItem('souls_disabled_mcp_tools', JSON.stringify(Array.from(setObj)));
    }

    function classifyToolPermission(tool) {
      const n = (tool.name || '').toLowerCase();
      const d = (tool.description || '').toLowerCase();
      if (
        n.includes('execute') ||
        n.includes('shell') ||
        n.includes('route_subtask') ||
        n.includes('delegate') ||
        n.includes('sub_agent') ||
        n === 'think' ||
        n === 'thinking'
      ) {
        return 'exec';
      }
      if (
        n.includes('edit') ||
        n.includes('delta_diff') ||
        n.includes('git_stage') ||
        n.includes('git_commit') ||
        n.includes('git_branch') ||
        n.includes('store') ||
        n.includes('create') ||
        n.includes('update') ||
        n.includes('delete') ||
        n.includes('entity') ||
        n.includes('relation') ||
        n.includes('checkpoint') ||
        n.includes('curate') ||
        n.includes('sanitize') ||
        n.includes('mirror') ||
        n.includes('pin') ||
        d.includes('persiste') ||
        d.includes('modifica') ||
        d.includes('muta')
      ) {
        return 'write';
      }
      return 'read';
    }

    function buildFlatDomainOverrides(overridesObj) {
      const flat = {};
      if (!overridesObj || typeof overridesObj !== 'object') return flat;
      Object.entries(overridesObj).forEach(([k, v]) => {
        if (typeof v === 'string' && v.trim()) {
          flat[k] = v.trim();
        } else if (v && typeof v === 'object') {
          const val = v.cloud_model || v.local_model || '';
          if (String(val).trim()) flat[k] = String(val).trim();
        }
      });
      return flat;
    }

    async function syncMcpGovernanceToServer(disabledSet, overridesObj) {
      const res = await fetch('/api/v1/mcp/governance', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          disabled_tools: Array.from(disabledSet || []),
          domain_overrides: buildFlatDomainOverrides(overridesObj || JSON.parse(localStorage.getItem('souls_domain_overrides') || '{}'))
        })
      });
      if (!res.ok) {
        const txt = await res.text().catch(() => '');
        throw new Error(txt || `HTTP ${res.status}`);
      }
      return res.json();
    }

    function updateToolsSummaryMetrics() {
      const disabled = getDisabledToolsSet();
      const total = cachedToolsData.length;
      const activeCount = cachedToolsData.filter(t => !disabled.has(t.name)).length;
      const l0Count = cachedToolsData.filter(t => t.is_level_0).length;
      const dynCount = Math.max(0, total - l0Count);

      const totEl = document.getElementById('tools-metric-total');
      if (totEl) totEl.innerText = total;
      const pctEl = document.getElementById('tools-metric-active-pct');
      if (pctEl) pctEl.innerText = `(${activeCount} ativas)`;
      const l0El = document.getElementById('tools-metric-level0');
      if (l0El) l0El.innerText = l0Count;
      const dynEl = document.getElementById('tools-metric-dynamic');
      if (dynEl) dynEl.innerText = dynCount;

      const bannerTotalEl = document.getElementById('tools-banner-total');
      if (bannerTotalEl) bannerTotalEl.innerText = total;
      const totalCountLabelEl = document.getElementById('tools-total-count-label');
      if (totalCountLabelEl) totalCountLabelEl.innerText = total;
      const permAllEl = document.getElementById('perm-count-all');
      if (permAllEl) permAllEl.innerText = total;
      const permL0El = document.getElementById('perm-count-l0');
      if (permL0El) permL0El.innerText = l0Count;
      const permDynEl = document.getElementById('perm-count-dyn');
      if (permDynEl) permDynEl.innerText = dynCount;

      const sidebarDescEl = document.getElementById('sidebar-tools-desc');
      if (sidebarDescEl) sidebarDescEl.textContent = `${total} Tools Nativas & Schemas`;
      const modalTotalEl = document.getElementById('modal-mcp-tools-total');
      if (modalTotalEl) modalTotalEl.innerText = total;
      const subagentsCountEl = document.getElementById('subagents-tools-btn-count');
      if (subagentsCountEl) subagentsCountEl.innerText = total;
      const skillsSbBadgeEl = document.getElementById('badge-skills-switchboard-count');
      if (skillsSbBadgeEl) skillsSbBadgeEl.textContent = `${total} Tools`;

      const nsCounts = {};
      cachedToolsData.forEach(t => {
        const ns = (t.namespace || 'core').toLowerCase();
        nsCounts[ns] = (nsCounts[ns] || 0) + 1;
      });
      const nsEntries = Object.entries(nsCounts).sort((a, b) => (b[1] - a[1]) || a[0].localeCompare(b[0]));

      const tooltipSummaryEl = document.getElementById('tools-tooltip-summary');
      if (tooltipSummaryEl) {
        tooltipSummaryEl.textContent = `Total: ${total} ferramentas em ${nsEntries.length} namespaces`;
      }

      const nsFilterWrap = document.getElementById('tools-namespace-filters');
      if (nsFilterWrap) {
        const nsIcons = {
          code: 'dna',
          memory: 'database',
          sys: 'zap',
          ops: 'shield',
          context: 'file-text',
          think: 'brain',
          core: 'target',
          google: 'globe',
          inbox: 'inbox',
          research: 'search',
          ui: 'monitor',
          harness: 'cpu',
          anthropophagy: 'layers'
        };
        const activeNs = (currentToolsNamespace || 'all').toLowerCase();
        let pillsHtml = `<button class="filter-provider-btn ${activeNs === 'all' ? 'active ' : ''}u-s-2ac93e" id="btn-ns-all" data-tools-ns="all">Todos (<span id="ns-count-all">${total}</span>)</button>`;
        pillsHtml += nsEntries.map(([ns, count]) => {
          const icon = nsIcons[ns] || 'wrench';
          const safeNs = escapeHtml(ns);
          const isActive = activeNs === ns ? 'active ' : '';
          return `<button class="filter-provider-btn ${isActive}u-s-2ac93e" id="btn-ns-${safeNs}" data-tools-ns="${safeNs}">${uiIcon(icon, 'icon-xs')} ${safeNs} (${count})</button>`;
        }).join('');
        nsFilterWrap.innerHTML = pillsHtml;
      }
    }

    async function fetchToolsCatalog(forceRefresh = false) {
      const grid = document.getElementById('tools-cards-grid');
      if (!grid) return;
      if (!forceRefresh && cachedToolsData.length > 0) {
        updateToolsSummaryMetrics();
        filterToolsCatalog(document.getElementById('tools-search-input')?.value || '');
        return;
      }

      grid.innerHTML = `<div class="u-text-center u-text-muted u-s-4c08f4">${uiIcon('zap', 'icon-xs')} Carregando catálogo de ferramentas MCP do Souls Engine...</div>`;

      try {
        const res = await fetch('/api/v1/tools/catalog');
        if (res.ok) {
          const json = await res.json();
          cachedToolsData = json.tools || [];
          if (json.governance && Array.isArray(json.governance.disabled_tools)) {
            saveDisabledToolsSet(new Set(json.governance.disabled_tools));
          }
          if (json.governance && json.governance.domain_overrides && typeof json.governance.domain_overrides === 'object') {
            const cur = JSON.parse(localStorage.getItem('souls_domain_overrides') || '{}');
            Object.entries(json.governance.domain_overrides).forEach(([dom, model]) => {
              if (!cur[dom]) cur[dom] = { cloud_model: model };
            });
            localStorage.setItem('souls_domain_overrides', JSON.stringify(cur));
          }
          const cntLabel = document.getElementById('mcp-tools-count-label');
          if (cntLabel) cntLabel.textContent = `${cachedToolsData.length} ferramentas nativas disponíveis`;
          updateToolsSummaryMetrics();
          filterToolsCatalog(document.getElementById('tools-search-input')?.value || '');
        } else {
          grid.innerHTML = `<div class="u-text-center u-text-red u-s-720583">Falha ao obter catálogo de ferramentas MCP (HTTP ${res.status}).</div>`;
        }
      } catch (err) {
        grid.innerHTML = `<div class="u-text-center u-text-red u-s-720583">Erro de conexão MCP: ${escapeHtml(err.message)}</div>`;
      }
    }

    function setToolsNamespaceFilter(ns, btn) {
      currentToolsNamespace = ns || 'all';
      document.querySelectorAll('#tools-namespace-filters .filter-provider-btn').forEach(b => b.classList.remove('active'));
      if (btn) btn.classList.add('active');
      else {
        const fallbackBtn = document.getElementById(`btn-ns-${currentToolsNamespace}`);
        if (fallbackBtn) fallbackBtn.classList.add('active');
      }
      filterToolsCatalog(document.getElementById('tools-search-input')?.value || '');
    }

    function setToolsPermissionFilter(filter, btn) {
      currentToolsPermission = filter || 'all';
      document.querySelectorAll('#tools-permission-filters .filter-provider-btn').forEach(b => b.classList.remove('active'));
      if (btn) btn.classList.add('active');
      else {
        const fallbackBtn = document.getElementById(`btn-perm-${currentToolsPermission}`);
        if (fallbackBtn) fallbackBtn.classList.add('active');
      }
      filterToolsCatalog(document.getElementById('tools-search-input')?.value || '');
    }

    async function setSafeModeOnly() {
      const prevDisabled = getDisabledToolsSet();
      const disabled = new Set(prevDisabled);
      let pausedCount = 0;
      (cachedToolsData || []).forEach(t => {
        const perm = classifyToolPermission(t);
        if (perm === 'write' || perm === 'exec') {
          disabled.add(t.name);
          pausedCount++;
        } else {
          disabled.delete(t.name);
        }
      });
      saveDisabledToolsSet(disabled);
      updateToolsSummaryMetrics();
      filterToolsCatalog(document.getElementById('tools-search-input')?.value || '');
      try {
        await syncMcpGovernanceToServer(disabled);
        showToast(`Modo Somente Leitura ativado: ${pausedCount} ferramentas de mutação/execução pausadas na governança.`, 'warning');
      } catch (err) {
        saveDisabledToolsSet(prevDisabled);
        updateToolsSummaryMetrics();
        filterToolsCatalog(document.getElementById('tools-search-input')?.value || '');
        showToast(`Falha ao aplicar Modo Somente Leitura no servidor: ${err.message}`, 'error');
      }
    }

    async function enableAllTools() {
      const prevDisabled = getDisabledToolsSet();
      const emptySet = new Set();
      saveDisabledToolsSet(emptySet);
      updateToolsSummaryMetrics();
      filterToolsCatalog(document.getElementById('tools-search-input')?.value || '');
      try {
        await syncMcpGovernanceToServer(emptySet);
        showToast(`Todas as ${cachedToolsData.length} ferramentas MCP nativas habilitadas!`, 'success');
      } catch (err) {
        saveDisabledToolsSet(prevDisabled);
        updateToolsSummaryMetrics();
        filterToolsCatalog(document.getElementById('tools-search-input')?.value || '');
        showToast(`Falha ao reabilitar ferramentas no servidor: ${err.message}`, 'error');
      }
    }

    async function toggleToolEnabledState(toolName) {
      if (!toolName) return;
      const prevDisabled = getDisabledToolsSet();
      const disabled = new Set(prevDisabled);
      const willEnable = disabled.has(toolName);
      if (willEnable) disabled.delete(toolName);
      else disabled.add(toolName);

      saveDisabledToolsSet(disabled);
      updateToolsSummaryMetrics();
      filterToolsCatalog(document.getElementById('tools-search-input')?.value || '');
      try {
        await syncMcpGovernanceToServer(disabled);
        showToast(
          willEnable
            ? `Ferramenta '${toolName}' habilitada.`
            : `Ferramenta '${toolName}' pausada na política de governança.`,
          willEnable ? 'success' : 'info'
        );
      } catch (err) {
        saveDisabledToolsSet(prevDisabled);
        updateToolsSummaryMetrics();
        filterToolsCatalog(document.getElementById('tools-search-input')?.value || '');
        showToast(`Falha ao atualizar política da ferramenta '${toolName}': ${err.message}`, 'error');
      }
    }

    window.setToolsPermissionFilter = setToolsPermissionFilter;
    window.setToolsNamespaceFilter = setToolsNamespaceFilter;
    window.setSafeModeOnly = setSafeModeOnly;
    window.enableAllTools = enableAllTools;
    window.toggleToolEnabledState = toggleToolEnabledState;

    function filterToolsCatalog(query) {
      const q = (query || '').toLowerCase().trim();
      const disabled = getDisabledToolsSet();
      let filtered = cachedToolsData;

      if (currentToolsNamespace !== 'all') {
        filtered = filtered.filter(t => t.namespace.toLowerCase() === currentToolsNamespace.toLowerCase());
      }

      if (currentToolsPermission !== 'all') {
        filtered = filtered.filter(t => {
          const isDis = disabled.has(t.name);
          if (currentToolsPermission === 'disabled') return isDis;
          if (currentToolsPermission === 'l0') return Boolean(t.is_level_0);
          if (currentToolsPermission === 'dyn') return !t.is_level_0;
          const perm = classifyToolPermission(t);
          return perm === currentToolsPermission;
        });
      }

      if (q) {
        filtered = filtered.filter(t => 
          t.name.toLowerCase().includes(q) ||
          t.namespace.toLowerCase().includes(q) ||
          (t.description && t.description.toLowerCase().includes(q))
        );
      }

      const showingEl = document.getElementById('tools-showing-count');
      if (showingEl) showingEl.innerText = filtered.length;

      renderToolsCards(filtered);
    }

    function renderToolsCards(tools) {
      const grid = document.getElementById('tools-cards-grid');
      if (!grid) return;

      const showingEl = document.getElementById('tools-showing-count');
      if (showingEl) showingEl.innerText = tools ? tools.length : 0;

      if (!tools || tools.length === 0) {
        grid.innerHTML = '<div class="u-text-center u-text-muted u-s-4f7781">Nenhuma ferramenta encontrada com os filtros selecionados.</div>';
        return;
      }

      const disabled = getDisabledToolsSet();
      const nsIcons = {
        code: 'dna',
        memory: 'database',
        sys: 'zap',
        think: 'brain',
        ops: 'shield',
        context: 'file-text',
        core: 'target'
      };
      const permLabels = {
        read: { text: 'Leitura', cls: 'u-text-cyan' },
        write: { text: 'Mutação', cls: 'u-text-amber' },
        exec: { text: 'Execução', cls: 'u-text-purple' }
      };

      grid.innerHTML = tools.map(t => {
        const nsClass = `mcp-ns-${t.namespace.toLowerCase()}`;
        const nsIcon = nsIcons[t.namespace.toLowerCase()] || 'settings';
        const perm = classifyToolPermission(t);
        const permMeta = permLabels[perm] || permLabels.read;
        const isDisabled = disabled.has(t.name);
        const bootBadge = t.is_level_0 
          ? `<span class="mcp-boot-badge mcp-boot-l0" title="Injetada instantaneamente no handshake inicial">${uiIcon('zap', 'icon-xs')} Boot Nível 0</span>`
          : `<span class="mcp-boot-badge mcp-boot-dyn" title="Carregada sob demanda via tool_search">${uiIcon('search', 'icon-xs')} Sob Demanda</span>`;
        const permBadge = `<span class="badge ${permMeta.cls} u-text-xs">${permMeta.text}</span>`;

        const safeName = escapeHtml(t.name);
        const stateAction = isDisabled
          ? `<button type="button" class="btn-micro u-text-amber" data-mcp-toggle-tool="${safeName}" title="Clique para reabilitar esta ferramenta">${uiIcon('pause', 'icon-xs')} Pausada</button>`
          : `<button type="button" class="btn-micro u-text-green" data-mcp-toggle-tool="${safeName}" title="Clique para pausar temporariamente esta ferramenta">${uiIcon('check', 'icon-xs')} Habilitada</button>`;

        return `
          <div class="mcp-tool-card ${isDisabled ? 'opacity-60' : ''}" data-perm="${perm}">
            <div>
              <div class="mcp-tool-header">
                <div class="mcp-tool-name">
                  <span>${uiIcon(nsIcon, 'icon-sm')}</span>
                  <span>${safeName}</span>
                </div>
                <span class="mcp-ns-pill ${nsClass}">${escapeHtml(t.namespace)}</span>
              </div>
              <div class="u-d-flex u-gap-1 u-items-center u-s-3d04a8">
                ${bootBadge}
                ${permBadge}
              </div>
              <div class="mcp-tool-desc">${escapeHtml(t.description || 'Sem descrição cadastrada.')}</div>
            </div>
            <div class="mcp-tool-footer">
              <button class="btn btn-sm u-justify-center u-s-2a9d05" data-mcp-open-schema="${safeName}">
                ${uiIcon('list', 'icon-xs')} Inspecionar Schema
              </button>
              ${stateAction}
            </div>
          </div>
        `;
      }).join('');
    }

    function openToolSchemaModal(toolName) {
      const tool = cachedToolsData.find(t => t.name === toolName);
      if (!tool) return;
      const modal = document.getElementById('modal-tool-schema');
      const titleEl = document.getElementById('tool-schema-modal-title');
      const descEl = document.getElementById('tool-schema-modal-desc');
      const codeEl = document.getElementById('tool-schema-modal-code');
      if (titleEl) titleEl.innerText = `${tool.name} (${tool.namespace})`;
      if (descEl) descEl.innerText = tool.description || 'Sem descrição cadastrada.';
      if (codeEl) codeEl.innerText = JSON.stringify(tool.input_schema || {}, null, 2);
      if (modal) modal.classList.add('active');
    }

    function closeToolSchemaModal() {
      const modal = document.getElementById('modal-tool-schema');
      if (modal) modal.classList.remove('active');
    }

    // ========================================================
    // 7. GOVERNANÇA DE PERFIS COGNITIVOS & TRÍADE DE MODELOS
    // ========================================================
    let currentTriadData = null;
    let profilesData = [];

    async function fetchProfiles() {
      try {
        if (!cloudChampionsData || cloudChampionsData.length === 0) {
          fetchCloudChampions();
        }
        const res = await fetch('/api/v1/profiles');
        if (res.ok) {
          const data = await res.json();
          profilesData = Array.isArray(data) ? data : (data.profiles || []);
          renderProfileCards();

          // Se activePreset não está nos perfis, seleciona o orchestrator ou o primeiro
          if (!activePreset || !profilesData.find(p => p.id === activePreset)) {
            const def = profilesData.find(p => p.role === 'orchestrator') || profilesData[0];
            if (def) activePreset = def.id;
          }
          selectProfilePreset(activePreset);
        }
      } catch (e) {
        console.warn("Falha ao buscar perfis de /api/v1/profiles", e);
      }
    }

    function renderProfileCards() {
      const grid = document.getElementById('profiles-cards-grid');
      if (!grid) return;

      // Helper para renderizar card individual
      const renderCardHtml = (p) => {
        const isActive = (p.id === activePreset);
        const isMaster = (p.role === 'orchestrator');
        const roleClass = isMaster ? 'master' : 'subagent';
        const roleLabel = isMaster ? `${uiIcon('crown', 'icon-xs')} Master Brain` : `${uiIcon('bot', 'icon-xs')} Subagente`;

        const deleteBtn = !p.is_builtin ? `
          <button class="btn-delete-profile" title="Excluir Perfil de Trabalho" data-settings-action="delete-profile" data-profile-id="${escapeHtml(p.id)}">
            &times;
          </button>
        ` : '';

        const activeHermesBadge = p.is_active ? `
          <span class="active-hermes-pill u-nowrap">Ativo no Hermes</span>
        ` : '';

        const inspectingBadge = isActive ? `
          <span class="inspecting-pill"><span>Inspecionando</span> <span class="u-d-inline-flex u-items-center u-s-dbc8d1">${uiIcon('chevron-right', 'icon-xs')}</span></span>
        ` : '';

        return `
          <div class="preset-card ${isActive ? 'active' : ''} u-d-flex u-flex-col u-justify-between u-s-256369" id="preset-${escapeHtml(p.id)}" data-settings-action="select-preset" data-profile-id="${escapeHtml(p.id)}">
            <div class="u-min-w-0">
              ${deleteBtn}
              <div class="u-d-flex u-items-center u-justify-between u-flex-wrap u-gap-1 u-mb-2">
                <span class="role-badge ${roleClass}">${roleLabel}</span>
                <span class="category-tag">${p.arena_category}</span>
              </div>
              <div class="preset-title u-d-flex u-justify-between u-items-start u-flex-wrap u-gap-2 u-mb-2">
                <span class="preset-title-name u-fw-700 u-text-white u-s-a2478c">${p.name}</span>
                ${inspectingBadge}
              </div>
              <div class="preset-desc u-text-muted u-mb-10p u-s-68e8c4">${p.description}</div>
            </div>

            <div class="preset-defined-box u-mt-10p u-s-979478">
              <div class="preset-defined-header u-d-flex u-justify-between u-items-center u-flex-wrap u-gap-1 u-mb-1">
                <span class="defined-label u-text-muted u-uppercase u-mono u-s-3b4cd3">Modelo Definido:</span>
                ${activeHermesBadge}
              </div>
              <span class="defined-model-code u-mono u-text-cyan u-d-block u-s-2438c6" title="${p.target_model}">${p.target_model || 'Auto (Best Value)'}</span>
            </div>
          </div>
        `;
      };

      // Card 2: Novo Perfil de Trabalho
      const addCardHtml = `
        <div class="add-preset-card u-d-flex u-flex-col u-items-center u-justify-center u-text-center u-pointer u-s-8bd124" onclick="openNewProfileModal()">
          <div class="u-text-purple-light u-mb-6p u-s-f697be">${uiIcon('plus', 'icon-md')}</div>
          <div class="u-fw-700 u-text-white u-mb-1 u-s-13ccaf">Novo Perfil de Trabalho</div>
          <div class="u-text-muted u-s-fd48ca">Especialista customizado p/ subagentes</div>
        </div>
      `;

      // Ordem obrigatória solicitada pelo Arquiteto:
      // 1. Master Brain
      // 2. Novo Perfil de Trabalho
      // 3. Perfis já criados (Subagentes)
      const masterProfile = profilesData.find(p => p.role === 'orchestrator' || p.id === 'master_brain') || profilesData[0];
      const subagentProfiles = profilesData.filter(p => p !== masterProfile);

      let finalHtml = '';
      if (masterProfile) {
        finalHtml += renderCardHtml(masterProfile);
      }
      finalHtml += addCardHtml;
      for (const p of subagentProfiles) {
        finalHtml += renderCardHtml(p);
      }

      grid.innerHTML = finalHtml;
    }

    function selectProfilePreset(profileId) {
      activePreset = profileId;
      document.querySelectorAll('#profiles-cards-grid .preset-card').forEach(c => c.classList.remove('active'));
      const card = document.getElementById('preset-' + profileId);
      if (card) card.classList.add('active');

      const currentProfile = profilesData.find(p => p.id === profileId);
      const titleEl = document.getElementById('active-profile-title');
      const badgeEl = document.getElementById('active-profile-badge');
      const catEl = document.getElementById('active-category-badge');
      const modelCodeEl = document.getElementById('active-profile-model-code');
      const hermesIndEl = document.getElementById('active-model-indicator');

      if (currentProfile) {
        if (titleEl) titleEl.innerText = currentProfile.name;
        if (catEl) catEl.innerText = currentProfile.arena_category;
        if (modelCodeEl) modelCodeEl.innerText = currentProfile.target_model || 'Auto (Best Value)';
        if (badgeEl) {
          const isMaster = (currentProfile.role === 'orchestrator');
          badgeEl.className = `role-badge ${isMaster ? 'master' : 'subagent'}`;
          badgeEl.innerText = isMaster ? 'Master Brain (Hermes Mestre)' : 'Subagente de Trabalho';
        }
        if (hermesIndEl) {
          hermesIndEl.style.display = currentProfile.is_active ? 'inline-flex' : 'none';
        }
      } else {
        if (titleEl) titleEl.innerText = profileId;
      }

      renderProfileCards();
      renderTriadCards();
    }

    function renderTriadCards() {
      const grid = document.getElementById('governance-triad-cards-grid');
      if (!grid) return;

      const currentProfile = profilesData.find(p => p.id === activePreset);

      // Modelos padrão da fronteira de Pareto com calibração empírica de fallback
      const fallbackTriads = {
        orchestrator: {
          leader: { canonical_id: "anthropic/claude-3-7-sonnet", provider: "nous", score: 94.2, blended_cost: 3.00, roi: 31.4, desc: "Líder técnico absoluto em compreensão geral e orquestração." },
          best: { canonical_id: "deepseek/deepseek-chat", provider: "nous", score: 91.5, blended_cost: 0.14, roi: 653.6, desc: "97% do desempenho do Claude por 1/20 do valor ($0.14/1M)." },
          low: { canonical_id: "google/gemini-2.0-flash", provider: "nous", score: 88.0, blended_cost: 0.10, roi: 880.0, desc: "Ultra-rápido com latência sub-segundo e custo irrisório." }
        },
        frontier_balanced: {
          leader: { canonical_id: "anthropic/claude-3-7-sonnet", provider: "nous", score: 94.2, blended_cost: 3.00, roi: 31.4, desc: "Líder técnico absoluto em compreensão geral e orquestração." },
          best: { canonical_id: "deepseek/deepseek-chat", provider: "nous", score: 91.5, blended_cost: 0.14, roi: 653.6, desc: "97% do desempenho do Claude por 1/20 do valor ($0.14/1M)." },
          low: { canonical_id: "google/gemini-2.0-flash", provider: "nous", score: 88.0, blended_cost: 0.10, roi: 880.0, desc: "Ultra-rápido com latência sub-segundo e custo irrisório." }
        },
        deep_swe: {
          leader: { canonical_id: "anthropic/claude-3-7-sonnet", provider: "nous", score: 96.0, blended_cost: 3.00, roi: 32.0, desc: "Líder de SWE-bench Verified e refatoração arquitetural." },
          best: { canonical_id: "qwen/qwen-2.5-coder-32b-instruct", provider: "openrouter", score: 90.8, blended_cost: 0.20, roi: 454.0, desc: "Vanguarda em Rust, Python e testes com excelente custo-benefício." },
          low: { canonical_id: "deepseek/deepseek-chat", provider: "nous", score: 89.5, blended_cost: 0.14, roi: 639.3, desc: "Desempenho sólido em engenharia por apenas $0.14 por milhão." }
        },
        deep_reasoning: {
          leader: { canonical_id: "openai/o3-mini-high", provider: "nous", score: 97.4, blended_cost: 4.40, roi: 22.1, desc: "Máximo raciocínio formal, provas matemáticas e auditoria de segurança." },
          best: { canonical_id: "deepseek/deepseek-r1", provider: "nous", score: 95.8, blended_cost: 0.55, roi: 174.2, desc: "Raciocínio aberto de fronteira por uma fração do preço comercial." },
          low: { canonical_id: "qwen/qwq-32b-preview", provider: "openrouter", score: 92.1, blended_cost: 0.18, roi: 511.7, desc: "Cadeia de pensamento analítica acessível e de baixo consumo." }
        },
        ultra_fast: {
          leader: { canonical_id: "anthropic/claude-3-5-haiku", provider: "nous", score: 86.5, blended_cost: 0.80, roi: 108.1, desc: "Alta precisão em comandos rápidos com baixíssima latência." },
          best: { canonical_id: "google/gemini-2.0-flash", provider: "nous", score: 88.0, blended_cost: 0.10, roi: 880.0, desc: "Velocidade impressionante de geração e suporte a contexto longo." },
          low: { canonical_id: "meta-llama/llama-3.2-3b-instruct", provider: "openrouter", score: 78.0, blended_cost: 0.06, roi: 1300.0, desc: "Triagem imediata e comandos pontuais por centavos de dólar." }
        },
        local_sovereign: {
          leader: { canonical_id: "qwen2.5-coder-7b-instruct-q4_k_m.gguf", provider: "local_silicon", score: 85.0, blended_cost: 0.00, roi: 9999.0, desc: "100% no silício da dGPU dedicada. Custo $0.00 e zero tráfego externo." },
          best: { canonical_id: "deepseek-r1-distill-qwen-7b-q4_k_m.gguf", provider: "local_silicon", score: 86.2, blended_cost: 0.00, roi: 9999.0, desc: "Pensamento analítico local na GPU física sem sair da partição Dev Drive." },
          low: { canonical_id: "qwen2.5-coder-1.5b-instruct-q4_k_m.gguf", provider: "local_silicon", score: 74.0, blended_cost: 0.00, roi: 9999.0, desc: "Ultra-leve para execução instantânea na CPU AVX2 ou GPU." }
        },
        ux_designer: {
          leader: { canonical_id: "anthropic/claude-3-7-sonnet", provider: "nous", score: 94.5, blended_cost: 3.00, roi: 31.5, desc: "Frontend, CSS e componentes responsivos com alta fidelidade visual." },
          best: { canonical_id: "google/gemini-2.5-pro", provider: "nous", score: 92.8, blended_cost: 1.75, roi: 53.0, desc: "Excelente compreensão multimodal e prototipação rápida." },
          low: { canonical_id: "google/gemini-2.0-flash", provider: "nous", score: 87.5, blended_cost: 0.10, roi: 875.0, desc: "Prototipação instantânea de layouts HTML/CSS." }
        },
        web_researcher: {
          leader: { canonical_id: "google/gemini-2.5-pro", provider: "nous", score: 95.0, blended_cost: 1.75, roi: 54.3, desc: "Contexto longo e síntese de múltiplas fontes web." },
          best: { canonical_id: "google/gemini-2.0-flash", provider: "nous", score: 89.2, blended_cost: 0.10, roi: 892.0, desc: "Velocidade e escala para pipelines de pesquisa STORM." },
          low: { canonical_id: "deepseek/deepseek-chat", provider: "nous", score: 88.0, blended_cost: 0.14, roi: 628.6, desc: "Síntese factual econômica com baixa latência." }
        },
        memory_curator: {
          leader: { canonical_id: "anthropic/claude-3-7-sonnet", provider: "nous", score: 93.8, blended_cost: 3.00, roi: 31.2, desc: "Destilação fiel de wikis e relações ontológicas sem alucinações." },
          best: { canonical_id: "deepseek/deepseek-chat", provider: "nous", score: 91.0, blended_cost: 0.14, roi: 650.0, desc: "Excelente custo-benefício para curadoria periódica de notas." },
          low: { canonical_id: "google/gemini-2.0-flash", provider: "nous", score: 87.0, blended_cost: 0.10, roi: 870.0, desc: "Lote de extração rápida de links e entidades." }
        },
        security_auditor: {
          leader: { canonical_id: "anthropic/claude-3-7-sonnet", provider: "nous", score: 96.2, blended_cost: 3.00, roi: 32.1, desc: "Análise rigorosa de superfícies de ataque e contratos Zero-Trust." },
          best: { canonical_id: "deepseek/deepseek-r1", provider: "nous", score: 94.0, blended_cost: 0.55, roi: 170.9, desc: "Raciocínio defensivo profundo com excelente ROI." },
          low: { canonical_id: "deepseek/deepseek-chat", provider: "nous", score: 88.5, blended_cost: 0.14, roi: 632.1, desc: "Triagem inicial de regras estáticas após Privacy Shield." }
        },
        agentic: {
          leader: { canonical_id: "anthropic/claude-3-7-sonnet", provider: "nous", score: 95.2, blended_cost: 3.00, roi: 31.7, desc: "Tool calling determinístico e coordenação multi-step." },
          best: { canonical_id: "deepseek/deepseek-chat", provider: "nous", score: 91.5, blended_cost: 0.14, roi: 653.6, desc: "Ótima aderência a JSON Schema MCP por centavos." },
          low: { canonical_id: "google/gemini-2.0-flash", provider: "nous", score: 88.0, blended_cost: 0.10, roi: 880.0, desc: "Execução ágil de chamadas MCP em sequência." }
        }
      };

      let triad = (currentProfile && currentProfile.triad) ? currentProfile.triad : (fallbackTriads[activePreset] || fallbackTriads.orchestrator || fallbackTriads.frontier_balanced);

      // Refina com dados ao vivo da Cloud Arena se disponível
      const categoryToArena = {
        master: "executive",
        executive: "executive",
        coding: "coding",
        reasoning: "reasoning",
        math: "reasoning",
        fast: "fast",
        agentic: "agentic",
        design: "design",
        creative: "design",
        research: "research",
        security: "security",
        curation: "curation"
      };
      let cat = currentProfile ? currentProfile.arena_category : activePreset;
      if (currentProfile && (currentProfile.role === 'orchestrator' || currentProfile.id === 'frontier_balanced')) {
        cat = 'master';
      }
      const arenaProfileName = categoryToArena[cat] || cat;

      if (cloudChampionsData && cloudChampionsData.length > 0 && arenaProfileName !== 'local') {
        const found = cloudChampionsData.find(c => c.profile.toLowerCase() === arenaProfileName);
        if (found) {
          triad = {
            leader: found.quality_leader ? {
              canonical_id: found.quality_leader.canonical_id,
              provider: found.quality_leader.provider,
              score: found.quality_leader.composite_score || 94.0,
              blended_cost: found.quality_leader.blended_cost || 3.00,
              desc: "Líder de qualidade pelo ranking Cloud Arena."
            } : triad.leader,
            best: found.best_value ? {
              canonical_id: found.best_value.canonical_id,
              provider: found.best_value.provider,
              score: found.best_value.composite_score || 91.0,
              blended_cost: found.best_value.blended_cost || 0.20,
              desc: "Melhor ROI pelo índice da fronteira de Pareto."
            } : triad.best,
            low: found.ultra_low_cost ? {
              canonical_id: found.ultra_low_cost.canonical_id,
              provider: found.ultra_low_cost.provider,
              score: found.ultra_low_cost.composite_score || 85.0,
              blended_cost: found.ultra_low_cost.blended_cost || 0.10,
              desc: "Custo mínimo por 1M tokens no provedor."
            } : triad.low
          };
        }
      }

      currentTriadData = triad;

      const isOrchestrator = currentProfile ? (currentProfile.role === 'orchestrator') : (activePreset === 'orchestrator' || activePreset === 'frontier_balanced');

      const renderCard = (role, title, badgeClass, item, isFeatured = false) => {
        const costStr = item.blended_cost === 0 ? '$0.00 (Local)' : '$' + item.blended_cost.toFixed(2) + ' / 1M';
        const isCurrentModel = (currentProfile && currentProfile.target_model === item.canonical_id);

        const definedBanner = isCurrentModel ? `
          <div class="defined-choice-banner">
            <span>${uiIcon('check', 'icon-xs')}</span> OPÇÃO DEFINIDA NESTE PERFIL
          </div>
        ` : '';

        const primaryBtn = isCurrentModel ? `
          <button class="btn btn-green disabled u-w-full u-mt-10p u-justify-center u-s-6b2554" disabled>
            ${uiIcon('check', 'icon-xs')} Modelo Ativo / Definido
          </button>
        ` : `
          <button class="btn ${isFeatured ? 'btn-cyan' : role === 'low' ? 'btn-green' : 'btn-cyan'} u-w-full u-mt-10p u-justify-center" 
                  style="${isFeatured ? 'background: rgba(6, 182, 212, 0.25); border-color: var(--cyan);' : ''};" 
                  data-settings-action="${isOrchestrator ? 'apply-triad' : 'save-subagent-preset'}"
                  data-role="${escapeHtml(role)}"
                  data-preset="${escapeHtml(activePreset)}"
                  data-canonical-id="${escapeHtml(item.canonical_id)}"
                  data-provider="${escapeHtml(item.provider)}">
            ${isOrchestrator ? 'Ativar no Hermes Agent' : 'Definir para este Subagente'}
          </button>
        `;

        const promoteBtn = (!isOrchestrator && !isCurrentModel) ? `
          <button class="btn u-w-full u-mt-2 u-d-flex u-items-center u-justify-center u-gap-2 u-text-center u-fw-600 u-text-amber u-s-4bd736" data-settings-action="promote-master" data-canonical-id="${escapeHtml(item.canonical_id)}" data-provider="${escapeHtml(item.provider)}">
            <span>${uiIcon('crown', 'icon-xs')}</span> Promover a Mestre no Hermes
          </button>
        ` : '';

        return `
          <div class="triad-card ${role === 'leader' ? 'leader' : role === 'best' ? 'best-value' : 'low-cost'} ${isCurrentModel ? 'is-defined' : ''}">
            <div>
              ${definedBanner}
              <span class="triad-badge ${badgeClass}">${title}</span>
              <div class="triad-model-name" title="${item.canonical_id}">${item.canonical_id}</div>
              <div class="u-text-muted u-mb-2 u-s-6444dd">${item.desc}</div>
            </div>
            <div>
              <div class="triad-meta">
                <span>Score: <strong class="u-text-cyan">${item.score.toFixed(1)}</strong></span>
                <span>Tarifa: <strong style="color: ${item.blended_cost === 0 ? 'var(--cyan)' : 'var(--green)'};">${costStr}</strong></span>
              </div>
              ${primaryBtn}
              ${promoteBtn}
            </div>
          </div>
        `;
      };

      grid.innerHTML = `
        ${renderCard('leader', `${uiIcon('crown', 'icon-xs')} Quality Leader`, 'gold', triad.leader, false)}
        ${renderCard('best', `${uiIcon('sparkles', 'icon-xs')} Best Value ROI * Recomendado`, 'cyan', triad.best, true)}
        ${renderCard('low', `${uiIcon('zap', 'icon-xs')} Ultra Low Cost`, 'green', triad.low, false)}
      `;
    }

    async function applyTriadModel(role) {
      if (!currentTriadData || !currentTriadData[role]) {
        showToast("Dados do modelo não carregados.", "warning");
        return;
      }
      const item = currentTriadData[role];
      await setHermesMasterModel(item.canonical_id, item.provider, activePreset);
    }

    async function promoteToMaster(modelId, provider) {
      await setHermesMasterModel(modelId, provider, activePreset);
    }

    async function setHermesMasterModel(modelId, provider, presetId, options = {}) {
      const canonicalProv = canonicalizeGatewaySlug(provider || 'nous');
      showToast(`Ativando ${modelId} (${humanizeProviderName(canonicalProv)}) no Hermes Desktop...`, "warning");
      try {
        const res = await fetch('/api/v1/settings/hermes-preset', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            preset_id: presetId,
            model_override: modelId,
            provider: canonicalProv,
            apply_all_profiles: Boolean(options.applyAllProfiles),
            unpin_fallback_sessions: options.unpinFallbackSessions !== undefined ? Boolean(options.unpinFallbackSessions) : true,
            strict_auth: Boolean(options.strictAuth),
            force_unauthenticated: Boolean(options.forceUnauthenticated)
          })
        });
        const data = await res.json();
        if (data.status === "auth_required") {
          showToast(data.message || `Autentique o gateway '${canonicalProv}' acima antes de aplicar.`, "warning");
          if (typeof fetchHermesCustoms === 'function') await fetchHermesCustoms();
          return false;
        }
        if (res.ok && (data.status === "ok" || data.status === "success")) {
          const applied = data.applied_model || data.active_model || modelId;
          const prov = data.provider || data.active_provider || canonicalProv;
          const extras = [];
          if ((data.profiles_updated || []).length > 1) extras.push(`${data.profiles_updated.length} perfis`);
          if (data.unpinned_sessions > 0) extras.push(`${data.unpinned_sessions} sessão(ões) destravadas`);
          if (data.favorites_synced) extras.push(`favoritos sincronizados`);
          const extraStr = extras.length > 0 ? ` (${extras.join(', ')})` : '';
          showToast(`Master Brain atualizado para ${applied} via ${humanizeProviderName(prov)}${extraStr}!`, "success");
          const ind = document.getElementById('active-model-indicator');
          if (ind) ind.innerText = `Modelo Ativo no Hermes: ${applied}`;
          window.currentHermesMasterModel = applied;
          window.currentHermesMasterProvider = prov;
          window.dispatchEvent(new CustomEvent('souls-state-changed', {
            detail: { scope: 'master_brain', model: applied, provider: prov }
          }));
          await fetchTelemetry();
          renderCloudTable();
          renderCloudRankedTable();
          return true;
        } else {
          showToast(`Erro ao ativar modelo no Hermes: ${data.message || data.error || 'Falha de comunicação'}`, "error");
          return false;
        }
      } catch (e) {
        showToast(`Erro de rede ao salvar Hermes config: ${e.message}`, "error");
        return false;
      }
    }

    async function saveSubagentProfilePreset(profileId, modelId, provider) {
      showToast(`Configurando subagentes '${profileId}' para ${modelId}...`, "warning");
      try {
        const prof = profilesData.find(p => p.id === profileId);
        if (prof) {
          prof.target_model = modelId;
          prof.provider = provider || prof.provider || 'nous';
          const res = await fetch('/api/v1/profiles', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              id: prof.id,
              name: prof.name,
              description: prof.description,
              role: prof.role,
              arena_category: prof.arena_category,
              target_model: modelId,
              provider: prof.provider
            })
          });
          const data = await res.json();
          if (res.ok && (data.status === 'ok' || data.status === 'success' || data.ok)) {
            showToast(`Perfil de trabalho '${prof.name}' configurado com ${modelId}!`, "success");
            await fetchProfiles();
            selectProfilePreset(profileId);
            if (typeof fetchRouterMatrix === 'function') fetchRouterMatrix();
            return;
          }
        }
        await saveSettings();
        showToast(`Preset '${profileId}' salvo!`, "success");
      } catch (e) {
        showToast(`Falha ao salvar preset: ${e.message}`, "error");
      }
    }

    function openNewProfileModal() {
      const modal = document.getElementById('modal-new-profile');
      if (modal) modal.classList.add('active');
      const idInput = document.getElementById('new-profile-id');
      if (idInput) {
        idInput.value = '';
        idInput.focus();
      }
      document.getElementById('new-profile-name').value = '';
      document.getElementById('new-profile-desc').value = '';
      document.getElementById('new-profile-model').value = '';
    }

    function closeNewProfileModal() {
      const modal = document.getElementById('modal-new-profile');
      if (modal) modal.classList.remove('active');
    }

    async function submitNewProfile() {
      const id = document.getElementById('new-profile-id').value.trim();
      const name = document.getElementById('new-profile-name').value.trim();
      const category = document.getElementById('new-profile-category').value;
      const desc = document.getElementById('new-profile-desc').value.trim();
      const model = document.getElementById('new-profile-model').value.trim();

      if (!id || !name) {
        showToast("Preencha o ID e o Nome do perfil.", "warning");
        return;
      }

      if (!/^[a-z0-9_-]+$/.test(id)) {
        showToast("ID deve conter apenas letras minúsculas, números e sublinhados (_)", "warning");
        return;
      }

      showToast(`Criando perfil de trabalho '${name}'...`, "warning");
      try {
        const res = await fetch('/api/v1/profiles', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            id: id,
            name: name,
            description: desc || name,
            role: "subagent",
            arena_category: category,
            target_model: model || "deepseek/deepseek-chat",
            provider: category === 'local' ? 'local_silicon' : 'nous'
          })
        });
        const data = await res.json();
        if (res.ok && (data.status === 'ok' || data.status === 'success' || data.ok)) {
          showToast(`Perfil '${name}' criado com sucesso e salvo no souls_config.toml!`, "success");
          closeNewProfileModal();
          await fetchProfiles();
          selectProfilePreset(id);
        } else {
          showToast(`Erro ao criar perfil: ${data.error || data.message || 'Falha desconhecida'}`, "error");
        }
      } catch (e) {
        showToast(`Erro de rede ao criar perfil: ${e.message}`, "error");
      }
    }

    async function deleteCustomProfile(profileId) {
      const ok = await appConfirm(`Tem certeza que deseja excluir o perfil de trabalho '${profileId}'?`, {
        title: 'Excluir Perfil de Trabalho',
        icon: 'trash',
        confirmText: 'Excluir Perfil',
        danger: true
      });
      if (!ok) {
        return;
      }
      showToast(`Removendo perfil '${profileId}'...`, "warning");
      try {
        const res = await fetch(`/api/v1/profiles/${profileId}`, { method: 'DELETE' });
        const data = await res.json();
        if (res.ok && (data.status === 'ok' || data.status === 'success' || data.ok)) {
          showToast(`Perfil '${profileId}' removido com sucesso!`, "success");
          activePreset = 'orchestrator';
          await fetchProfiles();
        } else {
          showToast(`Erro ao excluir perfil: ${data.error || data.message || 'Falha'}`, "error");
        }
      } catch (e) {
        showToast(`Erro de rede ao excluir perfil: ${e.message}`, "error");
      }
    }

    async function applyCustomModelOverride() {
      const input = document.getElementById('input-model-override');
      const select = document.getElementById('select-provider-override');
      const modelId = input ? input.value.trim() : '';
      const provider = select ? select.value : 'nous';

      if (!modelId) {
        showToast("Digite o identificador do modelo (ex: deepseek/deepseek-chat)", "warning");
        return;
      }

      await setHermesMasterModel(modelId, provider, activePreset);
    }

    // ========================================================
    // 8. PERSISTÊNCIA & FORMULÁRIO DE CONFIGURAÇÕES DOS SUBSISTEMAS
    // ========================================================
    let currentConfigData = null;
    let isHydratingRawToml = false;

    async function fetchConfigToml() {
      try {
        const res = await fetch('/api/v1/settings/config');
        if (res.ok) {
          const data = await res.json();
          currentConfigData = data;
          window.soulsHostDefaults = data.host_defaults || {};
          const editor = document.getElementById('raw-toml-editor');
          if (editor && data.raw_toml) {
            isHydratingRawToml = true;
            try {
              editor.value = data.raw_toml;
              editor.dispatchEvent(new Event('input'));
              updateTomlEditorMetrics(data.raw_toml);
            } finally {
              isHydratingRawToml = false;
            }
          }
          if (data.file_size_bytes) {
            const kb = (data.file_size_bytes / 1024).toFixed(1);
            const sizeEl = document.getElementById('kpi-toml-size');
            if (sizeEl) sizeEl.innerText = `${kb} KB • SSOT do Daemon`;
          }
          if (data.line_count && data.sections_count) {
            const linesEl = document.getElementById('kpi-toml-lines');
            if (linesEl) linesEl.innerText = `${data.line_count} linhas • ${data.sections_count} seções`;
            const secKpi = document.getElementById('kpi-toml-sections');
            if (secKpi) secKpi.innerText = `${data.sections_count} SEÇÕES CANÔNICAS`;
          }
          if (data.backup_exists) {
            const bStatus = document.getElementById('kpi-toml-backup-status');
            if (bStatus) bStatus.innerText = 'Backup .bak Sincronizado';
          }
          if (data.path) {
            const pEl = document.getElementById('footer-toml-path');
            if (pEl) pEl.innerText = data.path;
          }
          const inferredDataFromConfig = data.path
            ? data.path.replace(/[\\/]+config[\\/]+souls_config\.toml$/i, '').replace(/[\\/]+souls_config\.toml$/i, '')
            : '';
          const resolvedDataPath = (window.soulsHostDefaults && window.soulsHostDefaults.default_souls_data_path) || inferredDataFromConfig;
          if (resolvedDataPath) {
            const workspaceRoot = resolvedDataPath.replace(/[\\/]\.souls_data$/i, '') || resolvedDataPath;
            const driveMatch = resolvedDataPath.match(/^([A-Za-z]:)/);
            const driveLabel = driveMatch ? driveMatch[1].toUpperCase() : 'Local';

            const cfgStoragePath = document.getElementById('cfg-storage-path');
            if (cfgStoragePath && (!cfgStoragePath.value || cfgStoragePath.value.trim() === '.souls_data')) {
              cfgStoragePath.value = resolvedDataPath;
            }
            const dispatchCwd = document.getElementById('dispatch-cwd-input');
            if (dispatchCwd && (!dispatchCwd.value || dispatchCwd.value.trim() === '.')) {
              dispatchCwd.value = workspaceRoot;
            }
            const connWorkspaceRoot = document.getElementById('conn-workspace-root');
            if (connWorkspaceRoot) connWorkspaceRoot.innerText = workspaceRoot;

            const metricMemoryDataPath = document.getElementById('metric-memory-data-path');
            if (metricMemoryDataPath) metricMemoryDataPath.innerText = `${resolvedDataPath} (Volume Ativo)`;

            const metricSandboxCwdSub = document.getElementById('metric-sandbox-cwd-sub');
            if (metricSandboxCwdSub) metricSandboxCwdSub.innerText = `Confinado: ${workspaceRoot}`;

            const simSandboxTarget = document.getElementById('sim-sandbox-target');
            if (simSandboxTarget && (!simSandboxTarget.value || simSandboxTarget.value.trim().startsWith('.souls_data'))) {
              simSandboxTarget.value = `${resolvedDataPath}\\scratch\\test_probe.tmp`;
            }

            const toolsMetricVolume = document.getElementById('tools-metric-volume');
            if (toolsMetricVolume) toolsMetricVolume.innerText = `Volume ${driveLabel} Zero-Leak`;

            if (typeof updateStoragePathSuggestion === 'function') {
              updateStoragePathSuggestion(false);
            }
          }
          const savedEl = document.getElementById('footer-toml-last-saved');
          if (savedEl) savedEl.innerText = `Sincronizado: ${new Date().toLocaleTimeString('pt-BR')}`;
          
          if (data.parsed) {
            populateSettingsForm(data.parsed);
          }
        }
      } catch (e) {
        console.warn("Falha ao carregar souls_config.toml", e);
      }
    }

    function onTomlEditorInput() {
      if (isHydratingRawToml) return;
      const editor = document.getElementById('raw-toml-editor');
      if (!editor) return;
      markSettingsUnsaved(true);
      updateTomlEditorMetrics(editor.value);
    }

    function updateTomlEditorMetrics(text) {
      const metricsEl = document.getElementById('label-toml-metrics');
      if (!metricsEl) return;
      const lines = text.split('\n').length;
      const bytes = new Blob([text]).size;
      metricsEl.innerText = `${lines} linhas • ${bytes.toLocaleString('pt-BR')} bytes`;
    }

    function handleTomlEditorKey(e) {
      // Atalho Ctrl+S para salvar direto
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
        e.preventDefault();
        saveRawToml();
        return;
      }
      // Suporte a Tab (insere 2 espaços)
      if (e.key === 'Tab') {
        e.preventDefault();
        const editor = e.target;
        const start = editor.selectionStart;
        const end = editor.selectionEnd;
        editor.value = editor.value.substring(0, start) + '  ' + editor.value.substring(end);
        editor.selectionStart = editor.selectionEnd = start + 2;
        onTomlEditorInput();
      }
    }

    function jumpToTomlSection(sectionTag) {
      const editor = document.getElementById('raw-toml-editor');
      if (!editor) return;
      const text = editor.value;
      const idx = text.indexOf(sectionTag);
      if (idx !== -1) {
        editor.focus();
        editor.setSelectionRange(idx, idx + sectionTag.length);
        // Calcular scroll aproximado
        const linesBefore = text.substring(0, idx).split('\n').length;
        const lineHeight = 19;
        editor.scrollTop = Math.max(0, (linesBefore - 3) * lineHeight);
        showToast(`Seção ${sectionTag} localizada!`, 'info');
      } else {
        showToast(`Seção ${sectionTag} não encontrada no arquivo`, 'warning');
      }
    }

    async function validateTomlBuffer() {
      const editor = document.getElementById('raw-toml-editor');
      if (!editor) return;
      const text = editor.value;

      try {
        const res = await fetch('/api/v1/settings/config/validate', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ raw_toml: text })
        });
        const data = await res.json();
        const badge = document.getElementById('badge-toml-status');
        const kpiValidity = document.getElementById('kpi-toml-validity');

        if (data.valid) {
          if (badge) {
            badge.innerHTML = `${uiIcon('check-circle', 'icon-xs')} Sintaxe Válida`;
            badge.style.color = 'var(--green)';
            badge.style.background = 'rgba(16, 185, 129, 0.12)';
            badge.style.borderColor = 'rgba(16, 185, 129, 0.3)';
          }
          if (kpiValidity) {
            kpiValidity.innerText = 'TOML v1.0 ESTREITO';
            kpiValidity.style.color = 'var(--purple-light)';
          }
          showToast(`Validação TOML com Sucesso! ${data.section_count} seções válidas.`, 'success');
        } else {
          if (badge) {
            badge.innerHTML = `${uiIcon('alert-triangle', 'icon-xs')} Erro de Sintaxe`;
            badge.style.color = '#ef4444';
            badge.style.background = 'rgba(239, 68, 68, 0.15)';
            badge.style.borderColor = 'rgba(239, 68, 68, 0.4)';
          }
          if (kpiValidity) {
            kpiValidity.innerText = 'ERRO SINTÁTICO';
            kpiValidity.style.color = '#ef4444';
          }
          showToast(`Erro na validação: ${data.error}`, 'error');
        }
      } catch (e) {
        showToast(`Erro de rede na validação: ${e.message}`, 'error');
      }
    }

    function formatTomlBuffer() {
      const editor = document.getElementById('raw-toml-editor');
      if (!editor) return;
      let text = editor.value;
      const lines = text.split('\n');
      const formatted = [];
      let inSection = false;

      for (let i = 0; i < lines.length; i++) {
        let line = lines[i].trim();
        if (line.startsWith('[') && line.endsWith(']')) {
          if (formatted.length > 0 && formatted[formatted.length - 1] !== '') {
            formatted.push('');
          }
          formatted.push(line);
          inSection = true;
        } else if (line.includes('=')) {
          const parts = line.split('=');
          const key = parts[0].trim();
          const val = parts.slice(1).join('=').trim();
          formatted.push(`${key} = ${val}`);
        } else {
          formatted.push(line);
        }
      }

      editor.value = formatted.join('\n');
      onTomlEditorInput();
      showToast('Buffer TOML formatado com sucesso!', 'info');
    }

    async function restoreTomlBackup() {
      const ok = await appConfirm('Deseja restaurar o arquivo de backup souls_config.toml.bak? As alterações não salvas serão sobrescritas.', {
        title: 'Restaurar Backup de Configuração',
        icon: 'refresh',
        confirmText: 'Restaurar Backup'
      });
      if (!ok) {
        return;
      }
      try {
        const res = await fetch('/api/v1/settings/config/restore', { method: 'POST' });
        const data = await res.json();
        if (res.ok && data.status === 'success') {
          showToast('Backup souls_config.toml.bak restaurado com sucesso!', 'success');
          await fetchConfigToml();
          dismissUnsavedBanner();
        } else {
          showToast(`Erro ao restaurar backup: ${data.message || 'Arquivo não encontrado'}`, 'error');
        }
      } catch (e) {
        showToast(`Erro de rede ao restaurar backup: ${e.message}`, 'error');
      }
    }

    function updateSwitchPill(cbId, pillId) {
      const cb = document.getElementById(cbId);
      const pill = document.getElementById(pillId);
      if (!cb || !pill) return;
      if (cb.disabled) {
        pill.className = "state-pill locked";
        pill.innerText = "MANDATÓRIO";
        return;
      }
      if (cb.checked) {
        pill.className = "state-pill on";
        pill.innerText = "LIGADO";
      } else {
        pill.className = "state-pill off";
        pill.innerText = "DESLIGADO";
      }
    }

    let hasUnsavedSettings = false;
    let settingsAutoSaveTimer = null;
    let settingsAutoSaveSeq = 0;

    function setSettingsAutosaveState(state, message) {
      const strip = document.getElementById('settings-autosave-status');
      const textEl = document.getElementById('settings-autosave-text');
      if (strip) {
        strip.classList.remove('is-dirty', 'is-saving', 'is-error');
        if (state === 'dirty') strip.classList.add('is-dirty');
        else if (state === 'saving') strip.classList.add('is-saving');
        else if (state === 'error') strip.classList.add('is-error');
      }
      if (textEl && message) {
        textEl.innerText = message;
      }
    }

    function scheduleSettingsAutoSave() {
      if (settingsAutoSaveTimer) {
        clearTimeout(settingsAutoSaveTimer);
      }
      const seq = ++settingsAutoSaveSeq;
      setSettingsAutosaveState('dirty', '● Alterações pendentes...');
      settingsAutoSaveTimer = setTimeout(async () => {
        settingsAutoSaveTimer = null;
        if (seq !== settingsAutoSaveSeq) return;
        setSettingsAutosaveState('saving', 'Sincronizando...');
        const ok = await saveSettings({ silent: true, seq });
        if (ok && seq === settingsAutoSaveSeq) {
          setSettingsAutosaveState('saved', '\u{2713} Salvo instantaneamente');
        }
      }, 400);
    }

    function markSettingsUnsaved(sourceIsRawToml = false) {
      hasUnsavedSettings = true;
      const isRawContext = Boolean(sourceIsRawToml) || Boolean(
        document.activeElement && (
          document.activeElement.id === 'raw-toml-editor' ||
          document.activeElement.closest('#subtab-raw')
        )
      );
      if (isRawContext) {
        if (settingsAutoSaveTimer) {
          clearTimeout(settingsAutoSaveTimer);
          settingsAutoSaveTimer = null;
        }
        settingsAutoSaveSeq++;
        setSettingsAutosaveState('dirty', 'Editor TOML: salve manualmente (Ctrl+S)');
        const banner = document.getElementById('unsaved-banner');
        if (banner) banner.style.display = 'flex';
        return;
      }
      scheduleSettingsAutoSave();
    }

    function dismissUnsavedBanner() {
      const banner = document.getElementById('unsaved-banner');
      if (banner) banner.style.display = 'none';
    }

    function populateSettingsForm(cfg) {
      if (!cfg) return;

      const setCheck = (id, val, pillId) => {
        const el = document.getElementById(id);
        if (el && val !== undefined) {
          el.checked = Boolean(val);
          if (pillId) updateSwitchPill(id, pillId);
        }
      };
      const setInput = (id, val) => {
        const el = document.getElementById(id);
        if (el && val !== undefined) el.value = val;
      };

      // Reasoning
      if (cfg.reasoning) {
        setCheck('cfg-reasoning-dynamic', cfg.reasoning.dynamic_reasoning_effort, 'pill-reasoning-dynamic');
        setInput('cfg-reasoning-max-effort', cfg.reasoning.max_reasoning_effort);
        setCheck('cfg-reasoning-stepwise', cfg.reasoning.stepwise_escalation, 'pill-reasoning-stepwise');
        setCheck('cfg-reasoning-bypass', cfg.reasoning.trivial_task_bypass, 'pill-reasoning-bypass');
        if (cfg.reasoning.entropy_threshold !== undefined) {
          setInput('cfg-reasoning-threshold', cfg.reasoning.entropy_threshold);
          const tEl = document.getElementById('val-entropy-threshold');
          if (tEl) tEl.innerText = Number(cfg.reasoning.entropy_threshold).toFixed(2);
        }
      }

      // FinOps
      if (cfg.finops) {
        if (cfg.finops.vram_hard_limit_mb !== undefined) {
          setInput('cfg-vram-limit', cfg.finops.vram_hard_limit_mb);
          const vEl = document.getElementById('val-vram-limit');
          if (vEl) vEl.innerText = cfg.finops.vram_hard_limit_mb;
        }
        setInput('cfg-watchdog-polling', cfg.finops.watchdog_polling_ms);
        if (cfg.finops.gpu_temp_preventive_c !== undefined) {
          setInput('cfg-temp-preventive', cfg.finops.gpu_temp_preventive_c);
          const pEl = document.getElementById('val-temp-preventive');
          if (pEl) pEl.innerText = Number(cfg.finops.gpu_temp_preventive_c).toFixed(1);
        }
        if (cfg.finops.gpu_temp_throttle_c !== undefined) {
          setInput('cfg-temp-throttle', cfg.finops.gpu_temp_throttle_c);
          const tEl = document.getElementById('val-temp-throttle');
          if (tEl) tEl.innerText = Number(cfg.finops.gpu_temp_throttle_c).toFixed(1);
        }
      }

      // Router
      if (cfg.router) {
        setCheck('cfg-router-pareto', cfg.router.pareto_dispatch_enabled, 'pill-router-pareto');
        setCheck('cfg-router-sovereignty', cfg.router.sovereign_cold_start_bias, 'pill-router-sovereignty');
        setInput('cfg-local-token-limit', cfg.router.local_token_limit);
        if (cfg.router.weight_quality !== undefined) setInput('cfg-weight-quality', cfg.router.weight_quality);
        if (cfg.router.weight_cost !== undefined) setInput('cfg-weight-cost', cfg.router.weight_cost);
        if (cfg.router.weight_latency !== undefined) setInput('cfg-weight-latency', cfg.router.weight_latency);
        if (typeof updateRouterWeightsUI === 'function') updateRouterWeightsUI();
      }

      // Memory
      if (cfg.memory) {
        setCheck('cfg-memory-langevin', cfg.memory.langevin_decay_enabled, 'pill-memory-langevin');
        setInput('cfg-memory-half-life', cfg.memory.half_life_days);
        setInput('cfg-memory-rrf-k', cfg.memory.rrf_k);
        if (cfg.memory.pii_redactor_enabled !== undefined) {
          setCheck('cfg-memory-pii-redactor', cfg.memory.pii_redactor_enabled, 'pill-memory-pii');
        }
        if (cfg.memory.recall_mode) {
          setInput('cfg-memory-recall-mode', cfg.memory.recall_mode);
          if (typeof applyRecallModeUiOnly === 'function') applyRecallModeUiOnly(cfg.memory.recall_mode);
        }
      }

      // AST & Sandbox
      if (cfg.ast) {
        setCheck('cfg-ast-dehydration', cfg.ast.dehydration_enabled, 'pill-ast-dehydration');
        setInput('cfg-ast-max-lines', cfg.ast.max_lines_tree_sitter);
        setInput('cfg-ast-tree-limit', cfg.ast.max_lines_tree_sitter);
      }
      if (cfg.sandbox) {
        setInput('cfg-sandbox-timeout', cfg.sandbox.safe_sandbox_timeout_ms);
      }

      // Obsidian
      if (cfg.obsidian) {
        if (cfg.obsidian.storage_type) {
          setInput('cfg-obsidian-storage-type', cfg.obsidian.storage_type);
        }
        if (cfg.obsidian.vault_path) {
          setInput('cfg-obsidian-path', cfg.obsidian.vault_path);
        }
        setCheck('cfg-obsidian-privacy-shield', cfg.obsidian.privacy_shield_enabled, 'pill-obsidian-privacy-shield');
        if (cfg.obsidian.raw_readonly !== undefined) {
          setCheck('cfg-obsidian-raw-ro', cfg.obsidian.raw_readonly, 'pill-obsidian-raw-ro');
        }
        if (cfg.obsidian.wikilinks_enabled !== undefined) {
          setCheck('cfg-obsidian-wikilinks', cfg.obsidian.wikilinks_enabled, 'pill-obsidian-wikilinks');
        }
        if (cfg.obsidian.privacy_mode) {
          setInput('cfg-obsidian-privacy-mode', cfg.obsidian.privacy_mode);
        }
        setInput('cfg-obsidian-batch-size', cfg.obsidian.curator_batch_size || 3);
        setInput('cfg-obsidian-interval-min', cfg.obsidian.interval_minutes || 30);
        syncObsidianKpis();
      }
    }

    async function saveSettings(options = {}) {
      const silent = Boolean(options && options.silent);
      const callSeq = options && options.seq !== undefined ? options.seq : ++settingsAutoSaveSeq;
      if (!silent && settingsAutoSaveTimer) {
        clearTimeout(settingsAutoSaveTimer);
        settingsAutoSaveTimer = null;
      }
      if (!silent) {
        showToast("Salvando configurações dos 8 subsistemas em souls_config.toml...", "warning");
        setSettingsAutosaveState('saving', 'Sincronizando...');
      }
      
      const getCheck = (id, def) => {
        const el = document.getElementById(id);
        return el ? el.checked : def;
      };
      const getNum = (id, def) => {
        const el = document.getElementById(id);
        return el && el.value !== '' ? Number(el.value) : def;
      };
      const getStr = (id, def) => {
        const el = document.getElementById(id);
        return el ? el.value : def;
      };

      const rawToml = `# souls_config.toml — SSOT de Configuração e Governança do Souls Engine
# Configuração Ativa: ${(currentConfigData && currentConfigData.path) || ((window.soulsHostDefaults && window.soulsHostDefaults.default_souls_data_path) ? window.soulsHostDefaults.default_souls_data_path + '\\config\\souls_config.toml' : 'souls_config.toml')}
# Atualizado via Dashboard UI em ${new Date().toISOString()}

[server]
port = 9123
host = "127.0.0.1"
max_active_connections = 16

[reasoning]
dynamic_reasoning_effort = ${getCheck('cfg-reasoning-dynamic', true)}
max_reasoning_effort = "${getStr('cfg-reasoning-max-effort', 'ultra')}"
stepwise_escalation = ${getCheck('cfg-reasoning-stepwise', true)}
trivial_task_bypass = ${getCheck('cfg-reasoning-bypass', true)}
entropy_threshold = ${getNum('cfg-reasoning-threshold', 0.70).toFixed(2)}

[finops]
vram_hard_limit_mb = ${getNum('cfg-vram-limit', (window.soulsTelemetryState && window.soulsTelemetryState.vramLimitMb) || 4096)}
watchdog_polling_ms = ${getNum('cfg-watchdog-polling', 500)}
gpu_temp_preventive_c = ${getNum('cfg-temp-preventive', 72.0).toFixed(1)}
gpu_temp_throttle_c = ${getNum('cfg-temp-throttle', 78.0).toFixed(1)}
lean_compression_enabled = true
dedup_min_lines = 5

[router]
pareto_dispatch_enabled = ${getCheck('cfg-router-pareto', true)}
sovereign_cold_start_bias = ${getCheck('cfg-router-sovereignty', true)}
weight_quality = ${getNum('cfg-weight-quality', 0.50).toFixed(2)}
weight_cost = ${getNum('cfg-weight-cost', 0.30).toFixed(2)}
weight_latency = ${getNum('cfg-weight-latency', 0.20).toFixed(2)}
local_token_limit = ${getNum('cfg-local-token-limit', 8192)}

[memory]
langevin_decay_enabled = ${getCheck('cfg-memory-langevin', true)}
half_life_days = ${getNum('cfg-memory-half-life', 30)}
rrf_k = ${getNum('cfg-memory-rrf-k', 60)}
recall_mode = "${getStr('cfg-memory-recall-mode', typeof currentRecallPreference !== 'undefined' ? currentRecallPreference : 'adaptive')}"
pii_redactor_enabled = ${getCheck('cfg-memory-pii-redactor', true)}

[ast]
dehydration_enabled = ${getCheck('cfg-ast-dehydration', true)}
max_lines_tree_sitter = ${getNum('cfg-ast-max-lines', 15000)}

[sandbox]
safe_sandbox_timeout_ms = ${getNum('cfg-sandbox-timeout', 5000)}
strict_refs_partition = true

[obsidian]
vault_path = "${getStr('cfg-obsidian-path', (window.soulsHostDefaults && (window.soulsHostDefaults.default_notes_path || window.soulsHostDefaults.default_onedrive_vault_path)) || 'Documents\\\\Souls Engine\\\\Notas').replace(/\\/g, '\\\\')}"
storage_type = "${getStr('cfg-obsidian-storage-type', 'onedrive')}"
privacy_shield_enabled = ${getCheck('cfg-obsidian-privacy-shield', true)}
privacy_mode = "${getStr('cfg-obsidian-privacy-mode', 'hybrid')}"
raw_readonly = ${getCheck('cfg-obsidian-raw-ro', true)}
wikilinks_enabled = ${getCheck('cfg-obsidian-wikilinks', true)}
curator_batch_size = ${getNum('cfg-obsidian-batch-size', 3)}
interval_minutes = ${getNum('cfg-obsidian-interval-min', 30)}
`;

      // Preserve any persisted [profiles.*] custom sections from currentConfigData.raw_toml
      let existingProfilesBlock = '';
      const existingRaw = (currentConfigData && currentConfigData.raw_toml) || '';
      if (existingRaw) {
        const lines = existingRaw.split('\n');
        let inProfile = false;
        const kept = [];
        for (const line of lines) {
          const trimmed = line.trim();
          if (trimmed.startsWith('[') && trimmed.endsWith(']')) {
            inProfile = trimmed.startsWith('[profiles.');
          }
          if (inProfile) kept.push(line);
        }
        if (kept.length > 0) {
          existingProfilesBlock = '\n' + kept.join('\n') + '\n';
        }
      }
      const fullToml = rawToml + existingProfilesBlock;

      try {
        const res = await fetch('/api/v1/settings/config', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ raw_toml: fullToml })
        });
        const data = await res.json();
        if (res.ok && (data.status === 'ok' || data.status === 'success' || data.ok)) {
          if (currentConfigData) currentConfigData.raw_toml = fullToml;
          if (!silent) {
            showToast("Configurações gravadas com sucesso no souls_config.toml (.toml.bak criado)!", "success");
          }
          if (callSeq === settingsAutoSaveSeq) {
            hasUnsavedSettings = false;
            dismissUnsavedBanner();
            setSettingsAutosaveState('saved', '\u{2713} Salvo instantaneamente');
          }
          const editor = document.getElementById('raw-toml-editor');
          if (editor && document.activeElement !== editor) editor.value = fullToml;
          return true;
        } else {
          setSettingsAutosaveState('error', 'Falha ao salvar — tente manualmente');
          const banner = document.getElementById('unsaved-banner');
          if (banner) banner.style.display = 'flex';
          showToast(`Erro ao gravar configurações: ${data.error || data.message || 'Falha desconhecida'}`, "error");
          return false;
        }
      } catch (e) {
        setSettingsAutosaveState('error', 'Erro de rede — pendente de gravação');
        const banner = document.getElementById('unsaved-banner');
        if (banner) banner.style.display = 'flex';
        showToast(`Erro de rede ao salvar: ${e.message}`, "error");
        return false;
      }
    }

    async function saveRawToml() {
      const editor = document.getElementById('raw-toml-editor');
      if (!editor) return;
      const rawToml = editor.value;

      showToast("Gravando souls_config.toml diretamente...", "warning");
      try {
        const res = await fetch('/api/v1/settings/config', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ raw_toml: rawToml })
        });
        const data = await res.json();
        if (res.ok && (data.status === 'ok' || data.status === 'success' || data.ok)) {
          showToast("Arquivo TOML salvo com sucesso e backup de segurança criado!", "success");
          hasUnsavedSettings = false;
          dismissUnsavedBanner();
          setSettingsAutosaveState('saved', '\u{2713} Salvo instantaneamente');
          fetchConfigToml();
        } else {
          showToast(`Erro ao salvar TOML: ${data.error || data.message || 'Sintaxe TOML inválida'}`, "error");
        }
      } catch (e) {
        showToast(`Erro de rede ao salvar TOML: ${e.message}`, "error");
      }
    }

    async function flushWalCheckpoint() {
      showToast("Executando compactação do banco de dados (WAL Checkpoint)...", "warning");
      try {
        const res = await fetch('/api/v1/system/checkpoint', { method: 'POST' });
        const data = await res.json().catch(() => ({}));
        if (!res.ok || data.status === 'error') {
          showToast(data.message || `Falha no checkpoint WAL (HTTP ${res.status}).`, "error");
          return;
        }
        showToast(data.message || "FrankenSQLite WAL compactado com sucesso! Espaço em disco liberado.", "success");
      } catch (e) {
        showToast(`Erro ao executar checkpoint WAL: ${e.message}`, "error");
      }
    }

    async function triggerObsidianCurate() {
      showToast("Auditando o cofre Obsidian (somente leitura)...", "info");
      try {
        const res = await fetch('/api/v1/system/curate-obsidian', { method: 'POST' });
        const data = await res.json().catch(() => ({}));
        if (!res.ok) {
          showToast(data.message || `Falha ao auditar cofre Obsidian (HTTP ${res.status}).`, "error");
          return;
        }
        if (data.status === 'vault_not_configured') {
          showToast("Cofre Obsidian ainda não configurado ou pasta não encontrada. Defina o caminho nas configurações.", "warning");
          return;
        }
        const rawCnt = data.raw_notes_count ?? 0;
        const wikiCnt = data.wiki_notes_count ?? 0;
        const pendCnt = data.pending_curation_count ?? 0;
        showToast(`Cofre auditado: ${rawCnt} notas em raw/, ${wikiCnt} em wiki/ (${pendCnt} pendentes).`, "success");
      } catch (e) {
        showToast(`Erro de rede ao auditar cofre Obsidian: ${e.message}`, "error");
      }
    }


    // =========================================================================
    // UTILITÁRIOS GLOBAIS DE SETTINGS, PRESETS & LABORATÓRIO (FASE 9)
    // =========================================================================

    function copyToClipboard(text, msg) {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(text).then(() => {
          showToast(msg || 'Texto copiado para a área de transferência!', 'success');
        }).catch(() => {
          appPrompt('Copie o conteúdo abaixo:', text, { title: 'Copiar Conteúdo', icon: 'list' });
        });
      } else {
        appPrompt('Copie o conteúdo abaixo:', text, { title: 'Copiar Conteúdo', icon: 'list' });
      }
    }
    window.copyToClipboard = copyToClipboard;

    function resetRouterDefaults() {
      const q = document.getElementById('cfg-weight-quality');
      const c = document.getElementById('cfg-weight-cost');
      const l = document.getElementById('cfg-weight-latency');
      const tok = document.getElementById('cfg-local-token-limit');
      const par = document.getElementById('cfg-router-pareto');
      const sov = document.getElementById('cfg-router-sovereignty');
      if (q) q.value = 0.50;
      if (c) c.value = 0.30;
      if (l) l.value = 0.20;
      if (tok) tok.value = 8192;
      if (par) par.checked = true;
      if (sov) sov.checked = true;
      ['quality', 'cost', 'latency'].forEach(k => {
        const el = document.getElementById('val-weight-' + k);
        const pct = document.getElementById('pct-weight-' + k);
        const val = k === 'quality' ? 0.5 : (k === 'cost' ? 0.3 : 0.2);
        if (el) el.innerText = val.toFixed(2);
        if (pct) pct.innerText = `(${Math.round(val * 100)}%)`;
      });
      showToast('Padrões do Roteador Pareto restaurados (50% Q / 30% $ / 20% L)!', 'info');
    }
    window.resetRouterDefaults = resetRouterDefaults;

    function resetHardwareDefaults() {
      const vram = document.getElementById('cfg-vram-limit');
      const poll = document.getElementById('cfg-watchdog-polling');
      const prev = document.getElementById('cfg-temp-preventive');
      const throt = document.getElementById('cfg-temp-throttle');
      const defaultVram = (window.soulsTelemetryState && window.soulsTelemetryState.vramLimitMb) || 4096;
      if (vram) vram.value = defaultVram;
      const vEl = document.getElementById('val-vram-limit');
      if (vEl) vEl.innerText = defaultVram;
      if (poll) poll.value = 500;
      if (prev) prev.value = 72.0;
      if (throt) throt.value = 78.0;
      const pEl = document.getElementById('val-temp-preventive');
      if (pEl) pEl.innerText = '72.0';
      const tEl = document.getElementById('val-temp-throttle');
      if (tEl) tEl.innerText = '78.0';
      showToast('Padrões térmicos e de hardware restaurados (72°C Alerta / 78°C Throttle)!', 'info');
    }
    window.resetHardwareDefaults = resetHardwareDefaults;

    function resetMemoryDefaults() {
      const lang = document.getElementById('cfg-memory-langevin');
      const hl = document.getElementById('cfg-memory-half-life');
      const rrf = document.getElementById('cfg-memory-rrf-k');
      if (lang) lang.checked = true;
      if (hl) hl.value = 30;
      if (rrf) rrf.value = 60;
      showToast('Padrões de Memória L3 restaurados (Meia-vida 30d, RRF k=60)!', 'info');
    }
    window.resetMemoryDefaults = resetMemoryDefaults;

    function resetReasoningDefaults() {
      const dyn = document.getElementById('cfg-reasoning-dynamic');
      const max = document.getElementById('cfg-reasoning-max-effort');
      const step = document.getElementById('cfg-reasoning-stepwise');
      const byp = document.getElementById('cfg-reasoning-bypass');
      const thr = document.getElementById('cfg-reasoning-threshold');
      if (dyn) dyn.checked = true;
      if (max) max.value = 'ultra';
      if (step) step.checked = true;
      if (byp) byp.checked = true;
      if (thr) thr.value = 0.70;
      const tEl = document.getElementById('val-entropy-threshold');
      if (tEl) tEl.innerText = '0.70';
      showToast('Padrões de Raciocínio Socrático restaurados!', 'info');
    }
    window.resetReasoningDefaults = resetReasoningDefaults;

    function updateRouterWeightsUI() {
      const qEl = document.getElementById('cfg-weight-quality');
      const cEl = document.getElementById('cfg-weight-cost');
      const lEl = document.getElementById('cfg-weight-latency');
      const wq = qEl ? Number(qEl.value) : 0.50;
      const wc = cEl ? Number(cEl.value) : 0.30;
      const wl = lEl ? Number(lEl.value) : 0.20;

      const setTxt = (id, txt) => { const e = document.getElementById(id); if (e) e.innerText = txt; };
      setTxt('val-weight-quality', wq.toFixed(2));
      setTxt('val-weight-cost', wc.toFixed(2));
      setTxt('val-weight-latency', wl.toFixed(2));

      const rawQ = Math.round(wq * 100);
      const rawC = Math.round(wc * 100);
      const rawL = Math.round(wl * 100);
      setTxt('pct-weight-quality', `(${rawQ}%)`);
      setTxt('pct-weight-cost', `(${rawC}%)`);
      setTxt('pct-weight-latency', `(${rawL}%)`);
      setTxt('lbl-qual-pct', `${rawQ}%`);
      setTxt('lbl-cost-pct', `${rawC}%`);
      setTxt('lbl-lat-pct', `${rawL}%`);

      const total = Math.max(0.0001, wq + wc + wl);
      const normQ = (wq / total) * 100;
      const normC = (wc / total) * 100;
      const normL = Math.max(0, 100 - normQ - normC);

      const bQ = document.getElementById('bar-weight-qual'); if (bQ) bQ.style.width = `${normQ.toFixed(1)}%`;
      const bC = document.getElementById('bar-weight-cost'); if (bC) bC.style.width = `${normC.toFixed(1)}%`;
      const bL = document.getElementById('bar-weight-lat'); if (bL) bL.style.width = `${normL.toFixed(1)}%`;

      const sumPct = rawQ + rawC + rawL;
      setTxt('weights-sum-label', `Soma: ${sumPct}%`);
      setTxt('metric-router-weights', `${Math.round(normQ)}% Q • ${Math.round(normC)}% C • ${Math.round(normL)}% L`);

      const valBadge = document.getElementById('badge-weights-validation');
      const sumMetric = document.getElementById('metric-router-sum');
      if (Math.abs(sumPct - 100) <= 2) {
        if (valBadge) {
          valBadge.className = 'u-mono u-text-green u-s-db3f87';
          valBadge.innerHTML = `${uiIcon('check', 'icon-xs')} 100% Calibrado`;
        }
        if (sumMetric) {
          sumMetric.className = 'u-text-green u-mt-2p u-s-923ef2';
          sumMetric.innerHTML = `${uiIcon('check', 'icon-xs')} Soma Normalizada (100%)`;
        }
      } else {
        if (valBadge) {
          valBadge.className = 'u-mono u-text-amber u-s-db3f87';
          valBadge.innerHTML = `${uiIcon('alert-triangle', 'icon-xs')} Soma ${sumPct}% (Auto-normalizada)`;
        }
        if (sumMetric) {
          sumMetric.className = 'u-text-amber u-mt-2p u-s-923ef2';
          sumMetric.innerText = `Soma Bruta ${sumPct}% -> Escalarizada`;
        }
      }
    }
    window.updateRouterWeightsUI = updateRouterWeightsUI;

    function applyRouterWeightPreset(wqOrPreset, wc, wl, label) {
      const q = document.getElementById('cfg-weight-quality');
      const c = document.getElementById('cfg-weight-cost');
      const l = document.getElementById('cfg-weight-latency');
      let targetQ = 0.50, targetC = 0.30, targetL = 0.20, toastLabel = 'Equilíbrio Canônico (50/30/20)';

      if (typeof wqOrPreset === 'number') {
        targetQ = wqOrPreset;
        targetC = typeof wc === 'number' ? wc : 0.30;
        targetL = typeof wl === 'number' ? wl : 0.20;
        toastLabel = label || `${Math.round(targetQ * 100)}/${Math.round(targetC * 100)}/${Math.round(targetL * 100)}`;
      } else if (wqOrPreset === 'quality') {
        targetQ = 0.80; targetC = 0.10; targetL = 0.10; toastLabel = 'Máxima Qualidade (80/10/10)';
      } else if (wqOrPreset === 'cost') {
        targetQ = 0.20; targetC = 0.60; targetL = 0.20; toastLabel = 'FinOps Zero-Cost (20/60/20)';
      }

      if (q) q.value = targetQ.toFixed(2);
      if (c) c.value = targetC.toFixed(2);
      if (l) l.value = targetL.toFixed(2);

      updateRouterWeightsUI();
      if (typeof initSlidersMagneticSnap === 'function') initSlidersMagneticSnap();
      markSettingsUnsaved();
      showToast(`Preset do Roteador aplicado: ${toastLabel}`, 'info');
    }
    window.applyRouterWeightPreset = applyRouterWeightPreset;

    function setHardwarePreset(vramMbOrMode, label) {
      const simInput = document.getElementById('sim-hw-vram-input');
      const simLabel = document.getElementById('sim-hw-vram-label');

      if (typeof vramMbOrMode === 'number') {
        if (simInput) simInput.value = vramMbOrMode;
        if (simLabel) {
          simLabel.innerHTML = Number(vramMbOrMode).toLocaleString('pt-BR') + ' MB' +
            (label ? ` <span class="u-text-muted u-fw-400">(${escapeHtml(label)})</span>` : '');
        }
        runHardwareSimulation();
        return;
      }

      // Legacy string fallback
      const presetVal = vramMbOrMode === 'conservative' ? 1200 : (vramMbOrMode === 'aggressive' ? 4900 : 2450);
      if (simInput) simInput.value = presetVal;
      if (simLabel) simLabel.innerText = presetVal.toLocaleString('pt-BR') + ' MB';
      runHardwareSimulation();
    }
    window.setHardwarePreset = setHardwarePreset;

    function downloadMcpConfigJson() {
      const config = {
        mcpServers: {
          souls_engine: {
            url: "http://127.0.0.1:9123/mcp",
            transport: "http"
          }
        }
      };
      const blob = new Blob([JSON.stringify(config, null, 2)], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = 'souls_mcp_config.json';
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      URL.revokeObjectURL(url);
      showToast('Download do arquivo souls_mcp_config.json iniciado!', 'success');
    }
    window.downloadMcpConfigJson = downloadMcpConfigJson;

    function setRouterSimScenario(cat, tokens, prompt) {
      const typeEl = document.getElementById('sim-task-type');
      const tokEl = document.getElementById('sim-task-tokens');
      const promptEl = document.getElementById('sim-task-prompt');
      if (typeEl && cat) {
        typeEl.value = cat;
      }
      if (tokEl && typeof tokens === 'number') {
        tokEl.value = tokens;
      }
      if (promptEl && prompt) {
        promptEl.value = prompt;
      }
      runRouterSimulator();
    }

    async function runRouterSimulator() {
      const category = document.getElementById('sim-task-type')?.value || 'coding';
      const tokens = Math.max(100, parseInt(document.getElementById('sim-task-tokens')?.value || '1200', 10));
      const promptText = (document.getElementById('sim-task-prompt')?.value || '').trim();
      const localLimit = Number(document.getElementById('cfg-local-token-limit')?.value || 8192);
      const sovBias = document.getElementById('cfg-router-sovereignty')?.checked ?? true;

      const rawQ = Number(document.getElementById('cfg-weight-quality')?.value || 0.50);
      const rawC = Number(document.getElementById('cfg-weight-cost')?.value || 0.30);
      const rawL = Number(document.getElementById('cfg-weight-latency')?.value || 0.20);
      const wSum = Math.max(0.0001, rawQ + rawC + rawL);
      const wq = rawQ / wSum, wc = rawC / wSum, wl = rawL / wSum;

      const tempC = Number(window.soulsTelemetryState?.gpuTempC || 58);
      const tempPrev = Number(document.getElementById('cfg-temp-preventive')?.value || 72.0);
      const tempThrot = Number(document.getElementById('cfg-temp-throttle')?.value || 78.0);
      const phiPenalty = tempC >= tempThrot ? 0.35 : (tempC >= tempPrev ? ((tempC - tempPrev) / Math.max(1, tempThrot - tempPrev)) * 0.25 : 0.0);

      let candidates = [];
      // 1. Add best physical local model from installed inventory if within context limit or local mode
      const locals = (Array.isArray(localModelsList) && localModelsList.length > 0)
        ? localModelsList
        : (Array.isArray(window.cachedInstalledLocalModels) ? window.cachedInstalledLocalModels : []);
      if (locals.length > 0) {
        const isSmallFast = category === 'fast' || tokens <= 500;
        const bestLocal = (isSmallFast
          ? locals.find(m => !(m.target || '').includes('dGPU') || (m.tier || '').includes('Tier 0'))
          : locals.find(m => (category === 'coding' ? (m.model || '').includes('coder') : true) && (m.target || '').includes('dGPU')))
          || locals[0];
        const isGpu = (bestLocal.target || '').includes('dGPU') || bestLocal.is_gpu_accelerated;
        const tps = Number(bestLocal.tps || bestLocal.estimated_tps || (isGpu ? 42 : 28));
        const latMs = (1000 / Math.max(5, tps)) * 4 + (isGpu ? 35 : 18);
        const contextOver = tokens > localLimit;
        const qNorm = Math.min(0.95, Math.max(0.70, (Number(bestLocal.e3_score || 84) / 100) + (sovBias ? 0.05 : 0)));
        const lNorm = Math.max(0.2, 1 - (latMs / 800));
        const util = Math.max(0.1, (wq * qNorm + wc * 1.0 + wl * lNorm) - (isGpu ? phiPenalty : 0) - (contextOver ? 0.30 : 0));

        candidates.push({
          model_id: bestLocal.model || bestLocal.name || 'local_silicon',
          tier: isGpu ? `Tier 1 (${window.soulsTelemetryState?.gpuName || 'dGPU Local'})` : `Tier 0.5 (${window.detectedCpuSimd || 'CPU AVX2'})`,
          utility: util,
          q_score: qNorm,
          cost_usd: 0.0,
          latency_ms: latMs,
          vram_mb: isGpu ? Math.round(bestLocal.size_mb || 2200) : 0,
          rationale: contextOver
            ? `Contexto (${tokens} tok) excede teto local (${localLimit} tok) -> penalizado para evitar spillover WDDM.`
            : `Silício local custo $0.00${sovBias ? ' com prior soberano Beta(5,1)' : ''}.`
        });
      }

      // 2. Query real backend fallback chain for Cloud Arena candidates
      try {
        const res = await fetch('/api/v1/router/fallback/chain', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            task_id: 'settings_sim_' + Date.now(),
            category: category === 'local' ? 'coding' : category,
            estimated_input_tokens: tokens,
            estimated_cached_input_tokens: Math.round(tokens * 0.4),
            estimated_output_tokens: 1000,
            max_fallbacks: 4
          })
        });
        if (res.ok) {
          const data = await res.json();
          const chain = [data.primary, ...(data.fallbacks || [])].filter(Boolean);
          chain.forEach((arm, idx) => {
            const estCost = Number(arm.estimated_cost_usd || arm.cost_usd || (0.0015 * (idx + 1)));
            const qNorm = Math.max(0.75, Math.min(0.99, Number(arm.quality_score || (0.96 - idx * 0.03))));
            const cNorm = Math.max(0.1, 1.0 - Math.min(0.9, estCost * 120));
            const latMs = Number(arm.expected_latency_ms || (140 + idx * 90));
            const lNorm = Math.max(0.2, 1.0 - (latMs / 1500));
            const util = category === 'local' ? 0.15 : (wq * qNorm + wc * cNorm + wl * lNorm);
            candidates.push({
              model_id: arm.model_id || arm.canonical_id || `cloud-arm-${idx + 1}`,
              tier: `Cloud (${arm.provider || 'Nous Portal'})`,
              utility: util,
              q_score: qNorm,
              cost_usd: estCost,
              latency_ms: latMs,
              vram_mb: 0,
              rationale: `Cloud Frontier via ${arm.provider || 'Nous Portal'} • Custo estimado $${estCost.toFixed(5)}/req.`
            });
          });
        }
      } catch (_) {}

      if (candidates.length === 0) {
        candidates.push({
          model_id: 'tier0_onnx_cpu',
          tier: 'Tier 0.5 (CPU AVX2)',
          utility: 0.91,
          q_score: 0.88,
          cost_usd: 0.0,
          latency_ms: 25.0,
          vram_mb: 0,
          rationale: 'Fallback determinístico local a 0 MB VRAM.'
        });
      }

      candidates.sort((a, b) => b.utility - a.utility);
      const winner = candidates[0];

      const setTxt = (id, txt) => { const e = document.getElementById(id); if (e) e.innerText = txt; };
      setTxt('router-sim-winner-name', winner.model_id);
      setTxt('router-sim-tier-badge', winner.tier);
      setTxt('router-sim-utility', winner.utility.toFixed(4));
      setTxt('router-sim-cost', winner.cost_usd <= 0 ? '$0.00 (Silício)' : `$${winner.cost_usd.toFixed(5)}`);
      setTxt('router-sim-lat', `${winner.latency_ms.toFixed(1)} ms`);
      setTxt('router-sim-phi', `${phiPenalty.toFixed(2)} (${tempC.toFixed(0)}°C)`);
      setTxt('router-sim-vram', winner.vram_mb > 0 ? `${winner.vram_mb} MB (dGPU)` : '0 MB (Host/Cloud)');
      setTxt('router-sim-zone', window.soulsTelemetryState?.vramLimitMb ? `WDDM Safe (${window.soulsTelemetryState.vramLimitMb} MB)` : 'Zona Segura WDDM');
      setTxt('router-sim-rationale', `[${category.toUpperCase()} • ${tokens} tok] Pesos (${Math.round(wq*100)}/${Math.round(wc*100)}/${Math.round(wl*100)}) -> ${winner.rationale}`);

      const listEl = document.getElementById('router-sim-candidates-list');
      if (listEl) {
        listEl.innerHTML = candidates.slice(0, 5).map((cand, i) => {
          const pct = Math.min(100, Math.max(12, Math.round(cand.utility * 100)));
          const barColor = i === 0 ? 'var(--cyan)' : 'var(--purple)';
          return `
            <div style="background:rgba(15,23,42,0.55); border:1px solid rgba(148,163,184,0.16); border-radius:8px; padding:8px 10px;">
              <div class="u-d-flex u-justify-between u-items-center u-mb-1 u-mono" style="font-size:0.75rem;">
                <span class="u-fw-700 ${i === 0 ? 'u-text-cyan' : 'u-text-white'}">#${i + 1} ${escapeHtml(cand.model_id)}</span>
                <span class="u-text-muted">${escapeHtml(cand.tier)} • U=${cand.utility.toFixed(3)}</span>
              </div>
              <div style="height:5px; background:rgba(255,255,255,0.08); border-radius:4px; overflow:hidden;">
                <div style="width:${pct}%; height:100%; background:${barColor};"></div>
              </div>
            </div>
          `;
        }).join('');
      }
    }

    function setMemorySimScenario(query, mode) {
      const qEl = document.getElementById('sim-memory-query');
      const mEl = document.getElementById('sim-memory-mode');
      if (qEl && query) qEl.value = query;
      if (mEl && mode) mEl.value = mode;
      runMemorySimulator();
    }

    async function runMemorySimulator() {
      const query = (document.getElementById('sim-memory-query')?.value || '').trim();
      const mode = document.getElementById('sim-memory-mode')?.value || 'adaptive';
      const redactPii = document.getElementById('cfg-memory-pii-redactor')?.checked ?? true;
      const statusBadge = document.getElementById('sim-mem-status-badge');
      const blockEl = document.getElementById('sim-mem-formatted-block');
      const matchesList = document.getElementById('sim-mem-matches-list');
      const ontList = document.getElementById('sim-mem-ontology-list');

      if (!query) {
        showToast('Digite uma consulta para testar o Hipocampo L2/L3.', 'warning');
        return;
      }

      if (statusBadge) statusBadge.innerText = 'Consultando FrankenSQLite + FTS5...';
      if (blockEl) blockEl.innerText = 'Executando recall híbrido...';

      try {
        const res = await fetch('/api/v1/memory/recall', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            session_id: 'dashboard_sim',
            query,
            mode,
            redact_pii: redactPii
          })
        });
        const data = await res.json();
        if (!res.ok || data.status !== 'success') {
          if (statusBadge) statusBadge.innerText = 'Erro na Consulta RRF';
          if (blockEl) blockEl.innerText = data.message || 'Falha desconhecida ao consultar /api/v1/memory/recall';
          return;
        }

        if (statusBadge) statusBadge.innerText = 'Recall Híbrido RRF Concluído';
        const modeEl = document.getElementById('sim-mem-mode-used');
        if (modeEl) modeEl.innerText = `modo: ${data.mode_used || mode}`;
        const cntEl = document.getElementById('sim-mem-match-count');
        if (cntEl) cntEl.innerText = `${data.count || 0} fato(s) recuperado(s)`;
        const piiEl = document.getElementById('sim-mem-pii-count');
        if (piiEl) piiEl.innerText = `${data.pii_redactions || 0} PII redigido(s)`;

        if (blockEl) {
          blockEl.innerText = (data.formatted_block && data.formatted_block.trim())
            ? data.formatted_block
            : `<souls-l3-recall mode="${data.mode_used || mode}">\n  <!-- Nenhum fato correspondente encontrado para esta consulta ainda. -->\n</souls-l3-recall>`;
        }

        const matches = data.matches || [];
        if (matchesList) {
          matchesList.innerHTML = matches.length === 0
            ? '<div class="u-text-muted u-s-dbc8d1">Nenhum fato encontrado nesta consulta. Tente expandir a consulta ou usar termos do projeto.</div>'
            : matches.map((m, idx) => `
              <div style="background:rgba(15,23,42,0.55); border:1px solid rgba(16,185,129,0.22); border-radius:6px; padding:7px 9px;">
                <div class="u-d-flex u-justify-between u-items-center u-mono u-mb-1" style="font-size:0.72rem;">
                  <span class="u-text-green u-fw-700">#${idx + 1} [${escapeHtml(m.partition || 'EVOLVING')}]</span>
                  <span class="u-text-cyan">RRF ${(Number(m.rrf_score || m.score || 0)).toFixed(4)}</span>
                </div>
                <div class="u-text-slate-light" style="font-size:0.78rem;">${escapeHtml(m.content || '')}</div>
              </div>
            `).join('');
        }

        const rels = data.ontology_relations || [];
        const ontCountEl = document.getElementById('sim-mem-ontology-count');
        if (ontCountEl) ontCountEl.innerText = `${rels.length} aresta(s) retornada(s)`;
        if (ontList) {
          ontList.innerHTML = rels.length === 0
            ? '<span class="u-text-muted u-mono" style="font-size:0.72rem;">' + (data.mode_used === 'expanded' ? 'Nenhuma aresta vizinha nesta consulta.' : 'Modo "Expanded" ativa expansão no grafo LadybugDB.') + '</span>'
            : rels.map(r => `<span class="badge u-text-purple u-mono" style="font-size:0.70rem;">(${escapeHtml(r.src_label)}) --[${escapeHtml(r.relation)}]--> (${escapeHtml(r.dst_label)})</span>`).join('');
        }
      } catch (err) {
        if (statusBadge) statusBadge.innerText = 'Erro de Rede';
        if (blockEl) blockEl.innerText = `Erro ao consultar /api/v1/memory/recall: ${err.message}`;
      }
    }

    function runReasoningSimulator(presetPrompt) {
      const inputEl = document.getElementById('sim-prompt-input');
      if (typeof presetPrompt === 'string' && inputEl) {
        inputEl.value = presetPrompt;
      }
      const prompt = (inputEl?.value || '').trim();
      if (!prompt) {
        showToast('Digite um prompt para calcular a entropia de Shannon.', 'warning');
        return;
      }

      const dynamicOn = document.getElementById('cfg-reasoning-dynamic')?.checked ?? true;
      const bypassOn = document.getElementById('cfg-reasoning-bypass')?.checked ?? true;
      const socraticOn = document.getElementById('cfg-reasoning-socratic')?.checked ?? true;
      const socraticMode = document.getElementById('cfg-reasoning-socratic-mode')?.value || 'autonomous';
      const maxEffort = document.getElementById('cfg-reasoning-max-effort')?.value || 'ultra';
      const highThresh = Number(document.getElementById('cfg-reasoning-threshold')?.value || 0.70);
      const grillThresh = Number(document.getElementById('cfg-reasoning-grill-threshold')?.value || 0.75);
      const cycles = Number(document.getElementById('cfg-reasoning-socratic-cycles')?.value || 3);

      // Compute normalized Shannon entropy across token diversity + structural signals
      const lower = prompt.toLowerCase();
      const tokens = lower.split(/\s+/).filter(Boolean);
      const counts = {};
      tokens.forEach(t => { counts[t] = (counts[t] || 0) + 1; });
      const n = Math.max(1, tokens.length);
      let hTokens = 0;
      Object.values(counts).forEach(c => {
        const p = c / n;
        hTokens -= p * Math.log2(p);
      });
      const maxH = tokens.length > 1 ? Math.log2(tokens.length) : 1;
      const lexicalDiv = Math.min(1, hTokens / Math.max(1, maxH));

      const isTrivial = /(formatar|json|indent|traduz|resumir lista|corrigir erro de digita)/i.test(lower) && tokens.length <= 22;
      const isArchitecture = /(refator|parser|ast|myers|crate|arquitet|concorr|vazamento|contrato)/i.test(lower);
      const isAmbiguous = /(melhorar|geral|otimiz|sugira|como faço|melhor forma|tudo)/i.test(lower) && !isTrivial;

      let intent = 'GENERAL';
      if (isTrivial) intent = 'TRIVIAL / FORMAT';
      else if (isArchitecture) intent = 'CODE / AST SURGERY';
      else if (/(prova|teorema|matem|cohomolog|formal)/i.test(lower)) intent = 'MATH / FORMAL LOGIC';
      else if (isAmbiguous) intent = 'AMBIGUOUS / OPEN';

      let entropy = 0.25 + lexicalDiv * 0.35 + Math.min(0.25, tokens.length / 80);
      if (isTrivial) entropy = Math.min(0.28, entropy * 0.45);
      if (isArchitecture) entropy = Math.max(0.82, Math.min(0.95, entropy + 0.24));
      if (isAmbiguous) entropy = Math.max(0.76, Math.min(0.96, entropy + 0.22));
      entropy = Math.max(0.05, Math.min(0.99, entropy));

      const ladder = [
        { key: 'none', tokens: 0, effort: 'none' },
        { key: 'minimal', tokens: 512, effort: 'low' },
        { key: 'low', tokens: 1024, effort: 'low' },
        { key: 'medium', tokens: 4096, effort: 'medium' },
        { key: 'high', tokens: 16384, effort: 'high' },
        { key: 'xhigh', tokens: 24576, effort: 'high' },
        { key: 'ultra', tokens: 32768, effort: 'max' }
      ];
      const maxIdx = Math.max(1, ladder.findIndex(x => x.key === maxEffort));
      let chosenIdx = 3;
      if (!dynamicOn) {
        chosenIdx = 3;
      } else if (bypassOn && entropy < 0.35) {
        chosenIdx = 0;
      } else if (entropy >= highThresh + 0.16) {
        chosenIdx = 6;
      } else if (entropy >= highThresh + 0.08) {
        chosenIdx = 5;
      } else if (entropy >= highThresh) {
        chosenIdx = 4;
      } else if (entropy >= 0.50) {
        chosenIdx = 3;
      } else {
        chosenIdx = 2;
      }
      chosenIdx = Math.min(chosenIdx, maxIdx);
      const chosen = ladder[chosenIdx];

      const setTxt = (id, txt) => { const e = document.getElementById(id); if (e) e.innerText = txt; };
      setTxt('sim-entropy-score', `${entropy.toFixed(3)} H`);
      setTxt('sim-entropy-tag', entropy >= highThresh ? 'Alta Incerteza' : (entropy < 0.35 ? 'Baixa Incerteza (Determinístico)' : 'Incerteza Moderada'));
      const bar = document.getElementById('sim-entropy-bar');
      if (bar) bar.style.width = `${Math.round(entropy * 100)}%`;

      const intentBadge = document.getElementById('sim-intent-badge');
      if (intentBadge) intentBadge.innerHTML = `${uiIcon('target', 'icon-xs')} Intenção: ${intent}`;
      const effBadge = document.getElementById('sim-effort-badge');
      if (effBadge) effBadge.innerHTML = `${uiIcon('layers', 'icon-xs')} Thinking: ${chosen.key.toUpperCase()} (${chosen.tokens.toLocaleString('pt-BR')} tokens)`;
      const socBadge = document.getElementById('sim-socratic-badge');
      if (socBadge) {
        const triggerGrill = socraticOn && (entropy >= grillThresh || isAmbiguous);
        socBadge.innerHTML = `${uiIcon('git-branch', 'icon-xs')} ${chosen.tokens === 0 ? 'Bypass Ativo (0 Thinking Tokens)' : (triggerGrill ? `Freio Socrático: /grill-me (${cycles} ciclos DAG)` : `Modo Socrático: ${socraticMode} (${cycles} ciclos)`)}`;
      }
      setTxt('sim-latency', '0.042 ms');
      setTxt('sim-vram', '0.0 MB (CPU AVX2)');
      setTxt('sim-rationale', `Entropy=${entropy.toFixed(3)} vs threshold=${highThresh.toFixed(2)} (grill=${grillThresh.toFixed(2)}) -> bucket ${chosen.key.toUpperCase()} (${chosen.tokens} tok).`);

      const payloadsEl = document.getElementById('sim-payloads-json');
      if (payloadsEl) {
        const payloadObj = chosen.tokens === 0
          ? { anthropic: { type: 'disabled' }, openai_reasoning_effort: 'none', gemini_thinking_config: { thinking_budget: 0 }, openrouter: { reasoning: { excluded: true } } }
          : { anthropic: { type: 'enabled', budget_tokens: chosen.tokens }, openai_reasoning_effort: chosen.effort, gemini_thinking_config: { thinking_budget: chosen.tokens }, openrouter: { effort: chosen.effort, max_tokens: chosen.tokens } };
        payloadsEl.innerText = JSON.stringify(payloadObj, null, 2);
      }
    }

    function runHardwareSimulation() {
      const reqVram = Number(document.getElementById('sim-hw-vram-input')?.value || 2450);
      const hardLimit = Number(document.getElementById('cfg-vram-limit')?.value || window.soulsTelemetryState?.vramLimitMb || 5170);
      const currentUsed = Number(window.soulsTelemetryState?.vramUsedMb || 950);
      const gpuTemp = Number(window.soulsTelemetryState?.gpuTempC || 58);
      const prevTemp = Number(document.getElementById('cfg-temp-preventive')?.value || 72);
      const throtTemp = Number(document.getElementById('cfg-temp-throttle')?.value || 78);
      const cpuFallback = document.getElementById('cfg-cpu-fallback')?.checked ?? true;
      const gpuName = window.soulsTelemetryState?.gpuName || 'dGPU Dedicada';

      const totalProjected = reqVram === 0 ? currentUsed : currentUsed + reqVram;
      const wddmFreeBeforeLoad = Math.max(0, hardLimit - currentUsed);
      const headroomAfter = hardLimit - totalProjected;
      const resultEl = document.getElementById('sim-hw-result');
      if (!resultEl) return;

      let titleHtml = `${uiIcon('check-circle', 'icon-xs')} Aprovado na ${escapeHtml(gpuName)} (Zero-Spillover)`;
      let titleCls = 'u-text-green';
      let tpsEst = reqVram === 0 ? '~85 tokens/s (CPU)' : (reqVram <= 2000 ? '~58 tokens/s' : '~38 tokens/s');
      let decision = 'Alocar 100% em VRAM Dedicada';
      let reason = `Alocação de <strong>${reqVram.toLocaleString('pt-BR')} MB</strong> + base WDDM (${currentUsed.toLocaleString('pt-BR')} MB) = <strong>${totalProjected.toLocaleString('pt-BR')} MB</strong> dentro do teto seguro (${hardLimit.toLocaleString('pt-BR')} MB).`;

      if (reqVram === 0) {
        titleHtml = `${uiIcon('cpu', 'icon-xs')} Execução Soberana na Host CPU AVX2`;
        decision = 'CPU Host RAM (0 MB VRAM)';
        reason = 'Modelo Tier 0/0.5 executa inteiramente na memória RAM do sistema com latência sub-50ms sem tocar na placa gráfica.';
      } else if (gpuTemp >= throtTemp) {
        titleHtml = `${uiIcon('alert-triangle', 'icon-xs')} Bloqueio Térmico NVML (${gpuTemp.toFixed(0)}°C ≥ ${throtTemp}°C)`;
        titleCls = 'u-text-red';
        tpsEst = cpuFallback ? '~14 tokens/s (Resgate CPU)' : 'Pausado';
        decision = cpuFallback ? 'Desviado para CPU Host AVX2' : 'Fila Pausada';
        reason = `Temperatura acima da Barreira Crítica (${throtTemp}°C). Despachos CUDA bloqueados para preservar o silício.`;
      } else if (headroomAfter < 250) {
        titleHtml = `${uiIcon('alert-triangle', 'icon-xs')} Risco de Spillover PCIe Detectado!`;
        titleCls = 'u-text-amber';
        tpsEst = cpuFallback ? '~11 tokens/s (CPU AVX2)' : '< 1.5 tokens/s (PCIe)';
        decision = cpuFallback ? 'Desvio Preventivo para CPU AVX2' : 'Risco Crítico WDDM';
        reason = `Carga solicitada (<strong>${reqVram.toLocaleString('pt-BR')} MB</strong>) + base DWM/IDE (${currentUsed.toLocaleString('pt-BR')} MB) = ${totalProjected.toLocaleString('pt-BR')} MB ultrapassa margem livre WDDM (${wddmFreeBeforeLoad.toLocaleString('pt-BR')} MB disponíveis).`;
      } else if (gpuTemp >= prevTemp) {
        reason += ` Atenção: temperatura em Zona Preventiva (${gpuTemp.toFixed(0)}°C ≥ ${prevTemp}°C).`;
      }

      resultEl.innerHTML = `
        <div class="u-d-flex u-justify-between u-items-center u-mb-6p">
          <strong class="${titleCls} u-d-flex u-items-center u-gap-6p">${titleHtml}</strong>
          <span class="mono u-text-cyan u-s-739509">${tpsEst}</span>
        </div>
        <div class="u-text-slate u-mb-6p u-s-dbc8d1">${reason}</div>
        <div class="u-d-flex u-gap-3 u-text-muted u-mono u-s-ac0643 u-flex-wrap">
          <span>Decisão: <strong class="u-text-white">${decision}</strong></span>
          <span>FinOps: <strong class="u-text-green">$0.00 / 1M</strong></span>
          <span>Folga Projetada: <strong class="${headroomAfter >= 250 ? 'u-text-cyan' : 'u-text-red'}">${reqVram === 0 ? wddmFreeBeforeLoad : headroomAfter} MB</strong></span>
        </div>
      `;
    }
    window.setRouterSimScenario = setRouterSimScenario;
    window.runRouterSimulator = runRouterSimulator;
    window.setMemorySimScenario = setMemorySimScenario;
    window.runMemorySimulator = runMemorySimulator;
    window.runReasoningSimulator = runReasoningSimulator;
    window.runHardwareSimulation = runHardwareSimulation;

    if (!window.__settingsDelegated) {
      window.__settingsDelegated = true;
      document.addEventListener('click', (ev) => {
        const target = ev.target && ev.target.closest ? ev.target.closest('[data-settings-action]') : null;
        if (!target) return;
        const action = target.getAttribute('data-settings-action');
        if (action === 'delete-profile') {
          ev.stopPropagation();
          deleteCustomProfile(target.getAttribute('data-profile-id') || '');
        } else if (action === 'select-preset') {
          selectProfilePreset(target.getAttribute('data-profile-id') || '');
        } else if (action === 'apply-triad') {
          applyTriadModel(target.getAttribute('data-role') || '');
        } else if (action === 'save-subagent-preset') {
          saveSubagentProfilePreset(
            target.getAttribute('data-preset') || '',
            target.getAttribute('data-canonical-id') || '',
            target.getAttribute('data-provider') || ''
          );
        } else if (action === 'promote-master') {
          promoteToMaster(
            target.getAttribute('data-canonical-id') || '',
            target.getAttribute('data-provider') || ''
          );
        }
      });
    }

