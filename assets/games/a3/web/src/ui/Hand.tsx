import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { DIAMOND_4, HAND_LABELS, cardLabel, detectHand, isIdentityCard, legalHands, rankPlays, sortBySuit, sortDesc, type Card, type GameView, type Hand as Play, type HandType, type RoomView } from '@a3/core';
import { sfx } from '../audio.ts';
import { send } from '../net.ts';
import { get, set, toast, useStore } from '../store.ts';
import { handRects } from '../stage/rects.ts';
import { layOut, tidy, unitOf, type Pile } from '../piles.ts';
import { cellStyle } from './cards.tsx';
import { Icon } from './icons.tsx';
import { Btn } from './kit.tsx';
import { Label } from './paint.tsx';

export const rangeOf = (room: RoomView) => ({ start: room.options.straightStart, end: room.options.straightEnd });

/** 我此刻能出的所有牌；没轮到我时为 null。 */
export function usePlays(game: GameView, room: RoomView, me: number): Play[] | null {
  return useMemo(() => {
    if (game.phase !== 'playing' || game.turn !== me) return null;
    return legalHands(game.cards, game.last ? detectHand(game.last.cards) : null, rangeOf(room), game.opened ? null : DIAMOND_4);
  }, [game, room.options, me]);
}

const same = (a: readonly Card[], b: readonly Card[]) => a.length === b.length && a.every((card) => b.includes(card));

/** 点了出牌还没回音，“不出”就不能再点，反过来也一样，不然会多走一步。 */
const acting = (): boolean => get().pending.some((name) => name === 'play' || name === 'pass');

/** 提交当前选中的牌。 */
export async function playSelected(plays: Play[] | null): Promise<void> {
  const { selected } = get();
  if (!plays || selected.length === 0 || acting()) return;
  if (!plays.some((play) => same(play.cards, selected))) {
    const hand = detectHand(selected);
    toast(!hand ? '这不是一个牌型' : !get().game!.opened ? '第一手要带上 ♦4' : '压不过上家', 'bad');
    return;
  }
  await send('play', { cards: selected });
}

/** 和样式里竖屏的条件一样。 */
const TALL = matchMedia('(max-aspect-ratio: 9/10)');
const STILL = matchMedia('(prefers-reduced-motion: reduce)');
const COMBOS: HandType[] = ['straight', 'flush', 'full_house', 'four_one', 'straight_flush'];

const NONE: Pile[] = [];

