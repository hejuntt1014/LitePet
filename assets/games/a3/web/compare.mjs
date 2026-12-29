// Only qa/react.html exposes the original game store to the supplied A3 fixtures.
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { harness } from './browser.mjs';
import { qa, modules, read } from './config.mjs';

const app=await harness({file:join(qa,'react.html')});
try {
  const frame=await app.open();
  assert.equal(await frame.evaluate(()=>typeof window.S?.get),'function');
  await frame.addScriptTag({content:read(modules,'../e2e/scenes.js')});
  for(const [width,height] of [[1120,630],[950,630],[1280,720]]) {
    await app.page.setViewportSize({width,height});
    if(width===1120)await app.shot('title-1120');
    const ms=await frame.evaluate(()=>window.scenes.five());
    await app.page.waitForTimeout(ms);
    await app.shot('five-'+width);
    assert.equal(await frame.locator('main.table .hand [data-card]').count(),8);
    assert.deepEqual(await frame.evaluate(()=>[innerWidth,innerHeight]),[width,height]);
  }
  await app.verify();
} catch(error) {
  await app.shot('qa-error');
  console.error((await app.events()).filter(e=>e.type==='error'));
  throw error;
} finally {await app.close();}
