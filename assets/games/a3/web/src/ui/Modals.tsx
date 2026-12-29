import { useLayoutEffect, useMemo, useRef, useState } from 'react';
import {
  ENGINE_IDS, ENGINE_INFO, PERSONAS, TURN_SECONDS,
  type Avatar as AvatarId, type EngineId, type RoomOptions,
} from '@a3/core';
import { sfx } from '../audio.ts';
import { api, attempt, send } from '../net.ts';
import { openReplay } from '../replay.ts';
import { saveSettings, set, useStore } from '../store.ts';
import { CharacterArt } from './CharacterArt.tsx';
import { Icon } from './icons.tsx';
import { Avatar, Btn, Empty, Panel, Segments, Slider, Toggle, signed, short, useLoad } from './kit.tsx';
import { seated } from './Lobby.tsx';
import { Pennant } from './paint.tsx';

const close = () => set({ modal: null });

export function Modals() {
  const modal = useStore((s) => s.modal);
  const profile = useStore((s) => s.profile);
  if (modal === 'settings') return <SettingsPanel />;
  if (modal === 'rules') return <Rules />;
  if (!profile) return null;
  if (modal === 'create') return <Create me={profile.avatar} />;
  if (modal === 'profile') return <ProfilePanel me={profile.avatar} />;
  if (modal === 'replays') return <Replays />;
  return null;
}

function ProfilePanel({ me }: { me: AvatarId }) {
  const [busy, setBusy] = useState(false);
  const choose = async (avatar: AvatarId) => {
    if (avatar === me) return close();
    setBusy(true);
    const ok = await attempt(() => api.update({ avatar }));
    if (ok) close();
    else setBusy(false);
  };
  return (
    <Panel title="选择角色" tone="sea" wide locked={busy}>
      <CharacterArt value={me} busy={busy} onPick={(id) => void choose(id)} />
    </Panel>
  );
}

const places = ['右家', '对家', '左家'];
type Picker = { kind: 'avatar' | 'engine'; seat: number } | { kind: 'trustee' | 'replace' };
type Helper = EngineId | 'off';

function ChooseEngine({ current, onPick, onClose, trustee, untimed }: {
  current: Helper;
  onPick: (id: Helper) => void;
  onClose: () => void;
  trustee: boolean;
  untimed: boolean;
}) {
  const list = [
    ...ENGINE_IDS.filter((id) => !trustee || !ENGINE_INFO[id].peeks)
      .map((id) => ({ id, icon: 'robot' as const, name: ENGINE_INFO[id].name, note: ENGINE_INFO[id].description })),
    ...(trustee ? [{
      id: 'off' as const, icon: 'close' as const, name: '不允许托管',
      note: untimed ? '等我自己出牌' : '超时自动不出，必须出牌时出最小单张',
    }] : []),
  ];
  return (
    <Panel title={trustee ? '谁来托管' : '电脑打法'} tone="gold" wide onClose={onClose}>
      <ul className="engines">
        {list.map(({ id, icon, name, note }) => (
          <li key={id}>
            <button
              type="button" className={id === current ? id + ' on' : id}
              data-engine={id} aria-pressed={id === current}
              onClick={() => { sfx.click(); onPick(id); }}
            >
              <Icon name={icon} />
              <span>
                <b>{name}</b>
                <small>{note}</small>
              </span>
            </button>
          </li>
        ))}
      </ul>
    </Panel>
  );
}

function Speed({ fast, onChange }: { fast: boolean; onChange: (fast: boolean) => void }) {
  return (
    <Segments
      label="出牌节奏" value={fast} onChange={onChange}
      options={[{ value: false, label: '正常' }, { value: true, label: '加快' }]}
    />
  );
}

