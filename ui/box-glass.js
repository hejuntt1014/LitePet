// The sea-wall rounded lens. Its red and green channels are surface normals
// scaled by the curvature of a droplet. Only the wallpaper behind the content
// is sampled. File icons and text remain sharp at every DPI.
(() => {
  'use strict';
  const ns = 'http://www.w3.org/2000/svg';
  const defs = new Map();
  let svg,
    serial = 0;
  function element(tag, attrs) {
    const node = document.createElementNS(ns, tag);
    for (const [name, v] of Object.entries(attrs)) node.setAttribute(name, String(v));
    return node;
  }
  function displacement(width, height, radius) {
    // Limit the bitmap for very large or unusually wide desktops. The map
    // has a flat middle, and the browser interpolates the edge samples.
    const k = Math.max(
      2,
      Math.ceil(Math.sqrt((width * height) / 300000)),
      Math.ceil(Math.max(width, height) / 4096),
    );
    const w = Math.ceil(width / k),
      h = Math.ceil(height / k);
    const canvas = document.createElement('canvas');
    canvas.width = w;
    canvas.height = h;
    const context = canvas.getContext('2d');
    const pixels = context.createImageData(w, h);
    const dst = pixels.data;
    const band = 24;
    for (let y = 0, i = 0; y < h; y++) {
      const py = (y + 0.5) * k - height / 2;
      const qy = Math.abs(py) - height / 2 + radius;
      const my = Math.max(qy, 0);
      for (let x = 0; x < w; x++, i += 4) {
        const px = (x + 0.5) * k - width / 2;
        const qx = Math.abs(px) - width / 2 + radius;
        const mx = Math.max(qx, 0);
        const len = Math.sqrt(mx * mx + my * my);
        const inset = radius - len - Math.min(Math.max(qx, qy), 0);
        let nx = 0,
          ny = 0,
          amount = 0;
        if (inset < band) {
          const t = 1 - Math.max(inset, 0) / band;
          amount = 127 * (1 - Math.sqrt(Math.max(0, 1 - t * t)));
          if (len) {
            nx = mx / len;
            ny = my / len;
          } else if (qx > qy) nx = 1;
          else ny = 1;
        }
        dst[i] = 128 - Math.sign(px) * nx * amount;
        dst[i + 1] = 128 - Math.sign(py) * ny * amount;
        dst[i + 2] = 128;
        dst[i + 3] = 255;
      }
    }
    context.putImageData(pixels, 0, 0);
    return canvas.toDataURL();
  }
  function lens(width, height, radius, blur, bend) {
    const key = [width, height, radius, blur, bend].join('/');
    if (defs.has(key)) return defs.get(key);
    if (!svg) {
      svg = element('svg', { width: 0, height: 0, 'aria-hidden': 'true', class: 'bx-lenses' });
      svg.style.cssText = 'position:absolute;top:0;left:0;width:0;height:0;pointer-events:none';
      document.body.append(svg);
    }
    const id = 'box-lens-' + ++serial;
    const filter = element('filter', {
      id,
      x: 0,
      y: 0,
      width,
      height,
      filterUnits: 'userSpaceOnUse',
      primitiveUnits: 'userSpaceOnUse',
      'color-interpolation-filters': 'sRGB',
    });
    if (blur > 0)
      filter.append(element('feGaussianBlur', { in: 'SourceGraphic', stdDeviation: blur, result: 'soft' }));
    filter.append(
      element('feImage', {
        href: displacement(width, height, radius),
        x: 0,
        y: 0,
        width,
        height,
        preserveAspectRatio: 'none',
        result: 'offsets',
      }),
      element('feDisplacementMap', {
        in: blur > 0 ? 'soft' : 'SourceGraphic',
        in2: 'offsets',
        scale: bend,
        xChannelSelector: 'R',
        yChannelSelector: 'G',
      }),
      element('feColorMatrix', { type: 'saturate', values: 1.3 }),
    );
    svg.append(filter);
    defs.set(key, filter);
    return filter;
  }
  function trim() {
    const keep = new Set([...document.querySelectorAll('[data-bx-lens]')].map((n) => n.dataset.bxLens));
    for (const [key, filter] of defs) {
      if (keep.has(filter.id)) continue;
      filter.remove();
      defs.delete(key);
    }
    if (!defs.size) {
      svg?.remove();
      svg = null;
    }
  }
  // Coalesce rapid size/color input. A removed box never retains a live filter.
  const pending = new Map();
  let next;
  function flush() {
    next = 0;
    for (const [glass, draw] of pending) if (glass.isConnected) draw();
    pending.clear();
    trim();
  }
  function schedule(glass, draw) {
    pending.set(glass, draw);
    if (!next) next = requestAnimationFrame(flush);
  }
  function tone(weather, theme) {
    if (theme === 'abyss' || weather?.mode === 'storm' || weather?.storm > 0.5) return 'night';
    if (weather?.time === 'clock') {
      const hour = window.LPAtmosphere?.create(theme, { time: 'clock' }).sample()?.hour ?? new Date().getHours();
      return hour < 5.65 || hour >= 18.7 ? 'night' : hour < 7.2 || hour >= 16.4 ? 'dusk' : 'day';
    }
    const night =
      (!weather?.time || weather.time === 'scene') &&
      ['sea-train-night', 'star-train', 'xiaoke'].includes(theme);
    return weather?.time === 'night' || night
      ? 'night'
      : ['dawn', 'sunset'].includes(weather?.time)
        ? 'dusk'
        : 'day';
  }
  const rgb = (hex) => hex.slice(1).match(/../g).map((v) => parseInt(v, 16));
  const isDark = ([r, g, b]) => r * 0.299 + g * 0.587 + b * 0.114 < 140;
  function paint(node, rect, style) {
    const w = Math.max(1, Math.round(rect.w)),
      h = Math.max(1, Math.round(rect.h));
    const r = Math.min(style.radius, w / 2, h / 2);
    let glass = node.querySelector(':scope > .bx-glass');
    if (!glass) {
      glass = document.createElement('div');
      glass.className = 'bx-glass';
      glass.setAttribute('aria-hidden', 'true');
      node.prepend(glass);
    }
    node.classList.add('bx-surface');
    node.dataset.material = style.material;
    node.dataset.playful = String(style.playful);
    node.dataset.count = String(style.count);
    const css = node.style;
    css.setProperty('--bx-radius', r + 'px');
    css.setProperty('--bx-base', (100 - style.transparency) / 100);
    css.setProperty('--bx-icon', style.icon + 'px');
    css.setProperty('--bx-label', style.text + 'px');
    css.setProperty('--bx-small', Math.round((style.icon * 20) / 46) + 'px');
    css.setProperty('--bx-row', Math.max(style.text + 15, Math.round((style.icon * 20) / 46) + 8) + 'px');
    css.setProperty('--bx-tile', Math.max(style.text * 5 + 20, style.icon + 36) + 'px');
    if (style.tint === 'auto') {
      css.removeProperty('--bx-color');
      delete node.dataset.contrast;
    } else {
      const tint = rgb(style.tint);
      css.setProperty('--bx-color', tint.join(' '));
      node.dataset.contrast = isDark(tint) ? 'light' : 'dark';
    }
    backdrop(glass, w, h, r, style);
  }
  function backdrop(glass, w, h, r, style) {
    const fallback = style.material === 'solid' ? 'none' : `blur(${style.blur}px) saturate(1.3)`;
    const liquid = style.material === 'liquid' && style.bend > 0;
    const signature = liquid ? [w, h, r, style.blur, style.bend].join('/') : '';
    if (liquid && glass.dataset.bxKey === signature && defs.has(signature)) {
      pending.delete(glass);
      glass.style.backdropFilter = 'url(#' + glass.dataset.bxLens + ')';
      return;
    }
    if (!glass.dataset.bxLens || !liquid) glass.style.backdropFilter = fallback;
    schedule(glass, () => {
      delete glass.dataset.bxLens;
      delete glass.dataset.bxKey;
      if (!liquid || !CSS.supports('backdrop-filter', 'url(#lens)')) return;
      try {
        const filter = lens(w, h, r, style.blur, style.bend);
        glass.style.backdropFilter = 'url(#' + filter.id + ')';
        glass.dataset.bxLens = filter.id;
        glass.dataset.bxKey = signature;
      } catch {
        // A lost canvas context must not disable the desktop.
        glass.style.backdropFilter = fallback;
      }
    });
  }
  // Overlays sit above file names as well as the wallpaper. Diffuse the
  // underlying text, but use the same lens map and material as the desktop.
  function panels(root, initial) {
    let style = initial;
    function draw(node) {
      const w = node.offsetWidth,
        h = node.offsetHeight;
      if (!w || !h) return;
      const radius = Math.min(style.radius, w / 2, h / 2);
      const blur = node.classList.contains('od-launcher') ? 5 : 9;
      backdrop(node, w, h, radius, { ...style, blur: blur + style.blur * (1 - blur / 24) });
    }
    const sizes = new ResizeObserver((entries) => {
      for (const { target } of entries) if (target.isConnected) draw(target);
    });
    function update(next) {
      style = next;
      const palette = window.LiteWallpaper?.palette;
      const surface = style.tint === 'auto' ? palette?.surface : style.tint;
      const css = root.style;
      if (surface) {
        const tint = rgb(surface);
        const dark = isDark(tint);
        const match = palette?.surface && dark === isDark(rgb(palette.surface));
        root.dataset.panel = dark ? 'dark' : 'light';
        css.setProperty('--od-sheet', tint.join(' '));
        css.setProperty('--od-ink', match ? palette.ink : dark ? '#f4f8ff' : '#162835');
        css.setProperty('--od-accent', match ? palette.link : dark ? '#a9e2ff' : '#135780');
      } else {
        delete root.dataset.panel;
        for (const key of ['--od-sheet', '--od-ink', '--od-accent']) css.removeProperty(key);
      }
      root.dataset.material = style.material;
      css.setProperty('--od-radius', style.radius + 'px');
      css.setProperty('--od-clear', style.material === 'solid' ? 0 : style.transparency / 100);
      for (const node of root.querySelectorAll('.od-panel')) draw(node);
    }
    update(initial);
    return {
      update,
      add(node) {
        node.classList.add('od-panel');
        sizes.observe(node, { box: 'border-box' });
      },
      remove(node) {
        sizes.unobserve(node);
        pending.delete(node);
        node.remove();
        trim();
      },
      destroy() {
        sizes.disconnect();
      },
    };
  }
  window.LiteGlass = Object.freeze({ paint, trim, tone, panels });
})();
