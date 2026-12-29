// This bridge is injected only into LitePet's bundled A3 document. The host
// retains the game session ID and all native model paths.
(() => {
  'use strict';
  const tensorTypes = new Map([
    ['float32', Float32Array],
    ['int64', BigInt64Array],
    ['uint8', Uint8Array],
  ]);
  const name = /^[a-z][a-z0-9_]{0,63}$/;
  const modelName = /^(?:(?:grand|rnad)-(?:play|declare|batch|critic)|rl(?:-v[69])?)$/;
  const limit = 16 * 1024 * 1024;
  const abortError = () => new DOMException('已取消本次推理', 'AbortError');
  let serial = 0,
    live = null,
    queued = null;

  function encode(bytes) {
    if (bytes.toBase64) return bytes.toBase64();
    // All non-final segments are multiples of three, without padding.
    const chunks = [];
    for (let i = 0; i < bytes.length; i += 24576) {
      chunks.push(btoa(String.fromCharCode(...bytes.subarray(i, i + 24576))));
    }
    return chunks.join('');
  }
  function decode(data) {
    if (Uint8Array.fromBase64) return Uint8Array.fromBase64(data);
    const binary = atob(data);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < bytes.length; i++) bytes[i] = binary.charCodeAt(i);
    return bytes;
  }
  function size(shape) {
    if (
      !Array.isArray(shape) ||
      shape.length > 8 ||
      !shape.every((n) => Number.isSafeInteger(n) && n >= 0 && n <= limit)
    ) {
      throw Error('牌局数据尺寸无效');
    }
    return shape.reduce((a, b) => a * b, 1);
  }
  function pack(model, inputs) {
    if (typeof model !== 'string' || !modelName.test(model)) throw Error('不支持的牌手模型');
    const fields = Object.entries(inputs);
    if (!fields.length || fields.length > 16) throw Error('牌局输入数量无效');
    const packed = Object.create(null);
    let total = 0;
    for (const [key, { dtype, shape, data }] of fields) {
      const type = tensorTypes.get(dtype);
      if (!name.test(key) || !type || !(data instanceof type) || data.length !== size(shape)) {
        throw Error('牌局输入格式无效');
      }
      total += data.byteLength;
      if (total > limit) throw Error('牌局数据过大');
      packed[key] = { dtype, shape, data: encode(new Uint8Array(data.buffer, data.byteOffset, data.byteLength)) };
    }
    return { model, inputs: packed };
  }
  function unpack(outputs) {
    const result = Object.create(null);
    for (const [key, { dtype, shape, data }] of Object.entries(outputs)) {
      if (!name.test(key) || dtype !== 'float32' || typeof data !== 'string' || data.length > 1048576) {
        throw Error('牌手输出无效');
      }
      const bytes = decode(data);
      if (size(shape) * 4 !== bytes.byteLength) throw Error('牌手输出尺寸无效');
      result[key] = { dtype, shape, data: new Float32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength / 4) };
    }
    return result;
  }

  function issue(job) {
    live = job;
    job.timer = setTimeout(() => finish(job, { error: '本机推理超时' }), 30000);
    parent.postMessage({ litepet: 1, type: 'a3.infer', id: job.id, payload: job.payload }, '*');
    job.payload = null;
  }
  function finish(job, msg) {
    if (job !== live) return;
    live = null;
    clearTimeout(job.timer);
    job.signal?.removeEventListener('abort', job.abort);
    if (!job.cancelled) {
      try {
        if (msg.error) throw Error(msg.error);
        job.resolve(unpack(msg.outputs));
      } catch (error) {
        job.reject(error);
      }
    }
    if (queued) {
      const next = queued;
      queued = null;
      issue(next);
    }
  }
  function infer(model, inputs, signal) {
    return new Promise((resolve, reject) => {
      if (signal?.aborted) throw abortError();
      if (queued || (live && !live.cancelled)) throw Error('牌手正在思考');
      const job = { id: ++serial, payload: pack(model, inputs), signal, resolve, reject };
      job.abort = () => {
        job.cancelled = true;
        if (queued === job) queued = null;
        reject(abortError());
      };
      signal?.addEventListener('abort', job.abort, { once: true });
      // A cancelled native call finishes in its own thread. Hold at most one
      // successor and throw the old result away before dispatching it.
      if (live) queued = job;
      else issue(job);
    });
  }
  addEventListener('message', (event) => {
    const msg = event.data;
    if (event.source !== parent || !event.isTrusted || msg?.litepet !== 1 || msg.kind !== 'a3.result') return;
    if (live && msg.id === live.id) finish(live, msg);
  });
  Object.defineProperty(window, 'LiteA3', { value: Object.freeze({ infer }) });
})();
