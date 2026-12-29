import type { ReactNode } from 'react';
import type { Emote } from '@a3/core';

/** 界面小图标：24 格，圆头粗线加实心块，颜色跟随文字。 */
const ICONS = {
  menu: <><rect x="3.5" y="5" width="17" height="3.4" rx="1.7" /><rect x="3.5" y="10.3" width="17" height="3.4" rx="1.7" /><rect x="3.5" y="15.6" width="11" height="3.4" rx="1.7" /></>,
  chat: <><path d="M12 3.2c5.2 0 9.3 3.3 9.3 7.6s-4.1 7.6-9.3 7.6c-.9 0-1.8-.1-2.6-.3-1.4 1.3-3.2 2.2-5.2 2.5.8-1.1 1.3-2.4 1.4-3.8C3.8 15.4 2.7 13.2 2.7 10.8c0-4.3 4.1-7.6 9.3-7.6Z" /><g fill="var(--hole)"><circle cx="7.9" cy="10.9" r="1.35" /><circle cx="12" cy="10.9" r="1.35" /><circle cx="16.1" cy="10.9" r="1.35" /></g></>,
  gear: <><path d="m10 2.6-.5 2.3c-.6.2-1.1.500-1.6.9L5.7 5 3.7 8.5l1.7 1.6a7.5 7.5 0 0 0 0 1.9 7.5 7.5 0 0 0 0 1.9l-1.7 1.6L5.7 19l2.2-.8c.5.4 1 .700 1.6.900l.5 2.3h4l.5-2.3c.6-.200 1.1-.500 1.6-.900l2.2.8 2-3.5-1.7-1.6a7.5 7.5 0 0 0 0-3.8l1.7-1.6-2-3.5-2.2.8c-.5-.400-1-.700-1.6-.900L14 2.6Z" /><circle cx="12" cy="12" r="3.3" fill="var(--hole)" /></>,
  back: <path d="M13.9 4.3a1.9 1.9 0 0 1 0 2.7L10.5 10.2H19a1.9 1.9 0 0 1 0 3.8h-8.5l3.4 3.1a1.9 1.9 0 0 1-2.6 2.8l-6.9-6.4a1.9 1.9 0 0 1 0-2.8l6.9-6.4a1.9 1.9 0 0 1 2.6 0Z" />,
  close: <path d="M6.3 4.2 12 9.9l5.7-5.7a1.5 1.5 0 0 1 2.1 2.1L14.1 12l5.7 5.7a1.5 1.5 0 0 1-2.1 2.1L12 14.1l-5.7 5.7a1.5 1.5 0 0 1-2.1-2.1L9.9 12 4.2 6.3a1.5 1.5 0 0 1 2.1-2.1Z" />,
  share: <><path d="M7.5 9.5H6a2.5 2.5 0 0 0-2.5 2.5v7A2.5 2.5 0 0 0 6 21.5h12a2.5 2.5 0 0 0 2.5-2.5v-7A2.5 2.5 0 0 0 18 9.5h-1.5" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" /><path d="M12 15V4M7.8 7.2 12 3l4.2 4.2" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round" /></>,
  copy: <><path d="M8.5 3h9A2.5 2.5 0 0 1 20 5.5v9a2.5 2.5 0 0 1-2.5 2.5H17V9.5A2.5 2.5 0 0 0 14.5 7H6V5.5A2.5 2.5 0 0 1 8.5 3Z" opacity=".55" /><rect x="3.5" y="8.5" width="12" height="12.5" rx="2.5" /></>,
  sort: <><rect x="3.5" y="4.5" width="5" height="15" rx="1.6" opacity=".55" /><rect x="9.8" y="7.5" width="5" height="12" rx="1.6" opacity=".78" /><rect x="16.1" y="10.5" width="4.6" height="9" rx="1.6" /></>,
  tidy: <><rect x="7.6" y="3.4" width="8.8" height="13.6" rx="1.8" transform="rotate(-24 12 23)" opacity=".5" /><rect x="7.6" y="3.4" width="8.8" height="13.6" rx="1.8" transform="rotate(24 12 23)" /><rect x="6.8" y="2.6" width="10.4" height="15.2" rx="2.2" fill="var(--hole)" /><rect x="7.6" y="3.4" width="8.8" height="13.6" rx="1.8" opacity=".78" /></>,
  counter: <><path d="M5.5 2.8h13A2.5 2.5 0 0 1 21 5.3v13.4a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 18.7V5.3a2.5 2.5 0 0 1 2.5-2.5Z" /><g fill="var(--hole)"><rect x="6" y="6" width="5" height="3.2" rx="1" /><rect x="13" y="6" width="5" height="3.2" rx="1" /><rect x="6" y="11" width="5" height="3.2" rx="1" /><rect x="13" y="11" width="5" height="3.2" rx="1" /><rect x="6" y="16" width="12" height="2.2" rx="1" /></g></>,
  book: <><path d="M6.5 2.8h11A2.5 2.5 0 0 1 20 5.3v15.9H6.8A2.8 2.8 0 0 1 4 18.400V5.300a2.5 2.5 0 0 1 2.5-2.5Z" /><g fill="var(--hole)"><rect x="7.500" y="6.2" width="9" height="2.2" rx="1" /><rect x="7.500" y="10.200" width="6.500" height="2.2" rx="1" /><rect x="6.500" y="16.200" width="13.500" height="2.2" rx="1" /></g></>,
  robot: <><rect x="4" y="7" width="16" height="12.5" rx="4.2" /><rect x="11" y="3.5" width="2" height="4" rx="1" /><circle cx="12" cy="3.4" r="1.7" /><rect x="1.5" y="10.8" width="2.3" height="5" rx="1.15" /><rect x="20.2" y="10.8" width="2.3" height="5" rx="1.15" /><g fill="var(--hole)"><circle cx="9" cy="12.5" r="1.7" /><circle cx="15" cy="12.5" r="1.7" /><rect x="8.5" y="15.6" width="7" height="1.6" rx=".8" /></g></>,
  door: <><path d="M6 3h8.5A2.5 2.5 0 0 1 17 5.5V8h-2.6V5.6H7.6v12.8h6.8V16H17v2.5a2.5 2.5 0 0 1-2.5 2.5H6a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z" /><path d="M17.2 8.2 21 11.3a.9.9 0 0 1 0 1.4l-3.8 3.1a.9.9 0 0 1-1.5-.7v-1.6h-4.2a1.5 1.5 0 0 1 0-3h4.2V8.9a.9.9 0 0 1 1.5-.7Z" /></>,
  flag: <path d="M5.2 2.5a1.5 1.5 0 0 1 1.5 1.3c4.3-1.9 6.7 2.3 12.2.4.7-.2 1.3.3 1.3 1v8c0 .5-.3.9-.700 1.1-5.3 2.1-8-1.8-12.7-.2V20a1.5 1.5 0 0 1-3 0V4a1.5 1.5 0 0 1 1.4-1.5Z" />,
  bulb: <><path d="M12 2.5a7 7 0 0 1 4.2 12.6c-.6.5-1 1.2-1 1.9H8.8c0-.7-.4-1.4-1-1.9A7 7 0 0 1 12 2.5Z" /><rect x="8.8" y="18" width="6.4" height="1.9" rx=".95" opacity=".75" /><rect x="10" y="20.5" width="4" height="1.5" rx=".75" opacity=".75" /></>,
  check: <path d="M20.3 5.5a1.8 1.8 0 0 1 0 2.6l-9.6 9.7a1.8 1.8 0 0 1-2.6 0L3.7 13.3a1.8 1.8 0 0 1 2.6-2.6l3.1 3.2 8.3-8.4a1.8 1.8 0 0 1 2.6 0Z" />,
  plus: <path d="M12 3.5a1.9 1.9 0 0 1 1.9 1.9v4.7h4.7a1.9 1.9 0 0 1 0 3.8h-4.7v4.7a1.9 1.9 0 0 1-3.8 0v-4.7H5.4a1.9 1.9 0 0 1 0-3.8h4.7V5.4A1.9 1.9 0 0 1 12 3.5Z" />,
  play: <path d="M7 4.3v15.4a1.5 1.5 0 0 0 2.3 1.3l12-7.7a1.5 1.5 0 0 0 0-2.6L9.3 3A1.5 1.5 0 0 0 7 4.3Z" />,
  pause: <><rect x="5" y="3.5" width="5" height="17" rx="1.8" /><rect x="14" y="3.5" width="5" height="17" rx="1.8" /></>,
  next: <><path d="M4 4.8v14.4a1.4 1.4 0 0 0 2.2 1.2l9.8-7.2a1.5 1.5 0 0 0 0-2.4L6.2 3.6A1.4 1.4 0 0 0 4 4.8Z" /><rect x="17" y="3.8" width="3.5" height="16.4" rx="1.5" /></>,
  prev: <><path d="M20 4.8v14.4a1.4 1.4 0 0 1-2.2 1.2L8 13.2a1.5 1.5 0 0 1 0-2.4l9.8-7.2A1.4 1.4 0 0 1 20 4.8Z" /><rect x="3.5" y="3.8" width="3.5" height="16.4" rx="1.5" /></>,
  user: <><circle cx="12" cy="7.8" r="4.7" /><path d="M3.3 20.2c.3-4.2 4-6.7 8.7-6.7s8.4 2.5 8.7 6.7c0 .5-.4.9-.900.9H4.2a.9.9 0 0 1-.900-.9Z" /></>,
  eye: <><path d="M12 5c5 0 8.6 3.7 10 6.3.2.4.2.9 0 1.3C20.6 15.3 17 19 12 19S3.4 15.3 2 12.6a1.4 1.4 0 0 1 0-1.3C3.4 8.7 7 5 12 5Z" /><circle cx="12" cy="12" r="4" fill="var(--hole)" /><circle cx="12" cy="12" r="1.9" /></>,
  cards: <><rect x="3" y="5" width="10.5" height="14.5" rx="2" transform="rotate(-10 8 12)" opacity=".6" /><rect x="9.5" y="4.5" width="11" height="15" rx="2" transform="rotate(8 15 12)" /><path d="M15.3 9.3c-1.5 1.5-2.7 2.4-2.7 3.7 0 1.5 1.7 1.9 2.5.9l-.5 1.9h2l-.4-1.9c.8 1 2.4.6 2.4-.9 0-1.3-1.8-2.2-3.3-3.7Z" fill="var(--hole)" transform="rotate(8 15 12)" /></>,
  mic: <><rect x="8.2" y="2.2" width="7.6" height="12.4" rx="3.8" /><path d="M5.200 11.400a6.800 6.800 0 0 0 13.600 0M12 18.400v2.600M8.400 21.400h7.200" fill="none" stroke="currentColor" strokeWidth="2.3" strokeLinecap="round" /></>,
  micOff: <><g opacity=".75"><rect x="8.2" y="2.2" width="7.6" height="12.4" rx="3.8" /><path d="M5.200 11.400a6.800 6.800 0 0 0 13.600 0M12 18.400v2.600M8.400 21.400h7.200" fill="none" stroke="currentColor" strokeWidth="2.3" strokeLinecap="round" /></g><path d="M3.800 3.600 20.200 20" stroke="var(--hole)" strokeWidth="5.6" strokeLinecap="round" /><path d="M3.800 3.600 20.200 20" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" /></>,
  waves: <><path d="M5.2 9.6 8.1 12l-2.900 2.400Z" stroke="currentColor" strokeWidth="2.700" strokeLinejoin="round" /><path d="M11.200 7.400a6.600 6.600 0 0 1 0 9.200M15.400 3.900a11.600 11.600 0 0 1 0 16.200" fill="none" stroke="currentColor" strokeWidth="2.700" strokeLinecap="round" /></>,
  sound: <><path d="M3.700 8.700h3.200l4.700-4.100a1.100 1.100 0 0 1 1.800.8v13.200a1.100 1.100 0 0 1-1.800.8l-4.700-4.100H3.700a1.300 1.300 0 0 1-1.300-1.300v-4a1.300 1.300 0 0 1 1.300-1.300Z" /><path d="M16.400 8.900a4.400 4.400 0 0 1 0 6.200M18.900 6.300a8.100 8.100 0 0 1 0 11.400" fill="none" stroke="currentColor" strokeWidth="2.200" strokeLinecap="round" /></>,
  soundOff: <><g opacity=".75"><path d="M3.700 8.700h3.200l4.700-4.100a1.100 1.100 0 0 1 1.800.8v13.200a1.100 1.100 0 0 1-1.800.8l-4.700-4.100H3.700a1.300 1.300 0 0 1-1.300-1.300v-4a1.300 1.300 0 0 1 1.300-1.300Z" /><path d="M16.400 8.900a4.400 4.400 0 0 1 0 6.200M18.900 6.300a8.100 8.100 0 0 1 0 11.400" fill="none" stroke="currentColor" strokeWidth="2.200" strokeLinecap="round" /></g><path d="M3.800 3.600 20.200 20" stroke="var(--hole)" strokeWidth="5.6" strokeLinecap="round" /><path d="M3.800 3.600 20.200 20" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" /></>,
  mute: <><path d="M3.700 8.700h3.200l4.700-4.100a1.100 1.100 0 0 1 1.800.8v13.200a1.100 1.100 0 0 1-1.800.8l-4.700-4.100H3.700a1.300 1.300 0 0 1-1.300-1.300v-4a1.300 1.300 0 0 1 1.300-1.300Z" /><path d="m16.600 9.400 5.200 5.200M21.800 9.400l-5.200 5.200" stroke="currentColor" strokeWidth="2.400" strokeLinecap="round" /></>,
} satisfies Record<string, ReactNode>;
export type IconName = keyof typeof ICONS;

