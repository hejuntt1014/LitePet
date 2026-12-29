import { useEffect, useState, type CSSProperties } from 'react';
import type { GameView, RoomView } from '@a3/core';
import { ICONS } from '../art.ts';
import { sfx } from '../audio.ts';
import { send } from '../net.ts';
import { leaveTable, relative, useStore } from '../store.ts';
import { MiniCards } from './cards.tsx';
import { Ribbon } from './icons.tsx';
import { Avatar, Btn, Panel, signed, short, useNow } from './kit.tsx';
import { Flag, Pennant, Slip } from './paint.tsx';
import { leave, teamTag } from './Table.tsx';

const PLACES = ['头游', '二游', '三游', '末游'];

/** 分数从 0 滚到位。 */
function Rolling({ value, delay = 0 }: { value: number; delay?: number }) {
  const [shown, setShown] = useState(0);
  useEffect(() => {
    const start = performance.now() + delay;
    let frame = 0;
    const tick = (time: number) => {
      const k = Math.min(1, Math.max(0, (time - start) / 700));
      setShown(Math.round(value * (1 - (1 - k) ** 3)) || 0);
      if (k < 1) frame = requestAnimationFrame(tick);
      else if (value > 0) sfx.coin();
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [value, delay]);
  return <>{signed(shown)}</>;
}

/** 一句话说清这局为什么是这个分。 */
function reason(game: GameView, room: RoomView): string {
  const name = (seat: number) => room.seats[seat]?.nickname ?? '';
  const scores = game.scores!;
  if (game.declarer !== null) return scores[game.declarer] > 0 ? `${name(game.declarer)} 报牌成功，一家赢三家` : `${name(game.declarer)} 报牌没拿到头游，赔三家`;
  const solo = game.teams.indexOf('solo');
  if (solo >= 0) return `${name(solo)} 独食，拿了${PLACES[game.order.indexOf(solo as never)]}`;
  const winner = game.teams[game.order[0]];
  const mate = game.order.findIndex((seat, i) => i > 0 && game.teams[seat] === winner);
  const team = winner === 'a3' ? 'A3 队' : '农民';
  return mate === 3 ? `${team}一头一尾，算平局` : `${team}包了头游和${PLACES[mate]}`;
}

/** 结算：四位角色按名次站到台前。横屏每人脚下是自己的成绩，竖屏在下面排成一张成绩单。 */
export function Result({ room, game, me }: { room: RoomView; game: GameView; me: number }) {
  const finale = useStore((s) => s.finale);
  const pending = useStore((s) => s.pending);
  const now = useNow(500, !!room.deadline);
  const [sure, setSure] = useState(false);
  useEffect(() => {
    const timer = sure ? setTimeout(() => setSure(false), 3000) : undefined;
    return () => clearTimeout(timer);
  }, [sure]);
  const scores = game.scores ?? [0, 0, 0, 0];
  const mine = scores[me];
  const last = room.status === 'closed';
  const player = room.seats[me];
  const order = game.order.length === 4 ? game.order : ([0, 1, 2, 3] as const);
  const totals = [...room.seats].map((seat) => seat?.total ?? 0);
  const best = Math.max(...totals);
  const title = last && room.options.rounds > 1 ? (totals[me] === best ? '整场第一！' : '整场结束') : mine > 0 ? '赢了！' : mine < 0 ? '输了…' : '平局';
  return (
    <div className="result">
      <div className="headline">
        <Ribbon tone={mine > 0 || (last && totals[me] === best) ? 'gold' : mine < 0 ? 'dusk' : 'sea'}>{title}</Ribbon>
        <p>{reason(game, room)}</p>
      </div>
      <div className={`scores ${finale ? 'staged' : ''}`}>
        {order.map((seat, place) => {
          const seated = room.seats[seat]!;
          const rel = relative(seat, me);
          const style = { left: finale ? `var(--fx${rel})` : `${12.5 + place * 25}%`, top: finale ? `var(--fy${rel})` : '62%', '--d': `${place * 90}ms` } as CSSProperties;
          const tag = teamTag(game, seat);
          const rest = game.revealedHands?.[seat] ?? [];
          return (
            <section key={seat} className={`score ${scores[seat] > 0 ? 'win' : scores[seat] < 0 ? 'lose' : ''} ${seat === me ? 'me' : ''} ${tag ? `team ${tag.kind}` : ''}`} style={style}>
              <Slip />
              <Avatar id={seated.avatar} />
              <Pennant place={place + 1} />
              <b className="who">{seated.nickname}</b>
              {tag && <Flag>{tag.text}</Flag>}
              <strong>
                <Rolling value={scores[seat]} delay={1350 + place * 90} />
              </strong>
              {room.options.rounds > 1 && <span className="total">累计 {signed(seated.total)}</span>}
              {last && seated.total === best && best > 0 && <img className="crown" src={ICONS.crown} alt="全场最高" />}
              {rest.length > 0 && <MiniCards cards={[...rest].sort((a, b) => b - a)} />}
              {!last && seated.ready && !seated.isBot && <em>准备好了</em>}
            </section>
          );
        })}
      </div>
      <div className="after">
        {last ? (
          <>
            <Btn tone="cream" onClick={leaveTable}>
              回大厅
            </Btn>
            <Btn tone="gold" size="l" busy={pending.includes('ready')} onClick={() => void send('ready', { ready: true })}>
              再来一局
            </Btn>
          </>
        ) : (
          <>
            <Btn tone={sure ? 'coral' : 'cream'} busy={pending.includes('leaveRoom')} onClick={() => (sure ? void leave() : setSure(true))}>
              {sure ? '真的离开' : '离开'}
            </Btn>
            <Btn tone="gold" size="l" busy={pending.includes('ready')} disabled={player?.ready} onClick={() => void send('ready', { ready: true })}>
              {player?.ready ? '等其他人' : `下一局${room.deadline ? ` ${Math.max(0, Math.ceil((room.deadline - now) / 1000))}` : ''}`}
            </Btn>
          </>
        )}
      </div>
    </div>
  );
}

/** 牌局没打完就结束了（解散、有人离开）。 */
export function Ended({ room }: { room: RoomView }) {
  const seats = room.seats.filter((seat) => seat !== null).sort((a, b) => b.total - a.total);
  return (
    <Panel title="牌局结束" tone="dusk" locked>
      {room.closedReason && <p className="lead center">{room.closedReason}</p>}
      {room.round > 0 && (
        <ol className="board">
          {seats.map((seat, i) => (
            <li key={seat.userId}>
              <i>{i + 1}</i>
              <Avatar id={seat.avatar} />
              <b>{seat.nickname}</b>
              <span className={seat.total >= 0 ? 'up' : 'down'}>{short(seat.total)}</span>
            </li>
          ))}
        </ol>
      )}
      <footer>
        <Btn tone="gold" size="l" onClick={leaveTable}>
          回大厅
        </Btn>
      </footer>
    </Panel>
  );
}
