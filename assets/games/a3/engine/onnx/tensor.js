const ARRAY_TYPES = {float32:Float32Array, uint8:Uint8Array, int64:BigInt64Array};
const elements = dims => dims.reduce((a,b)=>a*b,1);

// The host bridge sends the array bytes. In particular, card masks stay int64
// all the way through and never pass through a JSON number conversion.
export class Tensor {
  constructor(dtype, data, shape) {
    if (!(data instanceof ARRAY_TYPES[dtype]) || !shape.every(n=>Number.isInteger(n) && n>0) ||
        data.length !== elements(shape)) throw new Error('牌局输入尺寸不匹配');
    this.dtype=dtype;
    this.shape=shape;
    this.data=data;
  }
}

export function values(outputs, name, length) {
  const t=outputs?.[name];
  if (t?.dtype !== 'float32' || !(t.data instanceof Float32Array) ||
      t.data.length !== length || !Array.isArray(t.shape) || elements(t.shape) !== length ||
      !t.data.every(Number.isFinite)) throw new Error('牌局模型输出无效');
  return t.data;
}

// Split only independent batch rows, never the actions in a policy row.
// This keeps the worst-case request small even with many five-card choices.
export async function evaluateRows(run, model, feeds, outputName, width=1) {
  const inputs = Object.entries(feeds);
  const rows = inputs[0][1].shape[0];
  const bytes = inputs.reduce((total,[,item])=>total+item.data.byteLength,0);
  const chunk = Math.max(1, Math.min(128, Math.floor(1500000 * rows / bytes)));
  if (rows <= chunk) return values(await run(model,feeds),outputName,rows*width);
  const scores = new Float32Array(rows*width);
  for (let first=0;first<rows;first+=chunk) {
    const count=Math.min(chunk,rows-first);
    const batch = Object.fromEntries(inputs.map(([key,t])=>{
      const size=t.data.length/rows;
      const slice=t.data.slice(first*size,(first+count)*size);
      return [key,new Tensor(t.dtype,slice,[count,...t.shape.slice(1)])];
    }));
    scores.set(values(await run(model,batch),outputName,count*width),first*width);
  }
  return scores;
}
