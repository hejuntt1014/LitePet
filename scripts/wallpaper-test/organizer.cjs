'use strict';
// Run with Node + an existing Playwright Chromium installation. No shell,
// desktop, profile, model service, network or OS clipboard is loaded.
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const { root, chromium } = require('./assets.cjs');
const out = path.join(root, 'target/qa/organizer/run');
const source = path.join(root, 'ui');
fs.mkdirSync(out, { recursive: true });
Object.assign(process.env, { TEMP: out, TMP: out, TMPDIR: out });
const load = (name) => fs.readFileSync(path.join(source, name), 'utf8');
const font = (name, file) =>
  `@font-face {font-family:${name};src:url(data:font/woff2;base64,${fs.readFileSync(path.join(root, 'assets', file)).toString('base64')}) format('woff2')}`;
const css =
  ['organizer.css', 'box-glass.css', 'box-editor.css'].map(load).join('\n') +
  font('BoxTitle', 'desktop/title.woff2') +
  font('BoxNum', 'games/a3/web/src/art/fonts/num.woff2');
const script = ['box-layout.js', 'box-glass.js', 'box-editor.js', 'box-popup.js', 'organizer.js']
  .map(load)
  .join('\n;');

const wallpaper = path.resolve(root, 'target/qa/wall-rendered/sea-train.jpg');
const base = fs.existsSync(wallpaper)
  ? 'center/cover url(data:image/jpeg;base64,' + fs.readFileSync(wallpaper).toString('base64') + ')'
  : 'linear-gradient(165deg,#91d5ff,#d3eafb 43%,#6f9fbb 44%,#6997b4)';
