'use strict';
// Compare two locally built scene registries on the same renderer and clock.
// Pass a trusted directory containing the reference wallpaper.html and scenes.json.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { chromium, out, fixtures, wallpaperHtml, write } = require('./assets.cjs');
const dimensions = [
  [1280, 720, 1],
  [1646, 1029, 1.75],
  [721, 1201, 1.25],
  [403, 226, 1.25],
];
const rails = ['sea-train', 'sea-train-night', 'star-train'];
const modes = ['theme', 'cloud', 'rain', 'snow', 'storm', 'fog', 'clear'];

async function open(b, html, [w, h, dpi]) {
  const page = await b.newPage({
    viewport: { width: w, height: h },
    deviceScaleFactor: dpi,
    offline: true,
    serviceWorkers: 'block',
  });
  page.setDefaultTimeout(8500);
  await page.clock.install({ time: new Date('2026-12-01T12:00:00Z') });
  await page.clock.pauseAt(new Date('2026-12-01T12:00:01Z'));
  await page.evaluate(() => {
    window.ipc = { postMessage() {} };
  });
  await page.setContent(html);
  return page;
}
async function show(p, theme, assets, mode, quality) {
  await p
    .evaluate(
      ({ theme, assets, mode, quality }) => {
        let seed = 521;
        Math.random = () => (seed = (Math.imul(1664525, seed) + 1013904223) >>> 0) / 4294967296;
        return LiteWallpaper.apply({
          theme,
          assets,
          paused: false,
          effects: true,
          quality,
          atmosphere: mode === 'theme' ? {} : { kind: mode, season: 'winter', time: 'sunset' },
        });
      },
      { theme, assets, mode, quality },
    )
    .then((x) => assert(x, 'failed ' + theme));
  await p.evaluate(() => LiteWallpaper.pointer(innerWidth * 0.66, innerHeight * 0.7));
  await p.clock.runFor(255);
  await p.evaluate(() => LiteWallpaper.pause(true));
  await p.evaluate(() => document.fonts.ready.then(() => true));
  const s = await p.evaluate(() => {
    const c = document.querySelector('#wallpaper canvas');
    return [LiteWallpaper.frames, c.width, c.height, innerWidth, innerHeight];
  });
  const pic = await p.screenshot();
  return { s, pic };
}
async function compare(ctx, pics) {
  if (pics[0].equals(pics[1])) return { max: 0, mean: 0, diff: 0, over4: 0 };
  return ctx.evaluate(
    async (sources) => {
      const [a, b] = await Promise.all(
        sources.map(async (src) => {
          const img = new Image();
          img.src = 'data:image/png;base64,' + src;
          await img.decode();
          const c = document.createElement('canvas');
          c.width = img.width;
          c.height = img.height;
          let g = c.getContext('2d', { willReadFrequently: true });
          g.drawImage(img, 0, 0);
          return g.getImageData(0, 0, c.width, c.height);
        }),
      );
      let max = 0,
        total = 0,
        diff = 0,
        over4 = 0,
        bad = -1;
      for (let i = 0; i < a.data.length; i += 4) {
        let m = 0;
        for (let j = i; j < i + 3; j++) {
          const v = Math.abs(a.data[j] - b.data[j]);
          total += v;
          m = Math.max(m, v);
        }
        if (m > 0) diff++;
        if (m > 4) over4++;
        if (m > max) {
          max = m;
          bad = i / 4;
        }
      }
      return {
        max,
        mean: +(total / (a.width * a.height * 3)).toFixed(6),
        diff,
        over4,
        at: bad < 0 ? null : [bad % a.width, Math.floor(bad / a.width)],
      };
    },
    pics.map((s) => s.toString('base64')),
  );
}

async function main() {
  const ref = process.argv[2];
  assert(ref, 'Pass the reference render directory');
  assert.notEqual(fs.realpathSync(ref), fs.realpathSync(out), 'Reference and candidate must be separate');
  const baseline = fs.readFileSync(path.join(ref, 'wallpaper.html'), 'utf8');
  const prev = JSON.parse(fs.readFileSync(path.join(ref, 'scenes.json'), 'utf8'));
  const current = fixtures(true);
  assert.deepEqual(
    prev.cards.map((c) => c.id),
    current.cards.map((c) => c.id),
    'The theme sets differ',
  );
  const browser = await chromium().launch({
    headless: true,
    args: ['--disable-background-networking'],
    executablePath: process.env.WALL_TEST_CHROMIUM || undefined,
  });
  const report = [];
  try {
    const analyze = await browser.newPage({ offline: true });
    for (const dim of dimensions) {
      const a = await open(browser, baseline, dim);
      const b = await open(browser, wallpaperHtml(), dim);
      for (const [index, { id }] of current.cards.entries()) {
        const climate = rails.includes(id) ? modes : ['theme'];
        for (const [i, mode] of climate.entries()) {
          const quality = ['standard', 'eco', 'high'][(index + i) % 3];
          const before = await show(a, id, prev[id], mode, quality);
          const after = await show(b, id, current[id], mode, quality);
          assert.deepEqual(before.s, after.s, 'Frame count, viewport or canvas dimensions changed for ' + id);
          const delta = await compare(analyze, [before.pic, after.pic]);
          report.push({
            id,
            quality,
            mode,
            viewport: dim,
            frames: after.s[0],
            canvas: after.s.slice(1, 3),
            ...delta,
          });
        }
      }
      await a.close();
      await b.close();
      console.log('Compared ' + dim.slice(0, 2).join('×') + ' @ ' + dim[2]);
    }
    const changed = report.filter((d) => d.diff !== 0);
    assert.equal(changed.length, 0, 'Changed frames: ' + JSON.stringify(changed.slice(0, 4)));
    console.log('Pixel-identical frames: ' + report.length);
  } finally {
    write('comparison.json', JSON.stringify(report, null, 2) + '\n');
    await browser.close();
  }
}
main().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
