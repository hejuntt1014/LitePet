// A3 · packages/core/src/game.ts
import { DIAMOND_4, SPADE_3, SPADE_A, sortDesc } from "./cards.js";
import { beats, detectHand, legalHands, withinRange } from "./hands.js";
const SEATS = [0, 1, 2, 3];
const nextSeat = (seat) => (seat + 1) % 4;
const STANDARD_RULES = { range: { start: "3", end: "A" }, declareNeedsBoth: false };
function createGame(hands, rules, stakes) {
  const holder3 = SEATS.find((seat) => hands[seat].includes(SPADE_3));
  const holderA = SEATS.find((seat) => hands[seat].includes(SPADE_A));
  const solo = holder3 === holderA;
  return {
    phase: "playing",
    rules,
    stakes,
    hands: hands.map(sortDesc),
    teams: SEATS.map((seat) => seat === holder3 || seat === holderA ? solo ? "solo" : "a3" : "opponent"),
    marks: [null, null, null, null],
    declarer: null,
    turn: SEATS.find((seat) => hands[seat].includes(DIAMOND_4)),
    last: null,
    trick: [null, null, null, null],
    passes: 0,
    opened: false,
    order: [],
    scores: null,
    log: []
  };
}
const reject = (error) => ({ ok: false, error });
function canDeclare(state, seat) {
  if (state.phase !== "playing" || state.declarer !== null || state.log.some((entry) => entry.seat === seat)) return false;
  if (!state.rules.declareNeedsBoth) return true;
  return state.hands[seat].includes(SPADE_3) && state.hands[seat].includes(SPADE_A);
}
function previousHand(state) {
  return state.last ? detectHand(state.last.cards) : null;
}
function legalPlays(state, seat) {
  if (state.phase !== "playing" || state.turn !== seat) return [];
  return legalHands(state.hands[seat], previousHand(state), state.rules.range, state.opened ? null : DIAMOND_4);
}
function canPass(state, seat) {
  if (state.phase !== "playing" || state.turn !== seat || !state.last) return false;
  return !(state.hands[seat].length === 1 && legalPlays(state, seat).length > 0);
}
function applyAction(state, seat, action, at = 0) {
  if (state.phase === "finished") return reject("牌局已经结束");
  if (action.type === "declare") {
    if (state.declarer !== null) return reject("已经有人报牌了");
    if (state.log.some((entry) => entry.seat === seat)) return reject("出过手就不能报牌了");
    if (!canDeclare(state, seat)) return reject("♠3、♠A 都在手才能报牌");
    state.log.push({ seat, action, at });
    state.declarer = seat;
    state.teams = SEATS.map((s) => s === seat ? "solo" : "opponent");
    return { ok: true, events: [{ type: "declared", seat }] };
  }
  if (state.turn !== seat) return reject("还没轮到你");
  if (action.type === "pass") {
    if (!state.last) return reject("自由出牌时不能不出");
    if (!canPass(state, seat)) return reject("只剩最后一张且能压过，必须出牌");
    state.log.push({ seat, action, at });
    state.trick[seat] = { type: "pass" };
    state.passes += 1;
    return { ok: true, events: [{ type: "passed", seat }, ...advance(state)] };
  }
  return applyPlay(state, seat, action.cards, at);
}
function applyPlay(state, seat, rawCards, at) {
  const cards = [...new Set(rawCards)];
  const held = state.hands[seat];
  if (cards.length === 0) return reject("请先选牌");
  if (cards.length !== rawCards.length || !cards.every((card) => held.includes(card))) return reject("选择的牌不在手中");
  const hand = detectHand(cards);
  if (!hand) return reject("这几张牌凑不成牌型");
  const { range } = state.rules;
  if (!withinRange(hand, range)) return reject(`本桌顺子范围是 ${range.start}–${range.end}`);
  if (!state.opened && !cards.includes(DIAMOND_4)) return reject("第一手必须带上 ♦4");
  const previous = previousHand(state);
  if (previous && cards.length !== previous.cards.length) return reject(`需要出 ${previous.cards.length} 张`);
  if (previous && !beats(hand, previous)) return reject("压不过上一手");
  state.log.push({ seat, action: { type: "play", cards }, at });
  state.hands[seat] = held.filter((card) => !cards.includes(card));
  state.opened = true;
  state.last = { seat, cards, hand: hand.type };
  state.trick[seat] = { type: "play", cards };
  state.passes = 0;
  const events = [{ type: "played", seat, cards, hand: hand.type }];
  const mark = cards.includes(SPADE_3) ? "spade3" : cards.includes(SPADE_A) ? "spadeA" : null;
  if (mark && state.declarer === null) {
    state.marks[seat] ??= mark;
    events.push({ type: "revealed", seat, mark, solo: publicTeams(state)[seat] === "solo" });
  }
  if (state.hands[seat].length === 0) {
    state.order.push(seat);
    events.push({ type: "finished", seat, rank: state.order.length });
    if (isOver(state)) {
      const rest = SEATS.filter((s) => !state.order.includes(s)).sort((a, b) => state.hands[a].length - state.hands[b].length);
      state.order.push(...rest);
      state.phase = "finished";
      state.scores = scoreGame(state);
      events.push({ type: "game_over", scores: state.scores, order: [...state.order] });
      return { ok: true, events };
    }
  }
  events.push(...advance(state));
  return { ok: true, events };
}
const isActive = (state, seat) => !state.order.includes(seat);
function nextActive(state, from) {
  let seat = nextSeat(from);
  while (!isActive(state, seat)) seat = nextSeat(seat);
  return seat;
}
function advance(state) {
  const leader = state.last.seat;
  const leaderActive = isActive(state, leader);
  const others = SEATS.filter((seat) => isActive(state, seat) && seat !== leader).length;
  if (state.passes >= others) {
    state.turn = leaderActive ? leader : nextActive(state, leader);
    state.last = null;
    state.passes = 0;
    state.trick = [null, null, null, null];
    return [{ type: "new_round", seat: state.turn }];
  }
  state.turn = nextActive(state, state.turn);
  return [];
}
function isOver(state) {
  if (state.declarer !== null) return true;
  if (state.order.length >= 3) return true;
  const teams = new Set(state.teams);
  for (const team of teams) {
    if (SEATS.every((seat) => state.teams[seat] !== team || !isActive(state, seat))) return true;
  }
  return false;
}
function scoreGame(state) {
  const { teams, order, declarer, stakes } = state;
  const single = (seat, multiplier2) => SEATS.map((s) => (s === seat ? multiplier2 : -multiplier2 / 3) * stakes);
  if (declarer !== null) return single(declarer, order[0] === declarer ? 12 : -12);
  const solo = SEATS.find((seat) => teams[seat] === "solo");
  if (solo !== void 0) return single(solo, [6, 3, -3, -6][order.indexOf(solo)]);
  const winner = teams[order[0]];
  const partnerRank = order.findIndex((seat, index) => index > 0 && teams[seat] === winner);
  const multiplier = [0, 2, 1, 0][partnerRank];
  return SEATS.map((seat) => (teams[seat] === winner ? multiplier : multiplier === 0 ? 0 : -multiplier) * stakes);
}
function publicTeams(state) {
  if (state.phase === "finished" || state.declarer !== null) return [...state.teams];
  const hidden = state.hands.some((cards) => cards.includes(SPADE_3) || cards.includes(SPADE_A));
  if (!hidden) return [...state.teams];
  return SEATS.map((seat) => state.marks[seat] ? "a3" : null);
}
function viewGame(state, seat) {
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
    revealedHands: state.phase === "finished" ? hands : null,
    played: log.flatMap(({ action }) => action.type === "play" ? action.cards : [])
  });
}
export {
  SEATS,
  STANDARD_RULES,
  applyAction,
  canDeclare,
  canPass,
  createGame,
  legalPlays,
  nextSeat,
  publicTeams,
  scoreGame,
  viewGame
};
