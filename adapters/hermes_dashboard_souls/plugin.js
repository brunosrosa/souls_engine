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

function installHostDragAndIconFixes() {
  if (typeof document === 'undefined') return () => {};

  // 1. Reduce the invisible 48px ::before drag strip to a safe 6px top edge
  //    so iframe header buttons (Buscar, Essencial, Abrir fora) stay 100% clickable,
  //    while respecting native window controls on the top right.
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
    `;
    document.head?.appendChild(styleEl);
  }

  // 2. Replace the generic Codicon in the Hermes sidebar plugin rail with the Soul Ghost icon.
  const applySoulGhostIcon = () => {
    try {
      const containers = document.querySelectorAll(
        '[data-slot="rail-plugins"], [data-slot="global-nav"], nav'
      );
      containers.forEach((nav) => {
        const btns = nav.querySelectorAll('button, a');
        btns.forEach((btn) => {
          const text = (btn.textContent || '').trim();
          const aria = (btn.getAttribute('aria-label') || '').trim();
          const title = (btn.getAttribute('title') || '').trim();
          const isSoulsItem =
            text === 'Souls Engine' ||
            aria.startsWith('Souls Engine') ||
            title.startsWith('Souls Engine') ||
            btn.getAttribute('href') === SOULS_ROUTE;
          if (!isSoulsItem || btn.getAttribute('data-souls-ghost-done') === '1') return;

          const existingIcon = btn.querySelector('svg, .codicon, [class*="codicon"]');
          if (!existingIcon || existingIcon.closest('[data-souls-ghost-svg]')) return;

          const svgNS = 'http://www.w3.org/2000/svg';
          const ghost = document.createElementNS(svgNS, 'svg');
          ghost.setAttribute('viewBox', '0 0 24 24');
          ghost.setAttribute('width', '16');
          ghost.setAttribute('height', '16');
          ghost.setAttribute('fill', 'none');
          ghost.setAttribute('stroke', 'currentColor');
          ghost.setAttribute('stroke-width', '1.85');
          ghost.setAttribute('stroke-linecap', 'round');
          ghost.setAttribute('stroke-linejoin', 'round');
          ghost.setAttribute('aria-hidden', 'true');
          ghost.setAttribute('data-souls-ghost-svg', '1');
          const baseClass = existingIcon.getAttribute('class');
          if (baseClass) {
            ghost.setAttribute('class', baseClass);
          }

          const bodyPath = document.createElementNS(svgNS, 'path');
          bodyPath.setAttribute(
            'd',
            'M12 3a7 7 0 0 0-7 7v9.15a.85.85 0 0 0 1.38.66L8.75 18l2.15 1.72a1.75 1.75 0 0 0 2.2 0L15.25 18l2.37 1.81A.85.85 0 0 0 19 19.15V10a7 7 0 0 0-7-7Z'
          );
          const eyeLeft = document.createElementNS(svgNS, 'circle');
          eyeLeft.setAttribute('cx', '9.75');
          eyeLeft.setAttribute('cy', '10.6');
          eyeLeft.setAttribute('r', '1.05');
          eyeLeft.setAttribute('fill', 'currentColor');
          eyeLeft.setAttribute('stroke', 'none');
          const eyeRight = document.createElementNS(svgNS, 'circle');
          eyeRight.setAttribute('cx', '14.25');
          eyeRight.setAttribute('cy', '10.6');
          eyeRight.setAttribute('r', '1.05');
          eyeRight.setAttribute('fill', 'currentColor');
          eyeRight.setAttribute('stroke', 'none');

          ghost.appendChild(bodyPath);
          ghost.appendChild(eyeLeft);
          ghost.appendChild(eyeRight);

          existingIcon.replaceWith(ghost);
          btn.setAttribute('data-souls-ghost-done', '1');
        });
      });
    } catch (_) {}
  };

  applySoulGhostIcon();
  let observer = null;
  if (typeof MutationObserver !== 'undefined' && document.body) {
    let rafPending = false;
    observer = new MutationObserver(() => {
      if (rafPending) return;
      rafPending = true;
      requestAnimationFrame(() => {
        rafPending = false;
        applySoulGhostIcon();
      });
    });
    observer.observe(document.body, { childList: true, subtree: true });
  }

  return () => {
    try {
      observer?.disconnect();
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
    const cleanupHostFixes = installHostDragAndIconFixes();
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
        codicon: 'sparkle',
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
      icon: 'cpu',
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
