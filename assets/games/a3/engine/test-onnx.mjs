// Browser-side contract checks. Run with node test-onnx.mjs, no runtime or model files needed.
import assert from 'node:assert/strict';
import {
  ENGINE_NAMES,ONNX_ENGINES,newGame,autoAsync,apply,auto,fallback,pause,save,restore,view
} from './index.js';
import { createGame, legalPlays, STANDARD_RULES } from './game.js';

const tensor = data => ({dtype:'float32',data:new Float32Array(data),shape:[data.length]});
const normal = () => newGame(undefined,{seed:0,difficulty:'rl_v9'});
assert.deepEqual(ONNX_ENGINES.map(id=>ENGINE_NAMES[id]),
  ['大宗师','轻大师','快枪手','老江湖','小算盘','初学徒']);
for(const difficulty of [...ONNX_ENGINES,'ultra','greedy']) {
  const fresh=newGame(undefined,{seed:0,difficulty,quick:true});
  assert.deepEqual(restore(save(fresh)),fresh);
}
const legacy=save(newGame(undefined,{seed:1}));
delete legacy.quick;
assert.equal(restore(legacy).quick,false);

async function stale(change) {
  let done, bridgeSignal;
  globalThis.LiteA3={infer:(model,inputs,signal)=>{
    bridgeSignal=signal;
    return new Promise(resolve=>{ done=resolve; });
  }};
  const game=normal();
  const controller=new AbortController();
  const started=autoAsync(game,{signal:controller.signal});
  assert.equal((await autoAsync(game)).cancelled,true);
  change(game,controller);
  const before=save(game);
  assert.equal(bridgeSignal.aborted,true);
  // Deliberately emulate an uncooperative native worker returning too late.
  done({q_value:tensor([1,0])});
  assert.equal((await started).cancelled,true);
  assert.deepEqual(save(game),before);
}
await stale((s,c)=>c.abort());
await stale(s=>{pause(s);pause(s,false);});
await stale(s=>assert.equal(apply(s,{type:'declare'},0).ok,true));
await stale(s=>assert.equal(fallback(s).ok,true));

for (const infer of [undefined,async()=>{throw Error('offline');},async()=>({}),
                      async()=>({q_value:tensor([1,NaN])}),async()=>({q_value:tensor([1])})]) {
  globalThis.LiteA3={infer};
  const state=normal(), initial=save(state);
  assert.equal(auto(state).ok,false);
  const result=await autoAsync(state);
  assert.equal(result.ok,false);
  assert.deepEqual(save(state),initial);
  assert.equal(fallback(state).ok,true);
  assert.equal(state.difficulty,initial.difficulty);
  assert.equal(view(state).step,1);
}

// Every possible five-diamond opening is legal. Exercise more than one IPC
// chunk and check the action from the very last row can win across chunks.
for (const difficulty of ['rl','rl_v6','rl_v9']) {
  const state=newGame(undefined,{seed:1,difficulty});
  const hands=[0,1,2,3].map(s=>Array.from({length:13},(_,r)=>4*r+s));
  state.game=createGame(hands,STANDARD_RULES,1);
  const legal=legalPlays(state.game,0);
  assert.ok(legal.length>128);
  let calls=0, ranked=0;
  globalThis.LiteA3={infer:async(model,feeds)=>{
    calls++;
    const n=Object.values(feeds)[0].shape[0];
    assert.ok(n>0 && n<=128);
    if (calls===1) return difficulty==='rl'?{declare_q:tensor([1,0])}:{q_value:tensor([0,1])};
    const scores=Array.from({length:n},()=>++ranked);
    return {[difficulty==='rl'?'play_q':'q_value']:tensor(scores)};
  }};
  const result=await autoAsync(state);
  assert.equal(result.ok,true);
  assert.equal(ranked,legal.length);
  assert.deepEqual(result.action.cards,legal.at(-1).cards);
}

// Swapping the other players' hidden cards must have no effect on any model input.
for(const difficulty of ONNX_ENGINES) {
  const state=newGame(undefined,{seed:0,difficulty,quick:true});
  const rival=structuredClone(state);
  const a=(state.game.turn+1)%4, b=(state.game.turn+2)%4;
  [rival.game.hands[a],rival.game.hands[b]]=[rival.game.hands[b],rival.game.hands[a]];
  async function collect(state){
    const trace=[];
    globalThis.LiteA3={infer:async (model,feeds)=>{
      trace.push([model,feeds]);
      if(model.endsWith('-declare'))return {delta_ev:tensor([0]),p_win_1st:tensor([0])};
      if(model.endsWith('-play'))return {action_logits:tensor(new Float32Array(feeds.action_meta.shape[0]))};
      if(model==='rl')return {declare_q:tensor([1,0]),play_q:tensor(new Float32Array(feeds.obs_static.shape[0]))};
      return {q_value:tensor(new Float32Array(feeds.obs_action.shape[0]))};
    }};
    assert.equal((await autoAsync(state)).ok,true);
    return trace;
  }
  const first=await collect(state);
  assert.ok(first.length>=2);
  assert.deepEqual(first,await collect(rival));
}
delete globalThis.LiteA3;
console.log('A3 model controls, stale turns, fallback, split batches, and hidden-card isolation passed.');
