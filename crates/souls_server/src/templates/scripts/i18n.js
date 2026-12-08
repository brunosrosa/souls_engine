    // =========================================================================
    // CAMADA BASE I18N (PT-BR -> EN) — MILESTONE v0.9.8 (ETAPA 0)
    // =========================================================================

    window.SOULS_I18N = {
      'pt-BR': {
        'nav.home': 'Início',
        'nav.life': 'Minha Vida',
        'nav.research': 'Pesquisa',
        'nav.models': 'Meus Modelos',
        'nav.settings': 'Configurações',
        'nav.lab.refs': 'Referências',
        'nav.lab.skills': 'Habilidades & MCP',
        'nav.lab.personas': 'Personalidades',
        'nav.lab.evolve': 'Auto-Aprendizado',
        'nav.lab.subagents': 'Subagentes',
        'nav.lab.connections': 'Conexões & CLIs',
        'mode.simple': 'Modo Simples',
        'mode.advanced': 'Modo Avançado',
        'pc.state.quiet': 'PC livre',
        'pc.state.active': 'Em uso',
        'pc.state.heavy_load': 'PC ocupado',
        'pc.state.unknown': 'Verificando PC',
        'pc.deferred.none': 'Nenhuma tarefa em espera',
        'pc.deferred.one': '1 tarefa aguardando o PC esfriar ou liberar',
        'pc.deferred.many': '{count} tarefas aguardando o PC liberar',
        'studio.title': 'Modo Estúdio',
        'studio.saved': 'Revisão salva! Diga no chat: "Aplica o que deixei no Estúdio"',
        'studio.error': 'Não foi possível salvar a revisão do Estúdio.'
      },
      'en': {
        'nav.home': 'Home',
        'nav.life': 'My Life',
        'nav.research': 'Research',
        'nav.models': 'My Models',
        'nav.settings': 'Settings',
        'nav.lab.refs': 'References',
        'nav.lab.skills': 'Skills & MCP',
        'nav.lab.personas': 'Personas',
        'nav.lab.evolve': 'Self-Learning',
        'nav.lab.subagents': 'Subagents',
        'nav.lab.connections': 'Connections & CLIs',
        'mode.simple': 'Simple Mode',
        'mode.advanced': 'Advanced Mode',
        'pc.state.quiet': 'PC idle',
        'pc.state.active': 'In use',
        'pc.state.heavy_load': 'PC busy',
        'pc.state.unknown': 'Checking PC',
        'pc.deferred.none': 'No tasks queued',
        'pc.deferred.one': '1 task waiting for the PC to free up',
        'pc.deferred.many': '{count} tasks waiting for the PC to free up',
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

    function setSoulsLocale(locale) {
      const resolved = window.SOULS_I18N[locale] ? locale : 'pt-BR';
      try {
        localStorage.setItem('souls.locale', resolved);
      } catch (_) {}
      document.documentElement.setAttribute('lang', resolved);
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
    window.t = t;
