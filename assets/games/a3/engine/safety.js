// A3 · packages/core/src/safety.ts
import { canDeclare, canPass, legalPlays } from "./game.js";
function fallbackAction(state, seat) {
  if (canPass(state, seat)) return { type: "pass" };
  return { type: "play", cards: legalPlays(state, seat)[0].cards };
}
function safeAction(state, seat, proposed) {
  if (proposed.type === "declare" && canDeclare(state, seat)) return proposed;
  if (proposed.type === "pass" && canPass(state, seat)) return proposed;
  if (proposed.type === "play") {
    const key = [...proposed.cards].sort((a, b) => a - b).join();
    if (legalPlays(state, seat).some((hand) => [...hand.cards].sort((a, b) => a - b).join() === key)) return proposed;
  }
  return fallbackAction(state, seat);
}
export {
  fallbackAction,
  safeAction
};
