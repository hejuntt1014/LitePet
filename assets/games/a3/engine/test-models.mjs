// Standalone CPU smoke and optional native-host parity fixtures. Never in the browser bundle.
// node test-models.mjs <a3-3d source directory> [--golden <new fixture directory>]
import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { endianness } from 'node:os';
import { resolve, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { autoAsync, newGame, view, save, restore, isOver, ONNX_ENGINES } from './index.js';
import { FILES } from './onnx/files.js';

const [source,flag,output]=process.argv.slice(2);
assert.ok(source && (!flag || (flag==='--golden' && output)), 'node test-models.mjs <a3-3d> [--golden <folder>]');
process.env.ORT_DISABLE_TELEMETRY='1';
const ort=createRequire(resolve(source,'package.json'))('onnxruntime-node');
const dir=fileURLToPath(new URL('../models/',import.meta.url));
const golden=flag==='--golden'?resolve(output):null;
if (golden) mkdirSync(golden,{recursive:true});
assert.equal(endianness(),'LE');

const sessions=new Map();
const expected=new Set(Object.values(FILES).flat());
const counts=new Map();
let requests=0, largest=0, error=null;
function wire(tensors) {
  return Object.fromEntries(Object.entries(tensors).map(([name,{dtype,shape,data}])=>[
    name,{dtype,shape,data:Buffer.from(data.buffer,data.byteOffset,data.byteLength).toString('base64')},
  ]));
}

async function infer(model,inputs,signal) {
  signal.throwIfAborted();
  assert.ok(expected.has(model));
  if (!sessions.has(model)) {
    const session=await ort.InferenceSession.create(join(dir,model+'.onnx'),{
      executionProviders:['cpu'],graphOptimizationLevel:'all',
      intraOpNumThreads:/batch|critic/.test(model)?2:1,interOpNumThreads:1,
    });
    sessions.set(model,session);
  }
  const session=sessions.get(model);
  assert.deepEqual(Object.keys(inputs).sort(),[...session.inputNames].sort());
  const feeds={};
  let bytes=0;
  for (const meta of session.inputMetadata) {
    const {dtype,shape,data}=inputs[meta.name];
    assert.equal(dtype,meta.type);
    assert.equal(shape.length,meta.shape.length);
    meta.shape.forEach((n,i)=>{if(typeof n==='number') assert.equal(n,shape[i]);});
    bytes+=data.byteLength;
    feeds[meta.name]=new ort.Tensor(dtype,data,shape);
  }
  largest=Math.max(largest,bytes);
  assert.ok(bytes<=16*1024*1024);
  const result=await session.run(feeds);
  const outputs=Object.fromEntries(Object.entries(result).map(([name,t])=>[
    name,{dtype:t.type,data:t.data,shape:t.dims},
  ]));
  if (golden && !counts.has(model)) {
    writeFileSync(join(golden,model+'.json'),JSON.stringify({model,inputs:wire(inputs),outputs:wire(outputs)}));
  }
  counts.set(model,(counts.get(model)??0)+1);
  requests++;
  return outputs;
}

async function play(difficulty,quick) {
  let state=newGame(undefined,{seed:0,difficulty,quick});
  const models=new Set();
  globalThis.LiteA3={infer:async(...args)=>{
    models.add(args[0]);
    try {return await infer(...args);}
    catch (cause) {error=cause;throw cause;}
  }};
  let steps=0;
  while (!isOver(state)) {
    const answer=await autoAsync(state);
    if(!answer.ok) throw error || new Error(answer.error+' ('+difficulty+', '+steps+')');
    assert.ok(++steps<=209);
    if(steps%13===0) state=restore(save(state));
  }
  const scores=view(state).scores;
  assert.equal(scores.reduce((a,b)=>a+b,0),0);
  assert.deepEqual(restore(save(state)),state);
  const files=FILES[difficulty];
  const wanted=quick && files.length===4?files.slice(0,2):files;
  assert.deepEqual([...models].sort(),[...wanted].sort());
  console.log(JSON.stringify({difficulty,quick,steps,scores,models:[...models]}));
}
try {
  for(const id of ONNX_ENGINES) {
    if (FILES[id].length===4) await play(id,true);
    await play(id,false);
  }
  assert.deepEqual([...counts.keys()].sort(),[...expected].sort());
  console.log(JSON.stringify({requests,largest,counts:Object.fromEntries(counts)}));
} finally {
  delete globalThis.LiteA3;
  for(const session of sessions.values()) await session.release();
}
