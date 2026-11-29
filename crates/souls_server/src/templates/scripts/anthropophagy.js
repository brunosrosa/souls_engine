    // =========================================================================
    // ANTROPOFAGIA DIGITAL (7º PILAR - v0.9.5)
    // =========================================================================

    const ANTHRO_COL_STORAGE_KEY = 'souls_anthro_visible_cols_v1';
    const anthroState = {
      subtab: 'table',
      view: 'all',
      colPreset: 'executive',
      visibleCols: null,
      items: [],
      totalCount: 0,
      offset: 0,
      limit: 50,
      selected: new Set(),
      searchTimer: null,
      activeDossier: null,
      drawerTab: 'verdict',
      undoPrevious: null,
      undoTimer: null,
      sse: null,
      modelsMatrix: null,
      weights: null,
      focus: null,
      prompts: null,
      focusQueue: [],
      focusIndex: 0,
      focusGate: null,
    };

    const ANTHRO_STATUS_LABELS = {
      intake_pending: 'Na Fila',
      queued_for_triage: 'Triando',
      triaged_awaiting_hitl: 'Aguardando Triagem',
      approved_for_harvest: 'Liberado p/ Coleta',
      harvesting: 'Coletando',
      harvested: 'Coletado',
      distilling: 'Destilando',
      swarm_debating: '3 Lentes',
      synthesizing: 'Sintetizando',
      ready_for_hitl_decision: 'Aguardando Decisão',
      approved_for_deep_analysis: 'Aprovado p/ Uso',
      inspiration_reference: 'Referência Conceitual',
      watchlist: 'Observação',
      rejected: 'Descartado',
      short_circuited: 'Encerrado Cedo',
      stage_error: 'Erro em Etapa',
    };

    const ANTHRO_DECISION_OPTIONS = [
      { value: 'undecided', label: 'A decidir' },
      { value: 'approved_for_harvest', label: 'Liberar Coleta (Etapa 3)' },
      { value: 'approved_for_deep_analysis', label: 'Aprovar Incorporação' },
      { value: 'inspiration_reference', label: 'Referência Conceitual' },
      { value: 'watchlist', label: 'Observação' },
      { value: 'rejected', label: 'Descartar' },
    ];

    const ANTHRO_PRIORITY_OPTIONS = [
      { value: 'none', label: 'Sem prioridade' },
      { value: 'p0_critical', label: 'P0 Crítica' },
      { value: 'p1_high', label: 'P1 Alta' },
      { value: 'p2_medium', label: 'P2 Média' },
      { value: 'p3_low', label: 'P3 Baixa' },
    ];

    const ANTHRO_SLOT_LABELS = {
      scout: '1. Triagem Inicial (Scout)',
      distiller: '2. Destilação dos 11 Recortes',
      lens_a_product_ux: '3a. Lente Produto & Fluxo Humano',
      lens_b_architecture: '3b. Lente Arquitetura & Segurança',
      lens_c_operations: '3c. Lente Operações & Custos',
      synthesizer_narrative: '4a. Veredito Executivo & Ouro',
      synthesizer_enums_block3: '4b. Classificação & Matriz Estrutural',
    };

    const ANTHRO_WEIGHT_FIELDS = [
      { key: 'human_flow_value', label: 'Valor p/ Fluxo Humano', isPenalty: false },
      { key: 'model_logic_value', label: 'Lógica / Heurística', isPenalty: false },
      { key: 'novelty_delta', label: 'Delta de Novidade', isPenalty: false },
      { key: 'architectural_extractability', label: 'Extratibilidade Arq.', isPenalty: false },
      { key: 'bare_metal_fit', label: 'Aderência Local / Leve', isPenalty: false },
      { key: 'runtime_sovereignty', label: 'Soberania de Runtime', isPenalty: false },
      { key: 'operability', label: 'Operabilidade', isPenalty: false },
      { key: 'philosophical_fit', label: 'Alinhamento Constitucional', isPenalty: false },
      { key: 'creep_risk_penalty', label: 'Penalidade: Complexidade', isPenalty: true },
      { key: 'intrinsic_risk_penalty', label: 'Penalidade: Risco Intrínseco', isPenalty: true },
    ];

    const ANTHRO_ALL_COLUMNS = [
      // Identidade & Versão
      { key: 'project_name', label: 'Projeto', sticky: true, kind: 'project' },
      { key: 'batch_id', label: 'Lote', kind: 'text' },
      { key: 'user_tags', label: 'Tags', kind: 'list' },
      { key: 'intake_context_note', label: 'Nota Inicial', kind: 'wrap' },
      { key: 'analyzed_version', label: 'Versão Analisada', kind: 'mono' },
      { key: 'latest_online_version', label: 'Versão Online', kind: 'mono' },
      { key: 'version_drift_detected', label: 'Nova Versão?', kind: 'bool' },
      { key: 'stars_count', label: 'Estrelas', kind: 'num' },
      { key: 'spdx_license', label: 'Licença', kind: 'mono' },
      { key: 'license_policy_status', label: 'Política Licença', kind: 'license' },
      { key: 'stack_base', label: 'Stack Base', kind: 'list' },
      { key: 'repo_kind', label: 'Tipo Repo', kind: 'enum' },
      // Controle & HITL
      { key: 'pipeline_status', label: 'Status', kind: 'status' },
      { key: 'human_decision', label: 'Decisão Humana', kind: 'decision_inline' },
      { key: 'human_priority', label: 'Prioridade', kind: 'priority_inline' },
      { key: 'human_notes', label: 'Notas Operador', kind: 'wrap' },
      // Contexto & 3 Lentes
      { key: 'original_proposal_summary', label: 'Resumo Triagem', kind: 'wrap' },
      { key: 'declared_description', label: 'Descrição Original', kind: 'wrap' },
      { key: 'existing_engine_overlap', label: 'Sobreposição Engine', kind: 'wrap' },
      { key: 'lens_a_product_ux', label: 'Lente Produto/UX', kind: 'wrap' },
      { key: 'lens_b_architecture', label: 'Lente Arquitetura', kind: 'wrap' },
      { key: 'lens_c_operations', label: 'Lente Operações', kind: 'wrap' },
      { key: 'swarm_synthesis', label: 'Síntese Dialética', kind: 'wrap' },
      // Veredito & Riscos
      { key: 'executive_verdict', label: 'Veredito Executivo', kind: 'wrap' },
      { key: 'decision_rationale', label: 'Racional da Decisão', kind: 'wrap' },
      { key: 'primary_risk', label: 'Risco Primário', kind: 'wrap' },
      { key: 'red_line_constraint', label: 'Restrição Red Line', kind: 'wrap' },
      { key: 'where_ai_should_not_enter', label: 'Onde IA Não Entra', kind: 'wrap' },
      { key: 'observations', label: 'Observações', kind: 'wrap' },
      // Ouro & Anatomia
      { key: 'gold_to_extract', label: 'Ouro a Extrair', kind: 'wrap' },
      { key: 'deep_pattern', label: 'Padrão Profundo', kind: 'wrap' },
      { key: 'transplantable_core', label: 'Núcleo Extraível', kind: 'wrap' },
      { key: 'logic_math_heuristic', label: 'Heurística / Matemática', kind: 'wrap' },
      { key: 'real_structural_problem', label: 'Problema Real Resolvido', kind: 'wrap' },
      { key: 'technical_nuance', label: 'Nuance Técnica', kind: 'wrap' },
      { key: 'integration_exact_role', label: 'Papel no Souls', kind: 'wrap' },
      { key: 'must_components_product_ux', label: 'Componentes Produto/UX', kind: 'list' },
      { key: 'must_components_architecture', label: 'Componentes Arquitetura', kind: 'list' },
      { key: 'must_components_operations', label: 'Componentes Operações', kind: 'list' },
      { key: 'detected_toxic_deps', label: 'Deps Tóxicas', kind: 'list' },
      { key: 'do_not_absorb', label: 'Não Absorver', kind: 'list' },
      // Taxonomia & Destino
      { key: 'terminal_classification', label: 'Classificação IA', kind: 'enum' },
      { key: 'cannibalization_action', label: 'Ação Recomendada', kind: 'enum' },
      { key: 'category_macro', label: 'Categoria Macro', kind: 'enum' },
      { key: 'category_sub', label: 'Subcategoria', kind: 'text' },
      { key: 'extraction_horizon', label: 'Horizonte', kind: 'enum' },
      { key: 'integration_type', label: 'Tipo Integração', kind: 'enum' },
      { key: 'capability_nature_primary', label: 'Natureza Principal', kind: 'enum' },
      { key: 'architectural_topology', label: 'Topologia', kind: 'enum' },
      { key: 'landing_vectors', label: 'Vetores Destino', kind: 'list' },
      { key: 'target_crates', label: 'Módulos Alvo', kind: 'list' },
      // 16 Eixos Qualitativos
      { key: 'temporal_stability', label: 'Estabilidade Temporal', kind: 'enum' },
      { key: 'bare_metal_fit', label: 'Fit Local/Leve', kind: 'enum' },
      { key: 'extractability_level', label: 'Extratibilidade', kind: 'enum' },
      { key: 'runtime_sovereignty_fit', label: 'Soberania Runtime', kind: 'enum' },
      { key: 'local_first_fit', label: 'Fit Local-First', kind: 'enum' },
      { key: 'operability_level', label: 'Operabilidade', kind: 'enum' },
      { key: 'adoptability_friction', label: 'Atrito Adoção', kind: 'enum' },
      { key: 'sustainability_level', label: 'Sustentabilidade', kind: 'enum' },
      { key: 'maintenance_evolution_burden', label: 'Carga Manutenção', kind: 'enum' },
      { key: 'observability_recoverability', label: 'Observabilidade', kind: 'enum' },
      { key: 'degradation_behavior', label: 'Degradação', kind: 'enum' },
      { key: 'imperfection_tolerance', label: 'Tolerância a Falhas', kind: 'enum' },
      { key: 'discipline_dependency', label: 'Dep. Disciplina', kind: 'enum' },
      { key: 'entropy_lockin_risk', label: 'Risco Lock-in', kind: 'enum' },
      { key: 'design_misuse_risk', label: 'Risco Mau Uso', kind: 'enum' },
      { key: 'ethics_regulatory_risk', label: 'Risco Ético/Reg.', kind: 'enum' },
      // Scores Base & Derivados
      { key: 'score_overall_fit', label: 'Aderência Geral', kind: 'score' },
      { key: 'score_final', label: 'Nota Final', kind: 'score' },
      { key: 'score_human_flow_value', label: 'Fluxo Humano', kind: 'score10' },
      { key: 'score_novelty_delta', label: 'Novidade', kind: 'score10' },
      { key: 'score_model_logic_value', label: 'Valor Lógico', kind: 'score10' },
      { key: 'score_architectural_extractability', label: 'Extratibilidade (0-10)', kind: 'score10' },
      { key: 'score_bare_metal_fit', label: 'Fit Bare-Metal (0-10)', kind: 'score10' },
      { key: 'score_runtime_sovereignty', label: 'Soberania (0-10)', kind: 'score10' },
      { key: 'score_operability', label: 'Operabilidade (0-10)', kind: 'score10' },
      { key: 'score_philosophical_fit', label: 'Alinhamento (0-10)', kind: 'score10' },
      { key: 'score_ethics_safety', label: 'Ética & Segurança', kind: 'score10' },
      { key: 'score_creep_risk', label: 'Risco Creep', kind: 'score10' },
      { key: 'score_intrinsic_risk', label: 'Risco Intrínseco', kind: 'score10' },
      { key: 'score_architectural_priority', label: 'Prioridade Arq.', kind: 'score' },
      { key: 'score_human_product_priority', label: 'Prioridade Produto', kind: 'score' },
      { key: 'score_absorption_readiness', label: 'Prontidão Absorção', kind: 'score' },
      { key: 'score_operational_priority', label: 'Prioridade Operacional', kind: 'score' },
      { key: 'score_sustainability_adjusted_fit', label: 'Fit Sustentável', kind: 'score' },
      { key: 'embargo_status', label: 'Alerta Embargo', kind: 'embargo' },
      { key: 'retry_count', label: 'Tentativas', kind: 'num' },
    ];

    const ANTHRO_COLUMN_PRESETS = {
      executive: [
        'project_name', 'pipeline_status', 'human_decision', 'human_priority',
        'license_policy_status', 'spdx_license', 'stars_count', 'score_overall_fit',
        'score_human_flow_value', 'score_novelty_delta', 'embargo_status',
        'terminal_classification', 'cannibalization_action', 'executive_verdict', 'gold_to_extract',
      ],
      product_ux: [
        'project_name', 'pipeline_status', 'human_decision', 'score_human_flow_value',
        'score_human_product_priority', 'real_structural_problem', 'original_proposal_summary',
        'lens_a_product_ux', 'must_components_product_ux', 'where_ai_should_not_enter',
        'adoptability_friction', 'user_tags', 'intake_context_note',
      ],
      architecture: [
        'project_name', 'pipeline_status', 'stack_base', 'category_macro', 'category_sub',
        'target_crates', 'landing_vectors', 'score_architectural_priority', 'score_absorption_readiness',
        'transplantable_core', 'deep_pattern', 'logic_math_heuristic', 'integration_exact_role',
        'existing_engine_overlap', 'must_components_architecture', 'bare_metal_fit',
        'extractability_level', 'runtime_sovereignty_fit',
      ],
      risks_licenses: [
        'project_name', 'spdx_license', 'license_policy_status', 'embargo_status',
        'analyzed_version', 'latest_online_version', 'version_drift_detected',
        'primary_risk', 'red_line_constraint', 'detected_toxic_deps', 'do_not_absorb',
        'score_ethics_safety', 'score_creep_risk', 'score_intrinsic_risk',
        'entropy_lockin_risk', 'design_misuse_risk', 'ethics_regulatory_risk',
      ],
      full: ANTHRO_ALL_COLUMNS.map(c => c.key),
    };

    function anthroEsc(val) {
      if (typeof escapeHtml === 'function') return escapeHtml(val == null ? '' : String(val));
      return String(val == null ? '' : val)
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;')
        .replace(/'/g, '&#39;');
    }

    function ensureVisibleColsInitialized() {
      if (anthroState.visibleCols) return;
      try {
        const raw = localStorage.getItem(ANTHRO_COL_STORAGE_KEY);
        if (raw) {
          const parsed = JSON.parse(raw);
          if (Array.isArray(parsed) && parsed.length > 0) {
            anthroState.visibleCols = new Set(parsed);
            if (!anthroState.visibleCols.has('project_name')) anthroState.visibleCols.add('project_name');
            return;
          }
        }
      } catch (_) {}
      anthroState.visibleCols = new Set(ANTHRO_COLUMN_PRESETS.executive);
    }

    function persistVisibleCols() {
      if (!anthroState.visibleCols) return;
      try {
        localStorage.setItem(ANTHRO_COL_STORAGE_KEY, JSON.stringify(Array.from(anthroState.visibleCols)));
      } catch (_) {}
    }

    async function refreshAnthropophagyOverviewBadge() {
      try {
        const resp = await fetch('/api/v1/anthropophagy/overview');
        if (!resp.ok) return;
        const ov = await resp.json();
        const badge = document.getElementById('badge-anthropophagy-count');
        if (badge) badge.textContent = String(ov.hitl_total_pending || 0);
        const setTxt = (id, text) => {
          const el = document.getElementById(id);
          if (el) el.textContent = text;
        };
        setTxt('cockpit-anthro-total', String(ov.total_repos || 0));
        setTxt('cockpit-anthro-pending', String(ov.hitl_total_pending || 0));
        setTxt('cockpit-anthro-approved', String(ov.approved_deep_analysis_count || 0));
        const kTotal = document.querySelector('#anthro-kpi-total span');
        const kHitl = document.querySelector('#anthro-kpi-hitl span');
        const kApp = document.querySelector('#anthro-kpi-approved span');
        const kCost = document.querySelector('#anthro-kpi-cost span');
        if (kTotal) kTotal.textContent = `${ov.total_repos || 0} no catálogo`;
        if (kHitl) kHitl.textContent = `${ov.hitl_total_pending || 0} aguardando decisão`;
        if (kApp) kApp.textContent = `${ov.approved_deep_analysis_count || 0} aprovados`;
        if (kCost) kCost.textContent = `Gasto acumulado: US$ ${(ov.total_cost_usd || 0).toFixed(2)}`;
        const liveRunBadge = document.getElementById('anthro-live-run-badge');
        if (liveRunBadge) {
          const active = ov.active_runs_count || 0;
          liveRunBadge.textContent = String(active);
          liveRunBadge.classList.toggle('is-hidden', active <= 0);
        }
        const isEmpty = (ov.total_repos || 0) === 0;
        document.getElementById('anthro-empty-state')?.classList.toggle('is-hidden', !isEmpty);
        document.getElementById('anthro-table-card')?.classList.toggle('is-hidden', isEmpty);
        document.getElementById('anthro-view-pills')?.classList.toggle('is-hidden', isEmpty);
        document.querySelector('#anthro-pane-table .anthro-toolbar')?.classList.toggle('is-hidden', isEmpty);
        return ov;
      } catch (_) {
        return null;
      }
    }

    async function loadAnthropophagyTab() {
      ensureVisibleColsInitialized();
      renderAnthroColumnPicker();
      await refreshAnthropophagyOverviewBadge();
      if (anthroState.subtab === 'table') await fetchAnthroSolutions(anthroState.offset);
      if (anthroState.subtab === 'intake') await loadAnthroRuns();
      if (anthroState.subtab === 'models') await loadAnthroModelsConfig();
      if (anthroState.subtab === 'canon') await loadAnthroCanonAndWeights();
      if (anthroState.subtab === 'audit') await loadAnthroAuditHealth();
      connectAnthroSse();
    }

    function switchAnthroSubtab(name) {
      anthroState.subtab = name;
      document.querySelectorAll('#anthro-subnav .anthro-subnav-btn').forEach(btn => {
        btn.classList.toggle('active', btn.dataset.anthroSubtab === name);
      });
      document.querySelectorAll('#tab-anthropophagy .anthro-subpane').forEach(pane => {
        pane.classList.toggle('active', pane.id === `anthro-pane-${name}`);
      });
      if (name === 'table') fetchAnthroSolutions(anthroState.offset);
      else if (name === 'intake') loadAnthroRuns();
      else if (name === 'models') loadAnthroModelsConfig();
      else if (name === 'canon') loadAnthroCanonAndWeights();
      else if (name === 'audit') loadAnthroAuditHealth();
    }

    function setAnthroView(view) {
      anthroState.view = view;
      document.querySelectorAll('#anthro-view-pills .filter-provider-btn').forEach(b => {
        b.classList.toggle('active', b.dataset.view === view);
      });
      fetchAnthroSolutions(0);
    }

    function setAnthroColumnPreset(preset) {
      const list = ANTHRO_COLUMN_PRESETS[preset];
      if (!list) return;
      anthroState.colPreset = preset;
      anthroState.visibleCols = new Set(list);
      persistVisibleCols();
      document.querySelectorAll('.anthro-toolbar-presets [data-col-preset]').forEach(b => {
        b.classList.toggle('active', b.dataset.colPreset === preset);
      });
      renderAnthroColumnPicker();
      renderAnthroTable();
    }

    function toggleAnthroColumnPicker() {
      const panel = document.getElementById('anthro-col-picker-panel');
      if (panel) panel.classList.toggle('is-hidden');
    }

    function toggleAnthroColumn(colKey) {
      if (colKey === 'project_name') return;
      ensureVisibleColsInitialized();
      if (anthroState.visibleCols.has(colKey)) anthroState.visibleCols.delete(colKey);
      else anthroState.visibleCols.add(colKey);
      persistVisibleCols();
      renderAnthroTable();
    }

    function renderAnthroColumnPicker() {
      const grid = document.getElementById('anthro-col-picker-grid');
      if (!grid) return;
      ensureVisibleColsInitialized();
      grid.innerHTML = ANTHRO_ALL_COLUMNS.map(col => {
        const checked = anthroState.visibleCols.has(col.key) ? 'checked' : '';
        const disabled = col.key === 'project_name' ? 'disabled' : '';
        return `<label class="anthro-col-check">
          <input type="checkbox" ${checked} ${disabled} onchange="toggleAnthroColumn('${anthroEsc(col.key)}')" />
          <span>${anthroEsc(col.label)}</span>
        </label>`;
      }).join('');
    }

    function scheduleAnthroSearch() {
      clearTimeout(anthroState.searchTimer);
      anthroState.searchTimer = setTimeout(() => fetchAnthroSolutions(0), 220);
    }

    async function fetchAnthroSolutions(offset = 0) {
      anthroState.offset = Math.max(0, offset);
      const params = new URLSearchParams();
      params.set('view', anthroState.view || 'all');
      const q = document.getElementById('anthro-search-input')?.value?.trim();
      const batch = document.getElementById('anthro-filter-batch')?.value?.trim();
      const lic = document.getElementById('anthro-filter-license')?.value?.trim();
      const sortBy = document.getElementById('anthro-sort-by')?.value?.trim();
      if (q) params.set('search_query', q);
      if (batch) params.set('batch_id', batch);
      if (lic) params.set('license_policy', lic);
      if (sortBy) params.set('sort_by', sortBy);
      params.set('sort_desc', 'true');
      params.set('limit', String(anthroState.limit));
      params.set('offset', String(anthroState.offset));

      try {
        const resp = await fetch(`/api/v1/anthropophagy/solutions?${params.toString()}`);
        if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
        const page = await resp.json();
        anthroState.items = page.items || [];
        anthroState.totalCount = page.total_count || 0;
        renderAnthroTable();
      } catch (e) {
        const body = document.getElementById('anthro-table-body');
        if (body) body.innerHTML = `<tr><td class="u-text-danger">Falha ao carregar catálogo: ${anthroEsc(e.message)}</td></tr>`;
      }
    }

    function humanizeSlug(val) {
      if (!val) return '--';
      return String(val).replace(/_/g, ' ');
    }

    function renderAnthroCell(item, col) {
      const raw = item[col.key];
      switch (col.kind) {
        case 'project':
          return `<div class="u-d-flex u-items-center u-gap-2">
            <input type="checkbox" ${anthroState.selected.has(item.project_name) ? 'checked' : ''} onchange="toggleAnthroRowSelection('${anthroEsc(item.project_name)}', this.checked)" aria-label="Selecionar ${anthroEsc(item.project_name)}" />
            <button type="button" class="anthro-proj-btn" onclick="openAnthroDossier('${anthroEsc(item.project_name)}')">${anthroEsc(item.project_name)}</button>
          </div>`;
        case 'status': {
          const st = item.pipeline_status || 'intake_pending';
          const cls = st === 'approved_for_deep_analysis' ? 'anthro-badge-ok'
            : (st === 'stage_error' || st === 'rejected') ? 'anthro-badge-danger'
            : (st === 'triaged_awaiting_hitl' || st === 'ready_for_hitl_decision') ? 'anthro-badge-warn'
            : 'badge-champion';
          return `<span class="badge ${cls}">${anthroEsc(ANTHRO_STATUS_LABELS[st] || humanizeSlug(st))}</span>`;
        }
        case 'license': {
          const lp = item.license_policy_status || 'unknown';
          const cls = lp === 'permissive' ? 'anthro-badge-ok'
            : lp === 'copyleft_viral' ? 'anthro-badge-danger'
            : lp === 'restrictive' ? 'anthro-badge-warn'
            : 'badge-champion';
          const label = lp === 'permissive' ? 'Permissiva'
            : lp === 'copyleft_viral' ? 'Copyleft (Só Estudo)'
            : lp === 'restrictive' ? 'Restritiva'
            : 'Desconhecida';
          return `<span class="badge ${cls}">${anthroEsc(label)}</span>`;
        }
        case 'embargo': {
          const emb = item.embargo_status || 'clear';
          const cls = emb === 'clear' ? 'anthro-badge-ok' : 'anthro-badge-danger';
          return `<span class="badge ${cls}">${emb === 'clear' ? 'Liberado' : 'Atenção Risco'}</span>`;
        }
        case 'decision_inline': {
          const cur = item.human_decision || 'undecided';
          const opts = ANTHRO_DECISION_OPTIONS.map(o =>
            `<option value="${anthroEsc(o.value)}" ${o.value === cur ? 'selected' : ''}>${anthroEsc(o.label)}</option>`
          ).join('');
          return `<select class="form-control anthro-select-sm" onchange="applyAnthroInlineDecision('${anthroEsc(item.project_name)}', this.value, null)" aria-label="Decisão de ${anthroEsc(item.project_name)}">${opts}</select>`;
        }
        case 'priority_inline': {
          const cur = item.human_priority || 'none';
          const opts = ANTHRO_PRIORITY_OPTIONS.map(o =>
            `<option value="${anthroEsc(o.value)}" ${o.value === cur ? 'selected' : ''}>${anthroEsc(o.label)}</option>`
          ).join('');
          return `<select class="form-control" onchange="applyAnthroInlineDecision('${anthroEsc(item.project_name)}', '${anthroEsc(item.human_decision || 'undecided')}', this.value)" aria-label="Prioridade de ${anthroEsc(item.project_name)}">${opts}</select>`;
        }
        case 'score': {
          const n = Number(raw || 0);
          const cls = n >= 7.5 ? 'anthro-badge-ok' : n >= 5.0 ? 'anthro-badge-warn' : 'badge-champion';
          return `<span class="badge ${cls}">${n.toFixed(1)}</span>`;
        }
        case 'score10':
          return `<span class="mono">${Number(raw || 0)}/10</span>`;
        case 'num':
          return `<span class="mono">${Number(raw || 0).toLocaleString('pt-BR')}</span>`;
        case 'bool':
          return raw ? '<span class="badge anthro-badge-warn">Sim</span>' : '<span class="u-text-muted">Não</span>';
        case 'list':
          return Array.isArray(raw) && raw.length ? anthroEsc(raw.join(', ')) : '<span class="u-text-muted">--</span>';
        case 'wrap':
          return raw ? anthroEsc(raw) : '<span class="u-text-muted">--</span>';
        case 'mono':
          return raw ? `<span class="mono">${anthroEsc(raw)}</span>` : '<span class="u-text-muted">--</span>';
        case 'enum':
          return anthroEsc(humanizeSlug(raw));
        default:
          return raw ? anthroEsc(raw) : '<span class="u-text-muted">--</span>';
      }
    }

    function renderAnthroTable() {
      ensureVisibleColsInitialized();
      const head = document.getElementById('anthro-table-head');
      const body = document.getElementById('anthro-table-body');
      const pag = document.getElementById('anthro-pagination');
      if (!head || !body) return;

      const cols = ANTHRO_ALL_COLUMNS.filter(c => anthroState.visibleCols.has(c.key));
      head.innerHTML = `<tr>${cols.map((c, idx) => {
        const sticky = c.sticky ? ' class="anthro-sticky-col"' : '';
        if (idx === 0) {
          return `<th${sticky}><label class="u-d-flex u-items-center u-gap-2"><input type="checkbox" onchange="toggleAnthroSelectAll(this.checked)" aria-label="Selecionar todos" /><span>${anthroEsc(c.label)}</span></label></th>`;
        }
        return `<th${sticky}>${anthroEsc(c.label)}</th>`;
      }).join('')}</tr>`;

      if (!anthroState.items.length) {
        body.innerHTML = `<tr><td colspan="${cols.length}" class="u-text-muted">Nenhum repositório encontrado neste filtro. Adicione repositórios na aba "Ingestão &amp; Lotes".</td></tr>`;
      } else {
        body.innerHTML = anthroState.items.map(item => `<tr>${cols.map(c => {
          const classes = [];
          if (c.sticky) classes.push('anthro-sticky-col');
          if (c.kind === 'wrap' || c.kind === 'list') classes.push('anthro-cell-wrap');
          const clsAttr = classes.length ? ` class="${classes.join(' ')}"` : '';
          return `<td${clsAttr}>${renderAnthroCell(item, c)}</td>`;
        }).join('')}</tr>`).join('');
      }

      if (pag) {
        const start = anthroState.totalCount === 0 ? 0 : anthroState.offset + 1;
        const end = Math.min(anthroState.totalCount, anthroState.offset + anthroState.items.length);
        const hasPrev = anthroState.offset > 0;
        const hasNext = anthroState.offset + anthroState.limit < anthroState.totalCount;
        pag.innerHTML = `<span>Exibindo ${start}–${end} de ${anthroState.totalCount} repositórios</span>
          <div class="u-d-flex u-gap-2">
            <button type="button" class="btn btn-sm btn-secondary" ${hasPrev ? '' : 'disabled'} onclick="fetchAnthroSolutions(${Math.max(0, anthroState.offset - anthroState.limit)})">Anterior</button>
            <button type="button" class="btn btn-sm btn-secondary" ${hasNext ? '' : 'disabled'} onclick="fetchAnthroSolutions(${anthroState.offset + anthroState.limit})">Próxima</button>
          </div>`;
      }
      updateAnthroBatchBar();
    }

    function toggleAnthroRowSelection(projectName, checked) {
      if (checked) anthroState.selected.add(projectName);
      else anthroState.selected.delete(projectName);
      updateAnthroBatchBar();
    }

    function toggleAnthroSelectAll(checked) {
      anthroState.items.forEach(item => {
        if (checked) anthroState.selected.add(item.project_name);
        else anthroState.selected.delete(item.project_name);
      });
      renderAnthroTable();
    }

    function clearAnthroSelection() {
      anthroState.selected.clear();
      renderAnthroTable();
    }

    function updateAnthroBatchBar() {
      const bar = document.getElementById('anthro-batch-bar');
      const countEl = document.getElementById('anthro-batch-count');
      if (!bar || !countEl) return;
      const n = anthroState.selected.size;
      bar.classList.toggle('is-hidden', n === 0);
      countEl.textContent = `${n} selecionado(s)`;
    }

    async function applyAnthroInlineDecision(projectName, decision, priority) {
      const existing = anthroState.items.find(x => x.project_name === projectName);
      const prevDecision = existing ? existing.human_decision : 'undecided';
      const prevPriority = existing ? existing.human_priority : 'none';
      const prevNotes = existing ? existing.human_notes : null;

      try {
        const resp = await fetch('/api/v1/anthropophagy/decision', {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify({
            project_name: projectName,
            decision,
            priority: priority || (existing ? existing.human_priority : null),
          }),
        });
        if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
        showAnthroUndoToast({ projectName, prevDecision, prevPriority, prevNotes }, `Decisão salva para ${projectName}.`);
        await refreshAnthropophagyOverviewBadge();
        await fetchAnthroSolutions(anthroState.offset);
      } catch (e) {
        if (typeof showToast === 'function') showToast(`Erro ao salvar decisão: ${e.message}`, 'error');
      }
    }

    async function applyAnthroBatchDecision() {
      const projectNames = Array.from(anthroState.selected);
      if (!projectNames.length) return;
      const decision = document.getElementById('anthro-batch-decision-select')?.value || 'watchlist';
      try {
        const resp = await fetch('/api/v1/anthropophagy/decision/batch', {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify({ project_names: projectNames, decision }),
        });
        if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
        const res = await resp.json();
        if (typeof showToast === 'function') showToast(`Decisão aplicada em ${res.updated_count || projectNames.length} repositório(s).`, 'success');
        anthroState.selected.clear();
        await refreshAnthropophagyOverviewBadge();
        await fetchAnthroSolutions(anthroState.offset);
      } catch (e) {
        if (typeof showToast === 'function') showToast(`Erro no lote: ${e.message}`, 'error');
      }
    }

    function showAnthroUndoToast(prev, text) {
      anthroState.undoPrevious = prev;
      const toast = document.getElementById('anthro-undo-toast');
      const txt = document.getElementById('anthro-undo-text');
      if (txt) txt.textContent = text;
      if (toast) toast.classList.remove('is-hidden');
      clearTimeout(anthroState.undoTimer);
      anthroState.undoTimer = setTimeout(() => {
        if (toast) toast.classList.add('is-hidden');
        anthroState.undoPrevious = null;
      }, 5000);
    }

    async function undoLastAnthroDecision() {
      const prev = anthroState.undoPrevious;
      if (!prev) return;
      anthroState.undoPrevious = null;
      document.getElementById('anthro-undo-toast')?.classList.add('is-hidden');
      await fetch('/api/v1/anthropophagy/decision', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({
          project_name: prev.projectName,
          decision: prev.prevDecision || 'undecided',
          priority: prev.prevPriority || 'none',
          notes: prev.prevNotes,
        }),
      });
      if (prev.fromFocus) {
        const focusEl = document.getElementById('anthro-focus-overlay');
        if (focusEl && !focusEl.classList.contains('is-hidden')) {
          anthroState.focusIndex = Math.max(0, anthroState.focusIndex - 1);
          renderAnthroFocusCard();
        }
      }
      await refreshAnthropophagyOverviewBadge();
      await fetchAnthroSolutions(anthroState.offset);
    }

    async function estimateAndRunSelectedAnthro() {
      const names = Array.from(anthroState.selected);
      if (!names.length) return;
      switchAnthroSubtab('intake');
      await estimateAnthroRun(names);
    }

    // -------------------------------------------------------------------------
    // GAVETA LATERAL DO DOSSIÊ 360° (8 ABAS)
    // -------------------------------------------------------------------------
    async function openAnthroDossier(projectName) {
      const backdrop = document.getElementById('anthro-dossier-backdrop');
      const drawer = document.getElementById('anthro-dossier-drawer');
      const body = document.getElementById('anthro-dossier-body');
      if (backdrop) backdrop.classList.remove('is-hidden');
      if (drawer) drawer.classList.remove('is-hidden');
      if (body) body.innerHTML = '<div class="u-text-muted gh-text-xs">Carregando Dossiê 360°...</div>';

      try {
        const resp = await fetch(`/api/v1/anthropophagy/dossier?project_name=${encodeURIComponent(projectName)}`);
        if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
        const d = await resp.json();
        anthroState.activeDossier = d;
        const s = d.solution || {};
        const setTxt = (id, t) => { const el = document.getElementById(id); if (el) el.textContent = t; };
        setTxt('anthro-drawer-title', s.project_name || projectName);
        setTxt('anthro-drawer-status', ANTHRO_STATUS_LABELS[s.pipeline_status] || humanizeSlug(s.pipeline_status));
        setTxt('anthro-drawer-license', `${s.spdx_license || 'Unknown'} (${humanizeSlug(s.license_policy_status)})`);
        const urlEl = document.getElementById('anthro-drawer-url');
        if (urlEl) urlEl.href = s.repo_url || '#';
        switchAnthroDossierTab(anthroState.drawerTab || 'verdict');
      } catch (e) {
        if (body) body.innerHTML = `<div class="u-text-danger">Falha ao carregar dossiê: ${anthroEsc(e.message)}</div>`;
      }
    }

    function closeAnthroDossier() {
      document.getElementById('anthro-dossier-backdrop')?.classList.add('is-hidden');
      document.getElementById('anthro-dossier-drawer')?.classList.add('is-hidden');
    }

    function switchAnthroDossierTab(tab) {
      anthroState.drawerTab = tab;
      document.querySelectorAll('#anthro-drawer-tabs .anthro-drawer-tab').forEach(b => {
        b.classList.toggle('active', b.dataset.drawerTab === tab);
      });
      renderAnthroDossierBody();
    }

    function renderAnthroDossierBody() {
      const body = document.getElementById('anthro-dossier-body');
      const d = anthroState.activeDossier;
      if (!body || !d) return;
      const s = d.solution || {};
      const tab = anthroState.drawerTab;

      if (tab === 'verdict') {
        const allItems = d.score_breakdown || [];
        const renderBreakdownRow = item => `<tr>
          <td>${anthroEsc(item.label_pt)}</td>
          <td class="mono">${item.raw_score}/10</td>
          <td class="mono">${Number(item.weight).toFixed(2)}</td>
          <td><progress class="anthro-progress ${item.is_penalty ? 'anthro-progress-penalty' : ''}" value="${item.raw_score}" max="10"></progress></td>
          <td class="mono">${Number(item.contribution).toFixed(2)}</td>
        </tr>`;
        const favorRows = allItems.filter(i => !i.is_penalty).map(renderBreakdownRow).join('');
        const penaltyRows = allItems.filter(i => i.is_penalty).map(renderBreakdownRow).join('');
        const embargoWarn = s.embargo_status && s.embargo_status !== 'clear'
          ? '<div class="anthro-embargo-callout u-mb-3">Atenção: risco elevado detectado. Revise riscos e restrições antes de aprovar.</div>'
          : '';
        body.innerHTML = `
          ${embargoWarn}
          <div class="stat-row u-mb-4">
            <div class="stat-box"><div class="stat-lbl">Aderência Geral</div><div class="stat-num u-text-cyan">${Number(s.score_overall_fit || 0).toFixed(1)}/10</div></div>
            <div class="stat-box"><div class="stat-lbl">Fluxo Humano</div><div class="stat-num u-text-green">${s.score_human_flow_value || 0}/10</div></div>
            <div class="stat-box"><div class="stat-lbl">Novidade</div><div class="stat-num u-text-white">${s.score_novelty_delta || 0}/10</div></div>
            <div class="stat-box"><div class="stat-lbl">Alerta Embargo</div><div class="stat-num">${s.embargo_status === 'clear' ? 'Liberado' : 'Atenção'}</div></div>
          </div>
          <div class="gh-subpanel u-mb-3">
            <div class="u-fw-600 u-text-white u-mb-1">Veredito Executivo</div>
            <p class="u-m-0 u-text-secondary">${anthroEsc(s.executive_verdict || 'Ainda não sintetizado.')}</p>
          </div>
          <div class="gh-subpanel u-mb-3">
            <div class="u-fw-600 u-text-white u-mb-1">Sobreposição com o Ecossistema Atual</div>
            <p class="u-m-0 u-text-secondary">${anthroEsc(s.existing_engine_overlap || '--')}</p>
          </div>
          <div class="u-fw-600 u-text-white gh-text-xs u-mb-2">Pontos a favor</div>
          <div class="anthro-table-wrap u-mb-3">
            <table class="anthro-table">
              <thead><tr><th>Critério</th><th>Nota</th><th>Peso</th><th>Barra</th><th>Impacto</th></tr></thead>
              <tbody>${favorRows || '<tr><td colspan="5" class="u-text-muted">Sem pontuação detalhada ainda.</td></tr>'}</tbody>
            </table>
          </div>
          ${penaltyRows ? `<div class="u-fw-600 u-text-white gh-text-xs u-mb-2">Penalidades</div>
          <div class="anthro-table-wrap">
            <table class="anthro-table">
              <thead><tr><th>Critério</th><th>Nota</th><th>Peso</th><th>Barra</th><th>Impacto</th></tr></thead>
              <tbody>${penaltyRows}</tbody>
            </table>
          </div>` : ''}`;
        return;
      }

      if (tab === 'gold') {
        const list = arr => Array.isArray(arr) && arr.length ? arr.map(x => `<li>${anthroEsc(x)}</li>`).join('') : '<li class="u-text-muted">Nenhum item listado.</li>';
        body.innerHTML = `
          <div class="gh-subpanel u-mb-3"><strong class="u-text-white">Ouro a Extrair:</strong><p class="u-m-0 u-mt-1 u-text-secondary">${anthroEsc(s.gold_to_extract || '--')}</p></div>
          <div class="gh-subpanel u-mb-3"><strong class="u-text-white">Núcleo Extraível:</strong><p class="u-m-0 u-mt-1 u-text-secondary">${anthroEsc(s.transplantable_core || '--')}</p></div>
          <div class="gh-subpanel u-mb-3"><strong class="u-text-white">Padrão Profundo &amp; Heurística:</strong><p class="u-m-0 u-mt-1 u-text-secondary">${anthroEsc(s.deep_pattern || '--')} — ${anthroEsc(s.logic_math_heuristic || '--')}</p></div>
          <div class="gh-subpanel u-mb-3"><strong class="u-text-white">Onde IA Não Deve Entrar:</strong><p class="u-m-0 u-mt-1 u-text-secondary">${anthroEsc(s.where_ai_should_not_enter || '--')}</p></div>
          <div class="mm-grid-2">
            <div class="gh-subpanel"><strong class="u-text-white">Componentes Essenciais (Produto/UX):</strong><ul class="u-mt-2">${list(s.must_components_product_ux)}</ul></div>
            <div class="gh-subpanel"><strong class="u-text-white">Não Absorver / Descartar:</strong><ul class="u-mt-2">${list(s.do_not_absorb)}</ul></div>
          </div>`;
        return;
      }

      if (tab === 'lenses') {
        body.innerHTML = `
          <div class="gh-subpanel u-mb-3"><strong class="u-text-white">Lente Produto &amp; Fluxo Humano:</strong><p class="u-m-0 u-mt-1 u-text-secondary">${anthroEsc(s.lens_a_product_ux || '--')}</p></div>
          <div class="gh-subpanel u-mb-3"><strong class="u-text-white">Lente Arquitetura &amp; Segurança:</strong><p class="u-m-0 u-mt-1 u-text-secondary">${anthroEsc(s.lens_b_architecture || '--')}</p></div>
          <div class="gh-subpanel u-mb-3"><strong class="u-text-white">Lente Operações &amp; Custos:</strong><p class="u-m-0 u-mt-1 u-text-secondary">${anthroEsc(s.lens_c_operations || '--')}</p></div>
          <div class="gh-subpanel"><strong class="u-text-white">Síntese Dialética:</strong><p class="u-m-0 u-mt-1 u-text-secondary">${anthroEsc(s.swarm_synthesis || '--')}</p></div>`;
        return;
      }

      if (tab === 'axes') {
        const axes = [
          ['Estabilidade Temporal', s.temporal_stability], ['Fit Bare-Metal', s.bare_metal_fit],
          ['Extratibilidade', s.extractability_level], ['Soberania Runtime', s.runtime_sovereignty_fit],
          ['Local-First', s.local_first_fit], ['Operabilidade', s.operability_level],
          ['Atrito de Adoção', s.adoptability_friction], ['Sustentabilidade', s.sustainability_level],
          ['Carga Manutenção', s.maintenance_evolution_burden], ['Observabilidade', s.observability_recoverability],
          ['Degradação', s.degradation_behavior], ['Tolerância a Falhas', s.imperfection_tolerance],
          ['Dep. Disciplina', s.discipline_dependency], ['Risco Lock-in', s.entropy_lockin_risk],
          ['Risco Mau Uso', s.design_misuse_risk], ['Risco Ético/Reg.', s.ethics_regulatory_risk],
        ];
        body.innerHTML = `<div class="anthro-weights-grid">${axes.map(([lbl, v]) =>
          `<div class="gh-subpanel"><div class="gh-text-xs u-text-muted">${anthroEsc(lbl)}</div><div class="u-fw-600 u-text-white">${anthroEsc(humanizeSlug(v))}</div></div>`
        ).join('')}</div>`;
        return;
      }

      if (tab === 'blobs') {
        const blobs = d.blobs || [];
        body.innerHTML = blobs.length ? blobs.map(b => `
          <details class="lab-drawer u-mb-2">
            <summary>${anthroEsc(b.artifact_type)} — Qualidade ${Number(b.quality?.total_score || 0).toFixed(0)}/100 (${b.byte_size || 0} bytes)</summary>
            <div class="u-p-3"><pre class="mm-lean-pre">${anthroEsc(b.payload_text || '')}</pre></div>
          </details>`).join('') : '<div class="u-text-muted">Nenhum recorte estático coletado ainda.</div>';
        return;
      }

      if (tab === 'essences') {
        const ess = d.essences || [];
        body.innerHTML = ess.length ? ess.map(e => `
          <div class="gh-subpanel u-mb-2">
            <div class="u-d-flex u-justify-between u-mb-1"><strong class="u-text-white">${anthroEsc(e.essence_name)}</strong><span class="gh-text-xs u-text-muted">${e.token_count || 0} tokens</span></div>
            <p class="u-m-0 u-text-secondary">${anthroEsc(e.payload_essence || '')}</p>
          </div>`).join('') : '<div class="u-text-muted">Nenhuma essência destilada ainda.</div>';
        return;
      }

      if (tab === 'history') {
        const hist = d.history || [];
        body.innerHTML = hist.length ? hist.map(h => `
          <div class="gh-subpanel u-mb-2">
            <div class="u-fw-600 u-text-white">${anthroEsc(h.analyzed_version)} — Nota ${Number(h.score_overall_fit || 0).toFixed(1)}/10</div>
            <div class="gh-text-xs u-text-muted">${anthroEsc(humanizeSlug(h.terminal_classification))} &bull; ${anthroEsc(h.spdx_license)}</div>
          </div>`).join('') : '<div class="u-text-muted">Nenhuma versão anterior arquivada.</div>';
        return;
      }

      // tab === 'actions'
      const decOpts = ANTHRO_DECISION_OPTIONS.map(o => `<option value="${anthroEsc(o.value)}" ${o.value === s.human_decision ? 'selected' : ''}>${anthroEsc(o.label)}</option>`).join('');
      const prioOpts = ANTHRO_PRIORITY_OPTIONS.map(o => `<option value="${anthroEsc(o.value)}" ${o.value === s.human_priority ? 'selected' : ''}>${anthroEsc(o.label)}</option>`).join('');
      body.innerHTML = `
        <div class="gh-subpanel u-mb-3">
          <div class="u-fw-600 u-text-white u-mb-2">Decisão Humana &amp; Anotações</div>
          <div class="anthro-form-row u-mb-2">
            <select id="anthro-drawer-decision" class="form-control">${decOpts}</select>
            <select id="anthro-drawer-priority" class="form-control">${prioOpts}</select>
          </div>
          <textarea id="anthro-drawer-notes" rows="3" class="form-control u-mb-2" placeholder="Suas notas práticas para esta solução...">${anthroEsc(s.human_notes || '')}</textarea>
          <button type="button" class="btn btn-sm btn-primary" onclick="saveAnthroDossierDecision()">Salvar Decisão</button>
        </div>
        <div class="gh-subpanel">
          <div class="u-fw-600 u-text-white u-mb-2">Memória de Longo Prazo &amp; Dossiê</div>
          <div class="u-d-flex u-gap-2 u-flex-wrap">
            <button type="button" class="btn btn-sm btn-secondary" onclick="promoteAnthroToMemory('${anthroEsc(s.project_name)}')">Promover ao Cofre de Memória</button>
            <button type="button" class="btn btn-sm btn-secondary" onclick="copyAnthroDossierMarkdown()">Copiar Dossiê Spec (Markdown)</button>
          </div>
          <div class="gh-text-xs u-text-muted u-mt-2" id="anthro-drawer-action-status"></div>
        </div>`;
    }

    async function saveAnthroDossierDecision() {
      const projectName = anthroState.activeDossier?.solution?.project_name;
      if (!projectName) return;
      const decision = document.getElementById('anthro-drawer-decision')?.value || 'undecided';
      const priority = document.getElementById('anthro-drawer-priority')?.value || 'none';
      const notes = document.getElementById('anthro-drawer-notes')?.value || '';
      const resp = await fetch('/api/v1/anthropophagy/decision', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ project_name: projectName, decision, priority, notes }),
      });
      if (resp.ok) {
        if (typeof showToast === 'function') showToast('Decisão e notas salvas!', 'success');
        await refreshAnthropophagyOverviewBadge();
        await fetchAnthroSolutions(anthroState.offset);
        await openAnthroDossier(projectName);
      }
    }

    async function copyAnthroDossierMarkdown() {
      const projectName = anthroState.activeDossier?.solution?.project_name;
      if (!projectName) return;
      try {
        const resp = await fetch(`/api/v1/anthropophagy/export?format=markdown&project_name=${encodeURIComponent(projectName)}`);
        const md = await resp.text();
        if (navigator.clipboard) await navigator.clipboard.writeText(md);
        const st = document.getElementById('anthro-drawer-action-status');
        if (st) st.textContent = 'Spec Dossier copiado para a área de transferência.';
        if (typeof showToast === 'function') showToast('Spec Dossier copiado em Markdown!', 'success');
      } catch (e) {
        if (typeof showToast === 'function') showToast(`Erro ao exportar: ${e.message}`, 'error');
      }
    }

    async function promoteAnthroToMemory(projectName) {
      try {
        const resp = await fetch('/api/v1/anthropophagy/promote', {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify({ project_name: projectName, include_epistemic: true }),
        });
        const res = await resp.json();
        const st = document.getElementById('anthro-drawer-action-status');
        if (!resp.ok) throw new Error(res.error || `HTTP ${resp.status}`);
        if (st) st.textContent = `Promovido com sucesso (${res.report?.ladybug_edges_created || 0} conexões no grafo).`;
        if (typeof showToast === 'function') showToast('Solução promovida ao Hipocampo L2!', 'success');
      } catch (e) {
        if (typeof showToast === 'function') showToast(`Falha na promoção: ${e.message}`, 'error');
      }
    }

    function exportAnthroCsv() {
      const params = new URLSearchParams();
      params.set('format', 'csv');
      params.set('view', anthroState.view || 'all');
      const batch = document.getElementById('anthro-filter-batch')?.value?.trim();
      if (batch) params.set('batch_id', batch);
      window.open(`/api/v1/anthropophagy/export?${params.toString()}`, '_blank');
    }

    // -------------------------------------------------------------------------
    // INGESTÃO, IMPORTAÇÃO & EXECUÇÃO SSE
    // -------------------------------------------------------------------------
    async function enqueueAnthroRepos() {
      const rawText = document.getElementById('anthro-intake-urls')?.value || '';
      const batchId = document.getElementById('anthro-intake-batch')?.value?.trim() || 'manual_batch';
      const tagsRaw = document.getElementById('anthro-intake-tags')?.value || '';
      const note = document.getElementById('anthro-intake-note')?.value?.trim() || null;
      const autoRadar = Boolean(document.getElementById('anthro-intake-autoradar')?.checked);
      const autoTriage = Boolean(document.getElementById('anthro-intake-autotriage')?.checked);
      const userTags = tagsRaw.split(',').map(s => s.trim()).filter(Boolean);
      const lines = rawText.split(/\r?\n/).map(s => s.trim()).filter(Boolean);
      const fb = document.getElementById('anthro-intake-feedback');
      if (!lines.length) {
        if (fb) fb.textContent = 'Informe ao menos uma URL ou slug dono/repo.';
        return;
      }
      const items = lines.map(u => ({ repo_url: u, user_tags: userTags, intake_context_note: note }));
      const resp = await fetch('/api/v1/anthropophagy/enqueue', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ batch_id: batchId, items, auto_radar: autoRadar, auto_triage: autoTriage }),
      });
      const res = await resp.json();
      if (resp.ok) {
        if (fb) fb.textContent = `Adicionados: ${res.enqueued_count}, já existiam: ${res.skipped_duplicates}, inválidos: ${(res.invalid_entries || []).length}.`;
        await refreshAnthropophagyOverviewBadge();
        await loadAnthroRuns();
      } else if (fb) {
        fb.textContent = res.error || 'Erro ao enfileirar repositórios.';
      }
    }

    function toggleAnthroImportMode() {
      const kind = document.getElementById('anthro-import-kind')?.value || 'csv';
      document.getElementById('anthro-import-file-box')?.classList.toggle('is-hidden', kind === 'google_sheet');
      document.getElementById('anthro-import-gsheet-box')?.classList.toggle('is-hidden', kind !== 'google_sheet');
    }

    function handleAnthroImportFile(input) {
      const file = input?.files?.[0];
      if (!file) return;
      const reader = new FileReader();
      reader.onload = () => {
        const ta = document.getElementById('anthro-import-text');
        if (ta) ta.value = String(reader.result || '');
      };
      reader.readAsText(file);
    }

    async function importAnthroLegacy() {
      const sourceKind = document.getElementById('anthro-import-kind')?.value || 'csv';
      const batchId = document.getElementById('anthro-import-batch')?.value?.trim() || null;
      const payloadText = document.getElementById('anthro-import-text')?.value || '';
      const spreadsheetId = document.getElementById('anthro-import-sheet-id')?.value?.trim() || null;
      const sheetRange = document.getElementById('anthro-import-sheet-range')?.value?.trim() || null;
      const fb = document.getElementById('anthro-import-feedback');
      const resp = await fetch('/api/v1/anthropophagy/import', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({
          source_kind: sourceKind,
          batch_id: batchId,
          payload_text: sourceKind === 'google_sheet' ? null : payloadText,
          spreadsheet_id: spreadsheetId,
          sheet_range: sheetRange,
        }),
      });
      const res = await resp.json();
      if (resp.ok) {
        if (fb) fb.textContent = `Importados: ${res.imported_count}, atualizados: ${res.updated_count}.`;
        await refreshAnthropophagyOverviewBadge();
      } else if (fb) {
        fb.textContent = res.error || 'Falha ao importar.';
      }
    }

    function buildAnthroRunPayload(explicitProjects) {
      return {
        project_names: Array.isArray(explicitProjects) ? explicitProjects : [],
        batch_id: document.getElementById('anthro-run-batch')?.value?.trim() || null,
        target_stage: document.getElementById('anthro-run-stage')?.value || 'full_to_verdict',
        max_batch_cost_usd: parseFloat(document.getElementById('anthro-run-budget')?.value || '2.0'),
      };
    }

    async function estimateAnthroRun(explicitProjects = null) {
      const box = document.getElementById('anthro-estimate-box');
      const resp = await fetch('/api/v1/anthropophagy/run/estimate', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(buildAnthroRunPayload(explicitProjects)),
      });
      const est = await resp.json();
      if (box) {
        box.classList.remove('is-hidden');
        if (resp.ok) {
          box.innerHTML = `<strong class="u-text-white">Pré-voo de Custo:</strong> ${est.repos_matched} repositório(s) elegível(eis) &bull;
            Faixa estimada: <strong class="u-text-cyan">US$ ${Number(est.estimated_min_cost_usd || 0).toFixed(4)} a US$ ${Number(est.estimated_max_cost_usd || 0).toFixed(4)}</strong>
            (${(est.estimated_input_tokens || 0).toLocaleString('pt-BR')} tokens entrada).`;
        } else {
          box.textContent = est.error || 'Erro ao estimar custo.';
        }
      }
    }

    async function startAnthroRun(explicitProjects = null) {
      connectAnthroSse();
      const resp = await fetch('/api/v1/anthropophagy/run', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(buildAnthroRunPayload(explicitProjects)),
      });
      const res = await resp.json();
      if (resp.ok) {
        if (typeof showToast === 'function') showToast(`Execução iniciada (${res.run_id})`, 'success');
        await loadAnthroRuns();
        await refreshAnthropophagyOverviewBadge();
      } else if (typeof showToast === 'function') {
        showToast(res.error || 'Erro ao iniciar execução', 'error');
      }
    }

    async function cancelAnthroRun(runId) {
      await fetch(`/api/v1/anthropophagy/run/${encodeURIComponent(runId)}/cancel`, { method: 'POST' });
      await loadAnthroRuns();
    }

    async function loadAnthroRuns() {
      const list = document.getElementById('anthro-runs-list');
      if (!list) return;
      try {
        const resp = await fetch('/api/v1/anthropophagy/runs?limit=20');
        if (!resp.ok) return;
        const data = await resp.json();
        const runs = data.runs || [];
        const activeIds = new Set(data.active_run_ids || []);
        if (!runs.length) {
          list.innerHTML = '<div class="gh-text-xs u-text-muted">Nenhuma execução registrada ainda.</div>';
          return;
        }
        list.innerHTML = runs.map(r => {
          const running = r.status === 'running' || activeIds.has(r.run_id);
          return `<div class="gh-subpanel u-d-flex u-justify-between u-items-center u-gap-2">
            <div>
              <div class="u-fw-600 u-text-white gh-text-xs">${anthroEsc(r.run_id)} (${anthroEsc(r.status)})</div>
              <div class="gh-text-xs u-text-muted">${r.repos_completed}/${r.repos_total} concl. &bull; Falhas: ${r.repos_failed} &bull; US$ ${Number(r.total_cost_usd || 0).toFixed(4)}</div>
            </div>
            ${running ? `<button type="button" class="btn btn-sm btn-secondary" onclick="cancelAnthroRun('${anthroEsc(r.run_id)}')">Cancelar</button>` : ''}
          </div>`;
        }).join('');
      } catch (_) {}
    }

    function connectAnthroSse() {
      if (anthroState.sse) return;
      try {
        const es = new EventSource('/api/v1/anthropophagy/stream');
        es.onmessage = ev => {
          let parsed = null;
          try { parsed = JSON.parse(ev.data); } catch (_) { return; }
          const feed = document.getElementById('anthro-sse-feed');
          if (feed) {
            const label = parsed.event ? `${humanizeSlug(parsed.event)}: ${parsed.project_name || parsed.run_id || ''}` : ev.data;
            const div = document.createElement('div');
            div.className = 'anthro-sse-item';
            div.textContent = label;
            feed.prepend(div);
            while (feed.children.length > 40) feed.removeChild(feed.lastChild);
          }
          if (parsed.event === 'run_completed' || parsed.event === 'run_cancelled' || parsed.event === 'decision_updated' || parsed.event === 'repo_stage_completed') {
            refreshAnthropophagyOverviewBadge();
            if (anthroState.subtab === 'table') fetchAnthroSolutions(anthroState.offset);
            if (anthroState.subtab === 'intake') loadAnthroRuns();
          }
        };
        es.onerror = () => {
          if (anthroState.sse) {
            anthroState.sse.close();
            anthroState.sse = null;
          }
        };
        anthroState.sse = es;
      } catch (_) {}
    }

    function disconnectAnthroSse() {
      if (anthroState.sse) {
        anthroState.sse.close();
        anthroState.sse = null;
      }
    }

    // -------------------------------------------------------------------------
    // MODELOS & ROTEAMENTO
    // -------------------------------------------------------------------------
    async function loadAnthroModelsConfig() {
      const resp = await fetch('/api/v1/anthropophagy/config/models');
      if (!resp.ok) return;
      anthroState.modelsMatrix = await resp.json();
      renderAnthroModelsMatrix();
    }

    function renderAnthroModelsMatrix() {
      const m = anthroState.modelsMatrix;
      if (!m) return;
      const bEl = document.getElementById('anthro-models-max-budget');
      const cEl = document.getElementById('anthro-models-concurrency');
      if (bEl) bEl.value = m.default_max_batch_cost_usd ?? 2.0;
      if (cEl) cEl.value = m.default_concurrency ?? 2;
      const tbody = document.getElementById('anthro-models-tbody');
      if (!tbody) return;
      tbody.innerHTML = (m.bindings || []).map((b, idx) => `
        <tr data-binding-idx="${idx}">
          <td class="u-fw-600 u-text-white">${anthroEsc(ANTHRO_SLOT_LABELS[b.slot] || b.slot)}</td>
          <td>
            <select class="form-control anthro-slot-mode">
              <option value="auto_pareto" ${b.mode === 'auto_pareto' ? 'selected' : ''}>Automático (Pareto)</option>
              <option value="explicit_cloud" ${b.mode === 'explicit_cloud' ? 'selected' : ''}>Cloud Específico</option>
              <option value="explicit_local" ${b.mode === 'explicit_local' ? 'selected' : ''}>Local ($0)</option>
              <option value="agentic_cli" ${b.mode === 'agentic_cli' ? 'selected' : ''}>CLI Agêntica</option>
            </select>
          </td>
          <td><input type="text" class="form-control anthro-slot-provider" value="${anthroEsc(b.provider_id || '')}" placeholder="auto / openrouter" /></td>
          <td><input type="text" class="form-control anthro-slot-model" value="${anthroEsc(b.model_id || '')}" placeholder="modelo" /></td>
          <td><input type="text" class="form-control anthro-slot-fallbacks" value="${anthroEsc((b.fallback_models || []).join(', '))}" /></td>
          <td><input type="number" class="form-control anthro-slot-tokens" value="${b.max_tokens || 2000}" /></td>
          <td><input type="number" class="form-control anthro-slot-timeout" value="${b.timeout_secs || 90}" /></td>
        </tr>`).join('');
    }

    async function applyAnthroModelPreset(preset) {
      const resp = await fetch('/api/v1/anthropophagy/config/models', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ preset }),
      });
      if (resp.ok) {
        anthroState.modelsMatrix = await resp.json();
        renderAnthroModelsMatrix();
        const st = document.getElementById('anthro-models-status');
        if (st) st.textContent = `Perfil '${preset}' aplicado e salvo.`;
      }
    }

    async function saveAnthroModelsConfig() {
      const m = anthroState.modelsMatrix;
      if (!m) return;
      const rows = Array.from(document.querySelectorAll('#anthro-models-tbody tr'));
      const bindings = rows.map((tr, i) => ({
        slot: m.bindings[i].slot,
        mode: tr.querySelector('.anthro-slot-mode').value,
        provider_id: tr.querySelector('.anthro-slot-provider').value.trim() || null,
        model_id: tr.querySelector('.anthro-slot-model').value.trim() || null,
        fallback_models: tr.querySelector('.anthro-slot-fallbacks').value.split(',').map(s => s.trim()).filter(Boolean),
        temperature: m.bindings[i].temperature ?? 0.0,
        max_tokens: parseInt(tr.querySelector('.anthro-slot-tokens').value, 10) || 2000,
        timeout_secs: parseInt(tr.querySelector('.anthro-slot-timeout').value, 10) || 90,
      }));
      const matrix = {
        active_preset: m.active_preset,
        default_max_batch_cost_usd: parseFloat(document.getElementById('anthro-models-max-budget')?.value || '2.0'),
        default_concurrency: parseInt(document.getElementById('anthro-models-concurrency')?.value || '2', 10) || 2,
        bindings,
      };
      const resp = await fetch('/api/v1/anthropophagy/config/models', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ matrix }),
      });
      const st = document.getElementById('anthro-models-status');
      if (resp.ok) {
        anthroState.modelsMatrix = await resp.json();
        if (st) st.textContent = 'Matriz de modelos salva com sucesso.';
      } else if (st) {
        st.textContent = 'Falha ao salvar matriz de modelos.';
      }
    }

    // -------------------------------------------------------------------------
    // PRIORIDADES, PESOS & CRITÉRIOS
    // -------------------------------------------------------------------------
    async function loadAnthroCanonAndWeights() {
      const [rW, rC, rP] = await Promise.all([
        fetch('/api/v1/anthropophagy/config/weights'),
        fetch('/api/v1/anthropophagy/config/canon'),
        fetch('/api/v1/anthropophagy/config/prompts'),
      ]);
      if (rW.ok) {
        anthroState.weights = await rW.json();
        renderAnthroWeightsSliders();
      }
      if (rC.ok) {
        const c = await rC.json();
        anthroState.focus = c.focus || {};
        const pEl = document.getElementById('anthro-focus-priorities');
        const dEl = document.getElementById('anthro-focus-deprioritize');
        if (pEl) pEl.value = anthroState.focus.priorities_markdown || '';
        if (dEl) dEl.value = anthroState.focus.deprioritize_markdown || '';
        renderAnthroCanonPreview(c.preview);
      }
      if (rP.ok) {
        const p = await rP.json();
        const setVal = (id, v) => { const el = document.getElementById(id); if (el) el.value = v || ''; };
        setVal('anthro-prompt-scout', p.scout_criteria);
        setVal('anthro-prompt-distiller', p.distiller_criteria);
        setVal('anthro-prompt-lensa', p.lens_a_criteria);
        setVal('anthro-prompt-lensb', p.lens_b_criteria);
        setVal('anthro-prompt-lensc', p.lens_c_criteria);
        setVal('anthro-prompt-synthesizer', p.synthesizer_criteria);
      }
    }

    function renderAnthroCanonPreview(preview) {
      if (!preview) return;
      const meta = document.getElementById('anthro-canon-preview-meta');
      const txt = document.getElementById('anthro-canon-preview-text');
      if (meta) meta.textContent = `SHA-256: ${preview.sha256 || '--'} | ~${preview.estimated_tokens || 0} tokens | Seções: ${(preview.sections_included || []).join(', ')}`;
      if (txt) txt.textContent = preview.compiled_markdown || '';
    }

    function renderAnthroWeightsSliders() {
      const grid = document.getElementById('anthro-weights-grid');
      const w = anthroState.weights;
      if (!grid || !w) return;
      grid.innerHTML = ANTHRO_WEIGHT_FIELDS.map(f => {
        const max = f.isPenalty ? '0.50' : '0.60';
        const v = Number(w[f.key] || 0).toFixed(2);
        return `<div class="anthro-weight-row">
          <div class="anthro-weight-head">
            <span>${anthroEsc(f.label)}</span>
            <strong class="mono" id="anthro-wval-${anthroEsc(f.key)}">${v}</strong>
          </div>
          <input type="range" min="0" max="${max}" step="0.01" value="${v}" oninput="onAnthroWeightSlide('${anthroEsc(f.key)}', this.value)" />
        </div>`;
      }).join('');
      updateAnthroWeightsSum();
    }

    function onAnthroWeightSlide(key, val) {
      if (!anthroState.weights) return;
      anthroState.weights[key] = parseFloat(val);
      const lbl = document.getElementById(`anthro-wval-${key}`);
      if (lbl) lbl.textContent = Number(val).toFixed(2);
      updateAnthroWeightsSum();
    }

    function updateAnthroWeightsSum() {
      const w = anthroState.weights;
      if (!w) return;
      const posSum = ANTHRO_WEIGHT_FIELDS.filter(f => !f.isPenalty).reduce((acc, f) => acc + Number(w[f.key] || 0), 0);
      const sumEl = document.getElementById('anthro-weights-sum');
      if (sumEl) {
        sumEl.textContent = `Soma positiva: ${posSum.toFixed(2)}`;
        sumEl.className = Math.abs(posSum - 1.0) <= 0.01 ? 'badge anthro-badge-ok' : 'badge anthro-badge-warn';
      }
    }

    function normalizeAnthroWeights() {
      const w = anthroState.weights;
      if (!w) return;
      const pos = ANTHRO_WEIGHT_FIELDS.filter(f => !f.isPenalty);
      const sum = pos.reduce((acc, f) => acc + Number(w[f.key] || 0), 0);
      if (sum <= 0) return;
      let running = 0;
      pos.forEach((f, idx) => {
        if (idx === pos.length - 1) w[f.key] = Math.max(0, Number((1.0 - running).toFixed(2)));
        else {
          w[f.key] = Number((Number(w[f.key]) / sum).toFixed(2));
          running += w[f.key];
        }
      });
      renderAnthroWeightsSliders();
    }

    async function saveAnthroWeights() {
      if (!anthroState.weights) return;
      const st = document.getElementById('anthro-weights-status');
      const resp = await fetch('/api/v1/anthropophagy/config/weights', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(anthroState.weights),
      });
      const res = await resp.json();
      if (resp.ok) {
        if (st) st.textContent = `Pesos salvos! ${res.recalculated_count || 0} linha(s) recalculada(s).`;
        await fetchAnthroSolutions(anthroState.offset);
      } else if (st) {
        st.textContent = res.error || 'A soma dos pesos positivos deve ser 1.00.';
      }
    }

    async function saveAnthroFocus() {
      const st = document.getElementById('anthro-focus-status');
      const payload = {
        priorities_markdown: document.getElementById('anthro-focus-priorities')?.value || '',
        deprioritize_markdown: document.getElementById('anthro-focus-deprioritize')?.value || '',
        updated_at: Math.floor(Date.now() / 1000),
      };
      const resp = await fetch('/api/v1/anthropophagy/config/canon', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(payload),
      });
      const res = await resp.json();
      if (resp.ok) {
        if (st) st.textContent = 'Prioridades atualizadas!';
        renderAnthroCanonPreview(res.preview);
      } else if (st) {
        st.textContent = res.error || 'Erro ao salvar prioridades.';
      }
    }

    async function saveAnthroPrompts(resetFlag) {
      const st = document.getElementById('anthro-prompts-status');
      const getVal = id => document.getElementById(id)?.value?.trim() || null;
      const payload = resetFlag
        ? { reset: true, updated_at: Math.floor(Date.now() / 1000) }
        : {
            scout_criteria: getVal('anthro-prompt-scout'),
            distiller_criteria: getVal('anthro-prompt-distiller'),
            lens_a_criteria: getVal('anthro-prompt-lensa'),
            lens_b_criteria: getVal('anthro-prompt-lensb'),
            lens_c_criteria: getVal('anthro-prompt-lensc'),
            synthesizer_criteria: getVal('anthro-prompt-synthesizer'),
            updated_at: Math.floor(Date.now() / 1000),
          };
      const resp = await fetch('/api/v1/anthropophagy/config/prompts', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(payload),
      });
      if (resp.ok) {
        if (st) st.textContent = resetFlag ? 'Critérios restaurados ao padrão.' : 'Critérios salvos.';
        if (resetFlag) await loadAnthroCanonAndWeights();
      } else if (st) {
        st.textContent = 'Erro ao salvar critérios.';
      }
    }

    // -------------------------------------------------------------------------
    // AUDITORIA, GITHUB TOKEN 1-CLIQUE & HIGIENE
    // -------------------------------------------------------------------------
    async function loadAnthroAuditHealth() {
      const [ov, hResp] = await Promise.all([
        refreshAnthropophagyOverviewBadge(),
        fetch('/api/v1/anthropophagy/health/sidecars'),
      ]);
      if (ov) {
        const setT = (id, t) => { const el = document.getElementById(id); if (el) el.textContent = t; };
        setT('anthro-audit-avg-cost', `US$ ${Number(ov.avg_cost_per_repo_usd || 0).toFixed(4)}`);
        setT('anthro-audit-cache-hit', `${Math.round((ov.avg_cache_hit_ratio || 0) * 100)}%`);
        setT('anthro-audit-blob-avg', `${Number(ov.avg_blob_quality_score || 0).toFixed(1)}/100`);
      }
      if (!hResp.ok) return;
      const h = await hResp.json();
      const tokBadge = document.getElementById('anthro-github-token-status');
      if (tokBadge) {
        tokBadge.textContent = h.github_token_configured ? 'Token Ativo (5.000 req/h)' : 'Modo Anônimo (60 req/h)';
        tokBadge.className = h.github_token_configured ? 'badge anthro-badge-ok' : 'badge anthro-badge-warn';
      }
      const scGrid = document.getElementById('anthro-sidecars-grid');
      if (scGrid) {
        scGrid.innerHTML = (h.sidecars || []).map(sc => `
          <div class="gh-subpanel">
            <div class="u-d-flex u-justify-between u-items-center u-mb-1">
              <strong class="u-text-white">${anthroEsc(sc.name)}</strong>
              <span class="badge ${sc.available ? 'anthro-badge-ok' : 'anthro-badge-warn'}">${sc.available ? 'Pronto' : 'Ausente'}</span>
            </div>
            <div class="gh-text-xs u-text-muted">${anthroEsc(sc.version_banner || 'Verificado')}</div>
          </div>`).join('');
      }
      const bBody = document.getElementById('anthro-blob-quality-body');
      if (bBody) {
        const rows = h.blob_quality || [];
        bBody.innerHTML = rows.length ? rows.map(r => `<tr>
          <td>${anthroEsc(r.artifact_type)}</td>
          <td class="mono">${r.count}</td>
          <td><progress class="anthro-progress" value="${Math.round(r.avg_score || 0)}" max="100"></progress> <span class="mono">${Number(r.avg_score || 0).toFixed(1)}</span></td>
        </tr>`).join('') : '<tr><td colspan="3" class="u-text-muted">Nenhum recorte avaliado ainda.</td></tr>';
      }
    }

    async function saveAnthroGithubToken() {
      const inp = document.getElementById('anthro-github-token-input');
      const fb = document.getElementById('anthro-github-token-feedback');
      const token = inp?.value?.trim() || '';
      if (!token) {
        if (fb) fb.textContent = 'Cole um token GitHub válido antes de salvar.';
        return;
      }
      const resp = await fetch('/api/v1/system/credentials/save', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ key: 'GITHUB_TOKEN', value: token }),
      });
      const res = await resp.json();
      if (resp.ok) {
        if (inp) inp.value = '';
        if (fb) fb.textContent = res.message || 'Token GitHub salvo com sucesso!';
        await loadAnthroAuditHealth();
      } else if (fb) {
        fb.textContent = res.message || 'Erro ao salvar token GitHub.';
      }
    }

    async function purgeAnthroRejectedBlobs() {
      const fb = document.getElementById('anthro-purge-feedback');
      const resp = await fetch('/api/v1/anthropophagy/maintenance/purge-blobs', { method: 'POST' });
      const res = await resp.json();
      if (resp.ok && fb) fb.textContent = `${res.deleted_blobs || 0} recorte(s) removido(s).`;
    }

    // -------------------------------------------------------------------------
    // ONBOARDING, TRIAGEM RELÂMPAGO & COMPARADOR LADO A LADO (v0.9.5 Phase 8B)
    // -------------------------------------------------------------------------
    function startAnthroImportOnboarding() {
      switchAnthroSubtab('intake');
      document.getElementById('anthro-import-kind')?.focus();
    }

    async function openAnthroFocusTriage() {
      let targetView = (anthroState.view === 'hitl1_triage' || anthroState.view === 'hitl2_decision')
        ? anthroState.view
        : 'hitl2_decision';
      let resp = await fetch(`/api/v1/anthropophagy/solutions?view=${encodeURIComponent(targetView)}&limit=200&sort_by=score_overall_fit&sort_desc=true`);
      let page = resp.ok ? await resp.json() : { items: [] };
      let items = page.items || [];
      if (!items.length && targetView === 'hitl2_decision' && anthroState.view !== 'hitl2_decision') {
        targetView = 'hitl1_triage';
        resp = await fetch(`/api/v1/anthropophagy/solutions?view=hitl1_triage&limit=200&sort_by=score_overall_fit&sort_desc=true`);
        page = resp.ok ? await resp.json() : { items: [] };
        items = page.items || [];
      }
      if (!items.length) {
        if (typeof showToast === 'function') showToast('Nenhum repositório aguardando sua decisão agora.', 'info');
        return;
      }
      anthroState.focusQueue = items;
      anthroState.focusIndex = 0;
      anthroState.focusGate = targetView;
      document.getElementById('anthro-focus-overlay')?.classList.remove('is-hidden');
      renderAnthroFocusCard();
    }

    function renderAnthroFocusCard() {
      const body = document.getElementById('anthro-focus-card-body');
      const prog = document.getElementById('anthro-focus-progress');
      if (!body) return;
      const total = anthroState.focusQueue.length;
      if (anthroState.focusIndex >= total) {
        if (prog) prog.textContent = `${total} de ${total}`;
        body.innerHTML = `<div class="gh-subpanel">
          <div class="u-fw-700 u-text-white u-mb-2">Fila concluída!</div>
          <p class="u-m-0 u-mb-3 u-text-secondary">Você revisou todos os ${total} repositórios desta fila.</p>
          <button type="button" class="btn btn-sm btn-primary" onclick="closeAnthroFocusTriage()">Voltar para a Super-Tabela</button>
        </div>`;
        return;
      }
      const item = anthroState.focusQueue[anthroState.focusIndex];
      if (prog) prog.textContent = `${anthroState.focusIndex + 1} de ${total}`;

      const st = item.pipeline_status || 'intake_pending';
      const lp = item.license_policy_status || 'unknown';
      const lpCls = lp === 'permissive' ? 'anthro-badge-ok'
        : lp === 'copyleft_viral' ? 'anthro-badge-danger'
        : lp === 'restrictive' ? 'anthro-badge-warn'
        : 'badge-champion';
      const lpLabel = lp === 'permissive' ? 'Permissiva'
        : lp === 'copyleft_viral' ? 'Copyleft (Só Estudo)'
        : lp === 'restrictive' ? 'Restritiva'
        : 'Desconhecida';
      const copyleftBanner = lp === 'copyleft_viral'
        ? '<div class="anthro-copyleft-banner u-mb-3">Licença copyleft forte: use apenas como referência conceitual, sem copiar código.</div>'
        : '';
      const summaryText = st === 'triaged_awaiting_hitl'
        ? (item.original_proposal_summary || item.declared_description || 'Sem resumo de triagem ainda.')
        : (item.executive_verdict || item.original_proposal_summary || 'Ainda não sintetizado.');
      const embargoCls = (item.embargo_status || 'clear') === 'clear' ? 'anthro-badge-ok' : 'anthro-badge-danger';
      const embargoText = (item.embargo_status || 'clear') === 'clear' ? 'Liberado' : 'Atenção Risco';

      body.innerHTML = `
        ${copyleftBanner}
        <div class="u-d-flex u-justify-between u-items-start u-flex-wrap u-gap-2 u-mb-3">
          <div>
            <div class="u-fw-700 u-text-white">${anthroEsc(item.project_name)}</div>
            <div class="gh-text-xs u-text-muted">${Number(item.stars_count || 0).toLocaleString('pt-BR')} estrelas &bull; Versão ${anthroEsc(item.analyzed_version || '--')}</div>
          </div>
          <div class="u-d-flex u-gap-2 u-flex-wrap">
            <span class="badge badge-champion">${anthroEsc(ANTHRO_STATUS_LABELS[st] || humanizeSlug(st))}</span>
            <span class="badge ${lpCls}">${anthroEsc(item.spdx_license || '--')} (${anthroEsc(lpLabel)})</span>
            <span class="badge ${embargoCls}">${embargoText}</span>
          </div>
        </div>
        <div class="gh-subpanel u-mb-3">
          <div class="gh-text-xs u-text-muted u-mb-1">${st === 'triaged_awaiting_hitl' ? 'Resumo da Triagem Inicial' : 'Veredito Executivo'}</div>
          <p class="u-m-0 u-text-secondary">${anthroEsc(summaryText)}</p>
        </div>
        <div class="mm-grid-2 u-mb-3">
          <div class="gh-subpanel">
            <div class="gh-text-xs u-text-muted u-mb-1">Ouro a Extrair</div>
            <div class="gh-text-xs u-text-white">${anthroEsc(item.gold_to_extract || '--')}</div>
          </div>
          <div class="gh-subpanel">
            <div class="gh-text-xs u-text-muted u-mb-1">Risco Primário</div>
            <div class="gh-text-xs u-text-white">${anthroEsc(item.primary_risk || '--')}</div>
          </div>
        </div>
        <div class="stat-row">
          <div class="stat-box">
            <div class="stat-lbl">Aderência Geral (${Number(item.score_overall_fit || 0).toFixed(1)}/10)</div>
            <progress class="anthro-progress" value="${Math.round(Number(item.score_overall_fit || 0))}" max="10"></progress>
          </div>
          <div class="stat-box">
            <div class="stat-lbl">Fluxo Humano (${item.score_human_flow_value || 0}/10)</div>
            <progress class="anthro-progress" value="${item.score_human_flow_value || 0}" max="10"></progress>
          </div>
          <div class="stat-box">
            <div class="stat-lbl">Novidade (${item.score_novelty_delta || 0}/10)</div>
            <progress class="anthro-progress" value="${item.score_novelty_delta || 0}" max="10"></progress>
          </div>
        </div>`;
    }

    async function anthroFocusAction(action) {
      if (anthroState.focusIndex >= anthroState.focusQueue.length) return;
      const item = anthroState.focusQueue[anthroState.focusIndex];
      if (!item) return;

      if (action === 'dossier') {
        openAnthroDossier(item.project_name);
        return;
      }
      if (action === 'skip') {
        anthroState.focusIndex += 1;
        renderAnthroFocusCard();
        return;
      }

      let decision = 'watchlist';
      if (action === 'approve') {
        if (item.license_policy_status === 'copyleft_viral') {
          decision = 'inspiration_reference';
          if (typeof showToast === 'function') showToast('Licença copyleft: registrado como referência conceitual.', 'warning');
        } else if (item.pipeline_status === 'triaged_awaiting_hitl') {
          decision = 'approved_for_harvest';
        } else {
          decision = 'approved_for_deep_analysis';
        }
      } else if (action === 'watch') {
        decision = 'watchlist';
      } else if (action === 'inspire') {
        decision = 'inspiration_reference';
      } else if (action === 'reject') {
        decision = 'rejected';
      }

      const prevDecision = item.human_decision || 'undecided';
      const prevPriority = item.human_priority || 'none';
      const prevNotes = item.human_notes || null;

      try {
        const resp = await fetch('/api/v1/anthropophagy/decision', {
          method: 'POST',
          headers: { 'content-type': 'application/json' },
          body: JSON.stringify({
            project_name: item.project_name,
            decision,
            priority: item.human_priority || null,
          }),
        });
        if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
        showAnthroUndoToast(
          { projectName: item.project_name, prevDecision, prevPriority, prevNotes, fromFocus: true },
          `Decisão salva para ${item.project_name}.`
        );
        anthroState.focusIndex += 1;
        renderAnthroFocusCard();
        refreshAnthropophagyOverviewBadge();
      } catch (e) {
        if (typeof showToast === 'function') showToast(`Erro ao salvar decisão: ${e.message}`, 'error');
      }
    }

    function closeAnthroFocusTriage() {
      document.getElementById('anthro-focus-overlay')?.classList.add('is-hidden');
      fetchAnthroSolutions(anthroState.offset);
    }

    function handleAnthroFocusKey(e) {
      if (e.ctrlKey || e.metaKey || e.altKey) return;
      const t = e.target;
      if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT' || t.isContentEditable)) return;

      const drawer = document.getElementById('anthro-dossier-drawer');
      if (drawer && !drawer.classList.contains('is-hidden')) {
        if (e.key === 'Escape') {
          e.preventDefault();
          closeAnthroDossier();
        }
        return;
      }

      const cmpOverlay = document.getElementById('anthro-compare-overlay');
      if (cmpOverlay && !cmpOverlay.classList.contains('is-hidden')) {
        if (e.key === 'Escape') {
          e.preventDefault();
          closeAnthroCompare();
        }
        return;
      }

      const focusOverlay = document.getElementById('anthro-focus-overlay');
      if (!focusOverlay || focusOverlay.classList.contains('is-hidden')) return;

      const k = e.key.toLowerCase();
      if (k === 'a') { e.preventDefault(); anthroFocusAction('approve'); }
      else if (k === 'w') { e.preventDefault(); anthroFocusAction('watch'); }
      else if (k === 'i') { e.preventDefault(); anthroFocusAction('inspire'); }
      else if (k === 'r') { e.preventDefault(); anthroFocusAction('reject'); }
      else if (k === 'd') { e.preventDefault(); anthroFocusAction('dossier'); }
      else if (e.key === 'ArrowRight') { e.preventDefault(); anthroFocusAction('skip'); }
      else if (k === 'u') { e.preventDefault(); undoLastAnthroDecision(); }
      else if (e.key === 'Escape') { e.preventDefault(); closeAnthroFocusTriage(); }
    }

    document.addEventListener('keydown', handleAnthroFocusKey);

    async function compareSelectedAnthro() {
      const names = Array.from(anthroState.selected);
      if (names.length < 2 || names.length > 4) {
        if (typeof showToast === 'function') showToast('Selecione de 2 a 4 repositórios para comparar.', 'info');
        return;
      }
      const overlay = document.getElementById('anthro-compare-overlay');
      const grid = document.getElementById('anthro-compare-grid');
      if (overlay) overlay.classList.remove('is-hidden');
      if (grid) grid.innerHTML = '<div class="u-text-muted gh-text-xs u-p-3">Carregando comparação...</div>';

      try {
        const dossiers = await Promise.all(
          names.map(async name => {
            const resp = await fetch(`/api/v1/anthropophagy/dossier?project_name=${encodeURIComponent(name)}`);
            if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
            return resp.json();
          })
        );
        const sols = dossiers.map(d => d.solution || {});
        const rowsSpec = [
          { label: 'Licença', fmt: s => s.spdx_license || '--' },
          { label: 'Política de licença', fmt: s => s.license_policy_status === 'permissive' ? 'Permissiva' : s.license_policy_status === 'copyleft_viral' ? 'Copyleft (Só Estudo)' : humanizeSlug(s.license_policy_status) },
          { label: 'Status', fmt: s => ANTHRO_STATUS_LABELS[s.pipeline_status] || humanizeSlug(s.pipeline_status) },
          { label: 'Estrelas', num: s => Number(s.stars_count || 0), fmt: s => Number(s.stars_count || 0).toLocaleString('pt-BR') },
          { label: 'Versão', fmt: s => s.analyzed_version || '--' },
          { label: 'Aderência Geral', num: s => Number(s.score_overall_fit || 0), fmt: s => Number(s.score_overall_fit || 0).toFixed(1) },
          { label: 'Fluxo Humano', num: s => Number(s.score_human_flow_value || 0), fmt: s => `${s.score_human_flow_value || 0}/10` },
          { label: 'Novidade', num: s => Number(s.score_novelty_delta || 0), fmt: s => `${s.score_novelty_delta || 0}/10` },
          { label: 'Prioridade Arquitetural', num: s => Number(s.score_architectural_priority || 0), fmt: s => Number(s.score_architectural_priority || 0).toFixed(1) },
          { label: 'Prontidão de Absorção', num: s => Number(s.score_absorption_readiness || 0), fmt: s => Number(s.score_absorption_readiness || 0).toFixed(1) },
          { label: 'Alerta Embargo', fmt: s => (s.embargo_status || 'clear') === 'clear' ? 'Liberado' : 'Atenção Risco' },
          { label: 'Classificação IA', fmt: s => humanizeSlug(s.terminal_classification) },
          { label: 'Ação Recomendada', fmt: s => humanizeSlug(s.cannibalization_action) },
          { label: 'Categoria', fmt: s => `${humanizeSlug(s.category_macro)}${s.category_sub ? ` / ${s.category_sub}` : ''}` },
          { label: 'Módulos Alvo', fmt: s => Array.isArray(s.target_crates) && s.target_crates.length ? s.target_crates.join(', ') : '--' },
          { label: 'Veredito', fmt: s => s.executive_verdict || '--' },
          { label: 'Ouro a Extrair', fmt: s => s.gold_to_extract || '--' },
          { label: 'Núcleo Extraível', fmt: s => s.transplantable_core || '--' },
          { label: 'Risco Primário', fmt: s => s.primary_risk || '--' },
          { label: 'Restrição', fmt: s => s.red_line_constraint || '--' },
        ];

        const headHtml = `<tr><th>Critério</th>${sols.map(s =>
          `<th><button type="button" class="anthro-proj-btn" onclick="openAnthroDossier('${anthroEsc(s.project_name)}')">${anthroEsc(s.project_name)}</button></th>`
        ).join('')}</tr>`;

        const bodyRows = rowsSpec.map(row => {
          let maxVal = null;
          if (row.num) {
            maxVal = Math.max(...sols.map(row.num));
          }
          const cells = sols.map(s => {
            const isBest = row.num && maxVal > 0 && row.num(s) === maxVal;
            const cls = isBest ? ' class="anthro-compare-best"' : '';
            return `<td${cls}>${anthroEsc(row.fmt(s))}</td>`;
          }).join('');
          return `<tr><th>${anthroEsc(row.label)}</th>${cells}</tr>`;
        }).join('');

        const decRow = `<tr><th>Decisão Humana</th>${sols.map(s => {
          const cur = s.human_decision || 'undecided';
          const opts = ANTHRO_DECISION_OPTIONS.map(o =>
            `<option value="${anthroEsc(o.value)}" ${o.value === cur ? 'selected' : ''}>${anthroEsc(o.label)}</option>`
          ).join('');
          return `<td><select class="form-control anthro-select-sm" onchange="applyAnthroInlineDecision('${anthroEsc(s.project_name)}', this.value, null)">${opts}</select></td>`;
        }).join('')}</tr>`;

        if (grid) {
          grid.innerHTML = `<table class="anthro-table anthro-compare-table"><thead>${headHtml}</thead><tbody>${bodyRows}${decRow}</tbody></table>`;
        }
      } catch (e) {
        if (grid) grid.innerHTML = `<div class="u-text-danger u-p-3">Falha ao carregar comparação: ${anthroEsc(e.message)}</div>`;
      }
    }

    function closeAnthroCompare() {
      document.getElementById('anthro-compare-overlay')?.classList.add('is-hidden');
    }

    window.loadAnthropophagyTab = loadAnthropophagyTab;
    window.refreshAnthropophagyOverviewBadge = refreshAnthropophagyOverviewBadge;
    window.switchAnthroSubtab = switchAnthroSubtab;
    window.setAnthroView = setAnthroView;
    window.setAnthroColumnPreset = setAnthroColumnPreset;
    window.toggleAnthroColumnPicker = toggleAnthroColumnPicker;
    window.toggleAnthroColumn = toggleAnthroColumn;
    window.scheduleAnthroSearch = scheduleAnthroSearch;
    window.fetchAnthroSolutions = fetchAnthroSolutions;
    window.toggleAnthroRowSelection = toggleAnthroRowSelection;
    window.toggleAnthroSelectAll = toggleAnthroSelectAll;
    window.clearAnthroSelection = clearAnthroSelection;
    window.applyAnthroInlineDecision = applyAnthroInlineDecision;
    window.applyAnthroBatchDecision = applyAnthroBatchDecision;
    window.undoLastAnthroDecision = undoLastAnthroDecision;
    window.estimateAndRunSelectedAnthro = estimateAndRunSelectedAnthro;
    window.openAnthroDossier = openAnthroDossier;
    window.closeAnthroDossier = closeAnthroDossier;
    window.switchAnthroDossierTab = switchAnthroDossierTab;
    window.saveAnthroDossierDecision = saveAnthroDossierDecision;
    window.copyAnthroDossierMarkdown = copyAnthroDossierMarkdown;
    window.promoteAnthroToMemory = promoteAnthroToMemory;
    window.exportAnthroCsv = exportAnthroCsv;
    window.enqueueAnthroRepos = enqueueAnthroRepos;
    window.toggleAnthroImportMode = toggleAnthroImportMode;
    window.handleAnthroImportFile = handleAnthroImportFile;
    window.importAnthroLegacy = importAnthroLegacy;
    window.estimateAnthroRun = estimateAnthroRun;
    window.startAnthroRun = startAnthroRun;
    window.cancelAnthroRun = cancelAnthroRun;
    window.loadAnthroRuns = loadAnthroRuns;
    window.connectAnthroSse = connectAnthroSse;
    window.disconnectAnthroSse = disconnectAnthroSse;
    window.loadAnthroModelsConfig = loadAnthroModelsConfig;
    window.applyAnthroModelPreset = applyAnthroModelPreset;
    window.saveAnthroModelsConfig = saveAnthroModelsConfig;
    window.loadAnthroCanonAndWeights = loadAnthroCanonAndWeights;
    window.onAnthroWeightSlide = onAnthroWeightSlide;
    window.normalizeAnthroWeights = normalizeAnthroWeights;
    window.saveAnthroWeights = saveAnthroWeights;
    window.saveAnthroFocus = saveAnthroFocus;
    window.saveAnthroPrompts = saveAnthroPrompts;
    window.loadAnthroAuditHealth = loadAnthroAuditHealth;
    window.saveAnthroGithubToken = saveAnthroGithubToken;
    window.purgeAnthroRejectedBlobs = purgeAnthroRejectedBlobs;
    window.startAnthroImportOnboarding = startAnthroImportOnboarding;
    window.openAnthroFocusTriage = openAnthroFocusTriage;
    window.closeAnthroFocusTriage = closeAnthroFocusTriage;
    window.anthroFocusAction = anthroFocusAction;
    window.handleAnthroFocusKey = handleAnthroFocusKey;
    window.compareSelectedAnthro = compareSelectedAnthro;
    window.closeAnthroCompare = closeAnthroCompare;
