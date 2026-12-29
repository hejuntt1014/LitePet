// A3 · packages/core/src/hint.ts
import { DIAMOND_4, isIdentityCard, rankOf } from "./cards.js";
import { SEATS, nextSeat } from "./game.js";
import { enumerateHands, legalHands, detectHand } from "./hands.js";
const FIVE_CARD_CONTROL = { straight: 0.42, flush: 0.62, full_house: 0.78, four_one: 0.95, straight_flush: 0.98 };
function control(hand, unseen) {
  switch (hand.type) {
    case "single": {
      let higher = 0;
      for (const card of unseen) if (card > hand.power) higher += 1;
      return 0.8 ** higher;
    }
    case "pair":
    case "triple": {
      const need = hand.cards.length;
      const counts = new Array(13).fill(0);
      for (const card of unseen) counts[rankOf(card)] += 1;
      let threats = 0;
      for (let rank = rankOf(hand.power); rank < 13; rank += 1) {
        if (rank === rankOf(hand.power) && need === 3) continue;
        if (counts[rank] >= need) threats += counts[rank] > need ? 1.3 : 1;
      }
      return (need === 2 ? 0.8 : 0.88) ** threats;
    }
    default: {
      const base = FIVE_CARD_CONTROL[hand.type];
      const within = hand.power % 1e3 / 100;
      return unseen.length < 5 ? 1 : Math.min(0.99, base + within * 0.25);
    }
  }
}
function solve(cards, range, costOf) {
  const index = new Map(cards.map((card, i) => [card, i]));
  const maskOf = (list) => list.reduce((mask, card) => mask | 1 << index.get(card), 0);
  const byLowest = cards.map(() => []);
  for (const hand of enumerateHands(cards, range)) {
    const mask = maskOf(hand.cards);
    byLowest[31 - Math.clz32(mask & -mask)].push({ mask, cost: costOf(hand), hand });
  }
  const best = new Float64Array(1 << cards.length);
  const first = new Array(best.length).fill(null);
  for (let mask = 1; mask < best.length; mask += 1) {
    let min = Infinity;
    for (const option of byLowest[31 - Math.clz32(mask & -mask)]) {
      if ((option.mask & mask) !== option.mask) continue;
      const total = option.cost + best[mask ^ option.mask];
      if (total < min) {
        min = total;
        first[mask] = option.hand;
      }
    }
    best[mask] = min;
  }
  return { best, first, maskOf };
}
function tidyHand(cards, range) {
  const mine = new Set(cards);
  const others = Array.from({ length: 52 }, (_, card) => card).filter((card) => !mine.has(card));
  const { first, maskOf } = solve(cards, range, (hand) => 1 + 0.05 * (1 - control(hand, others)));
  const out = [];
  for (let mask = maskOf(cards); mask; mask ^= maskOf(out.at(-1).cards)) out.push(first[mask]);
  return out;
}
function planHand(cards, range, unseen) {
  const { best, maskOf } = solve(cards, range, (hand) => 1 - 0.92 * control(hand, unseen) + 0.04);
  return { cost: (remaining) => best[maskOf(remaining)], controlOf: (hand) => control(hand, unseen) };
}
function unseenCards(view) {
  const known = new Set([...view.cards, ...view.played]);
  return Array.from({ length: 52 }, (_, card) => card).filter((card) => !known.has(card));
}
function relation(view, seat) {
  const mine = view.teams[view.seat];
  if (mine === "solo") return "enemy";
  const theirs = view.teams[seat];
  if (theirs === null) return "unknown";
  return theirs === mine ? "mate" : "enemy";
}
function rankPlays(source) {
  const view = { ...source, counts: source.counts.map((count) => count < 0 ? 7 : count) };
  const { cards, last, rules } = view;
  const me = view.seat;
  const previous = last ? detectHand(last.cards) : null;
  const options = legalHands(cards, previous, rules.range, view.opened ? null : DIAMOND_4);
  if (options.length === 0) return [];
  const plan = planHand(cards, rules.range, unseenCards(view));
  const now = plan.cost(cards);
  const active = SEATS.filter((seat) => seat !== me && view.counts[seat] > 0);
  const enemies = active.filter((seat) => relation(view, seat) !== "mate");
  const enemyMin = Math.min(13, ...enemies.map((seat) => view.counts[seat]));
  const urgency = enemyMin <= 1 ? 1 : enemyMin <= 3 ? 0.6 : enemyMin <= 5 ? 0.25 : 0;
  let next = nextSeat(me);
  while (view.counts[next] === 0) next = nextSeat(next);
  return options.map((hand) => {
    const rest = cards.filter((card) => !hand.cards.includes(card));
    if (rest.length === 0) return { hand, score: 100 };
    const win = plan.controlOf(hand);
    let score = now - plan.cost(rest);
    if (last) {
      score += win * (0.32 + urgency * 0.7);
      if (relation(view, last.seat) === "mate") score -= 0.75 + (view.counts[last.seat] <= 2 ? 0.6 : 0);
    } else {
      score += (1 - win) * 0.25 + hand.cards.length * 0.05;
      if (rest.length <= 5) score += win * 0.5;
      const size = hand.cards.length;
      for (const seat of enemies) {
        if (view.counts[seat] === size) score -= (1 - win) * (size === 1 ? 1.4 : 0.5);
        else if (view.counts[seat] < size) score += 0.15;
      }
      if (relation(view, next) === "mate" && view.counts[next] === size) score += (1 - win) * 0.9;
    }
    if (hand.cards.some(isIdentityCard) && rest.length > 6 && urgency === 0) score -= 0.12;
    return { hand, score };
  }).sort((a, b) => b.score - a.score || a.hand.power - b.hand.power);
}
export {
  rankPlays,
  tidyHand
};
