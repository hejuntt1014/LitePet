// File identity belongs to the desktop host. Only the layout lives in this view.
(() => {
  'use strict';
  const CW = 84,
    CH = 98,
    PAD = 8;
  const clamp = (v, lo, hi) => Math.max(lo, Math.min(v, Math.max(lo, hi)));
  const num = (v, fallback = 0) => (Number.isFinite(v) ? v : fallback);
  const key = (name) => String(name).normalize('NFC').toLocaleLowerCase();
  const day = () => Math.floor(Date.now() / 86400000);
  const hit = (a, b) => a.x < b.x + b.w && a.y < b.y + b.h && a.x + a.w > b.x && a.y + a.h > b.y;
  const contains = (a, x, y) => x >= a.x && y >= a.y && x < a.x + a.w && y < a.y + a.h;
  const validId = (p) => typeof p === 'string' && p.length > 0 && p.length <= 256;
  const validIcon = (src) =>
    typeof src === 'string' &&
    /^data:image\/(?:png|x-icon|vnd\.microsoft\.icon|webp|jpeg|bmp);base64,[a-z0-9+/=]+$/i.test(src);
  const el = (tag, cls, value) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (value != null) e.textContent = value;
    return e;
  };
  const div = (cls) => el('div', cls);
  const paths = {
    more: 'M5 12h.2M12 12h.2M19 12h.2',
    search: 'M18 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0Zm-2 5 5 6',
    close: 'M6 6l12 12M6 18 18 6',
    down: 'm6 9 6 6 6-6',
    next: 'm9 6 6 6-6 6',
    add: 'M12 5v14M5 12h14',
    refresh: 'M20 10a8 8 0 1 0-.7 6M20 4v6h-6',
    folder: 'M3 8h18v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a1 1 0 0 1 1-1h5l3 4',
    file: 'M5 3h9l5 5v13H5zM14 3v6h5M9 13h6m-6 4h6',
    lock: 'M6 10h12v10H6zM8 10V7a4 4 0 1 1 8 0v3M12 14v2',
    unlock: 'M6 10h12v10H6zM8 10V7a4 4 0 0 1 8 0',
    list: 'M8 6h13M8 12h13M8 18h13M3 6h.5M3 12h.5M3 18h.5',
    grid: 'M4 4h6v6H4zm10 0h6v6h-6zM4 14h6v6H4zm10 0h6v6h-6z',
    sort: 'M4 6h10M4 11h7m-7 5h4M17 6v13m-4-4 4 4 4-4',
    sliders: 'M3 6h6m4 0h8M3 12h12m4 0h2M3 18h3m4 0h11M9 4h4v4H9zM15 10h4v4h-4zM6 16h4v4H6z',
    edit: 'm5 15 11-11 4 4L9 19l-6 2zM14 6l4 4',
    check: 'm4 12 5 5L20 6',
    paste: 'M8 6H5v15h14V6h-3M9 4h6v4H9zM8 12h8m-8 4h6',
    wall: 'M3 4h18v16H3zm0 12 5-5 4 4 4-5 5 5M9 8h.5',
    sun: 'M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0ZM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1 1m12 12 1 1M5 19l1-1M18 6l1-1',
    monitor: 'M3 4h18v13H3zM12 17v4m-5 0h10',
    trash: 'M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15m-8 4v7m4-7v7',
    restore: 'M5 10a8 8 0 1 1 0 5M5 4v6h6',
    stack: 'm3 8 9-5 9 5-9 5zM3 12l9 5 9-5M3 16l9 5 9-5',
  };
  function glyph(name) {
    const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    const path = document.createElementNS(svg.namespaceURI, 'path');
    svg.setAttribute('viewBox', '0 0 24 24');
    svg.setAttribute('aria-hidden', 'true');
    path.setAttribute('d', paths[name] || paths.file);
    if (name === 'more') path.setAttribute('stroke-width', '3.5');
    svg.append(path);
    return svg;
  }
  function button(label, icon, action, cls = 'od-btn') {
    const b = el('button', cls);
    b.type = 'button';
    b.title = label;
    b.setAttribute('aria-label', label);
    if (icon) b.append(glyph(icon));
    if (cls !== 'od-icon') b.append(el('span', '', label));
    b.onclick = action;
    return b;
  }
  function position(e, r) {
    e.style.left = r.x + 'px';
    e.style.top = r.y + 'px';
    if (r.w != null) e.style.width = r.w + 'px';
    if (r.h != null) e.style.height = r.h + 'px';
  }
  const categories = {
    apps: '应用与快捷方式',
    folders: '文件夹',
    docs: '文档',
    media: '图片与影音',
    other: '其他文件',
  };
  function category(it) {
    if (it.sys || it.bin) return '';
    if (it.dir) return 'folders';
    const ext = String(it.ext || '')
      .toLowerCase()
      .replace(/^\./, '');
    if (/^(lnk|url|exe|appref-ms|website|bat|cmd|msc)$/.test(ext)) return 'apps';
    if (/^(docx?|xlsx?|pptx?|xlsm|csv|pdf|rtf|txt|md|odt|odp|ods|epub|wps|et|dps|pages|numbers|key)$/.test(ext))
      return 'docs';
    if (
      /^(png|gif|webp|jpe?g|avif|svg|bmp|tiff?|heic|ico|mp[34]|m4[av]|avi|flac|wav|mov|mkv|webm|aac|wma|ogg|wmv)$/.test(
        ext,
      )
    )
      return 'media';
    return 'other';
  }
  function normalize(input) {
    const layout = { boxes: [], loose: Object.create(null), free: Object.create(null), gone: Object.create(null) };
    const ids = new Set(),
      seen = new Set();
    for (const b of Array.isArray(input?.boxes) ? input.boxes : []) {
      if (!b || !(validId(b.id) || Number.isSafeInteger(b.id)) || ids.has(String(b.id))) continue;
      ids.add(String(b.id));
      const items = [];
      for (const p of Array.isArray(b.items) ? b.items : []) {
        if (validId(p) && !seen.has(p)) {
          items.push(p);
          seen.add(p);
        }
      }
      layout.boxes.push({
        id: b.id,
        name: typeof b.name === 'string' && b.name.trim() ? b.name.trim().slice(0, 80) : '格子',
        x: num(b.x, PAD),
        y: num(b.y, PAD),
        w: num(b.w, 300),
        h: num(b.h, 240),
        big: !!b.big,
        fold: !!b.fold,
        lock: !!b.lock,
        ...(b.style ? { style: LiteBoxes.style(b.style) } : {}),
        items,
      });
    }
    for (const [p, c] of Object.entries(input?.loose || {})) {
      if (!validId(p) || seen.has(p) || !Array.isArray(c) || c.length < 2) continue;
      layout.loose[p] = [0, 1].map((i) => Math.max(0, Math.floor(num(c[i]))));
      const at = input.free?.[p];
      if (Array.isArray(at) && at.length === 2 && at.every((n) => Number.isFinite(n) && n >= 0 && n <= 131072))
        layout.free[p] = at.slice();
      seen.add(p);
    }
    for (const [p, d] of Object.entries(input?.gone || {})) {
      if (seen.has(p) && Number.isSafeInteger(d)) layout.gone[p] = d;
    }
    return layout;
  }

  let current;
  function create({ send, area: initialArea, weather: initialWeather, groups }) {
    let prefs = LiteBoxes.settings(groups);
    let inspector;
    const root = div('od-root');
    root.id = 'desk';
    root.tabIndex = -1;
    root.setAttribute('aria-label', '桌面');
    const boxes = div('od-groups'),
      loose = div('od-loose'),
      overlays = div('od-overlays');
    const notice = div('od-toast');
    notice.setAttribute('role', 'status');
    notice.hidden = true;
    const launcher = button('搜索桌面', 'search', toggleSearch, 'od-launcher');
    launcher.setAttribute('aria-expanded', 'false');
    const counter = el('small', 'od-counter');
    launcher.append(counter);
    root.append(loose, boxes, launcher, overlays, notice);
    document.body.append(root);
    const panels = LiteGlass.panels(root, prefs.style);
    panels.add(launcher);
    panels.add(notice);
    const scope = new AbortController();
    function listen(target, event, fn, capture = false) {
      target.addEventListener(event, fn, { capture, signal: scope.signal });
    }
    const ask = (action, fields = {}) => {
      if (fields.paths?.length > 512) return toast('一次最多操作 512 项，请减少选择。');
      send({ do: action, ...fields });
    };
    let area,
      weather = {},
      badgeVisible = false,
      layout = null,
      fresh = false,
      loaded = false;
    let items = new Map(),
      icons = new Map(),
      selected = new Set(),
      cut = new Set(),
      copied = new Set();
    let requestingCut = false,
      staleNative = false;
    const sharedNames = new Set();
    const earlyRenames = [];
    let anchor, cursor, editing, wantRename, finder, dialog, timer, toastTimer, toneTimer;
    let drag,
      nativeDrag,
      markTarget,
      landing,
      lastPress = 0,
      dirty = false,
      redraw = false,
      dropped = null;
    let away = new Map(),
      sweepTimer;
    let manual = new Map(),
      shown = new Map(),
      overflow = [],
      groupIndex = new Map();
    const collator = new Intl.Collator('zh-CN', { numeric: true, sensitivity: 'base' });
    const ready = () => loaded && !!layout;
    const box = (id) => layout?.boxes.find((b) => String(b.id) === String(id));
    const placeOf = (p) => groupIndex.get(p);
    const chosen = () => {
      pruneSelection();
      return [...selected];
    };
    const local = (x, y) => ({ x: x - area.x, y: y - area.y });
    const localEvent = (e) => local(e.clientX, e.clientY);
    const has = (p, field) => Object.prototype.hasOwnProperty.call(p, field);
    const focus = () => root.focus({ preventScroll: true });
    function toast(text) {
      clearTimeout(toastTimer);
      notice.textContent = String(text);
      notice.hidden = !text;
      toastTimer = setTimeout(() => (notice.hidden = true), 3400);
    }
    let version = 0,
      retries = 0;
    function flush() {
      clearTimeout(timer);
      if (!dirty || !ready()) return;

      ask('save', { layout: structuredClone(layout), version: ++version });
    }
    function save() {
      retries = 0;
      dirty = true;
      flush();
    }
    function changeWeather(value) {
      Object.assign(weather, value || {});
      root.dataset.tone = LiteGlass.tone(weather, window.LiteWallpaper?.theme);
      clearTimeout(toneTimer);
      if (weather.time === 'clock') toneTimer = setTimeout(changeWeather, 60025 - (Date.now() % 60000));
    }
    function setArea(input) {
      area = {
        x: num(input?.x),
        y: num(input?.y),
        w: Math.max(1, num(input?.width, innerWidth)),
        h: Math.max(1, num(input?.height, innerHeight)),
      };
      position(root, area);
    }
    const weatherSpace = () => {
      const r = window.LiteSky?.space?.();
      return r ? { ...r, x: r.x - area.x, y: r.y - area.y } : { x: area.w - 240, y: 0, w: 240, h: 100 };
    };
    const searchSpace = () => ({ x: 12, y: area.h - 52, w: Math.min(184, area.w - 24), h: 40 });
    const gridCell = ([c, r]) => ({ x: PAD + c * CW, y: PAD + r * CH, w: CW, h: CH });
    const cols = () => Math.max(1, Math.floor((area.w - PAD) / CW));
    const rows = () => Math.max(1, Math.floor((area.h - PAD) / CH));
    const cell = (pos) => [
      clamp(Math.floor((pos.x - PAD) / CW), 0, cols() - 1),
      clamp(Math.floor((pos.y - PAD) / CH), 0, rows() - 1),
    ];
    const rect = (b) => LiteBoxes.rect(b, area);
    function paintBox(n, b, bounds = rect(b)) {
      position(n, bounds);
      LiteGlass.paint(n, bounds, b.style || prefs.style);
    }
    function avoid(active, preview) {
      if (!layout) return;
      const regions = layout.boxes.map((b) => {
        const r = b === active ? preview : rect(b);
        return { ...r, x: r.x + area.x, y: r.y + area.y, fold: b.fold };
      });
      window.LiteSky?.fit?.(regions);
      window.LiteWallpaper?.layout?.(regions);
    }
    function nextId() {
      let id = Date.now();
      while (box(id)) id++;
      return id;
    }
    function group(name, geometry, big, ids) {
      const b = { id: nextId(), name, ...geometry, big, fold: false, lock: false, items: ids };
      layout.boxes.push(b);
      return b;
    }
    function indexGroups() {
      groupIndex = new Map();
      for (const b of layout.boxes) for (const id of b.items) groupIndex.set(id, b);
    }
    function ordered(list, by = 'name') {
      const compare = (a, b) => collator.compare(a.name, b.name);
      return list.sort((p, q) => {
        const a = items.get(p),
          b = items.get(q);
        if (!a || !b) return Number(!!b) - Number(!!a);
        return (
          Number(!!b.dir) - Number(!!a.dir) ||
          (by === 'time'
            ? num(b.at) - num(a.at)
            : by === 'type'
              ? collator.compare(a.ext || '', b.ext || '')
              : by === 'size'
                ? num(b.size) - num(a.size)
                : 0) ||
          compare(a, b)
        );
      });
    }
    // Keep system icons and singletons on the desktop. Initial grouping is
    // performed only on a new layout; subsequent imports stay where dropped.
    function classify() {
      const buckets = new Map(Object.keys(categories).map((k) => [k, []]));
      for (const it of items.values()) buckets.get(category(it))?.push(it.path);
      let groups = [...buckets].filter(([, ids]) => ids.length >= 2);
      if (!groups.length || area.w < 365 || area.h < 248 || items.size < 4) return;
      const rail = area.w >= 470 ? 104 : 12;
      const width = Math.min(286, area.w - rail - 16);
      const gap = 12;
      const count = area.w >= 1190 && groups.length > 2 ? 2 : 1;
      const top = rail + width > weatherSpace().x && area.w < 640 ? 103 : 14;
      const limit = area.h - 68;
      const y = Array(count).fill(top);
      const cap = Math.max(1, Math.floor((limit - top + gap) / (136 + gap)));
      groups = groups.slice(0, Math.min(4, cap * count));
      for (let i = 0; i < groups.length; i++) {
        const [k, ids] = groups[i],
          big = k === 'apps' || k === 'folders';
        const col = y.indexOf(Math.min(...y)),
          future = Math.max(0, Math.ceil((groups.length - i) / count) - 1);
        const wanted = big ? 60 + Math.min(2, Math.ceil(ids.length / 3)) * 95 : 60 + Math.min(6, ids.length) * 32;
        const h = Math.min(Math.max(big ? 155 : 130, wanted), limit - y[col] - future * (130 + gap));
        if (h < 110) continue;
        group(categories[k], { x: rail + col * (width + gap), y: y[col], w: width, h }, big, ordered(ids));
        y[col] += h + gap;
      }
      indexGroups();
      dirty = true;
    }
    function reserved() {
      return [...layout.boxes.map(rect), searchSpace(), ...(badgeVisible ? [weatherSpace()] : [])];
    }
    const iconRect = (id, c = shown.get(id)) => manual.get(id) || (c && gridCell(c));
    function grid() {
      const obstacles = [...reserved(), ...manual.values()];
      const spots = new Map();
      for (let c = 0; c < cols(); c++)
        for (let r = 0; r < rows(); r++) {
          const at = [c, r],
            bounds = gridCell(at);
          if (
            bounds.x + bounds.w <= area.w &&
            bounds.y + bounds.h <= area.h &&
            !obstacles.some((b) => hit(bounds, b))
          )
            spots.set(String(at), at);
        }
      return spots;
    }
    function take(spots, near) {
      let best,
        min = Infinity;
      for (const v of spots.values()) {
        const distance = near ? (v[0] - near[0]) ** 2 + (v[1] - near[1]) ** 2 : 0;
        if (distance < min) {
          best = v;
          min = distance;
        }
        if (!min) break;
      }
      if (best) spots.delete(String(best));
      return best;
    }
    function placement() {
      // Project free positions onto this work area without rewriting them
      // when a screen shrinks or a group temporarily covers an icon.
      manual.clear();
      if (!prefs.align_icons) {
        const used = reserved();
        for (const [id, [x, y]] of Object.entries(layout.free)) {
          if (!items.has(id) || x + CW > area.w || y + CH > area.h) continue;
          const r = { x, y, w: CW, h: CH };
          if (used.some((s) => hit(r, s))) continue;
          manual.set(id, r);
          used.push(r);
        }
      }
      const available = grid();
      const displaced = [];
      shown = new Map();
      overflow = [];
      for (const [p, c] of Object.entries(layout.loose)) {
        if (!items.has(p) || placeOf(p)) continue;
        if (manual.has(p) || available.delete(String(c))) shown.set(p, c);
        else displaced.push([p, c]);
      }
      for (const [id, near] of displaced) {
        const pos = take(available, near);
        if (pos) shown.set(id, pos);
        else overflow.push(id);
      }
      return available;
    }
    function removeFromLayout(ids) {
      const set = new Set(ids);
      for (const id of ids) {
        delete layout.loose[id];
        delete layout.free[id];
        delete layout.gone[id];
      }
      for (const b of layout.boxes) b.items = b.items.filter((p) => !set.has(p));
      indexGroups();
    }
    function assign(ids, where = {}, relative) {
      const destination = where.box != null ? box(where.box) : null;
      if (destination) {
        const at = where.before ? destination.items.indexOf(where.before) : -1;
        destination.items.splice(at < 0 ? destination.items.length : at, 0, ...ids);
        indexGroups();
      } else {
        const available = placement();
        let beyond = overflow.length;
        for (const id of ids) {
          const target = relative?.get(id) || where.cell;
          const c = take(available, target);
          layout.loose[id] = c || [cols() + Math.floor(beyond / rows()), beyond++ % rows()];
        }
      }
    }
    // With filling on, the icons right after a vacated cell move up one place.
    // A gap left on purpose stays, and so does every freely placed icon.
    function closeGaps(cells) {
      placement();
      const order = [...grid().keys()];
      const occupied = new Map();
      for (const [id, c] of shown) if (!manual.has(id)) occupied.set(String(c), id);
      const gaps = cells.map((c) => order.indexOf(String(c))).filter((i) => i >= 0);
      for (let i of gaps.sort((a, b) => b - a)) {
        if (occupied.has(order[i])) continue;
        for (let id; (id = occupied.get(order[i + 1])); i++) {
          layout.loose[id] = order[i].split(',').map(Number);
          occupied.delete(order[i + 1]);
          occupied.set(order[i], id);
        }
      }
    }
    const vacated = (ids) =>
      prefs.fill ? ids.filter((id) => layout.loose[id] && !layout.free[id]).map((id) => layout.loose[id]) : [];
    // Saving a document can remove it for a moment, so wait before closing up.
    function sweep() {
      clearTimeout(sweepTimer);
      if (!ready() || !prefs.fill) return away.clear();
      for (const id of away.keys()) if (items.has(id) || !layout.loose[id]) away.delete(id);
      const now = Date.now();
      for (const id of Object.keys(layout.loose)) if (!items.has(id) && !away.has(id)) away.set(id, now);
      if (!away.size) return;
      const lost = [...away].filter(([, at]) => now - at >= 2000).map(([id]) => id);
      if (lost.length && !drag && !nativeDrag && !editing && !inspector) {
        const cells = vacated(lost);
        for (const id of lost) away.delete(id);
        removeFromLayout(lost);
        closeGaps(cells);
        save();
        render();
      }
      if (away.size) sweepTimer = setTimeout(sweep, 700);
    }
    function reconcile() {
      if (!ready()) return;
      if (fresh && items.size) {
        fresh = false;
        classify();
      }
      indexGroups();
      const stale = [];
      for (const id of [...Object.keys(layout.loose), ...groupIndex.keys()]) {
        if (items.has(id)) {
          if (has(layout.gone, id)) {
            delete layout.gone[id];
            dirty = true;
          }
        } else if (!has(layout.gone, id)) {
          layout.gone[id] = day();
          dirty = true;
        } else if (day() - layout.gone[id] > 7) stale.push(id);
      }
      if (stale.length) {
        removeFromLayout(stale);
        dirty = true;
      }
      const newcomers = [...items.keys()].filter((id) => !placeOf(id) && !layout.loose[id]);
      if (newcomers.length) {
        assign(newcomers);
        dirty = true;
      }
      if (landing && Date.now() > landing.until) landing = null;
      if (landing?.names?.size) {
        const arrived = [];
        for (const it of items.values()) {
          const name = key(it.name);
          if (!landing.previous.has(it.path) && landing.names.delete(name)) arrived.push(it.path);
        }
        if (arrived.length) {
          removeFromLayout(arrived);
          assign(arrived, landing);
          dirty = true;
          if (!landing.names.size) landing = null;
        }
      }
      if (dirty) flush();
      render();
      sweep();
    }

    function iconFor(it) {
      const i = el('i', 'od-image');
      const fallback = () => {
        i.dataset.family = it.bin ? 'bin' : category(it) || 'apps';
        i.replaceChildren(
          glyph(
            it.bin ? 'trash' : it.dir ? 'folder' : it.sys ? 'monitor' : category(it) === 'apps' ? 'grid' : 'file',
          ),
        );
        if (!it.bin && !it.dir && !it.sys && it.ext && category(it) !== 'apps') {
          const ext = String(it.ext).slice(0, 5).toLowerCase();
          i.dataset.extension = ext;
          i.append(el('small', '', ext.toUpperCase()));
        }
      };
      const src = icons.get(it.path);
      if (!src) fallback();
      else {
        const img = el('img');
        img.alt = '';
        img.draggable = false;
        img.onerror = fallback;
        img.src = src;
        i.append(img);
      }
      return i;
    }
    const shared = (it) => it.source === 'public' && sharedNames.has(key(it.name));
    const labelOf = (it) => it.name + (shared(it) ? '（公共桌面）' : '');
    function tile(it, big = false, source) {
      const p = it.path;
      const n = div('od-item ' + (big ? 'od-tile' : 'od-row'));
      n.dataset.id = p;
      n.setAttribute('role', 'option');
      n.setAttribute('aria-label', labelOf(it));
      n.title = labelOf(it);
      n.append(iconFor(it), el('span', 'od-name', it.name));
      if (shared(it)) n.append(el('small', 'od-public', '公共'));
      if (source) n.append(el('small', 'od-source', source));
      return n;
    }
    function segment(b) {
      const n = div('od-box' + (b.fold ? ' od-fold' : '') + (b.lock ? ' od-lock' : ''));
      n.dataset.box = String(b.id);
      n.setAttribute('role', 'group');
      n.setAttribute('aria-label', b.name);
      paintBox(n, b);
      const head = el('header', 'od-head'),
        title = el('h2', 'od-title', b.name);
      title.title = b.name;
      const toggle = button(b.fold ? '展开' : '收起', 'down', () => toggleBox(b, 'fold'), 'od-icon');
      toggle.classList.add('od-toggle');
      toggle.setAttribute('aria-expanded', String(!b.fold));
      const more = button('格子设置', 'more', (e) => boxMenu(b, localEvent(e)), 'od-icon');
      const ids = b.items.filter((id) => items.has(id));
      head.append(toggle, title, el('small', 'od-count', ids.length));
      if (b.lock) head.append(button('解除锁定', 'lock', () => toggleBox(b, 'lock'), 'od-icon'));
      head.append(more);
      const list = div('od-list ' + (b.big ? 'od-tiles' : 'od-rows'));
      list.setAttribute('role', 'listbox');
      list.setAttribute('aria-multiselectable', 'true');
      list.setAttribute('aria-label', b.name);
      if (!b.fold) {
        if (ids.length) list.append(...ids.map((id) => tile(items.get(id), b.big)));
        else list.append(el('div', 'od-empty', '拖放文件到这里'));
      }
      n.append(head, list);
      if (!b.lock) LiteBoxes.handles(n, b.fold);
      return n;
    }
    const desktopNodes = () => [...boxes.querySelectorAll('.od-item'), ...loose.querySelectorAll('.od-item')];
    const visibleNodes = () => (finder ? [...finder.list.querySelectorAll('.od-item')] : desktopNodes());
    const nodeFor = (id) => visibleNodes().find((n) => n.dataset.id === id);
    // A search result, a folded box and the desktop are different selection
    // contexts. Clipped rows and covered tiles cannot hitch a ride on a move.
    function exposed(n) {
      if (!n.isConnected || !items.has(n.dataset.id)) return false;
      const r = n.getBoundingClientRect();
      const s = (n.closest('.od-list,.od-find-list') || root).getBoundingClientRect();
      const l = Math.max(r.left, s.left),
        t = Math.max(r.top, s.top);
      const w = Math.min(r.right, s.right) - l,
        h = Math.min(r.bottom, s.bottom) - t;
      if (w < 8 || h < Math.min(12, r.height / 2)) return false;
      const front = document
        .elementsFromPoint(l + w / 2, t + h / 2)
        .find((e) => e.matches('.od-item,.od-box,.od-launcher'));
      return front === n;
    }
    function pruneSelection() {
      if (!selected.size) return;
      const allowed = new Set();
      for (const n of visibleNodes()) if (selected.has(n.dataset.id) && exposed(n)) allowed.add(n.dataset.id);
      for (const id of selected) if (!allowed.has(id)) selected.delete(id);
      if (!selected.has(anchor)) anchor = null;
      if (!selected.has(cursor)) cursor = null;
    }
    function updateSelection() {
      pruneSelection();
      for (const n of root.querySelectorAll('.od-item')) {
        const id = n.dataset.id,
          state = selected.has(id) && (!finder || finder.node.contains(n));
        n.classList.toggle('od-selected', state);
        n.classList.toggle('od-cut', cut.has(id));
        n.setAttribute('aria-selected', String(state));
      }
      counter.textContent =
        selected.size > 1 ? '已选 ' + selected.size + ' 项' : overflow.length ? '+' + overflow.length : 'Ctrl F';
      counter.classList.toggle('od-overflow', selected.size > 1 || !!overflow.length);
      if (finder)
        finder.count.textContent =
          finder.list.querySelectorAll('.od-item').length +
          ' 项' +
          (selected.size > 1 ? ' · 已选 ' + selected.size : '');
    }
    function pick(ids, additive = false) {
      if (!additive) selected.clear();
      for (const p of ids) if (items.has(p)) selected.add(p);
      updateSelection();
    }
    function selectTo(id, additive = false) {
      const all = visibleNodes().map((n) => n.dataset.id);
      const a = all.indexOf(anchor),
        z = all.indexOf(id);
      if (a < 0 || z < 0) {
        anchor = id;
        pick([id], additive);
      } else pick(all.slice(Math.min(a, z), Math.max(a, z) + 1), additive);
      cursor = id;
    }
    function showLoose() {
      placement();
      const nodes = [];
      for (const [p, c] of shown) {
        const n = tile(items.get(p), true);
        const { x, y } = iconRect(p, c);
        position(n, { x, y });
        nodes.push(n);
      }
      loose.replaceChildren(...nodes);
      position(launcher, searchSpace());
      launcher.title = overflow.length ? '查看全部文件' : '搜索桌面';
    }
    function render() {
      if (!ready()) return;
      if (editing || drag) {
        redraw = true;
        return;
      }
      const hadFocus = root.contains(document.activeElement);
      redraw = false;
      indexGroups();
      const scroll = new Map(
        [...boxes.children].map((n) => [n.dataset.box, n.querySelector('.od-list').scrollTop]),
      );
      boxes.replaceChildren(...layout.boxes.map(segment));
      if (!layout.boxes.length) LiteGlass.trim();
      inspector?.repaint();
      for (const n of boxes.children) n.querySelector('.od-list').scrollTop = scroll.get(n.dataset.box) || 0;
      avoid();
      showLoose();
      updateResults();
      updateSelection();
      if (hadFocus && document.activeElement === document.body) focus();
      if (wantRename && items.has(wantRename)) {
        const id = wantRename;
        wantRename = null;
        rename(id);
      }
    }
    function updateIcons(incoming) {
      const changed = new Set();
      for (const [id, src] of Object.entries(incoming)) {
        if (!validId(id) || !validIcon(src) || icons.get(id) === src) continue;
        icons.set(id, src);
        changed.add(id);
      }
      for (const n of root.querySelectorAll('.od-item')) {
        const id = n.dataset.id;
        if (changed.has(id) && items.has(id)) n.querySelector('.od-image').replaceWith(iconFor(items.get(id)));
      }
    }
    function updateItems(list) {
      const next = new Map();
      const names = new Set();
      sharedNames.clear();
      for (const it of list)
        if (validId(it?.path) && typeof it.name === 'string') {
          next.set(it.path, it);
          if (names.has(key(it.name))) sharedNames.add(key(it.name));
          else names.add(key(it.name));
          if (validIcon(it.icon)) icons.set(it.path, it.icon);
        }
      items = next;
      loaded = true;
      for (const set of [selected, cut, copied]) for (const id of set) if (!items.has(id)) set.delete(id);
      for (const id of icons.keys()) if (!items.has(id)) icons.delete(id);
      if (!items.has(cursor)) cursor = null;
      if (!items.has(anchor)) anchor = null;
      reconcile();
    }
    function renamed(oldId, newId, replaced = false) {
      if (!validId(oldId) || !validId(newId) || oldId === newId) return;
      if (!layout) {
        earlyRenames.push([oldId, newId, replaced]);
        return;
      }
      if (drag && (drag.id === oldId || drag.paths?.includes(oldId))) finishDrag(null, true);
      if (nativeDrag?.includes(oldId)) staleNative = true;
      if (dialog) dialog.finish(false);
      if (wantRename === oldId) wantRename = null;
      if (editing?.subject === oldId) editing(false);
      if (cut.has(oldId) || (requestingCut && copied.has(oldId))) cancelCut();
      cut.delete(oldId);
      copied.delete(oldId);
      if (landing?.previous.has(oldId)) landing.previous.add(newId);
      dismiss();
      const prev = placeOf(oldId),
        cell = layout.loose[oldId];
      if (prev || cell) {
        removeFromLayout([newId]);
        if (prev) prev.items[prev.items.indexOf(oldId)] = newId;
        else {
          layout.loose[newId] = cell;
          if (layout.free[oldId]) layout.free[newId] = layout.free[oldId];
          delete layout.free[oldId];
          delete layout.loose[oldId];
        }
        delete layout.gone[oldId];
        delete layout.gone[newId];
        dirty = true;
      }
      if (!replaced && items.has(oldId) && !items.has(newId))
        items.set(newId, { ...items.get(oldId), path: newId });
      items.delete(oldId);
      icons.delete(oldId);
      if (selected.delete(oldId) && !replaced) selected.add(newId);
      if (anchor === oldId) anchor = replaced ? null : newId;
      if (cursor === oldId) cursor = replaced ? null : newId;
      reconcile();
    }
    function startLanding(where) {
      landing = { ...where, previous: new Set(items.keys()), until: Date.now() + 120000, names: new Set() };
    }
    function edit(host, value, to, finish) {
      if (editing) return;
      const input = el('input', 'od-edit');
      input.value = value;
      input.maxLength = host.tagName === 'H2' ? 80 : 255;
      input.setAttribute('aria-label', host.tagName === 'H2' ? '格子名称' : '文件名称');
      const end = (ok) => {
        if (editing !== end) return;
        editing = null;
        host.hidden = false;
        input.remove();
        const v = input.value.trim();
        if (ok && v && v !== value) finish(v);
        render();
        focus();
      };
      editing = end;
      end.subject = host.closest('.od-item')?.dataset.id;
      host.hidden = true;
      host.after(input);
      input.onblur = () => end(true);
      input.onkeydown = (e) => {
        if (e.isComposing) return;
        if (e.key === 'Enter' || e.key === 'Escape') {
          e.preventDefault();
          end(e.key === 'Enter');
        }
      };
      input.focus({ preventScroll: true });
      input.setSelectionRange(0, to);
    }
    function rename(id) {
      const it = items.get(id);
      if (!it || editing || it.sys || it.bin) return;
      const group = placeOf(id);
      if (group?.fold && !finder) toggleBox(group, 'fold');
      if (!nodeFor(id)) search('');
      if (finder && !nodeFor(id)) {
        finder.input.value = '';
        finder.group = null;
        updateResults();
      }
      const n = nodeFor(id);
      if (!n) return;
      n.scrollIntoView({ block: 'nearest' });
      anchor = cursor = id;
      pick([id]);
      const dot = it.dir ? -1 : it.name.lastIndexOf('.');
      edit(n.querySelector('.od-name'), it.name, dot > 0 ? dot : it.name.length, (name) => {
        if (items.has(id)) ask('rename', { path: id, name });
      });
    }
    function renameBox(b) {
      const n = [...boxes.children].find((n) => n.dataset.box === String(b.id));
      if (!n) return;
      closeSearch();
      n.style.zIndex = 3;
      edit(n.querySelector('.od-title'), b.name, b.name.length, (name) => {
        b.name = name;
        save();
      });
    }
    function updateResults() {
      if (!finder || editing) return;
      const { list, input, tabs, count } = finder;
      const query = key(input.value.trim());
      const previous = list.scrollTop;
      const matches = ordered(
        [...items.keys()].filter((id) => {
          const it = items.get(id),
            group = placeOf(id);
          const source = group?.name || '散放图标';
          return (
            (finder.group == null || String(finder.group) === String(group?.id)) &&
            (!query ||
              key(labelOf(it)).includes(query) ||
              key(source).includes(query) ||
              key(it.ext || '').includes(query))
          );
        }),
      );
      count.textContent = matches.length + ' 项';
      list.replaceChildren();
      if (matches.length)
        list.append(...matches.map((id) => tile(items.get(id), false, placeOf(id)?.name || '散放图标')));
      else list.append(el('div', 'od-empty', query ? '没有匹配的文件' : '这里还没有文件'));
      list.scrollTop = previous;
      function filter(label, id) {
        const item = button(
          label,
          null,
          () => {
            finder.group = id;
            finder.list.scrollTop = 0;
            pick([]);
            updateResults();
            finder.input.focus();
          },
          'od-filter',
        );
        item.setAttribute('aria-pressed', String(id === finder.group));
        return item;
      }
      tabs.replaceChildren(filter('全部', null));
      for (const b of layout.boxes) {
        const tab = filter(b.name, b.id);
        tab.oncontextmenu = (e) => {
          e.preventDefault();
          e.stopPropagation();
          boxMenu(b, localEvent(e));
        };
        tabs.append(tab);
      }
      if (finder.group != null && box(finder.group)) {
        tabs.append(button('格子设置', 'more', (e) => boxMenu(box(finder.group), localEvent(e)), 'od-icon'));
      }
      tabs.hidden = !layout.boxes.length;
      updateSelection();
    }
    function toggleSearch() {
      if (finder) closeSearch();
      else search();
    }
    function closeSearch() {
      if (!finder) return;
      panels.remove(finder.node);
      finder = null;
      launcher.setAttribute('aria-expanded', 'false');
      cursor = anchor = null;
      pick([]);
      focus();
    }
    function search(value = '') {
      if (!ready()) return;
      dismiss();
      cursor = anchor = null;
      pick([]);
      if (!finder) {
        const node = div('od-find'),
          head = div('od-find-head'),
          input = el('input', 'od-query');
        const list = div('od-find-list'),
          count = el('small', 'od-count'),
          tabs = div('od-tabs');
        input.type = 'search';
        input.autocomplete = 'off';
        input.setAttribute('aria-label', '搜索桌面');
        input.placeholder = '搜索文件、文件夹或格子';
        head.append(glyph('search'), input, count, button('关闭搜索', 'close', closeSearch, 'od-icon'));
        node.append(head, tabs, list);
        overlays.append(node);
        panels.add(node);
        finder = { node, input, list, tabs, count, group: null };
        launcher.setAttribute('aria-expanded', 'true');
        input.oninput = () => {
          list.scrollTop = 0;
          pick([]);
          updateResults();
        };
        input.onkeydown = (e) => {
          if (e.isComposing) return;
          if (e.key === 'Escape') {
            e.preventDefault();
            closeSearch();
          }
          if (['ArrowDown', 'Enter'].includes(e.key)) {
            e.preventDefault();
            const first = list.querySelector('.od-item')?.dataset.id;
            if (!first) return;
            if (e.key === 'Enter') ask('open', { paths: [first] });
            else {
              anchor = cursor = first;
              pick([first]);
              focus();
            }
          }
        };
      }
      finder.group = null;
      finder.input.value = value;
      finder.input.focus();
      if (!value) finder.input.select();
      else finder.input.setSelectionRange(value.length, value.length);
      updateResults();
    }
    const menus = [];
    let menuTimer;
    function cancelHover() {
      clearTimeout(menuTimer);
    }
    function closeMenus(keep) {
      cancelHover();
      while (menus.length > keep) {
        const { node, owner } = menus.pop();
        owner?.setAttribute('aria-expanded', 'false');
        panels.remove(node);
      }
    }
    function refresh() {
      ask('list');
      toast('桌面已刷新');
    }
    function dismiss() {
      closeMenus(0);
    }
    function backMenu() {
      const owner = menus.at(-1).owner;
      closeMenus(menus.length - 1);
      if (owner) owner.focus({ preventScroll: true });
      else focus();
    }
    function confirm(text, action, done) {
      dismiss();
      if (dialog) return;
      const shade = div('od-modal'),
        panel = div('od-prompt');
      const finish = (ok) => {
        if (!dialog) return;
        dialog = null;
        panels.remove(panel);
        shade.remove();
        focus();
        done(ok);
      };
      const cancel = button('取消', null, () => finish(false));
      const approve = button(action, null, () => finish(true), 'od-btn od-danger');
      dialog = { shade, cancel, finish };
      // Windows above the desktop can hide the prompt, so pressing anywhere else dismisses it.
      shade.addEventListener('pointerdown', (e) => {
        if (e.target !== shade) return;
        e.stopPropagation();
        finish(false);
      });
      const buttons = div('od-actions');
      buttons.append(cancel, approve);
      panel.setAttribute('role', 'alertdialog');
      panel.setAttribute('aria-modal', 'true');
      panel.append(el('b', '', text), buttons);
      shade.append(panel);
      overlays.append(shade);
      panels.add(panel);
      cancel.focus();
    }
    function showMenu(pos, entries, owner = null) {
      if (!owner) dismiss();
      const node = div('od-menu');
      const level = menus.length;
      menus.push({ node, owner });
      node.setAttribute('role', 'menu');
      if (owner) node.setAttribute('aria-label', owner.getAttribute('aria-label'));
      for (const item of entries) {
        if (!item || item.nodeType) {
          node.append(item || el('hr'));
          continue;
        }
        const [label, icon, action, tip] = item;
        const branch = tip === '>';
        const reveal = () => {
          cancelHover();
          if (menus[level + 1]?.owner === btn) return;
          closeMenus(level + 1);
          if (branch) {
            btn.setAttribute('aria-expanded', 'true');
            showMenu(pos, action(), btn);
          }
        };
        const btn = button(label, icon, (e) => {
          if (branch) {
            reveal();
            if (!e.detail) menus[level + 1].node.querySelector('button')?.focus();
          } else {
            dismiss();
            action();
          }
        }, 'od-command');
        btn.removeAttribute('title');
        btn.setAttribute('role', 'menuitem');
        if (branch) {
          btn.setAttribute('aria-haspopup', 'menu');
          btn.setAttribute('aria-expanded', 'false');
          btn.append(glyph('next'));
        } else if (tip) btn.append(el('small', '', tip));
        btn.onpointerenter = (e) => {
          cancelHover();
          if (e.pointerType === 'touch' || e.buttons) return;
          // Leave time to move diagonally into the open flyout.
          if (branch || menus[level + 1]) menuTimer = setTimeout(reveal, menus[level + 1] ? 240 : 155);
        };
        btn.onpointerleave = cancelHover;
        node.append(btn);
      }
      node.onscroll = () => {
        if (node.isConnected && menus[level + 1]) closeMenus(level + 1);
      };
      overlays.append(node);
      panels.add(node);
      let { x, y } = pos;
      if (owner) {
        const parent = menus[level - 1].node;
        const right = parent.offsetLeft + parent.offsetWidth;
        const left = parent.offsetLeft - node.offsetWidth;
        const fitsRight = right + node.offsetWidth <= area.w - 5;
        const openLeft = left >= 5 && (!fitsRight || parent.classList.contains('od-left'));
        node.classList.toggle('od-left', openLeft);
        x = openLeft ? left : right;
        y = owner.getBoundingClientRect().top - area.y - node.firstElementChild.offsetTop;
      }
      position(node, {
        x: clamp(x, 5, area.w - node.offsetWidth - 5),
        y: clamp(y, 5, area.h - node.offsetHeight - 5),
      });
      if (!owner) focus();
    }
    function toggleBox(b, field) {
      b[field] = !b[field];
      save();
      render();
    }
    function customize(b) {
      dismiss();
      inspector = LiteBoxPopup.open({
        host: overlays,
        panels,
        b,
        area,
        current: () => prefs.style,
        getNode: () => [...boxes.children].find((n) => n.dataset.box === String(b.id)),
        onPreview: (r) => avoid(b, r),
        finish(changed) {
          inspector = null;
          if (changed) save();
          render();
          focus();
        },
      });
    }
    function boxMenu(b, pos) {
      showMenu(pos, boxCommands(b));
    }
    function boxCommands(b) {
      const sort = (by) => () => {
        ordered(b.items, by);
        save();
        render();
      };
      const sortMenu = () => [
        ['按名称排序', 'file', sort('name')],
        ['按类型排序', 'stack', sort('type')],
        ['按修改时间排序', 'sort', sort('time'), '最新在前'],
        ['按大小排序', 'sort', sort('size'), '最大在前'],
      ];
      const dissolve = () => {
        const ids = [...b.items];
        layout.boxes = layout.boxes.filter((g) => g !== b);
        indexGroups();
        assign(ids);
        if (finder) finder.group = null;
        save();
        render();
      };
      return [
        ['大小与外观', 'sliders', () => customize(b)],
        ['重命名格子', 'edit', () => renameBox(b)],
        [b.big ? '切换为列表' : '切换为大图标', b.big ? 'list' : 'grid', () => toggleBox(b, 'big')],
        [b.fold ? '展开格子' : '收起格子', b.fold ? 'next' : 'down', () => toggleBox(b, 'fold')],
        [b.lock ? '解除锁定' : '锁定位置', b.lock ? 'unlock' : 'lock', () => toggleBox(b, 'lock')],
        ['排序方式', 'sort', sortMenu, '>'],
        null,
        [
          '解散格子',
          'restore',
          () =>
            confirm('解散“' + b.name + '”，将图标放回桌面？', '解散格子', (ok) => {
              if (ok) dissolve();
            }),
        ],
      ];
    }
    function weatherMenu() {
      const entries = [];
      for (const [field, title, values] of [
        [
          'season',
          '季节',
          [
            ['auto', '自动'],
            ['spring', '春'],
            ['summer', '夏'],
            ['autumn', '秋'],
            ['winter', '冬'],
          ],
        ],
        [
          'mode',
          '天气',
          [
            ['theme', '跟随壁纸'],
            ['auto', '自动'],
            ['live', '实时'],
            ['clear', '晴'],
            ['cloud', '多云'],
            ['rain', '雨'],
            ['storm', '雷雨'],
            ['snow', '雪'],
            ['fog', '雾'],
          ],
        ],
        [
          'time',
          '时段',
          [
            ['scene', '跟随壁纸'],
            ['clock', '本地时间'],
            ['dawn', '清晨'],
            ['day', '白天'],
            ['sunset', '黄昏'],
            ['night', '夜晚'],
          ],
        ],
      ]) {
        const options = div('od-weather');
        options.append(el('small', '', title));
        for (const [v, label] of values) {
          const choice = button(
            label,
            null,
            () => {
              dismiss();
              ask('weather', { [field]: v });
            },
            'od-choice',
          );
          choice.setAttribute('aria-pressed', String(v === (weather[field] || values[0][0])));
          options.append(choice);
        }
        entries.push(options);
      }
      entries.push(null, ['天气设置', 'sun', () => ask('panel', { page: 'weather' })]);
      return entries;
    }
    function createBox(pos) {
      if (layout.boxes.length >= 256) return toast('格子已满，请先解散不再使用的格子。');
      const r = rect({ ...pos, w: prefs.width, h: prefs.height });
      const b = group('新格子', r, false, []);
      save();
      render();
      renameBox(b);
    }
    function sortDesktop(by) {
      let ids = [...items.keys()].filter((id) => !placeOf(id));
      if (by) ordered(ids, by);
      else ids.sort((x, y) => layout.loose[x][0] - layout.loose[y][0] || layout.loose[x][1] - layout.loose[y][1]);
      removeFromLayout(ids);
      assign(ids);
      save();
      render();
    }
    function desktopMenu(pos, b) {
      const at = b ? { box: b.id } : { cell: cell(pos) };
      const make = (kind) => () => {
        startLanding(at);
        ask('new', { kind });
      };
      const create = () => [
        ['文件夹', 'folder', make('folder')],
        ['文本文档', 'file', make('txt')],
        ['Word 文档', 'file', make('docx')],
        ['Excel 工作表', 'file', make('xlsx')],
      ];
      const sort = () => [
        ['整齐排列', 'grid', () => sortDesktop()],
        ['按名称排序', 'file', () => sortDesktop('name')],
        ['按类型排序', 'stack', () => sortDesktop('type')],
        ['按修改时间排序', 'sort', () => sortDesktop('time')],
        ['按大小排序', 'sort', () => sortDesktop('size')],
      ];
      showMenu(pos, [
        ['新建', 'add', create, '>'],
        ['粘贴', 'paste', () => paste(at), 'Ctrl+V'],
        ['刷新', 'refresh', refresh, 'F5'],
        ['搜索桌面', 'search', () => search(), 'Ctrl+F'],
        null,
        ...(b
          ? [
              ['大小与外观', 'sliders', () => customize(b)],
              ['格子设置', 'grid', () => boxCommands(b), '>'],
            ]
          : [
              ['新建格子', 'grid', () => createBox(pos)],
              ['整理散放图标', 'sort', sort, '>'],
              ['桌面布局', 'stack', layoutMenu, '>'],
            ]),
        null,
        ['季节、天气与时段', 'sun', weatherMenu, '>'],
        ['壁纸设置', 'wall', () => ask('panel')],
        ['显示设置', 'monitor', () => ask('settings', { page: 'display' })],
        ['恢复系统图标', 'restore', () => ask('disable')],
      ]);
    }

    function layoutMenu() {
      return [
        [
          '导入布局…',
          'folder',
          () =>
            confirm('导入的布局会替换现在的格子和图标位置，文件不受影响。', '选择文件', (ok) => {
              if (ok) ask('importLayout');
            }),
        ],
        ['导出布局…', 'file', () => ask('exportLayout')],
      ];
    }

    function clearTarget() {
      if (!markTarget) return;
      markTarget.item?.classList.remove('od-target');
      markTarget.marker?.remove();
      markTarget = null;
    }
    function destination(x, y, ids = [], grab) {
      const p = local(x, y);
      if (!contains(area, x, y)) return null;
      const e = document.elementFromPoint(x, y);
      if (!e || !root.contains(e) || e.closest('.od-menu,.od-modal,.od-launcher')) return null;
      const item = e.closest('.od-item'),
        it = items.get(item?.dataset.id);
      if (it && !ids.includes(it.path) && (it.bin || (it.dir && !it.sys))) return { into: it, node: item };
      if (e.closest('.od-find')) return null;
      const group = e.closest('.od-box');
      const b = group && box(group.dataset.box);
      if (!b) {
        if (
          !prefs.align_icons &&
          grab &&
          area.w >= CW &&
          area.h >= CH &&
          (ids.length === 1 || ids.every((id) => shown.has(id)))
        ) {
          const at = {
            x: clamp(Math.round(p.x - grab.x), 0, area.w - CW),
            y: clamp(Math.round(p.y - grab.y), 0, area.h - CH),
            w: CW,
            h: CH,
          };
          const near = cell({ x: at.x + CW / 2, y: at.y + CH / 2 });
          if (!reserved().some((r) => hit(at, r))) return { cell: near, at };
        }
        return { cell: cell(p) };
      }
      const displayed = [...group.querySelectorAll('.od-item')].filter((n) => !ids.includes(n.dataset.id));
      const before = displayed.find((n) => {
        const r = n.getBoundingClientRect();
        return b.big ? y < r.top || (y < r.bottom && x < r.left + r.width / 2) : y < r.top + r.height / 2;
      });
      return { box: b.id, before: before?.dataset.id, node: group, next: before, last: displayed.at(-1) };
    }
    function highlight(target) {
      clearTarget();
      if (!target) return;
      const n = target.node;
      n?.classList.add('od-target');
      markTarget = { item: n };
      const slot = target.at || (target.cell ? gridCell(target.cell) : null);
      if (slot) {
        const marker = div('od-slot');
        position(marker, slot);
        overlays.append(marker);
        markTarget.marker = marker;
      } else if (target.box != null && (target.next || target.last)) {
        const marker = div('od-insert');
        const list = n.querySelector('.od-list').getBoundingClientRect();
        const q = (target.next || target.last).getBoundingClientRect();
        const big = box(target.box).big;
        const pos = big
          ? {
              x: (target.next ? q.left : q.right) - area.x - 1,
              y: Math.max(list.top, q.top) - area.y,
              w: 3,
              h: Math.min(list.bottom, q.bottom) - Math.max(list.top, q.top),
            }
          : { x: q.left - area.x, y: (target.next ? q.top : q.bottom) - area.y - 1, w: q.width, h: 3 };
        if (pos.h > 0 && pos.y + area.y >= list.top - 2 && pos.y + area.y < list.bottom) {
          position(marker, pos);
          overlays.append(marker);
          markTarget.marker = marker;
        }
      }
    }
    function place(ids, where) {
      if (!where || !ids.length) return;
      ids = ids.filter((id) => items.has(id));
      if (where.into) {
        const to = where.into;
        if (ids.includes(to.path) || !items.has(to.path)) return;
        const paths = ids.filter((id) => !items.get(id).sys && !items.get(id).bin);
        if (!paths.length) return;
        const put = (ok) => {
          const active = chosen();
          if (ok && items.has(to.path) && paths.every((p) => active.includes(p))) {
            ask('into', { paths, to: to.path, effect: where.copy && !to.bin ? 'copy' : 'move' });
          }
        };
        // The app asks in a system window in front of everything. A prompt drawn here can be covered.
        if (to.bin) put(true);
        else if (paths.length > 1) {
          const op = where.copy ? '复制' : '移动';
          confirm('将选中的 ' + paths.length + ' 项' + op + '到“' + labelOf(to) + '”？', op, put);
        } else put(true);
        return;
      }
      if (where.at) {
        const first = iconRect(ids[0]);
        const coords = ids.map((id) => {
          const prev = iconRect(id);
          const x = where.at.x + (prev && first ? prev.x - first.x : 0);
          const y = where.at.y + (prev && first ? prev.y - first.y : 0);
          return [clamp(x, 0, area.w - CW), clamp(y, 0, area.h - CH)];
        });
        const left = vacated(ids);
        removeFromLayout(ids);
        ids.forEach((id, i) => {
          const [x, y] = coords[i];
          layout.loose[id] = cell({ x: x + CW / 2, y: y + CH / 2 });
          layout.free[id] = [x, y];
        });
        closeGaps(left);
        if (finder) closeSearch();
        save();
        render();
        pick(ids);
        return;
      }
      const start = shown.get(ids[0]);
      const relative = new Map();
      if (start && where.cell) {
        for (const id of ids) {
          const old = shown.get(id);
          if (old) relative.set(id, [where.cell[0] + old[0] - start[0], where.cell[1] + old[1] - start[1]]);
        }
      }
      // Inserting a single icon pushes only the contiguous occupied cells.
      // Never collapse a deliberate gap or modify unrelated groups.
      if (where.cell && ids.length === 1) {
        const order = [...grid().keys()];
        const index = order.indexOf(String(where.cell));
        const occupied = new Map([...shown].filter(([p]) => p !== ids[0]).map(([p, v]) => [String(v), p]));
        let end = index;
        while (index >= 0 && occupied.has(order[end])) end++;
        if (index >= 0 && end < order.length) {
          while (end > index) {
            const id = occupied.get(order[end - 1]);
            layout.loose[id] = order[end].split(',').map(Number);
            delete layout.free[id];
            end--;
          }
        }
      }
      const left = vacated(ids);
      removeFromLayout(ids);
      assign(ids, where, relative);
      closeGaps(left);
      if (finder) closeSearch();
      save();
      render();
      pick(ids);
    }
    function external(data) {
      const { type, x, y, token } = data;
      if (type === 'leave') {
        clearTarget();
        return;
      }
      if (!['enter', 'over', 'drop'].includes(type)) return;
      const paths = nativeDrag || [];
      const target = ready() && !editing && !dialog ? destination(x, y, paths) : null;
      if (type !== 'drop') {
        highlight(target?.into?.bin && !paths.length ? null : target);
        return;
      }
      clearTarget();
      if (token == null || token === dropped) return;
      dropped = token;
      if (!target || paths.length || target.into?.bin || staleNative) {
        ask('drop', { token, cancel: true });
        if (paths.length && target && !staleNative) place(paths, target);
        else if (target?.into?.bin) toast('请在文件所在位置删除。');
        return;
      }
      if (!target.into) startLanding({ cell: target.cell, box: target.box, before: target.before });
      ask('drop', { token, to: target.into?.path || '', effect: 'copy' });
    }
    function paste(target = {}) {
      if (!target.to) startLanding(target);
      ask('paste', { to: target.to || '' });
    }
    function cancelCut() {
      if (cut.size || requestingCut) ask('cancelCut');
    }
    function buttonDown(e) {
      if (dialog || e.target.closest('.od-menu,.bx-editor,input')) return;
      if (inspector) {
        inspector.close(true);
        return;
      }
      dismiss();
      if (finder && !e.target.closest('.od-find,.od-launcher')) closeSearch();
      if (!ready() || drag || nativeDrag || editing || e.isPrimary === false) return;
      lastPress = Date.now();
      if (!document.hasFocus()) ask('focus');
      if (e.target.closest('button')) return;
      focus();
      if (e.button !== 0) return;
      const id = e.target.closest('.od-item')?.dataset.id;
      const group = e.target.closest('.od-box');
      const b = group && box(group.dataset.box);
      const pos = localEvent(e);
      const start = { pos, clientX: e.clientX, clientY: e.clientY, pointer: e.pointerId };
      if (id) {
        const was = selected.has(id);
        if (e.shiftKey && anchor) selectTo(id, e.ctrlKey);
        else if (e.ctrlKey) {
          if (was) selected.delete(id);
          else selected.add(id);
          anchor = cursor = id;
          updateSelection();
        } else {
          if (!was) pick([id]);
          anchor = cursor = id;
        }
        const old = iconRect(id);
        drag = {
          ...start,
          kind: 'items',
          grab: old && !finder ? { x: pos.x - old.x, y: pos.y - old.y } : { x: CW / 2, y: CH / 2 },
          id,
          restore: was && e.ctrlKey,
          collapse: was && !e.ctrlKey && !e.shiftKey,
        };
      } else {
        const list = e.target.closest('.od-list,.od-find-list');
        if (
          list &&
          list.scrollHeight > list.clientHeight &&
          e.clientX - list.getBoundingClientRect().left >= list.clientWidth
        )
          return;
        const edge = e.target.closest('.bx-edge')?.dataset.edge || '';
        const shiftBand = list && (e.shiftKey || e.ctrlKey);
        if (b && !shiftBand && !b.lock) {
          if (!edge && !e.target.closest('.od-head')) pick([]);
          // Capture on the pressed node right away. A fast first movement
          // can pass outside the handle before the next renderer event.
          const owner = e.target;
          owner.setPointerCapture(e.pointerId);
          drag = {
            ...start,
            kind: 'box',
            b,
            group,
            edge,
            owner,
            r: rect(b),
            guides: LiteBoxes.targets(area, layout.boxes.filter((g) => g !== b).map(rect)),
          };
          return;
        }
        if ((b?.lock && e.target.closest('.od-head')) || (finder && !list)) return;
        const keep = e.ctrlKey ? new Set(selected) : new Set();
        if (!e.ctrlKey) {
          anchor = cursor = null;
          pick([]);
        }
        drag = { ...start, kind: 'band', list: list || loose, keep };
      }
    }
    function moveBox(d, e) {
      const snap = (prefs.snap || e.shiftKey) && !e.altKey;
      const r = LiteBoxes.drag(
        d.r,
        area,
        d.edge,
        e.clientX - d.clientX,
        e.clientY - d.clientY,
        snap ? d.guides : null,
      );
      d.next = r;
      position(d.group, r);
      if (d.edge) LiteGlass.paint(d.group, r, d.b.style || prefs.style);
      d.badge.textContent = d.edge
        ? `${Math.round(r.w)} × ${Math.round(r.h)}`
        : `${Math.round(r.x)}, ${Math.round(r.y)}`;
      const x = clamp(e.clientX - area.x + 16, 3, area.w - d.badge.offsetWidth - 6);
      const y = e.clientY - area.y;
      position(d.badge, { x, y: clamp(y + 42 < area.h ? y + 15 : y - 38, 2, area.h - 26) });
      avoid(d.b, r);
    }
    function band(d, x, y) {
      const viewport = d.list === loose ? root.getBoundingClientRect() : d.list.getBoundingClientRect();
      const left = Math.max(viewport.left, Math.min(d.clientX, x)),
        top = Math.max(viewport.top, Math.min(d.clientY, y));
      const right = Math.min(viewport.right, Math.max(d.clientX, x)),
        bottom = Math.min(viewport.bottom, Math.max(d.clientY, y));
      position(d.band, {
        x: left - area.x,
        y: top - area.y,
        w: Math.max(0, right - left),
        h: Math.max(0, bottom - top),
      });
      selected = new Set(d.keep);
      for (const n of d.list.querySelectorAll('.od-item')) {
        const q = n.getBoundingClientRect();
        if (q.left < right && q.right > left && q.top < bottom && q.bottom > top) {
          selected.add(n.dataset.id);
          cursor = n.dataset.id;
        }
      }
      updateSelection();
    }
    function nativeStart() {
      if (!drag?.actual || drag.kind !== 'items' || !drag.tracking) return;
      const active = new Set(chosen());
      const paths = drag.paths.filter((p) => active.has(p) && !items.get(p).sys && !items.get(p).bin);
      finishDrag(null, true);
      if (!paths.length) return;
      if (paths.length > 512) return toast('一次最多拖出 512 项。');
      staleNative = false;
      nativeDrag = paths;
      ask('drag', { paths });
    }
    function moved(e) {
      const d = drag;
      if (!d || d.pointer !== e.pointerId) return;
      if (!(e.buttons & 1)) return finishDrag(null, d.kind !== 'box');
      const dx = e.clientX - d.clientX,
        dy = e.clientY - d.clientY;
      if (!d.actual) {
        if (Math.hypot(dx, dy) < (d.edge ? 1 : d.kind === 'items' ? 6 : 3)) return;
        d.actual = true;
        if (!d.owner && !root.hasPointerCapture(e.pointerId)) root.setPointerCapture(e.pointerId);
        if (d.kind === 'items') {
          if (!selected.has(d.id)) pick([d.id], d.restore);
          d.paths = [d.id, ...chosen().filter((id) => id !== d.id)];
          d.ghost = div('od-ghost');
          const it = items.get(d.id);
          if (!it) return finishDrag(null, true);
          d.ghost.append(iconFor(it), el('span', '', d.paths.length === 1 ? it.name : d.paths.length + ' 项'));
          overlays.append(d.ghost);
          d.tracking = d.paths.some((p) => !items.get(p).sys && !items.get(p).bin);
          if (d.tracking) ask('tracking', { active: true });
        } else if (d.kind === 'box') {
          d.group.style.zIndex = 6;
          d.group.classList.add('bx-dragging');
          d.badge = div('bx-readout');
          overlays.append(d.badge);
          root.style.cursor = d.edge ? d.edge + '-resize' : 'grabbing';
        } else {
          d.band = div('od-band');
          overlays.append(d.band);
        }
      }
      if (d.kind === 'items') {
        if (d.tracking && (e.altKey || !contains(area, e.clientX, e.clientY))) return nativeStart();
        const { x, y } = localEvent(e);
        position(d.ghost, { x: x + 12, y: y + 14 });
        const target = destination(e.clientX, e.clientY, d.paths, d.grab);
        d.ghost.dataset.hint = target?.into
          ? target.into.bin
            ? '移到回收站'
            : (e.ctrlKey ? '复制到 ' : '移到 ') + labelOf(target.into)
          : '';
        highlight(target);
        const list = target?.node?.closest('.od-box')?.querySelector('.od-list');
        if (list) {
          const r = list.getBoundingClientRect();
          if (e.clientY > r.bottom - 16) list.scrollTop += 10;
          else if (e.clientY < r.top + 16) list.scrollTop -= 10;
        }
      } else if (d.kind === 'box') moveBox(d, e);
      else band(d, e.clientX, e.clientY);
    }
    function finishDrag(e, cancel = false) {
      const d = drag;
      if (!d || (e && e.pointerId !== d.pointer)) return;
      drag = null;
      const owner = d.owner || root;
      if (owner.hasPointerCapture?.(d.pointer)) owner.releasePointerCapture(d.pointer);
      if (d.kind === 'items') {
        if (d.actual) {
          if (d.tracking) ask('tracking', { active: false });
          d.ghost?.remove();
          clearTarget();
          if (!cancel && e) {
            const where = destination(e.clientX, e.clientY, d.paths, d.grab);
            if (where) place(d.paths, { ...where, copy: e.ctrlKey });
          }
        } else if (!cancel && d.collapse) pick([d.id]);
      } else if (d.kind === 'box' && d.actual) {
        if (!cancel && e) moveBox(d, e);
        d.badge.remove();
        root.style.removeProperty('cursor');
        if (!cancel && d.next) {
          const { x, y, w, h } = d.next;
          Object.assign(d.b, { x, y });
          if (d.edge) {
            if (/[ew]/.test(d.edge)) d.b.w = w;
            if (/[ns]/.test(d.edge) && !d.b.fold) d.b.h = h;
          }
          layout.boxes = [...layout.boxes.filter((b) => b !== d.b), d.b];
          save();
        }
        render();
      } else if (d.kind === 'band') {
        d.band?.remove();
        if (cancel) pick(d.keep);
        else if (d.actual && cursor) anchor = cursor;
      }
      if (redraw) render();
    }

    function contextMenu(e) {
      if (e.target.closest('input,.bx-editor')) return;
      e.preventDefault();
      if (!ready() || dialog || editing || e.target.closest('.od-menu')) return;
      if (drag) finishDrag(null, true);
      dismiss();
      const item = e.target.closest('.od-item');
      if (item) {
        const id = item.dataset.id;
        if (!selected.has(id)) pick([id]);
        anchor = cursor = id;
        return ask('menu', { paths: chosen() });
      }
      if (finder) return;
      const b = box(e.target.closest('.od-box')?.dataset.box);
      const point = localEvent(e);
      if (b && e.target.closest('.od-head,.bx-edge')) boxMenu(b, point);
      else desktopMenu(point, b);
    }
    function doubleClick(e) {
      if (!ready() || editing || dialog || inspector || e.target.closest('button,input,.od-menu')) return;
      if (e.target.closest('.bx-edge')) return;
      const id = e.target.closest('.od-item')?.dataset.id;
      if (id && items.has(id)) return ask('open', { paths: [id] });
      const b = box(e.target.closest('.od-box')?.dataset.box);
      if (!b || !e.target.closest('.od-head')) return;
      if (e.target.closest('.od-title')) renameBox(b);
      else toggleBox(b, 'fold');
    }
    function navigate(key, shift) {
      const all = visibleNodes();
      if (!all.length) return;
      const point = (n) => {
        const q = n.getBoundingClientRect();
        return { x: q.left + q.width / 2, y: q.top + q.height / 2 };
      };
      const origin = all.find((n) => n.dataset.id === cursor);
      let choice = key === 'End' ? all.at(-1) : all[0];
      if (origin && key.startsWith('Arrow')) {
        const { x, y } = point(origin);
        const [dx, dy] = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[key];
        let best = Infinity;
        choice = origin;
        for (const n of all) {
          if (n === origin) continue;
          const q = point(n);
          const next = (q.x - x) * dx + (q.y - y) * dy,
            side = Math.abs((q.x - x) * dy - (q.y - y) * dx);
          const distance = next + side * 3;
          if (next > 4 && distance < best) {
            best = distance;
            choice = n;
          }
        }
      }
      const id = choice.dataset.id;
      choice.scrollIntoView({ block: 'nearest' });
      if (shift) selectTo(id);
      else {
        anchor = cursor = id;
        pick([id]);
      }
    }
    function shortcut(e) {
      const k = e.key;
      if (inspector) {
        if (e.key === 'Escape' && !e.isComposing) inspector.close(false);
        return;
      }
      if (!ready() || e.isComposing || (e.target.closest('input') && e.target !== finder?.input)) return;
      const run = (fn) => {
        e.preventDefault();
        e.stopPropagation();
        fn();
      };
      if (e.ctrlKey && !e.altKey && /^f$/i.test(k) && !dialog && !menus.length && !editing && !drag && !nativeDrag)
        return run(() => {
          if (!e.repeat) toggleSearch();
        });
      if (e.target === finder?.input) return;
      if (dialog) {
        if (k === 'Escape') return run(() => dialog.finish(false));
        if (k === 'Tab')
          return run(() => {
            const buttons = [...dialog.shade.querySelectorAll('button')];
            buttons[(buttons.indexOf(document.activeElement) + 1) % buttons.length]?.focus();
          });
        return;
      }
      if (k === 'Escape')
        return run(() => {
          if (menus.length) backMenu();
          else if (drag) finishDrag(null, true);
          else if (finder) closeSearch();
          else {
            pick([]);
            anchor = cursor = null;
          }
        });
      if (menus.length) {
        const active = document.activeElement;
        const level = menus.findIndex(({ node }) => node.contains(active));
        const current = level < 0 ? menus.length - 1 : level;
        if (k === 'ArrowLeft' && menus.length > 1) return run(backMenu);
        if (k === 'ArrowRight' && active?.matches('.od-command[aria-haspopup]'))
          return run(() => active.click());
        if (k === 'ArrowDown' || k === 'ArrowUp' || k === 'Tab')
          return run(() => {
            closeMenus(current + 1);
            const buttons = [...menus[current].node.querySelectorAll('button')];
            const i = buttons.indexOf(active);
            const up = k === 'ArrowUp' || (k === 'Tab' && e.shiftKey);
            const start = i < 0 && up ? 0 : i;
            buttons[(start + (up ? -1 : 1) + buttons.length) % buttons.length]?.focus();
          });
        return;
      }
      if (editing || drag || nativeDrag) return;
      if (k === 'F5') return run(refresh);
      if (k === 'F3') return run(() => search());
      if ((k === 'Enter' || k === ' ') && e.target.closest('button')) return;
      const paths = chosen(),
        only = paths.length === 1 ? items.get(paths[0]) : null;
      const mutable = paths.filter((id) => !items.get(id).sys && !items.get(id).bin);
      if (e.ctrlKey && !e.altKey) {
        if (/^a$/i.test(k))
          return run(() => {
            const ids = visibleNodes()
              .filter(exposed)
              .map((n) => n.dataset.id);
            pick(ids);
            anchor = ids[0];
            cursor = ids.at(-1);
            if (ids.length) toast('已选择 ' + ids.length + ' 项');
          });
        if (/^[cx]$/i.test(k))
          return run(() => {
            if (!mutable.length) return;
            if (mutable.length > 512) return toast('一次最多操作 512 项，请减少选择。');
            const move = /^x$/i.test(k);
            copied = new Set(mutable);
            requestingCut = move;
            ask(move ? 'cut' : 'copy', { paths: mutable });
          });
        if (/^v$/i.test(k))
          return run(() => {
            if (!e.repeat)
              paste(only?.dir && !only.sys && !only.bin && !copied.has(only.path) ? { to: only.path } : {});
          });
        return;
      }
      if (['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'].includes(k))
        return run(() => navigate(k, e.shiftKey));
      if (k === 'ContextMenu' || (k === 'F10' && e.shiftKey))
        return run(() => {
          if (paths.length) ask('menu', { paths });
          else desktopMenu({ x: area.w / 2, y: area.h / 2 });
        });
      if (k === 'F2' && only) return run(() => rename(only.path));
      if (k === 'Enter' && paths.length && !e.repeat)
        return run(() => {
          if (e.altKey) ask('properties', { paths });
          else if (paths.length > 12) toast('一次最多打开 12 项。');
          else if (paths.length > 5)
            confirm('打开所选的 ' + paths.length + ' 项？', '全部打开', (ok) => {
              if (ok) ask('open', { paths });
            });
          else ask('open', { paths });
        });
      if (k === 'Delete')
        return run(() => {
          if (e.repeat || !mutable.length) return;
          ask('delete', { paths: mutable });
        });
      if (!e.ctrlKey && !e.altKey && !e.metaKey && k.length === 1 && k.trim()) return run(() => search(k));
    }
    function receive(msg) {
      if (!msg || typeof msg !== 'object') return;
      if (msg.area) {
        inspector?.close(false);
        if (drag) finishDrag(null, true);
        dismiss();
        setArea(msg.area);
        render();
      }
      if (msg.weather) changeWeather(msg.weather);
      let settingsChanged = false;
      if (typeof msg.badge === 'boolean' && msg.badge !== badgeVisible) {
        badgeVisible = msg.badge;
        settingsChanged = true;
      }
      if (msg.groups) {
        const next = LiteBoxes.settings(msg.groups);
        if (JSON.stringify(prefs) !== JSON.stringify(next)) {
          prefs = next;
          panels.update(prefs.style);
          settingsChanged = true;
        }
      }
      if (Array.isArray(msg.followDefaults) && ready()) {
        if (inspector || drag || editing) {
          toast('请先完成当前格子的编辑');
        } else {
          const chosen = new Set(msg.followDefaults);
          let changed = false;
          for (const group of layout.boxes) {
            if (!group.style || !chosen.has(group.id)) continue;
            delete group.style;
            changed = true;
          }
          if (changed) {
            save();
            settingsChanged = true;
          }
        }
      }
      if (settingsChanged) {
        render();
        sweep();
      }
      if (msg.layoutSaved === version) {
        dirty = false;
        retries = 0;
      }
      if (msg.layoutFailed === version && retries++ < 2) {
        clearTimeout(timer);
        timer = setTimeout(flush, 2000 * retries);
      }
      if (has(msg, 'layout')) {
        inspector?.close(false);
        if (msg.imported && drag) finishDrag(null, true);
        fresh = msg.layout == null;
        layout = normalize(msg.layout);
        indexGroups();
        for (const ids of earlyRenames.splice(0)) renamed(...ids);
        if (msg.imported) {
          save();
          const { missing } = msg.imported;
          toast(missing ? '布局已导入，有 ' + missing + ' 个图标不在这个桌面上' : '布局已导入');
        }
        if (loaded) reconcile();
      }
      if (Array.isArray(msg.renamed)) renamed(...msg.renamed);
      if (Array.isArray(msg.replaced)) renamed(msg.replaced[0], msg.replaced[1], true);
      if (Array.isArray(msg.cut)) {
        requestingCut = false;
        cut = new Set(msg.cut.filter((id) => items.has(id)));
        if (cut.size) copied = new Set(cut);
        updateSelection();
      }
      if (msg.pasted) {
        requestingCut = false;
        cut.clear();
        copied.clear();
        updateSelection();
      }
      if (Array.isArray(msg.landing)) {
        if (landing) {
          landing.names = new Set(msg.landing.map(key));
          if (!landing.names.size) landing = null;
          reconcile();
        }
      }
      if (Array.isArray(msg.items)) updateItems(msg.items);
      if (msg.icons) updateIcons(msg.icons);
      if (msg.rename) {
        if (ready() && items.has(msg.rename)) rename(msg.rename);
        else wantRename = msg.rename;
      }
      if (msg.dragOutside) nativeStart();
      if (msg.drop) external(msg.drop);
      if (msg.dragEnd) {
        nativeDrag = null;
        staleNative = false;
        clearTarget();
      }
      if (msg.toast) toast(msg.toast);
    }
    function destroy() {
      inspector?.close(false);
      if (drag) finishDrag(null, true);
      flush();
      scope.abort();
      clearTimeout(timer);
      clearTimeout(toastTimer);
      clearTimeout(toneTimer);
      dismiss();
      panels.destroy();
      root.remove();
      LiteGlass.trim();
      window.LiteWallpaper?.layout?.([]);
    }
    listen(window, 'lite-scene-ready', () => {
      changeWeather();
      panels.update(prefs.style);
    });
    listen(root, 'pointerdown', buttonDown);
    listen(window, 'pointermove', moved);
    listen(window, 'pointerup', (e) => finishDrag(e));
    listen(window, 'pointercancel', (e) => finishDrag(e, true));
    listen(root, 'lostpointercapture', (e) => {
      if (drag && e.pointerId === drag.pointer && e.target === (drag.owner || root))
        finishDrag(null, drag.kind !== 'box');
    });
    listen(root, 'dblclick', doubleClick);
    listen(root, 'contextmenu', contextMenu);
    listen(
      root,
      'keydown',
      (e) => {
        if (!inspector && e.key === 'Escape' && !e.isComposing) cancelCut();
      },
      true,
    );
    listen(root, 'keydown', shortcut);
    listen(
      root,
      'scroll',
      (e) => {
        if (selected.size && e.target.matches?.('.od-list,.od-find-list')) updateSelection();
      },
      true,
    );
    listen(root, 'dragstart', (e) => e.preventDefault());
    listen(window, 'blur', () => {
      if (drag && !(drag.kind === 'box' && drag.owner.hasPointerCapture?.(drag.pointer))) finishDrag(null, true);
      if (Date.now() - lastPress > 380) dismiss();
      flush();
    });
    listen(window, 'pagehide', flush);
    listen(window, 'beforeunload', flush);
    setArea(initialArea);
    changeWeather(initialWeather);
    return { receive, destroy };
  }
  window.LiteOrganizer = {
    mount(options) {
      current?.destroy();
      current = create(options);
      options.send({ do: 'start' });
    },
    receive(msg) {
      current?.receive(msg);
    },
    destroy() {
      current?.destroy();
      current = null;
    },
  };
})();
