import { useEffect, useId, useRef, useState, type ButtonHTMLAttributes, type InputHTMLAttributes, type PointerEvent, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { PORTRAITS } from '../art.ts';
import { sfx } from '../audio.ts';
import { now, set } from '../store.ts';
import { Icon, Ribbon, type IconName } from './icons.tsx';
import { Cap, Lifebuoy, Slab } from './paint.tsx';

type Tone = 'gold' | 'sea' | 'coral' | 'felt' | 'cream' | 'glass';

interface BtnProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  tone?: Tone;
  size?: 's' | 'm' | 'l';
  icon?: IconName;
  busy?: boolean;
}
export function Btn({ tone = 'sea', size = 'm', icon, busy, children, className = '', onClick, disabled, ...rest }: BtnProps) {
  return (
    <button
      type="button"
      {...rest}
      disabled={disabled || busy}
      className={`btn ${tone} ${size} ${busy ? 'busy' : ''} ${className}`}
      onClick={(event) => {
        sfx.click();
        onClick?.(event);
      }}
    >
      <Slab />
      {icon && <Icon name={icon} />}
      {children !== undefined && <span>{children}</span>}
    </button>
  );
}

/** 圆形图标按钮，必须带文字说明给读屏。 */
export function Round({ icon, label, on, badge, className = '', onClick, ...rest }: { icon: IconName; label: string; on?: boolean; badge?: ReactNode } & ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button
      type="button"
      {...rest}
      aria-label={label}
      title={label}
      aria-pressed={on}
      className={`round ${on ? 'on' : ''} ${className}`}
      onClick={(event) => {
        sfx.click();
        onClick?.(event);
      }}
    >
      <Cap />
      <Icon name={icon} />
      {badge}
    </button>
  );
}

const closeModal = () => set({ modal: null });

/** 绷在竹竿架子上的帆布面板。点遮罩或按 Esc 关闭；焦点进面板、关掉后还回去。 */
export function Panel({ title, tone, wide, children, onClose = closeModal, locked }: { title: string; tone?: 'coral' | 'gold' | 'sea' | 'dusk'; wide?: boolean; children: ReactNode; onClose?: () => void; locked?: boolean }) {
  const box = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    box.current?.focus({ preventScroll: true });
    const key = (event: KeyboardEvent) => {
      // 面板里又开了一个面板时，只关最上面的
      if (event.key === 'Escape' && !locked && [...document.querySelectorAll('.veil > .panel')].at(-1) === box.current) close.current();
    };
    addEventListener('keydown', key);
    return () => {
      removeEventListener('keydown', key);
      before?.focus?.({ preventScroll: true });
    };
  }, [locked]);
  // 挂到最外层：面板可能从带位移的名牌里打开，留在原地会以名牌为参照定位。
  return createPortal(
    <div className="veil" onPointerDown={(event) => event.target === event.currentTarget && !locked && onClose()}>
      <div className={`panel ${wide ? 'wide' : ''}`} role="dialog" aria-modal="true" aria-label={title} tabIndex={-1} ref={box}>
        <Ribbon tone={tone}>{title}</Ribbon>
        <div className="paper">{children}</div>
        {!locked && <Round icon="close" label="关闭" className="shut" onClick={onClose} />}
      </div>
    </div>,
    document.getElementById('root')!,
  );
}

/** ring：自己的头像套在救生圈里。 */
export const Avatar = ({ id, grey, ring }: { id: string; grey?: boolean; ring?: boolean }) => (
  <span className={`avatar ${grey ? 'grey' : ''} ${ring ? 'ringed' : ''}`}>
    <img src={PORTRAITS[id] ?? PORTRAITS.deepseek} alt="" draggable={false} />
    {ring && <Lifebuoy />}
  </span>
);

/** 大数用万、亿来写；from 是从多大开始用万。 */
export const short = (value: number, from = 1e5): string =>
  Math.abs(value) >= 1e8 ? `${(value / 1e8).toFixed(1).replace(/\.0$/, '')}亿` : Math.abs(value) >= from ? `${(value / 1e4).toFixed(1).replace(/\.0$/, '')}万` : value.toLocaleString('en-US');
