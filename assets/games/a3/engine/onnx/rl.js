// A3 · apps/server/src/onnx/rl.ts
import { DIAMOND_4, SPADE_3, SPADE_A, rankOf, straightValue } from "./core.js";
import {
  HAND_TYPE_INDEX,
  PASS_INDEX,
  hasStraight,
  primaryCard,
  rankCounts,
  setBits,
  sizeIndex,
  straightBounds,
  straightFlushes,
  suitCounts
} from "./snapshot.js";
const STATIC = 556;
const HISTORY = 24;
const TOKEN = 88;
const ACTION = 111;
const flag = (value) => value ? 1 : 0;
const SUITED = new Set(["single", "pair", "straight", "flush", "straight_flush"]);
function encodeStatic(s) {
  const out = new Float32Array(STATIC);
  let o = 0;
  const push = (...values) => values.forEach((value) => out[o++] = Number(value));
  setBits(out, 0, s.cards);
  if (s.last) {
    setBits(out, 52, s.last.hand.cards);
    out[104 + s.last.by] = 1;
  }
  const lastPlay = s.moves.findLast((move) => move.hand);
  if (lastPlay) {
    setBits(out, 108, lastPlay.hand.cards);
    out[160 + lastPlay.by] = 1;
  }
  s.played.forEach((cards, i) => setBits(out, 164 + i * 52, cards));
  s.counts.forEach((count, i) => out[372 + i * 14 + count] = 1);
  o = 428;
  for (let i = 0; i < 4; i += 1) push(s.spade3By === i, s.spadeABy === i, s.declarer === i, s.finished[i]);
  if (s.declarer !== null) out[446] = 1;
  else out[s.myTeam === "solo" ? 445 : 444] = 1;
  if (s.declarer !== null) out[s.declarer === 0 ? 450 : 451] = 1;
  else out[s.myTeam === "opponent" ? 449 : 448] = 1;
  for (let i = 1; i < 4; i += 1) {
    const at = 452 + (i - 1) * 3;
    if (s.declarer !== null) out[at + (s.declarer === 0 || s.declarer === i ? 2 : 1)] = 1;
    else if (s.observed[i] === null) out[at] = 1;
    else out[at + (s.observed[i] === s.myTeam ? 1 : 2)] = 1;
  }
  setBits(out, 461, s.unseen);
  o = 513;
  push(s.cards.includes(SPADE_3), s.cards.includes(SPADE_A), s.spade3By !== null, s.spadeABy !== null);
  for (let i = 0; i < 4; i += 1) push(s.spade3By === i);
  for (let i = 0; i < 4; i += 1) push(s.spadeABy === i);
  const size = s.last?.hand.cards.length ?? 0;
  const mustPlay = !!s.last && s.cards.length === 1;
  push(s.declaring, s.first, !s.last && !s.first && !s.declaring, !!s.last && !mustPlay, mustPlay, !!s.last);
  push(size === 1, size === 2, size === 3, size === 5, s.passes === 1, s.passes === 2);
  const { range, declareNeedsBoth } = s.rules;
  push(range.start === "3", range.start === "4", range.end === "K", range.end === "A", 0, !declareNeedsBoth, declareNeedsBoth);
  const others = s.counts.slice(1);
  push(...others.map((count) => count === 1), ...others.map((count) => count <= 2), ...s.finished.slice(1));
  push(others.includes(1), others.some((count) => count <= 2), s.cards.length === 1);
  return out;
}
function encodeHistory(s) {
  const out = new Float32Array(HISTORY * TOKEN);
  s.moves.slice(-HISTORY).forEach(({ by, hand }, i) => {
    const o = i * TOKEN;
    out[o + by] = 1;
    out[o + 4] = 1;
    out[o + 5] = flag(!hand);
    out[o + 6 + (hand ? HAND_TYPE_INDEX[hand.type] : PASS_INDEX)] = 1;
    if (!hand) return;
    const highest = Math.max(...hand.cards);
    const straight = hand.type === "straight" || hand.type === "straight_flush";
    out[o + 15 + rankOf(straight ? primaryCard(hand) : highest)] = 1;
    if (SUITED.has(hand.type)) out[o + 28 + (highest & 3)] = 1;
    out[o + 32 + sizeIndex(hand.cards.length)] = 1;
    setBits(out, o + 36, hand.cards);
  });
  return out;
}
function encodeAction(hand, s) {
  const out = new Float32Array(ACTION);
  if (!hand) {
    out[52 + PASS_INDEX] = 1;
    out[82] = 1;
    return out;
  }
  const { cards, type } = hand;
  const primary = primaryCard(hand);
  const left = s.cards.filter((card) => !cards.includes(card));
  const has = (card) => cards.includes(card);
  setBits(out, 0, cards);
  out[52 + HAND_TYPE_INDEX[type]] = 1;
  out[61 + rankOf(primary)] = 1;
  if (SUITED.has(type)) out[74 + (primary & 3)] = 1;
  out[78 + sizeIndex(cards.length)] = 1;
  const reveals = has(SPADE_3) && s.spade3By === null || has(SPADE_A) && s.spadeABy === null;
  out.set(
    [0, flag(has(DIAMOND_4)), flag(has(SPADE_3)), flag(has(SPADE_A)), flag(reveals), flag(left.length === 0), flag(left.length === 1), flag(!s.last || s.cards.length === 1)],
    82
  );
  out.set(afterstate(left, s), 90);
  if (type === "straight" || type === "straight_flush") {
    const top = straightValue(rankOf(primary));
    const [min, max] = straightBounds(s.rules);
    out.set([1, flag(top - 4 === min), flag(top === max), flag(top === max), flag(top - 4 === min)], 106);
  }
  return out;
}
function afterstate(left, s) {
  const ranks = rankCounts(left);
  const groups = [1, 2, 3, 4].map((n) => ranks.filter((count) => count === n).length);
  const [singles, pairs, triples, quads] = groups;
  const straight = hasStraight(left, s.rules);
  const flush = suitCounts(left).some((count) => count >= 5);
  const straightFlush = straight && flush && straightFlushes(left, s.rules).length > 0;
  const bigFive = triples > 0 && pairs + singles > 0 || quads > 0 && left.length >= 5;
  return [
    left.length,
    flag(left.length === 1),
    flag(left.length === 2),
    singles,
    pairs,
    triples,
    flag(straight) + flag(flush) + flag(straightFlush) + flag(bigFive),
    singles + pairs + triples + quads,
    flag(left.includes(SPADE_3)),
    flag(left.includes(SPADE_A)),
    flag(ranks[12] === 1),
    flag(ranks[11] === 1),
    flag(straight),
    flag(flush),
    flag(straightFlush),
    flag(bigFive)
  ];
}
function rlFeeds(TensorType, s, actions) {
  const rows = actions === "declare" ? [new Float32Array(ACTION)] : actions.map((hand) => encodeAction(hand, s));
  const repeat = (row) => {
    const out = new Float32Array(row.length * rows.length);
    rows.forEach((_, i) => out.set(row, i * row.length));
    return out;
  };
  const actionData = new Float32Array(rows.length * ACTION);
  rows.forEach((row, i) => actionData.set(row, i * ACTION));
  return {
    obs_static: new TensorType("float32", repeat(encodeStatic(s)), [rows.length, STATIC]),
    hist_tokens: new TensorType("float32", repeat(encodeHistory(s)), [rows.length, HISTORY, TOKEN]),
    action_feat: new TensorType("float32", actionData, [rows.length, ACTION])
  };
}
export {
  encodeAction,
  encodeHistory,
  encodeStatic,
  rlFeeds
};
