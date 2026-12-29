// A3 · apps/server/src/onnx/grand-encoding.ts
const schema = "a3-v6-104-34-v1";
function mask(ids) {
  let m = 0n;
  for (const id of ids) {
    if (!Number.isInteger(id) || id < 0 || id >= 52 || m & 1n << BigInt(id)) throw Error("Invalid or duplicate card");
    m |= 1n << BigInt(id);
  }
  return m;
}
function present(m, id) {
  return (m & 1n << BigInt(id)) !== 0n;
}
const scores = Array.from({ length: 52 }, (_, i) => i % 13 * 4 + Math.floor(i / 13));
const rankMask = Array.from({ length: 13 }, (_, i) => mask([i, i + 13, i + 26, i + 39]));
const suitMask = Array.from({ length: 4 }, (_, i) => 8191n << BigInt(i * 13));
const sv = [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 0, 1];
function count(m) {
  let n = 0;
  while (m) {
    m &= m - 1n;
    n++;
  }
  return n;
}
function highest(m) {
  for (let v = 51; v >= 0; v--) {
    const id = v % 4 * 13 + Math.floor(v / 4);
    if (present(m, id)) return id;
  }
  return -1;
}
function straight(m, variant) {
  const lo = variant & 2 ? 2 : 1, hi = variant & 4 ? 11 : 12;
  for (let start = hi - 4; start >= lo; start--) {
    let ok = true;
    for (let j = 0; j < 5; j++) if (!(m & rankMask[sv.indexOf(start + j)])) {
      ok = false;
      break;
    }
    if (ok) return start + 4;
  }
  return 0;
}
function estimate(hand, v) {
  if (!hand) return [0, 0, 0, 0, 0];
  const counts = rankMask.map((r) => count(r & hand)), by = (c) => counts.filter((x) => x === c).length;
  const s = by(1), p = by(2), t = by(3), q = by(4);
  const str = !!straight(hand, v);
  const flush = suitMask.some((m) => {
    const held = hand & m, n = count(held);
    return n > 5 || n === 5 && (!straight(held, 0) || !!straight(held, v));
  });
  const house = t > 0 && (p > 0 || t >= 2) || q > 0 && count(hand) >= 5;
  const sf = str && flush && suitMask.some((m) => straight(hand & m, v));
  let turns = s + p + t + q - Math.min(q, s) - Math.min(t, p);
  if ((str || flush) && turns >= 4) turns -= 2;
  return [s, p, t, +str + +flush + +house + +sf, Math.max(1, turns)];
}
function unbeatable(h, u, v) {
  if (!u) return true;
  const r = h.primary % 13, s = Math.floor(h.primary / 13);
  if (h.type === 0) return scores[h.primary] > scores[highest(u)];
  const high = (n) => rankMask.some((m, i) => i > r && count(m & u) >= n);
  if (h.type === 1) return !high(2) && !(count(rankMask[r] & u) >= 2 && highest(rankMask[r] & u) >= 13 * (s + 1));
  if (h.type === 2) return !high(3);
  if (count(u) < 5) return true;
  const higherSF = suitMask.some((m, i) => {
    const top = straight(m & u, v);
    return top > 0 && (h.type !== 7 || top > sv[r] || top === sv[r] && i > s);
  });
  if (h.type === 7) return !higherSF;
  if (h.type === 6) return !higherSF && !high(4);
  if (h.type === 5) return !higherSF && !high(3) && !rankMask.some((m) => count(m & u) === 4);
  return false;
}
function partition(hand, variant) {
  const full = (1 << hand.length) - 1, control = 1 << hand.indexOf(highest(mask(hand)));
  const groups = hand.map(() => []);
  const memo = new Int16Array(full + 1).fill(-1);
  memo[0] = 0;
  const bit = (i) => 31 - Math.clz32(i & -i);
  const enumerate = (start, bits, n, deck) => {
    if (n === 1 || (n === 2 || n === 3) && rankMask.some((m) => (deck & m) === deck)) groups[bit(bits)].push(bits);
    if (n === 5) {
      const rc = rankMask.map((m) => count(m & deck));
      if (rc.includes(4) || rc.includes(3) && rc.includes(2) || straight(deck, variant) || !straight(deck, 0) && suitMask.some((m) => (m & deck) === deck))
        groups[bit(bits)].push(bits);
      return;
    }
    for (let j = start; j < hand.length; j++) enumerate(j + 1, bits | 1 << j, n + 1, deck | 1n << BigInt(hand[j]));
  };
  enumerate(0, 0, 0, 0n);
  const solve = (bits) => {
    if (memo[bits] >= 0) return memo[bits];
    let best = 32767;
    for (const g of groups[bit(bits)]) if ((bits & g) === g)
      best = Math.min(best, 16 + Number((g & g - 1) === 0) + solve(bits ^ g));
    return memo[bits] = best;
  };
  const before = solve(full) >> 4;
  return (cards) => {
    let used = 0;
    for (const id of cards) {
      const i = hand.indexOf(id);
      if (i < 0) throw Error("Move outside hand");
      used |= 1 << i;
    }
    const remain = full ^ used, best = solve(remain), after = best >> 4, spend = !!(used & control);
    const keep = spend || !remain ? after : 1 + (solve(remain & ~control) >> 4);
    return [before, after, Number(!!used) + after - before, best & 15, keep, Number(spend)];
  };
}
function declaration(hand, variant, position) {
  if (hand.length !== 13 || !Number.isInteger(position) || position < 0 || position > 3 || !Number.isInteger(variant) || variant < 0 || variant > 7) throw Error("Expected initial hand, variant and seat");
  const h = mask(hand), f = new Float32Array(80);
  for (const card of hand) {
    f[card] = 1;
    f[59 + card % 13] += 0.25;
    f[72 + Math.floor(card / 13)] += 1 / 13;
  }
  f.set([
    +!!(variant & 2),
    +!!(variant & 4),
    variant & 1,
    +present(h, 0),
    +present(h, 51),
    +present(h, 49),
    +(present(h, 51) && present(h, 49))
  ], 52);
  f[76 + position] = 1;
  return f;
}
function evidence(history) {
  const remaining = [13, 13, 13, 13], finished = [], singleLimits = [52, 52, 52, 52];
  let single = 52;
  for (const e of history) {
    if (e.hand) {
      remaining[e.actor] -= e.hand.size;
      if (!remaining[e.actor]) finished.push(e.actor);
      single = e.hand.size === 1 ? scores[e.hand.primary] : 52;
    } else if (remaining[e.actor] === 1) singleLimits[e.actor] = Math.min(singleLimits[e.actor], single);
  }
  return { remaining, finished, singleLimits };
}
function encode(view, actions, dp = true) {
  const { self, hand, variant: v, history, remaining, top, first, passes, declarer } = view;
  if (!actions.length || !Number.isInteger(v) || v < 0 || v > 7 || !Number.isInteger(self) || self < 0 || self > 3 || remaining.length !== 4 || view.played.length !== 4 || remaining[self] !== hand.length || !hand.length || hand.length > 13) throw Error("Invalid public view");
  if (remaining.some((n, s) => !Number.isInteger(n) || n < 0 || n + view.played[s].length !== 13))
    throw Error("Invalid individual hand counts");
  const order = [0, 1, 2, 3].map((i) => (i + self) % 4);
  const rel = (seat) => (seat - self + 4) % 4;
  const h = mask(hand), played = order.map((i) => mask(view.played[i])), initial = h | played[0];
  const all = played.reduce((x, y) => x | y, 0n), u = (1n << 52n) - 1n & ~(h | all);
  if (count(initial) !== 13 || count(u) !== order.slice(1).reduce((sum, s) => sum + remaining[s], 0)) throw Error("Card counts inconsistent");
  const ac = new Uint8Array(16 * 52), g = new Float32Array(104);
  const plane = (i, m) => {
    for (let c = 0; c < 52; c++) if (present(m, c)) ac[i * 52 + c] = 1;
  };
  plane(0, h);
  plane(1, initial);
  played.forEach((m, i) => plane(2 + i, m));
  plane(6, u);
  if (top) {
    plane(7, mask(top.cards));
    g[20 + rel(view.leader)] = 1;
  }
  const last = history.slice().reverse().find((e) => e.hand);
  if (last?.hand) {
    plane(8, mask(last.hand.cards));
    g[24 + rel(last.actor)] = 1;
  }
  const hi = highest(u), pairs = rankMask.map((m) => count(m & u) >= 2);
  for (let c = 0; c < 52; c++) {
    const r = c % 13, s = Math.floor(c / 13), rm = rankMask[r], sm2 = suitMask[s];
    const mine = count(h & rm), unknown = count(u & rm);
    ac[9 * 52 + c] = +(present(h, c) && (hi < 0 || scores[c] > scores[hi]));
    ac[10 * 52 + c] = +(present(h, c) && mine >= 2 && (r > pairs.lastIndexOf(true) || r === pairs.lastIndexOf(true) && highest(h & rm) > highest(u & rm)));
    ac[11 * 52 + c] = +(sv[r] >= (v & 2 ? 2 : 1) && sv[r] <= (v & 4 ? 11 : 12));
    ac[12 * 52 + c] = mine;
    ac[13 * 52 + c] = unknown;
    ac[14 * 52 + c] = count(h & sm2);
    ac[15 * 52 + c] = count(u & sm2);
  }
  order.forEach((s, i) => {
    const n = remaining[s];
    g[i] = n / 13;
    g.set([+(n === 1), +(n > 0 && n <= 2), +(n > 0 && n <= 5), +(n === 0)], 4 + 4 * i);
  });
  g[28 + (top?.type ?? 8)] = 1;
  if (top) {
    g[37 + [1, 2, 3, 5].indexOf(top.size)] = 1;
    g[41 + top.primary % 13] = 1;
    g[54 + Math.floor(top.primary / 13)] = 1;
  }
  g.set([
    0,
    +first,
    +(!top && !first),
    +(!!top && hand.length !== 1),
    +(!!top && hand.length === 1),
    +(passes === 1),
    +(passes === 2),
    +(passes >= 3),
    +present(initial, 51),
    +present(initial, 49)
  ], 58);
  const r3 = played.findIndex((m) => present(m, 51)), ra = played.findIndex((m) => present(m, 49));
  g[69 + r3] = 1;
  g[74 + ra] = 1;
  if (declarer >= 0) {
    g[78] = 1;
    g[80 + rel(declarer)] = 1;
    g[87] = 1;
  } else {
    g[79] = 1;
    if (g[66] && g[67]) g[85] = 1;
    else if (g[66] || g[67]) g[84] = 1;
    else if (r3 >= 0 && ra >= 0) g[r3 === ra ? 86 : 84] = 1;
  }
  g.set([+!!(v & 2), +!!(v & 4), v & 1], 88);
  g[91 + remaining.filter((n) => !n).length] = 1;
  const events = history.slice(-96), L = Math.max(1, events.length);
  g[95] = events.length / 96;
  const observed = evidence(history);
  const finished = view.finished ?? observed.finished, bounds = view.singleLimits ?? observed.singleLimits;
  if ((!view.finished || !view.singleLimits) && observed.remaining.some((n, s) => n !== remaining[s]))
    throw Error("Truncated history needs public finish order and single-card bounds");
  if (finished.length !== remaining.filter((n) => !n).length || new Set(finished).size !== finished.length || finished.some((s) => !Number.isInteger(s) || s < 0 || s >= 4 || remaining[s] !== 0) || bounds.length !== 4 || bounds.some((x) => !Number.isInteger(x) || x < 0 || x > 52)) throw Error("Invalid public evidence");
  finished.forEach((seat, index) => {
    g[96 + rel(seat)] = (4 - index) / 4;
  });
  const limits = order.map((s) => remaining[s] === 1 ? bounds[s] : 52);
  limits.forEach((limit, r) => {
    g[100 + r] = (52 - limit) / 52;
  });
  const hm = new Uint8Array(L * 7), hc = new BigInt64Array(L);
  events.forEach((e, i) => {
    const m = e.hand ? mask(e.hand.cards) : 0n;
    const flags = +e.free + 2 * +e.first + 4 * +present(m, 51) + 8 * +present(m, 49) + 32 * Math.min(e.passes, 3);
    hm.set([
      1,
      rel(e.actor),
      e.hand?.type ?? 8,
      e.hand ? e.hand.primary % 13 : 13,
      e.hand ? Math.floor(e.hand.primary / 13) : 4,
      e.hand ? [0, 1, 2, 3, 5].indexOf(e.hand.size) : 0,
      flags
    ], i * 7);
    hc[i] = m;
  });
  const im = new Uint8Array(16), sm = new Uint8Array(3);
  const possible = (i, revealed, had) => revealed >= 0 ? revealed === i : v & 1 && declarer >= 0 ? i === rel(declarer) : had ? i === 0 : i > 0 && remaining[order[i]] > 0;
  const limited = [1, 2, 3].filter((r) => limits[r] < 52);
  const capacityLeft = limits.map((limit) => scores.filter((score, id) => id !== 49 && id !== 51 && score < limit && present(u, id)).length);
  for (let x = 0; x < 4; x++) for (let y = 0; y < 4; y++) {
    const capacity = x !== y || remaining[order[x]] >= Number(r3 < 0) + Number(ra < 0);
    const keys = (r3 >= 0 || scores[51] < limits[x]) && (ra >= 0 || scores[49] < limits[y]);
    const fits = limited.every((i) => limited.filter((j) => limits[j] <= limits[i] && !(r3 < 0 && x === j) && !(ra < 0 && y === j)).length <= capacityLeft[i]);
    im[4 * x + y] = +(possible(x, r3, g[66]) && possible(y, ra, g[67]) && capacity && keys && fits);
  }
  for (let i = 0; i < 3; i++) sm[i] = +(remaining[order[i + 1]] > 0);
  if (!im.some(Boolean)) throw Error("Empty identity mask");
  const K = actions.length, cards = new Uint8Array(K * 5).fill(52), meta = new Float32Array(K * 34);
  const split = dp ? partition(hand, v) : null;
  const before = estimate(h, v)[4];
  actions.forEach((a, i) => {
    const j = i * 34, ids = a ? a.cards.slice().sort((x, y) => x - y) : [], m = mask(ids), after = h & ~m, n = count(after);
    if (a && (![1, 2, 3, 5].includes(a.size) || a.size !== ids.length || !ids.includes(a.primary) || a.type < 0 || a.type > 7 || (m & h) !== m || first && !present(m, 0))) throw Error("Invalid candidate hand");
    if (!a && !top) throw Error("Cannot pass on free lead");
    cards.set(ids, 5 * i);
    meta[j + (a?.type ?? 8)] = 1;
    meta[j + 10] = a ? a.primary % 13 / 12 : -0.1;
    meta[j + 11] = a ? Math.floor(a.primary / 13) / 3 : -0.1;
    const s3 = present(m, 51), sa = present(m, 49);
    const [s, p, t, fc, turns] = estimate(after, v);
    meta.set([
      ids.length / 5,
      +(!!a && unbeatable(a, u, v)),
      +present(m, 0),
      +s3,
      +sa,
      +(s3 && r3 < 0 || sa && ra < 0),
      +(n === 0),
      +(n === 1),
      +(n === 2),
      n / 13,
      s / 13,
      p / 6,
      t / 4,
      fc / 4,
      turns / 13,
      +(!!a && n > 0 && turns >= before)
    ], j + 12);
    if (split) meta.set(split(ids).map((x, k) => k === 5 ? x : x / 13), j + 28);
  });
  const u8 = (data, dims) => ({ data, dims, type: "uint8" });
  return {
    actor_cards: u8(ac, [1, 16, 52]),
    actor_global: { data: g, dims: [1, g.length], type: "float32" },
    hist_meta: u8(hm, [1, L, 7]),
    hist_cards: { data: hc, dims: [1, L], type: "int64" },
    id_valid_mask: u8(im, [1, 16]),
    seat_active_mask: u8(sm, [1, 3]),
    action_cards: u8(cards, [K, 5]),
    action_meta: { data: meta, dims: [K, 34], type: "float32" }
  };
}
export {
  declaration,
  encode,
  evidence,
  partition,
  schema
};
