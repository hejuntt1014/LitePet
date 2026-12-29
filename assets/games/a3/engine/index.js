// All mutation goes through the A3 rules. No timers, persistence or input devices here.
import { deal, seededRandomInt } from './cards.js';
import { applyAction, createGame, viewGame, canPass, SEATS } from './game.js';
import { rankPlays } from './hint.js';
import { choose } from './bots.js';
import { safeAction } from './safety.js';
import { ONNX_ENGINES, ENGINE_NAMES, decide } from './onnx/models.js';
export { ONNX_ENGINES, ENGINE_NAMES };

export { cardLabel, rankOf, rankName, suitOf, isRed, RANKS, SUITS, SUIT_SYMBOLS,
  sortDesc, sortBySuit, DIAMOND_4, SPADE_3, SPADE_A, makeCard } from './cards.js';
export { HAND_LABELS, detectHand, beats, withinRange, legalHands, FULL_RANGE } from './hands.js';
export { rankPlays, tidyHand } from './hint.js';
export { SEATS, nextSeat, STANDARD_RULES, scoreGame } from './game.js';

export const CHARACTERS = Object.freeze(['deepseek', 'claude', 'gpt', 'gemini', 'grok', 'doubao']);
const DIFFICULTY = Object.keys(ENGINE_NAMES);
function check(condition, reason) {
  if (!condition) throw new Error(reason);
}

export function newGame(playerIds = CHARACTERS.slice(0,4), options = {}) {
  const {
    seed = Math.floor(Math.random() * 4294967296), stakes = 1,
    difficulty = 'normal', quick = false, declareNeedsBoth = false,
    range = { start:'3', end:'A' },
  } = options;
  check(Array.isArray(playerIds) && playerIds.length === 4 &&
    SEATS.every(i => CHARACTERS.includes(playerIds[i])) && new Set(playerIds).size === 4,
    '请选择四位不同的角色');
  check(Number.isInteger(seed) && seed >= 0 && seed <= 0xffffffff, '发牌编号无效');
  check(Number.isSafeInteger(stakes) && stakes >= 1 && stakes <= 10000, '底分无效');
  check(typeof quick === 'boolean' && DIFFICULTY.includes(difficulty), '请选择有效的电脑难度');
  check(typeof declareNeedsBoth === 'boolean' && ['3','4'].includes(range?.start) &&
    ['K','A'].includes(range?.end), '牌局规则无效');
  const rules = { range: {start:range.start, end:range.end}, declareNeedsBoth };
  return {
    game: createGame(deal(seededRandomInt(seed)), rules, stakes),
    playerIds: [...playerIds], seed, difficulty, quick, paused:false,
  };
}

export function isOver(state) {
  return state.game.phase === 'finished';
}

export function view(state, seat = 0) {
  check(SEATS.includes(seat) || seat === null, '座位无效');
  const result = viewGame(state.game, seat);
  return {
    ...result,
    playerIds: [...state.playerIds], difficulty:state.difficulty, quick:state.quick,
    step:state.game.log.length, paused:state.paused,
    canDeclare: !state.paused && result.canDeclare,
    canPass: !state.paused && seat !== null && canPass(state.game, seat),
  };
}

export function pause(state, value = true) {
  check(typeof value === 'boolean', '暂停设置无效');
  state.paused = value && !isOver(state);
  if (state.paused) cancelTurn(state);
}

const reject = error => ({ok:false, error});
const cardId = n => Number.isInteger(n) && n >= 0 && n < 52;
export function apply(state, action, seat = 0) {
  if (state.paused) return reject('牌局已暂停');
  if (!SEATS.includes(seat)) return reject('座位无效');
  let input;
  if (action?.type === 'play') {
    const list = action.cards;
    if (!Array.isArray(list) || list.length > 5 || !list.every(cardId)) return reject('选牌无效');
    input = {type:'play',cards:[...list]};
  } else if (action?.type === 'pass' || action?.type === 'declare') {
    input = {type:action.type};
  } else return reject('请选择报牌、出牌或不出');
  const result = applyAction(state.game, seat, input, state.game.log.length);
  if (!result.ok) return result;
  cancelTurn(state);
  return {ok:true, events:structuredClone(result.events), seat, action:structuredClone(input)};
}

const pending = new WeakMap();
const cancelled = () => ({ok:false,cancelled:true,error:'本次出牌已取消'});

function cancelTurn(state) {
  const turn = pending.get(state);
  if (turn) {
    pending.delete(state);
    turn.abort();
  }
}

