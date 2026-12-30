(() => {
  'use strict';

  const root = document.documentElement;
  const host = document.getElementById('wallpaper') || document.body.appendChild(document.createElement('div'));
  host.id = 'wallpaper';
  host.setAttribute('aria-hidden', 'true');
  const profiles = new Set(['high', 'standard', 'eco']);
  const plains = new Set(['default', 'pink', 'paper']);
  const rails = new Set(['sea-train', 'sea-train-night', 'star-train']);
  const photos = new Set([
    'system',
    'terminal',
    'winter',
    'frost',
    'spring',
    'summer',
    'autumn',
    'kawaii',
    'xiaoke',
    'abyss',
    'cloud-post',
  ]);
  let active = null,
    pending = null,
    serial = 0;
  let ready = false,
    paused = false,
    error = '';
  let settings = { quality: 'standard', effects: true };

  function status(value, reason = '') {
    ready = value;
    error = reason;
    root.dataset.ready = String(ready);
    root.dataset.paused = String(paused);
    root.dataset.theme = active?.theme || '';
    root.dataset.quality = settings.quality;
    root.dataset.effects = String(settings.effects);
    if (reason) root.dataset.error = reason;
    else delete root.dataset.error;
  }

  // Scalable shapes keep the palette-only wallpapers crisp at any pixel
  // density. They are painted once; only the transparent weather layer moves.
  function decorate(container, theme, key) {
    const id = 'paper-' + key;
    const gradient = (name, colors, vector = 'x1="0" y1="0" x2="1" y2="1"') =>
      '<linearGradient id="' +
      id +
      name +
      '" ' +
      vector +
      '>' +
      colors
        .map((color, i) => '<stop offset="' + i / (colors.length - 1) + '" stop-color="' + color + '"/>')
        .join('') +
      '</linearGradient>';
    const url = (name) => 'url(#' + id + name + ')';
    const path = (d, fill, opacity = 1, stroke = 'none') =>
      '<path d="' + d + '" fill="' + fill + '" opacity="' + opacity + '" stroke="' + stroke + '"/>';
    let defs, painting;
    if (theme === 'paper') {
      defs =
        gradient('sun', ['#fffbdb', '#ffe5a1'], 'x1="0" y1="0" x2="0" y2="1"') +
        gradient('ridge', ['#daab6b', '#fbde9e', '#e2ab6d']) +
        gradient('dusk', ['#ab704d', '#d7965a', '#bf7045']);
      const ridges = [
        ['M-40 502 Q225 433 430 550 T840 512 Q966 404 1137 455 T1440 421 Q1575 368 1720 385', '#e5b579', 0.42],
        ['M-40 539 Q180 492 388 580 T970 554 Q1270 471 1390 526 T1720 417', url('ridge'), 0.85],
        ['M-40 576 Q222 526 420 629 C698 776 921 514 1147 592 S1484 582 1720 469', '#f9ddaa', 0.9],
        ['M-40 601 Q306 542 518 724 Q675 789 1020 669 C1313 565 1388 783 1720 533', url('ridge'), 0.97],
        ['M-40 682 C290 604 443 828 799 786 S1077 664 1312 737 Q1536 767 1720 606', '#e9bd87', 1],
        ['M-40 760 Q211 638 532 827 C893 1043 1146 643 1442 770 Q1612 813 1720 716', url('dusk'), 0.54],
        ['M-40 854 Q95 747 359 858 T893 902 Q1163 812 1430 850 T1720 818', url('dusk'), 0.92],
      ];
      painting =
        '<circle cx="1190" cy="363" r="149" fill="' +
        url('sun') +
        '"/>' +
        '<circle cx="1190" cy="363" r="175" fill="none" stroke="#fff2cf" opacity=".67"/>' +
        ridges.map(([line, fill, alpha]) => path(line + ' V1000 H-40Z', fill, alpha, '#ffebc5')).join('');
    } else if (theme === 'pink') {
      defs =
        gradient('silk', ['#fff4f4', '#f7bad8', '#df7ca9', '#bf4e88']) +
        gradient('rose', ['#fff6f0', '#fbc7d1', '#ec8da8', '#da6d98']) +
        gradient('shade', ['#ffdee7', '#eda6c9', '#c078aa', '#a7578e']);
      const petal = 'M0 0 C-162 -95 -364 -413 -171 -530 C52 -664 320 -433 237 -223 Q190 -95 0 0Z';
      const petals = (scale, angle, count) => {
        let stack = '';
        for (let i = 0; i < count; i++) {
          const turn = angle + i * (360 / count);
          const paint = url(['silk', 'rose', 'shade', 'rose'][i % 4]);
          stack +=
            '<g transform="rotate(' +
            turn +
            ') scale(' +
            scale +
            ')">' +
            path(petal, paint, 0.62, '#fff6fe') +
            path('M0 0 C204 -236 117 -437 -63 -498 Q328 -384 0 0Z', '#fff6f6', 0.21) +
            '</g>';
        }
        return stack;
      };
      painting =
        '<g transform="translate(1190 528) rotate(-13)">' +
        petals(1.18, 6, 8) +
        petals(0.77, 29, 7) +
        petals(0.43, 68, 6) +
        petals(0.21, 79, 5) +
        '<circle r="23" fill="#ffdfd0" opacity=".67"/></g>';
    } else {
      defs =
        gradient('azure', ['#84c9ff', '#528eef', '#466ed7', '#b1b7f8']) +
        gradient('blue', ['#caedff', '#81cdff', '#548aed', '#536cd7']) +
        gradient('mist', ['#e3f7ff', '#e7f1ff', '#bfcafc']) +
        gradient('light', ['#ffffff', '#b9e8ff', '#869bfa']);
      const folds = [
        ['M-60 700 C341 951 464 795 778 401 S1287 -124 1770 168', 'mist', 0.92],
        ['M-60 832 C571 1091 546 164 1125 166 S1435 540 1770 68', 'light', 0.97],
        ['M-60 891 C526 1040 663 102 1093 213 C1389 288 1471 782 1770 213', 'azure', 0.74],
        ['M-60 932 C705 866 721 138 1054 274 S1339 955 1770 374', 'blue', 1],
        ['M-60 995 C402 740 801 885 920 554 C1002 321 923 227 1056 276 S1329 838 1770 488', 'azure', 0.88],
        ['M-60 994 C379 731 730 745 956 803 C1238 877 1300 395 1770 342', 'light', 0.78],
        ['M-60 1015 C343 757 740 798 949 884 S1357 503 1770 470', 'mist', 0.84],
      ];
      painting = folds
        .map(([line, fill, opacity]) => path(line + ' V1040 H-60Z', url(fill), opacity, '#e4f7ff'))
        .join('');
    }
    container.insertAdjacentHTML(
      'afterbegin',
      '<svg class="lp-wallpaper-drawing" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1680 960" preserveAspectRatio="xMidYMid slice"><defs>' +
        defs +
        '</defs>' +
        painting +
        '</svg>',
    );
  }

  function check(theme, assets) {
    if (!assets?.palette || (assets.id && assets.id !== theme)) return false;
    if (plains.has(theme)) return true;
    if (photos.has(theme))
      return typeof assets.image === 'string' && assets.image.startsWith('data:image/jpeg;base64,');
    return rails.has(theme) && !!assets.train?.images;
  }

  function remove(layer) {
    if (!layer) return;
    layer.playback?.destroy();
    layer.node.remove();
  }

  function atmosphere(payload) {
    const config = window.LPAtmosphere?.normalize(payload);
    if (!config) return false;
    settings.atmosphere = config;
    active?.playback.atmosphere(config);
    pending?.playback.atmosphere(config);
    return true;
  }

  function layout(boxes) {
    if (!Array.isArray(boxes)) return false;
    const valid = [];
    for (const item of boxes.slice(0, 2048)) {
      if (!item || ![item.x, item.y, item.w, item.h].every(Number.isFinite) || item.w <= 0 || item.h <= 0)
        continue;
      const { x, y, w, h } = item;
      valid.push({ x, y, w, h, fold: !!item.fold });
    }
    settings.boxes = valid;
    active?.playback.layout(valid);
    pending?.playback.layout(valid);
    return true;
  }

  function configure(input) {
    if (Object.hasOwn(input, 'atmosphere')) {
      settings.atmosphere = window.LPAtmosphere?.normalize(input.atmosphere) ?? {};
    }
    if (profiles.has(input.quality) && settings.quality !== input.quality) {
      settings.quality = input.quality;
      delete settings.fps;
    }
    if (Number.isFinite(input.fps)) settings.fps = Math.round(Math.min(60, Math.max(1, input.fps)));
    else if (input.fps === null) delete settings.fps;
    if (typeof input.effects === 'boolean') settings.effects = input.effects;
    if (typeof input.paused === 'boolean') paused = input.paused;
  }

  // Keep the previous image as the top layer until the replacement has
  // decoded and painted. A canceled load cannot remove the new selection.
  async function present(layer, assets) {
    let loaded = false;
    try {
      layer.playback = window.LPScene.mount(layer.node, layer.theme, assets, {
        ...settings,
        paused,
        wallpaper: true,
        onFrame: () => {
          layer.frames++;
        },
      });
      loaded = await layer.playback.ready;
    } catch {
      loaded = false;
    }
    if (layer !== pending) return false;
    pending = null;
    if (!loaded || layer.frames === 0) {
      remove(layer);
      active?.playback.pause(paused);
      status(false, 'scene_load_failed');
      return false;
    }
    const old = active;
    active = layer;
    remove(old);
    status(true);
    window.dispatchEvent(new Event('lite-scene-ready'));
    window.LiteSky?.fit();
    return true;
  }

  async function apply(input = {}) {
    const assets = input.assets;
    const theme = input.theme || assets?.id || pending?.theme || active?.theme;
    if (!assets && (pending || active)?.theme === theme && theme) {
      configure(input);
      const layer = pending || active;
      layer.playback.configure(settings);
      layer.playback.pause(paused);
      status(!pending);
      return pending ? pending.result : true;
    }
    if (!check(theme, assets)) {
      status(false, 'invalid_scene');
      return false;
    }
    configure(input);
    remove(pending);
    active?.playback.pause(true);
    const node = document.createElement('div');
    node.className = 'lp-wallpaper-layer';
    node.dataset.theme = theme;
    node.dataset.dark = String(!!assets.dark);
    const bg = assets.palette.bg;
    if (typeof bg === 'string' && /^#[\da-f]{6}$/i.test(bg)) node.style.setProperty('--bg', bg);
    if (plains.has(theme)) decorate(node, theme, ++serial);
    host.prepend(node);
    const layer = (pending = { node, theme, palette: assets.palette, frames: 0 });
    status(false);
    layer.result = present(layer, assets);
    return layer.result;
  }

  function pause(value = true) {
    paused = !!value;
    active?.playback.pause(paused || !!pending);
    pending?.playback.pause(paused);
    root.dataset.paused = String(paused);
  }

  function pointer(x, y) {
    if (paused || !settings.effects || !active || pending) return;
    const inside =
      Number.isFinite(x) && Number.isFinite(y) && x >= 0 && y >= 0 && x < innerWidth && y < innerHeight;
    active.playback.pointer(inside ? x : null, inside ? y : null);
  }

  function destroy() {
    remove(pending);
    remove(active);
    active = pending = null;
    paused = false;
    settings = { quality: 'standard', effects: true };
    status(false);
  }

  window.LiteWallpaper = {
    apply,
    atmosphere,
    layout,
    pause,
    pointer,
    destroy,
    get ready() {
      return ready;
    },
    get paused() {
      return paused;
    },
    get error() {
      return error;
    },
    get frames() {
      return active?.frames ?? 0;
    },
    get cornerSize() {
      return rails.has(active?.theme) ? window.LPTrain.cornerSize(innerWidth, innerHeight) : 0;
    },
    get palette() {
      return active?.palette;
    },
    get theme() {
      return active?.theme ?? '';
    },
  };
  status(false);
})();
