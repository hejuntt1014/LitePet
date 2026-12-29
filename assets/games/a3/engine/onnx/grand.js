// A3 · apps/server/src/onnx/grand.ts
import { declaration, encode } from "./grand-encoding.js";
import { criticFeeds } from "./rnad.js";
import { HAND_TYPE_INDEX, bit, primaryCard } from "./snapshot.js";
const shown = (hand) => hand && { cards: hand.cards.map(bit), type: HAND_TYPE_INDEX[hand.type], primary: bit(primaryCard(hand)), size: hand.cards.length };
const variant = (rules) => (rules.declareNeedsBoth ? 1 : 0) | (rules.range.start === "4" ? 2 : 0) | (rules.range.end === "K" ? 4 : 0);
function viewOf(s) {
  const history = [];
  const left = [13, 13, 13, 13];
  let [passes, free, leader] = [0, true, -1];
  s.moves.forEach(({ by, hand }, i) => {
    history.push({ actor: by, hand: shown(hand), free, first: i === 0, passes });
    if (hand) {
      left[by] -= hand.cards.length;
      [passes, free, leader] = [0, false, by];
      return;
    }
    passes += 1;
    const playing = left.filter((count) => count > 0).length;
    free = passes >= (left[leader] > 0 ? playing - 1 : playing);
    if (free) passes = 0;
  });
  return {
    self: 0,
    hand: s.cards.map(bit),
    played: s.played.map((cards) => cards.map(bit)),
    remaining: s.counts,
    top: s.last && shown(s.last.hand),
    leader: s.last ? s.last.by : -1,
    first: s.first,
    passes: s.passes,
    declarer: s.declarer ?? -1,
    variant: variant(s.rules),
    history
  };
}
const tensor = (TensorType, { type, data, dims }) => new TensorType(type, data, dims);
const STATE = { actor_cards: [16, 52], actor_global: [104], hist_meta: [-1, 7], hist_cards: [-1] };
const MASKS = { id_valid_mask: [16], seat_active_mask: [3] };
function stack(TensorType, rows, shapes, blank = 0) {
  return Object.fromEntries(
    Object.entries(shapes).map(([name, shape]) => {
      const parts = rows.map((row) => row[name]);
      const size = Math.max(...parts.map(({ data: data2 }) => data2.length));
      const data = new parts[0].data.constructor(rows.length * size);
      if (blank) data.fill(blank);
      parts.forEach((part, i) => data.set(part.data, i * size));
      const unit = shape.reduce((a, b) => b < 0 ? a : a * b, 1);
      const dims = [rows.length, ...shape.map((n) => n < 0 ? size / unit : n)];
      return [name, tensor(TensorType, { type: parts[0].type, data, dims })];
    })
  );
}
function grandFeeds(TensorType, s, moves) {
  return Object.fromEntries(Object.entries(encode(viewOf(s), moves.map(shown))).map(([name, input]) => [name, tensor(TensorType, input)]));
}
function grandBatchFeeds(TensorType, rows) {
  const width = Math.max(...rows.map(({ moves }) => moves.length));
  const encoded = rows.map(({ s, moves }) => encode(viewOf(s), moves.map(shown)));
  const valid = new Uint8Array(rows.length * width);
  rows.forEach(({ moves }, i) => valid.fill(1, i * width, i * width + moves.length));
  const feeds = {
    ...stack(TensorType, encoded, { ...STATE, ...MASKS }),
    // 空着的牌位记 52
    ...stack(TensorType, encoded, { action_cards: [-1, 5] }, 52),
    ...stack(TensorType, encoded, { action_meta: [-1, 34] }),
    action_valid: new TensorType("uint8", valid, [rows.length, width])
  };
  return { feeds, width };
}
function grandCriticFeeds(TensorType, rows) {
  const { oracle_extra_cards, oracle_extra_global } = criticFeeds(TensorType, rows);
  const encoded = rows.map(({ s }) => {
    const card = s.first ? 0 : bit(s.cards[0]);
    return encode(viewOf(s), [{ cards: [card], type: 0, primary: card, size: 1 }], false);
  });
  return { ...stack(TensorType, encoded, STATE), oracle_extra_cards, oracle_extra_global };
}
function grandDeclareFeeds(TensorType, s, position) {
  return { hand_feat: new TensorType("float32", declaration(s.cards.map(bit), variant(s.rules), position), [1, 80]) };
}
export {
  grandBatchFeeds,
  grandCriticFeeds,
  grandDeclareFeeds,
  grandFeeds
};