export function Hand({ game, room, me, active }: { game: GameView; room: RoomView; me: number; active: boolean }) {
  const sort = useStore((s) => s.sort);
  const selected = useStore((s) => s.selected);
  const dealing = useStore((s) => s.dealing);
  const replay = useStore((s) => !!s.replay);
  const plays = usePlays(game, room, me);
  const box = useRef<HTMLDivElement>(null);
  const drag = useRef<{ on: boolean; seen: Set<Card>; moved: boolean } | null>(null);
  const [tall, setTall] = useState(TALL.matches);
  const kept = useStore((s) => s.piles);
  const piles = replay ? NONE : kept;
  // 竖屏排两行，大牌在上面一行；看回放不用点牌，一行就够。
  const rows = useMemo(() => {
    const cards = sort === 'rank' ? sortDesc(game.cards) : sortBySuit(game.cards);
    return layOut(cards, piles, tall && !replay && cards.length > 7);
  }, [game.cards, sort, piles, tall, replay]);
  // 轮到我时，用不上的牌压暗。
  const usable = useMemo(() => (plays && active ? new Set(plays.flatMap((play) => play.cards)) : null), [plays, active]);

  useEffect(() => {
    const fit = () => setTall(TALL.matches);
    TALL.addEventListener('change', fit);
    return () => TALL.removeEventListener('change', fit);
  }, []);
  // 告诉舞台每张牌现在在屏幕哪里，出牌时从这里起飞。
  const laid = useRef(rows);
  useLayoutEffect(() => {
    const before = laid.current !== rows && !dealing && !STILL.matches ? new Map(handRects) : null;
    laid.current = rows;
    handRects.clear();
    const nodes = [...(box.current?.querySelectorAll<HTMLElement>('[data-card]') ?? [])];
    for (const node of nodes) handRects.set(Number(node.dataset.card), node.getBoundingClientRect());
    // 理牌、换排法、出掉几张以后，剩下的牌从原来的位置滑过去
    for (const [i, node] of nodes.entries()) {
      const [from, to] = [before, handRects].map((rects) => rects?.get(Number(node.dataset.card)));
      if (!from || !to || Math.hypot(from.x - to.x, from.y - to.y) < 2) continue;
      node.animate?.([{ translate: `${from.x - to.x}px ${from.y - to.y}px` }, { translate: '0 0' }], { duration: 260, delay: i * 9, fill: 'backwards', easing: 'cubic-bezier(0.25, 1.25, 0.45, 1)' });
    }
  });

  // 理好的一组，点哪张都是整组一起选
  const toggle = (card: Card, on: boolean) => {
    const current = get().selected;
    const unit = unitOf(piles, card);
    if (unit.every((one) => current.includes(one) === on)) return;
    on ? sfx.select() : sfx.unselect();
    const rest = current.filter((other) => !unit.includes(other));
    set({ selected: on ? [...rest, ...unit] : rest });
  };
  const cardAt = (x: number, y: number) => {
    const node = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-card]');
    return node ? Number(node.dataset.card) : null;
  };
  const down = (event: React.PointerEvent) => {
    if (replay || event.button > 0) return;
    const card = cardAt(event.clientX, event.clientY);
    if (card === null) return;
    const on = !get().selected.includes(card);
    drag.current = { on, seen: new Set([card]), moved: false };
    toggle(card, on);
  };
  const move = (event: React.PointerEvent) => {
    const state = drag.current;
    if (!state) return;
    // 快速划过时两次事件之间会跳过几张牌，用合并的中间点补上。
    for (const point of event.nativeEvent.getCoalescedEvents?.() ?? [event.nativeEvent]) {
      const card = cardAt(point.clientX, point.clientY);
      if (card === null || state.seen.has(card)) continue;
      state.seen.add(card);
      state.moved = true;
      toggle(card, state.on);
    }
  };
  useEffect(() => {
    const up = () => (drag.current = null);
    addEventListener('pointerup', up);
    addEventListener('pointercancel', up);
    return () => {
      removeEventListener('pointerup', up);
      removeEventListener('pointercancel', up);
    };
  }, []);

  const face = (card: Card, at: number, t: number) => {
    const picked = selected.includes(card);
    return (
      <button
        type="button"
        key={card}
        data-card={card}
        className={`card ${picked ? 'picked' : ''} ${usable && !usable.has(card) ? 'dim' : ''} ${isIdentityCard(card) ? 'identity' : ''}`}
        style={{ ...cellStyle(card), '--i': at, '--t': t } as never}
        aria-pressed={picked}
        aria-label={cardLabel(card)}
        disabled={replay}
        onKeyDown={(event) => {
          if (event.key !== 'Enter' && event.key !== ' ') return;
          event.preventDefault();
          toggle(card, !get().selected.includes(card));
        }}
      />
    );
  };
  return (
    <div
      className={`hand ${tall ? 'tall' : ''} ${dealing ? 'dealing' : ''} ${active ? 'active' : ''}`}
      ref={box}
      onPointerDown={down}
      onPointerMove={move}
      onContextMenu={(event) => {
        event.preventDefault();
        void playSelected(plays);
      }}
      onDoubleClick={() => void playSelected(plays)}
      role="group"
      aria-label="我的手牌"
    >
      {rows.map((row, r) => (
        <div className={`hand-row ${row.units.some(({ cards }) => cards.length > 1) ? 'sorted' : ''}`} key={r} style={{ '--steps': row.steps, '--gaps': row.gaps } as never}>
          {row.units.map(({ cards, hue, at, t }) => {
            if (cards.length === 1) return face(cards[0], at, t);
            // 每一组自己展成一把小扇子
            const bend = Math.min(0.3, 1.8 / cards.length);
            return (
              <div className={`pile hue${hue}`} key={cards.join()} style={{ '--t': t } as never}>
                {cards.map((card, i) => face(card, at + i, (i - (cards.length - 1) / 2) * bend))}
              </div>
            );
          })}
        </div>
      ))}
    </div>
  );
}