const oid = (n) => n.toString(16).padStart(32, '0');
const file = (n, name, ext = '', fields = {}) => ({
  path: oid(n),
  name,
  ext,
  size: n * 130,
  at: 1000 + n,
  dir: false,
  sys: false,
  bin: false,
  ...fields,
});
const initial = [
  file(1, '此电脑', '', { sys: true }),
  file(2, '回收站', '', { sys: true, bin: true }),
  file(3, '浏览器', 'lnk'),
  file(4, '绘图板', 'lnk'),
  file(5, '便笺', 'lnk'),
  file(6, '音乐', 'lnk'),
  file(7, '开发工具', 'exe'),
  file(8, '我的项目', '', { dir: true }),
  file(9, '旅行相册', '', { dir: true }),
  file(10, '春日书单.xlsx', 'xlsx'),
  file(11, '本周计划.docx', 'docx'),
  file(12, '参考手册.pdf', 'pdf'),
  file(13, '记事本.txt', 'txt'),
  file(14, '海边.png', 'png'),
  file(15, '落日照片.jpg', 'jpg'),
  file(16, '12 月短片.mp4', 'mp4'),
  file(17, '备份.zip', 'zip'),
];
const area = { x: 80, y: 35, width: 1280, height: 745 };
const fixed = {
  boxes: [
    { id: 93, x: 190, y: 30, w: 298, h: 224, name: '收藏', big: false, items: [oid(10), oid(11), oid(12)] },
    { id: 21, x: 190, y: 300, w: 298, h: 184, name: '图片', big: true, items: [oid(14), oid(15)] },
  ],
  loose: Object.fromEntries(
    [1, 2, 3, 4, 5, 6, 7, 8, 9, 13, 16, 17].map((n, i) => [oid(n), [Math.floor(i / 6), i % 6]]),
  ),
  gone: {},
};
async function boardCheck(browser, errors, network) {
  const read = (file) => fs.readFileSync(path.join(root, 'ui', file), 'utf8');
  const fixture = path.join(root, 'target/qa/wall-rendered/scenes.json');

  const board = await browser.newPage({
    viewport: { width: 1480, height: 860 },
    deviceScaleFactor: 1.25,
    offline: true,
    serviceWorkers: 'block',
  });
  board.setDefaultTimeout(7000);
  board.on('pageerror', (e) => errors.push(String(e)));
  await board.route(/^https?:/, (route) => {
    network.push(route.request().url());
    return route.abort();
  });
  const logic = ['atmosphere', 'train', 'scene', 'wallpaper', 'weather-icon', 'sky-badge']
    .map((n) => read(n + '.js'))
    .join('\n;');
  const style = ['train', 'wallpaper', 'sky-badge'].map((n) => read(n + '.css')).join('\n');
  await board.setContent(
    '<!doctype html><html><head><meta charset="utf-8"><style>' +
      style +
      '\n' +
      css +
      '</style></head><body><div id="wallpaper"></div></body></html>',
  );
  await board.addScriptTag({ content: logic + '\n;' + script + '\n;' + read('board-bridge.js') });
  const scene = fs.existsSync(fixture) ? JSON.parse(fs.readFileSync(fixture, 'utf8'))['sea-train'] : null;
  const state = await board.evaluate(
    async ({ items, scene }) => {
      window.calls = [];
      window.ipc = {
        postMessage(raw) {
          calls.push(JSON.parse(raw));
        },
      };
      if (scene) await LiteWallpaper.apply({ theme: 'sea-train', assets: scene, effects: true, quality: 'eco' });
      const area = { x: 0, y: 0, width: 1850, height: 1015 };
      const weather = { time: 'day', season: 'spring', mode: 'theme' };
      LiteBoard.mount({ area, weather, token: 'offline' });
      LiteBoard.receive([{ layout: null }, { items }]);
      LiteSky.update(
        {
          weather,
          badge: { place: '海风站', current: { temperature: 24, kind: 'clear', label: '晴', min: 13, max: 26 } },
        },
        area,
      );
      return {
        commands: calls.map((c) => c.msg.do),
        width: document.querySelector('#desk').clientWidth,
        height: document.querySelector('#desk').clientHeight,
        frames: LiteWallpaper.frames,
      };
    },
    { items: initial, scene },
  );
  assert.deepEqual(state.commands, ['start', 'save', 'mounted']);
  assert.deepEqual([state.width, state.height], [1480, 812]);
  const target = await board.locator('.od-box').first().boundingBox();
  const reply = await board.evaluate(
    ({ x, y }) => {
      LiteBoard.receive([
        { drop: { type: 'drop', x: x * devicePixelRatio, y: y * devicePixelRatio, token: 'offline-drop' } },
      ]);
      return calls.at(-1);
    },
    { x: target.x + 100, y: target.y + 12 },
  );
  assert.deepEqual(reply, {
    token: 'offline',
    msg: { do: 'drop', token: 'offline-drop', to: '', effect: 'copy' },
  });
  if (scene) {
    await board.evaluate(() => LiteWallpaper.pointer(900, 400));
    await board.waitForFunction((n) => LiteWallpaper.frames > n, state.frames);
    await board.evaluate(() => LiteWallpaper.pause(true));
    await board.screenshot({ path: path.join(out, 'board.png') });
    const badge = board.locator('.lp-weather-badge');
    const original = await badge.boundingBox();
    const corner = await board.evaluate(() => innerWidth - LiteWallpaper.cornerSize);
    assert(original.x + original.width < corner, 'Weather text overlaps the train decorations');
    assert.deepEqual(
      await badge.evaluate((n) => {
        const s = getComputedStyle(n);
        return [
          s.backgroundColor,
          s.backgroundImage,
          s.borderTopWidth,
          s.boxShadow,
          s.backdropFilter,
          s.pointerEvents,
        ];
      }),
      ['rgba(0, 0, 0, 0)', 'none', '0px', 'none', 'none', 'none'],
    );
    assert.equal(await badge.locator('strong').textContent(), '24°');
    await board.evaluate(() => LiteSky.fit([{ x: 1120, y: 0, w: 360, h: 164 }]));
    const moved = await badge.boundingBox();
    assert(moved.x + moved.width < 1120 && moved.x < original.x);
    await board.evaluate(() => LiteSky.fit([]));
    assert.deepEqual(await badge.boundingBox(), original);
    const night = JSON.parse(fs.readFileSync(fixture, 'utf8'))['sea-train-night'];
    await board.evaluate(async (assets) => {
      await LiteWallpaper.apply({ theme: 'sea-train-night', assets, effects: true, quality: 'eco', paused: true });
      LiteSky.update({
        weather: { time: 'scene', season: 'winter', mode: 'clear' },
        atmosphere: { time: 'night', season: 'winter', kind: 'clear' },
        badge: { place: '海风站', current: { temperature: 17, kind: 'cloud', label: '多云', min: 13, max: 26 } },
      });
    }, night);
    await board.waitForSelector('#desk[data-tone=night] .od-box');
    await board.waitForSelector('.bx-glass[data-bx-lens]');
    assert.equal(await badge.locator('strong').textContent(), '17°');
    await board.screenshot({ path: path.join(out, 'board-night.png') });
    await board.evaluate(() => LiteSky.update({ badge: null }));
    assert.equal(await badge.count(), 0);
    assert.equal(await board.evaluate(() => LiteSky.space()), null);
  }
  await board.evaluate(() => {
    LiteOrganizer.destroy();
    LiteWallpaper.destroy();
  });
  await board.close();
  console.log('Actual board bridge, work area, 125% drop coordinates and wallpaper integration passed.');
}
async function run() {
  const browser = await chromium().launch({
    headless: true,
    executablePath: process.env.WALL_TEST_CHROMIUM || undefined,
    args: ['--disable-background-networking', '--disable-component-update', '--disable-sync'],
  });
  try {
    const page = await browser.newPage({
      viewport: { width: 1440, height: 850 },
      deviceScaleFactor: 1.25,
      offline: true,
      serviceWorkers: 'block',
    });
    page.setDefaultTimeout(3000);
    const errors = [],
      network = [];
    page.on('pageerror', (e) => errors.push(String(e)));
    await page.route(/^https?:/, (route) => {
      network.push(route.request().url());
      return route.abort();
    });
    await page.setContent(
      '<html><head><meta charset="utf-8"><style>html,body{pointer-events:none;margin:0;overflow:hidden;width:100%;height:100%}body{background:' +
        base +
        '}.unsullied{color:rgb(1, 2, 3)}' +
        css +
        '</style></head><body><span class="unsullied"> </span></body></html>',
    );
    await page.addScriptTag({ content: script });
    assert.equal(await page.locator('#desk').count(), 0);
    const receive = (msg) => page.evaluate((v) => window.LiteOrganizer.receive(v), msg);
    const mount = async (layout = fixed, items = initial, space = area) => {
      await page.evaluate(
        ({ layout, items, space }) => {
          window.LiteOrganizer.destroy();
          window.saved = [];
          window.events = [];
          window.avoids = [];
          window.LiteWallpaper = { layout: (boxes) => window.avoids.push(structuredClone(boxes)) };
          window.LiteOrganizer.mount({
            area: space,
            weather: { time: 'day', mode: 'theme', season: 'spring' },
            send(msg) {
              window.events.push(structuredClone(msg));
              if (msg.do === 'save') window.saved.push(msg.layout);
            },
          });
          LiteOrganizer.receive({ layout });
          if (items) LiteOrganizer.receive({ items });
        },
        { layout, items, space },
      );
      assert.equal(await page.locator('#desk').count(), 1);
    };
    const last = (verb) => page.evaluate((v) => events.filter((e) => e.do === v).at(-1), verb);
    const count = (verb) => page.evaluate((v) => events.filter((e) => e.do === v).length, verb);
    const saved = () => page.evaluate(() => saved.at(-1));
    const item = (n) => page.locator('#desk :is(.od-groups,.od-loose) .od-item[data-id="' + oid(n) + '"]');
    const box = (n) => page.locator('.od-box[data-box="' + n + '"]');
    const center = async (selector) => {
      const r = await selector.boundingBox();
      assert.ok(r, (await selector.count()) + ' matching elements');
      return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
    };
    const drag = async (source, target, alt = '') => {
      const start = await center(source);
      const end = target.boundingBox ? await center(target) : target;
      await page.mouse.move(start.x, start.y);
      if (alt) await page.keyboard.down(alt);
      await page.mouse.down();
      await page.mouse.move(end.x, end.y, { steps: 7 });
      await page.mouse.up();
      if (alt) await page.keyboard.up(alt);
    };
    const click = (label) =>
      page
        .getByRole('button', { name: label, exact: true })
        .or(page.getByRole('menuitem', { name: label, exact: true }))
        .last()
        .click();
    const menu = () => page.mouse.click(area.x + 730, area.y + 160, { button: 'right' });
    const shot = async (name) => page.screenshot({ path: path.join(out, name + '.png') });
    const delta = async (selector, dx, dy, key = '') => {
      const pt = await center(selector);
      await drag(selector, { x: pt.x + dx, y: pt.y + dy }, key);
    };
    const shape = async (id) => {
      const b = await box(id).boundingBox();
      return [Math.round(b.x - area.x), Math.round(b.y - area.y), Math.round(b.width), Math.round(b.height)];
    };
    const group = () => box(93);
    const edge = (side) => group().locator('[data-edge="' + side + '"]');
    const custom = async () => {
      await group().getByRole('button', { name: '格子设置' }).click();
      await click('大小与外观');
      await page.locator('.bx-editor').waitFor();
    };
    const shortcuts = Array.from({ length: 25 }, (_, i) => file(100 + i, '应用 ' + (i + 1), 'lnk'));
    for (const big of [true, false]) {
      const boxData = {
        ...fixed.boxes[0],
        big,
        w: 286,
        h: big ? 608 : 284,
        name: '应用与快捷方式',
        items: shortcuts.map((i) => i.path),
      };
      await mount({ boxes: [boxData], loose: {}, gone: {} }, shortcuts);
      const list = group().locator('.od-list');
      const bounds = await list.boundingBox();
      assert(await list.evaluate((n) => n.scrollHeight > n.clientHeight));
      assert(
        await list.evaluate(
          (n) => n.clientWidth === n.offsetWidth && getComputedStyle(n).scrollbarWidth === 'none',
        ),
        'Group scrollbar occupies space',
      );
      await page.mouse.move(bounds.x + bounds.width / 2, bounds.y + 32);
      if (big) await page.screenshot({ path: path.join(out, 'shortcuts.png'), clip: await group().boundingBox() });
      await page.mouse.wheel(0, 3000);
      await page.waitForFunction(() => {
        const n = document.querySelector('.od-list');
        return n.scrollTop + n.clientHeight >= n.scrollHeight - 1;
      });
      const bottom = await item(124).boundingBox();
      assert(bottom.y >= bounds.y && bottom.y + bottom.height <= bounds.y + bounds.height + 1);
      await page.mouse.wheel(0, -3000);
      await page.waitForFunction(() => document.querySelector('.od-list').scrollTop === 0);
    }
    console.log('25 items in both layouts reach the last row without a scrollbar.');
    for (const e of ['se', 'sw', 'nw', 'ne', 'n', 'e', 's', 'w']) {
      await mount(fixed);
      await delta(edge(e), 23, 13);
      const coords = [
        190 + (e.includes('w') ? 23 : 0),
        30 + (e.includes('n') ? 13 : 0),
        298 + (e.includes('w') ? -23 : e.includes('e') ? 23 : 0),
        224 + (e.includes('n') ? -13 : e.includes('s') ? 13 : 0),
      ];
      assert.deepEqual(await shape(93), coords, e);
      const changed = await saved();
      assert.equal(await count('save'), 1, 'one save per drag');
      await mount(changed);
      assert.deepEqual(await shape(93), coords, 'reload ' + e);
    }
    await mount(fixed);
    const hold = await center(edge('se'));
    await page.mouse.move(hold.x, hold.y);
    await page.mouse.down();
    await page.mouse.move(hold.x + 80, hold.y + 41, { steps: 6 });
    assert.equal(await page.locator('.bx-readout').textContent(), '378 × 265');
    await page.keyboard.press('Escape');
    await page.mouse.up();
    assert.deepEqual(await shape(93), [190, 30, 298, 224]);
    assert.equal(await count('save'), 0, 'Escape never writes a partially resized box');
    const b0 = await group().boundingBox();
    await page.mouse.move(b0.x + 70, b0.y + b0.height - 30);
    await page.mouse.down();
    await page.mouse.move(b0.x + 75, b0.y + b0.height - 27, { steps: 2 });
    await page.mouse.up();
    assert.deepEqual(await shape(93), [195, 33, 298, 224], 'free movement from empty space');
    await receive({ groups: { snap: true } });
    await delta(group().locator('.od-title'), -4, 16);
    assert.equal((await shape(93))[0], 190, 'neighbor alignment');
    await delta(group().locator('.od-title'), 6, 15, 'Alt');
    assert.equal((await shape(93))[0], 196, 'manual alignment override');
    await delta(group().locator('.od-title'), -230, -90);
    assert.deepEqual((await shape(93)).slice(0, 2), [0, 0]);
    await delta(edge('se'), -200, -170);
    assert.deepEqual(await shape(93), [0, 0, 170, 90]);
    await mount(fixed);
    await custom();
    const field = (key) => page.locator('.bx-editor [data-size="' + key + '"]');
    for (const [key, value] of Object.entries({ w: 364, h: 266, x: 510, y: 115 })) {
      await field(key).fill(String(value));
      await field(key).press('Enter');
    }
    assert.deepEqual(await shape(93), [510, 115, 364, 266]);
    await click('藤紫');
    const slider = page.locator('.bx-editor [data-look=bend]');
    await slider.focus();
    await slider.press('ArrowLeft');
    await page.locator('.bx-detail summary').click();
    await page.locator('[data-look=count]').uncheck();
    await page.locator('[data-look=text]').focus();
    await page.keyboard.press('ArrowRight');
    await page.locator('.bx-heading strong').click();
    await page.mouse.move(32, 22);
    await shot('inspector');
    const panel = page.locator('.bx-editor');
    const priorRect = await panel.boundingBox();
    await delta(panel.locator('.bx-heading strong'), -36, 22);
    const afterRect = await panel.boundingBox();
    assert.equal(priorRect.x - afterRect.x, 36);
    assert.equal(afterRect.y - priorRect.y, 22);
    await click('完成');
    const modified = await saved();
    const selected = modified.boxes.find((g) => g.id === 93);
    assert.equal(selected.style.bend, 99);
    assert.equal(selected.style.tint, '#dcd4ff');
    assert.equal(selected.style.text, 13);
    assert.equal(selected.style.count, false);
    await mount(modified);
    assert.deepEqual(await shape(93), [510, 115, 364, 266]);
    assert.equal(await group().locator('.od-count').isVisible(), false);
    await custom();
    await click('纯色');
    assert(await slider.isDisabled());
    await slider.waitFor({ state: 'hidden' });
    await click('取消');
    assert.equal(await count('save'), 0);
    assert.equal(await group().getAttribute('data-material'), 'liquid');
    await receive({ groups: { style: { material: 'frost', radius: 12 }, width: 378, height: 210 } });
    assert.equal(await box(21).getAttribute('data-material'), 'frost');
    assert.equal(await group().getAttribute('data-material'), 'liquid');
    await custom();
    await click('跟随默认');
    await click('适应');
    await click('完成');
    assert.equal(await group().getAttribute('data-material'), 'frost');
    assert.equal((await saved()).boxes.find((g) => g.id === 93).style, undefined);
    assert((await shape(93))[3] < 200);
    await page.mouse.click(area.x + 938, area.y + 190, { button: 'right' });
    await click('新建格子');
    await page.locator('.od-edit').press('Enter');
    assert.equal((await saved()).boxes.at(-1).w, 378);
    assert.equal((await saved()).boxes.at(-1).h, 210);
    console.log(
      'Eight edges, free positioning, Alt, Escape, numeric geometry, independent appearance, reset and defaults passed.',
    );
    await mount(fixed);
    const target = { x: area.x + 807, y: area.y + 132 };
    await drag(item(4), target);
    const iconSpot = await center(item(4));
    assert.deepEqual(iconSpot, target, 'release exactly at the pointer');
    const free = await saved();
    assert(free.free[oid(4)]);
    await mount(free);
    assert.deepEqual(await center(item(4)), target);
    await receive({ groups: { align_icons: true } });
    assert.notDeepEqual(await center(item(4)), target);
    await receive({ groups: { align_icons: false } });
    assert.deepEqual(await center(item(4)), target);
    await receive({ renamed: [oid(4), oid(87)] });
    assert.deepEqual((await saved()).free[oid(87)], free.free[oid(4)]);
    await drag(item(87), { x: area.x + 337, y: area.y + 214 });
    assert.equal((await saved()).free[oid(87)], undefined);
    assert((await saved()).boxes[0].items.includes(oid(87)));
    console.log('Free icon locations, opt-in grid, identity tracking and regrouping passed.');
    // The first icons are contiguous; the last one stands apart on purpose.
    const spaced = structuredClone(fixed);
    spaced.loose[oid(17)] = [5, 6];
    const without = (n) => initial.filter((it) => it.path !== oid(n));
    await mount(spaced);
    await receive({ groups: { fill: true } });
    const rowThree = await center(item(3));
    await receive({ items: without(2) });
    await page.waitForTimeout(400);
    await receive({ items: initial });
    await page.waitForTimeout(3000);
    assert.deepEqual(await center(item(3)), rowThree);
    await receive({ items: without(2) });
    await page.waitForTimeout(3200);
    const closed = (await saved()).loose;
    assert.deepEqual([3, 4, 5, 6].map((n) => closed[oid(n)]), [[0, 1], [0, 2], [0, 3], [0, 4]]);
    assert.deepEqual(closed[oid(17)], [5, 6]);
    assert.equal(closed[oid(2)], undefined);
    await receive({ layout: spaced, imported: { missing: 2 }, items: initial });
    assert.deepEqual((await saved()).loose[oid(3)], [0, 2]);
    await receive({ groups: { fill: false } });
    console.log('Closing gaps, brief absences and layout import passed.');
    await mount(null, null);
    assert.equal(await count('save'), 0);
    assert.equal(await count('start'), 1);
    await receive({ items: initial });
    const first = await saved();
    assert(first.boxes.length >= 3);
    assert(first.loose[oid(1)] && first.loose[oid(2)]);
    const locations = [...first.boxes.flatMap((b) => b.items), ...Object.keys(first.loose)];
    assert.deepEqual(locations.sort(), initial.map((i) => i.path).sort());
    const reported = await page.evaluate(() => avoids.at(-1));
    assert.equal(reported[0].x, first.boxes[0].x + area.x);
    assert.equal(reported[0].y, first.boxes[0].y + area.y);
    assert.equal(await page.locator('.unsullied').evaluate((n) => getComputedStyle(n).color), 'rgb(1, 2, 3)');
    await shot('initial');
    await receive({ weather: { time: 'night' } });
    assert.equal(await page.locator('#desk').getAttribute('data-tone'), 'night');
    await menu();
    await click('季节、天气与时段');
    await shot('weather');
    await click('雷雨');
    assert.deepEqual(await last('weather'), { do: 'weather', mode: 'storm' });
    await menu();
    await click('季节、天气与时段');
    await click('秋');
    assert.deepEqual(await last('weather'), { do: 'weather', season: 'autumn' });
    await menu();
    await click('季节、天气与时段');
    await click('黄昏');
    assert.deepEqual(await last('weather'), { do: 'weather', time: 'sunset' });
    await menu();
    await click('季节、天气与时段');
    await click('天气设置');
    assert.deepEqual(await last('panel'), { do: 'panel', page: 'weather' });
    await menu();
    await click('壁纸设置');
    assert.deepEqual(await last('panel'), { do: 'panel' });
    await menu();
    await click('恢复系统图标');
    assert.equal(await count('disable'), 1);
    await mount(fixed);
    assert.equal(await count('save'), 0);
    await item(10).dblclick();
    assert.deepEqual(await last('open'), { do: 'open', paths: [oid(10)] });
    await item(10).click();
    await item(11).click({ modifiers: ['Control'] });
    await page.keyboard.press('Control+c');
    assert.deepEqual((await last('copy')).paths, [oid(10), oid(11)]);
    await page.keyboard.press('Control+x');
    assert.equal((await last('cut')).paths.length, 2);
    await receive({ cut: [oid(10), oid(11)] });
    assert.equal(await page.locator('.od-cut').count(), 2);
    await page.keyboard.press('Control+v');
    assert.equal(await count('paste'), 1);
    await receive({ toast: '剪贴板正忙' });
    assert.equal(await page.locator('.od-cut').count(), 2);
    await page.keyboard.press('Escape');
    assert.equal(await count('cancelCut'), 1);
    assert.equal(await page.locator('.od-cut').count(), 2);
    await receive({ cut: [] });
    assert.equal(await page.locator('.od-cut').count(), 0);
    await receive({ cut: [oid(10)] });
    await receive({ pasted: true });
    assert.equal(await page.locator('.od-cut').count(), 0);
    await item(10).click();
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Alt+Enter');
    assert.deepEqual((await last('properties')).paths, [oid(11)]);
    await page.keyboard.press('F2');
    assert.equal(await page.locator('.od-edit').inputValue(), '本周计划.docx');
    await page.locator('.od-edit').fill('下一周计划.docx');
    await page.keyboard.press('Enter');
    assert.deepEqual(await last('rename'), { do: 'rename', name: '下一周计划.docx', path: oid(11) });
    await receive({ renamed: [oid(11), oid(51)] });
    assert.deepEqual((await saved()).boxes[0].items, [oid(10), oid(51), oid(12)]);
    await receive({
      items: initial.map((it) => (it.path === oid(11) ? file(51, '下一周计划.docx', 'docx') : it)),
    });
    await item(51).click({ button: 'right' });
    assert.deepEqual((await last('menu')).paths, [oid(51)]);
    await page.keyboard.press('Delete');
    assert.deepEqual((await last('delete')).paths, [oid(51)]);
    await page.keyboard.press('F5');
    assert.equal(await count('list'), 1);
    await page.keyboard.press('Control+a');
    await page.keyboard.press('Delete');
    assert.equal(await page.locator('.od-prompt').count(), 0);
    assert.equal(await count('delete'), 2);
    await item(1).click();
    await page.keyboard.press('Delete');
    assert.equal(await count('delete'), 2);
    assert.equal(await count('tracking'), 0);
    await mount(fixed, null);
    await receive({ renamed: [oid(10), oid(98)] });
    assert.equal(await count('save'), 0);
    await receive({ items: initial.map((it) => (it.path === oid(10) ? file(98, '新书单.xlsx', 'xlsx') : it)) });
    assert.deepEqual((await saved()).boxes[0].items, [oid(98), oid(11), oid(12)]);
    await receive({ renamed: [oid(8), oid(81)] });
    await receive({
      items: initial.map((it) => (it.path === oid(8) ? file(81, '项目集', '', { dir: true }) : it)),
    });
    assert.deepEqual((await saved()).loose[oid(81)], fixed.loose[oid(8)]);
    await item(81).click();
    await page.keyboard.press('Control+v');
    assert.equal((await last('paste')).to, oid(81));
    await mount();
    await item(10).click();
    await item(4).click({ modifiers: ['Control'] });
    await box(93).getByRole('button', { name: '收起' }).click();
    await page.keyboard.press('Control+c');
    assert.deepEqual((await last('copy')).paths, [oid(4)]);
    await drag(item(4), item(8));
    assert.deepEqual((await last('into')).paths, [oid(4)]);
    await page.locator('.od-launcher').click();
    await page.locator('.od-query').fill('书单');
    await page.locator('.od-find-list .od-item').first().click();
    await page.keyboard.press('Escape');
    assert.equal(await page.locator('.od-selected').count(), 0);
    await page.keyboard.press('Delete');
    assert.equal(await count('delete'), 0);
    await page.keyboard.press('Control+a');
    await page.keyboard.press('Control+c');
    assert(!(await last('copy')).paths.includes(oid(11)));
    await item(4).click();
    await receive({ cut: [oid(4)] });
    await page.keyboard.press('F2');
    assert.equal(await page.locator('.od-edit').count(), 1);
    await receive({ replaced: [oid(4), oid(88)] });
    await receive({ items: initial.map((it) => (it.path === oid(4) ? file(88, '绘图板', 'lnk') : it)) });
    assert.equal(await page.locator('.od-edit').count(), 0);
    assert.equal(await count('rename'), 0);
    assert.equal(await count('cancelCut'), 1);
    assert.equal(await page.locator('.od-cut,.od-selected').count(), 0);
    assert.deepEqual((await saved()).loose[oid(88)], fixed.loose[oid(4)]);
    await page.keyboard.press('Delete');
    assert.equal(await count('delete'), 0);
    const second = file(50, '绘图板', 'lnk', { source: 'public' });
    await receive({ items: [...initial, second] });
    assert.equal(await item(50).locator('.od-public').textContent(), '公共');
    assert.equal(await item(50).locator('.od-name').textContent(), '绘图板');
    await item(50).click();
    await page.keyboard.press('F2');
    assert.equal(await page.locator('.od-edit').inputValue(), '绘图板');
    await page.keyboard.press('Escape');
    console.log(
      'Selection visibility, replacement, clipboard acknowledgments and public item disambiguation passed.',
    );
    console.log('Initial layout, wallpaper messages, keyboard and rename passed.');

    await mount();
    const header = box(93).locator('.od-title');
    await drag(header, { x: area.x + 665, y: area.y + 186 });
    let changed = await saved();
    assert(changed.boxes.at(-1).x > 420);
    const grip = box(93).locator('.od-grip');
    const point = await center(grip);
    await drag(grip, { x: point.x + 55, y: point.y + 40 });
    changed = await saved();
    assert(changed.boxes.at(-1).w > 335 && changed.boxes.at(-1).h > 245);
    const tools = () => box(93).getByRole('button', { name: '格子设置' }).click();
    await tools();
    await click('锁定位置');
    const locked = await saved();
    assert(locked.boxes.at(-1).lock);
    await drag(header, { x: 260, y: 200 });
    assert.deepEqual(await saved(), locked);
    await tools();
    await click('解除锁定');
    await tools();
    await click('切换为大图标');
    assert((await saved()).boxes.at(-1).big);
    await tools();
    await click('排序方式');
    await click('按修改时间排序');
    assert.equal((await saved()).boxes.at(-1).items[0], oid(12));
    await tools();
    await click('重命名格子');
    await page.locator('.od-edit').fill('收件箱');
    await page.keyboard.press('Enter');
    assert.equal(await header.textContent(), '收件箱');
    await box(93).getByRole('button', { name: '收起' }).click();
    assert((await saved()).boxes.at(-1).fold);
    assert.equal(await page.evaluate(() => avoids.at(-1).at(-1).h), 46);
    assert.equal(await count('tracking'), 0);
    await tools();
    await click('解散格子');
    await click('解散格子');
    assert.equal((await saved()).boxes.length, 1);
    assert((await saved()).loose[oid(10)]);
    await menu();
    await click('新建格子');
    await page.locator('.od-edit').fill('临时');
    await page.keyboard.press('Enter');
    assert.equal((await saved()).boxes.at(-1).name, '临时');
    for (const [kind, label] of [
      ['txt', '文本文档'],
      ['docx', 'Word 文档'],
      ['xlsx', 'Excel 工作表'],
      ['folder', '文件夹'],
    ]) {
      await page.mouse.click(area.x + 1090, area.y + 460, { button: 'right' });
      await click('新建');
      await click(label);
      assert.deepEqual(await last('new'), { do: 'new', kind });
    }
    console.log('Box move, resize, lock, sort, rename, fold, dissolve and creation passed.');

    await mount();
    const pile = { x: area.x + 304, y: area.y + 211 };
    await drag(item(3), pile);
    assert((await saved()).boxes[0].items.includes(oid(3)));
    assert.equal(await count('into'), 0);
    assert.equal(await count('drag'), 0);
    assert.deepEqual(await last('tracking'), { do: 'tracking', active: false });
    await drag(item(3), { x: area.x + 808, y: area.y + 204 });
    assert((await saved()).loose[oid(3)]);
    await drag(item(4), item(8));
    assert.deepEqual(await last('into'), { do: 'into', paths: [oid(4)], to: oid(8), effect: 'move' });
    await drag(item(5), item(8), 'Control');
    assert.deepEqual((await last('into')).paths, [oid(4)]);
    assert.match(await page.locator('.od-prompt').textContent(), /2 项/);
    await page.mouse.click(area.x + 730, area.y + 700);
    assert.equal(await page.locator('.od-prompt').count(), 0);
    assert.deepEqual((await last('into')).paths, [oid(4)]);
    await drag(item(5), item(8), 'Control');
    await click('复制');
    assert.equal((await last('into')).effect, 'copy');
    assert.deepEqual((await last('into')).paths.sort(), [oid(4), oid(5)]);
    await drag(item(6), item(2));
    assert.equal(await page.locator('.od-prompt').count(), 0);
    assert.equal((await last('into')).to, oid(2));
    await drag(item(7), pile, 'Alt');
    assert.deepEqual((await last('drag')).paths, [oid(7)]);
    const inside = await center(item(8));
    const drop = async (token, where) => receive({ drop: { type: 'drop', token, ...where } });
    await drop('same', inside);
    assert.deepEqual(await last('drop'), { do: 'drop', token: 'same', cancel: true });
    await receive({ dragEnd: 1 });
    await drop('outside', { x: 10, y: 20 });
    assert((await last('drop')).cancel);
    await drop('folder', inside);
    assert.deepEqual(await last('drop'), { do: 'drop', token: 'folder', effect: 'copy', to: oid(8) });
    await drop('bin', await center(item(2)));
    assert((await last('drop')).cancel);
    await receive({ drop: { type: 'over', ...pile } });
    await drop('incoming', pile);
    assert.deepEqual(await last('drop'), { do: 'drop', token: 'incoming', effect: 'copy', to: '' });
    await receive({ landing: ['新建文档.txt'] });
    const arrived = file(52, '新建文档.txt', 'txt');
    await receive({ items: [...initial, arrived] });
    assert((await saved()).boxes[0].items.includes(oid(52)));
    const prev = await saved();
    await receive({ items: initial });
    assert((await saved()).gone[oid(52)] > 0);
    await receive({ items: [...initial, arrived] });
    assert.deepEqual(await saved(), prev);
    await receive({ rename: oid(52) });
    await page.keyboard.press('Escape');
    assert.equal(await count('rename'), 0);
    const start = await center(item(4));
    await page.mouse.move(start.x, start.y);
    await page.mouse.down();
    await page.mouse.move(start.x + 40, start.y + 5);
    await receive({ dragOutside: true });
    await page.mouse.up();
    assert.deepEqual((await last('drag')).paths, [oid(4)]);
    // Crossing a window over the desktop hands the drag to the Shell. Coming back still files the icon.
    await drop('returned', pile);
    assert.deepEqual(await last('drop'), { do: 'drop', token: 'returned', cancel: true });
    await receive({ dragEnd: 1 });
    assert((await saved()).boxes[0].items.includes(oid(4)));
    await page.mouse.move(area.x + 178, area.y + 5);
    await page.mouse.down();
    await page.mouse.move(area.x + 94, area.y + 200, { steps: 6 });
    await page.mouse.up();
    assert((await page.locator('.od-loose .od-selected').count()) >= 2);
    await page.keyboard.press('Control+c');
    assert((await last('copy')).paths.length >= 2);
    console.log('Pointer selection, internal rearrangement, folders, bin protection and native drag/drop passed.');

    await mount();
    await page.mouse.click(pile.x, pile.y, { button: 'right' });
    await click('新建');
    await click('文本文档');
    await receive({ items: [...initial, arrived] });
    await receive({ landing: ['新建文档.txt'] });
    assert((await saved()).boxes[0].items.includes(oid(52)));
    const injection = file(111, '<svg onload="window.bad=1">.pdf', 'pdf');
    const many = [
      ...initial,
      injection,
      ...Array.from({ length: 220 }, (_, i) => file(i + 250, '资料 ' + i + '.txt', 'txt')),
    ];
    await mount({ boxes: [], loose: {}, gone: {} }, many);
    const old = await saved();
    await receive({ area: { x: 35, y: 40, width: 345, height: 296 } });
    assert.deepEqual(await saved(), old);
    assert.equal(Object.keys(old.loose).length, many.length);
    assert((await page.locator('.od-overflow').textContent()).startsWith('+'));
    const cells = await page
      .locator('.od-loose .od-item')
      .evaluateAll((ns) => ns.map((n) => [n.offsetLeft, n.offsetTop].join(',')));
    assert.equal(cells.length, new Set(cells).size);
    await page.locator('.od-launcher').click();
    assert.equal(await page.locator('.od-find-list .od-item').count(), many.length);
    await page.locator('.od-query').fill('资料 218');
    assert.equal(await page.locator('.od-find-list .od-item').count(), 1);
    await shot('compact');
    await page.keyboard.press('Enter');
    assert.equal((await last('open')).paths[0], oid(468));
    await page.keyboard.press('Escape');
    await receive({ area });
    await page.locator('#desk').focus();
    await page.keyboard.press('Control+f');
    await page.locator('.od-query').fill('svg onload');
    assert.equal(await page.locator('.od-find-list .od-name').textContent(), injection.name);
    assert.equal(await page.evaluate(() => !!window.bad), false);
    const pixel =
      'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVQIHWP4z8DwHwAFAAH/VscvDQAAAABJRU5ErkJggg==';
    await receive({ icons: { [injection.path]: pixel, [oid(3)]: 'https://example.invalid/test.png' } });
    assert.equal(await page.locator('.od-find-list img').count(), 1);
    await page.keyboard.press('Escape');
    await page.evaluate(() => LiteOrganizer.destroy());
    assert.equal(await page.locator('#desk').count(), 0);
    await boardCheck(browser, errors, network);
    assert.deepEqual(errors, []);
    assert.deepEqual(network, []);
    console.log(
      'Late landing, transient files, safe names, cached icons, tiny workspace, search, offline isolation and disposal passed.',
    );
  } finally {
    await browser.close();
  }
}
run().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
