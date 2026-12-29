// Shared geometry for the desktop and the wallpaper example. Coordinates are
// CSS pixels in the work area. Never write a clipped monitor projection back
// to disk unless the user moves or resizes that box.
(() => {
  'use strict';
  const head = 46,
    minWidth = 170,
    minHeight = 90;
  const clamp = (v, lo, hi) => Math.max(lo, Math.min(v, Math.max(lo, hi)));
  const limits = {
    transparency: [0, 100],
    blur: [0, 24],
    bend: [0, 100],
    radius: [0, 40],
    icon: [28, 72],
    text: [10, 18],
  };
  const defaults = Object.freeze({
    material: 'liquid',
    tint: 'auto',
    transparency: 100,
    blur: 0,
    bend: 100,
    radius: 10,
    icon: 46,
    text: 12,
    playful: true,
    count: true,
  });
  const color = (v) => typeof v === 'string' && /^#[0-9a-f]{6}$/i.test(v);
  function style(input) {
    const o = { ...defaults };
    if (!input) return o;
    if (['liquid', 'frost', 'solid'].includes(input.material)) o.material = input.material;
    if (color(input.tint)) o.tint = input.tint.toLowerCase();
    for (const [key, [low, high]] of Object.entries(limits)) {
      if (Number.isFinite(input[key])) {
        const v = clamp(input[key], low, high);
        o[key] = key === 'blur' ? Math.round(v * 10) / 10 : Math.round(v);
      }
    }
    for (const name of ['playful', 'count']) if (typeof input[name] === 'boolean') o[name] = input[name];
    return o;
  }
  function settings(input) {
    return {
      width: clamp(Math.round(Number(input?.width) || 286), minWidth, 8192),
      height: clamp(Math.round(Number(input?.height) || 236), minHeight, 8192),
      snap: input?.snap === true,
      align_icons: input?.align_icons === true,
      fill: input?.fill === true,
      style: style(input?.style),
    };
  }
  function rect(b, area) {
    const w = clamp(b.w, Math.min(minWidth, area.w), area.w);
    const h = b.fold ? Math.min(head, area.h) : clamp(b.h, Math.min(minHeight, area.h), area.h);
    return { w, h, x: clamp(b.x, 0, area.w - w), y: clamp(b.y, 0, area.h - h) };
  }
  function handles(n, fold = false) {
    for (const edge of fold ? ['e', 'w'] : ['n', 'e', 's', 'w', 'nw', 'ne', 'sw', 'se']) {
      const grip = document.createElement('i');
      grip.className = 'bx-edge' + (edge === 'se' ? ' od-grip' : '');
      grip.dataset.edge = edge;
      grip.setAttribute('aria-hidden', 'true');
      n.append(grip);
    }
  }
  function targets(area, others) {
    const axis = (start, size) => {
      const low = [0, 8],
        high = [area[size], area[size] - 8];
      for (const other of others) {
        const a = other[start],
          b = a + other[size];
        low.push(a, b + 12);
        high.push(b, a - 12);
      }
      return { low, high };
    };
    return [axis('x', 'w'), axis('y', 'h')];
  }
  function align(v, values) {
    let best = v,
      gap = 8.001;
    for (const target of values) {
      const offset = Math.abs(target - v);
      if (offset < gap) {
        best = target;
        gap = offset;
      }
    }
    return best;
  }
  function adjust(start, size, delta, limit, min, low, high, move, guides) {
    if (!move && !low && !high) return [start, size];
    const end = start + size;
    if (move) {
      let origin = start + delta;
      if (guides) {
        const a = align(origin, guides.low),
          b = align(origin + size, guides.high) - size;
        if (a !== origin && (b === origin || Math.abs(origin - a) < Math.abs(origin - b))) origin = a;
        else origin = b;
      }
      return [clamp(origin, 0, limit - size), size];
    }
    if (low) {
      const a = guides ? align(start + delta, guides.low) : start + delta;
      const left = clamp(a, 0, end - Math.min(min, end));
      return [left, end - left];
    }
    const b = guides ? align(end + delta, guides.high) : end + delta;
    return [start, clamp(b - start, Math.min(min, limit - start), limit - start)];
  }
  function drag(r, area, edge, dx, dy, snap = null) {
    const [x, w] = adjust(
      r.x,
      r.w,
      Math.round(dx),
      area.w,
      minWidth,
      edge.includes('w'),
      edge.includes('e'),
      !edge,
      snap?.[0],
    );
    const [y, h] = adjust(
      r.y,
      r.h,
      Math.round(dy),
      area.h,
      minHeight,
      edge.includes('n'),
      edge.includes('s'),
      !edge,
      snap?.[1],
    );
    return { x, y, w, h };
  }
  window.LiteBoxes = Object.freeze({
    style,
    settings,
    rect,
    targets,
    drag,
    handles,
    head,
    minWidth,
    minHeight,
    limits,
  });
})();
