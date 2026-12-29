import { DIAMOND_4, isIdentityCard, rankOf, type Card } from './cards.ts';
import { SEATS, nextSeat, type GameView, type Seat } from './game.ts';
import { enumerateHands, legalHands, detectHand, type Hand, type StraightRange } from './hands.ts';

/**
 * 「提示」按钮的排序。电脑玩家的决策在 engines/，这里只给真人推荐出法，在浏览器里计算。
 *
 * 思路是把手牌拆成若干手，用位掩码动态规划求「还要付出多少代价才能走完」，
 * 再比较每种出法之后的代价。13 张牌只有 8192 个子集，一次决策约几毫秒。
 */

const FIVE_CARD_CONTROL = { straight: 0.42, flush: 0.62, full_house: 0.78, four_one: 0.95, straight_flush: 0.98 } as const;

/** 估计一手牌打出去后没人压得过的概率。unseen 是自己没见过的牌。 */
function control(hand: Hand, unseen: readonly Card[]): number {
  switch (hand.type) {
    case 'single': {
      let higher = 0;
      for (const card of unseen) if (card > hand.power) higher += 1;
      return 0.8 ** higher;
    }
    case 'pair':
    case 'triple': {
      const need = hand.cards.length;
      const counts = new Array<number>(13).fill(0);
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
      const within = (hand.power % 1000) / 100;
      return unseen.length < 5 ? 1 : Math.min(0.99, base + within * 0.25);
    }
  }
}

/** 每种剩牌（用位掩码表示）最少要付出多少代价才能走完，和此刻该先走哪一手。 */
function solve(cards: readonly Card[], range: StraightRange, costOf: (hand: Hand) => number) {
  const index = new Map(cards.map((card, i) => [card, i]));
  const maskOf = (list: readonly Card[]) => list.reduce((mask, card) => mask | (1 << index.get(card)!), 0);
  const byLowest: { mask: number; cost: number; hand: Hand }[][] = cards.map(() => []);
  for (const hand of enumerateHands(cards, range)) {
    const mask = maskOf(hand.cards);
    byLowest[31 - Math.clz32(mask & -mask)].push({ mask, cost: costOf(hand), hand });
  }
  const best = new Float64Array(1 << cards.length);
  const first = new Array<Hand | null>(best.length).fill(null);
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

/** 「理牌」：把手牌分成最少的几手；手数一样时，留下大牌更大的那种分法。 */
export function tidyHand(cards: readonly Card[], range: StraightRange): Hand[] {
  const mine = new Set(cards);
  const others = Array.from({ length: 52 }, (_, card) => card).filter((card) => !mine.has(card));
  // 后面那一项加起来到不了 1，只在手数一样时起作用
  const { first, maskOf } = solve(cards, range, (hand) => 1 + 0.05 * (1 - control(hand, others)));
  const out: Hand[] = [];
  for (let mask = maskOf(cards); mask; mask ^= maskOf(out.at(-1)!.cards)) out.push(first[mask]!);
  return out;
}

interface Plan {
  /** 剩余手牌还要付出的代价：大约等于需要「求别人让出」的手数。 */
  cost: (remaining: readonly Card[]) => number;
  controlOf: (hand: Hand) => number;
}

function planHand(cards: readonly Card[], range: StraightRange, unseen: readonly Card[]): Plan {
  const { best, maskOf } = solve(cards, range, (hand) => 1 - 0.92 * control(hand, unseen) + 0.04);
  return { cost: (remaining) => best[maskOf(remaining)], controlOf: (hand) => control(hand, unseen) };
}

function unseenCards(view: GameView): Card[] {
  const known = new Set([...view.cards, ...view.played]);
  return Array.from({ length: 52 }, (_, card) => card).filter((card) => !known.has(card));
}

type Relation = 'mate' | 'enemy' | 'unknown';

function relation(view: GameView, seat: Seat): Relation {
  const mine = view.teams[view.seat!];
  if (mine === 'solo') return 'enemy';
  const theirs = view.teams[seat];
  if (theirs === null) return 'unknown';
  return theirs === mine ? 'mate' : 'enemy';
}

/** 给每种合法出法打分，高分在前。 */
export function rankPlays(source: GameView): { hand: Hand; score: number }[] {
  // 张数被隐藏时按中等手牌估计。
  const view = { ...source, counts: source.counts.map((count) => (count < 0 ? 7 : count)) };
  const { cards, last, rules } = view;
  const me = view.seat!;
  const previous = last ? detectHand(last.cards) : null;
  const options = legalHands(cards, previous, rules.range, view.opened ? null : DIAMOND_4);
  if (options.length === 0) return [];

  const plan = planHand(cards, rules.range, unseenCards(view));
  const now = plan.cost(cards);
  const active = SEATS.filter((seat) => seat !== me && view.counts[seat] > 0);
  const enemies = active.filter((seat) => relation(view, seat) !== 'mate');
  const enemyMin = Math.min(13, ...enemies.map((seat) => view.counts[seat]));
  const urgency = enemyMin <= 1 ? 1 : enemyMin <= 3 ? 0.6 : enemyMin <= 5 ? 0.25 : 0;
  let next = nextSeat(me);
  while (view.counts[next] === 0) next = nextSeat(next);

  return options
    .map((hand) => {
      const rest = cards.filter((card) => !hand.cards.includes(card));
      if (rest.length === 0) return { hand, score: 100 };
      const win = plan.controlOf(hand);
      let score = now - plan.cost(rest);

      if (last) {
        score += win * (0.32 + urgency * 0.7);
        if (relation(view, last.seat) === 'mate') score -= 0.75 + (view.counts[last.seat] <= 2 ? 0.6 : 0);
      } else {
        // 领出：先甩弱牌和长牌，大牌留着收回牌权。
        score += (1 - win) * 0.25 + hand.cards.length * 0.05;
        if (rest.length <= 5) score += win * 0.5;
        const size = hand.cards.length;
        for (const seat of enemies) {
          if (view.counts[seat] === size) score -= (1 - win) * (size === 1 ? 1.4 : 0.5);
          else if (view.counts[seat] < size) score += 0.15;
        }
        if (relation(view, next) === 'mate' && view.counts[next] === size) score += (1 - win) * 0.9;
      }
      // 身份牌别太早暴露，除非能顺势拿下。
      if (hand.cards.some(isIdentityCard) && rest.length > 6 && urgency === 0) score -= 0.12;
      return { hand, score };
    })
    .sort((a, b) => b.score - a.score || a.hand.power - b.hand.power);
}
