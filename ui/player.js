(() => {
  'use strict';
  const nonce = '__IPC_NONCE__';
  const pane = document.querySelector('.gp-window');
  const notice = document.getElementById('notice');
  let current = {}, active, noticeTimer;

  const esc = (text) =>
    String(text ?? '').replace(
      /[&<>"']/g,
      (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c],
    );
  const post = (action, fields = {}) => window.ipc.postMessage(JSON.stringify({ ...fields, action, nonce }));
  const send = (action, fields) => post('game.' + action, fields);
  const button = (action, text, style = '') =>
    `<button type="button" class="gp-button ${style}" data-game="${action}">${esc(text)}</button>`;

  function notify(text, warning) {
    notice.textContent = text;
    notice.hidden = false;
    notice.classList.toggle('warning', warning);
    clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => (notice.hidden = true), warning ? 8000 : 3500);
  }

  function receive(type, data) {
    switch (type) {
      case 'state': {
        if (data?.player !== true || data.page !== 'games' || !data.games) return;
        const previous = current.id === data.id ? current : {};
        current = {
          portrait: previous.portrait,
          stickers: previous.stickers,
          defaultHead: previous.defaultHead,
          ...data,
        };
        play(current.games);
        break;
      }
      case 'geometry':
        if (!active) return;
        current.tail = data.tail;
        current.collapsed = data.collapsed;
        geometry(data);
        break;
      case 'gamePage':
        onGamePage(data);
        break;
      case 'gameInference':
        onInference(data);
        break;
      case 'toast':
      case 'error':
        notify(data, type === 'error');
        break;
    }
  }

  // The game lives in an opaque sandbox. This interface only exists on the
  // top-level document and never crosses into an untrusted game.
  window.LP = Object.freeze({
    send: post,
    receive,
    get state() { return current; },
  });

  const clamp = (n, min, max) => Math.min(max, Math.max(min, n));
  const hex = (rgb) => '#' + rgb.map((x) => Math.round(x).toString(16).padStart(2, '0')).join('');
  function hue(r, g, b, highest, delta) {
    return (
      (highest === r ? ((g - b) / delta + 6) % 6 : highest === g ? (b - r) / delta + 2 : (r - g) / delta + 4) * 60
    );
  }

  // The first idle frame determines the same dominant hue for the window
  // and for the opaque game document, including pets with custom outfits.
  async function accentOf(portrait) {
    const fallback = [155, 127, 214];
    if (!portrait) return fallback;
    const image = new Image();
    image.src = portrait;
    try {
      await image.decode();
    } catch {
      return fallback;
    }
    const canvas = document.createElement('canvas');
    canvas.width = Math.min(image.naturalWidth, 192);
    canvas.height = Math.min(image.naturalHeight, 208);
    const context = canvas.getContext('2d');
    if (!context) return fallback;
    context.drawImage(image, 0, 0, canvas.width, canvas.height);
    const data = context.getImageData(0, 0, canvas.width, canvas.height).data;
    const buckets = Array.from({ length: 24 }, () => [0, 0, 0, 0]);
    for (let i = 0; i < data.length; i += 4) {
      if (data[i + 3] < 200) continue;
      const r = data[i],
        g = data[i + 1],
        b = data[i + 2];
      const high = Math.max(r, g, b),
        low = Math.min(r, g, b),
        delta = high - low;
      const light = (high + low) / 510;
      if (delta / 255 < 0.18 || light < 0.25 || light > 0.88) continue;
      const deg = hue(r, g, b, high, delta);
      if (deg >= 15 && deg < 45 && light > 0.6) continue;
      const sum = buckets[Math.min(23, Math.floor(deg / 15))];
      sum[0] += r;
      sum[1] += g;
      sum[2] += b;
      sum[3]++;
    }
    const most = buckets.reduce((a, b) => (a[3] > b[3] ? a : b));
    return most[3] < 30 ? fallback : most.slice(0, 3).map((c) => Math.round(c / most[3]));
  }

  function palette(rgb) {
    const high = Math.max(...rgb),
      low = Math.min(...rgb),
      delta = high - low;
    const deg = delta ? hue(...rgb, high, delta) : 270;
    const sat = delta ? clamp(delta / (255 - Math.abs(high + low - 255)), 0.42, 0.62) : 0.35;
    const chroma = 0.64 * sat,
      x = chroma * (1 - Math.abs(((deg / 60) % 2) - 1));
    const color = [
      [chroma, x, 0],
      [x, chroma, 0],
      [0, chroma, x],
      [0, x, chroma],
      [x, 0, chroma],
      [chroma, 0, x],
    ][Math.floor(deg / 60)];
    const accent = color.map((c) => Math.round((c + 0.68 - chroma / 2) * 255));
    const mix = (t, base = 255) => hex(accent.map((c) => c + (base - c) * t));
    return {
      accent: hex(accent),
      top: mix(0.22),
      bottom: mix(0.04, 0),
      border: mix(0.5),
      body: mix(0.88),
      panel: mix(0.95),
      soft: mix(0.78),
      ink: mix(0.62, 0),
      tint: mix(0.45),
      edge: mix(0.75),
    };
  }

  function geometry(update) {
    if (!active || !current.player) return;
    const a = active,
      game = a.game;
    if (typeof update.collapsed === 'boolean') a.collapsed = update.collapsed;
    if ('tail' in update) a.tail = update.tail;
    const w = game.width + 72,
      h = a.collapsed ? 76 : game.height + 184;
    pane.classList.toggle('gp-collapsed', a.collapsed);
    pane.style.width = w + 'px';
    pane.style.height = h + 'px';
    pane.style.transform = 'scale(' + Math.min(innerWidth / w, innerHeight / h) + ')';
    visibility();
    const collapse = pane.querySelector('[data-game="collapse"]');
    const label = a.collapsed ? '展开' : '收起';
    collapse.textContent = a.collapsed ? '▢' : '—';
    collapse.title = label;
    collapse.setAttribute('aria-label', label);
    pane.querySelector('[data-game="help"]').disabled = a.collapsed;
    const tail = pane.querySelector('.gp-tail');
    const visible = !a.collapsed && Number.isFinite(a.tail);
    tail.style.display = visible ? 'block' : 'none';
    if (!visible) return;
    const base = clamp(a.tail, 60, w - 60),
      tip = clamp(a.tail, base - 26, base + 26);
    // Local y=2 lies two pixels above the bottom of the frame.
    const curve = (y) => `M${base - 18} ${y} Q${base - 6} 12.8 ${tip} 28 Q${base + 4.5} 10.4 ${base + 18} ${y}`;
    tail.children[0].setAttribute('d', curve(1) + ' Z');
    tail.children[1].setAttribute('d', curve(3));
  }

  function playerAction(action) {
    if (!active) return;
    const session = active.key;
    switch (action) {
      case 'resume':
      case 'close':
        flushSave(active);
        send(action, { session });
        break;
      case 'collapse':
        post('player.collapse');
        break;
      case 'help': {
        if (active.collapsed) return;
        const help = pane.querySelector('.gp-help');
        help.hidden = !help.hidden;
        pane.querySelector('[data-game="help"]').setAttribute('aria-expanded', String(!help.hidden));
        visibility();
        if (help.hidden) active.frame.focus();
        else help.querySelector('button').focus({ preventScroll: true });
        break;
      }
      case 'anyway':
        active.skipError = true;
        markReady(active);
        pane.querySelector('.gp-failed').hidden = true;
        visibility();
        break;
      case 'once':
      case 'round':
      case 'deny':
      case 'revoke':
        send('answer', { session, question: current.games.session?.question?.id, allow: action });
        break;
    }
  }

  function onKey(event) {
    if (!active || event.key !== 'Escape' || event.isComposing || !event.isTrusted) return;
    event.stopImmediatePropagation();
    if (!pane.querySelector('.gp-help').hidden) playerAction('help');
    else if (!active.collapsed) playerAction('collapse');
  }

  // Only this window can authorize a model request. Child messages stay
  // nested and never provide the action, session key or native IPC nonce.
  const allowed = new Set(['say', 'move', 'note', 'ask', 'end', 'save', 'close', 'error']);
  function flushSave(a) {
    clearTimeout(a.saveTimer);
    if (!a.pendingSave || active !== a) return;
    send('event', { session: a.key, event: a.pendingSave });
    a.pendingSave = null;
    a.lastSave = performance.now();
  }

  function visibility() {
    const a = active;
    if (!a?.ready || !a.frame.contentWindow) return;
    const hidden = document.hidden || a.collapsed || !!pane.querySelector('.gp-layer:not([hidden])');
    if (a.hidden === hidden) return;
    a.hidden = hidden;
    if (hidden) flushSave(a);
    a.frame.contentWindow.postMessage({ litepet: 1, kind: 'event', name: 'visibility', data: { hidden } }, '*');
    if (!hidden && document.hasFocus()) a.frame.focus({ preventScroll: true });
  }

  function tableReply(a, id, outputs, error) {
    if (active !== a || !a.frame.contentWindow) return;
    a.frame.contentWindow.postMessage({ litepet: 1, kind: 'a3.result', id, outputs, error }, '*');
  }
  function tableRequest(a, { id, payload }) {
    if (!current.player || a.game.id !== 'a3' || !Number.isSafeInteger(id) || id <= a.lastInference) return;
    a.lastInference = id;
    const fail = () => tableReply(a, id, null, '本机牌手暂不可用');
    if (a.inference || typeof payload?.model !== 'string' || !/^[a-z0-9-]{1,32}$/.test(payload.model))
      return fail();
    const fields = Object.entries(payload.inputs || {});
    if (!fields.length || fields.length > 16) return fail();
    const inputs = Object.create(null);
    let size = 0;
    for (const [name, value] of fields) {
      if (
        !/^[a-z][a-z0-9_]{0,63}$/.test(name) ||
        typeof value?.data !== 'string' ||
        !['float32', 'int64', 'uint8'].includes(value.dtype) ||
        !Array.isArray(value.shape) ||
        value.shape.length > 8 ||
        !value.shape.every(Number.isSafeInteger)
      )
        return fail();
      size += value.data.length;
      if (size > 23 * 1024 * 1024) return fail();
      inputs[name] = { dtype: value.dtype, shape: value.shape, data: value.data };
    }
    a.inference = id;
    send('infer', { session: a.key, id, payload: { model: payload.model, inputs } });
  }
  function onInference(result) {
    const a = active;
    if (!a || !current.player || a.game.id !== 'a3' || a.key !== result.session || a.inference !== result.id)
      return;
    a.inference = null;
    tableReply(a, result.id, result.outputs, result.error);
  }

  function onMessage(event) {
    const a = active;
    if (
      !a ||
      !a.frame.isConnected ||
      event.source !== a.frame.contentWindow ||
      event.origin !== 'null' ||
      !event.isTrusted
    )
      return;
    const data = event.data;
    if (data?.litepet !== 1) return;
    if (data.type === 'a3.infer') return tableRequest(a, data);
    if (data.type === 'ready') return markReady(a);
    if (!allowed.has(data.type)) return;
    const time = performance.now();
    if (time - a.since >= 1000) {
      a.since = time;
      a.count = 0;
    }
    if (++a.count > 40) return;
    let text;
    try {
      text = JSON.stringify(data);
    } catch {
      return;
    }
    if (text.length > (data.type === 'save' ? 263000 : 20000)) return;
    const message = JSON.parse(text);
    if (data.type === 'save') {
      if (new TextEncoder().encode(JSON.stringify(message.data ?? null)).length > 256 * 1024) return;
      // Collapse bursts to the newest position. A normal turn is delivered immediately.
      a.pendingSave = message;
      if (a.game.id === 'a3') return flushSave(a);
      clearTimeout(a.saveTimer);
      const wait = a.lastSave + 170 - time;
      if (wait <= 0) flushSave(a);
      else a.saveTimer = setTimeout(() => flushSave(a), wait);
      return;
    }
    if (data.type === 'end' || data.type === 'close') flushSave(a);
    send('event', { session: a.key, event: message });
  }

  function markReady(a) {
    if (a.ready || active !== a) return;
    a.ready = true;
    pane.dataset.ready = 'true';
    a.timers.forEach(clearTimeout);
    pane.querySelector('.gp-loading').hidden = true;
    send('mounted', { session: a.key });
    visibility();
  }

  function destroy() {
    if (active) {
      delete pane.dataset.ready;
      active.timers.forEach(clearTimeout);
      clearTimeout(active.pageTimer);
      clearTimeout(active.saveTimer);
      active.frame.remove();
      active = null;
    }
    document.removeEventListener('visibilitychange', visibility);
    window.removeEventListener('message', onMessage);
    window.removeEventListener('resize', onResize);
    document.removeEventListener('keydown', onKey, true);
  }

  function onResize() {
    geometry({});
  }

  function mount(s) {
    destroy();
    const g = s.game,
      art = current.stickers || {};
    const sticker = (key, cls) =>
      art[key] ? `<img class="${cls}" src="${esc(art[key])}" alt="" draggable="false">` : '';
    const useHead = (current.defaultHead ?? current.id === 'xiaoke') && art.head;
    const avatar =
      useHead || !current.portrait
        ? sticker('head', 'gp-head')
        : `<img class="gp-sprite" src="${esc(current.portrait)}" alt="" draggable="false">`;
    const titleButton = (action, mark, label) =>
      `<button type="button" data-game="${action}" aria-label="${label}" title="${label}">${mark}</button>`;
    const retry = `<div class="gp-row">${button('resume', '重试', 'primary')}${button('anyway', '仍然打开')}</div>`;
    pane.innerHTML = `<article class="gp-frame">
      <header class="gp-title">
        ${sticker('paws', 'gp-paws')}
        <div class="gp-title-name">${sticker('silhouette', 'gp-mark')}<strong>${esc(g.name)}</strong>${sticker('sparkles-gold', 'gp-title-star')}</div>
        <div class="gp-controls">${titleButton('help', '?', '怎么玩')}${titleButton('collapse', '—', '收起')}${titleButton('close', '✕', '关闭游戏')}</div>
      </header>
      <div class="gp-strip">
        ${avatar}
        <div class="gp-speech"><span aria-live="polite"></span>${sticker('heart', 'gp-heart')}</div>
        <div class="gp-strip-gap"></div>${sticker('sparkles-gold', 'gp-gold')}${sticker('sparkles-violet', 'gp-violet')}
      </div>
      <div class="gp-panel">
        <div class="gp-holder"></div>
        <div class="gp-layer gp-loading" hidden>
          <div class="gp-dots" aria-hidden="true"><i></i><i></i><i></i></div>
          <strong>正在准备游戏…</strong><div class="gp-track"><i></i></div>
          <span hidden>比平时久一点，再等等～</span><div hidden>${retry}</div>
        </div>
        <div class="gp-layer gp-failed" hidden><b>!</b><strong>游戏运行遇到问题</strong><p></p>${retry}</div>
        <div class="gp-layer gp-question" aria-live="polite" hidden></div>
        <div class="gp-layer gp-help" hidden>
          <strong>怎么玩</strong><p>${esc(g.help || g.about || '按画面提示操作。')}</p>
          ${button('help', '知道了', 'primary')}
        </div>
      </div>
      <footer class="gp-tray">
        <i></i><div class="gp-silhouette"></div><i></i><div class="gp-paw"></div>
        <span class="gp-scoreline"></span><span class="gp-allow"></span>
      </footer>
    </article>
    <svg class="gp-tail" aria-hidden="true" width="100%" height="32">
      <path fill="var(--gp-body)"></path><path fill="none" stroke="var(--gp-border)" stroke-width="2"></path>
    </svg>`;
    const frame = document.createElement('iframe');
    frame.setAttribute('sandbox', 'allow-scripts');
    frame.setAttribute(
      'allow',
      "camera 'none'; microphone 'none'; geolocation 'none'; payment 'none'; usb 'none'; serial 'none'; clipboard-read 'none'; clipboard-write 'none'; display-capture 'none'; fullscreen 'none'",
    );
    frame.referrerPolicy = 'no-referrer';
    frame.title = g.name;
    frame.width = g.width;
    frame.height = g.height;
    const a = (active = {
      key: s.key,
      game: g,
      frame,
      since: performance.now(),
      count: 0,
      lastSave: -Infinity,
      lastInference: 0,
      parts: [],
      offset: 0,
      length: s.pageBytes,
      retries: 0,
      timers: [],
      collapsed: false,
    });
    pane.querySelector('.gp-title').addEventListener('mousedown', (event) => {
      if (event.button !== 0 || !event.isTrusted || event.target.closest('button')) return;
      event.preventDefault();
      post('player.drag');
    });
    for (const key of ['silhouette', 'paw']) {
      if (art[key]) pane.querySelector('.gp-' + key).style.maskImage = 'url("' + art[key] + '")';
    }
    geometry(current);
    window.addEventListener('message', onMessage);
    window.addEventListener('resize', onResize);
    document.addEventListener('keydown', onKey, true);
    document.addEventListener('visibilitychange', visibility);
    if (!s.pageBytes) {
      a.resuming = true;
      send('resume', { session: s.key });
      return;
    }
    const loading = pane.querySelector('.gp-loading');
    a.timers.push(
      setTimeout(() => (loading.hidden = false), 250),
      setTimeout(() => (loading.querySelector('span').hidden = false), 30000),
      setTimeout(() => (loading.lastElementChild.hidden = false), 90000),
    );
    a.palette = accentOf(current.portrait).then(palette);
    requestPart(a);
  }

  // Pull one bounded piece at a time. The document never travels as part of
  // the library or live score updates, even before the first paint.
  function requestPart(a) {
    if (active !== a || !a.parts) return;
    if (++a.retries > 3) {
      a.parts = null;
      a.timers.forEach(clearTimeout);
      a.pageError = '未能读取完整的本地游戏，请重试。';
      pane.querySelector('.gp-loading').hidden = true;
      pane.querySelector('.gp-failed [data-game="anyway"]').hidden = true;
      play(current.games);
      return;
    }
    a.pageTimer = setTimeout(() => requestPart(a), 5000);
    send('document', { session: a.key, offset: a.offset });
  }

  function onGamePage(part) {
    const a = active;
    if (!a?.parts || !current.player || part.session !== a.key || part.offset !== a.offset) return;
    if (
      !Number.isSafeInteger(part.next) ||
      part.next <= part.offset ||
      part.next > a.length ||
      typeof part.data !== 'string' ||
      new TextEncoder().encode(part.data).length !== part.next - part.offset
    )
      return;
    clearTimeout(a.pageTimer);
    a.parts.push(part.data);
    a.offset = part.next;
    a.retries = 0;
    if (a.offset < a.length) return requestPart(a);
    a.palette.then((colors) => {
      if (active !== a) return;
      for (const [key, color] of Object.entries(colors)) pane.style.setProperty('--gp-' + key, color);
      const { accent, soft, ink } = colors;
      const html = a.parts.join('');
      a.frame.srcdoc =
        a.game.id === 'a3' ? html : html.replace('/*LP_THEME*/null', JSON.stringify({ accent, soft, ink }));
      a.parts = null;
      pane.querySelector('.gp-holder').append(a.frame);
    });
  }

  function question(s) {
    const key = JSON.stringify([s.question, s.allowance]);
    if (active.questionKey === key) return;
    active.questionKey = key;
    const consent = pane.querySelector('.gp-question');
    const allow = pane.querySelector('.gp-allow');
    const q = s.question;
    allow.innerHTML = s.allowance ? `${button('revoke', '停止授权 · 余 ' + s.allowance + ' 次')}` : '';
    consent.hidden = !q || q.waiting;
    if (!q || q.waiting) consent.replaceChildren();
    else {
      consent.innerHTML = `<strong>请${esc(current.name)}回答</strong>
        <div class="gp-query"><p>${esc(q.text)}</p>
          ${q.context ? `<details><summary>查看游戏局面</summary><p>${esc(q.context)}</p></details>` : ''}
        </div>
        <small>问题、局面和宠物性格将发送给对话模型，服务商可能收费。</small>
        <div class="gp-row">${button('deny', '跳过')}${button('round', '本局允许 12 次')}${button('once', '仅回答这次', 'primary')}</div>`;
    }
  }

  function play(g) {
    const s = g.session;
    if (!s) {
      destroy();
      pane.replaceChildren();
      return;
    }
    if (active?.key !== s.key) mount(s);
    else geometry(current);
    if (active.resuming) return;
    const speech = pane.querySelector('.gp-speech span');
    const text = s.question?.waiting ? '让我想想…' : s.speech || '来玩' + s.game.name + '吧！';
    if (speech.textContent !== text) speech.title = speech.textContent = text;
    const item = g.items?.find((it) => it.id === s.game.id);
    const score = pane.querySelector('.gp-scoreline');
    score.textContent = item && !item.builtin && item.played ? item.stats : '';
    score.title = score.textContent;
    const failed = pane.querySelector('.gp-failed');
    const problem = active.pageError || s.error;
    failed.hidden = !problem || !!active.skipError;
    if (!failed.hidden) failed.querySelector('p').textContent = problem;
    question(s);
    visibility();
    if (s.reply && active.lastReply !== s.reply.id && active.frame.contentWindow) {
      active.lastReply = s.reply.id;
      active.frame.contentWindow.postMessage({ litepet: 1, ...s.reply }, '*');
    }
  }

  pane.addEventListener('click', (event) => {
    const target = event.target.closest('button[data-game]');
    if (event.isTrusted && target?.isConnected && !target.disabled) playerAction(target.dataset.game);
  });
  window.addEventListener('pagehide', () => {
    if (active) flushSave(active);
    destroy();
  });
  window.addEventListener('error', (event) => {
    notify('游戏窗口遇到问题，请重新打开。', true);
    post('qa', { gameSmoke: true, error: event.message, line: event.lineno });
  });
  document.addEventListener('DOMContentLoaded', () => post('ready'), { once: true });
})();
