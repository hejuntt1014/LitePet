import { useEffect, useRef, useState } from 'react';
import { closeReplay, show } from '../replay.ts';
import { useStore } from '../store.ts';
import { Btn, Round } from './kit.tsx';
import { Board, Label } from './paint.tsx';

const SPEEDS = [1, 2, 4] as const;

/** 回放控制条：播放、逐步、拖动、倍速。 */
export function ReplayBar() {
  const step = useStore((s) => s.step)!;
  // 特写播放、看规则的时候停下来，免得没看完就翻到下一手
  const hold = useStore((s) => !!s.cut || !!s.modal || s.hidden || s.paused);
  const [playing, setPlaying] = useState(true);
  const [speed, setSpeed] = useState<(typeof SPEEDS)[number]>(1);
  const latest = useRef(step);
  latest.current = step;
  const end = step.at >= step.total;
  useEffect(() => {
    if (!playing || end || hold) return;
    const timer = setTimeout(() => show(latest.current.at + 1, true), 1500 / speed);
    return () => clearTimeout(timer);
  }, [playing, end, hold, speed, step.at]);
  return (
    <div className="replay-bar">
      <Board />
      <Round icon="prev" label="上一步" disabled={step.at === 0} onClick={() => (setPlaying(false), show(step.at - 1, false))} />
      <Round icon={playing && !end ? 'pause' : 'play'} label={playing && !end ? '暂停' : '播放'} onClick={() => (end ? (show(0, false), setPlaying(true)) : setPlaying(!playing))} />
      <Round icon="next" label="下一步" disabled={end} onClick={() => (setPlaying(false), show(step.at + 1, true))} />
      <input
        className="slider"
        type="range"
        min={0}
        max={step.total}
        value={step.at}
        aria-label="回放进度"
        style={{ '--fill': `${(step.at / Math.max(1, step.total)) * 100}%` } as never}
        onChange={(event) => {
          setPlaying(false);
          show(Number(event.target.value), false);
        }}
      />
      <span className="at">
        {step.at}/{step.total}
      </span>
      <button type="button" className="chip" onClick={() => setSpeed(SPEEDS[(SPEEDS.indexOf(speed) + 1) % SPEEDS.length])}>
        <Label />
        {speed}×
      </button>
      <Btn tone="coral" size="s" onClick={closeReplay}>
        退出
      </Btn>
    </div>
  );
}
