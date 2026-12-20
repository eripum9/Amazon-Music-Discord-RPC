// MIT License - Copyright (c) 2026 eripum9
return (() => {
  const pluginId = "amazon-music-rpc.bridge";
  const panelId = "amrpc-amazify-panel";
  const iconUrl = source && typeof source.assetUrl === "function"
    ? source.assetUrl("icon")
    : "";
  let latestState = null;
  let panel = null;
  let disposed = false;

  const button = Amazify.ui.addHeaderAction(manifest.id, "RPC", togglePanel);
  button.classList.add("amrpc-amazify-button");
  button.title = "Amazon Music RPC";
  button.setAttribute("aria-label", "Amazon Music RPC");
  button.replaceChildren();
  if (iconUrl) {
    const icon = document.createElement("img");
    icon.src = iconUrl;
    icon.alt = "";
    button.append(icon);
  }
  const buttonLabel = document.createElement("span");
  buttonLabel.className = "amrpc-status-label";
  button.append(buttonLabel);

  function snapshot() {
    return latestState && latestState.snapshot && typeof latestState.snapshot === "object"
      ? latestState.snapshot
      : {};
  }

  function statusText() {
    if (!latestState) return "Waiting";
    if (latestState.ok !== true) return "Disconnected";
    const data = snapshot();
    if (data.presence === "Private") return "Private";
    if (data.source === "Paused") return "Paused";
    if (data.rpc === "Off") return "Stopped";
    if (data.discord !== "Connected") return "Disconnected";
    if (data.rpc === "On") return "ON";
    return "Waiting";
  }

  function tone() {
    const text = statusText();
    if (text === "Private") return "private";
    if (text === "Paused") return "paused";
    if (text === "Waiting") return "waiting";
    if (text === "ON") return "ok";
    return "offline";
  }

  function makeRow(label, value, state) {
    const row = document.createElement("div");
    row.className = "amrpc-diag-row";
    row.dataset.state = state;
    const name = document.createElement("span");
    const dot = document.createElement("i");
    dot.className = "amrpc-dot";
    dot.setAttribute("aria-hidden", "true");
    name.append(dot, document.createTextNode(label));
    const detail = document.createElement("strong");
    detail.textContent = value;
    row.append(name, detail);
    return row;
  }

  function render() {
    if (disposed) return;
    const status = statusText();
    buttonLabel.textContent = status;
    button.dataset.tone = tone();
    if (!panel || panel.hidden) return;

    const data = snapshot();
    const rows = [
      ["RPC", data.rpc || "Waiting", data.rpc === "On" ? "ok" : data.rpc === "Off" ? "bad" : "warn"],
      ["Discord", data.discord || "Waiting", data.discord === "Connected" ? "ok" : "warn"],
      ["DevTools", data.devtools_status || "Waiting", data.devtools_status === "Found" ? "ok" : "muted"],
      ["Source", data.source || "Waiting", data.source === "Playing" ? "ok" : "warn"],
      ["Privacy", data.presence || "Hidden", data.presence === "Private" ? "warn" : "muted"]
    ];
    panel.replaceChildren();
    const head = document.createElement("div");
    head.className = "amrpc-menu-head";
    const heading = document.createElement("div");
    const title = document.createElement("div");
    title.className = "amrpc-menu-title";
    title.textContent = "Amazon Music RPC";
    const origin = document.createElement("div");
    origin.className = "amrpc-menu-origin";
    origin.textContent = "Amazify integration";
    heading.append(title, origin);
    const pill = document.createElement("div");
    pill.className = "amrpc-pill";
    pill.dataset.tone = tone();
    pill.textContent = status;
    head.append(heading, pill);

    const diagnostics = document.createElement("div");
    diagnostics.className = "amrpc-diag";
    const diagnosticsTitle = document.createElement("div");
    diagnosticsTitle.className = "amrpc-diag-title";
    diagnosticsTitle.textContent = "Mini diagnostics";
    diagnostics.append(diagnosticsTitle);
    for (const [label, value, state] of rows) {
      diagnostics.append(makeRow(label, value, state));
    }
    panel.append(head, diagnostics);
  }

  function ensurePanel() {
    if (panel) return;
    panel = document.createElement("div");
    panel.id = panelId;
    panel.dataset.amazifyPluginId = pluginId;
    panel.hidden = true;
    document.body.append(panel);
    render();
  }

  function hidePanel() {
    if (panel) panel.hidden = true;
  }

  function togglePanel() {
    ensurePanel();
    panel.hidden = !panel.hidden;
    if (!panel.hidden) render();
  }

  function handleDocumentClick(event) {
    if (!panel || panel.hidden) return;
    if (!panel.contains(event.target) && !button.contains(event.target)) hidePanel();
  }

  function handleKeydown(event) {
    if (event.key === "Escape") hidePanel();
  }

  const bridge = {
    version: 1,
    receiveState(data) {
      if (disposed) return false;
      latestState = data && typeof data === "object" ? data : { ok: false };
      render();
      return true;
    }
  };
  window.__amrpcAmazifyBridge = bridge;
  document.addEventListener("click", handleDocumentClick, true);
  document.addEventListener("keydown", handleKeydown);
  render();

  return () => {
    if (disposed) return;
    disposed = true;
    document.removeEventListener("click", handleDocumentClick, true);
    document.removeEventListener("keydown", handleKeydown);
    if (panel) panel.remove();
    if (window.__amrpcAmazifyBridge === bridge) delete window.__amrpcAmazifyBridge;
  };
})()
