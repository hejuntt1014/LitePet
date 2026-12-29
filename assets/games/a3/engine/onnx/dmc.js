// A3 · apps/server/src/onnx/dmc.ts
import { bit, setBits } from "./snapshot.js";
const DMC_SHAPE = {
  rl_v6: { history: 8, extended: false },
  rl_v9: { history: 16, extended: true }
};
const TEAMS = ["a3", "opponent", "solo", null];
function encodeState(s, { history, extended }) {
  const out = new Float32Array(394 + history * 57 + (extended ? 67 : 0));
  let o = 0;
  setBits(out, o, s.cards);
  o += 52;
  if (s.last) {
    setBits(out, o, s.last.hand.cards);
    out[o + 52 + s.last.by] = 1;
  }
  o += 56;
  const moves = s.moves.slice(-history);
  moves.forEach((move, i) => {
    out[o + i * 57 + move.by] = 1;
    out[o + i * 57 + 4] = 1;
    if (move.hand) setBits(out, o + i * 57 + 5, move.hand.cards);
  });
  o += history * 57;
  for (const cards of s.played) {
    setBits(out, o, cards);
    o += 52;
  }
  for (const count of s.counts) {
    out[o + count] = 1;
    o += 14;
  }
  s.observed.forEach((team, i) => {
    out[o + TEAMS.indexOf(i === 0 ? s.myTeam : team)] = 1;
    o += 4;
  });
  out[o++] = s.last ? 0 : 1;
  out[o++] = s.first ? 1 : 0;
  out[o++] = Math.min(s.passes, 3);
  out[o++] = s.finishedCount;
  out[o++] = s.myTeam === "solo" || s.observed.includes("solo") ? 1 : 0;
  out[o++] = s.declaring ? 1 : 0;
  if (!extended) return out;
  setBits(out, o, s.unseen);
  o += 52;
  out[o++] = s.cards.includes(51) ? 1 : 0;
  out[o++] = s.cards.includes(43) ? 1 : 0;
  out[o++] = s.spade3By === null ? 0 : 1;
  out[o++] = s.spadeABy === null ? 0 : 1;
  if (s.spade3By !== null) out[o + s.spade3By] = 1;
  if (s.spadeABy !== null) out[o + 4 + s.spadeABy] = 1;
  o += 8;
  out[o++] = s.rules.declareNeedsBoth ? 0 : 1;
  out[o++] = s.rules.range.start === "4" ? 1 : 0;
  out[o++] = s.rules.range.end === "A" ? 1 : 0;
  return out;
}
function dmcFeeds(TensorType, state, actions) {
  const width = state.length + 52;
  const rows = new Float32Array(actions.length * width);
  actions.forEach((action, i) => {
    rows.set(state, i * width);
    const at = i * width + state.length;
    if (action === "declare") rows.fill(1, at, at + 52);
    else if (action) for (const card of action.cards) rows[at + bit(card)] = 1;
  });
  return { obs_action: new TensorType("float32", rows, [actions.length, width]) };
}
export {
  DMC_SHAPE,
  dmcFeeds,
  encodeState
};
