import { useEffect, useMemo, useRef, useState } from 'react';
import {
  EMOTES,
  ENGINE_INFO,
  QUICK_MESSAGES,
  RANKS,
  SPADE_3,
  SPADE_A,
  TURN_SECONDS,
  UNKNOWN_COUNT,
  rankOf,
  type EngineId,
  type GameView,
  type RoomView,
  type SeatView,
  type Team,
} from '@a3/core';
import { sfx } from '../audio.ts';
import { lull } from '../say.ts';
import { send } from '../net.ts';
import { get, leaveTable, lounging, relative, set, useStore } from '../store.ts';
import { MiniCards } from './cards.tsx';
import { Board, Flag, Slab } from './paint.tsx';
import { Hand, HandTools, PlayActions, usePlays } from './Hand.tsx';
import { Clock, EMOTE_NAMES, EmoteFace, Icon } from './icons.tsx';
import { Avatar, Btn, Empty, Panel, Round, short, signed, useNow } from './kit.tsx';
import { Ended, Result } from './Result.tsx';
import { ReplayBar } from './Replay.tsx';

export function useMe(): number {
  const id = useStore((s) => s.profile?.id);
  const room = useStore((s) => s.room);
  const replay = useStore((s) => s.replay);
  if (replay) return replay.seat;
  return Math.max(0, room?.seats.findIndex((seat) => seat?.userId === id) ?? 0);
}

const TEAM_NAMES: Record<Team, string> = { a3: 'A3 队', opponent: '农民', solo: '独食' };
/** 名牌上的身份：报牌者单独一档。 */
export function teamTag(game: GameView | null, seat: number): { text: string; kind: string } | null {
  if (!game) return null;
  if (game.declarer !== null) return game.declarer === seat ? { text: '单挑', kind: 'declarer' } : { text: '围攻', kind: 'opponent' };
  const team = game.teams[seat];
  return team && { text: TEAM_NAMES[team], kind: team };
}

export function Table() {
  const room = useStore((s) => s.room)!;
  const game = useStore((s) => s.game);
  const settled = useStore((s) => s.settled);
  const replay = useStore((s) => s.replay);
  const me = useMe();
  const over = game?.phase === 'finished' && settled && !replay;
  const waiting = lounging({ room, game });
  // 等人的时候四个座位都摆出来，从 0 号座看过去，人人看到的一样
  const view = waiting ? 0 : me;
  const seating = useStore((s) => s.dealing === 'seats');
  // 中途解散：没有名次可看，只报总分。
  if (room.status === 'closed' && game?.phase !== 'finished') return <Ended room={room} />;
  // 自己出完了，手牌的位置空出来，桌子挪到画面中间看别人打
  const watching = !!game && game.phase === 'playing' && game.counts[me] === 0 && !replay;
  return (
    <main className={`table ${over ? 'over' : ''} ${waiting ? 'waiting' : ''} ${replay ? 'replaying' : ''} ${watching ? 'watching' : ''} ${seating ? 'seating' : ''}`}>
      <i className="frame" />
      {over ? (
        <>
          {room.status !== 'closed' && <TopBar room={room} game={game} me={me} over />}
          <Result room={room} game={game} me={me} />
        </>
      ) : (
        <>
          <TopBar room={room} game={game} me={me} />
          {(waiting ? [0, 1, 2, 3] : [1, 2, 3]).map((rel) => (
            <Plate key={rel} rel={rel} seat={(view + rel) % 4} room={room} game={game} me={me} />
          ))}
          <Flat game={game} me={me} />
          {waiting && <Lounge room={room} me={me} />}
          {game && game.phase !== 'finished' && <Mine room={room} game={game} me={me} />}
          {replay && <ReplayBar />}
        </>
      )}
      <Bubbles view={view} />
    </main>
  );
}

// ---------------------------------------------------------------- 顶栏

