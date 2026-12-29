// A3 · apps/server/src/onnx/branch.ts
import { DIAMOND_4, SEATS, SPADE_3, SPADE_A, enumerateHands, scoreGame, winsDuel } from "./core.js";
import { observedTeams } from "./snapshot.js";
const DUEL_BUDGET = 1500;
function makeWorld(s, others) {
  const hands = [s.cards, ...others];
  const holder = (card) => hands.findIndex((cards, seat) => cards.includes(card) || s.played[seat].includes(card));
  return { hands, options: hands.map((cards) => enumerateHands(cards, s.rules.range)), spade3: holder(SPADE_3), spadeA: holder(SPADE_A) };
}
class Branch {
  turn;
  /** 打完了才有：四家得分，底分按 1 算。 */
  scores = null;
  rules;
  world;
  teams;
  declarer;
  hands;
  played;
  moves;
  order;
  last;
  passes;
  first;
  shown3;
  shownA;
  constructor(s, world, turn = 0, declarer = s.declarer) {
    const { spade3, spadeA } = world;
    const solo = declarer ?? (spade3 === spadeA ? spade3 : null);
    this.turn = turn;
    this.rules = s.rules;
    this.world = world;
    this.teams = SEATS.map((seat) => solo !== null ? seat === solo ? "solo" : "opponent" : seat === spade3 || seat === spadeA ? "a3" : "opponent");
    this.declarer = declarer;
    this.hands = [...world.hands];
    this.played = [...s.played];
    this.moves = [...s.moves];
    this.order = [...s.order];
    this.last = s.last;
    this.passes = s.passes;
    this.first = s.first;
    this.shown3 = s.spade3By;
    this.shownA = s.spadeABy;
  }
  get cardsLeft() {
    return this.hands.reduce((total, cards) => total + cards.length, 0);
  }
  active(seat) {
    return !this.order.includes(seat);
  }
  after(seat) {
    let next = (seat + 1) % 4;
    while (!this.active(next)) next = (next + 1) % 4;
    return next;
  }
  /** 轮到的人能怎么走；null 表示不出。 */
  legal() {
    const { last } = this;
    const own = this.hands[this.turn];
    const found = this.world.options[this.turn].filter(
      ({ cards, power }) => (!last || cards.length === last.hand.cards.length && power > last.hand.power) && (!this.first || cards.includes(DIAMOND_4)) && cards.every((card) => own.includes(card))
    );
    if (last && !(own.length === 1 && found.length > 0)) found.push(null);
    return found;
  }
  play(hand) {
    const seat = this.turn;
    this.moves.push({ by: seat, hand });
    if (hand) {
      const { cards } = hand;
      this.hands[seat] = this.hands[seat].filter((card) => !cards.includes(card));
      this.played[seat] = [...this.played[seat], ...cards];
      if (cards.includes(SPADE_3)) this.shown3 = seat;
      if (cards.includes(SPADE_A)) this.shownA = seat;
      this.last = { by: seat, hand };
      this.passes = 0;
      this.first = false;
      if (this.hands[seat].length === 0) {
        this.order.push(seat);
        if (this.isOver()) return this.finish(SEATS.filter((s) => this.active(s)).sort((a, b) => this.hands[a].length - this.hands[b].length));
      }
    } else {
      this.passes += 1;
      const leader = this.last.by;
      if (this.passes >= SEATS.filter((s) => this.active(s) && s !== leader).length) {
        this.turn = this.active(leader) ? leader : this.after(leader);
        this.last = null;
        this.passes = 0;
        return;
      }
    }
    this.turn = this.after(seat);
  }
  isOver() {
    if (this.declarer !== null || this.order.length >= 3) return true;
    return this.teams.some((team) => SEATS.every((seat) => this.teams[seat] !== team || !this.active(seat)));
  }
  finish(rest) {
    this.order.push(...rest);
    this.scores = scoreGame({ teams: this.teams, order: this.order, declarer: this.declarer, stakes: 1 });
  }
  /** 只剩两家时直接算出谁先走完，不用再试打。 */
  settle() {
    if (this.scores || this.order.length !== 2) return;
    const { last, turn } = this;
    const foe = this.after(turn);
    const wins = winsDuel(this.hands[turn], this.hands[foe], last && { hand: last.hand, ownerOut: !this.active(last.by) && this.passes === 0 }, this.rules.range, DUEL_BUDGET);
    if (wins !== null) this.finish(wins ? [turn, foe] : [foe, turn]);
  }
  /** seat 这一家此刻能看到的局面。 */
  view(seat) {
    const rel = (other) => (other - seat + 4) % 4;
    const maybe = (other) => other === null ? null : rel(other);
    const around = (list) => SEATS.map((i) => list[(seat + i) % 4]);
    const hands = around(this.hands);
    const [declarer, spade3By, spadeABy] = [this.declarer, this.shown3, this.shownA].map(maybe);
    return {
      cards: hands[0],
      rules: this.rules,
      declaring: false,
      mayDeclare: false,
      first: this.first,
      last: this.last && { by: rel(this.last.by), hand: this.last.hand },
      moves: this.moves.map(({ by, hand }) => ({ by: rel(by), hand })),
      played: around(this.played),
      counts: hands.map((cards) => cards.length),
      finished: around(SEATS.map((other) => !this.active(other))),
      finishedCount: this.order.length,
      order: this.order.map(rel),
      passes: this.passes,
      myTeam: this.teams[seat],
      observed: observedTeams(declarer, spade3By, spadeABy),
      declarer,
      spade3By,
      spadeABy,
      unseen: hands.slice(1).flat()
    };
  }
  /**
   * 从谁那边估输赢：平常是正在思考的那一家（0）。估值网络只认手里还有牌的人，自己走完了就换还在打的队友，
   * 同队得分一样。整队都走完牌局就结束了，所以总找得到。
   */
  get judge() {
    return SEATS.find((seat) => this.active(seat) && this.teams[seat] === this.teams[0]);
  }
  /** 给估值网络看的全部真相，座位相对 seat。 */
  truth(seat = 0) {
    const rel = (other) => (other - seat + 4) % 4;
    const around = (list) => SEATS.map((i) => list[(seat + i) % 4]);
    const { hands, teams, order, world } = this;
    return { hands: around(hands), teams: around(teams), order: order.map(rel), spade3: rel(world.spade3), spadeA: rel(world.spadeA) };
  }
}
export {
  Branch,
  makeWorld
};
