// A3 · packages/core/src/hands.ts
import { RANK_2, rankOf, straightValue, suitOf } from "./cards.js";
const HAND_LABELS = {
  single: "单张",
  pair: "对子",
  triple: "三张",
  straight: "顺子",
  flush: "同花",
  full_house: "三带二",
  four_one: "四带一",
  straight_flush: "同花顺"
};
const FULL_RANGE = { start: "3", end: "A" };
const FIVE_CARD_BASE = { straight: 0, flush: 1e3, full_house: 2e3, four_one: 3e3, straight_flush: 4e3 };
function straightHigh(cards) {
  let high = cards[0];
  let min = 99;
  let max = 0;
  let seen = 0;
  for (const card of cards) {
    const rank = rankOf(card);
    if (rank === RANK_2) return null;
    const value = straightValue(rank);
    if (seen & 1 << value) return null;
    seen |= 1 << value;
    if (value < min) min = value;
    if (value > max) {
      max = value;
      high = card;
    }
  }
  return max - min === 4 ? high : null;
}
function detectHand(cards) {
  const n = cards.length;
  if (n === 1) return { type: "single", cards: [...cards], power: cards[0] };
  if (n === 2 || n === 3) {
    const rank = rankOf(cards[0]);
    for (let i = 1; i < n; i += 1) if (rankOf(cards[i]) !== rank) return null;
    return { type: n === 2 ? "pair" : "triple", cards: [...cards], power: Math.max(...cards) };
  }
  if (n !== 5) return null;
  const suit = suitOf(cards[0]);
  const flush = cards.every((card) => suitOf(card) === suit);
  const high = straightHigh(cards);
  if (high !== null) {
    const type = flush ? "straight_flush" : "straight";
    return { type, cards: [...cards], power: FIVE_CARD_BASE[type] + straightValue(rankOf(high)) * 4 + suitOf(high) };
  }
  const counts = new Map();
  for (const card of cards) counts.set(rankOf(card), (counts.get(rankOf(card)) ?? 0) + 1);
  if (counts.size === 2) {
    const [main, count] = [...counts].sort((a, b) => b[1] - a[1])[0];
    const primary = Math.max(...cards.filter((card) => rankOf(card) === main));
    const type = count === 4 ? "four_one" : "full_house";
    return { type, cards: [...cards], power: FIVE_CARD_BASE[type] + primary };
  }
  if (flush) {
    return { type: "flush", cards: [...cards], power: FIVE_CARD_BASE.flush + suit * 20 + rankOf(Math.max(...cards)) };
  }
  return null;
}
function withinRange(hand, range) {
  if (hand.type !== "straight" && hand.type !== "straight_flush") return true;
  const values = hand.cards.map((card) => straightValue(rankOf(card)));
  return Math.min(...values) >= (range.start === "4" ? 2 : 1) && Math.max(...values) <= (range.end === "K" ? 11 : 12);
}
function beats(hand, previous) {
  return hand.cards.length === previous.cards.length && hand.power > previous.power;
}
function combinations(items, size, start = 0, picked = [], out = []) {
  if (picked.length === size) {
    out.push([...picked]);
    return out;
  }
  for (let i = start; i <= items.length - (size - picked.length); i += 1) {
    picked.push(items[i]);
    combinations(items, size, i + 1, picked, out);
    picked.pop();
  }
  return out;
}
function groupBy(cards, key) {
  const groups = new Map();
  for (const card of cards) {
    const k = key(card);
    const group = groups.get(k);
    if (group) group.push(card);
    else groups.set(k, [card]);
  }
  return [...groups.values()];
}
function enumerateHands(cards, range = FULL_RANGE, size) {
  const out = [];
  const add = (combo) => {
    const hand = detectHand(combo);
    if (hand) out.push(hand);
  };
  const byRank = groupBy(cards, rankOf);
  if (!size || size === 1) for (const card of cards) add([card]);
  if (!size || size === 2) {
    for (const group of byRank) if (group.length >= 2) combinations(group, 2).forEach(add);
  }
  if (!size || size === 3) {
    for (const group of byRank) if (group.length >= 3) combinations(group, 3).forEach(add);
  }
  if (size && size !== 5 || cards.length < 5) return out;
  const byValue = Array.from({ length: 13 }, () => []);
  for (const card of cards) {
    const value = straightValue(rankOf(card));
    if (value > 0) byValue[value].push(card);
  }
  const lo = range.start === "4" ? 2 : 1;
  const hi = range.end === "K" ? 11 : 12;
  for (let start = lo; start + 4 <= hi; start += 1) {
    let combos = [[]];
    for (let v = start; v < start + 5 && combos.length; v += 1) {
      combos = combos.flatMap((combo) => byValue[v].map((card) => [...combo, card]));
    }
    combos.forEach(add);
  }
  for (const group of groupBy(cards, suitOf)) {
    if (group.length < 5) continue;
    for (const combo of combinations(group, 5)) if (straightHigh(combo) === null) add(combo);
  }
  for (const main of byRank) {
    if (main.length >= 3) {
      for (const triple of combinations(main, 3)) {
        for (const other of byRank) {
          if (other === main || other.length < 2) continue;
          for (const pair of combinations(other, 2)) add([...triple, ...pair]);
        }
      }
    }
    if (main.length === 4) {
      for (const card of cards) if (rankOf(card) !== rankOf(main[0])) add([...main, card]);
    }
  }
  return out;
}
function legalHands(cards, previous, range = FULL_RANGE, mustInclude = null) {
  let hands = enumerateHands(cards, range, previous?.cards.length);
  if (previous) hands = hands.filter((hand) => beats(hand, previous));
  if (mustInclude !== null) hands = hands.filter((hand) => hand.cards.includes(mustInclude));
  return hands.sort((a, b) => a.cards.length - b.cards.length || a.power - b.power);
}
export {
  FULL_RANGE,
  HAND_LABELS,
  beats,
  detectHand,
  enumerateHands,
  legalHands,
  withinRange
};