/** over：结算时只留聊天。 */
function TopBar({ room, game, me, over }: { room: RoomView; game: GameView | null; me: number; over?: boolean }) {
  const [open, setOpen] = useState<'menu' | 'chat' | null>(null);
  const counter = useStore((s) => s.counter);
  const replay = useStore((s) => !!s.replay);
  const paused = useStore((s) => s.paused);
  const [quitting, setQuitting] = useState(false);
  const confirmExit = (open: boolean) => {
    setQuitting(open);
    void send('pause', { on: open });
  };
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (event: PointerEvent) => {
      if (!box.current?.contains(event.target as Node)) setOpen(null);
    };
    addEventListener('pointerdown', away);
    return () => removeEventListener('pointerdown', away);
  }, [open]);
  const trustee = room.seats[me]?.trustee;
  const playing = room.status === 'playing';
  const waiting = lounging({ room, game });
  const item = (action: () => void) => () => {
    setOpen(null);
    action();
  };
  return (
    <div className="bar" ref={box}>
      {counter && game && !over && <Counter game={game} />}
      {!replay && !over && <Round icon="menu" label="菜单" on={open === 'menu'} onClick={() => setOpen(open === 'menu' ? null : 'menu')} />}
      <div className="info" hidden={over}>
        <Board />
        {replay ? (
          <>
            <b>对局回放</b>
            <span>底分 {short(room.options.stakes)}</span>
          </>
        ) : (
          <>
            <b>茂名 A3</b>
            <span className={waiting ? 'terms' : undefined}>
              {waiting ? termsOf(room) : ''}
              {room.round > 0 && room.options.rounds > 1 && `第 ${room.round}/${room.options.rounds} 局 · `}{!waiting && `底分 ${short(room.options.stakes)}`}
            </span>
          </>
        )}
      </div>
      <div className="right">
        {replay && <Round icon="book" label="这桌的规则" onClick={() => set({ modal: 'rules' })} />}
        {game && !over && <Round icon="counter" label="记牌器" on={counter} onClick={() => set({ counter: !counter })} />}
        {!replay && <Round icon="chat" label="聊天" on={open === 'chat'} onClick={() => setOpen(open === 'chat' ? null : 'chat')} />}
      </div>
      {open === 'menu' && (
        <div className="menu" role="menu">
          {playing && room.options.trustee !== 'off' && (
            <button type="button" role="menuitem" onClick={item(() => void send('trustee', { on: !trustee }))}>
              <Icon name="robot" /> {trustee ? '取消托管' : '托管'}
            </button>
          )}
          <button type="button" role="menuitem" onClick={item(() => set({ modal: 'rules' }))}>
            <Icon name="book" /> 规则
          </button>
          <button type="button" role="menuitem" onClick={item(() => set({ modal: 'settings' }))}>
            <Icon name="gear" /> 设置
          </button>
          {playing && (
            <button type="button" role="menuitem" onClick={item(() => void send('pause', { on: true }))}>
              <Icon name="pause" /> 暂停
            </button>
          )}
          {playing && (
            <button type="button" role="menuitem" onClick={item(() => confirmExit(true))}>
              <Icon name="door" /> 退出牌局
            </button>
          )}
          {!playing && (
            <button type="button" role="menuitem" onClick={item(() => void leave())}>
              <Icon name="door" /> 离开
            </button>
          )}
        </div>
      )}
      {open === 'chat' && <Chat room={room} onDone={() => setOpen(null)} />}
      {paused && !replay && playing && (quitting ? <Quit onClose={() => confirmExit(false)} /> : <Paused />)}
    </div>
  );
}

function Paused() {
  const resume = () => void send('pause', { on: false });
  return (
    <Panel title="牌局已暂停" tone="sea" onClose={resume}>
      <footer>
        <Btn tone="cream" onClick={() => void leave()}>回大厅</Btn>
        <Btn tone="gold" icon="play" onClick={resume}>继续打</Btn>
      </footer>
    </Panel>
  );
}

function Quit({ onClose }: { onClose: () => void }) {
  const pending = useStore((s) => s.pending.includes('leaveRoom'));
  return (
    <Panel title="退出牌局" tone="dusk" onClose={onClose}>
      <p className="lead center">牌局会自动保存，回到大厅后可以接着打。</p>
      <footer>
        <Btn tone="cream" onClick={onClose}>
          接着打
        </Btn>
        <Btn tone="coral" busy={pending} onClick={() => void leave()}>
          退出
        </Btn>
      </footer>
    </Panel>
  );
}

