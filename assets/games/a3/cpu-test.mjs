// Optional full bridge test. Only the test parent can dispatch an allowlisted
// game tensor. The sandbox still receives the production a3-bridge.js verbatim.
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { FILES } from './engine/onnx/files.js';

export async function cpuHost(source,here,page){
  process.env.ORT_DISABLE_TELEMETRY='1';
  const ort=createRequire(resolve(source,'package.json'))('onnxruntime-node');
  const expected=new Set(Object.values(FILES).flat());
  const sessions=new Map(), counts=new Map();
  const types={int64:BigInt64Array,float32:Float32Array,uint8:Uint8Array};
  const errors=[];
  async function execute({model,inputs}) {
    assert(expected.has(model),'unrecognized A3 model');
    if(!sessions.has(model)){
      const path=resolve(here,'models',model+'.onnx');
      sessions.set(model,await ort.InferenceSession.create(path,{
        executionProviders:['cpu'],intraOpNumThreads:1,interOpNumThreads:1,graphOptimizationLevel:'all'
      }));
    }
    const session=sessions.get(model);
    const feeds={};
    assert.deepEqual(Object.keys(inputs).sort(),[...session.inputNames].sort());
    let bytes=0;
    for(const meta of session.inputMetadata){
      const tensor=inputs[meta.name];
      assert.equal(tensor.dtype,meta.type);
      const values=new types[tensor.dtype](Uint8Array.from(Buffer.from(tensor.data,'base64')).buffer);
      bytes+=values.byteLength;
      assert.equal(values.length,tensor.shape.reduce((v,n)=>v*n,1));
      feeds[meta.name]=new ort.Tensor(tensor.dtype,values,tensor.shape);
    }
    assert(bytes<=16*1024*1024);
    const result=await session.run(feeds);
    const outputs={};
    for(const [key,t] of Object.entries(result)){
      assert.equal(t.type,'float32');
      outputs[key]={dtype:t.type,shape:t.dims,data:Buffer.from(t.data.buffer,t.data.byteOffset,t.data.byteLength).toString('base64')};
    }
    counts.set(model,1+(counts.get(model)||0));
    return {outputs};
  }
  await page.exposeBinding('__a3CPU',async({frame},payload)=>{
    try {
      assert.equal(frame,page.mainFrame());
      return await execute(payload);
    }catch(error){
      errors.push(error);
      console.error(String(error));
      return {error:'本机推理未完成'};
    }
  });
  return {
    counts,errors,
    async close(){
      for(const s of sessions.values())await s.release();
      sessions.clear();
    },
    check(){
      assert.deepEqual(errors,[]);
      assert.deepEqual([...counts.keys()].sort(),[...expected].sort());
    }
  };
}
