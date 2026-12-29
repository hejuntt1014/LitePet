import { applyAction, createGame, viewGame, type Card, type GameEvent, type GameView, type ReplayDetail, type RoomView } from '@a3/core';
import { emitTable, get, leaveTable, set } from './store.ts';

/** 回放：把记录的每一步重新走一遍规则，得到每一刻的局面，然后走和实战同一套动画。 */
export interface ReplayFrame {
  game: GameView;
  hands: Card[][];
  events: GameEvent[];
}

export function buildFrames(replay: ReplayDetail): ReplayFrame[] {
  const { options, seat, stakes } = replay;
  const state = createGame(structuredClone(replay.hands), { range: { start: options.straightStart, end: options.straightEnd }, declareNeedsBoth: options.declareNeedsBoth }, stakes);
  const frames: ReplayFrame[] = [{ game: viewGame(state, seat), hands: structuredClone(state.hands), events: [] }];
  for (const { seat: by, action, at } of replay.log) {
    if (action.type === 'skip') continue;
    const result = applyAction(state, by, action, at);
    if (!result.ok) break; // 旧版本规则留下的记录：播到能播的地方为止
    frames.push({ game: viewGame(state, seat), hands: structuredClone(state.hands), events: result.events });
  }
  return frames;
}

function roomOf(replay: ReplayDetail): RoomView {
  return {
    id: '',
    kind: 'friend',
    level: null,
    ownerId: '',
    options: replay.options,
    seats: replay.players.map((player, i) => ({ userId: `replay-${i}`, ...player, isBot: false, engine: null, online: true, ready: true, trustee: false, voice: 'off', total: 0 })),
    status: 'playing',
    round: 1,
    gameId: replay.gameId,
    deadline: null,
    dissolve: null,
    closedReason: null,
  };
}

let frames: ReplayFrame[] = [];
let room: RoomView | null = null;

export function openReplay(replay: ReplayDetail): void {
  frames = buildFrames(replay);
  room = roomOf(replay);
  set({ replay, modal: null, step: { at: 0, total: frames.length - 1 }, room, openHands: frames[0].hands });
  show(0, false);
}

/** 跳到第 index 步；animate 时播放这一步的动画。 */
export function show(index: number, animate: boolean): void {
  if (!room || !get().replay || !frames.length || !Number.isFinite(index)) return;
  if (animate && (get().hidden || get().paused)) return;
  const at = Math.max(0, Math.min(frames.length - 1, Math.trunc(index)));
  const frame = frames[at];
  const events = animate ? frame.events : [];
  set({ game: frame.game, openHands: frame.hands, step: { at, total: frames.length - 1 }, settled: !animate || frame.game.phase !== 'finished', selected: [] });
  emitTable({ room, game: frame.game, events, dealt: false });
}

export function closeReplay(): void {
  frames = [];
  room = null;
  set({ replay: null, openHands: null, step: null });
  leaveTable();
  if (get().phase === 'ready') set({ modal: 'replays' });
}
