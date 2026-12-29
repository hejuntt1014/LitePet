(() => {
  'use strict';
  const TAU = Math.PI * 2,
    { sin, cos } = Math;
  const mod = (v, n) => ((v % n) + n) % n;
  const clamp = (v) => Math.max(0, Math.min(1, v));
  const mix = (a, b, t) => a + (b - a) * t;
  const smooth = (x) => ((x = clamp(x)), x * x * (3 - 2 * x));
  const rgb = (c) => [c >> 16, (c >> 8) & 255, c & 255];
  const DAY = {
    sky: ['#1b63c4', '#3d90e2', '#86c8f3', '#aedff6', '#cdeff8', '#eafaf6'],
    water: ['#a9e4ef', '#7acfea', '#56bce4', '#57b6da', '#7dd6dc'],
    shade: [0x7ba4dc, 0xa9caf0, 0xd6e9fb],
    high: 0xfffdf7,
    low: 0xfff3dc,
    highGain: 1,
    lowGain: 0.25,
    dim: [1, 1, 1],
    lit: [1, 1, 1],
  };
  const NIGHT = {
    sky: ['#060b2a', '#122058', '#203c7c', '#2c5292', '#3f6ea6', '#5a8bb8'],
    water: ['#416797', '#274889', '#1c3876', '#163169', '#1a3d71'],
    shade: [0x14224f, 0x24407a, 0x3b5f9c],
    high: 0xa3c8f0,
    low: 0x6f94cf,
    highGain: 0.55,
    lowGain: 0.3,
    dim: [0.26, 0.34, 0.66],
    lit: [0.5, 0.62, 0.92],
  };
  // Platform centre, seat, lamp, sign and waterline in the artwork's metres.
  const PIER = [
    [6.9, 10.9, 12.93, 5.56, 2.76, 3.62, 0.5, 0.3],
    [6.9, 7.3, 9.83, 5.56, 11.46, 3.62, 0.5, 0.3],
    [6.9, 8.6, 5.23, 5.56, 2.76, 3.62, 0.5, 0.3],
  ];
  const ROCK = [
    [7.1, 6.55, 7.1, 5.6, 3.74, 3.6, 0, 3.16],
    [7.3, 7.02, 8, 4.8, 10.8, 3.76, 0, 3.6],
    [6.6, 4.92, 4.34, 5.2, 1.68, 3.5, 0, 3.33],
  ];

  // Lite's cloud channels are three lights, not painted RGB. Decode them
  // once per scene, leaving only ordinary alpha compositing in the frame loop.
  function clouds(pixels, w, h, mood, haze) {
    const shades = mood.shade.map(rgb),
      high = rgb(mood.high),
      low = rgb(mood.low);
    const horizon = rgb(parseInt(mood.sky[5].slice(1), 16));
    const table = (fn) => Float32Array.from({ length: 256 }, (_, i) => fn(i / 255));
    const hi = table((v) => clamp((v - 0.1) / 0.72) ** 0.85 * mood.highGain);
    const lo = table((v) => clamp((v - 0.05) / 0.62) ** 0.9 * mood.lowGain);
    const base = high.map((_, c) =>
      table((v) => {
        const t = clamp(v * 1.15) * 2,
          i = t < 1 ? 0 : 1;
        return mix(shades[i][c], shades[i + 1][c], t - i);
      }),
    );
    for (let y = 0; y < h; y++) {
      const fade = clamp((y / h - haze) / (1.001 - haze)) ** 1.5 * 0.8;
      for (let i = y * w * 4, end = i + w * 4; i < end; i += 4) {
        if (!pixels[i + 3]) continue;
        const a = hi[pixels[i]],
          b = lo[pixels[i + 1]],
          tone = pixels[i + 2];
        for (let c = 0; c < 3; c++) {
          const direct = mix(base[c][tone], high[c], a);
          pixels[i + c] = mix(mix(direct, low[c], b), horizon[c], fade);
        }
      }
    }
  }

  // The lower half of each seafront prop carries the light map. Red lights
  // retain the colours of the sign, white areas light up like warm windows.
  function props(pixels, lamps, mood, season, width) {
    const night = mood.lamps ?? (mood === NIGHT ? 1 : 0),
      snow = lamps && mood.snow > 0.02 ? mood.snow : 0,
      depth = snow ? new Uint16Array(width) : null,
      lamp = [204, 153, 76.5];
    const leaf = [0xffcee0, 0x8bc96c, 0xf58d45, 0xe6eef8].map(rgb)[season];
    for (let i = 0; i < pixels.length; i += 4) {
      const x = (i / 4) % width;
      if (depth) depth[x] = pixels[i + 3] > 90 ? depth[x] + 1 : 0;
      if (!pixels[i + 3]) continue;
      const r = pixels[i],
        g = pixels[i + 1],
        b = pixels[i + 2];
      const lum = (r * 0.3 + g * 0.59 + b * 0.11) / 255;
      const bright = smooth((lum - 0.25) * 2);
      const green = lamps && season !== 1 ? smooth((g - Math.max(r, b) - 4) / 20) * 0.76 : 0;
      const cap = snow ? smooth((snow * (6 + 2 * sin(x * 0.061)) - depth[x] + 1.5) / 3) : 0;
      const warm = lamps && night ? (lamps[i] / 255) * night * (1 - cap * 0.51) : 0;
      const own = warm > 0.23 && lamps[i + 1] < lamps[i] * 0.5;
      for (let c = 0; c < 3; c++) {
        const original = mix(mix(pixels[i + c], leaf[c] * (0.25 + lum), green), 237 + 9 * c, cap);
        const tone = mix(mood.dim[c], mood.lit[c], bright);
        const dark = original * (lamps ? tone : mix(1, tone, 0.41));
        pixels[i + c] = mix(dark, own ? original * 0.97 : Math.min(255, original * 0.34 + lamp[c]), warm);
      }
    }
  }

  function moonPhase(pixels, w, h) {
    const cycle = mod((Date.now() / 1000 - 947182440) / (29.530588853 * 86400), 1);
    const angle = cos(Math.max(0.18, Math.min(0.82, cycle)) * TAU);
    const shadow = [38, 42, 128],
      rim = [169, 166, 255];
    for (let y = 0; y < h; y++) {
      const v = (y / h) * 2 - 1,
        edge = angle * Math.sqrt(1 - v * v);
      for (let x = 0; x < w; x++) {
        const i = (y * w + x) * 4;
        if (!pixels[i + 3]) continue;
        const u = (x / w) * 2 - 1;
        const day = smooth(((cycle < 0.5 ? u : -u) - edge + 0.05) / 0.14);
        const halo = smooth((Math.sqrt(u * u + v * v) - 0.78) / 0.22);
        for (let c = 0; c < 3; c++) {
          const dark = mix(mix(shadow[c], pixels[i + c], 0.14), rim[c], halo * 0.35);
          pixels[i + c] = mix(dark, pixels[i + c], day);
        }
        pixels[i + 3] *= mix(0.62 + 0.2 * halo, 1, day);
      }
    }
  }

  function develop(img, key, scene) {
    if (scene.star && key === 'sky' && scene.air) {
      const sky = document.createElement('canvas');
      sky.width = img.width;
      sky.height = img.height;
      const paint = sky.getContext('2d');
      paint.drawImage(img, 0, 0);
      window.LPAtmosphere.starTint(paint, scene.air, img.width, img.height);
      return sky;
    }
    const cloud = !scene.star && /^(tower|bank\d|puffy\d)$/.test(key);
    const prop = !scene.star && /^(train|station\d|islet\d|pole|track|puff)$/.test(key);
    const moon = key === 'moon';
    if (!cloud && !prop && !moon && !((scene.night || scene.air) && !scene.star && key === 'koko')) return img;
    const scale = cloud ? 0.68 : 1;
    const canvas = document.createElement('canvas');
    const w = (canvas.width = Math.round(img.width * scale));
    const h = (canvas.height = Math.round((img.height * scale) / (prop ? 2 : 1)));
    const ctx = canvas.getContext('2d', { willReadFrequently: true });
    ctx.drawImage(img, 0, 0, w, h * (prop ? 2 : 1));
    const pic = ctx.getImageData(0, 0, w, h);
    if (cloud) clouds(pic.data, w, h, scene.mood, key === 'tower' ? 0.8 : key.startsWith('bank') ? 0.42 : 1);
    else if (moon) moonPhase(pic.data, w, h);
    else {
      let lights;
      if (prop) {
        ctx.clearRect(0, 0, w, h);
        ctx.drawImage(img, 0, h, w, h, 0, 0, w, h);
        lights = ctx.getImageData(0, 0, w, h).data;
      }
      props(pic.data, lights, scene.mood, scene.air?.index ?? scene.meta.season, w);
    }
    ctx.putImageData(pic, 0, 0);
    return canvas;
  }

  const gradient = (ctx, y, h, colors, stops) => {
    const paint = ctx.createLinearGradient(0, y, 0, y + h);
    colors.forEach((c, i) => paint.addColorStop(stops ? stops[i] : i / (colors.length - 1), c));
    return paint;
  };
  function glow(ctx, x, y, r, color) {
    const light = ctx.createRadialGradient(x, y, 0, x, y, r);
    light.addColorStop(0, color);
    light.addColorStop(1, color.slice(0, 7) + '00');
    ctx.fillStyle = light;
    ctx.fillRect(x - r, y - r, 2 * r, 2 * r);
  }
  function oval(ctx, x, y, rx, ry, color) {
    ctx.fillStyle = color;
    ctx.beginPath();
    ctx.ellipse(x, y, rx, ry, 0, 0, TAU);
    ctx.fill();
  }
  function spark(ctx, x, y, r, color) {
    ctx.fillStyle = color;
    ctx.beginPath();
    ctx.moveTo(x, y - r);
    ctx.quadraticCurveTo(x + r * 0.1, y - r * 0.1, x + r * 0.76, y);
    ctx.quadraticCurveTo(x + r * 0.1, y + r * 0.1, x, y + r);
    ctx.quadraticCurveTo(x - r * 0.1, y + r * 0.1, x - r * 0.76, y);
    ctx.quadraticCurveTo(x - r * 0.1, y - r * 0.1, x, y - r);
    ctx.fill();
  }
  function centered(ctx, img, x, y, w) {
    const h = (w * img.height) / img.width;
    ctx.drawImage(img, x - w / 2, y - h / 2, w, h);
  }
  function tile(ctx, img, y, height, width, shift) {
    const step = ((img.width - 8) / img.height) * height;
    for (let x = -mod(shift, step); x < width; x += step)
      ctx.drawImage(img, 4, 0, img.width - 8, img.height, x, y, step + 0.45, height);
  }
  function randoms() {
    let seed = 32794185;
    return Array.from({ length: 190 }, () => {
      const rnd = () => (seed = (Math.imul(1664525, seed) + 1013904223) >>> 0) / 4294967296;
      return [rnd(), rnd(), rnd(), rnd(), rnd()];
    });
  }
  const points = randoms();

  function stars(s) {
    const { ctx: c, t, w, horizon: y, f, dx, dy } = s;
    const near = [];
    for (const [u, v, b, k, l] of points) {
      const x = u * w + dx * b * 6,
        top = v ** 1.4 * y * 0.93 + dy * k * 3;
      const size = 0.6 + b * b * 1.1;
      const a = (0.28 + 0.72 * b ** 3) * (0.7 + 0.3 * sin(t * (0.6 + k * 1.6) + l * 52));
      c.globalAlpha = a * (s.mood.stars ?? 1);
      if (b > 0.84) spark(c, x, top, size * 3.3, l < 0.7 ? '#ecf7ff' : '#fff0cb');
      else c.fillRect(x, top, size, size);
      if (s.star && s.pointer && Math.hypot(x - s.pointer[0], top - s.pointer[1]) < 95) near.push([x, top]);
    }
    c.globalAlpha = 1;
    c.lineWidth = 0.8;
    c.strokeStyle = '#f9deff66';
    c.beginPath();
    for (let i = 0; i < near.length; i++) {
      const [x, y] = near[i];
      for (let j = i + 1; j < near.length; j++) {
        if (Math.hypot(x - near[j][0], y - near[j][1]) < 80) {
          c.moveTo(x, y);
          c.lineTo(...near[j]);
        }
      }
    }
    c.stroke();
    const age = mod(t + 2, 11);
    if (age < 1.1 && (s.mood.stars ?? 1) > 0.2) {
      const x = w * (0.7 + points[Math.floor((t + 2) / 11) % 190][3] * 0.3) - 249 * f * age;
      const top = y * 0.16 + age * 132 * f;
      const g = c.createLinearGradient(x, top, x + 100 * f, top - 53 * f);
      g.addColorStop(0, '#fffbdc');
      g.addColorStop(1, '#cfe8ff00');
      c.globalAlpha = sin((Math.PI * age) / 1.1);
      c.strokeStyle = g;
      c.lineWidth = 1.7;
      c.beginPath();
      c.moveTo(x, top);
      c.lineTo(x + 100 * f, top - 53 * f);
      c.stroke();
      spark(c, x, top, 5 * f, '#fffbdc');
      c.globalAlpha = 1;
    }
  }

  function heavens(s) {
    const { ctx: c, art: a, w, h, horizon: y, star, night, f, dx, dy, t, mood } = s;
    if (star) {
      const sw = w * 1.08,
        sh = Math.max(y / 0.9, Math.min(sw * 0.625, y / 0.79));
      c.drawImage(a.sky, -0.04 * w + sin(t * 0.027) * 0.02 * w + dx * 5, Math.min(0, y - sh * 0.8), sw, sh);
    } else {
      c.fillStyle = gradient(c, 0, y, mood.sky, mood.stops ?? [0, night ? 0.4 : 0.3, 0.62, 0.78, 0.9, 1]);
      c.fillRect(0, 0, w, y + 1);
    }
    if (night || mood.stars > 0.025) {
      c.fillStyle = '#d9edff';
      stars(s);
    }
    if (!star) sun(s);
  }

  const wrapNight = (hour) => clamp(((hour < 12 ? 24 + hour : hour) - 18.7) / 10.95);
  function sun(s) {
    const { ctx: c, w, h, star, night, f, dx, dy, art: a } = s;
    const air = s.air;
    const hour = air?.hour ?? 12;
    const sunPath = air && !star && air.time !== 'scene';
    const altitude = sunPath
      ? night
        ? sin(wrapNight(hour) * Math.PI)
        : sin(clamp((hour - 5.4) / 13.4) * Math.PI)
      : 1;
    const latitude = sunPath
      ? night
        ? mix(0.32, 0.74, wrapNight(hour))
        : mix(0.27, 0.61, clamp((hour - 5.4) / 13.4))
      : star
        ? 0.866
        : 0.835;
    const x = (s.sun = (s.gap ? w - s.gap * 0.54 : w * latitude) + dx * 3);
    const top = sunPath
      ? s.horizon * (night ? 0.64 - 0.36 * altitude : 0.77 - 0.54 * altitude) + dy * 3
      : h * (star ? 0.179 : 0.19) + dy * 3;
    const strength =
      (1 - smooth(((air?.gloom ?? 0) - 0.16) / 0.74)) * (sunPath && night ? smooth(altitude * 5) : 1);
    s.sunlight = strength;
    if (strength <= 0.01) return;
    c.save();
    c.globalAlpha = strength;
    const r = (star ? 63 : night ? 28 : 25) * f;
    glow(c, x, top, r * (star ? 2.6 : 4), night ? '#ffeab685' : '#fff9cfed');
    glow(c, x, top, r * 1.8, '#fff4cb99');
    if (night && a.moon) c.drawImage(a.moon, x - r, top - r, 2 * r, 2 * r);
    else oval(c, x, top, r, r, night ? '#fff9db' : '#fffde7');
    if (sunPath && !night && altitude < 0.52) {
      glow(c, x, s.horizon, r * 6, '#ffbc7e73');
    }
    c.restore();
  }

  function reflection(s, img, x, y, w, h, amount) {
    const { ctx: c, t } = s;
    const visible = Math.min(s.h - y, h * 0.88);
    if (visible < 1 || x + w < 0 || x > s.w) return;
    c.save();
    c.translate(x, y);
    c.scale(1, -1);
    const size = Math.max(2, visible / 32);
    for (let row = 0; row < visible; row += size) {
      const depth = row / h;
      const slip = (sin(row * 0.3 + t * 1.9) * 0.45 + sin(row * 0.11 - t * 1.2)) * (0.6 + depth * 3.5);
      const slice = Math.min(size + 0.25, h - row);
      c.globalAlpha = amount * (1 - depth) ** 1.5 * (1 - (s.air?.gloom ?? 0) * 0.26);
      c.drawImage(
        img,
        0,
        img.height * (1 - (row + slice) / h),
        img.width,
        (img.height * slice) / h,
        slip * (1 + (s.air?.wind ?? 0) * 1.25),
        -row - slice,
        w,
        slice,
      );
    }
    c.restore();
  }

  function ceiling(s) {
    const { air, ctx: c, f, w, h, horizon: y, t, art: a, odo } = s;
    const lid = smooth((air.cloud - 0.16) / 0.78);
    if (lid <= 0.005) {
      s.ceiling = null;
      return;
    }
    // A seamless overcast bank at the cloud textures' native detail.
    // Tiling one plate avoids fifteen large resamples per desktop frame.
    const span = 2160 * f;
    if (!s.ceiling || s.ceiling.source !== a || s.ceiling.lid !== lid) {
      const height = Math.max(1, Math.min(h, y * 0.4 + 92 * f));
      const buffer = document.createElement('canvas');
      const k = Math.min(1, 1540 / span);
      buffer.width = Math.ceil(span * k);
      buffer.height = Math.ceil(height * k);
      const g = buffer.getContext('2d');
      g.scale(buffer.width / span, buffer.height / height);
      for (let row = 0; row < 3; row++) {
        const count = 6 - row;
        const step = span / count;
        const width = step * 1.56;
        const high = width * 0.5;
        g.globalAlpha = lid * (0.57 + row * 0.15);
        for (let i = -2; i < count; i++) {
          const slot = mod(i, count);
          const top = y * (0.27 - 0.12 * row + points[slot + row * 8][1] * 0.05) - high * (1.26 - lid * 0.68);
          g.drawImage(a['puffy' + ((slot + row) % 3)], i * step, top, width, high);
        }
      }
      s.ceiling = { source: a, lid, buffer, height };
    }
    const offset = mod(t * (4 + air.wind * 14) + odo * 0.026, span);
    for (let x = -offset; x < w; x += span) c.drawImage(s.ceiling.buffer, x, 0, span + 0.32, s.ceiling.height);
  }

  function coast(s) {
    const { ctx: c, w, h, t, f, horizon: y, art: a, odo, dx, dy, night, mood } = s;
    const curtains = [];
    const wind = s.air?.wind ?? 0;
    const season = s.air?.index ?? s.meta.season;
    for (let i = 0; i < 5; i++) {
      const size = f * [245, 176, 151, 218, 120][i];
      const x =
        mod(
          [0.09, 0.39, 0.53, 0.73, 0.97][i] * (w + size) - t * (1.1 + i * 0.35 + wind * 6) - odo * 0.015,
          w + size,
        ) -
        size * 0.95;
      c.drawImage(
        a['puffy' + (i % 3)],
        x + dx * 6,
        y * [0.45, 0.2, 0.32, 0.48, 0.12][i] + dy * 3,
        size,
        size * 0.5,
      );
    }
    const tall = y * mix([0.63, 0.93, 0.54, 0.52][season], 0.97, s.air?.storm ?? 0);
    const towerX =
      (s.gap ? w - s.gap * 0.71 : w * 0.78) - tall * 0.91 + sin(t * 0.05) * 15 - 74 * sin(odo * 0.0004);
    curtains.push([a.tower, towerX + dx * 9, y - tall + 3 + dy * 4, 1.6 * tall, tall]);
    const bh = y * 0.285,
      step = bh * 4.15;
    for (let i = 0; i < Math.ceil(w / step) + 4; i++) {
      const size = bh * (i % 2 ? 0.79 : 1);
      const x = step * (i - 0.3) - mod(t * (0.88 + wind * 2.5) + odo * 0.035, step * 2);
      curtains.push([a['bank' + (i % 2)], x + dx * 5, y - size + 4, 5 * size, size]);
    }
    for (const item of curtains) {
      if (item[1] + item[3] > 0 && item[1] < w) c.drawImage(...item);
    }
    if (s.air) ceiling(s);
    else s.ceiling = null;
    c.fillStyle = gradient(c, y, h - y, mood.water);
    c.fillRect(0, y, w, h - y);
    for (const [img, x, , width, height] of curtains) reflection(s, img, x, y, width, height * 0.64, 0.57);
    c.fillStyle = gradient(c, y, 22 * f, [mood.sky[5], mood.sky[5] + '00']);
    c.fillRect(0, y, w, 22 * f);
    for (const [u, v, k, z, l] of points) {
      const depth = v ** 1.5,
        pulse = 0.5 + 0.5 * sin(t * (0.55 + k) + z * 41);
      const x = mod(u * (w + 110) - odo * (0.25 + 0.93 * depth) - t * depth * (3 + wind * 12), w + 110) - 55;
      const top = y + 6 + (h - y - 8) * depth;
      c.globalAlpha = (night ? 0.31 : 0.58) * pulse;
      c.fillStyle = night ? '#9fcef9' : '#edfffe';
      c.fillRect(x, top, (8 + 52 * depth) * (0.36 + 0.6 * l), 0.7 + 1.4 * depth);
      if (k > 0.43) {
        const focus = s.sun + (u + z - 1) * (26 + 136 * v) * f;
        c.globalAlpha = Math.max(0, sin(t * (1.4 + 2 * k) + 42 * l)) * 0.82 * s.sunlight;
        c.fillStyle = night ? '#f7dfbe' : '#fff9de';
        c.fillRect(focus, y + 3 + v * v * (h - y) * 0.88, 5 + 25 * v, 1 + depth);
      }
    }
    c.globalAlpha = 1;
    if (s.air) {
      if (s.animated) window.LPAtmosphere.bolt(c, s.air, w, y, t, f, true);
      window.LPAtmosphere.ripples(c, s.air, w, h, y, t, f);
    }
    const centreX = s.cx;
    const route = [
      [0, 0.64, s.gap ? w - s.gap * 0.45 : centreX + 110 * f],
      [1, 0.43, w * 0.25],
      [2 + (s.meta.day % 3), 0.33, w * 0.57],
    ];
    for (const [i, depth, base] of route.reverse()) {
      const island = a['islet' + i];
      const m = 30 * f * (0.3 + 0.57 * depth);
      const iw = (island.width * m) / 60,
        ih = (island.height * m) / 60;
      const x = mod(base + iw * 0.5 - odo * depth, w + iw) - iw + dx * depth * 20;
      const foot = y + (8 + 72 * depth) * f + dy * depth * 4;
      reflection(s, island, x, foot - 0.38 * m, iw, ih, 0.37);
      c.drawImage(island, x, foot - ih + 0.4 * m, iw, ih);
      if (i === 0 && (night || mood.lamps > 0.35)) {
        const lx = x + 7.59 * m,
          ly = foot - 8.34 * m;
        glow(c, lx, ly, 2 * m, '#ffedaac9');
        const beam = cos(t * 0.56) * m * 16;
        c.fillStyle = '#fff4bd38';
        c.beginPath();
        c.moveTo(lx, ly);
        c.lineTo(lx + beam, ly - m * 1.2);
        c.lineTo(lx + beam, ly + m * 1.4);
        c.fill();
      }
      if (i === 1) {
        c.save();
        c.translate(x + 6.93 * m, foot - 6.02 * m);
        c.rotate(t * (0.45 + wind * 1.1) + odo * 0.0005);
        for (let j = 0; j < 4; j++) {
          c.fillStyle = night ? '#878dd1' : '#fff7da';
          c.fillRect(0.7 * m, 0, 2.2 * m, 0.62 * m);
          c.fillStyle = night ? '#34395f' : '#88654b';
          c.fillRect(0, 0, 3 * m, 0.1 * m);
          c.rotate(Math.PI / 2);
        }
        c.restore();
      }
    }
    if (!night && (s.air?.gloom ?? 0) < 0.51) {
      c.lineWidth = 1.35 * f;
      c.strokeStyle = '#476b90ce';
      for (let i = 0; i < 4; i++) {
        const x = mod(0.66 * w + i * 31 * f - t * 15 - odo * 0.14, w + 60) - 30;
        const v = y * (0.49 + 0.028 * i) + sin(t * 0.6 + i) * 5;
        const tip = sin(t * 3.6 + i) * 4 * f;
        c.beginPath();
        c.moveTo(x - 9 * f, v + tip);
        c.quadraticCurveTo(x - 4 * f, v - 2 * f, x, v + 2 * f);
        c.quadraticCurveTo(x + 4 * f, v - 2 * f, x + 9 * f, v + tip);
        c.stroke();
      }
    }
  }

  function galaxy(s) {
    const { ctx: c, w, h, t, art: a, f, odo, horizon: y, dx, dy } = s;
    c.fillStyle = gradient(c, y - 110 * f, 120 * f, ['#d49de100', '#ffd9ff75']);
    c.fillRect(0, y - 110 * f, w, 120 * f);
    // The arc of the far line rises through the clouds.
    const path = (u) => [w * (0.16 + 1.78 * u - 1.09 * u * u), y * (1.05 - 0.02 * u - 1.19 * u ** 3)];
    c.strokeStyle = '#ffe5b561';
    c.lineWidth = 1.1 * f;
    c.beginPath();
    for (let i = 0; i <= 70; i++) c.lineTo(...path(i / 70));
    c.stroke();
    for (let i = 0; i < 31; i++) {
      const [x, top] = path(mod(i * 0.417 + t * 0.012, 1));
      spark(c, x, top, 1.6 + 1.5 * sin(t * 1.7 + i), '#ffdbaacc');
    }
    const tiny = mod(0.51 + t / 52, 1);
    const [x, top] = path(tiny),
      [u, v] = path(tiny + 0.001);
    c.save();
    c.translate(x, top);
    c.rotate(Math.atan2(v - top, u - x));
    glow(c, 0, 0, 20 * f, '#ffd99ea1');
    centered(c, a.train, 0, -6 * f, 24 * f);
    c.restore();
    sun(s);
    const gx = mod(w * 0.53 + 130 * f - t * 9 - odo * 0.19, w + 260 * f) - 130 * f + dx * 11;
    const gy = y * (0.32 + sin(t * 0.23) * 0.028) + dy * 6;
    centered(
      c,
      a.guest,
      gx,
      gy,
      ({ planet: 125, crane: 81, sleigh: 130, comet: 128, jelly: 55, lantern: 54 }[s.meta.guest] || 92) * f,
    );
    c.fillStyle = gradient(c, y, h - y, ['#dab5e8', '#7157ab', '#132787', '#0d1b6b']);
    c.fillRect(0, y, w, h - y);
    tile(c, a.sea, y - 6 * f, 190 * f, w, odo * 0.07 + t * 0.35);
    const ix = mod(w * 0.61 + 95 * f - odo * 0.43, w + 190 * f) - 95 * f + dx * 9;
    const iy = y - 53 * f + sin(t * 0.4) * 4 * f + dy * 4;
    centered(c, a.isle, ix, iy, 128 * f);
    if (s.meta.isle === 0) glow(c, ix + 4 * f, iy - 57 * f, 22 * f, '#ffda95bb');
    // Surface twice per crossing, leaving a glittering spray over the nose.
    const length = s.gap ? Math.min(244 * f, s.gap * 0.86) : 244 * f;
    const whaleX = s.gap ? w - s.gap * 0.46 : w * 0.83;
    const shift = mod(w - whaleX + t * 26 + odo * 0.31, w + 1.3 * length);
    const wx = w - shift + dx * 14;
    const u1 = (wx - whaleX) / (310 * f),
      u2 = (wx - w * 0.34) / (264 * f);
    const leap = Math.max(0, 1 - Math.min(u1 * u1, u2 * u2));
    const wy = y + (113 - 219 * leap) * f + sin(t * 1.55) * 7 * f + dy * 6;
    c.save();
    c.translate(wx, wy);
    c.rotate(0.16 * sin(t * 0.62) - Math.max(-1, Math.min(1, Math.abs(u1) < Math.abs(u2) ? u1 : u2)) * 0.38);
    centered(c, a.whale, 0, 0, length);
    c.restore();
    if (leap > 0.77) {
      for (let i = 0; i < 20; i++) {
        const q = mod(t * 0.63 + points[i][1], 1);
        const tx = wx - length * 0.29 + (points[i][0] - 0.5) * q * 74 * f;
        const ty = wy - (35 + 67 * q * (1.4 - q)) * f;
        spark(c, tx, ty, (1 - q) * 5 * f, i % 3 ? '#fff1cc' : '#e3d6ff');
      }
    }
    const bankTop = y + (20 + 3 * sin(t * 0.21)) * f,
      bottom = bankTop + 237 * f;
    tile(c, a.bank, bankTop, 237 * f, w, odo * 0.34 + t * 1.6);
    c.fillStyle = gradient(c, bottom - 19 * f, 19 * f, ['#112a8f00', '#112a8f']);
    c.fillRect(0, bottom - 19 * f, w, 20 * f);
    c.fillStyle = gradient(c, bottom, Math.max(1, h - bottom), ['#112a8f', '#0c1a66']);
    c.fillRect(0, bottom, w, Math.max(0, h - bottom));
  }

  function rails(s) {
    const { ctx: c, w, art: a, star, night, f, rail: y, odo, cx } = s;
    const m = 30 * f;
    if (star) {
      const gap = 64 * f;
      for (let x = -mod(odo, gap) - 23 * f; x < w; x += gap) c.drawImage(a.sleeper, x, y, 46 * f, 10 * f);
      c.fillStyle = gradient(c, y - 16 * f, 44 * f, ['#ffca8600', '#ffca865e', '#ffca8600']);
      c.fillRect(0, y - 16 * f, w, 44 * f);
      c.fillStyle = '#ffeec0df';
      c.fillRect(0, y - f, w, f * 1.6);
      c.fillRect(0, y + 8 * f, w, f * 1.8);
      for (let i = 0; i < 24; i++) {
        const p = mod(s.t * 0.48 + points[i][0], 1);
        spark(c, mod(w * points[i][2] - odo, w), y + (5 - 22 * p) * f, 3.8 * f * (1 - p), '#ffeeac');
      }
      if (s.q >= 8.7 && s.q <= 10.2) {
        const sx = cx + 180 * f;
        c.drawImage(a.signal, sx, y - 91 * f, 44 * f, 96 * f);
        glow(c, sx + 31 * f, y - 50 * f, 17 * f, '#ff6b7ddd');
      }
      return;
    }
    const step = 380 * f,
      first = mod(cx + 205 * f - odo, step) - step;
    c.strokeStyle = night ? '#1b2541d6' : '#41526bdd';
    c.lineWidth = 1.15 * f;
    for (let x = first; x < w; x += step) {
      c.beginPath();
      for (let j = 0; j < 2; j++) {
        const base = y - (176 + 9 * j) * f,
          left = x + 11 * j * f;
        c.moveTo(left, base);
        c.quadraticCurveTo(left + step * 0.5, base + 59 * f, left + step, base);
      }
      c.stroke();
    }
    for (let x = -mod(odo, 7.5 * m); x < w; x += 7.5 * m) c.drawImage(a.track, x, y - m, 7.5 * m + 0.4, m * 1.3);
    for (let x = first; x < w + step; x += step) {
      c.drawImage(a.pole, x - 0.95 * m, y - 7.4 * m, m * 2.4, m * 7.4);
    }
  }

  function sprite(s, index, x, y, k) {
    const col = index % 4,
      row = index >> 2;
    s.ctx.drawImage(
      s.art.koko,
      col * 232 + 1,
      row * 292 + 1,
      230,
      290,
      x - 115 * k,
      y - 287 * k,
      230 * k,
      290 * k,
    );
  }

  function rider(s, x, y) {
    const { ctx: c, t, f, art: a, star } = s;
    const size = 22 * f,
      img = star ? a.star : a.puff;
    const sw = (img.width * size) / (star ? 108 : 82.5),
      sh = (sw * img.height) / img.width;
    c.drawImage(img, x - (star ? sw * 0.5 : size), y - sh, sw, sh);
    const face = y - (star ? 0.84 : 0.68) * size;
    const blink = mod(t, 3.7) < 0.18;
    for (const side of [-1, 1]) {
      oval(c, x + side * 0.2 * size, face, 0.047 * size, (blink ? 0.023 : 0.082) * size, '#463856');
      oval(c, x + side * 0.35 * size, face + 0.09 * size, 0.066 * size, 0.05 * size, '#ff98aeb5');
    }
    c.beginPath();
    c.strokeStyle = '#5a436b';
    c.lineWidth = f;
    c.arc(x, face + 0.02 * size, 0.066 * size, 0, Math.PI);
    c.stroke();
  }

  function tram(s) {
    const { ctx: c, w, f, star, night, art: a, q, t, rail, cx } = s;
    if (q > 27) return;
    const m = 30 * f,
      train = a.train,
      count = star ? 82 : 60;
    const centre = q < 9 ? mix(-220 * f, cx, smooth(q / 9)) : mix(cx, w + 225 * f, smooth((q - 22) / 5));
    const x = centre - (star ? 5 : 5.2) * m;
    const y = rail + f * (sin(t * 11) * 0.36 + sin(t * 4.3) * 0.45);
    const left = star ? x : x - 0.4 * m,
      base = y + (star ? 6 : 3) * f;
    const tw = (train.width * m) / count,
      th = (train.height * m) / count;
    const speed =
      q < 9 ? 1 - smooth(q / 9) : q < 22 ? sin(Math.PI * clamp((q - 10.5) / 9.5)) : smooth((q - 22) / 4);
    if (star && speed > 0.05) {
      const colors = ['#ffdf9a', '#ffb0c8', '#e79bff', '#a39bff', '#86c4ff', '#86f0e6'];
      c.save();
      c.globalAlpha = 0.42 * speed;
      c.lineWidth = 12 * f;
      for (let j = 0; j < colors.length; j++) {
        const long = 320 * f * speed;
        const hue = c.createLinearGradient(x - long, y, x, y);
        hue.addColorStop(0, colors[j] + '00');
        hue.addColorStop(1, colors[j]);
        c.strokeStyle = hue;
        c.beginPath();
        const py = y - (92 - 12 * j) * f;
        c.moveTo(x + 9 * f, py);
        c.bezierCurveTo(
          x - long * 0.34,
          py + 33 * f * sin(t * 2.1),
          x - long * 0.7,
          py - 19 * f,
          x - long,
          py + 12 * f,
        );
        c.stroke();
      }
      c.restore();
    }
    if (!star) reflection(s, train, left, y, tw, th, 0.43);
    c.drawImage(train, left, base - th, tw, th);
    if (q >= 10.1 && q < 20.3) {
      const px = star ? 6 : 5.52,
        py = star ? 4.34 : 3.36;
      const sill = star ? 2.76 : 2.08;
      c.save();
      c.beginPath();
      c.rect(x + px * m, y - py * m, (star ? 1.54 : 1.32) * m, (py - sill) * m);
      c.clip();
      sprite(s, 7, x + (star ? 6.77 : 6.18) * m, y - sill * m + 2 * f, 0.235 * f);
      c.restore();
    }
    if (night || s.mood.lamps > 0.31) {
      const lx = x + (star ? 9.78 : 9.95) * m,
        ly = y - 1.77 * m;
      glow(c, lx, ly, m * 1.15, '#fff2c0e6');
      const g = c.createLinearGradient(lx, ly, lx + 8 * m, ly);
      g.addColorStop(0, '#ffe2a952');
      g.addColorStop(1, '#fff2c000');
      c.fillStyle = g;
      c.beginPath();
      c.moveTo(lx, ly);
      c.lineTo(lx + 8 * m, ly - m);
      c.lineTo(lx + 8 * m, ly + 1.9 * m);
      c.fill();
    }
    rider(s, x + (star ? 4.9 : 3.2) * m, y - (star ? 5.68 : 4.91) * m);
  }

  function platform(s, x, index, arrival) {
    const { ctx: c, art: a, f, t, q, w, night, star, foot } = s;
    const m = 30 * f;
    const [middle, seat, lx, ly, sx, sy, margin, low] = (star ? ROCK : PIER)[index];
    const img = star ? a.station : a['station' + index];
    const iw = (img.width * m) / (star ? 83.2 : 60),
      ih = (iw * img.height) / img.width;
    const start = x - middle * m,
      left = start - margin * m;
    if (left > w + 10 || left + iw < 0) return;
    if (!star) reflection(s, img, left, foot - low * m, iw, ih, 0.55);
    else {
      for (let i = 0; i < 19; i++) {
        const age = mod(points[i][1] + t * 0.19, 1);
        spark(
          c,
          x + (points[i][3] - 0.5) * (110 - 60 * age) * f,
          foot + (52 + 102 * age) * f,
          (4 - age * 3) * f,
          '#ffefae',
        );
      }
    }
    c.drawImage(img, left, foot + low * m - ih, iw, ih);
    if (s.air) window.LPAtmosphere.spray(c, s.air, left + iw * 0.1, foot - 1.43 * m, iw * 0.79, f, t);
    if (night || s.mood.lamps > 0.31) {
      glow(c, start + lx * m, foot - ly * m, m * 1.35, '#ffe5a7e6');
      glow(c, start + lx * m, foot - ly * m, m * 0.52, '#fff1bee0');
    }
    c.fillStyle = star ? '#322c68' : night ? '#543920' : '#285169';
    c.font = 'bold ' + Math.max(7, 11 * f) + 'px "Microsoft YaHei UI",sans-serif';
    c.textAlign = 'center';
    c.textBaseline = 'middle';
    c.fillText(star ? '星夜站' : '海风站', start + sx * m, foot - sy * m, 60 * f);
    if ((arrival && q < 20.3) || (!arrival && q >= 10.1)) return;
    const px = start + seat * m,
      py = foot - 1.2 * m;
    const door = x - (star ? 3.46 : 0.28) * m;
    let pose = 0,
      ground = py + 79 * 0.38 * f,
      centre = px;
    if ((q >= 9 && q < 10.1) || (q >= 20.3 && q < 21.5)) {
      const boarding = q < 10.1,
        v = boarding ? (q - 9) / 1.1 : (21.5 - q) / 1.2;
      const right = boarding === door > px;
      pose = (right ? 12 : 10) + (Math.floor(v * 5) % 2);
      centre = mix(px, door, v);
      ground = py - mix(star ? 0.12 : 0.35, 0.95, v) * m - Math.abs(sin(v * 5 * Math.PI)) * 3 * f;
    } else if (
      (q >= 7.8 && q < 9) ||
      (q >= 21.5 && q < 23) ||
      (s.pointer && Math.hypot(px - s.pointer[0], py - 35 * f - s.pointer[1]) < 60 * f)
    ) {
      pose = 8 + (Math.floor(t * 5) % 2);
      ground = py - (star ? 0.12 : 0.35) * m;
    } else if (s.air && s.animated && window.LPAtmosphere.strike(s.air, t) > 0.3) pose = 6;
    else if (!star && (s.rain > t || s.air?.rain > 0.22)) {
      pose = mod(t, 4.3) > 4.15 ? 15 : 5;
      if (s.air) ground = py - 0.3 * m;
    } else if (q >= 23 && q < 26) pose = 2;
    else if (mod(t, 4.3) > 4.15 || mod(t, 11) > 10.86) pose = 14;
    else if (q > 34 && night) pose = 3;
    else if (mod(t + 31, 15) > 11) pose = 1;
    sprite(s, pose, centre, ground, 0.38 * f);
  }

  const wallpaperScale = (w, h) => Math.max(0.18, Math.min(4, h / 875, w / 1070));
  const trimSize = (w, f) => Math.min(w * 0.12, 118 * f);
  function ornaments(s) {
    const { ctx: c, t, art: a, f, star, w, night, dy } = s;
    const d = trimSize(w, f);
    c.save();
    if (night && !star) c.globalAlpha = 0.75;
    c.drawImage(a.trim, 0, 0, 256, 256, 0, 0, d, d);
    c.drawImage(a.trim, 256, 0, 256, 256, w - d, 0, d, d);
    const hang = (img, x, scale, offset) => {
      c.save();
      c.translate(x, offset);
      const wind = s.air?.wind ?? 0;
      c.rotate((0.06 + 0.08 * wind) * sin(t * 1.52 + x) + 0.02 * sin(t * 0.31) + s.dx * 0.025 + 0.07 * wind);
      c.drawImage(img, (-img.width * scale) / 2, 0, img.width * scale, img.height * scale);
      c.restore();
    };
    hang(star ? a.dream : a.pendant, w - d * 0.61, f * 0.54, dy * 1.4 - 2);
    if (!star) hang(a.charm, w - d * 0.24, f * 0.42, dy - 4);
    c.restore();
  }

  function drift(s) {
    const { ctx: c, w, h, f, t, star, night, meta } = s;
    if (s.air) {
      window.LPAtmosphere.foreground(c, s.air, w, h, t, f, s.odo, true);
    } else if (s.rain > t) {
      c.globalAlpha = clamp((s.rain - t) / 2);
      c.strokeStyle = star ? '#c4ccff77' : '#d7ecff94';
      c.lineWidth = star ? 1.4 : 1;
      c.beginPath();
      for (const [u, v, b, k] of points.slice(0, star ? 13 : 135)) {
        const x = mod(u * w - t * (star ? 290 : 95) * f, w);
        const y = mod(v * h + t * (star ? 150 : 420) * (k + 0.72) * f, h);
        c.moveTo(x, y);
        c.lineTo(x + (star ? 55 : 4) * b * f, y - (star ? 31 : 18) * b * f);
      }
      c.stroke();
      c.globalAlpha = 1;
    } else if (star || meta.season === 3 || meta.season === 0) {
      const snow = meta.season === 3;
      c.fillStyle = snow ? '#fff' : '#fff0f1';
      for (let i = 0; i < (star ? 34 : 25); i++) {
        const [u, v, b, k, z] = points[i];
        const x = mod(u * w - t * (4 + b * 9) + sin(t * 0.5 + v * 9) * 13 - s.odo * z * 0.26, w + 24) - 12;
        const y = mod(v * h + t * (8 + 18 * k), h + 20) - 10;
        c.globalAlpha = (night ? 0.38 : 0.5) + b * 0.32;
        if (star) spark(c, x, y, (2.1 + 1.6 * sin(t * 1.3 + u * 31)) * f, '#ffdca8');
        else oval(c, x, y, (snow ? 1.5 : 3.9) * f, (0.85 + z) * f, snow ? '#ffffff' : '#ffe5f4');
      }
      c.globalAlpha = 1;
    }
    if (s.touch) {
      const [x, y, start] = s.touch;
      const u = clamp((t - start) / 1.65);
      if (u >= 1) {
        s.touch = null;
        return;
      }
      c.globalAlpha = (1 - u) ** 2;
      if (!star && y > s.horizon) {
        c.strokeStyle = '#ffffff';
        c.lineWidth = 2;
        for (let i = 1; i <= 3; i++) {
          c.beginPath();
          c.ellipse(x, y, (35 + 19 * i) * u, (9 + 5 * i) * u, 0, 0, TAU);
          c.stroke();
        }
      } else {
        for (let i = 0; i < 14; i++) {
          const angle = TAU * (i / 14 + points[i][1] * 0.04);
          const r = clamp(u * 1.6) * (19 + 53 * points[i][3]);
          spark(
            c,
            x + r * cos(angle),
            y + r * sin(angle) + u * u * 34,
            2 + 6 * points[i][0],
            star ? '#ffe09c' : '#fff',
          );
        }
      }
      c.globalAlpha = 1;
    }
  }

  // A foreground chat can keep the tram travelling. The scene only follows
  // activity flags; it never needs a conversation's text or starts a call.
  function advance(s, dt) {
    s.t += dt;
    const state = s.wallpaper ? null : window.LP?.state;
    const waiting = state?.page === 'chat' && !!state.busy;
    let q = mod(s.route, 42);
    if (waiting && q >= 27) {
      s.route += 42 - q;
      q = 0;
    }
    if (waiting && q <= 15.25) {
      const step = Math.min(15.25 - q, dt * (q < 9 ? 2.2 : 1.5));
      s.route += step;
      if (!step) s.extra += dt * 175;
    } else {
      s.route += dt * (waiting ? 2 : 1);
    }
    if (s.waiting && !waiting && state?.page === 'chat') {
      if (state.chatError) s.rain = s.t + 13;
      else {
        s.rain = 0;
        s.touch = [s.sun, s.horizon * 0.55, s.t];
      }
    }
    s.waiting = waiting;
  }

  function paint(s) {
    const { ctx: c, w, h, star, t, art: a, meta } = s;
    const f = (s.f = s.wallpaper
      ? wallpaperScale(w, h)
      : Math.max(0.32, Math.min(1.5, h / 900, w / 1210, s.gap ? Math.max(0.67, s.gap / 253) : 1.5)));
    const q = (s.q = mod(s.route, 42));
    const travel = smooth((q - 10.5) / 9.5);
    const distance = w + 430 * f;
    const round = Math.floor(s.route / 42);
    s.odo = distance * (round + travel) + s.extra * f;
    const which = star ? meta.station : (meta.station + round) % 3;
    const next = star ? which : (which + 1) % 3;
    const seats = star ? ROCK : PIER;
    const seat = (i) => (seats[i][1] - seats[i][0]) * 30 * f;
    const minimum = s.gap ? w - s.gap * 0.68 - mix(seat(which), seat(next), travel) : 0;
    const edge = s.wallpaper ? Math.max(w * 0.19, 254 * f) : 235 * f;
    const desired = Math.max(minimum, w - edge);
    if (s.wallpaper && s.midTarget == null)
      s.midTarget = s.boxes?.length ? window.LPAtmosphere.position(s.boxes, w, h, f, desired) : desired;
    const mid = s.wallpaper ? s.midTarget : desired;
    s.mid = s.mid == null || !s.wallpaper || !s.animated ? mid : mix(s.mid, mid, 1 - Math.exp(-4 * s.dt));
    s.cx = s.mid + s.dx * 10;
    const base = h - (star ? 110 : 56) * f + s.dy * 3;
    s.foot = base + (star ? sin(t * 0.55) * 2.2 * f : 0);
    s.rail = base - (star ? 45 : 36) * f;
    s.horizon = base - (star ? 196 : 218) * f;
    heavens(s);
    if (star) galaxy(s);
    else coast(s);
    if (s.air) {
      if (star && s.animated) window.LPAtmosphere.bolt(c, s.air, w, s.horizon, t, f);
      window.LPAtmosphere.haze(c, s.air, w, s.horizon, t, f);
    }
    rails(s);
    tram(s);
    platform(s, s.cx - travel * distance, which, false);
    platform(s, s.cx + (1 - travel) * distance, next, true);
    if (star) tile(c, a.bank, s.foot + (61 + 4 * sin(t * 0.27 + 2)) * f, 402 * f, w, s.odo * 1.12 + t * 4);
    drift(s);
    ornaments(s);
  }

  // The native wallpaper host controls its own clock. A surface has no
  // global listeners, so the next theme may decode behind the current one.
  function surface(container, theme, assets, wallpaper = true, climate = null) {
    if (!container || !assets?.images || !['sea-train', 'sea-train-night', 'star-train'].includes(theme)) {
      throw new Error('Invalid train scene');
    }
    const canvas = document.createElement('canvas');
    canvas.className = 'lp-train-scenery';
    canvas.dataset.line = theme;
    canvas.setAttribute('aria-hidden', 'true');
    container.append(canvas);
    const ctx = canvas.getContext('2d', { alpha: true });
    if (!ctx) {
      canvas.remove();
      throw new Error('Canvas unavailable');
    }
    const star = theme === 'star-train',
      night = theme !== 'sea-train';
    const { images, ...meta } = assets;
    const initial = climate?.sample();
    const baseMood = night ? NIGHT : DAY;
    const s = {
      wallpaper,
      canvas,
      ctx,
      star,
      night: star || (initial?.dark ?? night),
      mood: initial?.mood ?? baseMood,
      air: initial,
      lightKey: initial?.key ?? 'original',
      sources: {},
      meta,
      t: 0,
      route: 5.5,
      extra: 0,
      rain: 0,
      waiting: false,
      frame: 0,
      dx: 0,
      dy: 0,
      gap: 0,
      art: null,
      pointer: null,
      touch: null,
      abort: new AbortController(),
    };
    function resize(width, height, density) {
      s.w = width;
      s.h = height;
      s.midTarget = s.mid = null;
      s.ceiling = null;
      canvas.width = Math.max(1, Math.round(width * density));
      canvas.height = Math.max(1, Math.round(height * density));
      ctx.setTransform(canvas.width / width, 0, 0, canvas.height / height, 0, 0);
      ctx.imageSmoothingEnabled = true;
      ctx.imageSmoothingQuality = 'high';
    }
    // Regrade from the original channels. Prepare the light set across
    // existing frames, then swap sky, scenery and warm lamps together.
    let job = null;
    function illuminate(air, animated) {
      const key = air?.key ?? 'original';
      const mood = air?.mood ?? baseMood;
      const dark = star || (air?.dark ?? night);
      if (s.lightKey !== key) {
        if (job?.key !== key) {
          job = {
            key,
            art: { ...s.art },
            keys: Object.keys(s.sources),
            view: { air, mood, meta, night: dark, star },
          };
        }
        const deadline = performance.now() + 4;
        while (job.keys.length) {
          const id = job.keys.pop();
          job.art[id] = develop(s.sources[id], id, job.view);
          if (animated && s.painted && job.keys.length && performance.now() >= deadline) {
            s.air = air;
            return;
          }
        }
        s.art = job.art;
      }
      job = null;
      s.air = air;
      s.lightKey = key;
      s.night = dark;
      s.mood = mood;
    }
    function render(dt, air, animated = true) {
      s.dt = dt;
      s.animated = animated;
      if (climate) illuminate(air, animated);
      // Bilinear filtering avoids resampling hundreds of moving water strips
      // with a high-order filter at 4K. Keep the full physical pixel grid.
      if (wallpaper && canvas.width * canvas.height > 3000000) {
        ctx.imageSmoothingQuality = dt > 0 ? 'low' : 'high';
      }
      if (dt > 0) advance(s, dt);
      const targetX = s.pointer ? (s.pointer[0] / s.w) * 2 - 1 : 0;
      const targetY = s.pointer ? (s.pointer[1] / s.h) * 2 - 1 : 0;
      s.dx = mix(s.dx, targetX, 0.1);
      s.dy = mix(s.dy, targetY, 0.1);
      paint(s);
      s.painted = true;
      if (!canvas.dataset.ready) canvas.dataset.ready = 'true';
    }

    // Cancellation is checked before any pixel work so rapid theme changes
    // can't paint a stale scene or retain its decoded surfaces.
    const ready = Promise.all(
      Object.entries(images).map(async ([key, uri]) => {
        if (typeof uri !== 'string' || !uri.startsWith('data:image/webp;base64,'))
          throw new Error('Invalid scene texture');
        const img = new Image();
        img.src = uri;
        await img.decode();
        if (s.abort.signal.aborted) return null;
        if (
          climate &&
          (star
            ? key === 'sky'
            : /^(tower|puffy\d|bank\d|train|station\d|islet\d|pole|track|puff|koko)$/.test(key))
        )
          s.sources[key] = img;
        return [key, develop(img, key, s)];
      }),
    ).then((entries) => {
      if (s.abort.signal.aborted) return;
      s.art = Object.fromEntries(entries);
      return true;
    });
    return {
      state: s,
      canvas,
      ready,
      resize,
      paint: render,
      layout(boxes) {
        if (s.boxes === boxes) return false;
        s.boxes = boxes;
        s.midTarget = null;
        return true;
      },
      pointer(x, y) {
        s.pointer = x == null || y == null ? null : [x, y];
      },
      destroy() {
        s.abort.abort();
        canvas.remove();
        canvas.width = canvas.height = 1;
        job = null;
        s.ceiling = null;
        s.sources = null;
        s.art = null;
      },
    };
  }

  let live = null;
  function destroy() {
    if (!live) return;
    live.resize.disconnect();
    live.intersection.disconnect();
    live.visibility.disconnect();
    cancelAnimationFrame(live.frame);
    live.surface.destroy();
    live = null;
  }

  function mount(container, theme, assets, motionEnabled, climate) {
    destroy();
    let layer;
    try {
      layer = surface(container, theme, assets, false, climate);
    } catch {
      return;
    }
    const { state: s, canvas } = layer;
    live = s;
    s.surface = layer;
    const opts = { signal: s.abort.signal, passive: true };
    const animated = motionEnabled ?? !matchMedia('(prefers-reduced-motion: reduce)').matches;
    let visible = false,
      shown = true,
      last = null,
      dirty = true;
    s.atmosphere = (value) => {
      if (!climate?.set(value)) return;
      dirty = true;
      refresh();
    };
    s.pause = (value) => {
      s.suspended = value;
      refresh();
    };
    const allowed = () =>
      live === s && visible && shown && !s.suspended && !document.hidden && s.art && canvas.isConnected;
    function draw(now) {
      s.frame = 0;
      if (!allowed()) return;
      if (!dirty && last !== null && now - last < (document.hasFocus() ? 40 : 90)) {
        schedule();
        return;
      }
      if (dirty) {
        const rect = canvas.getBoundingClientRect();
        if (!rect.width || !rect.height) return;
        s.dpr = devicePixelRatio || 1;
        const density = Math.min(s.dpr, 2, Math.sqrt(2600000 / (rect.width * rect.height)));
        layer.resize(rect.width, rect.height, density);
        dirty = false;
      }
      layer.paint(
        last !== null && animated ? Math.min(0.12, (now - last) / 1000) : 0,
        climate?.sample(),
        animated,
      );
      last = now;
      if (animated) schedule();
    }
    function schedule() {
      if (!s.frame && allowed()) s.frame = requestAnimationFrame(draw);
    }
    function refresh() {
      if (allowed()) {
        if (dirty || animated) schedule();
      } else {
        cancelAnimationFrame(s.frame);
        s.frame = 0;
        last = null;
      }
    }
    const panel = container.id === 'ambience' && document.getElementById('page');
    // Keep the seat, moon and passing whale in the exposed part of a wide
    // settings view. Full-screen previews use the whole painting.
    function recompose() {
      const rect = canvas.getBoundingClientRect();
      const inset =
        panel && getComputedStyle(panel).visibility !== 'hidden'
          ? rect.right - panel.getBoundingClientRect().right
          : 0;
      const gap = inset >= 128 && inset < rect.width * 0.5 ? inset : 0;
      dirty ||= rect.width !== s.w || rect.height !== s.h || s.gap !== gap || s.dpr !== (devicePixelRatio || 1);
      s.gap = gap;
      refresh();
    }
    s.resize = new ResizeObserver(recompose);
    s.intersection = new IntersectionObserver((entries) => {
      visible = entries[entries.length - 1].isIntersecting;
      refresh();
    });
    s.resize.observe(canvas);
    if (panel) s.resize.observe(panel);
    s.intersection.observe(canvas);
    // IntersectionObserver covers clipping, off-screen and display:none.
    // CSS visibility and opacity don't change intersection geometry.
    const checkVisibility = () => {
      shown = canvas.checkVisibility
        ? canvas.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })
        : getComputedStyle(canvas).visibility !== 'hidden';
      recompose();
    };
    s.visibility = new MutationObserver(checkVisibility);
    for (let node = canvas; node; node = node.parentElement) {
      s.visibility.observe(node, {
        childList: node === document.body,
        attributes: true,
        attributeFilter: ['style', 'class', 'hidden', 'data-player', 'data-scene'],
      });
    }
    checkVisibility();
    document.addEventListener('visibilitychange', refresh, opts);
    window.addEventListener('resize', recompose, opts);
    if (animated) {
      window.addEventListener(
        'pointermove',
        (e) => {
          if (!allowed()) return;
          const r = canvas.getBoundingClientRect();
          s.pointer = [e.clientX - r.left, e.clientY - r.top];
        },
        opts,
      );
      document.documentElement.addEventListener('pointerleave', () => (s.pointer = null), opts);
      window.addEventListener(
        'pointerdown',
        (e) => {
          if (!allowed() || e.button !== 0 || e.target.closest('button,input,textarea,select,dialog,.card,a'))
            return;
          const r = canvas.getBoundingClientRect();
          s.touch = [e.clientX - r.left, e.clientY - r.top, s.t];
        },
        opts,
      );
    }

    return layer.ready
      .then(() => {
        if (live === s) refresh();
      })
      .catch(() => {
        if (live === s) destroy();
      });
  }
  window.LPTrain = {
    cornerSize: (w, h) => trimSize(w, wallpaperScale(w, h)),
    mount,
    destroy,
    surface,
    pause: (value) => live?.pause(value),
    atmosphere: (value) => live?.atmosphere(value),
  };
})();
