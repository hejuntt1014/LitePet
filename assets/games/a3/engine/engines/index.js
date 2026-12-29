// A3 · packages/core/src/engines/index.ts
import { DIAMOND_4, SPADE_3, SPADE_A, rankOf } from "../cards.js";
import { SEATS, canDeclare } from "../game.js";
import { detectHand, legalHands } from "../hands.js";
import { ultraDeclare, ultraPlay } from "./ultra.js";
function greedy(view) {
  const { cards, last, rules } = view;
  if (!view.opened) {
    const pair = cards.find((card) => card !== DIAMOND_4 && rankOf(card) === rankOf(DIAMOND_4));
    return { type: "play", cards: pair === void 0 ? [DIAMOND_4] : [DIAMOND_4, pair] };
  }
  const options = legalHands(cards, last ? detectHand(last.cards) : null, rules.range, null);
  if (options.length === 0) return { type: "pass" };
  if (!last) {
    const whole = cards.length === 2 ? options.find((hand) => hand.cards.length === 2) : void 0;
    return { type: "play", cards: whole?.cards ?? [Math.min(...cards)] };
  }
  const mine = view.teams[view.seat];
  if (mine !== "solo" && view.teams[last.seat] === mine) return { type: "pass" };
  return { type: "play", cards: options.reduce((a, b) => b.power < a.power ? b : a).cards };
}
const TYPE_CODE = {
  single: 1,
  pair: 2,
  triple: 3,
  straight: 4,
  flush: 5,
  full_house: 6,
  four_one: 7,
  straight_flush: 8
};
function ultra(state, seat, mayDeclare = canDeclare(state, seat)) {
  const playedBy = (card) => state.log.find(({ action }) => action.type === "play" && action.cards.includes(card))?.seat ?? null;
  const input = {
    seat,
    hands: state.hands,
    last: state.last && { cards: state.last.cards, type: TYPE_CODE[state.last.hand], seat: state.last.seat },
    solo: SEATS.find((s) => state.teams[s] === "solo") ?? null,
    spade3By: playedBy(SPADE_3),
    spadeABy: playedBy(SPADE_A),
    range: state.rules.range
  };
  if (mayDeclare && ultraDeclare({ ...input, last: null })) return { type: "declare" };
  const cards = ultraPlay(input);
  return cards.length ? { type: "play", cards } : { type: "pass" };
}
export {
  greedy,
  ultra
};
