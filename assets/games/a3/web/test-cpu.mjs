// Full production UI and the actual A3 host wire format, with the original
// project's CPU runtime in the parent. No fetch, web server or user data.
import assert from 'node:assert/strict';
import { join } from 'node:path';
import * as E from '../engine/index.js';
import { FILES } from '../engine/onnx/files.js';
import { game, qa } from './config.mjs';
import { harness } from './browser.mjs';

const file=process.argv.includes('--candidate')?join(qa,'candidate.html'):join(game,'index.html');
const app=await harness({file,cpu:true});
const choices=process.argv.find(arg=>arg.startsWith('--engine='))?.slice(9);
const engines=choices?choices.split(','):E.ONNX_ENGINES;
const actorIds=['deepseek','claude','gpt','gemini'];
try{
  for(const id of engines) {
    const match=E.newGame(actorIds,{seed:0,difficulty:id,quick:false});
    const options={avatars:actorIds,bots:[id,id,id],trustee:id,quick:false,fast:true};
    const saved={version:2,options,settings:{sfx:0,voice:false,cutscenes:false},active:{
      gameId:'fixture-'+id,round:1,playedAt:Date.now(),totals:[0,0,0,0],options,match:E.save(match),trustee:true
    }};
    const before=new Map(app.host.counts);
    const frame=await app.open(saved);
    await frame.getByTestId('a3-resume').click();
    await frame.locator('main.table').waitFor();
    let last=0,changed=Date.now();
    while(true){
      const status=await app.page.evaluate(()=>{
        const saved=window.events.filter(x=>x.type==='save').at(-1)?.data;
        return {end:window.events.filter(e=>e.type==='end'),step:saved?.active?.match?.moves?.length||0};
      });
      assert.deepEqual(app.host.errors,[]);
      if(status.end.length){
        assert.equal(status.end.length,1);
        break;
      }
      if(status.step>last){
        if(Math.floor(status.step/15)>Math.floor(last/15))console.log(id,status.step,'moves');
        last=status.step;
        changed=Date.now();
      }
      assert(Date.now()-changed<50000,'no action for 50 seconds at '+id+' '+last);
      await app.page.waitForTimeout(400);
    }
    await frame.locator('.result .score').first().waitFor({timeout:30000});
    await app.page.waitForTimeout(2700);
    assert.equal(await frame.locator('.result .score').count(),4);
    const data=await app.saved();
    assert.equal(data.active,null);
    const final=E.restore(data.history[0].match);
    assert(E.isOver(final));
    assert.equal(E.view(final).scores.reduce((v,n)=>v+n,0),0);
    assert.equal((await app.events()).filter(e=>e.type==='end').length,1);
    const used=[...app.host.counts.keys()].filter(key=>app.host.counts.get(key)!==before.get(key));
    assert.deepEqual(used.sort(),[...FILES[id]].sort());
    await app.shot('onnx-'+id);
    await app.verify();
    console.log(JSON.stringify({id,moves:final.game.log.length,scores:final.game.scores,used}));
  }
  if(!choices)app.host.check();
  console.log('A3 browser CPU requests',Object.fromEntries(app.host.counts));
} catch(error) {
  await app.shot('cpu-error');
  console.error((await app.events()).filter(e=>e.type==='error'));
  throw error;
} finally {await app.close();}
