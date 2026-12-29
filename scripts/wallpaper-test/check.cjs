'use strict';
// Usage: node scripts/wallpaper-test/check.cjs [--perf] [--gallery] [--reuse]
const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs');
const { root, out, write, relativeFile, fixtures, chromium } = require('./assets.cjs');
const render = require('./render.cjs');
const glass = require('./glass.cjs');
const flags = new Set(process.argv.slice(2));

function help() {
  console.log('node check.cjs [--perf] [--gallery] [--reuse]');
  console.log('  --perf    measure live 4K rendering and verify resolution and frame caps');
  console.log('  --gallery write previews and a contact sheet to target/qa/wall-rendered');
  console.log('  --reuse   use a previously exported scene registry without invoking Cargo');
}

async function main() {
  if (flags.has('--help')) return help();
  for (const arg of flags) assert(['--perf', '--gallery', '--reuse'].includes(arg), 'Unknown flag ' + arg);
  const engine = chromium();
  const data = fixtures(flags.has('--reuse'));
  assert(data.cards.length > 0);
  const options = {
    headless: true,
    args: ['--disable-background-networking', '--disable-component-update', '--disable-sync'],
  };
  if (process.env.WALL_TEST_CHROMIUM) options.executablePath = process.env.WALL_TEST_CHROMIUM;
  const browser = await engine.launch(options);
  const report = { status: 'running', browser: browser.version(), themes: [] };
  write('report.json', JSON.stringify(report, null, 2) + '\n');
  const images = [];
  const errors = [];
  async function test(width, height, scale, fn) {
    const page = await browser.newPage({
      viewport: { width, height },
      deviceScaleFactor: scale,
      offline: true,
      serviceWorkers: 'block',
    });
    page.setDefaultTimeout(10000);
    page.on('pageerror', (error) => errors.push(error.message));
    page.on('console', (msg) => {
      if (msg.type() === 'error') errors.push(msg.text());
    });
    await page.route(/^https?:\/\//i, (route) => {
      errors.push('Unexpected network request');
      return route.abort();
    });
    try {
      await fn(page);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  }
  const capture = async (page, id) => {
    if (!flags.has('--gallery')) return;
    assert(/^[a-z0-9-]+$/.test(id));
    const result = await page.screenshot({ path: path.join(out, id + '.jpg'), quality: 87 });
    images.push({ id, url: 'data:image/jpeg;base64,' + result.toString('base64') });
  };
  try {
    await test(1366, 768, 1, async (page) => {
      await render.initialize(page, data);
      for (const { id } of data.cards) report.themes.push(await render.verifyTheme(page, id, capture));
      console.log(report.themes.length + ' animated themes, motion disabled, pause and resume passed.');
      await render.changes(page);
    });
    await test(1280, 720, 1.25, async (page) => {
      await render.initialize(page, data);
      await render.pointer(page);
    });
    for (const ratio of [1, 1.25, 1.75]) await test(740, 420, ratio, glass);
    if (flags.has('--perf'))
      await test(1920, 1080, 2, async (page) => {
        await render.initialize(page, data);
        report.performance = await render.performance(page);
      });
    if (images.length) {
      // Capture the 3 vector wallpapers at the same maximum dimensions as
      // the other built-in thumbnails. No full-size sources in the gallery.
      await test(480, 270, 1, async (page) => {
        await render.initialize(page, data);
        for (const { id } of data.cards.filter((card) => !card.scene)) {
          assert(/^[a-z0-9-]+$/.test(id));
          const ok = await page.evaluate(
            (theme) => window.LiteWallpaper.apply({ theme, assets: window.catalog[theme], paused: true }),
            id,
          );
          assert(ok, id);
          await page.screenshot({ path: path.join(out, 'desktop-' + id + '.jpg'), quality: 92 });
        }
      });
      await test(1568, 840, 1, async (page) => {
        const logo = fs.readFileSync(path.join(root, 'assets', 'head.png')).toString('base64');
        await page.setContent(`<!doctype html><html lang="zh-Hans"><meta charset="utf-8">
        <style>
          *{box-sizing:border-box}
          body{margin:0;padding:20px 28px 22px;background:#15172a;color:#fbf7fa;font:16px "Segoe UI","Microsoft YaHei UI",sans-serif}
          header{display:flex;gap:13px;align-items:center;margin:0 0 20px}
          header img{width:42px}
          header b{font-size:22px;letter-spacing:.25px}
          header span{padding-left:16px;border-left:1px solid #62677e;color:#dbdeec;font-size:17px}
          main{display:grid;grid-template-columns:repeat(4,1fr);gap:18px}
          figure{margin:0;overflow:hidden;border-radius:10px;background:#23263b;border:1px solid #393b53}
          figure img{display:block;width:100%;aspect-ratio:16/9}
          figcaption{display:flex;align-items:center;gap:5px;padding:11px 15px 13px;font-weight:500}
          i{display:block;width:12px;height:12px;border-radius:50%;border:1px solid #ffffff26}
          i:first-child{margin-left:auto}
        </style><body><header><img alt="" src="data:image/png;base64,${logo}"><b>LitePet</b><span>桌面壁纸</span></header><main></main></body></html>`);
        const gallery = images.map(({ url, id }) => {
          const { name, palette } = data.cards.find((item) => item.id === id);
          return { name, url, colors: [palette.surface, palette.primary, palette.accent] };
        });
        await page.evaluate(async (items) => {
          for (const { name, url, colors } of items) {
            const figure = document.createElement('figure'),
              label = document.createElement('figcaption'),
              image = new Image();
            image.alt = name;
            image.src = url;
            label.textContent = name;
            for (const color of colors) {
              const swatch = document.createElement('i');
              swatch.style.backgroundColor = color;
              label.append(swatch);
            }
            figure.append(image, label);
            document.querySelector('main').append(figure);
          }
          await Promise.all([...document.images].map((img) => img.decode()));
          await document.fonts.ready;
        }, gallery);
        await page.screenshot({ path: path.join(out, 'sheet.jpg'), quality: 94, fullPage: true });
      });
    }
    report.status = 'passed';
  } catch (error) {
    report.status = 'failed';
    throw error;
  } finally {
    await browser.close();
    write('report.json', JSON.stringify(report, null, 2) + '\n');
  }
  console.log('PASS — ' + relativeFile('report.json'));
}
main().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
