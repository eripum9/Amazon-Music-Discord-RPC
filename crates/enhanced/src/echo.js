// MIT License - Copyright (c) 2026 eripum9
function (button, state, svg) {
  if (!button) return;
  let host = button.querySelector(':scope > [data-amrpc-echo]');
  if (!state) {
    if (host && typeof host.__echoRemove === 'function') host.__echoRemove();
    return;
  }
  if (!host) {
    const original = button.querySelector(':scope > img');
    // Amazify may still have the v5 image cached until it reloads the manifest.
    if (original && button.classList.contains('amrpc-amazify-button')) {
      original.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
    }
    host = document.createElement('span');
    host.dataset.amrpcEcho = '1';
    host.setAttribute('aria-hidden', 'true');
    const root = host.attachShadow({mode: 'open'});
    // Only the compiled-in SVG and constant styles enter this shadow tree.
    root.innerHTML = `<style>
      :host {display:inline-block!important; width:18px!important; height:18px!important; flex:0 0 18px!important;}
      svg {display:block;width:100%;height:100%}
      #mark {transition:fill .55s}
      #note,#tilt,#hop,#smile {transform-box:view-box;transform-origin:240px 335px}
      #smile {transform-origin:240px 385px}
      #tilt {transition:transform .28s cubic-bezier(.2,.8,.2,1.4)}
      :host([data-hover]) #tilt {transform:rotate(-9deg) translateY(-7px)}
      :host([data-mode="playing"]) #note {animation:bounce 1.24s ease-in-out infinite}
      :host([data-mode="playing"]) #smile {animation:pulse 1.24s ease-in-out infinite}
      :host([data-mode="disconnected"]) #mark {fill:#89989e}
      #curve {transition:d .45s ease-in-out}
      #tip {transition:transform .45s ease-in-out}
      :host([data-mode="disconnected"]) #curve {d:path("M77 382 C140 382 272 382 386 382 L393 405 C309 405 151 405 77 395 Z")}
      :host([data-mode="disconnected"]) #tip {transform:translateY(46px)}
      #light {display:none}
      :host([data-mode="connecting"]) #light {display:block; animation:light 1.36s ease-in-out infinite}
      :host([data-mode="connecting"]) #curve {opacity:.55}
      @keyframes bounce {0%,52%,100%{transform:none}20%{transform:translateY(-15px) rotate(1.7deg)}33%{transform:scale(1.015,.973)}40%{transform:translateY(-3px)}}
      @keyframes pulse {0%,57%,100%{transform:none}32%{transform:scale(1.045,1.07) translateY(3px);fill:#6ffaff}}
      @keyframes light {0%{stroke-dashoffset:24;opacity:0}15%,76%{opacity:1}95%,100%{stroke-dashoffset:-102;opacity:0}}
      :host([data-static]) * {animation:none!important;transition:none!important}
      :host([data-static]) #tilt {transform:none!important}
      :host([data-static]) #light {display:none!important}
    </style>` + svg.replace('</svg>', '<path id="light" d="M83 345 C148 404 271 430 388 347" pathLength="100" fill="none" stroke="#e0ffff" stroke-width="15" stroke-linecap="round" stroke-dasharray="22 120"/></svg>');
    const enter = () => host.setAttribute('data-hover','');
    const leave = () => host.removeAttribute('data-hover');
    button.addEventListener('mouseenter',enter);
    button.addEventListener('mouseleave',leave);
    if (original) {
      original.replaceWith(host);
      // Signal Studio copies innerHTML, not shadow roots. Keep a light DOM
      // fallback for that copy; the original renders only the animated SVG.
      host.appendChild(original);
    } else button.prepend(host);
    host.__echoRemove = () => {
      clearTimeout(host.__echoExpiry);
      button.removeEventListener('mouseenter',enter);
      button.removeEventListener('mouseleave',leave);
      if (original) host.replaceWith(original);
      else host.remove();
    };
  }
  clearTimeout(host.__echoExpiry);
  host.__echoExpiry = setTimeout(host.__echoRemove, 30000);
  const old = host.dataset.mode;
  const reduced = !state.animate;
  host.toggleAttribute('data-static', reduced);
  // Amazon Music 9.5.2 has animate(), but no getAnimations(). Track only our effects.
  const play = (node, frames, options) => {
    if (typeof node.animate !== 'function') return;
    try {
      if (node.__echoAnimation) node.__echoAnimation.cancel();
      node.__echoAnimation = node.animate(frames, options);
    } catch (_) {
      // Unsupported keyframes must not interrupt status updates.
      node.__echoAnimation = null;
    }
  };
  const part = id => host.shadowRoot.getElementById(id);
  if (reduced) {
    for (const el of [part('note'),part('smile'),part('hop')]) {
      if (el.__echoAnimation) el.__echoAnimation.cancel();
    }
  }
  if (!reduced && old === 'playing' && state.mode !== old) {
    for (const el of [part('note'),part('smile')]) {
      const transform = getComputedStyle(el).transform;
      if (transform && transform !== 'none') {
        play(el,[{transform},{transform:'none'}],{duration:280,easing:'ease-out'});
      }
    }
  }
  if (!reduced && state.mode === 'playing' && (old === 'playing' || old === 'paused') &&
      host.dataset.beat !== String(state.beat)) {
    const hop = part('hop');
    play(hop,[{transform:'none'},{transform:'scale(1.05,.91)',offset:.18},
      {transform:'translateY(-28px) rotate(7deg)',offset:.48},
      {transform:'scale(1.03,.96)',offset:.75},{transform:'none'}],{duration:520,easing:'ease-in-out'});
  }
  host.dataset.mode = state.mode;
  host.dataset.beat = String(state.beat);
}