export const Icon = ({ name }: { name: IconName }) => (
  <svg className="icon" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
    {ICONS[name]}
  </svg>
);

/** 倒计时外圈。ratio 1 → 0。 */
export function Clock({ seconds, ratio, small = false, hot = seconds <= 5 }: { seconds: number; ratio: number; small?: boolean; hot?: boolean }) {
  return (
    <span className={`clock ${hot ? 'hot' : ''} ${small ? 'small' : ''}`} role="timer" aria-label={`剩余 ${seconds} 秒`}>
      <svg viewBox="0 0 64 66" aria-hidden="true" fill="none" strokeLinecap="round">
        <path d="M16 14 9.5 8.500M48 14l6.5-5.500" stroke="var(--line)" strokeWidth="10" />
        <path d="M16 14 9.5 8.500M48 14l6.5-5.500" stroke="#e5553f" strokeWidth="4.600" />
        <circle cx="32" cy="38" r="26" fill="var(--line)" />
        <circle cx="32" cy="34" r="25" fill="#fff8ea" />
        <circle cx="32" cy="34" r="19.500" stroke="#f0d6a2" strokeWidth="8" />
        <circle cx="32" cy="34" r="19.500" stroke={hot ? '#e5553f' : '#ffc93c'} strokeWidth="8" strokeLinecap="butt" pathLength="1" strokeDasharray={`${Math.max(0, ratio)} 1`} transform="rotate(-90 32 34)" />
        <circle cx="32" cy="34" r="25" stroke="var(--line)" strokeWidth="3.600" />
        <circle cx="32" cy="34" r="15" stroke="var(--line)" strokeWidth="1.800" opacity=".35" />
      </svg>
      <b>{seconds}</b>
    </span>
  );
}

