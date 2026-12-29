import { DIAMOND_4, SPADE_3, SPADE_A, sortDesc, type Card } from './cards.ts';
import { beats, detectHand, legalHands, withinRange, type Hand, type HandType, type StraightRange } from './hands.ts';

export type Seat = 0 | 1 | 2 | 3;
export const SEATS: readonly Seat[] = [0, 1, 2, 3];
export const nextSeat = (seat: Seat): Seat => ((seat + 1) % 4) as Seat;

export type Team = 'a3' | 'opponent' | 'solo';
export type Phase = 'playing' | 'finished';
export type IdentityMark = 'spade3' | 'spadeA';

export interface Rules {
  range: StraightRange;
  /** true：必须同时持有 ♠3 和 ♠A 才能报牌。 */
  declareNeedsBoth: boolean;
}

export const STANDARD_RULES: Rules = { range: { start: '3', end: 'A' }, declareNeedsBoth: false };

export type Action =
  | { type: 'declare' }
  | { type: 'play'; cards: Card[] }
  | { type: 'pass' };

export interface LoggedAction {
  seat: Seat;
  action: Action;
  /** 距开局的毫秒数，仅用于回放。 */
  at: number;
}

export type GameEvent =
  | { type: 'declared'; seat: Seat }
  | { type: 'played'; seat: Seat; cards: Card[]; hand: HandType }
  | { type: 'passed'; seat: Seat }
  /** 打出 ♠3 或 ♠A。solo 为真表示两张都从他手里出来，大家这才知道他是独食。 */
  | { type: 'revealed'; seat: Seat; mark: IdentityMark; solo: boolean }
  | { type: 'finished'; seat: Seat; rank: number }
  | { type: 'new_round'; seat: Seat }
  | { type: 'game_over'; scores: number[]; order: Seat[] };

/** 完整的四人牌局状态。 */
export interface GameState {
  phase: Phase;
  rules: Rules;
  stakes: number;
  hands: Card[][];
  teams: Team[];
  marks: (IdentityMark | null)[];
  declarer: Seat | null;
  turn: Seat;
  /** 本轮桌面上最后一手牌；null 表示当前玩家自由出牌。 */
  last: { seat: Seat; cards: Card[]; hand: HandType } | null;
  /** 本轮每家的动作，用来在桌面上摆牌。 */
  trick: ({ type: 'play'; cards: Card[] } | { type: 'pass' } | null)[];
  passes: number;
  opened: boolean;
  /** 出完牌的先后顺序。 */
  order: Seat[];
  scores: number[] | null;
  log: LoggedAction[];
}

export type ApplyResult = { ok: true; events: GameEvent[] } | { ok: false; error: string };

export function createGame(hands: Card[][], rules: Rules, stakes: number): GameState {
  const holder3 = SEATS.find((seat) => hands[seat].includes(SPADE_3))!;
  const holderA = SEATS.find((seat) => hands[seat].includes(SPADE_A))!;
  const solo = holder3 === holderA;
  return {
    phase: 'playing',
    rules,
    stakes,
    hands: hands.map(sortDesc),
    teams: SEATS.map((seat) => (seat === holder3 || seat === holderA ? (solo ? 'solo' : 'a3') : 'opponent')),
    marks: [null, null, null, null],
    declarer: null,
    turn: SEATS.find((seat) => hands[seat].includes(DIAMOND_4))!,
    last: null,
    trick: [null, null, null, null],
    passes: 0,
    opened: false,
    order: [],
    scores: null,
    log: [],
  };
}

const reject = (error: string): ApplyResult => ({ ok: false, error });

/** 还没人报牌、自己也还没出过手（不出也算出手），就能报，不用等轮到自己。 */
export function canDeclare(state: GameState, seat: Seat): boolean {
  if (state.phase !== 'playing' || state.declarer !== null || state.log.some((entry) => entry.seat === seat)) return false;
  if (!state.rules.declareNeedsBoth) return true;
  return state.hands[seat].includes(SPADE_3) && state.hands[seat].includes(SPADE_A);
}

function previousHand(state: Pick<GameState, 'last'>): Hand | null {
  return state.last ? detectHand(state.last.cards) : null;
}

