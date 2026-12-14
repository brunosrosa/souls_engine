    // =========================================================================
    // CAMADA BASE I18N (PT-BR -> EN) — MILESTONE v0.9.8 (EXPANDIDA)
    // =========================================================================

    window.SOULS_I18N = {
      'pt-BR': {
        'nav.group.daily': 'Uso Diário',
        'nav.group.lab': 'Laboratório',
        'nav.home': 'Início',
        'nav.life': 'Minha Vida',
        'nav.research': 'Pesquisa',
        'nav.models': 'Meus Modelos',
        'nav.settings': 'Configurações',
        'nav.inbox': 'Aprovações',
        'nav.voice_vision': 'Voz & Visão',
        'nav.notebooks': 'Meus Cadernos',
        'nav.lab.refs': 'Referências',
        'nav.lab.skills': 'Habilidades & MCP',
        'nav.lab.personas': 'Personalidades',
        'nav.lab.evolve': 'Auto-Aprendizado',
        'nav.lab.subagents': 'Subagentes',
        'nav.lab.connections': 'Conexões & CLIs',
        'mode.simple': 'Essencial',
        'mode.advanced': 'Avançado',
        'topbar.search': 'Buscar...',
        'topbar.open_external': 'Abrir fora',
        'topbar.sidebar_toggle': 'Recolher ou expandir menu lateral',
        'pc.health.title': 'Saúde do PC e Motor Local',
        'pc.state.quiet': 'PC livre',
        'pc.state.active': 'Em uso',
        'pc.state.heavy_load': 'PC ocupado',
        'pc.state.unknown': 'Verificando PC',
        'pc.deferred.none': 'Nenhuma tarefa em espera',
        'pc.deferred.one': '1 tarefa aguardando o PC esfriar ou liberar',
        'pc.deferred.many': '{count} tarefas aguardando o PC liberar',
        'pc.row.brain': 'Cérebro ativo',
        'pc.row.profile': 'Perfil ativo',
        'pc.row.gpu': 'GPU',
        'pc.row.vram': 'Memória de vídeo',
        'pc.row.uptime': 'Tempo ativo',
        'home.greeting.morning': 'Bom dia',
        'home.greeting.afternoon': 'Boa tarde',
        'home.greeting.evening': 'Boa noite',
        'home.deck.mode.note': 'Anotar',
        'home.deck.mode.research': 'Pesquisar',
        'home.deck.mode.cmd': 'Comandos',
        'home.deck.save': 'Salvar nota',
        'home.deck.research': 'Iniciar pesquisa',
        'home.deck.run': 'Executar',
        'home.day.title': 'Seu Dia',
        'home.day.open_life': 'Abrir Minha Vida',
        'home.day.agenda': 'Agenda',
        'home.day.today': 'Hoje',
        'home.day.priorities': 'Prioridades',
        'home.day.recent_research': 'Pesquisas recentes',
        'home.assistant.title': 'Assistente Padrão',
        'home.assistant.connected': 'Conectado',
        'home.assistant.change': 'Trocar modelo padrão',
        'home.assistant.continuity': 'Aplicado em novas sessões. Chats já abertos seguem com o modelo original para manter a continuidade.',
        'home.assistant.deals_chip': 'Ofertas ativas',
        'home.assistant.free_chip': 'Gratuitos ($0)',
        'home.pulse.economy': 'Economia Real',
        'home.pulse.memory': 'Memória & Grafo',
        'home.pulse.gpu': 'Saúde do Motor',
        'picker.title': 'Escolher Assistente Padrão',
        'picker.subtitle': 'Aplicado em novas sessões sem interromper conversas abertas.',
        'picker.tab.all': 'Todos',
        'picker.tab.deals': 'Ofertas',
        'picker.tab.free': 'Gratuitos',
        'picker.tab.favorites': 'Favoritos',
        'picker.tab.cloud': 'Nuvem',
        'picker.tab.local': 'Meu PC ($0)',
        'picker.search_placeholder': 'Buscar qualquer modelo por nome, lab (ex.: hy4, claude, qwen)...',
        'picker.recents': 'Mais usados recentemente',
        'picker.empty.favorites': 'Você ainda não favoritou nenhum modelo — clique na estrela ★ ao lado de qualquer modelo.',
        'picker.empty.deals': 'Nenhuma oferta promocional detectada na última sincronização.',
        'picker.empty.free': 'Nenhum modelo gratuito ($0) encontrado no catálogo atual.',
        'picker.empty.default': 'Nenhum modelo encontrado para esse filtro.',
        'picker.free.include_unauthed': 'Mostrar também gratuitos de gateways sem chave',
        'cloud.title': 'Cloud Arena — Melhores Modelos de IA em Nuvem',
        'cloud.subtitle': 'Monitoramento diário de inteligência, tarifas ($/1M) e velocidade dos modelos líderes de mercado.',
        'cloud.sync_btn': 'Sincronizar Tarifas na Nuvem',
        'cloud.spotlight.new': 'Novos Lançamentos',
        'cloud.spotlight.free': 'Gratuitos ($0)',
        'cloud.spotlight.promos': 'Promoções Ativas',
        'cloud.sort.usage': 'Mais utilizados (Uso + Destaque)',
        'cloud.sort.newest': 'Mais recentes (Lançamentos)',
        'cloud.filter.nous': 'Nous Portal',
        'cloud.filter.deals': 'Ofertas',
        'cloud.filter.free': 'Gratuitos ($0)',
        'cloud.filter.ready': 'Prontos',
        'cloud.filter.favorites': 'Favoritos',
        'cloud.filter.openrouter': 'OpenRouter',
        'cloud.filter.all': 'Todos (Mercado)',
        'cloud.policy.label': 'Políticas:',
        'cloud.policy.zdr': 'Sem Retenção (ZDR)',
        'cloud.policy.open_weight': 'Pesos Abertos',
        'cloud.policy.unmoderated': 'Sem Moderação',
        'cloud.xray.title': 'Raio-X do Score',
        'cloud.xray.subtitle': 'Composição do score, preços reais e política de privacidade',
        'cloud.xray.apply': 'Usar este modelo',
        'cloud.xray.not_published': 'Não publicado',
        'cloud.xray.bench.general': 'Inteligência Geral (ELO)',
        'cloud.xray.bench.coding': 'Engenharia & Código',
        'cloud.xray.bench.bfcl': 'Uso de Ferramentas (BFCL)',
        'cloud.xray.bench.ifeval': 'Aderência a Instruções (IFEval)',
        'cloud.xray.bench.gpqa': 'Raciocínio Científico (GPQA)',
        'cloud.xray.bench.hard': 'Hard Prompts (ELO)',
        'cloud.xray.bench.vision': 'Visão Multimodal (VQA)',
        'cloud.xray.policy.zdr': 'Privacidade Zero Data Retention',
        'cloud.xray.policy.weights': 'Licença / Pesos',
        'cloud.xray.policy.moderation': 'Moderação na API',
        'cloud.xray.policy.gateways': 'Gateways disponíveis',
        'settings.heading.brain': 'Cérebro & Identidade',
        'settings.heading.finops': 'Orçamento & Economia',
        'settings.heading.memory': 'Memória & Privacidade',
        'settings.heading.router': 'Roteamento Inteligente',
        'settings.heading.reasoning': 'Raciocínio & Silício',
        'settings.heading.sandbox': 'Segurança & Sandbox',
        'settings.heading.obsidian': 'Cofre Obsidian',
        'settings.heading.tools': 'Ferramentas MCP',
        'settings.heading.raw': 'Arquivo Avançado (TOML)',
        'inbox.title': 'Central de Aprovações',
        'inbox.refresh': 'Atualizar Inbox',
        'common.close': 'Fechar',
        'common.cancel': 'Cancelar',
        'common.save': 'Salvar',
        'common.apply': 'Aplicar',
        'studio.title': 'Modo Estúdio',
        'studio.saved': 'Revisão salva! Diga no chat: "Aplica o que deixei no Estúdio"',
        'studio.error': 'Não foi possível salvar a revisão do Estúdio.'
      },
      'en': {
        'nav.group.daily': 'Daily Workspace',
        'nav.group.lab': 'Laboratory',
        'nav.home': 'Home',
        'nav.life': 'My Life',
        'nav.research': 'Research',
        'nav.models': 'My Models',
        'nav.settings': 'Settings',
        'nav.inbox': 'Approvals',
        'nav.voice_vision': 'Voice & Vision',
        'nav.notebooks': 'My Notebooks',
        'nav.lab.refs': 'References',
        'nav.lab.skills': 'Skills & MCP',
        'nav.lab.personas': 'Personas',
        'nav.lab.evolve': 'Self-Learning',
        'nav.lab.subagents': 'Subagents',
        'nav.lab.connections': 'Connections & CLIs',
        'mode.simple': 'Essential',
        'mode.advanced': 'Advanced',
        'topbar.search': 'Search...',
        'topbar.open_external': 'Open external',
        'topbar.sidebar_toggle': 'Collapse or expand sidebar',
        'pc.health.title': 'PC Health & Local Engine',
        'pc.state.quiet': 'PC idle',
        'pc.state.active': 'In use',
        'pc.state.heavy_load': 'PC busy',
        'pc.state.unknown': 'Checking PC',
        'pc.deferred.none': 'No tasks queued',
        'pc.deferred.one': '1 task waiting for the PC to free up',
        'pc.deferred.many': '{count} tasks waiting for the PC to free up',
        'pc.row.brain': 'Active brain',
        'pc.row.profile': 'Active profile',
        'pc.row.gpu': 'GPU',
        'pc.row.vram': 'Video memory',
        'pc.row.uptime': 'Uptime',
        'home.greeting.morning': 'Good morning',
        'home.greeting.afternoon': 'Good afternoon',
        'home.greeting.evening': 'Good evening',
        'home.deck.mode.note': 'Note',
        'home.deck.mode.research': 'Research',
        'home.deck.mode.cmd': 'Commands',
        'home.deck.save': 'Save note',
        'home.deck.research': 'Start research',
        'home.deck.run': 'Run',
        'home.day.title': 'Your Day',
        'home.day.open_life': 'Open My Life',
        'home.day.agenda': 'Calendar',
        'home.day.today': 'Today',
        'home.day.priorities': 'Priorities',
        'home.day.recent_research': 'Recent research',
        'home.assistant.title': 'Default Assistant',
        'home.assistant.connected': 'Connected',
        'home.assistant.change': 'Change default model',
        'home.assistant.continuity': 'Applies to new sessions. Open chats keep their original model to preserve continuity.',
        'home.assistant.deals_chip': 'Active deals',
        'home.assistant.free_chip': 'Free ($0)',
        'home.pulse.economy': 'Real Savings',
        'home.pulse.memory': 'Memory & Graph',
        'home.pulse.gpu': 'Engine Health',
        'picker.title': 'Choose Default Assistant',
        'picker.subtitle': 'Applies to new sessions without interrupting open chats.',
        'picker.tab.all': 'All',
        'picker.tab.deals': 'Deals',
        'picker.tab.free': 'Free',
        'picker.tab.favorites': 'Favorites',
        'picker.tab.cloud': 'Cloud',
        'picker.tab.local': 'My PC ($0)',
        'picker.search_placeholder': 'Search any model by name or lab (e.g., hy4, claude, qwen)...',
        'picker.recents': 'Recently used',
        'picker.empty.favorites': 'No favorite models yet — click the star ★ next to any model.',
        'picker.empty.deals': 'No promotional deals detected on the last sync.',
        'picker.empty.free': 'No free ($0) models found in the current catalog.',
        'picker.empty.default': 'No models match this filter.',
        'cloud.title': 'Cloud Arena — Top Cloud AI Models',
        'cloud.subtitle': 'Daily intelligence, pricing ($/1M) and speed tracking across frontier models.',
        'cloud.sync_btn': 'Sync Cloud Pricing',
        'cloud.filter.nous': 'Nous Portal',
        'cloud.filter.deals': 'Deals',
        'cloud.filter.free': 'Free ($0)',
        'cloud.filter.ready': 'Ready',
        'cloud.filter.favorites': 'Favorites',
        'cloud.filter.openrouter': 'OpenRouter',
        'cloud.filter.all': 'All (Market)',
        'cloud.spotlight.new': 'New Releases',
        'cloud.spotlight.free': 'Free Models ($0)',
        'cloud.spotlight.promos': 'Active Promos',
        'cloud.sort.usage': 'Most Used (Usage + Featured)',
        'cloud.sort.newest': 'Newest Releases',
        'picker.free.include_unauthed': 'Also show free models on unconfigured gateways',
        'cloud.policy.label': 'Policies:',
        'cloud.policy.zdr': 'Zero Retention (ZDR)',
        'cloud.policy.open_weight': 'Open Weights',
        'cloud.policy.unmoderated': 'Unmoderated',
        'cloud.xray.title': 'Score X-Ray',
        'cloud.xray.subtitle': 'Score breakdown, real pricing and privacy policy',
        'cloud.xray.apply': 'Use this model',
        'cloud.xray.not_published': 'Not published',
        'cloud.xray.bench.general': 'General Intelligence (ELO)',
        'cloud.xray.bench.coding': 'Coding & Software (ELO)',
        'cloud.xray.bench.bfcl': 'Tool Calling (BFCL)',
        'cloud.xray.bench.ifeval': 'Instruction Following (IFEval)',
        'cloud.xray.bench.gpqa': 'Reasoning & Science (GPQA)',
        'cloud.xray.bench.hard': 'Hard Prompts (ELO)',
        'cloud.xray.bench.vision': 'Multimodal Vision (VQA)',
        'cloud.xray.policy.zdr': 'Zero Data Retention',
        'cloud.xray.policy.weights': 'Model Weights',
        'cloud.xray.policy.moderation': 'API Moderation',
        'cloud.xray.policy.gateways': 'Available Gateways',
        'settings.heading.brain': 'Brain & Identity',
        'settings.heading.finops': 'Budget & Savings',
        'settings.heading.memory': 'Memory & Privacy',
        'settings.heading.router': 'Smart Routing',
        'settings.heading.reasoning': 'Reasoning & Silicon',
        'settings.heading.sandbox': 'Security & Sandbox',
        'settings.heading.obsidian': 'Obsidian Vault',
        'settings.heading.tools': 'MCP Tools',
        'settings.heading.raw': 'Advanced Config (TOML)',
        'inbox.title': 'Approvals Center',
        'inbox.refresh': 'Refresh Inbox',
        'common.close': 'Close',
        'common.cancel': 'Cancel',
        'common.save': 'Save',
        'common.apply': 'Apply',
        'studio.title': 'Studio Mode',
        'studio.saved': 'Review saved! Tell the agent: "Apply what I left in Studio"',
        'studio.error': 'Could not save the Studio review.'
      }
    };

    function getSoulsLocale() {
      try {
        const stored = localStorage.getItem('souls.locale');
        if (stored && window.SOULS_I18N[stored]) return stored;
      } catch (_) {}
      return 'pt-BR';
    }

    function applySoulsI18n(root = document) {
      if (!root || typeof root.querySelectorAll !== 'function') return;
      root.querySelectorAll('[data-i18n]').forEach((el) => {
        const key = el.getAttribute('data-i18n');
        if (key) el.textContent = t(key);
      });
      root.querySelectorAll('[data-i18n-placeholder]').forEach((el) => {
        const key = el.getAttribute('data-i18n-placeholder');
        if (key) el.setAttribute('placeholder', t(key));
      });
      root.querySelectorAll('[data-i18n-title]').forEach((el) => {
        const key = el.getAttribute('data-i18n-title');
        if (key) el.setAttribute('title', t(key));
      });
    }

    function setSoulsLocale(locale) {
      const resolved = window.SOULS_I18N[locale] ? locale : 'pt-BR';
      try {
        localStorage.setItem('souls.locale', resolved);
      } catch (_) {}
      document.documentElement.setAttribute('lang', resolved);
      applySoulsI18n(document);
      return resolved;
    }

    function t(key, params) {
      const locale = getSoulsLocale();
      const dict = window.SOULS_I18N[locale] || window.SOULS_I18N['pt-BR'] || {};
      const fallback = window.SOULS_I18N['pt-BR'] || {};
      let text = dict[key] !== undefined ? dict[key] : (fallback[key] !== undefined ? fallback[key] : key);
      if (params && typeof params === 'object') {
        Object.keys(params).forEach((k) => {
          text = String(text).replace(new RegExp('\\{' + k + '\\}', 'g'), String(params[k]));
        });
      }
      return text;
    }

    window.getSoulsLocale = getSoulsLocale;
    window.setSoulsLocale = setSoulsLocale;
    window.applySoulsI18n = applySoulsI18n;
    window.t = t;