// ---------------------------------------------------------------- 表情贴纸

const face = (skin: [string, string], inner: ReactNode, outer: ReactNode = null) => (
  <>
    <circle cx="50" cy="53" r="40" fill={skin[1]} />
    <circle cx="50" cy="50" r="40" fill={skin[0]} />
    <path d="M22 34a33 33 0 0 1 22-17" stroke="#fff" strokeWidth="6" strokeLinecap="round" fill="none" opacity=".75" />
    <ellipse cx="25" cy="60" rx="8" ry="5" fill="#ff7a6b" opacity=".5" />
    <ellipse cx="75" cy="60" rx="8" ry="5" fill="#ff7a6b" opacity=".5" />
    {inner}
    {outer}
  </>
);
const ink = { stroke: '#4a2f1d', strokeWidth: 5, strokeLinecap: 'round', strokeLinejoin: 'round' } as const;
const line = { ...ink, fill: 'none' } as const;
const sun: [string, string] = ['#ffd84a', '#f0a51c'];
const EMOTE_ART: Record<Emote, ReactNode> = {
  laugh: face(sun, <><path d="M26 45c3-8 13-8 16 0M58 45c3-8 13-8 16 0" {...line} /><path d="M28 57h44c0 15-9 24-22 24s-22-9-22-24Z" fill="#8d2b22" stroke="#4a2f1d" strokeWidth="4" strokeLinejoin="round" /><path d="M37 74c5-6 21-6 26 0-7 9-19 9-26 0Z" fill="#ff8a7a" /><path d="M32 59h36v5H32Z" fill="#fff" /></>, <><path d="M12 48c-7 7-10 13-5 17s11-2 11-11ZM88 48c7 7 10 13 5 17s-11-2-11-11Z" fill="#6fd0ff" stroke="#2f8fd0" strokeWidth="2.5" /></>),
  cry: face(sun, <><path d="M25 41c5 4 13 4 17-1M58 40c4 5 12 5 17 1" {...line} /><path d="M28 47h12v34c0 5-12 5-12 0ZM60 47h12v34c0 5-12 5-12 0Z" fill="#7bd6ff" opacity=".9" /><path d="M41 72c3-8 15-8 18 0" {...line} /></>, <path d="M22 88c10-6 46-6 56 0" stroke="#7bd6ff" strokeWidth="7" strokeLinecap="round" />),
  angry: face(['#ff8a5c', '#d8482a'], <><path d="m24 34 19 9M76 34l-19 9" {...line} strokeWidth="6" /><circle cx="35" cy="50" r="5" fill="#4a2f1d" /><circle cx="65" cy="50" r="5" fill="#4a2f1d" /><path d="M34 74c4-9 28-9 32 0-6 3-26 3-32 0Z" fill="#fff" {...ink} strokeWidth="4" /><path d="M43 68v8M50 67v10M57 68v8" stroke="#4a2f1d" strokeWidth="2.5" /></>, <path d="m76 10 5 9 10-1-6 8 5 9-10-2-6 7-2-10-9-4 9-5Z" fill="#ff4a3a" stroke="#fff" strokeWidth="2.5" strokeLinejoin="round" />),
  cool: face(sun, <><path d="M14 40h72" {...line} strokeWidth="6" /><path d="M19 40h28v6c0 9-6 14-13 14s-15-5-15-14ZM53 40h28v6c0 9-8 14-15 14s-13-5-13-14Z" fill="#2c2440" /><path d="m25 45 8-3-9 12ZM59 45l8-3-9 12Z" fill="#8f86c9" /><path d="M36 71c9 6 21 4 29-4" {...line} /></>),
  like: face(sun, <><path d="M26 44c4-7 12-7 15 0" {...line} /><path d="m59 41 13 4-13 5" {...line} /><path d="M32 60c4 14 24 15 30 2" {...line} /></>, <><path d="M62 74c0-3 2-5 5-5l5-14c1-4 8-4 8 2l-1 9h10c4 0 6 3 5 6l-4 15c-1 4-4 6-8 6H68c-4 0-6-2-6-6Z" fill="#ffe28a" stroke="#4a2f1d" strokeWidth="4" strokeLinejoin="round" /></>),
  sweat: face(sun, <><circle cx="35" cy="46" r="5" fill="#4a2f1d" /><circle cx="65" cy="46" r="5" fill="#4a2f1d" /><path d="M27 34c4-4 9-5 13-4M73 34c-4-4-9-5-13-4" {...line} strokeWidth="4" /><path d="m33 68 7-4 7 5 7-5 7 5 6-4" {...line} /></>, <path d="M80 12c8 12 12 18 12 24a12 12 0 0 1-24 0c0-6 5-13 12-24Z" fill="#7bd6ff" stroke="#fff" strokeWidth="3" />),
  love: face(['#ffc6cf', '#f0798f'], <><path d="M34 57c-10-7-15-11-15-17 0-8 11-10 15-3 4-7 15-5 15 3 0 6-5 10-15 17ZM66 57c-10-7-15-11-15-17 0-8 11-10 15-3 4-7 15-5 15 3 0 6-5 10-15 17Z" fill="#ff3d5e" stroke="#b3143a" strokeWidth="2.5" /><path d="M35 66c5 11 25 11 30 0Z" fill="#8d2b22" {...ink} strokeWidth="4" /></>),
  shock: face(['#bfe3ff', '#6da6dc'], <><circle cx="33" cy="44" r="11" fill="#fff" stroke="#4a2f1d" strokeWidth="4" /><circle cx="67" cy="44" r="11" fill="#fff" stroke="#4a2f1d" strokeWidth="4" /><circle cx="33" cy="45" r="3.5" fill="#4a2f1d" /><circle cx="67" cy="45" r="3.5" fill="#4a2f1d" /><ellipse cx="50" cy="73" rx="9" ry="12" fill="#5b2030" stroke="#4a2f1d" strokeWidth="4" /></>, <path d="M22 16v10M34 9v11M46 7v11" stroke="#5a86c0" strokeWidth="4.5" strokeLinecap="round" />),
};
export const EmoteFace = ({ emote }: { emote: Emote }) => (
  <svg className="emote" viewBox="0 0 100 100" aria-hidden="true">
    {EMOTE_ART[emote]}
  </svg>
);
export const EMOTE_NAMES: Record<Emote, string> = { laugh: '大笑', cry: '大哭', angry: '生气', cool: '耍酷', like: '点赞', sweat: '冒汗', love: '喜欢', shock: '震惊' };

