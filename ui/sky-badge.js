// Only display data enters the renderer. It receives no location credentials,
// file paths or network capability, including in the preview iframe.
(() => {
  'use strict';
  const cards = new Map();
  let layout = [];
  function widgets(data) {
    const names = ['weather','clock','calendar','focus','system','music','note','pet'];
    const prefs = data.widgets?.items || [];
    layout = data.placements || [];
    const ratio = window.devicePixelRatio || 1;
    const left = (work?.x || 0)/ratio, top = (work?.y || 0)/ratio;
    for (const [i,node] of cards) {
      if (!prefs[i]?.show) { node.remove(); cards.delete(i); }
    }
    for (const [i,[x,y,w,h]] of layout) {
      const key = names[i], slot = prefs[i], values = data.lines?.[key];
      if (!i || !values || !slot) continue;
      let node = cards.get(i);
      if (!node) {
        node = document.createElement('aside');
        node.className = 'lp-info-widget ' + key;
        node.append(document.createElement('b'),document.createElement('div'));
        cards.set(i,node);
        document.body.append(node);
      }
      node.firstChild.textContent = i === 6 ? '' : values.headline;
      node.lastChild.textContent = values.detail;
      Object.assign(node.style,{left:left+x+'px',top:top+y+'px',opacity:slot.opacity/100,transform:'scale('+h/64+')'});
    }
    const current = prefs[0];
    if (badge) {
      badge.style.transformOrigin='top left';
      badge.style.transform='scale('+((current?.scale||100)/100)+')';
      badge.style.opacity=String((current?.opacity||100)/100);
      badge.dataset.custom = current?.position ? 'yes':'';
    }
  }
  let badge,
    work,
    slot,
    boxes = [];
  const deg = (n) => Math.round(n) + '°';
  function fit(regions = boxes) {
    boxes = regions;
    if (!badge) return;
    const k = window.devicePixelRatio || 1;
    const left = work ? work.x / k : 0,
      top = work ? work.y / k : 0,
      right = work ? (work.x + work.width) / k : innerWidth,
      bottom = work ? (work.y + work.height) / k : innerHeight;
    const margin = Math.min(22, (right - left) * 0.03);
    const first = top + Math.min(18, (bottom - top) * 0.04);
    const size = badge.getBoundingClientRect();
    const manual = badge.dataset.custom && layout.find(([i])=>i===0);
    if (manual) {
      const [, [x,y]] = manual;
      badge.style.left=left+x+'px';
      badge.style.top=top+y+'px';
      slot={x:left+x,y:top+y,w:size.width,h:size.height};
      return;
    }
    const w = size.width,
      h = size.height;
    // Reserve the hanging ornaments on the train scenes, even without groups.
    const corner = window.LiteWallpaper?.cornerSize;
    const sorted = boxes.slice();
    if (corner) sorted.push({ x: innerWidth - corner, y: 0, w: corner, h: corner });
    sorted.sort((a, b) => b.x - a.x);
    const rows = [
      first,
      ...sorted
        .map((b) => b.y + b.h + 12)
        .filter((y) => y > first)
        .sort((a, b) => a - b),
    ];
    // Find the rightmost gap on each row. Merging blocked spans keeps a
    // tightly packed layout inexpensive while the user drags an edge.
    let next = null;
    for (const y of rows) {
      if (y + h + 6 > bottom) break;
      let x = right - w - margin;
      for (const b of sorted) {
        if (b.y < y + h + 8 && b.y + b.h > y - 8 && b.x < x + w + 8 && b.x + b.w > x - 8) x = b.x - w - 14;
      }
      if (x >= left + 8) {
        next = { x, y };
        break;
      }
    }
    const { x, y } = next || { x: Math.max(left, right - w - margin), y: first };
    badge.style.left = x + 'px';
    badge.style.top = y + 'px';
    slot = { x: x - 6, y: y - 6, w: w + 12, h: h + 12 };
  }
  function update(data, area) {
    if (data?.atmosphere) window.LiteWallpaper.atmosphere(data.atmosphere);
    if (area) work = area;
    const forecast = data?.badge,
      current = forecast?.current;
    if (!current || ![current.temperature, current.min, current.max].every(Number.isFinite)) {
      badge?.remove();
      badge = null;
      slot = null;
    } else {
      if (!badge) {
        badge = document.createElement('aside');
        badge.className = 'lp-weather-badge';
        badge.setAttribute('aria-label', '天气');
        badge.innerHTML =
          '<div class="lp-weather-temp"><i></i><strong></strong></div><div class="lp-weather-details"><b></b><span></span><small></small></div>';
        document.body.append(badge);
        document.fonts.ready.then(() => fit());
      }
      const glyph = badge.querySelector('i');
      if (glyph.dataset.kind !== (current.kind || 'cloud')) {
        glyph.dataset.kind = current.kind || 'cloud';
        glyph.innerHTML = LiteWeatherIcon(current.kind);
      }
      badge.querySelector('strong').textContent = deg(current.temperature);
      badge.querySelector('b').textContent = (forecast.place || '').split(/[,，·]/)[0];
      badge.querySelector('span').textContent = `${current.label}　${deg(current.min)} – ${deg(current.max)}`;
      const at = current.time?.match?.(/T(\d\d:\d\d)/)?.[1];
      badge.querySelector('small').textContent = [forecast.stale ? '缓存' : '', at, 'Open-Meteo']
        .filter(Boolean)
        .join(' · ');
    }
    widgets(data);
    fit();
    if (data?.weather && window.LiteBoard)
      window.LiteBoard.receive([
        {
          weather: { ...data.weather, storm: data.atmosphere?.storm ?? 0 },
          groups: data.groups,
          badge: !!badge,
        },
      ]);
  }
  window.addEventListener('resize', () => fit());
  window.LiteSky = { update, fit, space: () => slot };
})();
