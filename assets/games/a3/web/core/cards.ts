/**
 * 一张牌用 0–51 的整数表示：card = rank * 4 + suit。
 *
 * rank 按「牌力」从小到大排（4 最小，3 最大），suit 按 ♦♣♥♠ 从小到大排，
 * 所以两张单牌比大小就是比整数大小，牌局、存档、回放和电脑都共用这一种表示。
 */
export type Card = number;

export const RANKS = ['4', '5', '6', '7', '8', '9', '10', 'J', 'Q', 'K', 'A', '2', '3'] as const;
export const SUITS = ['D', 'C', 'H', 'S'] as const;
export const SUIT_SYMBOLS = ['♦', '♣', '♥', '♠'] as const;

export type RankName = (typeof RANKS)[number];
export type SuitName = (typeof SUITS)[number];

export const RANK_2 = 11;
export const RANK_3 = 12;
export const RANK_A = 10;

export const rankOf = (card: Card): number => card >> 2;
export const suitOf = (card: Card): number => card & 3;
export const rankName = (card: Card): RankName => RANKS[card >> 2];
export const isRed = (card: Card): boolean => (card & 3) === 0 || (card & 3) === 2;

export function makeCard(suit: SuitName, rank: RankName): Card {
  return RANKS.indexOf(rank) * 4 + SUITS.indexOf(suit);
}

/** 首攻必须带出的牌。 */
export const DIAMOND_4 = makeCard('D', '4');
/** 两张身份牌：同时持有即为独食。 */
export const SPADE_3 = makeCard('S', '3');
export const SPADE_A = makeCard('S', 'A');

export const isIdentityCard = (card: Card): boolean => card === SPADE_3 || card === SPADE_A;

export function cardLabel(card: Card): string {
  return `${SUIT_SYMBOLS[card & 3]}${RANKS[card >> 2]}`;
}

/** 顺子里 3 当小牌、A 最大、2 不能出现（返回 0）。 */
export function straightValue(rank: number): number {
  if (rank === RANK_3) return 1;
  if (rank === RANK_2) return 0;
  return rank + 2;
}

export const sortDesc = (cards: readonly Card[]): Card[] => [...cards].sort((a, b) => b - a);

/** 按花色分组展示：黑桃在前，同花色内从大到小。 */
export const sortBySuit = (cards: readonly Card[]): Card[] =>
  [...cards].sort((a, b) => suitOf(b) - suitOf(a) || b - a);

export type RandomInt = (maxExclusive: number) => number;

/** 发牌和回放可使用同一个随机源。 */
export function deal(randomInt: RandomInt): Card[][] {
  const deck = Array.from({ length: 52 }, (_, i) => i);
  for (let i = deck.length - 1; i > 0; i -= 1) {
    const j = randomInt(i + 1);
    [deck[i], deck[j]] = [deck[j], deck[i]];
  }
  return [0, 1, 2, 3].map((seat) => sortDesc(deck.slice(seat * 13, seat * 13 + 13)));
}

/** mulberry32：离线牌局与模型试打使用可复现的随机数。 */
export function seededRandomInt(seed: number): RandomInt {
  let state = seed >>> 0;
  return (max) => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return Math.floor((((t ^ (t >>> 14)) >>> 0) / 4294967296) * max);
  };
}
