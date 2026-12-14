/**
 * Souls Engine — Official Hermes Desktop Integration Plugin
 * Integrates the bare-metal Souls Engine dashboard natively into Hermes Desktop:
 * 1. Left Sidebar Navigation button/tab ('sidebar.nav')
 * 2. Dedicated Workspace Page ('routes' at /souls)
 * 3. Status Bar pill ('statusBar.right')
 * 4. Command Palette action (Ctrl+K -> 'Souls Engine')
 * 5. Keyboard shortcut (Ctrl+Alt+S / Cmd+Alt+S)
 * 6. Settings Page in Settings ▸ Plugins ▸ Souls Engine
 */

import {
  host,
  ROUTES_AREA,
  SIDEBAR_NAV_AREA,
  STATUSBAR_AREAS,
  PALETTE_AREA,
  KEYBINDS_AREA,
} from '@hermes/plugin-sdk';
import { jsx, jsxs } from 'react/jsx-runtime';
import * as React from 'react';

const DASHBOARD_ORIGIN = 'http://127.0.0.1:9123';
const DASHBOARD_URL = `${DASHBOARD_ORIGIN}/`;
const SOULS_ROUTE = '/souls';

// Robust fallbacks for area IDs across different Hermes Desktop releases
const AREA_ROUTES = ROUTES_AREA || 'routes';
const AREA_SIDEBAR_NAV = SIDEBAR_NAV_AREA || 'sidebar.nav';
const AREA_STATUSBAR_RIGHT = STATUSBAR_AREAS?.right || 'statusBar.right';
const AREA_PALETTE = PALETTE_AREA || 'palette';
const AREA_KEYBINDS = KEYBINDS_AREA || 'keybinds';

function resolveWindowControlsRightPx() {
  if (typeof window === 'undefined' || typeof document === 'undefined') return 152;
  try {
    const rootStyle = getComputedStyle(document.documentElement);
    const raw = rootStyle.getPropertyValue('--window-controls-right').trim();
    if (!raw) return 152;
    const parsed = Number.parseFloat(raw);
    if (!Number.isFinite(parsed) || parsed <= 0) return 152;
    let px = parsed;
    if (raw.endsWith('rem')) {
      const rootFontPx = Number.parseFloat(rootStyle.fontSize) || 16;
      px = parsed * rootFontPx;
    } else if (raw.endsWith('em')) {
      px = parsed * 16;
    }
    if (Number.isFinite(px) && px >= 48 && px <= 320) {
      return Math.round(px);
    }
  } catch (_) {}
  return 152;
}

const SOULS_HOST_STYLE_ID = 'souls-desktop-plugin-host-fix';

function installHostStyles() {
  if (typeof document === 'undefined') return () => {};

  // 1. Reduce the invisible 48px ::before drag strip to a safe 6px top edge
  //    so iframe header buttons (Buscar, Essencial, Abrir fora) stay 100% clickable,
  //    while respecting native window controls on the top right.
  // 2. Render the Soul Ghost icon via pure CSS (::before + mask-image) without
  //    mutating React-owned DOM nodes, preventing React removeChild crashes.
  let styleEl = document.getElementById(SOULS_HOST_STYLE_ID);
  if (!styleEl) {
    styleEl = document.createElement('style');
    styleEl.id = SOULS_HOST_STYLE_ID;
    styleEl.textContent = `
      :root[data-shell='portal'] [data-tree-group][data-zone-page][data-window-top]:has(iframe[data-souls-frame="1"])::before,
      :root[data-shell='portal'] [data-page-surface]:has(iframe[data-souls-frame="1"])::before {
        block-size: 6px !important;
        right: max(120px, var(--window-controls-right, 152px)) !important;
      }
      iframe[data-souls-frame="1"] {
        -webkit-app-region: no-drag;
      }
      .codicon-souls-ghost {
        display: inline-flex !important;
        align-items: center;
        justify-content: center;
        width: 1em;
        height: 1em;
      }
      .codicon-souls-ghost::before {
        content: '' !important;
        display: inline-block;
        width: 1em;
        height: 1em;
        background-color: currentColor;
        -webkit-mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='black' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M12 3a7 7 0 0 0-7 7v9.15a.85.85 0 0 0 1.38.66L8.75 18l2.15 1.72a1.75 1.75 0 0 0 2.2 0L15.25 18l2.37 1.81A.85.85 0 0 0 19 19.15V10a7 7 0 0 0-7-7Z'/%3E%3Ccircle cx='9.75' cy='10.6' r='1.15' fill='black' stroke='none'/%3E%3Ccircle cx='14.25' cy='10.6' r='1.15' fill='black' stroke='none'/%3E%3C/svg%3E") center / contain no-repeat;
        mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='black' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='M12 3a7 7 0 0 0-7 7v9.15a.85.85 0 0 0 1.38.66L8.75 18l2.15 1.72a1.75 1.75 0 0 0 2.2 0L15.25 18l2.37 1.81A.85.85 0 0 0 19 19.15V10a7 7 0 0 0-7-7Z'/%3E%3Ccircle cx='9.75' cy='10.6' r='1.15' fill='black' stroke='none'/%3E%3Ccircle cx='14.25' cy='10.6' r='1.15' fill='black' stroke='none'/%3E%3C/svg%3E") center / contain no-repeat;
      }
    `;
    document.head?.appendChild(styleEl);
  }

  return () => {
    try {
      document.getElementById(SOULS_HOST_STYLE_ID)?.remove();
    } catch (_) {}
  };
}

