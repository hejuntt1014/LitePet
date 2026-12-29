'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { out } = require('./assets.cjs');

// Density checks on the assembled sandbox document. Equal blur and saturation
// on a striped backing isolate the lens displacement from the glass tint.
async function checkGlass(page) {
  const doc = fs.readFileSync(path.join(out, 'organizer.html'), 'utf8');
  await page.setContent(doc.replace('<body>', '<body><script>window.ipc={postMessage(){}}</script>'));
  const prepare = async (width, fold = false) => {
    await page.evaluate(
      ({ width, fold }) => {
        if (!document.getElementById('desk')) {
          LiteBoard.mount({
            token: 'preview',
            area: { x: 0, y: 0, width: innerWidth * devicePixelRatio, height: innerHeight * devicePixelRatio },
            weather: { time: 'day' },
          });
          document.querySelector('#wallpaper').style.background =
            'repeating-linear-gradient(90deg,#11182c 0 12px,#fafbff 12px 24px)';
        }
        LiteBoard.receive([
          {
            layout: {
              boxes: [{ id: 41, x: 40, y: 40, w: width, h: 236, fold, big: false, name: '文档', items: [] }],
              loose: {},
              gone: {},
            },
          },
          { items: [] },
        ]);
      },
      { width, fold },
    );
  };
  await prepare(330);
  await page.waitForSelector('.bx-glass[data-bx-lens]');
  await page.evaluate(() => document.fonts.ready.then(() => true));
  assert(await page.evaluate(() => document.fonts.check('18px BoxTitle') && document.fonts.check('12px BoxNum')));
  const shot = async (bend) => {
    await page.evaluate((bend) => LiteBoard.receive([{ groups: { style: { bend } } }]), bend);
    await page.waitForFunction((b) => Boolean(document.querySelector('[data-bx-lens]')) === Boolean(b), bend);
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
    return (await page.screenshot({ clip: { x: 40, y: 40, width: 330, height: 236 }, scale: 'css' })).toString(
      'base64',
    );
  };
  const pair = [await shot(0), await shot(62)];
  // Hit zones must be invisible both at rest and under the pointer.
  const clip = { x: 34, y: 34, width: 342, height: 248 };
  const frame = () => page.screenshot({ clip, scale: 'css', animations: 'disabled' });
  const idle = await frame();
  for (const [edge, cursor] of [
    ['s', 'ns-resize'],
    ['se', 'nwse-resize'],
    ['e', 'ew-resize'],
  ]) {
    const target = page.locator('[data-edge="' + edge + '"]');
    await target.hover();
    assert.equal(await target.evaluate((n) => getComputedStyle(n).cursor), cursor);
    assert((await frame()).equals(idle), 'Hover changed the glass at ' + edge);
  }
  await page.mouse.move(10, 10);
  await page
    .locator('.bx-edge')
    .evaluateAll((nodes) => nodes.forEach((node) => (node.style.visibility = 'hidden')));
  assert((await frame()).equals(idle), 'Resize handles left visible marks at rest');
  const changes = await page.evaluate(async (pair) => {
    const arrays = await Promise.all(
      pair.map(async (s) => {
        const img = new Image();
        img.src = 'data:image/png;base64,' + s;
        await img.decode();
        const c = document.createElement('canvas');
        c.width = 330;
        c.height = 236;
        const ctx = c.getContext('2d');
        ctx.drawImage(img, 0, 0);
        return ctx.getImageData(0, 0, 330, 236).data;
      }),
    );
    const diff = (start, end) => {
      let sum = 0,
        count = 0;
      for (let y = 90; y < 190; y++)
        for (let x = start; x < end; x++) {
          const i = (y * 330 + x) * 4;
          sum += Math.abs(arrays[0][i] - arrays[1][i]);
          count++;
        }
      return sum / count;
    };
    return { left: diff(2, 20), middle: diff(65, 265), right: diff(310, 328) };
  }, pair);
  console.log('Glass displacement ' + JSON.stringify(changes));
  assert(Math.min(changes.left, changes.right) > changes.middle + 8, 'Edge refraction missing');
  assert(changes.middle < 5, 'Lens distorted its flat center');
  // A flat backdrop makes a white hairline visible without confusing it
  // with the displacement of a bright object behind the glass.
  await page.evaluate(() => {
    document.querySelector('#wallpaper').style.background = '#685471';
  });
  const background = await shot(62);
  const peak = await page.evaluate(async (src) => {
    const img = new Image();
    img.src = 'data:image/png;base64,' + src;
    await img.decode();
    const ctx = document.createElement('canvas').getContext('2d');
    ctx.canvas.width = img.width;
    ctx.canvas.height = img.height;
    ctx.drawImage(img, 0, 0);
    const { data } = ctx.getImageData(0, 0, img.width, img.height);
    const luma = (x, y) => {
      const pixel = (y * img.width + x) * 4;
      return (data[pixel] + 2 * data[pixel + 1] + data[pixel + 2]) / 4;
    };
    const contrast = (x, y) => {
      let max = 0;
      for (let j = 60; j < img.height - 60; j++) {
        max = Math.max(max, luma(x, j) - luma(y, j));
      }
      return max;
    };
    return { left: contrast(0, 3), right: contrast(img.width - 1, img.width - 4) };
  }, background);
  console.log('Glass edge highlight ' + JSON.stringify(peak));
  assert(Math.max(peak.left, peak.right) < 12, 'A bright line outlines the desktop group');
  for (let i = 0; i < 12; i++) {
    await prepare(287 + i, i % 2 === 0);
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => r())));
  }
  assert.equal(await page.locator('.bx-lenses filter').count(), 1);
  await page.evaluate(() => LiteOrganizer.destroy());
  assert.equal(await page.locator('.bx-lenses').count(), 0);
}

module.exports = checkGlass;
