// A3 · apps/server/src/onnx/worlds.ts
import { SPADE_3, SPADE_A } from "./core.js";
import { bit } from "./snapshot.js";
const OTHERS = [0, 1, 2];
const sum = (list) => Array.from(list).reduce((a, b) => a + b, 0);
const chance = (random) => random(2 ** 30) / 2 ** 30;
function dealWorlds(s, belief, n, random) {
  const counts = s.counts.slice(1);
  const keys = [SPADE_3, SPADE_A].filter((card) => s.unseen.includes(card));
  const spades = identities(s, belief.identity, counts, n, random);
  const doubt = (card) => {
    const p = OTHERS.map((j) => Math.max(1e-4, belief.owners[bit(card) * 3 + j]));
    return -sum(p.map((x) => x * Math.log(x)));
  };
  const cards = s.unseen.filter((card) => !keys.includes(card)).map((card) => ({ card, doubt: doubt(card) })).sort((a, b) => a.doubt - b.doubt).map(({ card }) => card);
  const plans = new Map();
  return spades.map((owners) => {
    const hands = [[], [], []];
    keys.forEach((card) => hands[owners[card === SPADE_3 ? 0 : 1]].push(card));
    const room = counts.map((count, j) => count - hands[j].length);
    const key = room.join();
    const plan = plans.get(key) ?? balance(cards, belief.owners, room);
    plans.set(key, plan);
    const due = OTHERS.map((j) => sum(plan.map((row) => row[j])));
    cards.forEach((card, i) => {
      const left = cards.length - i;
      let to = OTHERS.findIndex((j) => room[j] >= left);
      if (to < 0) {
        const weights = OTHERS.map((j) => room[j] > 0 ? plan[i][j] * room[j] / Math.max(due[j], 1e-9) : 0);
        const total = sum(weights);
        let pick = chance(random) * total;
        to = total > 0 ? weights.findIndex((weight) => (pick -= weight) < 0) : -1;
        if (to < 0) to = OTHERS.findLast((j) => room[j] > 0);
      }
      hands[to].push(card);
      room[to] -= 1;
      for (const j of OTHERS) due[j] -= plan[i][j];
    });
    return hands;
  });
}
function identities(s, belief, counts, n, random) {
  const hidden3 = s.unseen.includes(SPADE_3);
  const hiddenA = s.unseen.includes(SPADE_A);
  if (!hidden3 && !hiddenA) return Array.from({ length: n }, () => [0, 0]);
  const possible = [];
  for (let slot = 0; slot < 16; slot += 1) {
    const [a, b] = [(slot >> 2) - 1, (slot & 3) - 1];
    if (hidden3 && !(counts[a] > 0)) continue;
    if (hiddenA && !(counts[b] > 0)) continue;
    if (hidden3 && hiddenA && a === b && counts[a] < 2) continue;
    possible.push({ owners: [a, b], p: Math.max(1e-6, belief[slot]) });
  }
  const total = sum(possible.map(({ p }) => p));
  const offset = chance(random);
  return Array.from({ length: n }, (_, i) => {
    let left = (i + offset) / n * total;
    return (possible.find(({ p }) => (left -= p) < 0) ?? possible.at(-1)).owners;
  });
}
function balance(cards, owners, room) {
  const plan = cards.map((card) => OTHERS.map((j) => room[j] > 0 ? Math.max(1e-4, owners[bit(card) * 3 + j]) : 0));
  const byCard = () => {
    for (const row of plan) {
      const total = sum(row);
      for (const j of OTHERS) row[j] /= total;
    }
  };
  for (let round = 0; round < 10; round += 1) {
    byCard();
    for (const j of OTHERS) {
      const total = sum(plan.map((row) => row[j]));
      if (total > 0) for (const row of plan) row[j] *= room[j] / total;
    }
  }
  byCard();
  return plan;
}
export {
  dealWorlds
};
