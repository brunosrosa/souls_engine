/**
 * Souls Engine Dashboard — Hermes Agent Web Plugin Component
 * Packaged as an IIFE compatible with window.__HERMES_PLUGIN_SDK__ and React container.
 */
(function () {
  const PLUGIN_ID = "souls_dashboard";
  const DASHBOARD_ORIGIN = "http://127.0.0.1:9123";

  function resolveWcoRight() {
    try {
      const raw = getComputedStyle(document.documentElement)
        .getPropertyValue("--window-controls-right")
        .trim();
      const parsed = Number.parseFloat(raw);
      if (Number.isFinite(parsed) && parsed > 0 && parsed <= 320) {
        return Math.round(parsed);
      }
    } catch (_) {}
    return 152;
  }

  function render(container) {
    if (!container) return;
    container.innerHTML = "";

    const wcoRight = resolveWcoRight();
    const targetUrl = `${DASHBOARD_ORIGIN}/?embed=hermes&wcoRight=${wcoRight}`;

    const wrapper = document.createElement("div");
    wrapper.style.width = "100%";
    wrapper.style.height = "100%";
    wrapper.style.minHeight = "calc(100vh - 64px)";
    wrapper.style.display = "flex";
    wrapper.style.flexDirection = "column";
    wrapper.style.background = "#0E0E11";
    wrapper.style.position = "relative";

    const iframe = document.createElement("iframe");
    iframe.src = targetUrl;
    iframe.style.width = "100%";
    iframe.style.height = "100%";
    iframe.style.flex = "1";
    iframe.style.border = "none";
    iframe.style.background = "#0E0E11";
    iframe.title = "Souls Engine";

    iframe.onerror = function () {
      wrapper.innerHTML = `
        <div style="padding:40px;text-align:center;color:#D96B6B;font-family:sans-serif;">
          <h2>Souls Engine Offline</h2>
          <p style="color:#A7A49E;margin-top:8px;">Certifique-se de que o serviço local está ativo em 127.0.0.1:9123.</p>
        </div>
      `;
    };

    wrapper.appendChild(iframe);
    container.appendChild(wrapper);
  }

  if (window.__HERMES_PLUGIN_SDK__ && window.__HERMES_PLUGIN_SDK__.registerPlugin) {
    window.__HERMES_PLUGIN_SDK__.registerPlugin(PLUGIN_ID, {
      name: "Souls Engine",
      render: render,
    });
  } else {
    window.SoulsDashboardPlugin = { render: render };
  }
})();