/**
 * Full page view rendered inside Hermes Desktop at route `/souls`.
 * Uses full-bleed frameless iframe without redundant top bar; the dashboard reserves
 * `wcoRight` pixels on the top-right for Hermes Desktop window controls.
 */
function SoulsDashboardPageView({ ctx }) {
  const [iframeKey, setIframeKey] = React.useState(0);
  const [wcoRight, setWcoRight] = React.useState(() => resolveWindowControlsRightPx());

  const handleRefresh = React.useCallback(() => {
    setIframeKey((prev) => prev + 1);
  }, []);

  const handleOpenExternal = React.useCallback(
    (targetUrl) => {
      const safeUrl =
        typeof targetUrl === 'string' && targetUrl.startsWith(DASHBOARD_ORIGIN)
          ? targetUrl
          : DASHBOARD_URL;
      if (ctx?.os?.openExternal) {
        ctx.os.openExternal(safeUrl);
      } else if (typeof window !== 'undefined') {
        window.open(safeUrl, '_blank', 'noopener,noreferrer');
      }
    },
    [ctx]
  );

  React.useEffect(() => {
    setWcoRight(resolveWindowControlsRightPx());
    const onResize = () => setWcoRight(resolveWindowControlsRightPx());
    const onMessage = (event) => {
      if (event.origin !== DASHBOARD_ORIGIN) return;
      const payload = event.data;
      if (!payload || typeof payload !== 'object') return;
      if (payload.type === 'souls:openExternal') {
        handleOpenExternal(payload.url);
      } else if (payload.type === 'souls:reload') {
        handleRefresh();
      }
    };
    window.addEventListener('resize', onResize);
    window.addEventListener('message', onMessage);
    return () => {
      window.removeEventListener('resize', onResize);
      window.removeEventListener('message', onMessage);
    };
  }, [handleOpenExternal, handleRefresh]);

  const iframeSrc = `${DASHBOARD_URL}?embed=hermes&wcoRight=${wcoRight}`;

  return jsx('div', {
    style: {
      width: '100%',
      height: '100%',
      minHeight: '100%',
      display: 'flex',
      flexDirection: 'column',
      background: '#070709',
      position: 'relative',
      overflow: 'hidden',
      WebkitAppRegion: 'no-drag',
    },
    children: jsx('iframe', {
      key: iframeKey,
      src: iframeSrc,
      'data-souls-frame': '1',
      style: {
        width: '100%',
        height: '100%',
        flex: 1,
        border: 'none',
        background: '#070709',
        position: 'relative',
        zIndex: 2,
        WebkitAppRegion: 'no-drag',
      },
      title: 'Souls Engine',
    }),
  });
}

/**
 * Status bar pill rendered in `statusBar.right`.
 */
function SoulsStatusBarPill() {
  const handleClick = () => {
    if (typeof host?.navigate === 'function') {
      host.navigate(SOULS_ROUTE);
    } else if (typeof window !== 'undefined') {
      window.open(DASHBOARD_URL, '_blank', 'noopener,noreferrer');
    }
  };

  return jsxs('button', {
    onClick: handleClick,
    style: {
      display: 'inline-flex',
      alignItems: 'center',
      gap: '6px',
      height: '100%',
      padding: '0 8px',
      background: 'rgba(34, 211, 238, 0.1)',
      border: 'none',
      borderLeft: '1px solid rgba(255, 255, 255, 0.09)',
      borderRight: '1px solid rgba(255, 255, 255, 0.09)',
      color: '#22D3EE',
      fontSize: '0.6875rem',
      fontFamily: "'Plus Jakarta Sans', 'Segoe UI Variable', system-ui, sans-serif",
      fontWeight: 600,
      cursor: 'pointer',
      transition: 'background 0.15s, color 0.15s',
    },
    title: 'Souls Engine: Clique para abrir o painel local (Ctrl+Alt+S)',
    children: [
      jsx('img', {
        src: `${DASHBOARD_ORIGIN}/dashboard/icon/cyan`,
        alt: 'Souls Engine',
        width: 14,
        height: 14,
        style: {
          borderRadius: '3px',
          flexShrink: 0,
          display: 'inline-block',
        },
      }),
      jsx('span', {
        style: {
          display: 'inline-block',
          width: '6px',
          height: '6px',
          borderRadius: '50%',
          background: '#34D399',
        },
      }),
      jsx('span', { children: 'Souls Engine' }),
    ],
  });
}