export async function leave(): Promise<void> {
  if (get().room?.status === 'closed') leaveTable();
  else await send('leaveRoom');
}

function Chat({ room, onDone }: { room: RoomView; onDone: () => void }) {
  const [text, setText] = useState('');
  const [page, setPage] = useState<'quick' | 'log'>('quick');
  const say = (value: string) => {
    if (!value.trim()) return;
    void send('chat', { text: value.trim() });
    onDone();
  };
  return (
    <div className="chat">
      <div className="segments" role="tablist">
        {([['quick', '快捷语'], ['log', '聊天记录']] as const).map(([id, label]) => (
          <button type="button" key={id} role="tab" aria-selected={page === id} onClick={() => (sfx.click(), setPage(id))}>
            {label}
          </button>
        ))}
      </div>
      {page === 'log' ? (
        <ChatLog room={room} />
      ) : (
        <>
          <div className="emotes">
            {EMOTES.map((emote) => (
              <button type="button" key={emote} aria-label={EMOTE_NAMES[emote]} onClick={() => (sfx.pop(), void send('emote', { emote }), onDone())}>
                <EmoteFace emote={emote} />
              </button>
            ))}
          </div>
          <ul>
            {QUICK_MESSAGES.map((message) => (
              <li key={message}>
                <button type="button" onClick={() => say(message)}>
                  {message}
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
      <form
        onSubmit={(event) => {
          event.preventDefault();
          say(text);
        }}
      >
        <input value={text} maxLength={40} placeholder="说点什么…" aria-label="聊天内容" onChange={(event) => setText(event.target.value)} />
        <Btn tone="felt" size="s" type="submit" disabled={!text.trim()}>
          发送
        </Btn>
      </form>
    </div>
  );
}

function ChatLog({ room }: { room: RoomView }) {
  const log = useStore((s) => s.chatLog);
  const list = useRef<HTMLOListElement>(null);
  useEffect(() => {
    list.current?.scrollTo({ top: 1e6 });
  }, [log]);
  if (!log.length) return <Empty>还没人说话</Empty>;
  return (
    <ol className="log" ref={list}>
      {log.map(({ id, seat, nickname, text, emote }) => (
        <li key={id}>
          <Avatar id={room.seats[seat]?.avatar ?? 'deepseek'} />
          <span>
            <small>{nickname}</small>
            {emote ? <EmoteFace emote={emote} /> : <b>{text}</b>}
          </span>
        </li>
      ))}
    </ol>
  );
}

/** 记牌器：每个点数还有几张没露面（不含自己手里的）。 */
function Counter({ game }: { game: GameView }) {
  const left = useMemo(() => {
    const seen = new Set([...game.played, ...game.cards]);
    const counts = RANKS.map(() => 4);
    for (const card of seen) counts[rankOf(card)] -= 1;
    return { counts, spade3: !seen.has(SPADE_3), spadeA: !seen.has(SPADE_A) };
  }, [game.played, game.cards]);
  return (
    <div className="counter" aria-label="记牌器：还没露面的牌">
      {[...RANKS.keys()].reverse().map((rank) => (
        <div key={rank} className={left.counts[rank] === 0 ? 'none' : left.counts[rank] === 4 ? 'full' : ''}>
          <b>{RANKS[rank]}</b>
          <span>{left.counts[rank]}</span>
          {((rank === rankOf(SPADE_3) && left.spade3) || (rank === rankOf(SPADE_A) && left.spadeA)) && <i>♠</i>}
        </div>
      ))}
    </div>
  );
}

// ---------------------------------------------------------------- 座位

function Countdown({ room, total, small }: { room: RoomView; total: number; small?: boolean }) {
  const { deadline } = room;
  const now = useNow(200, !!deadline);
  const last = useRef(0);
  const seconds = deadline ? Math.min(total, Math.max(0, Math.ceil((deadline - now) / 1000))) : 0;
  useEffect(() => {
    if (!small && seconds <= 5 && seconds > 0 && seconds !== last.current) sfx.tick();
    last.current = seconds;
  }, [seconds, small]);
  if (!deadline) return null;
  // 永不超时的桌子走到 0 就停在那儿，不再催
  return <Clock seconds={seconds} ratio={(deadline - now) / 1000 / total} small={small} hot={seconds <= 5 && !(seconds === 0 && room.options.untimed)} />;
}

function Plate({ rel, seat, room, game, me }: { rel: number; seat: number; room: RoomView; game: GameView | null; me: number }) {
  const failed = useStore((s) => s.stage.failed);
  const open = useStore((s) => s.openHands?.[seat]);
  const player = room.seats[seat];
  const owner = room.ownerId === room.seats[me]?.userId;
  const waiting = lounging({ room, game });
  const mine = waiting && seat === me;
  if (!player) return waiting ? <EmptySeat rel={rel} seat={seat} owner={owner} room={room} /> : null;
  const tag = teamTag(game, seat);
  const count = game && game.phase !== 'finished' ? game.counts[seat] : null;
  const active = game?.phase === 'playing' && game.turn === seat;
  return (
    <section className={`plate p${rel} ${active ? 'active' : ''} ${tag ? `team ${tag.kind}` : ''} ${count ? 'holding' : ''} ${mine ? 'me' : ''}`} aria-label={player.nickname}>
      {failed && <Avatar id={player.avatar} />}
      {/* 身份一亮，整块牌子翻个面换成队伍的颜色 */}
      <div className="board-sign" key={tag?.kind}>
        <Board />
        <b className="who">{player.nickname}</b>
        <span className="sub">{waiting ? <Ready player={player} /> : <span className="total">{signed(player.total, 1e4)}</span>}</span>
        {tag && <Flag>{tag.text}</Flag>}
        {mine && <Flag>我</Flag>}
        {player.trustee && <i className="state auto">托管</i>}
      </div>
      {count !== null && count > 0 && <CardCount count={count} />}
      {count === UNKNOWN_COUNT && <CardCount count={null} />}
      {active && game?.phase === 'playing' && !player.isBot && <Countdown room={room} total={TURN_SECONDS} small />}
      {waiting && player.isBot && owner && <BotSeat seat={seat} player={player} />}
      {open && open.length > 0 && <MiniCards cards={[...open].sort((a, b) => b - a)} />}
    </section>
  );
}

const Ready = ({ player }: { player: SeatView }) => (
  <i className={`stamp ${player.isBot ? 'bot' : player.ready ? 'ready' : ''}`}>
    {player.isBot && <Icon name="robot" />}
    {player.isBot ? ENGINE_INFO[player.engine!].name : player.ready ? '准备好了' : '还没准备'}
  </i>
);

const CardCount = ({ count }: { count: number | null }) => (
  <span className={`count ${count !== null && count <= 2 ? 'alarm' : ''}`} aria-label={count === null ? '张数不公开' : `剩 ${count} 张`}>
    <svg viewBox="0 0 44 50" aria-hidden="true" stroke="var(--line)" strokeLinejoin="round">
      <rect x="11" y="4" width="26" height="37" rx="4" fill="#fff8ea" strokeWidth="2.6" transform="rotate(11 24 23)" />
      <rect x="5" y="6" width="28" height="39" rx="4.5" fill="#fff8ea" strokeWidth="2.8" />
      <rect x="9" y="10" width="20" height="31" rx="2" fill={count !== null && count <= 2 ? '#ee5a45' : '#3a86a8'} strokeWidth="1.4" />
    </svg>
    <b data-text={count ?? '?'}>{count ?? '?'}</b>
  </span>
);

function EmptySeat({ rel, seat, owner, room }: { rel: number; seat: number; owner: boolean; room: RoomView }) {
  const [open, setOpen] = useState(false);
  const canAdd = owner && room.options.scoring === 'points';
  const failed = useStore((s) => s.stage.failed);
  return (
    <>
      <button
        type="button"
        className={`chair b${rel} ${failed ? 'bare' : ''}`}
        aria-label="选择电脑牌友"
        disabled={!canAdd}
        onClick={() => setOpen(true)}
      />
      {canAdd && (
        <Btn tone="felt" size="s" icon="plus" className={`add p${rel}`} onClick={() => setOpen(true)}>
          加电脑
        </Btn>
      )}
      {open && <Engines seat={seat} current={null} onClose={() => setOpen(false)} />}
    </>
  );
}

function BotSeat({ seat, player }: { seat: number; player: SeatView }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Btn tone="cream" size="s" onClick={() => setOpen(true)}>
        换
      </Btn>
      {open && <Engines seat={seat} current={player.engine} onClose={() => setOpen(false)} />}
    </>
  );
}

/** 选电脑用哪套打法。 */
function Engines({ seat, current, onClose }: { seat: number; current: EngineId | null; onClose: () => void }) {
  const engines = useStore((s) => s.engines);
  const room = useStore((s) => s.room)!;
  const pick = async (engine: EngineId, all = false) => {
    onClose();
    const seats = all ? room.seats.flatMap((player, i) => (player ? [] : [i])) : [seat];
    for (const target of seats) if (!(await send('addBot', { seat: target as never, engine }))) return;
  };
  const free = room.seats.filter((player) => !player).length;
  return (
    <Panel title={current ? '换一套打法' : '选电脑对手'} tone="gold" wide onClose={onClose}>
      <ul className="engines">
        {engines.map((id) => (
          <li key={id}>
            <button type="button" className={`${id} ${current === id ? 'on' : ''}`} onClick={() => void pick(id)}>
              <Icon name={ENGINE_INFO[id].peeks ? 'eye' : 'robot'} />
              <span>
                <b>{ENGINE_INFO[id].name}</b>
                <small>{ENGINE_INFO[id].description}</small>
              </span>
            </button>
            {!current && free > 1 && (
              <Btn tone="cream" size="s" onClick={() => void pick(id, true)}>
                坐满
              </Btn>
            )}
          </li>
        ))}
      </ul>
      {current && (
        <footer>
          <Btn tone="coral" size="s" onClick={() => (onClose(), void send('removeSeat', { seat: seat as never }))}>
            移走这个电脑
          </Btn>
        </footer>
      )}
    </Panel>
  );
}

/** 舞台没起来时，用平面的牌顶上，保证照样能打。 */
function Flat({ game, me }: { game: GameView | null; me: number }) {
  const failed = useStore((s) => s.stage.failed);
  if (!failed || !game) return null;
  return (
    <div className="flat">
      {game.trick.map((move, seat) => (
        <div key={seat} className={`pile r${relative(seat, me)}`}>
          {move?.type === 'play' ? <MiniCards cards={move.cards} /> : move ? <b>不出</b> : null}
        </div>
      ))}
    </div>
  );
}

// ---------------------------------------------------------------- 等人

const termsOf = ({ options }: RoomView): string =>
  [`${options.rounds} 局`, `底分 ${short(options.stakes)}`, '只记分', options.untimed && '永不超时', options.trustee === 'off' && '不能托管', options.declareNeedsBoth && '双牌才能报']
    .filter((term) => typeof term === 'string')
    .map((term) => term.replaceAll(' ', '\u00a0'))
    .join('\u00a0· ');

function Lounge({ room, me }: { room: RoomView; me: number }) {
  const player = room.seats[me]!;
  const pending = useStore((s) => s.pending.includes('ready'));
  const missing = room.seats.filter((seat) => !seat).length;
  return (
    <div className="lounge">
      <p>{missing ? `还差 ${missing} 人` : player.ready ? '等其他人准备' : '人齐了，准备就开局'}</p>
      <Btn tone={player.ready ? 'cream' : 'gold'} size="l" busy={pending} disabled={missing > 0} onClick={() => void send('ready', { ready: !player.ready })}>
        {player.ready ? '取消准备' : '准备'}
      </Btn>
    </div>
  );
}

// ---------------------------------------------------------------- 自己

function Mine({ room, game, me }: { room: RoomView; game: GameView; me: number }) {
  const player = room.seats[me]!;
  const replay = useStore((s) => !!s.replay);
  const dealing = useStore((s) => s.dealing);
  const plays = usePlays(game, room, me);
  const tag = teamTag(game, me);
  const mine = plays !== null && !player.trustee && !replay && !dealing;
  const calm = useStore((s) => s.calm);
  // 没轮到自己也能报
  const bragging = game.canDeclare && !player.trustee && !replay && !dealing;
  useEffect(() => {
    if (!mine || !calm) return;
    // 上家的话说完了再提醒
    const bell = setTimeout(sfx.turn, lull());
    return () => clearTimeout(bell);
  }, [mine, calm, game.turn, game.last]);
  const done = game.counts[me] === 0;
  return (
    <>
      <section className={`plate own ${mine ? 'active' : ''} ${tag ? `team ${tag.kind}` : ''}`}>
        <div className="board-sign" key={tag?.kind}>
          <Board />
          <b className="who">{player.nickname}</b>
          <span className="sub">
            <span className="total">{signed(player.total, 1e4)}</span>
          </span>
          {tag && <Flag>{tag.text}</Flag>}
        </div>
        <Avatar id={player.avatar} ring />
      </section>
      <div className="actions" aria-live="polite">
        {bragging && <Brag />}
        {mine && (
          <>
            <Countdown room={room} total={TURN_SECONDS} />
            <PlayActions game={game} plays={plays} />
          </>
        )}
        {player.trustee && !replay && (
          <Btn tone="gold" icon="robot" onClick={() => void send('trustee', { on: false })}>
            正在托管，点我接手
          </Btn>
        )}
        {done && !replay && <p className="done">出完了，看他们打</p>}
      </div>
      {!replay && !player.trustee && !done && !dealing && <HandTools game={game} room={room} plays={plays} />}
      {dealing !== 'seats' && <Hand game={game} room={room} me={me} active={mine} />}
    </>
  );
}

/** 第一次出手之前随时能报牌。 */
function Brag() {
  const pending = useStore((s) => s.pending.includes('declare'));
  return (
    <button type="button" className="brag" disabled={pending} onClick={() => (sfx.click(), void send('declare'))}>
      <Slab />
      <svg className="fire" viewBox="0 0 240 110" aria-hidden="true">
        <path className="flame back" d="M20 96C2 70 22 52 24 30c12 8 16 18 18 26C44 34 56 24 58 4c18 12 22 30 22 42 8-10 10-20 10-32 14 10 20 22 22 34 6-14 14-22 16-40 16 14 20 30 20 44 8-8 10-18 12-28 14 12 18 26 18 38 6-8 10-14 12-24 16 14 34 36 22 58Z" />
        <path className="flame" d="M30 98C18 78 34 66 36 48c10 8 12 14 14 22 4-14 10-24 12-38 14 12 16 24 18 36 6-8 10-18 10-28 12 10 16 20 18 32 6-10 10-18 12-32 14 12 16 26 16 36 6-6 10-14 10-22 12 10 14 20 14 30 6-4 8-10 10-16 12 10 22 20 16 30Z" />
      </svg>
      <b>报牌</b>
      <small>一打三</small>
    </button>
  );
}

// ---------------------------------------------------------------- 气泡

function Bubbles({ view }: { view: number }) {
  const bubbles = useStore((s) => s.bubbles);
  return (
    <>
      {Object.entries(bubbles).map(([seat, bubble]) => {
        if (!bubble) return null;
        const rel = relative(Number(seat), view);
        return (
          <div key={bubble.id} className={`bubble b${rel} ${bubble.emote ? 'face' : (bubble.text?.length ?? 0) > 14 ? 'long' : ''}`} role="status">
            {bubble.emote ? <EmoteFace emote={bubble.emote} /> : bubble.text}
          </div>
        );
      })}
    </>
  );
}
