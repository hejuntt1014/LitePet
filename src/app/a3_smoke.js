// Only the debug --smoke run loads this script, in a temporary local game.
// Use the same controls as a player. The production store stays private.
(() => {
  'use strict';
  const $ = (selector) => document.querySelector(selector);
  const byId = (id) => $('[data-testid="a3-' + id + '"]');
  const requests = new Set();
  const timers = new Map();
  let error = '';
  // A short UI sound can end between WebView2 queries. Also measure the
  // original output node, without recording or changing the device.
  let level;
  function measure() {
    level = { peak: 0, clicks: 0, plays: 0, restored: false };
    let analyser;
    const samples = new Float32Array(32768);
    const connect = AudioNode.prototype.connect;
    AudioNode.prototype.connect = function (target, ...args) {
      const result = connect.call(this, target, ...args);
      if (target instanceof AudioDestinationNode) {
        analyser = this.context.createAnalyser();
        analyser.fftSize = samples.length;
        connect.call(this, analyser);
      }
      return result;
    };
    addEventListener(
      'click',
      (e) => {
        if (e.isTrusted) level.clicks++;
      },
      true,
    );
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...args) {
      const result = start.apply(this, args);
      level.plays++;
      return result;
    };
    let hidden = false;
    addEventListener('message', (e) => {
      if (e.source !== parent || e.data?.kind !== 'event' || e.data?.name !== 'visibility') return;
      const wasHidden = hidden;
      hidden = e.data.data.hidden;
      if (wasHidden && !hidden) {
        level.restored = true;
        level.plays = 0;
        level.peak = 0;
      }
    });
    setInterval(() => {
      if (!analyser || hidden) return;
      level.state = analyser.context.state;
      analyser.getFloatTimeDomainData(samples);
      let high = 0;
      for (let i = 0; i < samples.length; i++) high = Math.max(high, Math.abs(samples[i]));
      level.peak = Math.max(level.peak, Math.round(high * 10000) / 10000);
    }, 60);
  }
  function ready(key, delay) {
    if (!timers.has(key)) timers.set(key, performance.now());
    return performance.now() - timers.get(key) >= delay;
  }
  function click(key, button) {
    if (!button || button.disabled || timers.has(key)) return;
    timers.set(key, performance.now());
    button.click();
  }
  function check(step) {
    if (!$('#stage.ready') || $('#splash') || document.fonts.status !== 'loaded') return false;
    switch (step) {
      case 'cards':
      case 'cardresume':
        return (
          byId(step === 'cards' ? 'start' : 'resume') && !$('.title .intro,.title .record') && ready(step, 1600)
        );
      case 'machines':
        if (!level && !byId('deal')) click('options', byId('options'));
        if (!byId('deal')) return false;
        click('speed', $('.segments[aria-label="出牌节奏"] button:last-child'));
        for (const name of ['bot-1', 'bot-2', 'bot-3', 'trustee']) {
          const button = byId(name);
          if (!button && name === 'trustee') {
            click('details', $('button.fold'));
            return false;
          }
          if (!button) return false;
          if (!button.textContent.includes('快枪手')) {
            click(name, button);
            click('select-' + name, $('[data-engine="rnad"]'));
            return false;
          }
        }
        click('show-models', byId('trustee'));
        return (
          $('[data-engine="rnad"][aria-pressed="true"]') &&
          ['grand', 'master', 'rl', 'rl_v9', 'rl_v6'].every((id) => $('[data-engine="' + id + '"]')) &&
          ready(step, 550)
        );
      case 'deal':
        if ($('[data-engine="rnad"]')) {
          click('accept', $('[data-engine="rnad"]'));
          return false;
        }
        click('new', byId('deal'));
        break;
      case 'cardplay':
        if (!level) click('continue', byId('resume'));
        break;
      case 'cardfinish': {
        if ($('.result'))
          return (
            document.querySelectorAll('.result .score').length === 4 &&
            $('.result .after button') &&
            ready(step, 2200)
          );
        click('open-menu', $('.bar [aria-label="菜单"]'));
        const auto = [...document.querySelectorAll('.menu [role=menuitem]')].find(
          (b) => b.textContent.trim() === '托管',
        );
        click('auto', auto);
        return false;
      }
      default:
        return false;
    }
    return $('.table:not(.waiting) .hand [data-card]') && $('.bar [aria-label="菜单"]') && ready(step, 1900);
  }
  window.addEventListener('message', (e) => {
    if (e.source !== parent) return;
    if (e.data?.kind === 'a3.result') {
      if (e.data.outputs) requests.add(e.data.id);
      else error = 'A3 native inference: ' + (e.data.error || 'missing result');
    }
    if (e.data?.litepetSmoke !== 'cards') return;
    const step = e.data.step;
    if (e.data.sound && !level) measure();
    try {
      const ok = check(step);
      if (!error && !ok && !ready('timeout-' + step, step === 'cardfinish' ? 170000 : 28000)) return;
      if (!error && !ok) error = 'A3 failed at ' + step + ' (' + document.body.innerText.slice(0, 180) + ')';
    } catch (cause) {
      error = String(cause);
    }
    const box = (
      step === 'cards' ? byId('options') : step === 'cardresume' ? byId('resume') : null
    )?.getBoundingClientRect();
    parent.postMessage(
      {
        litepetCardsOk: step,
        output: level,
        pointer: box ? [(box.left + box.width / 2) / innerWidth, (box.top + box.height / 2) / innerHeight] : null,
        error,
        native: !!window.LiteA3,
        fallback: !$('#stage.ready'),
        models: [...requests],
      },
      '*',
    );
  });
})();
