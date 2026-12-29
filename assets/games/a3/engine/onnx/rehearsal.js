// A3 · apps/server/src/onnx/rehearsal.ts
import { SPADE_3, SPADE_A, rankOf, seededRandomInt } from "./core.js";
import { Tensor } from "./tensor.js";
import { Branch, makeWorld } from "./branch.js";
import { dealWorlds } from "./worlds.js";
const SOLO = { worlds: 16, options: 4, trust: 0.16, rounds: 2, exact: 16, loose: 0 };
const TEAMS = { worlds: 12, options: 3, trust: 0.12, rounds: 1, exact: 12, loose: 0.35 };
const EARLY = { ...TEAMS, worlds: 10, trust: 0.22 };
const DECLARE = { worlds: 16, rounds: 3, exact: 16, loose: 0 };
const WORTH_TRYING = 0.035;
const THINK_MS = 3e3;
const DECLARE_MS = 2e3;
const mean = (list) => list.reduce((a, b) => a + b, 0) / list.length;
class Rehearsal {
  player;
  constructor(player) {
    this.player = player;
  }
  /** probs 是模型第一眼给每手牌的概率；start 是这一步开始想的时刻。 */
  async choose(s, moves, probs, belief, start) {
    const ranked = moves.map((move, i) => ({ move, p: probs[i] })).sort((a, b) => b.p - a.p);
    const plan = planFor(s, ranked[0].p, belief);
    if (!plan) return ranked[0].move;
    const options = ranked.slice(0, plan.options).filter(({ p }, i) => i < 2 || p >= WORTH_TRYING);
    const random = seededRandomInt(s.cards.reduce((seed, card) => seed * 31 + card, s.moves.length));
    const worlds = dealWorlds(s, belief, plan.worlds, random).map((others) => makeWorld(s, others));
    const branches = options.flatMap(
      ({ move }) => worlds.map((world) => {
        const branch = new Branch(s, world);
        branch.play(move);
        return branch;
      })
    );
    const results = await this.playOut(branches, plan, start + THINK_MS, random);
    const score = options.map(({ p }, i) => mean(results.slice(i * worlds.length, (i + 1) * worlds.length)) + plan.trust * Math.log(Math.max(1e-6, p)));
    return options[score.indexOf(Math.max(...score))].move;
  }
  /** 报不报牌：明摆着的直接定，两可的发十几副牌，报和不报各打一遍。gain、first 是报牌网络给的期望收益和夺冠概率。 */
  async declares(s, gain, first, start) {
    const big = s.cards.reduce((total, card) => total + Math.max(0, rankOf(card) - 9), 0);
    if (first < 0.16 && big < 9) return false;
    if (first > 0.88 && gain > 3.5) return true;
    const random = seededRandomInt(s.cards.reduce((seed, card) => seed * 31 + card, 7));
    const branches = Array.from({ length: DECLARE.worlds }, () => {
      const rest = shuffled(s.unseen, random);
      const world = makeWorld(s, s.counts.slice(1).map((count) => rest.splice(0, count)));
      return [new Branch(s, world, 0, 0), new Branch(s, world, 0, null)];
    }).flat();
    const results = await this.playOut(branches, DECLARE, start + DECLARE_MS, random);
    const declared = results.filter((_, i) => i % 2 === 0);
    const extra = declared.map((score, i) => score - results[i * 2 + 1]);
    const spread = Math.sqrt(mean(extra.map((x) => (x - mean(extra)) ** 2)) / extra.length);
    const wins = mean(declared.map((score) => Math.min(1, Math.max(0, (score + 12) / 24))));
    return wins >= 0.625 && mean(extra) - 0.35 * spread >= 0.7;
  }
  /** 每条分支往下打，返回我（座位 0）最后的得分；没打完的、到了 deadline 还没试完的，由估值网络估。 */
  async playOut(branches, { rounds, exact, loose }, deadline, random) {
    const results = new Array(branches.length);
    const turns = new Array(branches.length).fill(0);
    let open = branches.map((branch, i) => ({ branch, i }));
    for (let late = false; open.length; late = performance.now() >= deadline) {
      const asks = [];
      const stops = [];
      for (const item of open) {
        const { branch, i } = item;
        for (; ; ) {
          branch.settle();
          if (branch.scores) {
            results[i] = branch.scores[0];
            break;
          }
          if (late || branch.turn === 0 && ++turns[i] >= rounds && branch.cardsLeft > exact) {
            stops.push(item);
            break;
          }
          const moves = branch.legal();
          if (moves.length > 1) {
            asks.push({ branch, i, s: branch.view(branch.turn), moves });
            break;
          }
          branch.play(moves[0]);
        }
      }
      if (stops.length) {
        const values = await this.player.run("critic", this.player.criticFeeds(Tensor, stops.map(({ branch }) => ({ s: branch.view(branch.judge), truth: branch.truth(branch.judge) }))));
        stops.forEach(({ i }, row) => results[i] = values[row]);
      }
      if (asks.length) {
        const { feeds, width } = this.player.batchFeeds(Tensor, asks);
        const scores = await this.player.run("batch", feeds);
        asks.forEach(({ branch, moves }, row) => branch.play(moves[pick(scores.subarray(row * width, row * width + moves.length), loose, random)]));
      }
      open = asks;
    }
    return results;
  }
}
function planFor(s, sure, { identity }) {
  const mine = [...s.cards, ...s.played[0]];
  const alone = [0, 5, 10, 15].reduce((p, slot) => p + identity[slot], 0);
  if (s.declarer !== null || mine.includes(SPADE_3) && mine.includes(SPADE_A) || alone >= 0.35) return sure < 0.95 ? SOLO : null;
  const left = s.cards.length;
  if (left > 9) return sure < 0.56 ? EARLY : null;
  return sure < (left <= 5 ? 0.92 : 0.8) ? TEAMS : null;
}
function pick(scores, loose, random) {
  const top = Math.max(...scores);
  if (!loose) return scores.indexOf(top);
  const weights = Array.from(scores, (score) => Math.exp((score - top) / loose));
  let left = random(2 ** 30) / 2 ** 30 * weights.reduce((a, b) => a + b, 0);
  const found = weights.findIndex((weight) => (left -= weight) < 0);
  return found < 0 ? scores.indexOf(top) : found;
}
function shuffled(cards, random) {
  const deck = [...cards];
  for (let i = deck.length - 1; i > 0; i -= 1) {
    const j = random(i + 1);
    [deck[i], deck[j]] = [deck[j], deck[i]];
  }
  return deck;
}
export {
  Rehearsal
};
