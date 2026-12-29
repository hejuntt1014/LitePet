(() => {
  'use strict';

  // Calendar and light are sampled by the scene's existing clock. This
  // module owns neither a timer, an observer, nor a host connection.
  const seasons = ['spring', 'summer', 'autumn', 'winter'];
  const times = { scene: null, clock: null, dawn: 5.95, day: 12, sunset: 18.15, night: 22.5 };
  const weather = {
    theme: {},
    clear: { cloud: 0.08, wind: 0.15 },
    cloud: { cloud: 0.68, wind: 0.3 },
    rain: { cloud: 0.87, rain: 0.74, wind: 0.36 },
    storm: { cloud: 1, rain: 1, storm: 0.9, wind: 0.68 },
    snow: { cloud: 0.72, snow: 0.84, wind: 0.22 },
    fog: { cloud: 0.45, fog: 0.78, wind: 0.09 },
  };
  const fields = ['wind', 'cloud', 'rain', 'snow', 'fog', 'storm'];
  const { sin, cos, PI } = Math;
  const TAU = 2 * PI;
  const clip = (v) => Math.min(1, Math.max(0, v));
  const mix = (a, b, x) => a + (b - a) * x;
  const blend = (a, b, t) => a.map((v, i) => mix(v, b[i], t));
  const ease = (x) => {
    x = clip(x);
    return x * x * (3 - 2 * x);
  };
  const wrap = (x, n = 1) => x - n * Math.floor(x / n);
  const rgb = (n) => [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  const packed = (c) => c.reduce((a, v) => (a << 8) + Math.round(clip(v / 255) * 255), 0);
  const color = (c) => '#' + packed(c).toString(16).padStart(6, '0');
  const luminance = ([r, g, b]) => r * 0.3 + g * 0.59 + b * 0.11;
  const noise = (n) => {
    let h = Math.imul((n + 119) ^ 0x9e3779b9, 0x85ebca6b);
    h = Math.imul(h ^ (h >>> 13), 0xc2b2ae35);
    return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
  };
  const points = Array.from({ length: 190 }, (_, i) => [0, 1, 2, 3, 4].map((j) => noise(i * 5 + j)));

  function normalize(value) {
    if (value == null) value = {};
    if (typeof value !== 'object' || Array.isArray(value)) return null;
    const { season = 'auto', time = 'scene', kind = 'theme' } = value;
    if (
      typeof time !== 'string' ||
      typeof kind !== 'string' ||
      (season !== 'auto' && !seasons.includes(season)) ||
      !Object.hasOwn(times, time) ||
      !Object.hasOwn(weather, kind)
    )
      return null;
    const config = { season, time, kind };
    for (const field of fields) {
      const n = value[field] ?? weather[kind][field] ?? 0;
      if (!Number.isFinite(n)) return null;
      config[field] = clip(n);
    }
    return config;
  }

  // Sea Train light keys. Sky colours, cloud shadows and the two incident
  // lights are independent of the diffuse and direct light on buildings.
  function light(sky, shade, high, low, a, b, deep, near, lit, dim, lamps, stars) {
    return {
      sky: sky.map(rgb),
      shade: shade.map(rgb),
      high: rgb(high),
      low: rgb(low),
      a,
      b,
      deep: rgb(deep),
      near: rgb(near),
      lit,
      dim,
      lamps,
      stars,
    };
  }
  const dawn = light(
    [0x5876c6, 0x8caae4, 0xd3c0e4, 0xffcdbc, 0xffe2ba, 0xfff4d6],
    [0x7f88c8, 0xb0a8d8, 0xe2c6dc],
    0xffe8d8,
    0xffd2a0,
    0.55,
    0.95,
    0x7ba0d2,
    0xeccfca,
    [1.05, 0.95, 0.88],
    [0.84, 0.82, 1],
    0.4,
    0,
  );
  const day = light(
    [0x1b63c4, 0x3d90e2, 0x86c8f3, 0xaedff6, 0xcdeff8, 0xeafaf6],
    [0x7ba4dc, 0xa9caf0, 0xd6e9fb],
    0xfffdf7,
    0xfff3dc,
    1,
    0.25,
    0x2f9fc6,
    0x8fe3df,
    [1, 1, 1],
    [1, 1, 1],
    0,
    0,
  );
  const gold = light(
    [0x3a62bb, 0x7b95dc, 0xd9a9c9, 0xffc39a, 0xffdba6, 0xffedb8],
    [0x7470b6, 0xa98fc8, 0xdcafca],
    0xffdcbb,
    0xffc680,
    0.5,
    1,
    0x7f7fc0,
    0xf3b9a8,
    [1.08, 0.9, 0.78],
    [0.8, 0.74, 0.98],
    0.55,
    0,
  );
  const sunset = light(
    [0x34479c, 0x7a72c0, 0xd48ab6, 0xff9b8b, 0xffc18a, 0xffe2a6],
    [0x5c55a2, 0x8f74b8, 0xc98fbc],
    0xf0b0b6,
    0xffb57c,
    0.42,
    1,
    0x6660ae,
    0xe39aa2,
    [1.06, 0.8, 0.74],
    [0.66, 0.6, 0.92],
    0.8,
    0.1,
  );
  const dusk = light(
    [0x14194f, 0x3a3589, 0x9a4f9c, 0xf47f83, 0xffb27c, 0xffdc9a],
    [0x35316f, 0x5e4792, 0x9565a8],
    0xc67fb2,
    0xffa27a,
    0.3,
    1,
    0x37357f,
    0xb5659a,
    [0.95, 0.68, 0.74],
    [0.5, 0.44, 0.8],
    1,
    0.65,
  );
  const blue = light(
    [0x0b1242, 0x232c78, 0x55479a, 0xa65f9f, 0xe08c9a, 0xffc3a0],
    [0x232a62, 0x40407f, 0x6a5698],
    0x9a86c4,
    0xe88f92,
    0.42,
    0.8,
    0x1f2766,
    0x6a568f,
    [0.72, 0.64, 0.86],
    [0.36, 0.38, 0.72],
    1,
    0.9,
  );
  const night = light(
    [0x060b2a, 0x122058, 0x203c7c, 0x2c5292, 0x3f6ea6, 0x5a8bb8],
    [0x14224f, 0x24407a, 0x3b5f9c],
    0xa3c8f0,
    0x6f94cf,
    0.55,
    0.3,
    0x0d1c4c,
    0x1f4a80,
    [0.5, 0.62, 0.92],
    [0.26, 0.34, 0.66],
    1,
    1,
  );
  const first = light(
    [0x101a54, 0x2b3f90, 0x6866b8, 0xc18cbc, 0xf5b4a8, 0xffdab4],
    [0x2f3a7c, 0x5a589c, 0x9478b4],
    0xc8a6d0,
    0xffb394,
    0.4,
    0.9,
    0x2a3a80,
    0x8d74a8,
    [0.82, 0.72, 0.88],
    [0.44, 0.46, 0.8],
    0.9,
    0.55,
  );
  const hours = [
    [0, night],
    [4, night],
    [5.22, first],
    [5.95, dawn],
    [7.8, day],
    [15.6, day],
    [17.2, gold],
    [18.15, sunset],
    [19.1, dusk],
    [19.9, blue],
    [21.2, night],
    [24, night],
  ];
  const stops = [0, 0.32, 0.57, 0.77, 0.91, 1];

  function palette(air) {
    const n = hours.findIndex(([t]) => t > air.hour);
    const [from, a] = hours[n - 1],
      [to, b] = hours[n];
    const u = clip((air.hour - from) / (to - from));
    const tint = (key) => blend(a[key], b[key], u);
    const scalar = (key) => mix(a[key], b[key], u);
    const shade = a.shade.map((c, i) => blend(c, b.shade[i], u));
    const stars = scalar('stars');
    const gloom = air.gloom;
    const snow = air.snow / Math.max(0.001, air.snow + air.rain + air.storm + 0.3 * air.cloud);
    const cloudColor = (c, weight) => {
      const value = luminance(c);
      const grey = blend(blend([0.64, 0.73, 0.84], [0.89, 0.98, 1.12], snow), [0.72, 0.84, 1.24], stars);
      const greyed = blend(
        c,
        grey.map((v) => v * value),
        gloom * mix(0.82, 1, snow),
      );
      return blend(
        greyed,
        greyed.map((v, i) => v * [0.42, 0.5, 0.64][i]),
        weight * air.storm * mix(1, 0.45, stars),
      );
    };
    const shadows = shade.map((c, i) => cloudColor(c, 1 - 0.2 * i));
    const sky = a.sky.map((c, i) => {
      const k = stops[i];
      const season = [
        [0xbfd0f2, 0xffe3ea, 0.2],
        [0x58b8ff, 0xffffd8, 0],
        [0x1673c4, 0xfff0d8, 0.2],
        [0x9fbbdc, 0xf2f3f8, 0.34],
      ][air.index];
      const ambient = blend(
        blend(c, b.sky[i], u),
        blend(rgb(season[0]), rgb(season[1]), k),
        season[2] * (1 - stars),
      );
      const top = blend(cloudColor(ambient, 1 - k * 0.9), shadows[1], gloom * mix(0.64, 0.2, k));
      return i === 5 ? blend(top, rgb(0xf3f1dc), air.storm * 0.42 * (1 - stars)) : top;
    });
    const deep = cloudColor(tint('deep'), 0.75);
    const near = cloudColor(tint('near'), 0.37);
    const water = Array.from({ length: 11 }, (_, i) => {
      const z = i / 10,
        h = 1 - 0.9 * z,
        idx = stops.findIndex((k) => k >= h);
      const reflection = blend(sky[idx - 1], sky[idx], (h - stops[idx - 1]) / (stops[idx] - stops[idx - 1]));
      return color(blend(reflection, blend(deep, near, z), 0.34 + 0.4 * z));
    });
    const strength = 1 - gloom * (0.18 - 0.14 * snow);
    return {
      sky: sky.map(color),
      stops,
      water,
      shade: shadows.map(packed),
      high: packed(cloudColor(tint('high'), 0.4)),
      low: packed(cloudColor(tint('low'), 0.22)),
      highGain: scalar('a'),
      lowGain: scalar('b'),
      stars: stars * (1 - gloom),
      lit: tint('lit').map((v) => v * strength),
      dim: tint('dim').map((v) => v * strength),
      lamps: Math.max(scalar('lamps'), gloom * 0.8),
      snow: Math.max(air.snow, air.index === 3 ? 0.38 : 0),
    };
  }

  // Stretch midday and midnight with the local season. Twilight still takes
  // roughly two hours as on the original railway.
  function daylight(d, ordinal) {
    const local = d.getHours() + d.getMinutes() / 60;
    const half = 6.1 + 1.2 * sin(((ordinal - 80) / 365.25) * TAU);
    const rise = 12 - half,
      set = 12 + half;
    const knots = [
      [0, 0],
      [rise - 1.6, 4],
      [rise, 5.6],
      [rise + 2.2, 7.8],
      [set - 3, 15.6],
      [set, 18.6],
      [set + 2.6, 21.2],
      [24, 24],
    ];
    const stop = knots.findIndex(([real]) => real > local);
    const [from, a] = knots[stop - 1],
      [to, b] = knots[stop];
    return mix(a, b, (local - from) / (to - from));
  }

  function create(theme, payload) {
    let config,
      stamp = '',
      minute = -1,
      view = null;
    function set(value) {
      const next = normalize(value);
      if (!next) return false;
      const key = JSON.stringify(next);
      if (key === stamp) return next.time === 'clock' && Math.floor(Date.now() / 60000) !== minute;
      config = next;
      stamp = key;
      minute = -1;
      return true;
    }
    function sample() {
      if (config.kind === 'theme' && config.season === 'auto' && config.time === 'scene') return null;
      const now = Math.floor(Date.now() / 60000);
      if (minute === now) return view;
      minute = now;
      const d = new Date(now * 60000);
      const ordinal =
        (Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) - Date.UTC(d.getFullYear(), 0, 0)) / 86400000;
      const index =
        config.season === 'auto'
          ? ordinal < 62 || ordinal >= 338
            ? 3
            : ordinal < 152
              ? 0
              : ordinal < 258
                ? 1
                : 2
          : seasons.indexOf(config.season);
      const nativeNight =
        theme === 'star-train' || theme === 'sea-train-night' || theme === 'xiaoke' || theme === 'abyss';
      const hour =
        config.time === 'clock' ? daylight(d, ordinal) : (times[config.time] ?? (nativeNight ? 22.5 : 12));
      const gloom = Math.max(
        config.rain * 0.89,
        config.storm,
        config.snow * 0.8,
        config.cloud * 0.45,
        config.fog * 0.55,
      );
      const dark = hour < 5.65 || hour >= 18.7;
      const lightingHour = hour >= 7.8 && hour <= 15.6 ? 12 : hour >= 21.2 || hour <= 4 ? 23 : hour;
      const key = [
        index,
        Math.round(lightingHour * 6),
        config.cloud,
        config.rain,
        config.storm,
        config.fog,
        config.snow,
      ].join('/');
      view = { ...config, index, hour, gloom, dark, key };
      if (index === 3 && config.kind === 'theme') view.snow = 0.34;
      view.mood = palette(view);
      return view;
    }
    if (!set(payload)) set({});
    return { set, sample };
  }

  function vertical(ctx, w, y, height, colors) {
    const fill = ctx.createLinearGradient(0, y, 0, y + height);
    colors.forEach((v, i) => fill.addColorStop(i / (colors.length - 1), v));
    ctx.fillStyle = fill;
    ctx.fillRect(0, y, w, height);
  }
  function halo(c, x, y, r, hex, opacity) {
    if (r <= 0 || opacity <= 0) return;
    const grad = c.createRadialGradient(x, y, 0, x, y, r);
    grad.addColorStop(0, hex);
    grad.addColorStop(1, hex + '00');
    c.globalAlpha = clip(opacity);
    c.fillStyle = grad;
    c.fillRect(x - r, y - r, 2 * r, 2 * r);
    c.globalAlpha = 1;
  }
  function haze(c, air, w, h, t, scale) {
    const amount = Math.max(air.fog, air.snow * 0.41, air.rain * 0.28);
    if (amount < 0.02) return;
    const color = air.dark ? '#acc9f0' : '#f3f6fe';
    const top = h - (85 + 50 * air.fog) * scale;
    c.globalAlpha = amount * (air.dark ? 0.38 : 0.73);
    vertical(c, w, top, (130 + 92 * air.fog) * scale, [color + '00', color + 'c8', color, color + '00']);
    if (air.fog > 0.04) {
      c.globalAlpha = air.fog * 0.28;
      vertical(c, w, 0, h, [color + '2c', color + '76', color]);
      for (let i = 0; i < 3; i++) {
        const x = (0.16 + 0.34 * i + 0.16 * sin(t * 0.08 + i * 4)) * w;
        halo(c, x, h + sin(t * 0.13 + i) * 27 * scale, Math.max(135 * scale, w * 0.26), color, air.fog * 0.24);
      }
    }
    c.globalAlpha = 1;
  }

  // Large gradients are static for a given minute of light. Put them on
  // the still plate, leaving the original animation canvas transparent.
  function photoTint(air) {
    if (!air) return '';
    const layers = [];
    const alpha = (c, v) =>
      c +
      Math.round(clip(v) * 255)
        .toString(16)
        .padStart(2, '0');
    const wash = (stops) => layers.push('linear-gradient(' + stops.join(',') + ')');
    const { mood } = air;
    if (air.fog > 0.025) {
      const hue = air.dark ? '#afc7e9' : '#eff7ff';
      wash([alpha(hue, 0.09 * air.fog), alpha(hue, 0.54 * air.fog) + ' 63%', alpha(hue, 0) + ' 91%']);
    }
    if (air.cloud > 0.09) {
      const col = color(rgb(mood.shade[2]));
      for (let i = 0; i < 4; i++) {
        const x = 12 + i * 27,
          y = 8 + 18 * points[i][2];
        layers.push(
          'radial-gradient(ellipse 26% 19% at ' +
            x +
            '% ' +
            y +
            '%, ' +
            alpha(col, 0.18 * air.cloud) +
            ', ' +
            col +
            '00)',
        );
      }
    }
    if (air.gloom > 0.01)
      wash([
        alpha(color(rgb(mood.shade[0])), air.gloom * 0.42),
        alpha(color(rgb(mood.shade[1])), air.gloom * 0.22),
        alpha(mood.sky[5], air.gloom * 0.1),
      ]);
    if (air.time !== 'scene') {
      const strength = air.dark ? 0.4 : air.time === 'day' ? 0.12 : 0.27;
      wash([mood.sky[0], mood.sky[2], mood.sky[4], mood.water[7]].map((col) => alpha(col, strength)));
    }
    if (air.season !== 'auto') {
      const tint = ['#ffc3db', '#84dffd', '#ffba70', '#b9dcff'][air.index];
      wash([tint + '1c', tint + '09', tint + '1c']);
    }
    return layers.join(',');
  }

  function starTint(c, air, w, h) {
    const { mood } = air;
    if (air.season !== 'auto') {
      const hue = ['#ffc3db', '#84dffd', '#ffba70', '#b9dcff'][air.index];
      c.globalAlpha = 0.05;
      vertical(c, w, 0, h, [hue, hue + '46', hue]);
    }
    if (air.time !== 'scene') {
      c.globalAlpha = air.dark ? 0.16 : 0.48;
      vertical(c, w, 0, h, [mood.sky[0], mood.sky[2], mood.sky[4], mood.water[7]]);
    }
    if (air.gloom > 0.01) {
      c.globalAlpha = air.gloom * 0.43;
      vertical(c, w, 0, h, [color(rgb(mood.shade[0])), color(rgb(mood.shade[1])) + '99', mood.sky[5] + '35']);
    }
    c.globalAlpha = 1;
  }

  // One diffuse local pulse per strike. The line and its glow fade together;
  // no whole-screen white layer, secondary strobe or detached timer.
  const quiet = matchMedia('(prefers-reduced-motion: reduce)');
  function strike(air, t) {
    if (quiet.matches || air.storm < 0.12) return 0;
    const n = Math.floor(t / 13);
    const age = t - n * 13 - 1.8 - noise(n + 361) * 6;
    return ease(age / 0.18) * ease((1.35 - age) / 1.17) * air.storm;
  }
  function bolt(c, air, w, h, t, scale, sea = false) {
    const alpha = strike(air, t) * (sea ? 0.8 : 0.34);
    if (alpha < 0.005) return;
    const seed = 179 * Math.floor(t / 13);
    const left = (0.34 + 0.48 * noise(seed + 3)) * w,
      y0 = h * 0.21;
    const distance = (noise(seed + 6) - 0.5) * h * 0.31;
    const y1 = sea ? h : h * 0.74;
    const tip = left + distance;
    c.save();
    halo(c, left, y0, h * 0.24, '#ddcdff', alpha * 0.4);
    halo(c, tip, y1, h * 0.072, '#daf3ff', alpha * 0.51);
    const track = [];
    for (let i = 0; i <= 27; i++) {
      const u = i / 27;
      const jitter = (noise(seed + i * 5) - 0.5) * h * 0.061 * sin(PI * u);
      const x = mix(left, tip, u) + sin(u * 17) * h * 0.015 * sin(PI * u) + jitter;
      track.push([x, mix(y0, y1, u)]);
    }
    c.lineJoin = 'round';
    c.beginPath();
    for (const [x, y] of track) c.lineTo(x, y);
    c.strokeStyle = '#c3baff';
    c.globalAlpha = alpha * 0.32;
    c.lineWidth = 5 * scale;
    c.stroke();
    c.strokeStyle = '#e8f9ff';
    c.globalAlpha = alpha;
    c.lineWidth = Math.max(0.85, 1.5 * scale);
    c.stroke();
    c.lineWidth = Math.max(0.62, 0.82 * scale);
    c.globalAlpha = alpha * 0.65;
    c.beginPath();
    for (const i of [5, 12, 19]) {
      const [x, y] = track[i];
      c.moveTo(x, y);
      for (let k = 1; k < 6; k++)
        c.lineTo(
          x + (k + noise(seed + i + k)) * (i % 2 ? 0.027 : -0.033) * h,
          y + k * h * 0.022 + noise(seed + 7 * i + k) * h * 0.031,
        );
    }
    c.stroke();
    if (sea) {
      c.fillStyle = '#d7e1ff';
      for (let i = 0; i < 15; i++) {
        const u = i / 15;
        c.globalAlpha = alpha * 0.44 * (1 - u);
        c.fillRect(
          tip + (noise(i + seed) - 0.6) * (18 + 44 * u) * scale,
          y1 + 4 * i * scale,
          (6 + 12 * noise(i * 6)) * scale,
          1.3 * scale,
        );
      }
    }
    c.restore();
  }

  function ripples(c, air, w, h, horizon, t, k) {
    if (air.rain < 0.02) return;
    c.save();
    c.lineWidth = Math.max(0.65, k * 0.87);
    c.strokeStyle = air.dark ? '#cde1ff' : '#f6fcff';
    for (let i = 0; i < 44; i++) {
      const time = t * 1.22 + points[i][0],
        u = wrap(time);
      const step = i + Math.floor(time) * 47;
      const depth = noise(step);
      const r = (2.6 + 15 * u) * (0.34 + depth) * k;
      c.globalAlpha = 0.51 * (1 - u) * air.rain;
      c.beginPath();
      c.ellipse(noise(step + 372) * w, mix(horizon, h, depth), r, r * 0.26, 0, 0, TAU);
      c.stroke();
    }
    c.restore();
  }

  function spray(c, air, x, y, width, f, t) {
    if (air.rain < 0.18) return;
    c.save();
    c.lineWidth = Math.max(0.7, 0.88 * f);
    c.strokeStyle = '#f5fdff';
    for (let i = 0; i < 18; i++) {
      const phase = t * 1.77 + points[i][2],
        u = wrap(phase) * 2.3;
      if (u >= 1) continue;
      const here = x + noise(i + Math.floor(phase) * 43) * width;
      const spread = (1 + 6 * u) * f,
        rise = (1 + 8 * u * (1.5 - u)) * f;
      c.globalAlpha = air.rain * 0.68 * (1 - u);
      c.beginPath();
      for (const d of [-1, 0.1, 1]) {
        c.moveTo(here + d * spread * 0.5, y - rise * 0.65);
        c.lineTo(here + d * spread, y - rise * (1.25 - 0.35 * Math.abs(d)));
      }
      c.stroke();
    }
    c.restore();
  }

  function precipitation(c, air, w, h, t, scale, odo, amount) {
    if (air.rain > 0.01) {
      const lean = 0.08 + 0.4 * air.wind;
      c.strokeStyle = air.dark ? '#cfddff' : '#f7fcff';
      c.lineCap = 'round';
      for (let group = 0; group < 2; group++) {
        const n = (group ? 72 : 112) * (0.4 + 0.6 * air.rain);
        c.lineWidth = Math.max(0.52, (group ? 1.22 : 0.73) * scale);
        c.globalAlpha = (group ? 0.47 : 0.28) * air.rain * amount;
        c.beginPath();
        for (let i = 0; i < n; i++) {
          const [a, b, x, m, z] = points[group * 114 + i];
          const u = wrap(t * ((group ? 1.46 : 1.01) + a * 0.43) + b);
          const length = (group ? 28 : 14) * (0.7 + 0.6 * m) * scale;
          const left = wrap(x * (w + 68) - u * lean * h * 0.63 - odo * (0.2 + 0.2 * z), w + 68) - 34;
          const top = u * (h + 54) - 44;
          c.moveTo(left, top);
          c.lineTo(left - length * lean, top + length);
        }
        c.stroke();
      }
    }
    if (air.snow > 0.01) {
      c.fillStyle = '#f8fcff';
      for (let group = 0; group < 3; group++) {
        c.beginPath();
        c.globalAlpha = (0.5 + 0.18 * group) * air.snow * amount;
        const count = Math.floor((0.36 + 0.64 * air.snow) * points.length);
        for (let i = group; i < count; i += 3) {
          const [a, b, x, n, z] = points[i];
          const near = (group + a) / 3;
          const y = wrap(t * (0.038 + 0.072 * near) + b) * (h + 16) - 8;
          const blow = t * (7 + 63 * air.wind) * (0.34 + near) + odo * (0.2 + 0.5 * near);
          const dx = sin(t * (0.67 + n) + z * 29) * (6 + 13 * near) * scale;
          const cx = wrap(x * (w + 36) + dx - blow, w + 36) - 18;
          const r = Math.max(0.68, scale * (0.95 + 2.1 * near));
          c.moveTo(cx + r, y);
          c.arc(cx, y, r, 0, TAU);
        }
        c.fill();
      }
    }
  }

  function leaves(c, air, w, h, t, f, amount) {
    const autumn = air.index === 2;
    const n = (autumn ? 20 : 29) * (1 - 0.78 * air.rain) * (1 - air.snow);
    const gust = 0.52 + 1.54 * air.wind;
    const colors = autumn
      ? ['#cc4225', '#ec7b2d', '#ffb32e', '#e04d26']
      : ['#ffb8d6', '#ffdae4', '#ff9fc0', '#ffe6ee'];
    for (let i = 0; i < n; i++) {
      const [a, b, x, v, z] = points[i + 40];
      const phase = t * (1.05 + a * 0.76) + b * TAU;
      const u = wrap(t * (0.037 + v * 0.045) * Math.sqrt(gust) + b);
      const cx = wrap(x * (w + 58) + sin(phase) * 13 - u * (130 + 108 * z) * gust, w + 58) - 29;
      const cy = u * (h + 54) - 27;
      const r = (autumn ? 7.2 : 4.9) * f * (0.64 + 0.72 * z);
      c.save();
      c.translate(cx, cy);
      c.rotate(phase * 0.74);
      c.scale(r, r * (0.24 + 0.76 * Math.abs(cos(phase))));
      c.globalAlpha = amount * 0.94;
      c.fillStyle = colors[i % 4];
      c.beginPath();
      if (autumn) {
        c.moveTo(-1, 0.2);
        c.lineTo(-0.38, -0.24);
        c.lineTo(-0.42, -0.88);
        c.lineTo(0.07, -0.56);
        c.lineTo(0.58, -0.93);
        c.lineTo(0.53, -0.32);
        c.lineTo(1, 0.05);
        c.lineTo(0.35, 0.3);
        c.lineTo(0.38, 0.97);
        c.lineTo(-0.12, 0.53);
        c.lineTo(-0.67, 0.79);
        c.lineTo(-0.45, 0.22);
      } else {
        c.moveTo(-1, 0);
        c.bezierCurveTo(-0.55, -0.92, 0.54, -1.01, 1, -0.36);
        c.lineTo(0.69, 0);
        c.lineTo(0.98, 0.38);
        c.bezierCurveTo(0.35, 0.94, -0.63, 0.68, -1, 0);
      }
      c.closePath();
      c.fill();
      c.restore();
    }
  }

  function foreground(c, air, w, h, t, scale, odo = 0, rail = false) {
    c.save();
    const f = Math.max(0.47, Math.min(1.8, scale));
    const amount = rail ? 1 : 0.73;
    if (air.index === 0 || air.index === 2) leaves(c, air, w, h, t, f, amount);
    if (air.index === 1 && air.gloom < 0.54) {
      for (let i = 0; i < 19; i++) {
        const [a, b, x, v, z] = points[i + 20];
        const pulse = 0.48 + 0.52 * sin(t * (1.18 + z) + i);
        const cx = x * w + sin(t * 0.29 + v * 9) * 28 * f,
          cy = h * (0.64 + b * 0.25) + cos(t * 0.42 + i) * 14 * f;
        if (air.dark) halo(c, cx, cy, 9 * f, '#d6ff8a', pulse * 0.63 * amount);
        c.globalAlpha = pulse * 0.81 * amount;
        c.fillStyle = air.dark ? '#edffb8' : '#fffbcd';
        c.beginPath();
        c.arc(cx, cy, (0.94 + a) * f, 0, TAU);
        c.fill();
      }
    }
    if (air.index === 3 && air.snow < 0.01 && air.rain < 0.01) {
      c.fillStyle = air.dark ? '#bff1ff' : '#fffef8';
      for (let i = 0; i < 18; i++) {
        const [x, y, z, b] = points[i + 55];
        c.globalAlpha = (0.15 + 0.52 * sin(t * (0.64 + z) + i) ** 4) * amount;
        const cx = wrap(x * w - t * (2 + air.wind * 6), w),
          cy = y * h + 5 * sin(t * 0.49 + i);
        c.fillRect(cx, cy, (1.3 + b * 2) * f, 1.2 * f);
        c.fillRect(cx + 1.2 * f, cy - 0.85 * f, 0.85 * f, 3 * f);
      }
    }
    precipitation(c, air, w, h, t, f, odo, amount);
    c.restore();
  }
  function position(boxes, w, h, f, desired) {
    if (!boxes?.length) return desired;
    const low = h - 408 * f;
    const spans = boxes
      .filter((b) => b.y + (b.fold ? 40 : b.h) > low && b.y < h && b.x < w && b.x + b.w > 0)
      .map((b) => [Math.max(0, b.x - 12), Math.min(w, b.x + b.w + 12)])
      .sort((a, b) => a[0] - b[0]);
    if (!spans.length) return desired;
    const half = 230 * f;
    if (spans.every(([a, b]) => a >= desired + half || b <= desired - half)) return desired;
    let edge = Math.min(176, 0.12 * w),
      start = edge,
      space = 0;
    spans.push([w, w]);
    for (const [a, b] of spans) {
      if (a - edge > space) {
        start = edge;
        space = a - edge;
      }
      edge = Math.max(edge, b);
    }
    return space > half ? start + space / 2 : desired;
  }

  window.LPAtmosphere = {
    normalize,
    create,
    photoTint,
    starTint,
    bolt,
    strike,
    haze,
    ripples,
    spray,
    foreground,
    position,
  };
})();
