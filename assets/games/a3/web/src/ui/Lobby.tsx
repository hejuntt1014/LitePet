import { AVATARS, type Avatar as AvatarId, type RoomOptions } from '@a3/core';
import { sfx } from '../audio.ts';
import { send } from '../net.ts';
import { set, useStore, type Modal } from '../store.ts';
import { Logo } from './icons.tsx';
import { Avatar, Btn, Round } from './kit.tsx';
import { Board } from './paint.tsx';
import './offline.css';

const open = (modal: Modal) => () => set({ modal });

/** Keep the other seats in place when the player changes character. */
export function seated(options: RoomOptions, me: AvatarId) {
  const seats = options.avatars ?? [];
  const available = new Set<AvatarId>(AVATARS);
  available.delete(me);
  const avatars = [me];
  for (const position of [1, 2, 3]) {
    const previous = seats[position] === me ? seats[0] : seats[position];
    const avatar = previous && available.has(previous) ? previous : AVATARS.find((id) => available.has(id))!;
    avatars.push(avatar);
    available.delete(avatar);
  }
  const bots = [0, 1, 2].map((i) => options.bots?.[i] ?? 'normal');
  return { ...options, avatars, bots };
}

export function Title() {
  const profile = useStore((s) => s.profile);
  const options = useStore((s) => s.roomOptions);
  const saved = useStore((s) => s.hasSave);
  const busy = useStore((s) => s.pending.includes('createRoom') || s.pending.includes('resumeGame'));
  const enter = () => {
    if (!profile || busy) return;
    if (saved) void send('resumeGame');
    else void send('createRoom', { options: seated(options, profile.avatar), start: true });
  };
  return (
    <main className="title offline-lobby">
      <i className="frame" />
      <Logo />
      <header className="top">
        {profile && (
          <button type="button" className="plaque" aria-label="我" title="选择角色" onClick={() => {
            sfx.click();
            set({ modal: 'profile' });
          }}>
            <Board />
            <Avatar id={profile.avatar} ring />
            <b>我</b>
          </button>
        )}
        <nav aria-label="更多">
          <Round icon="book" label="规则" onClick={open('rules')} />
          <Round icon="prev" label="回放" onClick={open('replays')} />
          <Round icon="gear" label="设置" onClick={open('settings')} />
        </nav>
      </header>
      <div className="enter">
        <Btn tone="gold" size="l" data-testid={saved ? 'a3-resume' : 'a3-start'} busy={busy} disabled={!profile} onClick={enter}>
          {saved ? '继续上局' : '开始游戏'}
        </Btn>
        <Btn tone="sea" size="m" icon="cards" data-testid="a3-options" disabled={!profile || busy} onClick={open('create')}>
          {saved ? '新开一局' : '牌局设置'}
        </Btn>
      </div>
    </main>
  );
}
