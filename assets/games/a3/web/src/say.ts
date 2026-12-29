import type { Avatar, Seat } from '@a3/core';
import { cast, duck, unpack } from './audio.ts';
import { bookOf, read, type Book, type Line, type Rows } from './books.ts';
import { get, onChat, useStore } from './store.ts';
import { speech } from 'a3:media';
import lines from './say/mandarin/index.json';

export type { Line };
export const BILINGUAL = false;
const BOOKS = read('mandarin', lines as unknown as Record<string, Rows>);
const bookFor = (avatar: string): Book | undefined => bookOf(BOOKS, avatar, 'mandarin');
const files = new Map<string, ArrayBuffer>();
let generation = 0;

function pack(id: string): ArrayBuffer {
  let bytes = files.get(id);
  if (!bytes) {
    bytes = unpack(speech[id]);
    files.set(id, bytes);
  }
  return bytes;
}

interface Voice {
  buffer: AudioBuffer;
  /** 开头的空白有多长，放的时候跳过去。 */
  lead: number;
  /** 每 1/25 秒有多响，用来动嘴。 */
  shape: number[];
}
/** 比音效响一点，才听得清。 */
const LOUD = 1.9;
const STEP = 1 / 25;
const voices = new Map<string, Promise<Voice>>();

function decode(ctx: AudioContext, book: Book, line: Line, which: number): Promise<Voice> {
  const entry = book.lines[line]![which]!;
  const key = `${book.tongue} ${book.pack} ${entry.opus[0]}`;
  let voice = voices.get(key);
  if (voice) voices.delete(key);
  else {
    voice = (async () => {
      const buffer = await ctx.decodeAudioData(pack(book.pack).slice(...entry.opus));
      const wave = buffer.getChannelData(0);
      const first = wave.findIndex((x) => Math.abs(x) > 0.015);
      const lead = Math.max(0, first / buffer.sampleRate - 0.01);
      const step = Math.round(STEP * buffer.sampleRate);
      const shape: number[] = [];
      for (let i = Math.round(lead * buffer.sampleRate); i < wave.length; i += step) {
        let sum = 0;
        for (let k = i; k < i + step && k < wave.length; k += 4) sum += wave[k]! ** 2;
        shape.push(Math.min(1, Math.sqrt(sum / (step / 4)) * 5));
      }
      return { buffer, lead, shape };
    })();
    voice.catch(() => voices.delete(key));
  }
  // 最近念过的留着，太久没用的丢掉
  voices.set(key, voice);
  if (voices.size > 60) voices.delete(voices.keys().next().value!);
  return voice;
}

/** 每家正在说的那句。 */
interface Talk { source: AudioBufferSourceNode; level: GainNode; from: number; till: number; shape: number[] }
const talks = new Map<Seat, Talk>();

/** 每家说到第几句了：解开得慢、已经有下一句了，就不放旧的。 */
const turns = new Map<Seat, number>();

export interface Manner {
  /** 指定第几种说法，或者点数。不写就随便挑一种。 */
  which?: number;
  /** 等他上一句说完再说，不打断。 */
  follow?: boolean;
  /** 声音偏左还是偏右，-1 到 1。 */
  side?: number;
  /** 特写里喊的，音效给它让路。 */
  shout?: boolean;
  /** 过了这么多秒还没准备好就不说了。 */
  within?: number;
}

/** 每家最近一句安排好了没有，接着说的那句要排在它后面。 */
const lined = new Map<Seat, Promise<boolean>>();

/** 让 seat 那家的角色说一句。说没说出来，答复里有。 */
export function say(seat: Seat, avatar: string, line: Line, manner: Manner = {}): Promise<boolean> {
  const said = speak(seat, avatar, line, manner, lined.get(seat));
  lined.set(seat, said);
  return said;
}

