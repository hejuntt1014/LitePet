(() => {
  'use strict';
  // Native-panel and desktop scenes share the same assets and geometry.
  // A wallpaper is never the foreground window. Its host owns suspension.
  const profiles = {
    high: { fps: 30, pixels: Infinity },
    standard: { fps: 24, pixels: 2560 * 1440 },
    eco: { fps: 12, pixels: 1024 * 1024 },
  };

  function weather(host, id, wallpaper) {
    const canvas = document.createElement('canvas');
    const ctx = canvas.getContext('2d', { alpha: true });
    if (!ctx) return null;
    canvas.className = 'lp-scene-particles';
    const light = wallpaper ? document.createElement('div') : null;
    let lastLight = null;
    if (light) {
      light.className = 'lp-weather-light';
      host.append(light);
    }
    host.append(canvas);
    const TAU = 2 * Math.PI;
    const sample = (a, b) => a + (b - a) * Math.random();
    const choose = (items) => items[Math.floor(Math.random() * items.length)];
    const path = (d) => new Path2D(d);
    // Lite's 48-unit seasonal outlines. Build geometry just once per scene.
    const petal = path(
      'M24 44 C14 38 9 27 12 15 C14 9 19 7 22.5 11 L24 14 L25.5 11 C29 7 34 9 36 15 C39 27 34 38 24 44 Z',
    );
    const shine = path('M16.5 17 C17.5 13 21 12.5 22 16 C21 22 19 26 17 28.5 C15 25 15 21 16.5 17 Z');
    const shade = path('M24 44 C19 40 17 35 18 30 C21 33 27 33 30 30 C31 35 29 40 24 44 Z');
    const blossom = path(
      'M24 24 C18.5 20.5 16 14 17.5 8 C18.5 5 21 4 23 6 L24 7.5 L25 6 C27 4 29.5 5 30.5 8 C32 14 29.5 20.5 24 24 Z',
    );
    const snow = path('M24 24 L24 4 M24 11 L19 6.5 M24 11 L29 6.5 M24 17.5 L20.5 14 M24 17.5 L27.5 14');
    const heart = path(
      'M24 42 C12 34 5 26 6 17 C7 10 13 7 18 8 C21 9 23 11 24 14 C25 11 27 9 30 8 C35 7 41 10 42 17 C43 26 36 34 24 42 Z',
    );
    const sparkle = path(
      'M24 3 C25.2 18 30 22.8 45 24 C30 25.2 25.2 30 24 45 C22.8 30 18 25.2 3 24 C18 22.8 22.8 18 24 3 Z',
    );
    const ginkgo = path(
      'M24 31 C16 29 6.5 22 4 11.5 C10 6 18 5 22.5 8.5 L24 13.5 L25.5 8.5 C30 5 38 6 44 11.5 C41.5 22 32 29 24 31 Z M23.3 30 L23 46 L25 46 L24.7 30 Z',
    );
    const irisWarm = path('M8.5 31 A17.5 17.5 0 0 0 29 40.6');
    const irisCool = path('M33 9.5 A17.5 17.5 0 0 1 41.2 26');
    const star = new Path2D(),
      maple = path('M23.2 30 L23.4 46 L24.8 46 L24.8 30 Z');
    for (let i = 0; i < 10; i++) {
      const angle = (i / 10) * TAU - Math.PI / 2,
        r = i % 2 ? 8.4 : 18;
      star.lineTo(24 + Math.cos(angle) * r, 25.5 + Math.sin(angle) * r);
    }
    star.closePath();
    if (id === 'autumn') {
      const lobes = [
        [-90, 1],
        [-28, 0.92],
        [-152, 0.92],
        [28, 0.62],
        [152, 0.62],
      ];
      for (let i = 0; i < 180; i++) {
        const angle = (i / 180) * TAU - Math.PI;
        let radius = 0.46;
        for (const [deg, strength] of lobes) {
          const d = Math.abs(angle - (deg / 360) * TAU);
          radius = Math.max(radius, strength * Math.max(0, 1 - Math.min(d, TAU - d) / 0.95) ** 0.85);
        }
        const r = 21 * radius * (1 + 0.05 * Math.max(Math.sin(24 * angle), 0));
        maple[i ? 'lineTo' : 'moveTo'](24 + Math.cos(angle) * r, 28 + Math.sin(angle) * r);
      }
      maple.closePath();
    }
    function dot(x, y, r, c) {
      ctx.fillStyle = c;
      ctx.beginPath();
      ctx.arc(x, y, r, 0, TAU);
      ctx.fill();
    }
    function fill(p, c) {
      ctx.fillStyle = c;
      ctx.fill(p);
    }
    function edge(p, c, w) {
      ctx.lineWidth = w;
      ctx.strokeStyle = c;
      ctx.stroke(p);
    }
    function line(x, y, x2, y2, c, w) {
      ctx.strokeStyle = c;
      ctx.lineWidth = w;
      ctx.beginPath();
      ctx.moveTo(x, y);
      ctx.lineTo(x2, y2);
      ctx.stroke();
    }
    function rotate(n, draw) {
      ctx.save();
      for (let i = 0; i < n; i++) {
        draw();
        ctx.translate(24, 24);
        ctx.rotate(TAU / n);
        ctx.translate(-24, -24);
      }
      ctx.restore();
    }
    function bubble() {
      dot(24, 24, 20, '#d8f6ff28');
      edge(irisWarm, '#f59cdbbb', 3);
      edge(irisCool, '#5fe8d1c2', 2.6);
      ctx.beginPath();
      ctx.arc(24, 24, 20, 0, TAU);
      ctx.strokeStyle = '#f5fcffea';
      ctx.lineWidth = 1.5;
      ctx.stroke();
      ctx.beginPath();
      ctx.ellipse(15.5, 15, 5.2, 3, -0.7, 0, TAU);
      ctx.fillStyle = '#fff';
      ctx.fill();
      dot(22, 10.5, 1.4, 'white');
    }
    function autumn(p) {
      const gold = p.seed < 0.3;
      fill(gold ? ginkgo : maple, gold ? '#f8c02a' : p.seed < 0.7 ? '#e32c24' : '#f47524');
      const angles = gold ? [-160, -125, -90, -55, -20] : [-90, -30, -150, 25, 155];
      for (const deg of angles) {
        const a = (deg / 360) * TAU,
          y = gold ? 30 : 28;
        line(24, y, 24 + Math.cos(a) * 15, y + Math.sin(a) * 15, '#922c1a7a', 1);
      }
    }
    const wing = path('M0 0 L4 -8 L11 -15 L19 -17 L21 -13 L18 -5 L11 1 L15 3 L14 6 L10 10 L5 9 Z');
    function butterfly(t) {
      ctx.translate(24, 24);
      const flap = 0.75 + 0.64 * Math.sin(t * 7);
      for (const side of [-1, 1]) {
        ctx.save();
        ctx.transform(side * Math.cos(flap), -0.39 * Math.sin(flap), 0, 1, 0, 0);
        fill(wing, '#ca9cf7');
        edge(wing, '#684699', 1);
        line(2, -2, 16, -11, '#96edff', 2.6);
        dot(11, -12, 1.7, 'white');
        dot(8, 5, 1.4, 'white');
        ctx.restore();
      }
      line(0, -6, 0, 6, '#593f84', 2.4);
    }
    function draw(p, t) {
      const phase = t * p.turn + p.seed * TAU;
      ctx.save();
      ctx.translate(p.x, p.y);
      ctx.globalAlpha = p.alpha * (0.88 + 0.12 * Math.sin(phase));
      const scale = p.size / 48;
      const flips = ['petal', 'leaf'].includes(p.type);
      ctx.rotate(flips || p.type === 'flake' ? phase : 0.22 * Math.sin(phase));
      ctx.scale(scale, flips ? scale * (0.18 + 0.82 * Math.abs(Math.cos(phase * 0.85))) : scale);
      ctx.translate(-24, -24);
      switch (p.type) {
        case 'flake':
          rotate(6, () => edge(snow, '#fff', 2.4));
          break;
        case 'blossom':
          rotate(5, () => fill(blossom, '#fcd5e1'));
          dot(24, 24, 4, '#e55a8f');
          break;
        case 'petal':
          fill(petal, p.color);
          fill(shade, '#ec81a48a');
          fill(shine, '#ffffffb0');
          break;
        case 'leaf':
          autumn(p);
          break;
        case 'bubble':
          bubble();
          break;
        case 'butterfly':
          butterfly(t + p.seed * TAU);
          break;
        case 'star':
        case 'heart': {
          const shape = p.type === 'star' ? star : heart;
          edge(shape, '#fff', 6);
          fill(shape, p.color);
          dot(17, 16, 2.7, '#ffffffc0');
          break;
        }
        case 'spark':
          fill(sparkle, p.color);
          break;
        default:
          dot(24, 24, 20, p.color);
      }
      ctx.restore();
    }
    // Counts per million CSS pixels. Movement is measured in seconds so a
    // background window can run slowly without changing the scene's speed.
    const sets = {
      default: [
        ['spark', 7, 3, 6, -3],
        ['glint', 12, 1.5, 4, -5],
      ],
      pink: [
        ['petal', 9, 7, 14, 15],
        ['spark', 7, 3, 7, -3],
      ],
      paper: [
        ['light', 12, 2, 4, -4],
        ['spark', 4, 3, 7, -1],
      ],
      terminal: [
        ['spark', 12, 3, 7, -2],
        ['marine', 17, 1.4, 3, -4],
      ],
      winter: [
        ['snow', 54, 2, 6, 32],
        ['flake', 8, 8, 17, 26],
      ],
      frost: [
        ['snow', 58, 2, 6, 29],
        ['flake', 9, 8, 15, 24],
      ],
      spring: [
        ['petal', 45, 11, 19, 31],
        ['blossom', 3, 17, 24, 21],
      ],
      summer: [
        ['bubble', 9, 12, 34, -18],
        ['spark', 16, 3, 7, 0],
      ],
      autumn: [
        ['leaf', 24, 13, 24, 40],
        ['light', 14, 2, 5, -4],
      ],
      kawaii: [
        ['heart', 8, 13, 24, -17],
        ['star', 6, 13, 21, -16],
        ['spark', 14, 4, 10, -3],
      ],
      xiaoke: [
        ['gold', 52, 2, 5, -2],
        ['spark', 10, 4, 8, -1],
      ],
      abyss: [
        ['bubble', 12, 7, 21, -24],
        ['marine', 36, 1, 3, 6],
      ],
      'cloud-post': [
        ['butterfly', 4, 14, 32, -19],
        ['spark', 17, 4, 11, -3],
      ],
    };
    const palette = {
      glint: ['#f0f9ff', '#e9f0ff'],
      petal: id === 'pink' ? ['#dc739f', '#f5a1bd', '#ffebf2'] : ['#ffb7ca', '#fbc6dc', '#ffe3ec'],
      heart: ['#f477a8', '#d294ea'],
      star: ['#facc62', '#72ddbd'],
      light: ['#ffdea3', '#ffeecc'],
      gold: ['#ffdb93', '#ffc781'],
      marine: ['#a0fbef', '#d0f9ff'],
      spark:
        id === 'xiaoke'
          ? ['#ffdc99']
          : id === 'cloud-post'
            ? ['#fffefa', '#f1ae3a', '#ea6a9a']
            : ['#fff', '#ffefb6', '#ccf5ff'],
    };
    let w = 1,
      h = 1,
      items = [],
      pops = [],
      elapsed = 0;
    const pointer = { x: -1000, y: -1000 };
    function resize(width, height, density) {
      const oldW = w,
        oldH = h;
      w = width;
      h = height;
      canvas.width = Math.max(1, Math.round(w * density));
      canvas.height = Math.max(1, Math.round(h * density));
      ctx.setTransform(canvas.width / w, 0, 0, canvas.height / h, 0, 0);
      ctx.lineCap = 'round';
      ctx.lineJoin = 'round';
      if (items.length && w === oldW && h === oldH) return;
      items = [];
      pops = [];
      for (const [type, density, lo, hi, speed] of sets[id] || []) {
        const count = Math.max(1, Math.round(Math.min((w * h) / 1e6, wallpaper ? 3.5 : 1.8) * density));
        for (let i = 0; i < count; i++) {
          items.push({
            type,
            seed: Math.random(),
            x: sample(0, w),
            y: sample(0, h),
            alpha: sample(0.51, 0.95),
            size: sample(lo, hi),
            speed: speed * sample(0.72, 1.3),
            turn: sample(0.5, 1.7),
            color: choose(palette[type] || ['#fff']),
          });
        }
      }
    }
    function links(t) {
      const stars = items.filter((p) => p.type === 'gold');
      stars.push(pointer);
      for (let i = 0; i < stars.length; i++) {
        const a = stars[i];
        for (let j = i + 1; j < stars.length; j++) {
          const b = stars[j];
          const d = (a.x - b.x) ** 2 + (a.y - b.y) ** 2;
          if (d > 155 * 155) continue;
          const k = 1 - d / (155 * 155);
          line(a.x, a.y, b.x, b.y, 'rgba(255,214,148,' + k * 0.54 + ')', 0.8);
          if ((i + j) % 3 === 0) {
            const p = (t * 0.46 + i * 0.17 + j * 0.58) % 1;
            dot(a.x + (b.x - a.x) * p, a.y + (b.y - a.y) * p, 1.3, 'rgba(255,234,188,' + k + ')');
          }
        }
      }
    }
    function paint(dt, air, animated) {
      elapsed += dt;
      ctx.clearRect(0, 0, w, h);
      const active = !wallpaper && (window.LP?.state?.busy || window.LP?.state?.working);
      if (air) {
        const atmosphere = window.LPAtmosphere;
        const f = Math.max(0.42, Math.min(w / 1280, h / 810));
        ctx.save();
        if (air.fog > 0.02) {
          ctx.globalAlpha = air.fog * 0.12;
          const width = w * 0.57,
            y = h * 0.63;
          const x = w * 0.5 + Math.sin(elapsed * 0.14) * w * 0.31;
          const band = ctx.createLinearGradient(0, y - h * 0.05, 0, y + h * 0.05);
          band.addColorStop(0, '#d8e9ff00');
          band.addColorStop(0.5, '#d8e9ff');
          band.addColorStop(1, '#d8e9ff00');
          ctx.fillStyle = band;
          ctx.beginPath();
          ctx.ellipse(x, y, width, h * 0.05, 0, 0, TAU);
          ctx.fill();
          ctx.globalAlpha = 1;
        }
        if (animated) atmosphere.bolt(ctx, air, w, 0.85 * h, elapsed, f);
        atmosphere.foreground(ctx, air, w, h, elapsed, f);
        ctx.restore();
      }
      if (!animated) return;
      if (id === 'xiaoke') links(elapsed);
      for (const p of items) {
        const wind = Math.sin(elapsed * 0.8 + p.seed * TAU);
        if (air) {
          // Use a single seasonal particle set even when both the theme and
          // the forecast depict the same petals or snow.
          if (['snow', 'flake', 'petal', 'blossom', 'leaf'].includes(p.type)) continue;
          p.x -= dt * air.wind * (14 + p.seed * 40);
        }
        p.x += dt * (wind * (p.type === 'butterfly' ? 32 : 10) + (active ? 9 : 2));
        p.y += dt * p.speed * (active ? 1.28 : 1);
        if (p.y > h + 28) p.y = -26;
        if (p.y < -28) p.y = h + 26;
        if (p.x > w + 28) p.x = -26;
        if (p.x < -28) p.x = w + 26;
        const dx = p.x - pointer.x,
          dy = p.y - pointer.y;
        const d = dx * dx + dy * dy;
        if (p.type === 'bubble' && d < p.size * p.size * 0.35) {
          pops.push({ x: p.x, y: p.y, age: 0, size: p.size });
          p.y = h + 24;
          p.x = sample(0, w);
        } else if (d < 86 * 86) {
          const force = (1 - d / (86 * 86)) * dt * (id === 'xiaoke' ? -0.48 : 2.1);
          p.x += dx * force;
          p.y += dy * force;
        }
        draw(p, elapsed);
      }
      for (const p of pops) {
        p.age += dt;
        ctx.beginPath();
        ctx.arc(p.x, p.y, p.size * (0.5 + p.age), 0, TAU);
        ctx.lineWidth = 1.5;
        ctx.strokeStyle = 'rgba(255,255,255,' + Math.max(0, 1 - 3 * p.age) + ')';
        ctx.stroke();
      }
      if (pops.length) pops = pops.filter((p) => p.age < 0.34);
    }
    return {
      canvas,
      resize,
      paint,
      tint(air) {
        if (light && lastLight !== air) {
          light.style.backgroundImage = window.LPAtmosphere?.photoTint(air) ?? '';
          lastLight = air;
        }
      },
      pointer(x, y) {
        pointer.x = x ?? -1000;
        pointer.y = y ?? -1000;
      },
      destroy() {
        canvas.remove();
        canvas.width = canvas.height = 1;
        items.length = pops.length = 0;
      },
    };
  }

  function picture(host, uri) {
    const backdrop = new Image();
    backdrop.className = 'lp-scene-art';
    backdrop.alt = '';
    backdrop.decoding = 'async';
    backdrop.src = uri;
    const veil = document.createElement('div');
    veil.className = 'lp-scene-veil';
    host.append(backdrop, veil);
    return backdrop;
  }

  function mount(host, theme, assets, options = {}) {
    const { wallpaper = false, onFrame } = options;
    const climate = theme !== 'system' && (wallpaper || assets.train) ? window.LPAtmosphere?.create(theme, options.atmosphere) : null;
    if (!wallpaper && assets.train) {
      window.LPTrain.mount(host, theme, assets.train, options.effects, climate);
      return {
        destroy: () => window.LPTrain.destroy(),
        pause: (value) => window.LPTrain.pause(value),
        atmosphere: (value) => window.LPTrain.atmosphere(value),
      };
    }
    const train = !!assets.train;
    const image =
      typeof assets.image === 'string' && assets.image.startsWith('data:image/jpeg;base64,')
        ? picture(host, assets.image)
        : null;
    const layer = train
      ? window.LPTrain.surface(host, theme, assets.train, true, climate)
      : (wallpaper && theme !== 'system') || (theme !== 'system' && image && options.effects && theme !== 'terminal')
        ? weather(host, theme, wallpaper)
        : null;
    const abort = new AbortController();
    const passive = { signal: abort.signal, passive: true };
    let loaded = false,
      paused = !!options.paused,
      effects = !!options.effects;
    let exposed = wallpaper || (host.clientWidth > 0 && host.clientHeight > 0);
    let profile,
      fps,
      timer = 0,
      last = null,
      width = 0,
      height = 0,
      density = 0;
    const visible = () =>
      loaded && exposed && !abort.signal.aborted && host.isConnected && (wallpaper || !document.hidden);
    const running = () => visible() && effects && !paused && !!layer;
    const period = () => (wallpaper ? 1000 / fps : document.hasFocus() ? 42 : 95);

    function resize() {
      if (!layer) return false;
      const w = Math.max(1, host.clientWidth || innerWidth);
      const h = Math.max(1, host.clientHeight || innerHeight);
      const dpi = devicePixelRatio || 1;
      const scale = wallpaper
        ? Math.min(dpi, 16384 / Math.max(w, h), Math.sqrt(profile.pixels / (w * h)))
        : Math.min(dpi, 1.5);
      if (width === w && height === h && density === scale) return false;
      width = w;
      height = h;
      density = scale;
      layer.resize(w, h, scale);
      return true;
    }

    let needsPaint = false;
    function draw(dt) {
      needsPaint = false;
      const air = climate?.sample();
      if (!train && layer) {
        layer.tint(air);
        layer.canvas.hidden = !effects && !air;
      }
      if (layer && (train || effects || air)) layer.paint(dt, air, effects);
      onFrame?.();
    }
    function stop() {
      clearTimeout(timer);
      timer = 0;
      last = null;
    }
    function schedule() {
      if (!running() || timer) return;
      // Use elapsed wall time rather than adding rendering time to the frame
      // interval. A late frame never generates a burst of catch-up frames.
      const remaining = period() - (performance.now() - last);
      timer = setTimeout(tick, Math.max(2, Math.ceil(remaining)));
    }
    function tick() {
      timer = 0;
      if (!running()) return;
      const now = performance.now();
      const elapsed = now - last;
      if (elapsed >= period() - 0.1) {
        last = now;
        draw(Math.min(elapsed / 1000, Math.max(0.16, 1.2 / fps)));
      }
      schedule();
    }
    function restart(force = false) {
      stop();
      if (!visible()) return;
      last = performance.now();
      if (resize() || force || needsPaint) draw(0);
      schedule();
    }
    function layout() {
      const shown = wallpaper || (host.clientWidth > 0 && host.clientHeight > 0);
      if (shown !== exposed) {
        exposed = shown;
        restart(true);
        return;
      }
      if (!visible() || !resize()) return;
      draw(0);
      last = performance.now();
    }
    function configure(settings) {
      profile = profiles[settings.quality] || profiles.standard;
      fps = Number.isFinite(settings.fps) ? Math.max(1, Math.min(60, settings.fps)) : profile.fps;
      const changed = effects !== !!settings.effects;
      effects = !!settings.effects;
      if (climate && Object.hasOwn(settings, 'atmosphere'))
        needsPaint = climate.set(settings.atmosphere) || needsPaint;
      if (train && settings.boxes) needsPaint = layer.layout(settings.boxes) || needsPaint;
      restart(changed);
    }
    // Live weather and layout updates share this scene's scheduled paint.
    // Static scenes repaint once; sleeping scenes catch up on resume.
    function invalidate(changed) {
      if (!changed) return;
      needsPaint = true;
      if (!paused && !effects && visible()) draw(0);
    }
    function pause(value) {
      const next = !!value;
      if (next === paused) return;
      paused = next;
      if (paused) {
        layer?.pointer(null, null);
        stop();
      } else restart();
    }
    function point(x, y) {
      if (running()) layer.pointer(x, y);
    }
    const observer = new ResizeObserver(layout);
    observer.observe(host);
    window.addEventListener('resize', layout, passive);
    if (!wallpaper && layer) {
      window.addEventListener('pointermove', (event) => point(event.clientX, event.clientY), passive);
      document.addEventListener('pointerleave', () => point(null, null), passive);
      document.addEventListener('visibilitychange', () => restart(true), passive);
    }
    configure(options);
    const canceled = new Promise((resolve) => {
      abort.signal.addEventListener('abort', () => resolve(false), { once: true });
    });
    const decoded = Promise.resolve(train ? layer.ready : image?.decode())
      .then(() => {
        if (abort.signal.aborted) return false;
        loaded = true;
        restart(true);
        return true;
      })
      .catch(() => false);
    return {
      ready: Promise.race([decoded, canceled]),
      configure,
      pause,
      pointer: point,
      atmosphere(payload) {
        invalidate(climate?.set(payload));
      },
      layout(boxes) {
        if (train) invalidate(layer.layout(boxes));
      },
      destroy() {
        stop();
        abort.abort();
        observer.disconnect();
        layer?.destroy();
        host.replaceChildren();
      },
    };
  }
  window.LPScene = { mount };
})();
