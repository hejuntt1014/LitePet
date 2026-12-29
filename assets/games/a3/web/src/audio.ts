import { rankOf, type Card, type HandType } from '@a3/core';
import { sounds } from 'a3:media';
import { get, useStore } from './store.ts';

let ctx: AudioContext | null = null;
let sfxBus: GainNode;
let castBus: GainNode;
let paused = false;
let speaking = 0;
let epoch = 0;
let touchedAt = -Infinity;
const playing = new Set<AudioBufferSourceNode>();
const effects = new Map<string, Promise<AudioBuffer>>();

export function unpack(uri: string): ArrayBuffer {
  const binary = atob(uri.slice(uri.indexOf(',') + 1));
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < bytes.length; i++) bytes[i] = binary.charCodeAt(i);
  return bytes.buffer;
}

function press(ctx: AudioContext, drive: number): { input: AudioNode; output: AudioNode } {
  const input = ctx.createGain();
  const shaper = ctx.createWaveShaper();
  // 波形表只管 -1 到 1，先缩小四倍再查表，响一点的也不会被切平
  input.gain.value = 0.25;
  shaper.curve = Float32Array.from({ length: 4097 }, (_, i) => Math.tanh((i / 2048 - 1) * 4 * drive));
  shaper.oversample = '2x';
  input.connect(shaper);
  return { input, output: shaper };
}


function assemble(): AudioContext {
  const audio = new AudioContext();
  const master = audio.createDynamicsCompressor();
  master.threshold.value = -9;
  master.knee.value = 6;
  master.ratio.value = 12;
  master.attack.value = 0.002;
  master.release.value = 0.12;
  const last = press(audio, 1.3);
  master.connect(last.input);
  last.output.connect(audio.destination);
  sfxBus = audio.createGain();
  castBus = audio.createGain();
  sfxBus.connect(master);
  castBus.connect(master);
  return audio;
}

function volume(): void {
  if (!ctx) return;
  const gain = paused || document.hidden ? 0 : Math.min(1, Math.max(0, get().settings.sfx));
  sfxBus.gain.setTargetAtTime(gain * (speaking ? 0.4 : 1), ctx.currentTime, 0.025);
  castBus.gain.setTargetAtTime(get().settings.voice ? gain : 0, ctx.currentTime, 0.025);
}

export function duck(on: boolean): void {
  speaking = Math.max(0, speaking + (on ? 1 : -1));
  volume();
}

export function setAudioPaused(value: boolean): void {
  paused = value;
  if (value) {
    epoch++;
    for (const source of playing) source.stop();
    playing.clear();
  } else {
    resumeAudio();
  }
  volume();
}

export const cast = () => ctx && !paused ? { ctx, bus: castBus } : null;

function resumeAudio(): void {
  if (!ctx || paused || document.hidden || ctx.state === 'running' || ctx.state === 'closed') return;
  // A webview may require a fresh user gesture after it becomes visible.
  void ctx.resume().catch(() => undefined);
}

// A short button sound can otherwise finish decoding after the first scene
// transition. Only predecode local samples. Live playback still needs a gesture.
function prepareEffects(): void {
  if (typeof OfflineAudioContext === 'undefined') return;
  const decoder = new OfflineAudioContext(1, 1, 44100);
  for (const name of ['click', 'start', 'deal']) {
    const task = decoder.decodeAudioData(unpack(sounds[name]));
    effects.set(name, task);
    void task.catch(() => {
      if (effects.get(name) === task) effects.delete(name);
    });
  }
}

export function initAudio(stopLines: () => void): void {
  prepareEffects();
  const wake = (event: Event) => {
    if (!event.isTrusted || typeof AudioContext === 'undefined' || document.hidden || paused) return;
    touchedAt = performance.now();
    if (ctx?.state === 'closed') {
      // Closed contexts cannot resume. Drop work from the previous graph so
      // a late decode cannot attach to the newly created output.
      epoch++;
      playing.clear();
      stopLines();
      speaking = 0;
      dealtAt = -1;
      ctx = null;
    }
    if (!ctx) {
      ctx = assemble();
      volume();
    }
    resumeAudio();
  };
  for (const type of ['pointerdown', 'pointerup', 'touchend', 'keydown', 'click']) {
    addEventListener(type, wake, true);
  }
  useStore.subscribe((state, before) => {
    if (state.settings !== before.settings) volume();
  });
}

interface Shot {
  /** 过多少秒再响。 */
  at?: number;
  /** 比原来响或轻多少分贝。 */
  db?: number;
  /** 高多少个半音。 */
  up?: number;
}


function play(name: string, { at = 0, db = 0, up = 0 }: Shot = {}): void {
  const audio = ctx;
  if (!audio || paused || document.hidden || !get().settings.sfx || !sounds[name]) return;
  if (audio.state === 'closed' || (audio.state !== 'running' && performance.now() - touchedAt > 400)) return;
  const started = audio.currentTime;
  const generation = epoch;
  let task = effects.get(name);
  if (!task) {
    task = audio.decodeAudioData(unpack(sounds[name]));
    effects.set(name, task);
  }
  void task.then(buffer => {
    if (generation !== epoch || paused || document.hidden || audio.currentTime - started > 0.45) return;
    const source = audio.createBufferSource();
    const level = audio.createGain();
    source.buffer = buffer;
    source.playbackRate.value = 2 ** (up / 12);
    level.gain.value = 10 ** (db / 20);
    source.connect(level).connect(sfxBus);
    playing.add(source);
    source.onended = () => playing.delete(source);
    source.start(Math.max(started + at, audio.currentTime));
  }).catch(() => {
    if (effects.get(name) === task) effects.delete(name);
  });
}