// ---------------------------------------------------------------- 标志

const SPADE = 'M50 6C36 27 12 38 12 60c0 17 19 24 32 12-1 10-5 17-12 22h36c-7-5-11-12-12-22 13 12 32 5 32-12C88 38 64 27 50 6Z';
const LogoCard = ({ rank, turn, x, fill }: { rank: string; turn: number; x: number; fill: string }) => (
  <g transform={`translate(${x} 8) rotate(${turn} 60 84)`} strokeWidth="6" stroke="var(--line)">
    <rect width="120" height="166" rx="14" fill={fill} />
    <text x="14" y="50" fontFamily="'Baloo 2'" fontWeight="800" fontSize="50" fill="#2b2a33" stroke="none">{rank}</text>
    <path d={SPADE} transform="translate(56 14) scale(.52)" fill="#2b2a33" stroke="none" />
  </g>
);
const SIGN = 'M74 100C190 92 420 106 566 96C578 95 584 101 583 113C580 160 588 210 585 252C584 265 578 270 565 270C420 262 230 278 76 268C63 267 58 261 59 248C63 200 54 160 57 116C58 104 63 101 74 100Z';
const lettering = { strokeLinejoin: 'round', textAnchor: 'middle', style: { paintOrder: 'stroke' } } as const;
const LETTERS = [
  { text: 'A3', x: 194, y: 230, size: 176, font: "'Baloo 2'", weight: 800, fill: 'url(#lg-sun)' },
  { text: '地主', x: 440, y: 230, size: 146, font: "'ZCOOL KuaiLe','PingFang SC','Microsoft YaHei'", weight: 400, fill: 'url(#lg-cream)' },
];