export const signed = (value: number, from?: number): string => (value > 0 ? `+${short(value, from)}` : short(value, from));

export function Segments<T extends string | number | boolean>({ label, value, options, onChange }: { label: string; value: T; options: readonly { value: T; label: string }[]; onChange: (value: T) => void }) {
  return (
    <div className="row">
      <span className="name">{label}</span>
      <div className="segments" role="radiogroup" aria-label={label}>
        {options.map((option) => (
          <button
            type="button"
            key={String(option.value)}
            role="radio"
            aria-checked={option.value === value}
            onClick={() => {
              sfx.click();
              onChange(option.value);
            }}
          >
            {option.label}
          </button>
        ))}
      </div>
    </div>
  );
}

export function Toggle({ label, note, on, onChange }: { label: string; note?: string; on: boolean; onChange: (on: boolean) => void }) {
  return (
    <div className="row">
      <span className="name">
        {label}
        {note && <small>{note}</small>}
      </span>
      <button
        type="button"
        role="switch"
        aria-checked={on}
        aria-label={label}
        className="toggle"
        onClick={() => {
          sfx.click();
          onChange(!on);
        }}
      >
        <i />
      </button>
    </div>
  );
}

export function Slider({ label, value, onChange }: { label: string; value: number; onChange: (value: number) => void }) {
  // 画面转了 90 度时，安卓不肯从音量条上起滑，自己带着页面滚
  const drag = useRef<{ x: number; y: number; top: number; page: Element; going: boolean } | null>(null);
  const start = ({ currentTarget, pointerType, clientX: x, clientY: y }: PointerEvent<HTMLElement>) => {
    const page = currentTarget.closest('.paper');
    drag.current = page && pointerType === 'touch' && document.documentElement.classList.contains('turned') ? { x, y, top: page.scrollTop, page, going: false } : null;
  };
  const move = ({ clientX, clientY }: PointerEvent) => {
    const at = drag.current;
    if (!at) return;
    const [dx, dy] = [Math.abs(clientX - at.x), Math.abs(clientY - at.y)];
    if (!at.going && dx > 8 && dx >= dy) drag.current = null;
    else if (at.going || dy > 8) {
      at.going = true;
      at.page.scrollTop = at.top + at.y - clientY;
    }
  };
  return (
    <label className="row" onPointerDown={start} onPointerMove={move} onPointerUp={() => (drag.current = null)} onPointerCancel={() => (drag.current = null)}>
      <span className="name">{label}</span>
      <input className="slider" type="range" min={0} max={1} step={0.05} value={value} style={{ '--fill': `${value * 100}%` } as never} onChange={(event) => onChange(Number(event.target.value))} />
    </label>
  );
}

export function Field({ label, error, ...rest }: { label: string; error?: string } & InputHTMLAttributes<HTMLInputElement>) {
  const id = useId();
  return (
    <div className="field">
      <label htmlFor={id}>{label}</label>
      <input id={id} {...rest} aria-invalid={!!error} />
      {error && <em>{error}</em>}
    </div>
  );
}

export const Empty = ({ children }: { children: ReactNode }) => <p className="empty">{children}</p>;

/** 每 ms 毫秒重新渲染一次，返回当前牌局时间。 */
export function useNow(ms = 250, on = true): number {
  const [time, setTime] = useState(now);
  useEffect(() => {
    if (!on) return;
    setTime(now());
    const timer = setInterval(() => setTime(now()), ms);
    return () => clearInterval(timer);
  }, [ms, on]);
  return time;
}

/** 载入一次数据，失败可以重试。 */
export function useLoad<T>(load: () => Promise<T>): { data: T | null; error: string | null; retry: () => void } {
  const [state, setState] = useState<{ data: T | null; error: string | null }>({ data: null, error: null });
  const [round, setRound] = useState(0);
  const latest = useRef(load);
  latest.current = load;
  useEffect(() => {
    let live = true;
    setState({ data: null, error: null });
    latest
      .current()
      .then((data) => live && setState({ data, error: null }))
      .catch((error: Error) => live && setState({ data: null, error: error.message }));
    return () => {
      live = false;
    };
  }, [round]);
  return { ...state, retry: () => setRound((n) => n + 1) };
}
