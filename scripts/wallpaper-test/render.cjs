'use strict';
const assert = require('node:assert/strict');
const { wallpaperHtml } = require('./assets.cjs');

const apply = (page, theme, settings = {}) =>
  page.evaluate(
    ({ theme, settings }) => LiteWallpaper.apply({ theme, assets: window.catalog[theme], ...settings }),
    { theme, settings },
  );

async function initialize(page, data) {
  await page.evaluate(() => {
    window.startupSignals = [];
    window.ipc = { postMessage: (value) => startupSignals.push(value) };
  });
  await page.setContent(wallpaperHtml());
  assert.deepEqual(await page.evaluate(() => startupSignals), ['ready'], 'Unexpected wallpaper startup signals');
  await page.evaluate((catalog) => {
    // The desktop renderer has no host command channel and cannot depend
    // on the main settings view, even during an animation frame.
    for (const name of ['LP', 'ipc'])
      Object.defineProperty(window, name, {
        configurable: true,
        get() {
          throw new Error('Unexpected host access: ' + name);
        },
      });
    window.catalog = catalog;
    // Sample painted pixels, not just renderer counters. The sample
    // excludes the static wallpaper and the browser's own antialiasing.
    const sample = document.createElement('canvas');
    sample.width = 360;
    sample.height = 202;
    const ctx = sample.getContext('2d', { willReadFrequently: true });
    window.motionSample = () => {
      const canvas = document.querySelector('#wallpaper canvas');
      if (!canvas || canvas.hidden) return '';
      ctx.clearRect(0, 0, 360, 202);
      ctx.drawImage(canvas, 0, 0, 360, 202);
      const pixels = ctx.getImageData(0, 0, 360, 202).data;
      let hash = 0,
        painted = 0;
      for (let i = 0; i < pixels.length; i += 4) {
        if (!pixels[i + 3]) continue;
        painted++;
        hash =
          (Math.imul(hash, 31) +
            i +
            pixels[i] * 7 +
            pixels[i + 1] * 13 +
            pixels[i + 2] * 17 +
            pixels[i + 3] * 23) |
          0;
      }
      return painted ? painted + '-' + hash : '';
    };
  }, data);
}

function state(page) {
  return page.evaluate(() => {
    const api = LiteWallpaper,
      canvas = document.querySelector('#wallpaper canvas');
    return {
      ready: api.ready,
      tag: document.documentElement.dataset.ready,
      paused: api.paused,
      error: api.error,
      theme: api.theme,
      frames: api.frames,
      signature: motionSample(),
      nodes: document.querySelectorAll('#wallpaper > .lp-wallpaper-layer').length,
      pixels: canvas ? [canvas.width, canvas.height] : null,
    };
  });
}

async function verifyTheme(page, theme, capture) {
  const start = Date.now();
  assert.equal(await apply(page, theme, { effects: true, quality: 'standard' }), true, theme);
  const first = await state(page);
  const elapsed = Date.now() - start;
  assert(first.ready && first.tag === 'true' && first.nodes === 1 && first.theme === theme && !first.error, theme);
  assert(first.signature, theme + ' did not draw pixels');
  await page.evaluate(() => LiteWallpaper.pointer(innerWidth * 0.73, innerHeight * 0.5));
  await page.waitForFunction(
    ({ frames, signature }) => LiteWallpaper.frames >= frames + 2 && motionSample() !== signature,
    first,
  );
  await page.evaluate(() => LiteWallpaper.pause(true));
  const frozen = await state(page);
  assert(frozen.paused);
  await page.evaluate(() => LiteWallpaper.pointer(90, 70));
  await page.waitForTimeout(170);
  assert.deepEqual(await state(page), frozen, theme + ' changed while paused');
  await capture(page, theme);
  await page.evaluate(() => {
    LiteWallpaper.pointer(null, null);
    LiteWallpaper.pause(false);
  });
  await page.waitForFunction((n) => LiteWallpaper.frames > n, frozen.frames);

  assert(await page.evaluate(() => LiteWallpaper.apply({ effects: false })));
  const still = await state(page);
  await page.waitForTimeout(130);
  assert.deepEqual(await state(page), still, theme + ' changed with effects disabled');
  if (theme.includes('train')) assert(still.signature, theme + ' static train missing');
  else if (!['default', 'pink', 'paper'].includes(theme)) {
    assert(await page.locator('.lp-scene-art').evaluate((image) => image.complete && image.naturalWidth > 0));
  } else assert.equal(await page.locator('svg').count(), 1, theme + ' has no stationary artwork');
  await atmosphereChecks(page, theme, still);
  return { theme, firstFrameMs: elapsed };
}