/** 主标志：两根绳子吊着的大船牌，漆着「A3 地主」，两张身份牌从后面探出头。 */
export const Logo = () => (
  <svg className="logo" viewBox="0 0 640 320" role="img" aria-label="茂名 A3 地主" fill="none" strokeLinecap="round" strokeLinejoin="round">
    <defs>
      <linearGradient id="lg-sun" x2="0" y2="1">
        <stop offset=".56" stopColor="#ffdc63" /><stop offset=".56" stopColor="#fbb52f" />
      </linearGradient>
      <linearGradient id="lg-cream" x2="0" y2="1">
        <stop offset=".56" stopColor="#fffaf0" /><stop offset=".56" stopColor="#ffe3ae" />
      </linearGradient>
    </defs>
    {['M112 122L126 -420', 'M530 118L516 -420'].map((rope) => (
      <g key={rope}>
        <path d={rope} stroke="var(--line)" strokeWidth="16" />
        <path d={rope} stroke="#f0dcae" strokeWidth="9" />
        <path d={rope} stroke="#b98a4c" strokeWidth="9" strokeDasharray="3 11" strokeLinecap="butt" />
      </g>
    ))}
    <LogoCard rank="3" turn={-15} x={196} fill="#ffe28a" />
    <LogoCard rank="A" turn={11} x={318} fill="#fffaf0" />
    <path d={SIGN} transform="translate(0 13)" fill="#93572b" stroke="var(--line)" strokeWidth="8" />
    <path d={SIGN} fill="#e5553f" />
    <path d={`M58 212${' q20.300 15 40.600 0'.repeat(13)}C586.200 230 585.800 242 585 252C584 265 578 270 565 270C420 262 230 278 76 268C63 267 58 261 59 248C60.500 236 59.500 224 58 212Z`} fill="#b93722" />
    <path d="M552 97L580 101L583 126L570 118L566 106ZM59 246L70 240L78 252L94 262L90 269L64 266Z" fill="#dca566" />
    <path d="M92 128C210 116 330 136 470 122M120 190C250 182 390 200 560 180M500 146L560 143" stroke="var(--line)" strokeWidth="3" opacity=".16" />
    <path d="M150 111L262 113M282 113.500L304 114" stroke="#fff" strokeWidth="6" opacity=".7" />
    <path d={SIGN} stroke="var(--line)" strokeWidth="8" />
    {[112, 530].map((x) => (
      <g key={x}>
        <circle cx={x} cy={x < 300 ? 124 : 120} r="11" fill="#5b2a18" stroke="var(--line)" strokeWidth="5" />
        <path d={`M${x - 9} ${x < 300 ? 112 : 108}q9 -8 18 0`} stroke="#f0dcae" strokeWidth="7" />
      </g>
    ))}
    {LETTERS.map(({ text, x, y, size, font, weight, fill }) => (
      <g key={text} {...lettering} fontFamily={font} fontWeight={weight} fontSize={size}>
        <text x={x} y={y + 9} stroke="var(--line)" strokeWidth="27" fill="var(--line)">{text}</text>
        <text x={x} y={y} stroke="var(--line)" strokeWidth="25" fill={fill}>{text}</text>
      </g>
    ))}
    <g transform="rotate(-8 96 70)">
      <path d="M30 40C70 36 120 44 170 38L154 63L172 88C120 92 74 84 28 90C32 72 26 58 30 40Z" fill="#fff8e4" stroke="var(--line)" strokeWidth="6" />
      <text x="92" y="77" textAnchor="middle" fontFamily="'ZCOOL KuaiLe','PingFang SC','Microsoft YaHei'" fontSize="37" fill="#b93722">茂名</text>
    </g>
    <path d="M578 232C582 243 586 247 598 248C608 249 609 257 601 263C592 270 591 275 594 286C597 296 589 301 581 295C571 288 566 288 556 294C547 299 540 293 544 283C548 272 547 267 539 260C531 253 534 245 544 246C556 247 561 244 566 233C570 224 575 223 578 232Z" fill="#ff9b6a" stroke="var(--line)" strokeWidth="6" />
    <path d="M572 250L572 266M572 266L558 276M572 266L587 277" stroke="#ffd6b4" strokeWidth="5" strokeDasharray="1 9" />
  </svg>
);

