// The client of `rt dev` in the browser: it shows the errors of a build over the page, and changes or reloads the
// page after one that succeeds.
"use strict";
(() => {
  const own = document.currentScript?.src ?? location.href;
  const page = Number(new URL(own).searchParams.get("build"));
  const address = new URL("/_rt/dev/ws", own);
  address.protocol = address.protocol === "https:" ? "wss:" : "ws:";
  const SHORTEST_WAIT = 50;
  const LONGEST_WAIT = 1000;
  const STYLE = `
    :host { all: initial; }
    .cover { position: fixed; inset: 0; z-index: 2147483647; overflow: auto; padding: 24px;
      background: rgb(0 0 0 / 0.6); font: 14px/1.5 system-ui, sans-serif; color-scheme: light dark; }
    .sheet { box-sizing: border-box; max-width: 960px; margin: 24px auto; padding: 24px; border-radius: 8px;
      background: Canvas; color: CanvasText; }
    header { display: flex; justify-content: space-between; align-items: center; gap: 16px; }
    h1 { margin: 0; font-size: 20px; letter-spacing: -0.02em; }
    button { font: inherit; padding: 4px 12px; border: 1px solid; border-radius: 6px; background: none; color: inherit;
      cursor: pointer; }
    section { border-top: 1px solid color-mix(in srgb, CanvasText 20%, Canvas); margin-top: 16px; padding-top: 16px; }
    pre { margin: 0; overflow-x: auto; font: 13px/1.6 ui-monospace, monospace; }
    .building { position: fixed; right: 16px; bottom: 16px; z-index: 2147483647; padding: 6px 12px; border-radius: 6px;
      border: 1px solid; background: Canvas; color: CanvasText; font: 13px/1.5 system-ui, sans-serif;
      color-scheme: light dark; }`;

  let host = null;
  let wait = SHORTEST_WAIT;

  function element(name, properties, ...children) {
    const made = Object.assign(document.createElement(name), properties);
    made.append(...children);
    return made;
  }

  /** Shows `content` over the page, or nothing. */
  function show(content) {
    host?.remove();
    host = null;
    if (content === null) return;
    host = document.createElement("rt-dev-overlay");
    const root = host.attachShadow({ mode: "open" });
    // The policy of a page may forbid the styles of its text, and not those that a script builds.
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(STYLE);
    root.adoptedStyleSheets = [sheet];
    root.append(content);
    document.documentElement.append(host);
  }

  function showErrors(diagnostics) {
    const close = element("button", { type: "button", textContent: "Close" });
    close.addEventListener("click", () => show(null));
    const title = diagnostics.length === 1 ? "The build has an error" : `The build has ${diagnostics.length} errors`;
    const sections = diagnostics.map(({ code, message, frame }) =>
      element("section", {}, element("pre", { textContent: frame ?? (code ? `${code}: ${message}` : message) })),
    );
    const head = element("header", {}, element("h1", { textContent: title }), close);
    const sheet = element("div", { className: "sheet", role: "alertdialog", ariaLabel: title }, head, ...sections);
    show(element("div", { className: "cover" }, sheet));
    close.focus();
  }

  addEventListener("keydown", (event) => {
    if (event.key === "Escape" && host !== null) show(null);
  });

  /** The style sheet that is loading in the place of each one. */
  const loading = new WeakMap();

  /** Puts the style sheet at `url` in the place of those of the page that are at one of `before`, once it is there. */
  function changeStyle(url, before) {
    const next = new URL(url, location.href);
    const paths = before.map((old) => new URL(old, location.href).pathname);
    for (const link of document.querySelectorAll("link[rel~=stylesheet]")) {
      // One that was loading may have gone with this change.
      if (!link.isConnected || !paths.includes(new URL(link.href).pathname)) continue;
      loading.get(link)?.remove();
      const fresh = link.cloneNode();
      loading.set(link, fresh);
      fresh.href = next.href;
      fresh.addEventListener("load", () => link.remove(), { once: true });
      fresh.addEventListener("error", () => fresh.remove(), { once: true });
      link.after(fresh);
    }
  }

  /** Whether the page has an island whose code was at one of `before`. */
  function hasIsland({ before }) {
    const all = [...document.querySelectorAll("rt-island")];
    return all.some((island) => before.includes(island.getAttribute("data-i")));
  }

  /** The islands of the page change on their own when they know how; if not, the page reloads. */
  function changeIslands(islands) {
    const change = new CustomEvent("rt:hmr", { detail: islands, cancelable: true });
    if (document.dispatchEvent(change) && islands.some(hasIsland)) location.reload();
  }

  function take(message) {
    switch (message.type) {
      case "ready":
        // Without a number the page stays as it is.
        if (message.build !== null && message.build !== page) location.reload();
        else show(null);
        break;
      case "building":
        if (host === null) show(element("div", { className: "building", role: "status", textContent: "Building…" }));
        break;
      case "error":
        showErrors(message.diagnostics);
        break;
      case "reload":
        location.reload();
        break;
      case "hmr":
        show(null);
        changeIslands(message.islands);
        break;
      case "css":
        show(null);
        changeStyle(message.url, message.before);
        break;
    }
  }

  function connect() {
    const socket = new WebSocket(address);
    socket.addEventListener("open", () => {
      wait = SHORTEST_WAIT;
    });
    socket.addEventListener("message", ({ data }) => take(JSON.parse(data)));
    socket.addEventListener("close", () => {
      setTimeout(connect, wait);
      wait = Math.min(wait * 2, LONGEST_WAIT);
    });
  }
  connect();
})();