// Exercise the public configuration boundary on a still frame. An animation
// advancing in the background must not be mistaken for a weather change.
async function atmosphereChecks(page, theme, initial) {
  const send = (value) => page.evaluate((payload) => LiteWallpaper.atmosphere(payload), value);
  const autumn = { season: 'autumn', time: 'sunset', kind: 'clear' };
  assert(await send(autumn));
  const gold = await state(page);
  assert(gold.signature && gold.signature !== initial.signature, theme + ' did not show autumn light');
  assert(await send(autumn));
  assert.deepEqual(await state(page), gold, 'Repeated weather must not repaint');
  assert(await send({ season: 'winter', time: 'night', kind: 'snow', snow: 0.87, wind: 0.42 }));
  const cold = await state(page);
  assert(cold.signature && gold.signature !== cold.signature, theme + ' did not show a cold night');
  assert.equal(await send({ kind: 'unknown' }), false);
  assert.deepEqual(await state(page), cold);
  if (theme === 'sea-train') {
    const samples = new Set();
    for (const kind of ['clear', 'cloud', 'fog', 'rain', 'storm', 'snow']) {
      assert(await send({ season: 'summer', time: 'day', kind }));
      samples.add((await state(page)).signature);
    }
    assert.equal(samples.size, 6, 'Each sky should have a distinct visual result');
    const before = await state(page);
    const boxes = [{ x: 680, y: 310, w: 676, h: 440, fold: false }];
    assert(await page.evaluate((items) => LiteWallpaper.layout(items), boxes));
    assert.notEqual(
      (await state(page)).signature,
      before.signature,
      'Station should avoid the occupied right side',
    );
    assert(await page.evaluate(() => LiteWallpaper.layout([])));
  }
  await page.evaluate(() => LiteWallpaper.pause(true));
  const paused = await state(page);
  assert(await send({ season: 'spring', time: 'dawn', kind: 'rain' }));
  assert.deepEqual(await state(page), paused, 'Weather must not wake a paused view');
  await page.evaluate(() => LiteWallpaper.pause(false));
  assert.notEqual((await state(page)).signature, paused.signature);
  assert(await send(null));
  assert.equal((await state(page)).nodes, 1);
}

async function changes(page) {
  const results = await page.evaluate(() =>
    Promise.all(
      ['star-train', 'spring', 'sea-train-night', 'paper'].map((theme) =>
        LiteWallpaper.apply({ theme, assets: catalog[theme], effects: true }),
      ),
    ),
  );
  assert.deepEqual(results, [false, false, false, true]);
  const selected = await state(page);
  assert.equal(selected.theme, 'paper');
  assert.equal(selected.nodes, 1);
  assert.equal(
    await page.evaluate(() =>
      LiteWallpaper.apply({
        theme: 'spring',
        assets: { ...catalog.spring, image: 'data:image/jpeg;base64,AAAA' },
      }),
    ),
    false,
  );
  const fallback = await state(page);
  assert.equal(fallback.theme, 'paper');
  assert(fallback.error && fallback.nodes === 1 && fallback.signature);
  await page.evaluate(() => LiteWallpaper.pause(true));
  assert(await apply(page, 'star-train', { quality: 'high' }));
  const prePaused = await state(page);
  assert(prePaused.paused && prePaused.ready && prePaused.signature);
  await page.setViewportSize({ width: 720, height: 1200 });
  await page.waitForFunction(() => document.querySelector('canvas').width === 720);
  const portrait = await state(page);
  assert.deepEqual(portrait.pixels, [720, 1200]);
  assert(portrait.paused && portrait.signature);
  await page.evaluate(() => LiteWallpaper.destroy());
  const end = await state(page);
  assert(!end.ready && end.nodes === 0 && end.pixels === null);
  console.log('Rapid selection, decode failure, paused mount, portrait resize and disposal passed.');
}