/** 面板标题：横着绷开的一条布幅。 */
export const Ribbon = ({ children, tone = 'coral' }: { children: ReactNode; tone?: 'coral' | 'gold' | 'sea' | 'dusk' }) => (
  <div className={`ribbon ${tone}`}>
    <svg className="paint" viewBox="0 0 400 84" preserveAspectRatio="none" aria-hidden="true">
      <path className="tail" d="M5 28C28 26 52 28 76 25.500V77C52 79 28 77 4 79.500L22 53ZM395 28C372 26 348 28 324 25.500V77C348 79 372 77 396 79.500L378 53Z" />
      <path className="turn" d="M39 69L76 77V58ZM361 69L324 77V58Z" />
      <path className="face" d="M39 9Q200 -4 361 9C362.500 30 360 50 361.500 70Q200 57 38.500 70C40 50 37.500 30 39 9Z" />
      <path className="shade" d="M38.600 55Q200 42 361.200 55L361.500 70Q200 57 38.500 70Z" />
      <path className="stitch" d="M48 17Q200 4.500 352 17" />
      <path className="rim" d="M39 9Q200 -4 361 9C362.500 30 360 50 361.500 70Q200 57 38.500 70C40 50 37.500 30 39 9Z" />
    </svg>
    <h2>{children}</h2>
  </div>
);
