// A3 · apps/server/src/onnx/models.ts. The runtime receives only encoded tensors.
import { Tensor, values, evaluateRows } from './tensor.js';
import { FILES } from './files.js';
import { rlFeeds } from './rl.js';
import { atDeal, legalMoves, takeSnapshot } from './snapshot.js';

export const ONNX_ENGINES=Object.freeze(Object.keys(FILES));
export const ENGINE_NAMES=Object.freeze({
  rl:'老江湖',
  ultra:'透视眼',greedy:'愣头青',easy:'休闲',normal:'小跟班',expert:'挑战',
});

function best(moves,scores,allowed=moves) {
  return allowed.reduce((a,b)=>scores[moves.indexOf(b)]>scores[moves.indexOf(a)]?b:a);
}

async function declares(engine,snapshot,run) {
  const s=atDeal(snapshot);
  if (engine==='rl') {
    const out=await run('rl',rlFeeds(Tensor,s,'declare'));
    const q=values(out,'declare_q',2);
    return q[1]>q[0];
  }
  throw new Error('未知的电脑打法');
}

async function choose(engine,s,moves,run) {
  if (engine==='rl') {
    const q=await evaluateRows(run,'rl',rlFeeds(Tensor,s,moves),'play_q');
    return best(moves,q);
  }
  throw new Error('未知的电脑打法');
}

export async function decide(engine,view,log,quick,signal) {
  const snapshot=takeSnapshot(view,log);
  async function run(model,feeds) {
    signal.throwIfAborted();
    if (typeof globalThis.LiteA3?.infer!=='function') throw new Error('本地牌局模型暂不可用');
    const outputs=await globalThis.LiteA3.infer(model,feeds,signal);
    signal.throwIfAborted();
    return outputs;
  }
  if (snapshot.mayDeclare && await declares(engine,snapshot,run)) return {type:'declare'};
  const moves=legalMoves(snapshot);
  const move=moves.length>1?await choose(engine,snapshot,moves,run):moves[0];
  return move?{type:'play',cards:move.cards}:{type:'pass'};
}