async function speak(seat: Seat, avatar: string, line: Line, { which, follow = false, side = 0, shout = false, within = 0.6 }: Manner, prior?: Promise<boolean>): Promise<boolean> {
  const token = generation;
  const book = bookFor(avatar);
  const entries = book?.lines[line];
  const out = cast();
  if (!book || !entries || !out || !get().settings.voice || document.hidden || out.ctx.state !== 'running') return false;
  const { ctx, bus } = out;
  // 接着说的和上一句算同一轮
  const turn = (turns.get(seat) ?? 0) + (follow ? 0 : 1);
  turns.set(seat, turn);
  const voice = await Promise.race([
    decode(ctx, book, line, which ?? Math.floor(Math.random() * entries.length)).catch(() => null),
    new Promise<null>((late) => setTimeout(late, within * 1000, null)),
  ]);
  if (follow) await prior;
  if (token !== generation || !voice || !get().settings.voice || document.hidden || ctx.state !== 'running') return false;
  // 他已经说下一句了
  if (turns.get(seat) !== turn) return true;
  const now = ctx.currentTime;
  const before = talks.get(seat);
  const from = follow && before ? Math.max(now, before.till + 0.06) : now;
  if (before && !follow) hush(before, 0, 0.03);
  // 别人还没说完的先小声点，听得清新说的这句
  for (const [other, talk] of talks) if (other !== seat) hush(talk, 0.4, 0.05);
  const source = ctx.createBufferSource();
  const level = ctx.createGain();
  source.buffer = voice.buffer;
  level.gain.value = LOUD;
  source.connect(level);
  if (side && ctx.createStereoPanner) {
    const pan = ctx.createStereoPanner();
    pan.pan.value = side;
    level.connect(pan).connect(bus);
  } else level.connect(bus);
  source.start(from, voice.lead);
  const talk: Talk = { source, level, from, till: from + voice.buffer.duration - voice.lead, shape: voice.shape };
  talks.set(seat, talk);
  if (shout) duck(true);
  source.onended = () => {
    if (talks.get(seat) === talk) talks.delete(seat);
    if (shout) duck(false);
  };
  return true;
  function hush(old: Talk, to: number, pace: number): void {
    old.level.gain.setTargetAtTime(to * LOUD, now, pace);
    if (!to) old.source.stop(now + 0.15);
  }
}

/** 还要多少毫秒，桌上说着的话才说完；最多等一秒。 */
export function lull(): number {
  const now = cast()?.ctx.currentTime ?? 0;
  return Math.min(1000, Math.max(0, ...[...talks.values()].map((talk) => (talk.till - now) * 1000)));
}

/** 这句话写出来是什么，给特写上的字用。 */
export function wording(avatar: string, line: Line): { which: number; text: string } | null {
  const entries = bookFor(avatar)?.lines[line];
  if (!entries) return null;
  const which = Math.floor(Math.random() * entries.length);
  return { which, text: entries[which]!.text };
}

/** 这家的角色此刻嘴张多大，0 到 1。 */
export function mouthOf(seat: Seat): number {
  const talk = talks.get(seat);
  const now = cast()?.ctx.currentTime ?? 0;
  if (!talk || now < talk.from) return 0;
  return talk.shape[Math.floor((now - talk.from) / STEP)] ?? 0;
}


export function stopLines(): void {
  generation++;
  turns.clear();
  lined.clear();
  for (const talk of talks.values()) {
    if (talk.source.context.state !== 'closed') talk.source.stop();
  }
  talks.clear();
}

export function initSay(): void {
  useStore.subscribe((state, before) => {
    if ((!state.settings.voice && before.settings.voice) || (!state.room && before.room)) stopLines();
  });
  onChat(({ seat, text }) => {
    const player = get().room?.seats[seat];
    if (!player || !text) return;
    const which = bookFor(player.avatar)?.lines.quick?.findIndex((entry) => entry.text === text) ?? -1;
    if (which >= 0) void say(seat, player.avatar as Avatar, 'quick', { which });
  });
}
