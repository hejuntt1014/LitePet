(() => {
  'use strict';
  const info = Object.freeze(__LITEPET_INFO__);
  const listeners = new Map();
  let id = 0, waiter;
  const tell = (type, value = {}) => parent.postMessage({litepet: 1, type, ...value}, '*');
  const clip = (s, n) => String(s ?? '').slice(0, n);
  addEventListener('message', event => {
    const message = event.data;
    if (event.source !== parent || message?.litepet !== 1) return;
    if (message.kind === 'reply' && waiter && message.id === waiter.id) {
      clearTimeout(waiter.timer);
      const {resolve, reject} = waiter;
      waiter = null;
      if (message.ok) resolve(message.value);
      else reject(new Error(message.value || 'no answer'));
    }
    if (message.kind === 'event') {
      (listeners.get(message.name) || []).forEach(fn => fn(message.data));
    }
  });
  Object.defineProperty(window, 'pet', { value: Object.freeze({
    info,
    say(text) { tell('say', {text: clip(text,120)}); },
    move(name) { tell('move', {name: clip(name,40)}); },
    note(text) { tell('note', {text: clip(text,200)}); },
    ready() { tell('ready'); },
    close() { tell('close'); },
    end(result) { tell('end', {result}); },
    save(data) { tell('save', {data: data ?? null}); },
    on(name, fn) {
      if (typeof fn !== 'function') return;
      if (!listeners.has(name)) listeners.set(name, []);
      listeners.get(name).push(fn);
    },
    ask(question, context) {
      return new Promise((resolve, reject) => {
        if (waiter) return reject(new Error('busy'));
        const text = clip(question,1000).trim();
        if (!text) return reject(new Error('empty question'));
        const next = ++id;
        tell('ask', {id: next, text, context: context ?? null});
        waiter = {id: next, resolve, reject, timer: setTimeout(() => {
          waiter = null;
          reject(new Error('no answer'));
        }, 125000)};
      });
    }
  })});
  addEventListener('error', e => tell('error', {text: clip(e.message + ' (' + e.lineno + ')',300)}));
  addEventListener('unhandledrejection', e => tell('error', {text: clip(e.reason?.message || e.reason,300)}));
  addEventListener('contextmenu', e => e.preventDefault());
  addEventListener('load', () => tell('ready'), {once: true});
})();