/** 当前玩家的全部合法出牌。 */
export function legalPlays(state: GameState, seat: Seat): Hand[] {
  if (state.phase !== 'playing' || state.turn !== seat) return [];
  return legalHands(state.hands[seat], previousHand(state), state.rules.range, state.opened ? null : DIAMOND_4);
}

export function canPass(state: GameState, seat: Seat): boolean {
  if (state.phase !== 'playing' || state.turn !== seat || !state.last) return false;
  // 只剩一张且能压过上家时必须出。
  return !(state.hands[seat].length === 1 && legalPlays(state, seat).length > 0);
}

/**
 * 唯一的状态入口。成功时原地修改 state 并返回事件；失败时 state 保持不变。
 */
export function applyAction(state: GameState, seat: Seat, action: Action, at = 0): ApplyResult {
  if (state.phase === 'finished') return reject('牌局已经结束');

  if (action.type === 'declare') {
    if (state.declarer !== null) return reject('已经有人报牌了');
    if (state.log.some((entry) => entry.seat === seat)) return reject('出过手就不能报牌了');
    if (!canDeclare(state, seat)) return reject('♠3、♠A 都在手才能报牌');
    state.log.push({ seat, action, at });
    state.declarer = seat;
    state.teams = SEATS.map((s) => (s === seat ? 'solo' : 'opponent'));
    return { ok: true, events: [{ type: 'declared', seat }] };
  }

  if (state.turn !== seat) return reject('还没轮到你');

  if (action.type === 'pass') {
    if (!state.last) return reject('自由出牌时不能不出');
    if (!canPass(state, seat)) return reject('只剩最后一张且能压过，必须出牌');
    state.log.push({ seat, action, at });
    state.trick[seat] = { type: 'pass' };
    state.passes += 1;
    return { ok: true, events: [{ type: 'passed', seat }, ...advance(state)] };
  }

  return applyPlay(state, seat, action.cards, at);
}

function applyPlay(state: GameState, seat: Seat, rawCards: Card[], at: number): ApplyResult {
  const cards = [...new Set(rawCards)];
  const held = state.hands[seat];
  if (cards.length === 0) return reject('请先选牌');
  if (cards.length !== rawCards.length || !cards.every((card) => held.includes(card))) return reject('选择的牌不在手中');
  const hand = detectHand(cards);
  if (!hand) return reject('这几张牌凑不成牌型');
  const { range } = state.rules;
  if (!withinRange(hand, range)) return reject(`本桌顺子范围是 ${range.start}–${range.end}`);
  if (!state.opened && !cards.includes(DIAMOND_4)) return reject('第一手必须带上 ♦4');
  const previous = previousHand(state);
  if (previous && cards.length !== previous.cards.length) return reject(`需要出 ${previous.cards.length} 张`);
  if (previous && !beats(hand, previous)) return reject('压不过上一手');

  state.log.push({ seat, action: { type: 'play', cards }, at });
  state.hands[seat] = held.filter((card) => !cards.includes(card));
  state.opened = true;
  state.last = { seat, cards, hand: hand.type };
  state.trick[seat] = { type: 'play', cards };
  state.passes = 0;

  const events: GameEvent[] = [{ type: 'played', seat, cards, hand: hand.type }];
  const mark: IdentityMark | null = cards.includes(SPADE_3) ? 'spade3' : cards.includes(SPADE_A) ? 'spadeA' : null;
  // 有人报牌后就是一打三，这两张牌不再决定队伍
  if (mark && state.declarer === null) {
    state.marks[seat] ??= mark;
    events.push({ type: 'revealed', seat, mark, solo: publicTeams(state)[seat] === 'solo' });
  }

  if (state.hands[seat].length === 0) {
    state.order.push(seat);
    events.push({ type: 'finished', seat, rank: state.order.length });
    if (isOver(state)) {
      // 未出完的按剩牌数排后续名次。
      const rest = SEATS.filter((s) => !state.order.includes(s)).sort((a, b) => state.hands[a].length - state.hands[b].length);
      state.order.push(...rest);
      state.phase = 'finished';
      state.scores = scoreGame(state);
      events.push({ type: 'game_over', scores: state.scores, order: [...state.order] });
      return { ok: true, events };
    }
  }
  events.push(...advance(state));
  return { ok: true, events };
}