async function pointer(page) {
  // Replay two otherwise-identical short trips under a deterministic clock.
  // The first one establishes that a changed image really comes from input.
  await page.clock.install({ time: new Date('2026-04-12T12:00:00Z') });
  await page.clock.pauseAt(new Date('2026-04-12T12:00:01Z'));
  async function sample(position) {
    assert(await apply(page, 'sea-train', { effects: true, quality: 'high', fps: 24 }));
    await page.evaluate((pos) => LiteWallpaper.pointer(...pos), position);
    await page.clock.runFor(260);
    const frame = await state(page);
    assert(frame.frames > 3);
    assert.deepEqual(frame.pixels, [1600, 900]);
    return frame.signature;
  }
  const normal = await sample([null, null]);
  assert.equal(await sample([-1, -1]), normal, 'off-screen input should not move the camera');
  assert.notEqual(await sample([1200, 690]), normal, 'pointer had no effect');
  // The same live scene must read the local clock again after midnight,
  // without a new theme, host timer, or initialization message.
  const midnight = await page.evaluate(() => new Date(2026, 5, 24, 0, 0, 0).getTime());
  await page.clock.setSystemTime(new Date(midnight));
  assert(
    await apply(page, 'sea-train', {
      effects: true,
      quality: 'standard',
      atmosphere: { season: 'auto', time: 'clock', kind: 'clear' },
    }),
  );
  const light = () =>
    page.evaluate(() => {
      const canvas = document.querySelector('#wallpaper canvas');
      const p = canvas
        .getContext('2d')
        .getImageData(Math.floor(canvas.width * 0.42), Math.floor(canvas.height * 0.11), 1, 1).data;
      return p[0] * 0.3 + p[1] * 0.59 + p[2] * 0.11;
    });
  const firstLight = await light();
  await page.clock.setSystemTime(new Date(midnight + 12 * 3600000));
  await page.clock.runFor(1200);
  assert((await light()) > firstLight + 30, 'Clock must relight the same scene at noon');
  const begin = await state(page);
  await page.evaluate(() => {
    for (let i = 0; i < 20; i++)
      LiteWallpaper.atmosphere({ season: 'summer', time: 'day', kind: 'rain', wind: i / 20 });
  });
  await page.clock.runFor(1000);
  const frames = (await state(page)).frames - begin.frames;
  assert(frames > 0 && frames <= 25, 'A weather update started a second frame clock');
  await page.evaluate(() => LiteWallpaper.destroy());
  console.log('125% scale, pointer replay, solar time and weather scheduling passed.');
}

async function performance(page) {
  const timings = [];
  for (const theme of ['pink', 'spring', 'sea-train', 'star-train']) {
    assert(await apply(page, theme, { quality: 'high', effects: true }));
    for (const [quality, cap, w, h] of [
      ['high', 30, 3840, 2160],
      ['standard', 24, 2560, 1440],
      ['eco', 12, 1365, 768],
    ]) {
      assert(await page.evaluate((q) => LiteWallpaper.apply({ quality: q }), quality));
      const dimensions = await page.evaluate(() => {
        const c = document.querySelector('canvas');
        return [c.width, c.height];
      });
      assert.deepEqual(dimensions, [w, h], theme + ' ' + quality);
      await page.waitForTimeout(150);
      const { frames, ms } = await page.evaluate(async () => {
        const count = LiteWallpaper.frames,
          start = performance.now();
        await new Promise((resolve) => setTimeout(resolve, 1500));
        return { frames: LiteWallpaper.frames - count, ms: performance.now() - start };
      });
      const fps = (1000 * frames) / ms;
      // These are caps, not guaranteed throughput on a software renderer.
      assert(frames > 0 && frames <= Math.ceil((ms * cap) / 1000) + 1, theme + ' ' + quality + ' ' + fps);
      timings.push({ theme, quality, width: w, height: h, cap, measuredFps: +fps.toFixed(1) });
    }
  }
  await page.evaluate(() => LiteWallpaper.apply({ fps: 5 }));
  const observed = await page.evaluate(async () => {
    const count = LiteWallpaper.frames,
      start = performance.now();
    await new Promise((resolve) => setTimeout(resolve, 1050));
    return { frames: LiteWallpaper.frames - count, ms: performance.now() - start };
  });
  assert(observed.frames > 0 && observed.frames <= Math.ceil(observed.ms / 200) + 1, 'custom limit did not hold');
  console.table(timings);
  return timings;
}

module.exports = { initialize, verifyTheme, changes, pointer, performance };