export default {
  id: 'hermes_dashboard_souls',
  name: 'Souls Engine',
  description: 'Painel local, agenda/Google Hub, pesquisa e gestão inteligente de modelos',
  defaultEnabled: true,

  register(ctx) {
    const cleanupHostFixes = installHostStyles();
    if (typeof ctx.onDispose === 'function') {
      ctx.onDispose(cleanupHostFixes);
    }

    const navigateToSouls = () => {
      if (typeof host?.navigate === 'function') {
        host.navigate(SOULS_ROUTE);
      } else if (typeof window !== 'undefined') {
        window.open(DASHBOARD_URL, '_blank', 'noopener,noreferrer');
      }
    };

    // 1. ABA / BOTÃO NA BARRA LATERAL (SIDEBAR_NAV_AREA: 'sidebar.nav')
    ctx.register({
      id: 'nav',
      area: AREA_SIDEBAR_NAV,
      order: 55,
      data: {
        codicon: 'souls-ghost',
        label: 'Souls Engine',
        path: SOULS_ROUTE,
      },
    });

    // 2. PÁGINA COMPLETA INTEGRADA NO HERMES DESKTOP (ROUTES_AREA: 'routes')
    ctx.register({
      id: 'page',
      area: AREA_ROUTES,
      title: 'Souls Engine',
      data: {
        path: SOULS_ROUTE,
      },
      render: () => jsx(SoulsDashboardPageView, { ctx }),
    });

    // 3. PILL / CHIP NA BARRA DE STATUS (STATUSBAR_AREAS.right: 'statusBar.right')
    ctx.register({
      id: 'status-pill',
      area: AREA_STATUSBAR_RIGHT,
      order: 75,
      render: () => jsx(SoulsStatusBarPill, {}),
    });

    // 4. COMANDO NA PALETA (Ctrl+K / ⌘K -> 'Souls Engine')
    ctx.register({
      id: 'palette-open',
      area: AREA_PALETTE,
      data: {
        id: 'souls.open',
        label: 'Souls Engine: Abrir Painel Principal',
        keywords: ['souls', 'gpu', 'telemetry', 'dashboard', 'silicon', 'arena', 'vram', 'pareto'],
        run: navigateToSouls,
      },
    });

    // 5. ATALHO DE TECLADO (Ctrl+Alt+S / Cmd+Alt+S)
    ctx.register({
      id: 'keybind-open',
      area: AREA_KEYBINDS,
      data: {
        id: 'souls.open',
        category: 'view',
        defaults: ['mod+alt+s'],
        label: 'Souls Engine: Abrir Painel',
        run: navigateToSouls,
      },
    });

    // 6. PÁGINA DEDICADA EM CONFIGURAÇÕES ▸ PLUGINS ▸ SOULS ENGINE
    ctx.registerSettingsPage?.({
      id: 'souls-engine-settings',
      title: 'Souls Engine',
      icon: 'souls-ghost',
      render: function SoulsSettingsPane() {
        return jsxs('div', {
          style: {
            padding: '24px',
            color: '#FAFAFA',
            fontFamily: "'Plus Jakarta Sans', 'Segoe UI Variable', system-ui, sans-serif",
            maxWidth: '640px',
          },
          children: [
            jsx('h3', {
              style: {
                color: '#22D3EE',
                fontSize: '1.25rem',
                marginBottom: '8px',
                fontWeight: 600,
              },
              children: 'Souls Engine — Assistente Local & Governança',
            }),
            jsx('p', {
              style: {
                color: '#A1A1AA',
                fontSize: '0.875rem',
                lineHeight: '1.6',
                marginBottom: '16px',
              },
              children:
                'O serviço local está ativo em 127.0.0.1:9123, integrando sua rotina pessoal, pesquisa profunda, modelos locais com proteção automática de memória e comparador de modelos em nuvem.',
            }),
            jsxs('div', {
              style: {
                display: 'flex',
                gap: '12px',
                marginTop: '20px',
              },
              children: [
                jsx('button', {
                  onClick: navigateToSouls,
                  style: {
                    background: '#FAFAFA',
                    color: '#070709',
                    border: 'none',
                    borderRadius: '6px',
                    padding: '8px 16px',
                    fontWeight: 700,
                    cursor: 'pointer',
                    fontSize: '0.85rem',
                    transition: 'opacity 0.2s',
                  },
                  children: 'Abrir Souls Engine',
                }),
                jsx('button', {
                  onClick: () => {
                    if (ctx?.os?.openExternal) {
                      ctx.os.openExternal(DASHBOARD_URL);
                    } else if (typeof window !== 'undefined') {
                      window.open(DASHBOARD_URL, '_blank', 'noopener,noreferrer');
                    }
                  },
                  style: {
                    background: '#121216',
                    color: '#FAFAFA',
                    border: '1px solid rgba(255, 255, 255, 0.18)',
                    borderRadius: '6px',
                    padding: '8px 16px',
                    fontWeight: 600,
                    cursor: 'pointer',
                    fontSize: '0.85rem',
                  },
                  children: 'Abrir no Navegador Externo ↗',
                }),
              ],
            }),
          ],
        });
      },
    });
  },
};