function localStep(state,difficulty) {
  if (state.paused) return reject('牌局已暂停');
  if (isOver(state)) return reject('牌局已经结束');
  const {game} = state;
  const seat = game.turn;
  const action = safeAction(game,seat,choose(game,seat,difficulty));
  return apply(state,action,seat);
}

export function auto(state) {
  if (ONNX_ENGINES.includes(state.difficulty)) return reject('请等待电脑完成思考');
  const aliases={greedy:'easy',ultra:'expert'};
  return localStep(state,aliases[state.difficulty] ?? state.difficulty);
}

export function fallback(state) {
  return localStep(state,'normal');
}

// A late result may outlive a pause, a manual declaration or a replacement game.
// Only the current request may advance the exact turn it started on.
export async function autoAsync(state, {signal,quick=state.quick}={}) {
  if (signal?.aborted || state.paused) return cancelled();
  if (isOver(state)) return reject('牌局已经结束');
  const {game,difficulty}=state;
  if (!ONNX_ENGINES.includes(difficulty)) return auto(state);
  if (pending.has(state)) return cancelled();
  const seat=game.turn;
  const step=game.log.length;
  const controller=new AbortController();
  const abort=()=>{ if(pending.get(state)===controller) cancelTurn(state); };
  pending.set(state,controller);
  signal?.addEventListener('abort',abort,{once:true});
  try {
    const action=await decide(difficulty,viewGame(game,seat),game.log,quick,controller.signal);
    if (controller.signal.aborted || pending.get(state)!==controller || state.paused ||
        state.game!==game || state.difficulty!==difficulty || game.turn!==seat || game.log.length!==step)
      return cancelled();
    pending.delete(state);
    return apply(state,safeAction(game,seat,action),seat);
  } catch (error) {
    if (controller.signal.aborted || error?.name==='AbortError') return cancelled();
    return reject('本地牌局模型暂不可用');
  } finally {
    if (pending.get(state)===controller) pending.delete(state);
    signal?.removeEventListener('abort',abort);
  }
}

// A hint belongs to the person holding the controls, never to a hidden opponent.
export function hint(state, index = 0, seat = 0) {
  if (state.paused || isOver(state) || state.game.turn !== seat) return [];
  const suggestions = rankPlays(view(state,seat));
  const n = Number.isSafeInteger(index) && index >= 0 ? index : 0;
  return suggestions.length ? [...suggestions[n % suggestions.length].hand.cards] : [];
}

// Save a seed and the committed actions. Replaying validates every transition and
// derives hands, hidden teams, leader, order and score without trusting cached fields.
export function save(state) {
  const {game, seed, difficulty, quick, paused, playerIds} = state;
  return {
    version:1, seed, difficulty, quick, paused, playerIds:[...playerIds],
    stakes:game.stakes, range:{...game.rules.range}, declareNeedsBoth:game.rules.declareNeedsBoth,
    moves:game.log.map(({seat,action}) => {
      if (action.type === 'declare') return [seat,-1];
      return action.type === 'pass' ? [seat] : [seat,...action.cards];
    }),
  };
}

export function restore(data) {
  const invalid = '这份牌局存档不完整或不符合规则';
  if (typeof data === 'string') {
    check(data.length <= 32768, invalid);
    try { data = JSON.parse(data); } catch { throw new Error(invalid); }
  }
  if (['grand','master','rnad','rl_v9','rl_v6'].includes(data?.difficulty)) data = { ...data, difficulty: 'normal' };
  check(data?.version === 1 && typeof data.paused === 'boolean' &&
    Array.isArray(data.playerIds) && Number.isInteger(data.seed) && Number.isSafeInteger(data.stakes) &&
    typeof data.declareNeedsBoth === 'boolean' && data.range && DIFFICULTY.includes(data.difficulty) &&
    Array.isArray(data.moves) && data.moves.length <= 209, invalid);
  const state = newGame(data.playerIds, data);
  for (const move of data.moves) {
    check(Array.isArray(move) && move.length >= 1 && move.length <= 6 && SEATS.includes(move[0]), invalid);
    const action = move.length === 1 ? {type:'pass'}
      : move.length === 2 && move[1] === -1 ? {type:'declare'}
      : {type:'play',cards:move.slice(1)};
    check(apply(state,action,move[0]).ok,invalid);
  }
  check(!data.paused || !isOver(state),invalid);
  state.paused = data.paused;
  return state;
}