/** 手牌旁边的小工具：理牌、排序、一键选出五张的牌型。 */
export function HandTools({ game, room, plays }: { game: GameView; room: RoomView; plays: Play[] | null }) {
  const sort = useStore((s) => s.sort);
  const piles = useStore((s) => s.piles);
  const selected = useStore((s) => s.selected);
  const next = useMemo(() => tidy(game.cards, piles, selected, rangeOf(room)), [game.cards, piles, selected, room.options]);
  const turns = useRef<Partial<Record<HandType, number>>>({});
  const groups = useMemo(() => {
    const source = plays?.length ? plays : legalHands(game.cards, null, rangeOf(room), null);
    return COMBOS.map((type) => ({ type, hands: source.filter((hand) => hand.type === type) })).filter(({ hands }) => hands.length);
  }, [game.cards, plays, room.options]);
  const pick = (type: HandType, hands: Play[]) => {
    const turn = turns.current[type] ?? 0;
    turns.current[type] = turn + 1;
    sfx.select();
    // 每按一次换下一种凑法，从最小的开始。
    set({ selected: [...[...hands].sort((a, b) => a.power - b.power)[turn % hands.length].cards] });
  };
  return (
    <div className={`tools ${groups.length > 3 ? 'full' : ''}`}>
      <button type="button" className="chip sort" aria-label={sort === 'rank' ? '改成按花色排' : '改成按点数排'} onClick={() => (sfx.click(), set({ sort: sort === 'rank' ? 'suit' : 'rank' }))}>
        <Label />
        <Icon name="sort" />
        <span>{sort === 'rank' ? '按点数' : '按花色'}</span>
      </button>
      <button type="button" className="chip tidy" disabled={!next.piles} onClick={() => (sfx.click(), set({ piles: next.piles!, selected: [] }))}>
        <Label />
        <Icon name="tidy" />
        {next.name}
      </button>
      {groups.map(({ type, hands }) => (
        <button type="button" className={`chip ${type}`} key={type} onClick={() => pick(type, hands)}>
          <Label />
          {HAND_LABELS[type]}
          {hands.length > 1 && <b>{hands.length > 99 ? '99+' : hands.length}</b>}
        </button>
      ))}
    </div>
  );
}

/** 轮到我出牌时的三个按钮。 */
export function PlayActions({ game, plays }: { game: GameView; plays: Play[] }) {
  const selected = useStore((s) => s.selected);
  const pending = useStore((s) => s.pending);
  const cursor = useRef(0);
  useEffect(() => {
    cursor.current = 0;
  }, [game.last, game.cards]);
  const ranked = useMemo(() => rankPlays(game), [game]);
  const legal = plays.some((play) => same(play.cards, selected));
  const mustPlay = !game.last || (game.cards.length === 1 && plays.length > 0);
  const hint = () => {
    if (ranked.length === 0) return;
    set({ selected: [...ranked[cursor.current % ranked.length].hand.cards] });
    cursor.current += 1;
  };
  const pass = () => {
    if (acting()) return;
    set({ selected: [] });
    void send('pass');
  };
  if (plays.length === 0)
    return (
      <Btn tone="coral" size="l" busy={pending.includes('pass')} onClick={pass}>
        要不起
      </Btn>
    );
  return (
    <>
      {!mustPlay && (
        <Btn tone="coral" busy={pending.includes('pass')} onClick={pass}>
          不出
        </Btn>
      )}
      <Btn tone="sea" icon="bulb" onClick={hint}>
        提示
      </Btn>
      <Btn tone="gold" className={legal ? 'ready' : ''} disabled={selected.length === 0} busy={pending.includes('play')} onClick={() => void playSelected(plays)}>
        出牌
      </Btn>
    </>
  );
}
