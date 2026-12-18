// MIT License - Copyright (c) 2026 eripum9
function (data, echo) {
  'use strict';
  const id = 'amrpc-v6-readonly-status';
  let host = document.getElementById(id);
  // Do not touch nodes belonging to another extension or page.
  if (host && host.dataset.amrpcV6 !== 'readonly-status-1') return false;
  if (data === null) {
    if (host) host.remove();
    return true;
  }
  if (document.querySelector('[data-amazify], #amazify-root, #amazon-music-rpc-status')) {
    if (host) host.remove();
    return false;
  }

  const visible = (node) => {
    if (!node) return false;
    const style = getComputedStyle(node);
    const rect = node.getBoundingClientRect();
    return style.display !== 'none' && style.visibility !== 'hidden' && rect.width > 0 && rect.height > 0;
  };
  const main = document.querySelector('main#main-content');
  const splash = document.querySelector('.splashScreen');
  const splashStyle = splash && getComputedStyle(splash);
  const splashOpacity = splashStyle && Number.parseFloat(splashStyle.opacity || '1');
  const splashVisible = visible(splash) && (!Number.isFinite(splashOpacity) || splashOpacity > 0);
  const input = document.querySelector('input.searchBarInput') || document.querySelector('input[placeholder="Search"]');
  const anchor = input && (input.closest('.searchBarContainer') || input.closest('.searchBar') || input.parentElement);
  const ready = document.readyState === 'complete' && document.body && document.body.children.length > 0 &&
    document.querySelector('#appchrome') && visible(main) && main.children.length > 0 &&
    String(main.innerText || '').replace(/\s+/g, ' ').trim().length > 0 && !splashVisible && visible(anchor);
  if (!ready) {
    if (host) host.remove();
    return false;
  }

  if (!host) {
    host = document.createElement('div');
    host.id = id;
    host.dataset.amrpcV6 = 'readonly-status-1';
    host.dataset.readyPolls = '0';
    host.attachShadow({ mode: 'open' });
    document.body.appendChild(host);
  }
  clearTimeout(host.__amrpcExpiry);
  host.__amrpcExpiry = setTimeout(() => host.remove(), 30000);
  if (host.__amrpcAnchor !== anchor || host.__amrpcMain !== main) {
    host.__amrpcAnchor = anchor;
    host.__amrpcMain = main;
    host.dataset.readyPolls = '0';
    host.shadowRoot.replaceChildren();
  }
  const polls = Math.min(3, Number(host.dataset.readyPolls || 0) + 1);
  host.dataset.readyPolls = String(polls);
  if (polls < 3) return false;

  const root = host.shadowRoot;
  if (!root.querySelector('button')) {
    root.innerHTML = `
      <style>
        :host { all: initial; }
        button { position: fixed; z-index: 1000000; height: 36px; min-width: 98px; padding: 0 12px;
          border: 0; border-radius: 18px; display: inline-flex; align-items: center; gap: 7px;
          background: #1ed760; color: #08120c; font: 800 12px/1 "Segoe UI", sans-serif; cursor: pointer;
          box-shadow: 0 0 0 1px rgba(255,255,255,.16), 0 8px 22px rgba(0,0,0,.28); }
        button[data-tone="private"] { background: #5865f2; color: white; }
        button[data-tone="paused"] { background: #ffd166; color: #17110a; }
        button[data-tone="offline"] { background: #ff4d4d; color: white; }
        section { position: fixed; z-index: 1000000; width: min(292px, calc(100vw - 48px)); box-sizing: border-box;
          padding: 12px; border: 1px solid rgba(255,255,255,.1); border-radius: 8px;
          background: #16181c; color: white; font: 13px/1.35 "Segoe UI", sans-serif;
          box-shadow: 0 18px 48px rgba(0,0,0,.45); }
        section[hidden] { display: none; } h2 { margin: 0 0 10px; font-size: 14px; }
        dl { margin: 0; } .row { display: flex; justify-content: space-between; gap: 12px; padding: 5px 0; }
        dt { color: #b6b9bf; } dd { margin: 0; font-weight: 600; text-align: right; }
      </style>
      <button type="button" title="Amazon Music RPC" aria-expanded="false"><span class="label"></span></button>
      <section hidden aria-label="Amazon Music RPC status"><h2>Amazon Music RPC</h2><dl>
        <div class="row"><dt>RPC</dt><dd data-field="rpc"></dd></div>
        <div class="row"><dt>Discord</dt><dd data-field="discord"></dd></div>
        <div class="row"><dt>DevTools</dt><dd data-field="devtools"></dd></div>
        <div class="row"><dt>Source</dt><dd data-field="source"></dd></div>
        <div class="row"><dt>Privacy</dt><dd data-field="private"></dd></div>
        <div class="row"><dt>Game Mode</dt><dd data-field="game"></dd></div>
      </dl></section>`;
    const button = root.querySelector('button');
    const menu = root.querySelector('section');
    button.addEventListener('click', () => {
      menu.hidden = !menu.hidden;
      button.setAttribute('aria-expanded', String(!menu.hidden));
    });
    root.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') { menu.hidden = true; button.setAttribute('aria-expanded', 'false'); button.focus(); }
    });
  }
  const button = root.querySelector('button');
  const menu = root.querySelector('section');
  const rect = main.getBoundingClientRect();
  // Keep the widget below the header and within the viewport, without modifying Amazon styles.
  const right = Math.max(8, Math.round(window.innerWidth - Math.min(window.innerWidth, rect.right) + 8));
  const top = Math.max(8, Math.round(rect.top + 8));
  button.style.right = right + 'px';
  button.style.top = top + 'px';
  menu.style.right = right + 'px';
  menu.style.top = (top + 44) + 'px';
  const paused = !data.rpc || (data.track && data.track.status === 'paused');
  const tone = data.private ? 'private' : paused ? 'paused' : !data.discord ? 'offline' : 'on';
  const label = {private: 'Private', paused: 'Paused', offline: 'Offline', on: 'ON'}[tone];
  button.dataset.tone = tone;
  button.querySelector('.label').textContent = label;
  echo(button);
  const fields = {
    rpc: data.rpc ? 'Running' : 'Stopped', discord: data.discord ? 'Connected' : 'Offline',
    devtools: data.devtools ? data.devtools[0].toUpperCase() + data.devtools.slice(1) : 'Waiting',
    source: data.devtools === 'found' ? 'DevTools DOM' : ['waiting', 'unavailable', 'launching', 'restarting', 'error'].includes(data.devtools) ? 'Fallback' : 'SMTC',
    private: data.private ? 'Private' : 'Standard', game: data.game ? 'On' : 'Off'
  };
  for (const [field, value] of Object.entries(fields)) root.querySelector('[data-field="' + field + '"]').textContent = value;
  return true;
}