function Create({ me }: { me: AvatarId }) {
  const previous = useStore((s) => s.roomOptions);
  const saved = useStore((s) => s.hasSave);
  const [options, setOptions] = useState(() => seated(previous, me));
  const [more, setMore] = useState(false);
  const details = useRef<HTMLDivElement>(null);
  const crew = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const paper = crew.current?.closest('.paper');
    if (paper) paper.scrollTop = more && details.current ? details.current.offsetTop - crew.current!.offsetTop : 0;
  }, [more]);
  const [picking, setPicking] = useState<Picker | null>(null);
  const pending = useStore((s) => s.pending.includes('createRoom'));
  const trustee = options.trustee ?? 'normal';
  const put = (patch: Partial<typeof options>) => setOptions((current) => ({ ...current, ...patch }));
  const choose = (picker: Picker | null) => {
    sfx.click();
    setPicking(picker);
  };
  const pickAvatar = (seat: number, next: AvatarId) => {
    const avatars = [...options.avatars];
    const other = avatars.indexOf(next);
    if (other > 0) avatars[other] = avatars[seat]!;
    avatars[seat] = next;
    put({ avatars });
    setPicking(null);
  };
  const go = async () => {
    if (await send('createRoom', { options, start: true })) close();
    else setPicking(null);
  };
  return (
    <Panel title="牌局设置" tone="sea" wide>
      <div className="offline-crew" ref={crew}>
        {places.map((place, i) => {
          const seat = i + 1;
          const id = options.avatars[seat]!;
          const engine = options.bots[i]!;
          return (
            <div className="row" key={place}>
              <span className="name">{place}</span>
              <button
                type="button" className="choice" data-testid={'a3-seat-' + seat}
                aria-label={place + '，' + PERSONAS[id].name} aria-haspopup="dialog"
                onClick={() => choose({ kind: 'avatar', seat })}
              >
                <Avatar id={id} />
                {PERSONAS[id].name}
                <i />
              </button>
              <button
                type="button" className="choice" data-testid={'a3-bot-' + seat}
                aria-label={place + '打法，' + ENGINE_INFO[engine].name} aria-haspopup="dialog"
                onClick={() => choose({ kind: 'engine', seat })}
              >
                <Icon name="robot" />
                {ENGINE_INFO[engine].name}
                <i />
              </button>
            </div>
          );
        })}
      </div>
      <Segments label="局数" value={options.rounds} options={([1, 4, 10, 20, 80] as const).map((value) => ({ value, label: value + ' 局' }))} onChange={(rounds) => put({ rounds })} />
      <Segments label="底分" value={options.stakes} options={[50, 100, 500, 1000].map((value) => ({ value, label: short(value) }))} onChange={(stakes) => put({ stakes })} />
      <Segments label="出牌时间" value={options.untimed} options={[{ value: false, label: TURN_SECONDS + ' 秒' }, { value: true, label: '永不超时' }]} onChange={(untimed) => put({ untimed })} />
      <Speed fast={!!options.fast} onChange={(fast) => put({ fast })} />
      {more && (
        <>
          <div className="row" ref={details}>
            <span className="name">托管</span>
            <button type="button" className="choice" data-testid="a3-trustee" aria-haspopup="dialog" onClick={() => choose({ kind: 'trustee' })}>
              <Icon name={trustee === 'off' ? 'close' : 'robot'} />
              {trustee === 'off' ? '不允许' : ENGINE_INFO[trustee].name + '代打'}
              <i />
            </button>
          </div>
          <Segments label="顺子最小从" value={options.straightStart} options={[{ value: '3', label: '3 起' }, { value: '4', label: '4 起' }]} onChange={(straightStart) => put({ straightStart })} />
          <Segments label="顺子最大到" value={options.straightEnd} options={[{ value: 'A', label: '到 A' }, { value: 'K', label: '到 K' }]} onChange={(straightEnd) => put({ straightEnd })} />
          <Segments label="报牌条件" value={options.declareNeedsBoth} options={[{ value: false, label: '谁都能报' }, { value: true, label: '♠3♠A 都在手' }]} onChange={(declareNeedsBoth) => put({ declareNeedsBoth })} />
          <Segments label="剩余张数" value={options.countMode} options={COUNT_MODES} onChange={(countMode) => put({ countMode })} />
        </>
      )}
      <footer>
        <button type="button" className="fold" aria-expanded={more} onClick={() => { sfx.click(); setMore(!more); }}>
          玩法细节 <i />
        </button>
        <Btn tone="gold" size="l" data-testid="a3-deal" busy={pending} onClick={() => saved ? setPicking({ kind: 'replace' }) : void go()}>
          开始对局
        </Btn>
      </footer>
      {picking?.kind === 'avatar' && (
        <Panel title={'选择' + places[picking.seat - 1]} tone="sea" wide onClose={() => setPicking(null)}>
          <CharacterArt self={me} value={options.avatars[picking.seat]!} onPick={(id) => pickAvatar(picking.seat, id)} />
        </Panel>
      )}
      {(picking?.kind === 'engine' || picking?.kind === 'trustee') && (
        <ChooseEngine
          trustee={picking.kind === 'trustee'} untimed={options.untimed}
          current={picking.kind === 'engine' ? options.bots[picking.seat - 1]! : trustee}
          onClose={() => setPicking(null)}
          onPick={(next) => {
            if (picking.kind === 'trustee') put({ trustee: next });
            else if (picking.kind === 'engine' && next !== 'off') {
              const bots = [...options.bots];
              bots[picking.seat - 1] = next;
              put({ bots });
            }
            setPicking(null);
          }}
        />
      )}
      {picking?.kind === 'replace' && (
        <Panel title="新开一局" tone="gold" locked={pending} onClose={() => setPicking(null)}>
          <p className="lead center">开始后将替换上一局的进度。</p>
          <footer>
            <Btn tone="cream" disabled={pending} onClick={() => setPicking(null)}>返回</Btn>
            <Btn tone="gold" busy={pending} data-testid="a3-confirm-new" onClick={() => void go()}>新开一局</Btn>
          </footer>
        </Panel>
      )}
    </Panel>
  );
}
const Skeleton = () => (
  <div className="skeleton" role="status" aria-label="正在加载">
    {[0, 1, 2, 3].map((i) => (
      <i key={i} />
    ))}
  </div>
);

