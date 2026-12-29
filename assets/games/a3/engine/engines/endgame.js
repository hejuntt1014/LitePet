// A3 · packages/core/src/engines/endgame.ts
import { enumerateHands } from "../hands.js";
const SIZES = [5, 3, 2, 1];
const OVER_BUDGET = Symbol("over budget");
function duel(mine, theirs, range, budget) {
  const sides = [mine, theirs];
  const maskOf = (cards, side) => cards.reduce((mask, card) => mask | 1 << sides[side].indexOf(card), 0);
  const options = sides.map((cards, side) => {
    const bySize = Array.from({ length: 6 }, () => []);
    for (const hand of enumerateHands(cards, range)) {
      bySize[hand.cards.length].push({ mask: maskOf(hand.cards, side), power: hand.power });
    }
    return bySize.map((list) => list.sort((a, b) => a.power - b.power));
  });
  const known = new Map();
  function wins(side, own2, foe2, size, power, asked) {
    const key = ((((asked ? 8 : 0) + size) * 8192 + power) * 2 + side) * 2 ** 26 + own2 * 8192 + foe2;
    let result = known.get(key);
    if (result === void 0) {
      if (--budget < 0) throw OVER_BUDGET;
      result = search(side, own2, foe2, size, power, asked);
      known.set(key, result);
    }
    return result;
  }
  function search(side, own2, foe2, size, power, asked) {
    let playable = false;
    for (const count of SIZES) {
      if (size && count !== size) continue;
      for (const option of options[side][count]) {
        if (size && option.power <= power || (own2 & option.mask) !== option.mask) continue;
        playable = true;
        if (winsAfter(side, own2 ^ option.mask, foe2, count, option.power)) return true;
      }
    }
    if (!size || playable && (own2 & own2 - 1) === 0) return false;
    return winsByPassing(side, own2, foe2, size, power, asked);
  }
  const winsAfter = (side, left, foe2, size, power) => left === 0 || !wins(1 - side, foe2, left, size, power, false);
  const winsByPassing = (side, own2, foe2, size, power, asked) => !(asked ? wins(1 - side, foe2, own2, size, power, false) : wins(1 - side, foe2, own2, 0, 0, false));
  const [own, foe] = sides.map((cards) => (1 << cards.length) - 1);
  return {
    /** 走这一手之后能赢吗？ */
    after: (move, table) => move ? winsAfter(0, own ^ maskOf(move.cards, 0), foe, move.cards.length, move.power) : winsByPassing(0, own, foe, table.hand.cards.length, table.hand.power, table.ownerOut),
    /** 随便怎么走，总有一手能赢吗？ */
    now: (table) => wins(0, own, foe, table?.hand.cards.length ?? 0, table?.hand.power ?? 0, table?.ownerOut ?? false)
  };
}
function within(work, otherwise) {
  try {
    return work();
  } catch (error) {
    if (error === OVER_BUDGET) return otherwise;
    throw error;
  }
}
function winningMoves(moves, mine, theirs, table, range, budget = 2e4) {
  const { after } = duel(mine, theirs, range, budget);
  return moves.toReversed().filter((move) => within(() => after(move, table), false));
}
function winsDuel(mine, theirs, table, range, budget) {
  return within(() => duel(mine, theirs, range, budget).now(table), null);
}
export {
  winningMoves,
  winsDuel
};
