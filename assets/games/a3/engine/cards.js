// A3 · packages/core/src/cards.ts
const RANKS = ["4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A", "2", "3"];
const SUITS = ["D", "C", "H", "S"];
const SUIT_SYMBOLS = ["♦", "♣", "♥", "♠"];
const RANK_2 = 11;
const RANK_3 = 12;
const RANK_A = 10;
const rankOf = (card) => card >> 2;
const suitOf = (card) => card & 3;
const rankName = (card) => RANKS[card >> 2];
const isRed = (card) => (card & 3) === 0 || (card & 3) === 2;
function makeCard(suit, rank) {
  return RANKS.indexOf(rank) * 4 + SUITS.indexOf(suit);
}
const DIAMOND_4 = makeCard("D", "4");
const SPADE_3 = makeCard("S", "3");
const SPADE_A = makeCard("S", "A");
const isIdentityCard = (card) => card === SPADE_3 || card === SPADE_A;
function cardLabel(card) {
  return `${SUIT_SYMBOLS[card & 3]}${RANKS[card >> 2]}`;
}
function straightValue(rank) {
  if (rank === RANK_3) return 1;
  if (rank === RANK_2) return 0;
  return rank + 2;
}
const sortDesc = (cards) => [...cards].sort((a, b) => b - a);
const sortBySuit = (cards) => [...cards].sort((a, b) => suitOf(b) - suitOf(a) || b - a);
function deal(randomInt) {
  const deck = Array.from({ length: 52 }, (_, i) => i);
  for (let i = deck.length - 1; i > 0; i -= 1) {
    const j = randomInt(i + 1);
    [deck[i], deck[j]] = [deck[j], deck[i]];
  }
  return [0, 1, 2, 3].map((seat) => sortDesc(deck.slice(seat * 13, seat * 13 + 13)));
}
function seededRandomInt(seed) {
  let state = seed >>> 0;
  return (max) => {
    state = state + 1831565813 >>> 0;
    let t = state;
    t = Math.imul(t ^ t >>> 15, t | 1);
    t ^= t + Math.imul(t ^ t >>> 7, t | 61);
    return Math.floor(((t ^ t >>> 14) >>> 0) / 4294967296 * max);
  };
}
export {
  DIAMOND_4,
  RANKS,
  RANK_2,
  RANK_3,
  RANK_A,
  SPADE_3,
  SPADE_A,
  SUITS,
  SUIT_SYMBOLS,
  cardLabel,
  deal,
  isIdentityCard,
  isRed,
  makeCard,
  rankName,
  rankOf,
  seededRandomInt,
  sortBySuit,
  sortDesc,
  straightValue,
  suitOf
};
