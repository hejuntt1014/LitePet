import { detectHand, rankOf, straightValue, tidyHand, type Card, type StraightRange } from '@a3/core';

/** 理牌：把手里的牌分成几组摆开。只管自己屏幕上怎么摆，和规则、和别人都没关系。 */

/** 理在一起的一组；hue 是第几种底色，定了就不变，出掉别的组也不跟着换。 */
export interface Pile { cards: Card[]; hue: number }

/** 组里的先后：张数多的点数在前，顺子从大到小，和手牌一个方向。 */
function lineUp(cards: readonly Card[]): Card[] {
  const straight = detectHand(cards)?.type.startsWith('straight');
  const count = (card: Card) => (straight ? 0 : cards.filter((other) => rankOf(other) === rankOf(card)).length);
  const size = (card: Card) => (straight ? straightValue(rankOf(card)) : card);
  return [...cards].sort((a, b) => count(b) - count(a) || size(b) - size(a));
}

/** 张数多的组在前，一样多的大的在前。 */
function inOrder(kept: readonly Pile[], added: readonly (readonly Card[])[]): Pile[] {
  const power = (cards: readonly Card[]) => detectHand(cards)?.power ?? Math.max(...cards);
  const all = [...kept, ...added.map((cards) => ({ cards, hue: -1 }))]
    .map(({ cards, hue }) => ({ cards: lineUp(cards), hue }))
    .sort((a, b) => b.cards.length - a.cards.length || power(b.cards) - power(a.cards));
  // 新理的组从左到右用还空着的颜色
  const used = new Set(all.map(({ hue }) => hue));
  for (const pile of all) {
    if (pile.hue >= 0) continue;
    pile.hue = 0;
    while (used.has(pile.hue)) pile.hue += 1;
    used.add(pile.hue);
  }
  return all;
}

/** 点到这张牌时一起动的那些牌。 */
export const unitOf = (piles: readonly Pile[], card: Card): Card[] => piles.find((pile) => pile.cards.includes(card))?.cards ?? [card];

/**
 * 「理牌」按钮这时候按下去会怎样：选着牌就把它们归成一组，选着整整一组就拆开；
 * 没选牌就把散牌自动分好，自己理好的组不动；没有能分的了就全部还原。piles 是 null 表示按了没用。
 */
export function tidy(cards: readonly Card[], piles: readonly Pile[], selected: readonly Card[], range: StraightRange): { name: string; piles: Pile[] | null } {
  if (selected.length) {
    const whole = piles.some((pile) => pile.cards.length === selected.length && pile.cards.every((card) => selected.includes(card)));
    const left = piles.map((pile) => ({ ...pile, cards: pile.cards.filter((card) => !selected.includes(card)) })).filter((pile) => pile.cards.length > 1);
    if (whole) return { name: '拆开', piles: left };
    return { name: '理牌', piles: selected.length > 1 ? inOrder(left, [selected]) : null };
  }
  const loose = cards.filter((card) => unitOf(piles, card).length === 1);
  const found = tidyHand(loose, range).map((hand) => hand.cards).filter((hand) => hand.length > 1);
  if (found.length) return { name: '理牌', piles: inOrder(piles, found) };
  return piles.length ? { name: '还原', piles: [] } : { name: '理牌', piles: null };
}

/**
 * 一行牌。每个 unit 是一组或一张散牌：at 是第几张牌，t 是它在这一行的哪儿（最左 -1，最右 1）。
 * steps 是挨着叠的有几处，gaps 是组和组之间隔开的有几处，样式按这两个数算牌叠多紧、隔多开。
 */
export interface Row { units: { cards: Card[]; hue?: number; at: number; t: number }[]; steps: number; gaps: number }

/** 排成一行或两行：理好的组在前，散牌按原来的顺序跟在后面，散牌之间不隔开。一组不拆到两行里。 */
export function layOut(cards: readonly Card[], piles: readonly Pile[], two: boolean): Row[] {
  const units: { cards: Card[]; hue?: number }[] = [...piles, ...cards.filter((card) => unitOf(piles, card).length === 1).map((card) => ({ cards: [card] }))];
  // 第一行放到过半为止；多出来的比少掉的还多，就少放一组
  let split = units.length;
  if (two) {
    const half = cards.length / 2;
    let count = 0;
    split = 0;
    while (split < units.length && count < half) {
      const more = count + units[split]!.cards.length;
      if (split && more - half > half - count) break;
      count = more;
      split += 1;
    }
  }
  let at = 0;
  return [units.slice(0, split), units.slice(split)].filter((row) => row.length).map((row) => {
    const total = row.reduce((sum, unit) => sum + unit.cards.length, 0);
    const gaps = Math.min(row.filter((unit) => unit.cards.length > 1).length, row.length - 1);
    let left = 0;
    const placed = row.map((unit) => {
      const size = unit.cards.length;
      const t = (left + (size - total) / 2) / Math.max(6, total / 2);
      left += size;
      at += size;
      return { ...unit, at: at - size, t };
    });
    return { units: placed, steps: total - 1 - gaps, gaps };
  });
}