const isActive = (state: GameState, seat: Seat): boolean => !state.order.includes(seat);

function nextActive(state: GameState, from: Seat): Seat {
  let seat = nextSeat(from);
  while (!isActive(state, seat)) seat = nextSeat(seat);
  return seat;
}

function advance(state: GameState): GameEvent[] {
  const leader = state.last!.seat;
  const leaderActive = isActive(state, leader);
  const others = SEATS.filter((seat) => isActive(state, seat) && seat !== leader).length;
  if (state.passes >= others) {
    // 没人压得过：最后出牌者继续；若已出完，由其下家接风。
    state.turn = leaderActive ? leader : nextActive(state, leader);
    state.last = null;
    state.passes = 0;
    state.trick = [null, null, null, null];
    return [{ type: 'new_round', seat: state.turn }];
  }
  state.turn = nextActive(state, state.turn);
  return [];
}

function isOver(state: GameState): boolean {
  if (state.declarer !== null) return true;
  if (state.order.length >= 3) return true;
  const teams = new Set(state.teams);
  for (const team of teams) {
    if (SEATS.every((seat) => state.teams[seat] !== team || !isActive(state, seat))) return true;
  }
  return false;
}

/** 四家得分，合计恒为 0。 */
export function scoreGame(state: Pick<GameState, 'teams' | 'order' | 'declarer' | 'stakes'>): number[] {
  const { teams, order, declarer, stakes } = state;
  const single = (seat: Seat, multiplier: number) =>
    SEATS.map((s) => (s === seat ? multiplier : -multiplier / 3) * stakes);

  if (declarer !== null) return single(declarer, order[0] === declarer ? 12 : -12);
  const solo = SEATS.find((seat) => teams[seat] === 'solo');
  if (solo !== undefined) return single(solo, [6, 3, -3, -6][order.indexOf(solo)]);

  const winner = teams[order[0]];
  const partnerRank = order.findIndex((seat, index) => index > 0 && teams[seat] === winner);
  const multiplier = [0, 2, 1, 0][partnerRank];
  return SEATS.map((seat) => (teams[seat] === winner ? multiplier : multiplier === 0 ? 0 : -multiplier) * stakes);
}

/** 单局最大可能输掉的倍数（报牌失败 12 倍）。 */
export const MAX_LOSS_MULTIPLIER = 12;

/** 从公开信息能确定的队伍；看不出来的为 null。 */
export function publicTeams(state: Pick<GameState, 'teams' | 'marks' | 'declarer' | 'phase' | 'hands'>): (Team | null)[] {
  if (state.phase === 'finished' || state.declarer !== null) return [...state.teams];
  const hidden = state.hands.some((cards) => cards.includes(SPADE_3) || cards.includes(SPADE_A));
  if (!hidden) return [...state.teams];
  // 只露了一张时，出牌的人一律算 A3 队：他就算是独食，也不能提前让人知道另一张也在他手里。
  return SEATS.map((seat) => (state.marks[seat] ? 'a3' : null));
}

/** 某个座位能看到的局面；其他人的手牌只给张数。 */
export interface GameView extends Omit<GameState, 'hands' | 'teams' | 'log'> {
  seat: Seat | null;
  cards: Card[];
  counts: number[];
  teams: (Team | null)[];
  /** 终局后公开的四家余牌。 */
  revealedHands: Card[][] | null;
  /** 自己这会儿能不能报牌。别人能不能报不告诉他：有的桌子要双牌才能报，说了就漏底。 */
  canDeclare: boolean;
  played: Card[];
}

export function viewGame(state: GameState, seat: Seat | null): GameView {
  const teams = publicTeams(state);
  if (seat !== null) teams[seat] = state.teams[seat];
  const { hands, log, ...rest } = state;
  return structuredClone({
    ...rest,
    seat,
    cards: seat === null ? [] : hands[seat],
    counts: hands.map((cards) => cards.length),
    teams,
    canDeclare: seat !== null && canDeclare(state, seat),
    revealedHands: state.phase === 'finished' ? hands : null,
    played: log.flatMap(({ action }) => (action.type === 'play' ? action.cards : [])),
  });
}
