// From assets/games/a3, run node web/test-playback.mjs [project] [--candidate].
// Sample signal magnitudes only. The production game and bridge run unchanged.
// No microphone, system-volume changes, raw audio export or saved user data.
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { game, qa } from './config.mjs';
import { harness } from './browser.mjs';
import * as Engine from '../engine/index.js';

function meter() {
  if (window === window.top) return;
  const edges = new WeakMap();
  const buses = new Map();
  const samples = { contexts: 0, outputs: 0, clicks: 0, effects: 0, lines: 0, peak: 0, fxPeak: 0, linePeak: 0 };
  let context;
  const meters = [];
  const connect = AudioNode.prototype.connect;
  function observe(node, key) {
    const analyser = node.context.createAnalyser();
    analyser.fftSize = 32768;
    // Parallel tap only, leaving the original route to destination intact.
    connect.call(node, analyser);
    meters.push({ analyser, key, values: new Float32Array(analyser.fftSize) });
  }
  function sample() {
    for (const { analyser, key, values } of meters) {
      if (analyser.context.state !== 'running') continue;
      analyser.getFloatTimeDomainData(values);
      let peak = samples[key];
      for (let i = 0; i < values.length; i++) peak = Math.max(peak, Math.abs(values[i]));
      samples[key] = peak;
    }
  }
  AudioNode.prototype.connect = function (to, ...args) {
    const result = connect.call(this, to, ...args);
    edges.set(this, to);
    if (to instanceof AudioDestinationNode) {
      samples.outputs++;
      if (context !== this.context) {
        context = this.context;
        samples.contexts++;
        buses.clear();
        meters.length = 0;
      }
      observe(this, 'peak');
    }
    if (to instanceof DynamicsCompressorNode && this instanceof GainNode) {
      const fx = buses.size === 0;
      buses.set(this, fx ? 'effects' : 'lines');
      observe(this, fx ? 'fxPeak' : 'linePeak');
    }
    return result;
  };
  const start = AudioBufferSourceNode.prototype.start;
  AudioBufferSourceNode.prototype.start = function (...args) {
    const result = start.apply(this, args);
    let next = this;
    for (let parent = 0; parent < 8 && next; parent++) {
      const bus = buses.get(next);
      if (bus) { samples[bus]++; break; }
      next = edges.get(next);
    }
    return result;
  };
  addEventListener('click', e => { if (e.isTrusted) samples.clicks++; }, true);
  setInterval(sample, 45);
  window.soundProbe = {
    read() {
      sample();
      return { ...samples, state: context?.state, time: context?.currentTime, hidden: document.hidden,
        autoplay: document.featurePolicy?.allowsFeature('autoplay') };
    },
    reset() { samples.fxPeak = samples.linePeak = samples.peak = 0; },
    suspend: () => context.suspend(),
    close: () => context.close(),
  };
}

const file = process.argv.includes('--candidate') ? join(qa, 'candidate.html') : join(game, 'index.html');
const app = await harness({ file });
const { page } = app;
let frame;
const read = () => frame.evaluate(() => window.soundProbe.read());
const reset = () => frame.evaluate(() => window.soundProbe.reset());
const button = label => frame.getByRole('button', { name: label, exact: true });
async function signal(label, voice = false) {
  const until = Date.now() + 6000;
  let levels;
  do {
    await page.waitForTimeout(100);
    levels = await read();
    if (levels.peak > 0.001 && levels.fxPeak > 0.001 && (!voice || levels.linePeak > 0.001)) break;
  } while (Date.now() < until);
  console.log(label, JSON.stringify(levels));
  assert.equal(levels.state, 'running');
  assert(levels.clicks > 0 && levels.time > 0 && levels.outputs > 0);
  assert(levels.effects > 0 && levels.peak > 0.001 && levels.fxPeak > 0.001);
  if (voice) assert(levels.lines > 0 && levels.linePeak > 0.001);
}
try {
  await page.addInitScript(meter);
  await page.evaluate(() => {
    document.querySelector('iframe').allow = "camera 'none'; microphone 'none'; geolocation 'none'; payment 'none'; usb 'none'; serial 'none'; clipboard-read 'none'; clipboard-write 'none'; display-capture 'none'; fullscreen 'none'";
  });
  frame = await app.open();
  assert.equal((await read()).contexts, 0);
  await button('设置').click();
  assert.equal(Number(await frame.locator('input.slider').inputValue()), 0.8);
  await signal('First settings click');
  await page.waitForTimeout(1000);
  await app.hide(true);
  await page.waitForTimeout(100);
  await reset();
  const starts = (await read()).effects;
  await button('关闭').click();
  await page.waitForTimeout(300);
  const muted = await read();
  assert.equal(muted.effects, starts);
  assert.equal(muted.peak, 0);
  await frame.evaluate(() => window.soundProbe.suspend());
  await app.hide(false);
  await frame.waitForFunction(() => window.soundProbe.read().state === 'running');
  await frame.evaluate(() => window.soundProbe.suspend());
  await reset();
  await button('设置').click();
  await signal('After visibility restore and suspension');
  await app.verify();

  const avatars = ['deepseek', 'claude', 'gpt', 'gemini'];
  let state;
  for (let seed = 1; seed <= 200; seed++) {
    state = Engine.newGame(avatars, { seed });
    if (Engine.view(state).turn === 0) break;
  }
  assert.equal(Engine.view(state).turn, 0);
  const options = { avatars, trustee: 'normal', bots: ['normal','normal','normal'], untimed: true };
  frame = await app.open({ version: 2, options, active: { options, gameId: 'audio', round: 1,
    playedAt: Date.now(), totals: [0,0,0,0], match: Engine.save(state), trustee: false } });
  await frame.getByTestId('a3-resume').click();
  const declare = frame.locator('.brag');
  await declare.waitFor();
  // Isolate a hand selection from the turn bell and the click on the resume button.
  await page.waitForTimeout(2100);
  const card = frame.locator('.hand [data-card="0"]');
  await reset();
  const count = (await read()).effects;
  const target = await card.boundingBox();
  await page.mouse.click(target.x + 18, target.y + 42);
  assert.equal(await card.getAttribute('aria-pressed'), 'true');
  await signal('Card selection');
  assert((await read()).effects > count);
  await page.waitForTimeout(1200);
  await reset();
  const box = await declare.boundingBox();
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await signal('Declaration and character line', true);
  await app.verify();

  frame = await app.open({ version: 2, settings: { sfx: 0, voice: false } });
  await button('设置').click();
  await page.waitForTimeout(400);
  assert.equal((await read()).peak, 0);
  assert.equal(Number(await frame.locator('input.slider').inputValue()), 0);
  await app.verify();

  frame = await app.open();
  await button('设置').click();
  await signal('New game frame');
  await frame.evaluate(() => window.soundProbe.close());
  await reset();
  await button('关闭').click();
  await signal('New gesture after audio context was closed');
  assert.equal((await read()).contexts, 2);
  await app.verify();
} catch (error) {
  if (frame) console.error('At failure:', await read().catch(() => 'frame not ready'));
  throw error;
} finally {
  await app.close();
}
