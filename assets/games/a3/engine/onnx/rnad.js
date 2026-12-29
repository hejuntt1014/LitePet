// A3 · apps/server/src/onnx/rnad.ts
import { DIAMOND_4, SPADE_3, SPADE_A, rankOf, straightValue } from "./core.js";
import {
  HAND_TYPE_INDEX,
  PASS_INDEX,
  bit,
  hasStraight,
  primaryCard,
  rankCounts,
  setBits,
  sizeIndex,
  straightBounds,
  straightFlushes,
  suitCounts
} from "./snapshot.js";
const HISTORY = 96;
const NO_CARD = 52n;
const flag = (value) => value ? 1 : 0;
const mask = (cards) => cards.reduce((bits, card) => bits | 1n << BigInt(bit(card)), 0n);
const has = (cards, card) => cards.includes(card);
function states(TensorType, list) {
  const n = list.length;
  const past = list.map(history);
  const length = Math.max(...past.map(({ cards }) => cards.length));
  const actorCards = new Uint8Array(n * 16 * 52);
  const actorGlobal = new Float32Array(n * 96);
  const histMeta = new BigInt64Array(n * length * 7);
  const histCards = new BigInt64Array(n * length);
  list.forEach((s, i) => {
    actorCards.set(planes(s), i * 16 * 52);
    actorGlobal.set(globals(s), i * 96);
    histMeta.set(past[i].meta, i * length * 7);
    histCards.set(past[i].cards, i * length);
  });
  return {
    actor_cards: new TensorType("uint8", actorCards, [n, 16, 52]),
    actor_global: new TensorType("float32", actorGlobal, [n, 96]),
    hist_meta: new TensorType("int64", histMeta, [n, length, 7]),
    hist_cards: new TensorType("int64", histCards, [n, length])
  };
}
function choices(TensorType, rows, width) {
  const n = rows.length;
  const identity = new Uint8Array(n * 16);
  const active = new Uint8Array(n * 3);
  const cards = new BigInt64Array(n * width * 5).fill(NO_CARD);
  const meta = new Float32Array(n * width * 28);
  const valid = new Uint8Array(n * width);
  rows.forEach(({ s, moves }, i) => {
    const belief = beliefs(s);
    identity.set(belief.identity, i * 16);
    active.set(belief.active, i * 3);
    const before = outline(s.cards, s);
    moves.forEach((hand, k) => {
      const at = i * width + k;
      valid[at] = 1;
      hand?.cards.map(bit).sort((a, b) => a - b).forEach((index, j) => cards[at * 5 + j] = BigInt(index));
      meta.set(describeAction(hand, s, before), at * 28);
    });
  });
  const masks = { id_valid_mask: new TensorType("uint8", identity, [n, 16]), seat_active_mask: new TensorType("uint8", active, [n, 3]) };
  return { masks, cards, meta, valid };
}
function rnadFeeds(TensorType, s, moves) {
  const { masks, cards, meta } = choices(TensorType, [{ s, moves }], moves.length);
  return {
    ...states(TensorType, [s]),
    ...masks,
    action_cards: new TensorType("int64", cards, [moves.length, 5]),
    action_meta: new TensorType("float32", meta, [moves.length, 28])
  };
}
function rnadBatchFeeds(TensorType, rows) {
  const width = Math.max(...rows.map(({ moves }) => moves.length));
  const { masks, cards, meta, valid } = choices(TensorType, rows, width);
  const feeds = {
    ...states(TensorType, rows.map(({ s }) => s)),
    ...masks,
    action_cards: new TensorType("int64", cards, [rows.length, width, 5]),
    action_meta: new TensorType("float32", meta, [rows.length, width, 28]),
    action_valid: new TensorType("uint8", valid, [rows.length, width])
  };
  return { feeds, width };
}
function criticFeeds(TensorType, rows) {
  const n = rows.length;
  const cards = new Uint8Array(n * 4 * 52);
  const global = new Float32Array(n * 16);
  rows.forEach(({ truth: { hands, teams, spade3, spadeA, order } }, i) => {
    const g = i * 16;
    global[g] = flag(teams.includes("solo"));
    global[g + 1 + spade3] = 1;
    global[g + 5 + spadeA] = 1;
    for (const seat of [1, 2, 3]) {
      setBits(cards, (i * 4 + seat - 1) * 52, hands[seat]);
      if (teams[0] === "solo" || teams[seat] !== teams[0]) continue;
      setBits(cards, (i * 4 + 3) * 52, hands[seat]);
      global[g + 8 + seat] = 1;
    }
    order.slice(0, 3).forEach((seat, place) => global[g + 12 + seat] = [1, 0.67, 0.33][place]);
  });
  return {
    ...states(TensorType, rows.map(({ s }) => s)),
    oracle_extra_cards: new TensorType("uint8", cards, [n, 4, 52]),
    oracle_extra_global: new TensorType("float32", global, [n, 16])
  };
}
function planes(s) {
  const out = new Uint8Array(16 * 52);
  const plane = (index, cards) => setBits(out, index * 52, cards);
  plane(0, s.cards);
  plane(1, [...s.cards, ...s.played[0]]);
  s.played.forEach((cards, i) => plane(2 + i, cards));
  plane(6, s.unseen);
  plane(7, s.last?.hand.cards ?? []);
  plane(8, s.moves.findLast((move) => move.hand)?.hand.cards ?? []);
  const topUnseen = Math.max(-1, ...s.unseen);
  plane(9, s.cards.filter((card) => card > topUnseen));
  const mine = rankCounts(s.cards);
  const unseen = rankCounts(s.unseen);
  const topPair = unseen.findLastIndex((count) => count >= 2);
  const topOf = (cards, rank) => Math.max(...cards.filter((card) => rankOf(card) === rank));
  plane(
    10,
    s.cards.filter((card) => {
      const rank = rankOf(card);
      if (mine[rank] < 2) return false;
      return rank > topPair || rank === topPair && topOf(s.cards, rank) > topOf(s.unseen, rank);
    })
  );
  const [min, max] = straightBounds(s.rules);
  const mySuits = suitCounts(s.cards);
  const unseenSuits = suitCounts(s.unseen);
  for (let card = 0; card < 52; card += 1) {
    const at = bit(card);
    const value = straightValue(rankOf(card));
    out[11 * 52 + at] = flag(value >= min && value <= max);
    out[12 * 52 + at] = mine[rankOf(card)];
    out[13 * 52 + at] = unseen[rankOf(card)];
    out[14 * 52 + at] = mySuits[card & 3];
    out[15 * 52 + at] = unseenSuits[card & 3];
  }
  return out;
}
function globals(s) {
  const g = new Float32Array(96);
  s.counts.forEach((count, i) => {
    g[i] = count / 13;
    g.set([flag(count === 1), flag(count > 0 && count <= 2), flag(count > 0 && count <= 5), flag(s.finished[i])], 4 + i * 4);
  });
  const lastPlay = s.moves.findLast((move) => move.hand);
  if (lastPlay) g[24 + lastPlay.by] = 1;
  if (s.last) {
    const { hand, by } = s.last;
    const primary = primaryCard(hand);
    g[20 + by] = 1;
    g[28 + HAND_TYPE_INDEX[hand.type]] = 1;
    g[37 + sizeIndex(hand.cards.length)] = 1;
    g[41 + rankOf(primary)] = 1;
    g[54 + (primary & 3)] = 1;
  } else {
    g[28 + PASS_INDEX] = 1;
  }
  const mustPlay = !!s.last && s.cards.length === 1;
  g[58] = flag(s.declaring);
  g[59] = flag(s.first);
  g[60] = flag(!s.last && !s.first && !s.declaring);
  g[61] = flag(!!s.last && !mustPlay);
  g[62] = flag(mustPlay);
  if (s.passes > 0) g[62 + Math.min(s.passes, 3)] = 1;
  const [had3, hadA] = heldInitially(s);
  g[66] = flag(had3);
  g[67] = flag(hadA);
  g[s.spade3By === null ? 68 : 69 + s.spade3By] = 1;
  g[s.spadeABy === null ? 73 : 74 + s.spadeABy] = 1;
  g[s.declarer === null ? 79 : 78] = 1;
  if (s.declarer !== null) g[80 + s.declarer] = 1;
  if (s.declarer !== null) g[87] = 1;
  else if (had3 && hadA) g[85] = 1;
  else if (had3 || hadA) g[84] = 1;
  else if (s.spade3By !== null && s.spadeABy !== null) g[s.spade3By === s.spadeABy ? 86 : 84] = 1;
  g[88] = flag(s.rules.range.start === "4");
  g[89] = flag(s.rules.range.end === "K");
  g[90] = flag(s.rules.declareNeedsBoth);
  g[91 + Math.min(s.finishedCount, 3)] = 1;
  g[95] = Math.min(s.moves.length, HISTORY) / HISTORY;
  return g;
}
const heldInitially = (s) => [
  has(s.cards, SPADE_3) || s.spade3By === 0,
  has(s.cards, SPADE_A) || s.spadeABy === 0
];
function history(s) {
  const moves = s.moves.slice(-HISTORY);
  const truncated = moves.length < s.moves.length;
  const length = Math.max(1, moves.length);
  const meta = new BigInt64Array(length * 7);
  const cards = new BigInt64Array(length);
  let passes = 0;
  let free = !truncated;
  let leader = -1;
  let seen3 = false;
  let seenA = false;
  const played = [0, 0, 0, 0];
  const out = (seat) => played[seat] >= 13;
  moves.forEach(({ by, hand }, i) => {
    const row = (type, rank, suit, size, flags) => meta.set([1, by, type, rank, suit, size, flags | Math.min(passes, 3) << 5].map(BigInt), i * 7);
    if (hand) {
      const primary = primaryCard(hand);
      let flags = flag(free) | flag(i === 0 && !truncated) << 1;
      if (has(hand.cards, SPADE_3) && !seen3) {
        flags |= 4;
        seen3 = true;
      }
      if (has(hand.cards, SPADE_A) && !seenA) {
        flags |= 8;
        seenA = true;
      }
      row(HAND_TYPE_INDEX[hand.type], rankOf(primary), primary & 3, sizeIndex(hand.cards.length) + 1, flags);
      cards[i] = mask(hand.cards);
      played[by] += hand.cards.length;
      leader = by;
      passes = 0;
      free = false;
      return;
    }
    row(PASS_INDEX, 13, 4, 0, 0);
    passes += 1;
    const playing = [0, 1, 2, 3].filter((seat) => !out(seat)).length;
    const needed = leader >= 0 && !out(leader) ? playing - 1 : playing;
    free = passes >= needed;
    if (free) passes = 0;
  });
  return { meta, cards };
}
function beliefs(s) {
  const candidates = (shownBy, mine) => {
    if (shownBy !== null) return [shownBy];
    if (s.declarer !== null && s.rules.declareNeedsBoth) return [s.declarer];
    if (mine) return [0];
    return [1, 2, 3].filter((seat) => !s.finished[seat]);
  };
  const [had3, hadA] = heldInitially(s);
  const identity = new Uint8Array(16);
  const hidden = s.unseen.includes(SPADE_3) && s.unseen.includes(SPADE_A);
  for (const a of candidates(s.spade3By, had3)) {
    for (const b of candidates(s.spadeABy, hadA)) {
      if (!(hidden && a === b && s.counts[a] < 2)) identity[a * 4 + b] = 1;
    }
  }
  return { identity, active: Uint8Array.from(s.counts.slice(1), (count) => flag(count > 0)) };
}
function describeAction(hand, s, before) {
  const out = new Float32Array(28);
  const left = hand ? s.cards.filter((card) => !hand.cards.includes(card)) : s.cards;
  const after = hand ? outline(left, s) : before;
  if (hand) {
    const primary = primaryCard(hand);
    const { cards } = hand;
    out[HAND_TYPE_INDEX[hand.type]] = 1;
    out[10] = rankOf(primary) / 12;
    out[11] = (primary & 3) / 3;
    out[12] = cards.length / 5;
    out[13] = flag(unbeatable(hand, s));
    out[14] = flag(has(cards, DIAMOND_4));
    out[15] = flag(has(cards, SPADE_3));
    out[16] = flag(has(cards, SPADE_A));
    out[17] = flag(has(cards, SPADE_3) && s.spade3By === null || has(cards, SPADE_A) && s.spadeABy === null);
    out[18] = flag(left.length === 0);
    out[27] = flag(after.turns >= before.turns && left.length > 0);
  } else {
    out[PASS_INDEX] = 1;
    out[10] = -0.1;
    out[11] = -0.1;
  }
  out[19] = flag(left.length === 1);
  out[20] = flag(left.length === 2);
  out[21] = left.length / 13;
  out[22] = after.singles / 13;
  out[23] = after.pairs / 6;
  out[24] = after.triples / 4;
  out[25] = after.fives / 4;
  out[26] = after.turns / 13;
  return out;
}
function outline(cards, s) {
  if (cards.length === 0) return { singles: 0, pairs: 0, triples: 0, fives: 0, turns: 0 };
  const ranks = rankCounts(cards);
  const [singles, pairs, triples, quads] = [1, 2, 3, 4].map((n) => ranks.filter((count) => count === n).length);
  const straight = cards.length >= 5 && hasStraight(cards, s.rules);
  const flush = suitCounts(cards).some((count) => count >= 5);
  const bigFive = triples > 0 && (pairs > 0 || triples >= 2) || quads > 0 && cards.length >= 5;
  const straightFlush = flush && straightFlushes(cards, s.rules).length > 0;
  let turns = singles + pairs + triples + quads;
  turns -= Math.min(quads, singles);
  turns -= Math.min(triples, pairs);
  if ((straight || flush) && turns >= 4) turns -= 2;
  return { singles, pairs, triples, fives: flag(straight) + flag(flush) + flag(bigFive) + flag(straightFlush), turns: Math.max(1, turns) };
}
function unbeatable(hand, s) {
  const { unseen } = s;
  if (unseen.length === 0) return true;
  const primary = primaryCard(hand);
  const rank = rankOf(primary);
  const counts = rankCounts(unseen);
  const higher = (size) => counts.some((count, r) => r > rank && count >= size);
  switch (hand.type) {
    case "single":
      return primary > Math.max(...unseen);
    case "pair":
      return !higher(2) && !(counts[rank] >= 2 && Math.max(...unseen.filter((card) => rankOf(card) === rank)) > primary);
    case "triple":
      return !higher(3);
    case "straight_flush": {
      const top = straightValue(rank);
      return !straightFlushes(unseen, s.rules).some(([value, suit]) => value > top || value === top && suit > (primary & 3));
    }
    case "four_one":
      if (straightFlushes(unseen, s.rules).length > 0) return false;
      return unseen.length < 5 || !higher(4);
    case "full_house":
      if (unseen.length < 5) return true;
      if (straightFlushes(unseen, s.rules).length > 0 || counts.includes(4)) return false;
      return !counts.some((count) => count >= 2) || !higher(3);
    default:
      return unseen.length < 5;
  }
}
function rnadDeclareFeeds(TensorType, s) {
  const out = new Float32Array(76);
  setBits(out, 0, s.cards);
  const has3 = has(s.cards, SPADE_3);
  const hasA = has(s.cards, SPADE_A);
  out[52] = flag(s.rules.range.start === "4");
  out[53] = flag(s.rules.range.end === "K");
  out[54] = flag(s.rules.declareNeedsBoth);
  out[55] = flag(has(s.cards, DIAMOND_4));
  out[56] = flag(has3);
  out[57] = flag(hasA);
  out[58] = flag(has3 && hasA);
  for (const card of s.cards) {
    out[59 + rankOf(card)] += 0.25;
    out[72 + (card & 3)] += 1 / 13;
  }
  return { hand_feat: new TensorType("float32", out, [1, 76]) };
}
export {
  criticFeeds,
  rnadBatchFeeds,
  rnadDeclareFeeds,
  rnadFeeds
};