function Replays() {
  const { data, error, retry } = useLoad(api.replays);
  const [loading, setLoading] = useState<string | null>(null);
  const watch = async (id: string) => {
    setLoading(id);
    await attempt(async () => openReplay(await api.replay(id)));
    setLoading(null);
  };
  return (
    <Panel title="对局回放" tone="sea" wide>
      {error && (
        <Empty>
          {error} <Btn size="s" onClick={retry}>重试</Btn>
        </Empty>
      )}
      {!data && !error && <Skeleton />}
      {data?.length === 0 && <Empty>打完一局就能在这里回看。</Empty>}
      {!!data?.length && (
        <ul className="replays">
          {data.map((item) => (
            <li key={item.gameId}>
              <Pennant place={item.rank} />
              <span>
                <b>{item.nicknames.join('、')}</b>
                <small>
                  {new Date(item.playedAt).toLocaleString('zh-CN', { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' })}
                </small>
              </span>
              <strong className={item.score >= 0 ? 'up' : 'down'}>{signed(item.score)}</strong>
              <Btn tone="felt" size="s" icon="play" busy={loading === item.gameId} onClick={() => void watch(item.gameId)}>
                看
              </Btn>
            </li>
          ))}
        </ul>
      )}
    </Panel>
  );
}

// ---------------------------------------------------------------- 规则与设置

const COUNT_MODES = [{ value: 'live', label: '一直显示' }, { value: 'two', label: '剩 2 张' }, { value: 'one', label: '剩 1 张' }, { value: 'hidden', label: '不显示' }] as const;

function HouseRules({ options }: { options: RoomOptions }) {
  const helper = options.trustee === 'off' ? undefined : (options.trustee ?? 'normal');
  const rows = [
    ['底分', short(options.stakes)],
    ['局数', `${options.rounds} 局`],
    ['出牌时间', options.untimed ? '永不超时' : `${TURN_SECONDS} 秒，${options.trustee === 'off' ? '超时自动不出，必须出牌时出最小单张' : '超时就托管'}`],
    ['托管', options.trustee === 'off' ? '不允许' : helper ? `由${ENGINE_INFO[helper].name}代打` : '允许'],
    ['报牌', options.declareNeedsBoth ? '♠3、♠A 都在手里的人才能报' : '谁都能报'],
    ['最小的顺子', options.straightStart === '3' ? '3 4 5 6 7' : '4 5 6 7 8'],
    ['最大的顺子', options.straightEnd === 'A' ? '10 J Q K A' : '9 10 J Q K'],
    ['剩余张数', { live: '一直显示', two: '剩 2 张时才显示', one: '剩 1 张时才显示', hidden: '不显示' }[options.countMode]],
  ];
  return (
    <table>
      <tbody>
        {rows.map(([name, value]) => (
          <tr key={name}>
            <th>{name}</th>
            <td>{value}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function Rules() {
  const options = useStore((s) => s.room?.options);
  const tabs = useMemo(
    () => [
      ...(options ? [{ name: '这桌', body: <HouseRules options={options} /> }] : []),
      {
        name: '怎么赢',
        body: (
          <>
            <p>四个人，一副牌去掉大小王，每人 13 张。</p>
            <p>
              拿到 <b className="ink">♠3</b> 和 <b className="ink">♠A</b> 的两个人是 A3 队，另外两人是农民。开局没人知道队友是谁，这两张牌打出来才亮身份。
            </p>
            <p>两张都在一个人手里，就是<b>独食</b>，一个打三个。等他两张都打出来，别人才会知道。</p>
            <p>队伍里两个人都先出完，就赢了。对手夹在中间会少赢，一头一尾算平局。</p>
          </>
        ),
      },
      {
        name: '牌型',
        body: (
          <>
            <p>
              点数从大到小依次为 <b>3 2 A K Q J 10 9 8 7 6 5 4</b>。花色从大到小依次为 <span className="whole">♠ ♥ ♣ ♦。</span>
            </p>
            <table>
              <tbody>
                {[
                  ['单张、对子、三张', '张数相同才能压'],
                  ['顺子', '五张连着的牌'],
                  ['同花', '五张同花色'],
                  ['三带二', '三张加一对'],
                  ['四带一', '四张加任意一张'],
                  ['同花顺', '同花色的顺子，最大'],
                ].map(([name, note]) => (
                  <tr key={name}>
                    <th>{name}</th>
                    <td>{note}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            <p>五张的牌型可以互相压，越往下越大。</p>
          </>
        ),
      },
      {
        name: '出牌',
        body: (
          <>
            <p>
              拿 <b className="red">♦4</b> 的人先出，第一手必须带上它。
            </p>
            <p>之后按座位轮流，要么出更大的，要么不出。三家都不出，就由最后出牌的人重新起头。</p>
            <p>有人出完牌、又没人压得住时，由他的下家接着起头。</p>
            <p>手里只剩一张、又压得过时，必须出。</p>
          </>
        ),
      },
      {
        name: '计分',
        body: (
          <>
            <p>自己首次出牌或不出之前可以<b>报牌</b>，宣布一个人打三个，先报先得。{options?.declareNeedsBoth && '报牌须同时持有 ♠3 和 ♠A。'}第一个出完，其余三家各输 4 倍底分；没拿第一，倒赔每家 4 倍。</p>
            <p>独食时，头游每家收 2 倍，二游收 1 倍，三游赔 1 倍，末游赔 2 倍。</p>
            <p>两人一队时，同伴拿二游，每人赢 2 倍；拿三游，每人赢 1 倍；一头一尾不输不赢。</p>
          </>
        ),
      },
    ],
    [options],
  );
  const [tab, setTab] = useState(0);
  return (
    <Panel title="玩法规则" tone="sea" wide>
      <div className="tabs" role="tablist">
        {tabs.map((item, i) => (
          <button type="button" role="tab" key={item.name} aria-selected={tab === i} onClick={() => (sfx.click(), setTab(i))}>
            {item.name}
          </button>
        ))}
      </div>
      {/* key：翻页就从头看起 */}
      <div className="prose" role="tabpanel" key={tab}>
        {tabs[tab].body}
      </div>
    </Panel>
  );
}

function SettingsPanel() {
  const settings = useStore((s) => s.settings);
  const options = useStore((s) => s.room?.options);
  const replay = useStore((s) => !!s.replay);
  return (
    <Panel title="设置" tone="sea">
      <Slider label="音效" value={settings.sfx} onChange={(sfx) => saveSettings({ sfx })} />
      <Toggle label="角色喊话" on={settings.voice} onChange={(voice) => saveSettings({ voice })} />
      <Toggle label="全屏特写" on={settings.cutscenes} onChange={(cutscenes) => saveSettings({ cutscenes })} />
      <Segments label="画质" value={settings.quality} options={[{ value: 'auto', label: '自动' }, { value: 'high', label: '高' }, { value: 'low', label: '省电' }]} onChange={(quality) => saveSettings({ quality })} />
      {options && !replay && <Speed fast={!!options.fast} onChange={(fast) => void send('speed', { fast })} />}
    </Panel>
  );
}
