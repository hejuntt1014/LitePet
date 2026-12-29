// A3 · apps/server/src/onnx/snapshot.ts
import {
  DIAMOND_4,
  SEATS,
  SPADE_3,
  SPADE_A,
  detectHand,
  legalHands,
  rankOf,
  straightValue
} from "./core.js";
const bit = (card) => (card & 3) * 13 + (card >> 2);
function takeSnapshot(view, log) {
  const me = view.seat;
  const rel = (seat) => (seat - me + 4) % 4;
  const byRel = (list) => SEATS.map((i) => list[(me + i) % 4]);
  const moves = [];
  const played = [[], [], [], []];
  for (const { seat, action } of log) {
    if (action.type === "pass") moves.push({ by: rel(seat), hand: null });
    if (action.type !== "play") continue;
    moves.push({ by: rel(seat), hand: detectHand(action.cards) });
    played[rel(seat)].push(...action.cards);
  }
  const holder = (card) => {
    const index = played.findIndex((cards) => cards.includes(card));
    return index < 0 ? null : index;
  };
  const spade3By = holder(SPADE_3);
  const spadeABy = holder(SPADE_A);
  const declarer = view.declarer === null ? null : rel(view.declarer);
  const known = new Set([...view.cards, ...played.flat()]);
  return {
    cards: view.cards,
    rules: view.rules,
    declaring: false,
    mayDeclare: view.canDeclare,
    first: !view.opened,
    last: view.last && { by: rel(view.last.seat), hand: detectHand(view.last.cards) },
    moves,
    played,
    counts: byRel(view.counts),
    finished: SEATS.map((i) => view.order.includes((me + i) % 4)),
    finishedCount: view.order.length,
    order: view.order.map(rel),
    passes: view.passes,
    myTeam: view.teams[me],
    observed: observedTeams(declarer, spade3By, spadeABy),
    declarer,
    spade3By,
    spadeABy,
    unseen: Array.from({ length: 52 }, (_, card) => card).filter((card) => !known.has(card))
  };
}
function atDeal(s) {
  return {
    ...s,
    declaring: true,
    first: true,
    last: null,
    moves: [],
    played: [[], [], [], []],
    counts: [13, 13, 13, 13],
    passes: 0,
    observed: observedTeams(null, null, null),
    spade3By: null,
    spadeABy: null,
    unseen: [...s.unseen, ...s.played.flat()].sort((a, b) => a - b)
  };
}
function observedTeams(declarer, spade3By, spadeABy) {
  const solo = declarer ?? (spade3By !== null && spade3By === spadeABy ? spade3By : null);
  if (solo !== null) return SEATS.map((i) => i === solo ? "solo" : "opponent");
  const both = spade3By !== null && spadeABy !== null;
  return SEATS.map((i) => i === spade3By || i === spadeABy ? "a3" : both ? "opponent" : null);
}
function legalMoves(s) {
  const hands = legalHands(s.cards, s.last?.hand ?? null, s.rules.range, s.first ? DIAMOND_4 : null);
  const mustPlay = !s.last || s.cards.length === 1 && hands.length > 0;
  if (!mustPlay) hands.push(null);
  return hands;
}
function primaryCard(hand) {
  switch (hand.type) {
    case "full_house":
    case "four_one":
      return hand.power % 1e3;
    case "straight":
    case "straight_flush":
      return hand.cards.reduce((a, b) => straightValue(rankOf(b)) > straightValue(rankOf(a)) ? b : a);
    default:
      return Math.max(...hand.cards);
  }
}
const HAND_TYPE_INDEX = {
  single: 0,
  pair: 1,
  triple: 2,
  straight: 3,
  flush: 4,
  full_house: 5,
  four_one: 6,
  straight_flush: 7
};
const PASS_INDEX = 8;
const sizeIndex = (size) => size === 5 ? 3 : size - 1;
function setBits(out, offset, cards) {
  for (const card of cards) out[offset + bit(card)] = 1;
}
const straightBounds = (rules) => [rules.range.start === "4" ? 2 : 1, rules.range.end === "K" ? 11 : 12];
function straightStarts(rules) {
  const [min, max] = straightBounds(rules);
  return Array.from({ length: max - 4 - min + 1 }, (_, i) => min + i);
}
const holds = (cards, suit) => {
  let values = 0;
  for (const card of cards) if (suit === void 0 || (card & 3) === suit) values |= 1 << straightValue(rankOf(card));
  return values;
};
const hasRun = (values, start) => (values >> start & 31) === 31;
function hasStraight(cards, rules) {
  const values = holds(cards);
  return straightStarts(rules).some((start) => hasRun(values, start));
}
function straightFlushes(cards, rules) {
  const found = [];
  for (let suit = 0; suit < 4; suit += 1) {
    const values = holds(cards, suit);
    for (const start of straightStarts(rules)) if (hasRun(values, start)) found.push([start + 4, suit]);
  }
  return found;
}
function tally(cards, key, size) {
  const counts = new Array(size).fill(0);
  for (const card of cards) counts[key(card)] += 1;
  return counts;
}
const rankCounts = (cards) => tally(cards, rankOf, 13);
const suitCounts = (cards) => tally(cards, (card) => card & 3, 4);
export {
  HAND_TYPE_INDEX,
  PASS_INDEX,
  atDeal,
  bit,
  hasStraight,
  legalMoves,
  observedTeams,
  primaryCard,
  rankCounts,
  setBits,
  sizeIndex,
  straightBounds,
  straightFlushes,
  suitCounts,
  takeSnapshot,
  tally
};