const either = (name: string, count: number): string => `${name}${Math.floor(Math.random() * count)}`;
/** 每一下的音高差一点点，听着才不像机器。 */
const around = (spread: number): number => (Math.random() - 0.5) * 2 * spread;

/** 牌拍在桌上。 */
const slap = (db: number) => play(either('slap', 3), { db, up: around(0.7) });
const thud = (db = 0) => play(either('thud', 2), { db, up: around(0.5) });
/** 大牌砸桌子。 */
function smack(): void {

  play('smack', { up: around(0.4) });
}
/** 敲一下木琴。录了四个音，别的音从最近的一个变调。 */
const BARS = [71, 78, 86, 93];
function bar(note: number, db = 0): void {
  const nearest = BARS.reduce((best, item, i) => (Math.abs(item - note) < Math.abs(BARS[best] - note) ? i : best), 0);
  play(`bar${nearest}`, { db, up: note - BARS[nearest] });
}

export type CutKind = 'declare' | 'four_one' | 'straight_flush' | 'spade3' | 'spadeA' | 'solo' | 'triumph' | 'flop';

const CUTS: Record<CutKind, string> = {
  declare: 'cutDeclare',
  four_one: 'cutFour',
  straight_flush: 'cutRoyal',
  spade3: 'cutSpade3',
  spadeA: 'cutSpadeA',
  solo: 'cutSolo',
  triumph: 'cutTriumph',
  flop: 'cutFlop',
};

let ticks = 0;
/** 上一次有人喊“发牌”是什么时候。 */
let dealtAt = -1;

export const sfx = {
  click: () => play('click'),
  /** 一张一张选上去，音一级一级往上走。 */
  select: () => play(`select${Math.min(4, get().selected.length)}`, { db: -4 }),
  unselect: () => play('unselect', { db: -3 }),
  /** 舞台每发一圈喊一次，声音是整段录好的，只在第一圈放。 */
  deal: () => {
    const now = ctx?.currentTime ?? 0;
    if (now - dealtAt > 0.5) play('deal');
    dealtAt = now;
  },
  sweep: () => play('sweep'),
  pass: () => play('pass'),
  turn: () => play('turn'),
  tick: () => play(`tick${ticks++ % 2}`),
  coin: () => play('coin'),
  pop: () => play('pop', { up: around(1) }),
  start: () => play('start'),
  /** 牌离手。 */
  throw: (type: HandType) => play(type === 'single' || type === 'pair' ? 'swish' : 'heave', { up: around(1) }),
  /** 第 step 张落在桌上。单张、对子越大砸得越重，所以要知道是哪张牌。 */
  land: (type: HandType, step: number, card?: Card) => {
    const weight = card === undefined ? 0.5 : rankOf(card) / 12;
    // A、2、3 最大，抡圆了砸
    const heavy = weight > 0.8;
    if (type === 'single') {
      if (heavy) smack();
      else {
        play('snap', { db: weight * 3 - 1, up: 1.5 - weight * 4 + around(0.4) });
        if (weight > 0.4) thud(weight * 6 - 9);
      }
    } else if (type === 'pair') {
      // 两张同时到，错开一点点才听得出是两张
      if (heavy && !step) smack();
      else play('snap', { at: step * 0.055, up: 1 - weight * 3 + step });
      if (!heavy && !step) thud(weight * 6 - 8);
    } else if (type === 'triple') {
      slap(-2);
      thud(-3);
      bar([69, 74, 78][step], -3);
    } else if (type === 'straight') {
      slap(-8);
      bar([74, 76, 78, 81, 83][step], -1);
    } else if (type === 'flush') {
      slap(-9);
      if (!step) thud(-4);
    } else if (type === 'full_house') {
      slap(-7);
      if (step === 0 || step === 3) thud(-1);
    } else if (type === 'four_one') {
      slap(step < 4 ? -9 : -3);
      if (step === 0) thud();
    } else {
      slap(-6);
      thud(-7);
      bar([74, 78, 81, 86, 90][step], 0);
    }
  },
  /** 大牌悬在空中蓄力。 */
  charge: (type: HandType) => {

    play(type === 'four_one' ? 'charge' : 'glint');
  },
  /** 整手牌落定。 */
  finish: (type: HandType) => {
    if (type === 'four_one') play('bomb');
    else if (type === 'straight_flush') play('royal');
    else if (type === 'full_house') play('full');
    else if (type !== 'single' && type !== 'pair') play(type);
  },
  /** 特写演出，声音里的重拍对着画面的节点。 */
  cut: (kind: CutKind) => {
    const name = CUTS[kind];

    play(name);
  },
  /** 有人走完：头游响亮，后面的轻一点。 */
  place: (rank: number) => play(rank === 1 ? 'first' : 'done'),
  win: () => {

    play('win');
  },
  lose: () => {

    play('lose');
  },
};
