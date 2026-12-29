import type { Emote } from '@a3/core';
import { angry, STAMP_SECONDS, type StampPose } from './angry.ts';
import type { V3 } from './arms.ts';
import type { FaceName } from './face.ts';
import { palmAxis, type Hand } from './hands.ts';
import { scratchMotion } from './scratch.ts';

/**
 * 角色的动作和情绪：每个动作在时刻 t（秒）给出一帧要去的姿势，puppet.ts 用弹簧追过去，所以会冲过头再弹回来。
 * 立绘是斜着站的，一律当成脸朝画面左边来写（坐在另一侧时整个人镜像）：
 *   far 离镜头远的那只手，在画面左边，出牌、比划都靠它；near 离镜头近的那只，端牌、叉腰。
 * 编动作的规矩：姿势照参考图摆到位，每个动作先往反方向蓄力再出去；头、肩、胯各往各的方向歪，别站成一根棍。
 */
export type Clip = 'idle' | 'think' | 'play' | 'slam' | 'pass' | 'declare' | 'win' | 'lose' | 'shock' | 'cheer' | Emote;
export type Mood = 'normal' | 'happy' | 'sad' | 'smug';

/** 从手里的扇面取牌，以及普通出牌、特写里牌离手的时刻。 */
export const PICKUP_MS = 240;
export const RELEASE_MS = 720;
export const SLAM_MS = 820;
/** 一次性动作的长度（秒），放完回到待机。 */
export const WIPE_SECONDS = 2.24;
export const LENGTH: Partial<Record<Clip, number>> = { play: 1.35, slam: 3, pass: 1.6, declare: 2.4, shock: 1.2, cheer: 1.7, laugh: 2.3, cry: WIPE_SECONDS, angry: STAMP_SECONDS, cool: 2.5, like: 2.1, sweat: 2.3, love: 2.4 };

/** 一条胳膊：手腕在肩膀的右边、下边、前边多远（1 是整条胳膊的长度），做什么手势。 */
export interface Limb {
  at: V3;
  hand: Hand;
  /** 手比参考图里再转几度，顺时针为正。 */
  spin?: number;
  /** 胳膊肘往哪边拐。 */
  elbow?: V3;
  /** 触及面部时，即使小臂在画面上接近伸直，掌心也要盖在脸前。 */
  front?: boolean;
  /** 手还垂在身旁时，沿同侧圆弧抬腕。 */
  liftFromSide?: boolean;
  /** 抬手时袖口向肘部回收的程度。 */
  exposed?: number;
  /** 已知腕点时，小臂在画面的朝向（度）。 */
  bearing?: number;
}

/** 一帧姿势，角度用度。 */
export interface Pose {
  x: number;
  y: number;
  /** 整个人以脚为支点倒。 */
  roll: number;
  /** 胯往旁边挪、往下沉，脚留在原地。 */
  hip: number;
  crouch: number;
  /** 上半身从胯开始弯，正数往画面右。 */
  lean: number;
  /** 竖向拉伸，1 是原样；横向自动反向补偿。 */
  tall: number;
  /** 耸肩。 */
  shrug: number;
  /** 歪头，正数头顶往画面右倒。 */
  tilt: number;
  /** 转头：负数再往侧面转，正数转向镜头。 */
  yaw: number;
  /** -1 低头，1 抬头。 */
  pitch: number;
  /** 抬脚：往后踢多少度。 */
  kickL: number;
  kickR: number;
  /** 前脚掌着地，脚跟抬起的幅度。 */
  tiptoe: number;
  lookX: number;
  lookY: number;
}
export const REST: Pose = { x: 0, y: 0, roll: 0, hip: 0, crouch: 0, lean: 0, tall: 1, shrug: 0, tilt: 0, yaw: 0, pitch: 0, kickL: 0, kickR: 0, tiptoe: 0, lookX: 0, lookY: 0 };

export interface Act extends Partial<Pose> {
  /** 叉腰跺脚的抬膝、外伸、落地和衣摆惯性。 */
  stamp?: StampPose;
  delivery?: Delivery;
  /** 托腮转为指向时，食指从蜷曲到伸直。 */
  pointProgress?: number;
  /** 指定闭眼程度，优先于自然眨眼。 */
  blink?: number;
  far?: Limb;
  near?: Limb;
  face?: FaceName;
  /** 笑或喊的时候嘴一张一合的幅度。 */
  flap?: number;
  /** 跟随目标的快慢，数值越大越干脆。 */
  snap?: number;
  /** 头边的漫画符号。 */
  sign?: 'gloom' | 'spark' | 'dots' | 'bang' | 'puff' | 'star' | 'heart' | 'sweat';
}
/** 手要碰到的地方。 */
export type Spot = 'cheek' | 'chin' | 'mouth' | 'eye' | 'brow' | 'waist' | 'chest' | 'fan' | 'down';
/** 按这个角色的身材，算出手要碰到某处时手腕该在哪。dx、dy 是再挪几个画稿单位，z 是手离身体多远。 */
export type Touch = (side: 'far' | 'near', spot: Spot, hand: Hand, more?: { dx?: number; dy?: number; z?: number; spin?: number; elbow?: V3; index?: number }) => Limb;

export const wave = (t: number, hz: number, phase = 0) => Math.sin((t * hz + phase) * Math.PI * 2);
export const smooth = (a: number, b: number, t: number) => {
  const k = Math.min(1, Math.max(0, (t - a) / (b - a)));
  return k * k * (3 - 2 * k);
};
/** 抛物线跳跃：0→1→0。 */
const hop = (t: number) => (t <= 0 || t >= 1 ? 0 : 4 * t * (1 - t));
/** 0→1→0 的平滑鼓包。 */
const bump = (a: number, b: number, t: number) => (t <= a || t >= b ? 0 : Math.sin(((t - a) / (b - a)) * Math.PI) ** 2);
const nudge = (limb: Limb, x: number, y: number, z = 0, spin = 0): Limb => ({ ...limb, at: [limb.at[0] + x, limb.at[1] + y, limb.at[2] + z], spin: (limb.spin ?? 0) + spin });

/** 照参考图摆好的胳膊。 */
export const ARMS = {
  /** 立绘上的样子：胳膊斜着伸直，手往外翘；近的手朝前一点，远的朝后一点。每个人的角度在 rigs.mjs 里。 */
  farRest: { at: [-0.609, 0.78, -0.142], hand: 'stillFar', elbow: [-1, 0.1, -0.5] },
  nearRest: { at: [0.554, 0.803, 0.224], hand: 'stillNear', elbow: [1, 0.1, -0.5] },
  /** 没精打采地垂着。 */
  farDroop: { at: [-0.42, 0.88, 0.05], hand: 'rest', elbow: [-1, 0.1, -0.5] },
  nearDroop: { at: [0.4, 0.88, 0.08], hand: 'rest', elbow: [1, 0.1, -0.5] },
  /** 近手往旁边一搭，手指张开。 */
  airy: { at: [0.68, 0.74, 0.12], hand: 'airy', elbow: [0.9, 0.3, -0.5] },
  offer: { at: [0.72, 0.66, 0.16], hand: 'offer', elbow: [0.9, 0.4, -0.5] },
  /** 两指夹牌，举在脸边上。 */
  show: { at: [-0.52, 0.12, 0.62], hand: 'card', elbow: [-0.8, 0.9, 0.1] },
  /** 牌甩出去之后。 */
  toss: { at: [-0.8, -0.04, 0.62], hand: 'toss', elbow: [-0.5, 0.9, 0] },
  /** 掌心托着。 */
  tray: { at: [-0.58, 0.18, 0.66], hand: 'tray', elbow: [-0.6, 0.9, 0] },
  /** 牌平放在掌心里递过来。 */
  serve: { at: [-0.45, 0.22, 0.68], hand: 'pinch', elbow: [-0.8, 0.8, 0] },
  /** 低低地递过来。 */
  low: { at: [-0.24, 0.6, 0.56], hand: 'low', elbow: [-1, 0.2, 0] },
  /** 手软软地垂在身前，牌从手指头底下掉下去。 */
  limp: { at: [-0.16, 0.26, 0.72], hand: 'limp', elbow: [-1, 0.25, 0.2] },
  /** 掌心朝前摊开。 */
  farOpen: { at: [-0.42, 0.52, 0.64], hand: 'open', elbow: [-1, 0.3, 0] },
  nearOpen: { at: [0.36, 0.56, 0.62], hand: 'open', elbow: [1, 0.3, 0] },
  wave: { at: [-0.6, -0.6, 0.3], hand: 'wave', elbow: [-1, 0.5, 0.1] },
  punch: { at: [-0.62, -0.66, 0.3], hand: 'fist', elbow: [-1, 0.5, 0.1] },
  point: { at: [-0.86, -0.16, 0.4], hand: 'point', elbow: [-0.4, 0.9, 0], spin: -26 },
  /** 竖着大拇指往前一送。 */
  thumb: { at: [-0.56, 0.06, 0.62], hand: 'thumb', elbow: [-0.6, 0.9, 0] },
} satisfies Record<string, Limb>;

/** 叉腰：胳膊肘往外拐，小臂贴着身子。 */
const HIP = { z: 0.12, spin: -12, elbow: [1, 0.05, -0.2] as V3 };

/** 拳头举到肩前，肘尖向下。两边手稿相互镜像，旋转方向也相反。 */
const clenched = (side: -1 | 1, y: number, shake = 0): Limb => ({
  at: [0.33 * side, y, 0.43],
  elbow: [0.5 * side, 1, 0.1],
  hand: 'fist',
  spin: -side * (48 + shake),
  front: true,
});

/** 落地时先把举在肩前的拳头沿肋侧放下，再在腰部松开手指。 */
function lowerFist(t: number, touch: Touch): Limb {
  const to = touch('near', 'waist', 'hip', HIP);
  const k = smooth(0.58, 0.98, t);
  if (k === 1) return to;
  const from = clenched(1, 0.08);
  const arc = 4 * k * (1 - k);
  const mix = (a: V3, b: V3, x: number, y: number, z: number): V3 => [
    a[0] + (b[0] - a[0]) * k + x * arc,
    a[1] + (b[1] - a[1]) * k + y * arc,
    a[2] + (b[2] - a[2]) * k + z * arc,
  ];
  return {
    ...(k < 0.74 ? from : to),
    at: mix(from.at, to.at, 0.23, 0.02, 0.22),
    elbow: mix(from.elbow!, to.elbow!, -0.25, 0.12, 0.18),
    front: true,
  };
}

/** 一个周期从垂臂开始，经过抬腕、轻蹭眼角、回收和短暂停顿。 */
function wipeTears(t: number, touch: Touch): Act {
  const f = (t % WIPE_SECONDS) / 0.14;
  const value = (keys: readonly number[]) => {
    const i = Math.floor(f);
    const a = keys[i]!, b = keys[i + 1] ?? a;
    return a + (b - a) * smooth(0, 1, f - i);
  };
  const k = value([0, 0.29, 0.66, 0.89, 0.992, 1, 1, 1, 1, 1, 0.98, 0.78, 0.57, 0.15, 0, 0]);
  const blink = smooth(4.32, 4.96, f) * (1 - smooth(10.35, 10.98, f));
  const dip = smooth(2.4, 4.6, f) * (1 - smooth(10.2, 12.1, f));
  const low = touch('far', 'down', 'rest');
  const pose: Act = {
    far: low, near: touch('near', 'down', 'rest'),
    face: 'cry', blink, pitch: -0.08 - 0.32 * dip, tilt: -0.6 * dip,
    crouch: 0.8 + 2.5 * dip, shrug: -1.5, snap: 30,
  };
  const bearing = value([114, 208, 262, 272, 279, 285, 287, 286, 287, 286, 282, 277, 257, 184, 114, 105]);
  if (k === 0) {
    // 下落的最后一小段仍沿原来的弧线运动，腕点落稳后才解除轨迹约束。
    if (f >= 14 && f < 15.25) pose.far = { ...low, bearing };
    return pose;
  }
  const eye = touch('far', 'eye', 'wipe', {
    dx: value([0, 0, -4, -5, -7, -11, -16, -11, -18, -14, -9, -7, -5, 0, 0, 0]),
    dy: value([0, 0, -3, -2, -2, -9, -15, -13, -16, -13, -5, -3, -3, 0, 0, 0]),
    z: 0.36, spin: 16, elbow: [-0.78, 1, 0.2],
  });
  const arc = 4 * k * (1 - k);
  const mix = (a: V3, b: V3, x: number, z: number): V3 => [
    a[0] + (b[0] - a[0]) * k + x * arc,
    a[1] + (b[1] - a[1]) * k,
    a[2] + (b[2] - a[2]) * k + z * arc,
  ];
  pose.far = {
    ...(k > 0.06 || f >= 10 ? eye : low),
    at: mix(low.at, eye.at, -0.025, 0.24),
    elbow: mix(low.elbow!, eye.elbow!, 0.72, 0.37),
    front: k > 0.055 || f >= 10,
    bearing,
    exposed: smooth(0.22, 0.93, k),
  };
  return pose;
}
/** 待机时起伏的快慢（每秒几下）。 */
const BEAT = 0.42;
/** 眼睛依次往哪边看。 */
const GLANCE = [0, -2.4, 0.4, 0, 2.2, 0.6, -1.4, 0, -2.6, 1.6];
export interface Delivery {
  time: number;
  /** 手到扇面、抽出、翻面、收肘蓄力。 */
  lift: number;
  draw: number;
  reveal: number;
  wind: number;
  /** 肘先送出，手腕稍后压平牌面。 */
  send: number;
  press: number;
  open: number;
  /** 掌心随势下探、回弹、屈肘，最后手指和整条手臂依次回到静止姿势。 */
  follow: number;
  rebound: number;
  settle: number;
  relax: number;
  rest: number;
  slam: boolean;
  style: number;
}

/** 牌桌在取牌和离手这两帧交接牌。肩、肘、手腕分别按自己的节奏经过它们。 */
function delivery(t: number, slam: boolean, take = 0): Act {
  const pick = PICKUP_MS / 1000, release = (slam ? SLAM_MS : RELEASE_MS) / 1000;
  const style = slam || take < 0.42 ? 0 : take < 0.64 ? 1 : take < 0.84 ? 2 : 3;
  const lift = smooth(0, pick - 0.086, t);
  const draw = smooth(pick, pick + (slam ? 0.14 : 0.15), t);
  const reveal = slam ? smooth(pick, pick + 0.165, t) : smooth(pick + 0.062, pick + 0.201, t);
  const wind = smooth(pick + 0.05, slam ? 0.504 : [0.402, 0.435, 0.387, 0.421][style], t);
  const launch = slam ? 0.528 : [0.343, 0.384, 0.365, 0.35][style];
  const extend = smooth(launch, release - (slam ? 0.035 : 0.012), t);
  const turn = smooth(launch + 0.05, release - 0.012, t);
  // 肘先带动小臂。抵近桌面时手臂减速，仍留一点向前的速度给离手的牌。
  const send = extend + 0.29 * extend * (1 - extend);
  const press = turn + 0.22 * turn * (1 - turn);
  const open = smooth(release - 0.005, release + (slam ? 0.055 : 0.081), t);
  const follow = smooth(release - 0.047, release + (slam ? 0.108 : 0.087), t);
  const rebound = slam ? smooth(1.10, 1.47, t) : smooth(release + 0.06, release + 0.201, t);
  const settle = slam ? smooth(1.47, 2.066, t) : smooth(0.88, 1.064, t);
  const relax = slam ? smooth(1.43, 1.95, t) : smooth(0.865, 1.034, t);
  const rest = slam ? smooth(2.18, 2.50, t) : smooth(1.03, 1.245, t);
  const delivery: Delivery | undefined = rest < 1
    ? { time: t, slam, style, lift, draw, reveal, wind, send, press, open, follow, rebound, settle, relax, rest }
    : undefined;
  const prepare = wind * (1 - send);
  const push = send * (1 - settle);
  if (slam) {
    // 目光先移到桌心，肩膀先下沉，指尖最后拍到桌面。落手后抬头笑，再收回手肘。
    const drive = smooth(0.50, 0.772, t) * (1 - smooth(1.02, 1.64, t));
    const hit = bump(0.686, 0.953, t);
    const grin = smooth(1.13, 1.34, t) * (1 - smooth(1.53, 1.74, t));
    const glance = smooth(0.37, 0.63, t) * (1 - smooth(1.5, 2.12, t));
    return {
      delivery, face: t < 0.64 ? 'confident' : t < 1.19 ? 'grin' : t < 1.66 ? 'happy' : 'smile',
      blink: grin, flap: 0.28 * hit, snap: t < 0.96 ? 33 : 17,
      lookX: 1.65 * (1 - rest) - 4.5 * glance, lookY: 2.6 * (1 - draw) + 3 * drive - grin,
      pitch: -0.43 * (1 - draw) + 0.25 * prepare - 0.62 * drive + 0.45 * grin,
      yaw: 0.24 * prepare - 0.47 * drive, tilt: 3.1 * prepare - 4.8 * drive - 5 * grin,
      hip: 3.5 * prepare - 5.4 * drive, lean: 4.1 * prepare - 8.1 * drive - 1.7 * hit,
      shrug: 4.2 * prepare - 5.1 * hit, crouch: 8 * drive + 9 * hit,
    };
  }
  const glance = smooth(0.32, 0.57, t) * (1 - smooth(0.88, 1.15, t));
  const lean = push * [5.3, 3.8, 2.4, 4.5][style];
  const curled = style === 3 ? rebound * (1 - rest) : 0;
  return {
    delivery, face: t < 0.34 ? 'rest' : style % 2 ? 'beam' : 'smile',
    blink: bump(1.102, 1.271, t), snap: settle < 1 ? 30 + 3 * (1 - draw) : 18,
    lookX: 1.4 * (1 - rest) - 3.9 * glance, lookY: 2.2 * (1 - rest) + glance,
    pitch: -0.34 * (1 - rest) - 0.22 * push, tilt: -1.7 * lift - 0.58 * lean + 1.4 * curled,
    hip: -0.9 * lean, lean: 1.65 * prepare - lean, shrug: 1.6 * prepare - 1.3 * push, crouch: 0.78 * lean,
  };
}

/** 每个动作有几种演法，n（0 到 1）决定这回用哪种。思考时还要知道手里有没有牌。 */
export const CLIPS: Record<Clip, (t: number, touch: Touch, n: number, cards?: number) => Act> = {
  // 重心左右慢慢换，头往反方向歪，手和头发晚半拍；眼睛隔一会儿换个地方看
  idle: (t) => {
    const look = GLANCE[Math.floor(t / 1.9) % GLANCE.length]!;
    const shift = wave(t, 0.13);
    return {
      hip: 2 + shift * 7,
      lean: 1 - shift * 3.4,
      crouch: 2.4 + wave(t, BEAT) * 2.4,
      tall: 1 - wave(t, BEAT, 0.08) * 0.006,
      tilt: -4 + wave(t, 0.13, -0.13) * 4.2 + wave(t, BEAT, -0.2) * 0.7,
      pitch: wave(t, BEAT, -0.15) * 0.12,
      yaw: look * 0.12,
      lookX: look,
      far: nudge(ARMS.farRest, wave(t, BEAT, -0.12) * -0.03 + shift * 0.02, wave(t, BEAT, -0.05) * -0.018, 0, wave(t, BEAT, -0.3) * 6),
      near: nudge(ARMS.nearRest, wave(t, BEAT, -0.2) * 0.03 + shift * 0.02, wave(t, BEAT, -0.1) * -0.018, 0, wave(t, BEAT, -0.38) * -6),
    };
  },
  // 指腹沿着牌扇轻点，收拢小臂碰一下脸颊，再循原路回到手牌。
  think: (t, touch, _take, cards = 7) => {
    const beat = t % 6.6;
    // 先把指尖从脸颊收至胸前，垂眼的一拍过后再落回牌背。
    const release = 0.64 * smooth(5.06, 5.36, beat) + 0.36 * smooth(5.44, 5.81, beat);
    const lift = smooth(2.34, 2.97, beat) * (1 - release);
    const look = smooth(2.21, 3, beat) * (1 - smooth(5.09, 5.77, beat));
    const ponder = bump(2.91, 5.32, beat);
    const move = smooth(0.29, 1.26, beat) * (1 - smooth(1.44, 1.81, beat)) + 0.58 * bump(1.74, 2.41, beat);
    const index = Math.min(2, Math.max(0, cards - 1)) * move;
    const press = (1 - wave(beat, 1 / 0.825, 0.25)) * 0.5;
    const cheek = { ...touch('far', 'cheek', 'tap', { dx: -0.5, dy: 2.2 + 1.8 * ponder, spin: 1 }), bearing: -81 };
    let far: Limb = cheek;
    if (!cards) {
      far = beat < 2.42 || beat >= 5.3 ? ARMS.farRest : cheek;
    } else if (lift < 1) {
      const fan = touch('far', 'fan', 'pick', { index, dy: -3 + press * 9, z: 0.49 });
      // 第一次抬手时先把掌心转向扇面，再从胸前靠近牌边。
      const approach = 1 - smooth(0.08, 0.35, t);
      far = { ...nudge(fan, -0.04 * approach, 0.18 * approach), bearing: -23 * (1 - approach) };
      if (lift > 0) {
        const curve = 4 * lift * (1 - lift);
        const blend = (a: number, b: number) => a + (b - a) * lift;
        const hand = lift < 0.48 ? fan.hand : cheek.hand;
        // 换手型时按同一条掌轴转腕，指尖从牌边沿脸侧的小弧线抬起。
        const axis = (name: Hand) => palmAxis(name, true) * 180 / Math.PI;
        const a = fan.elbow ?? [-1, 0.65, -0.4], b = cheek.elbow ?? [-0.22, 1, 0.6];
        far = {
          at: [blend(fan.at[0], cheek.at[0]) - 0.27 * curve, blend(fan.at[1], cheek.at[1]) + 0.07 * curve, blend(fan.at[2], cheek.at[2]) + 0.07 * curve],
          elbow: [blend(a[0], b[0]), blend(a[1], b[1]), blend(a[2], b[2])],
          spin: blend(axis(fan.hand) + (fan.spin ?? 0), axis(cheek.hand) + (cheek.spin ?? 0)) - axis(hand),
          hand, front: true, bearing: blend(-23, cheek.bearing),
        };
      }
    }
    return {
      far, near: ARMS.nearRest,
      face: beat >= 4.89 && beat < 5.75 ? 'relieved' : look > 0.22 ? 'think' : 'focused',
      blink: 0.48 * bump(4.43, 4.95, beat) + smooth(5.24, 5.35, beat) * (1 - smooth(5.61, 5.76, beat)),
      tilt: -3 - 5 * look - 5 * ponder, yaw: 0.25 - 0.2 * look, pitch: -0.54 + 0.97 * look + 0.31 * ponder,
      lookX: (cards ? index - 0.8 : 0) * (1 - look) + 6.5 * look, lookY: 3 - 9 * look,
      lean: -2 + 5 * look, hip: 4 - 8 * look, snap: 17,
    };
  },
  play: (t, _touch, take) => delivery(t, false, take),
  slam: (t) => delivery(t, true),
  // 竖掌轻推、左右摆手、挠脸，近手有牌时由握牌姿势接管。
  pass: (t, touch, n) => {
    if (n < 0.45) {
      const push = smooth(0.32, 0.52, t) * (1 - smooth(1.1, 1.24, t));
      const shake = bump(0.47, 0.82, t) - bump(0.77, 1.16, t);
      const palm = t >= 0.19 && t < 1.3;
      const hand = touch('far', 'chest', palm ? 'refuse' : 'cheer', {
        dx: -16 - push * 22, dy: 19 - push * 9, z: 0.36 + 0.4 * push, spin: -3,
      });
      // 抬掌停在脸颊外下方。偏移跟随臂长，肩膀带动手肘向前送一拍。
      const lift = smooth(0.09, 0.27, t) * (1 - smooth(1.2, 1.31, t));
      const forward = nudge(hand, -0.05 * lift, 0.08 * lift);
      return {
        far: t >= 1.315 ? ARMS.farRest : { ...forward, liftFromSide: true, bearing: -96 },
        near: ARMS.nearRest, shrug: 1.5 * push, yaw: -0.86 * shake, tilt: -3 * shake, lookX: -2.1 * shake,
        blink: smooth(0.95, 1, t) * (1 - smooth(1.055, 1.1, t)),
        lean: -2.6 * push, pitch: -0.14 * push, face: 'refuse', snap: 23,
      };
    }
    if (n < 0.75) {
      // 掌根在同侧脸颊外摆两次，手肘在掌根下方，摆幅集中在手腕。
      const swing = Math.cos((t - 0.24) * Math.PI * 5) * (1 - smooth(1.13, 1.32, t));
      const palm = t >= 0.19 && t < 1.3;
      const hand = touch('far', 'chest', palm ? 'wave' : 'cheer', { dx: -34 - 17 * swing, dy: 2, z: 0.45 });
      return {
        far: t >= 1.315 ? ARMS.farRest : {
          ...hand, spin: (palm ? 7 : -12) - 22 * swing, bearing: -102 - 12 * swing,
          liftFromSide: true,
        },
        near: ARMS.nearRest, tilt: -4 - 4 * swing, yaw: -0.45 * swing, lean: -2 * swing,
        hip: -3, face: 'refuse', snap: 22,
        blink: 0.15 * (bump(0.15, 0.69, t) + bump(0.83, 1.07, t) + bump(1.12, 1.43, t)),
      };
    }
    const rub = wave(t - 0.32, 2.6) * smooth(0.33, 0.56, t) * (1 - smooth(1, 1.22, t));
    const weight = smooth(0.07, 0.36, t) * (1 - smooth(1.15, 1.54, t));
    const far = t < 0.045 || t >= 1.19 ? ARMS.farRest : {
      ...touch('far', 'cheek', 'scratch', { dx: -10 - 2.5 * rub, dy: 2.7 + 3 * rub, spin: -3 + 3 * rub }),
      bearing: -80,
    };
    return {
      far, near: ARMS.nearRest, tilt: 5 * weight, yaw: 0.37 * weight, lean: -3 * weight, hip: 4 * weight,
      shrug: 4 * weight, pitch: -0.25, lookX: 1.6, face: weight > 0.15 ? 'shy' : 'rest', snap: 18,
    };
  },
  // 蹲下蓄力 → 跳起来举拳 → 落地 → 指着人叫板，最后眨个眼
  declare: (t, touch) => {
    if (t < 0.17) return { far: clenched(-1, 0.18), near: clenched(1, 0.21), crouch: 30, lean: 6, tilt: 4, pitch: -0.8, tall: 0.96, face: 'grit', snap: 26 };
    if (t < 0.58) {
      const up = hop((t - 0.17) / 0.41);
      return { y: -up * 88, far: ARMS.punch, near: clenched(1, 0.08), lean: 6, tilt: -10, pitch: 0.8, tall: 1.05, kickR: 34, kickL: 6, face: 'happy', flap: 0.35, snap: 25 };
    }
    if (t < 0.72) return { far: nudge(ARMS.point, 0.24, -0.26, 0, 30), near: lowerFist(t, touch), crouch: 24, tall: 0.93, lean: 5, tilt: -4, face: 'sly', snap: 30 };
    const jab = Math.max(0, wave(t - 0.72, 2)) ** 0.6;
    const late = t > 1.62;
    return { far: nudge(ARMS.point, 0.1 - jab * 0.12, 0.02, 0.02 + jab * 0.12), near: lowerFist(t, touch), lean: -6 - jab * 4, hip: -11, crouch: 4 + jab * 3, tilt: -10 - jab * 3, yaw: -0.1, pitch: late ? 0.4 : 0.1, face: late ? 'wink' : 'sly', sign: late ? 'star' : undefined, snap: 19 };
  },
  // 连蹦带跳，两手张开；中间停下来冲你挥手
  win: (t) => {
    const loop = t % 5.6;
    if (loop > 3.4) {
      const s = loop - 3.4;
      return { far: nudge(ARMS.wave, wave(s, 1.7) * 0.05, 0, 0, wave(s, 1.7) * 17), near: ARMS.airy, hip: -8 + wave(s, 0.85) * 4, lean: 7, crouch: 5 * Math.abs(wave(s, 0.85)), tilt: -13 + wave(s, 0.85) * 3, pitch: 0.25, kickR: s < 0.4 ? 0 : 30, face: 'laugh', sign: 'spark', snap: 15 };
    }
    const beat = (loop / 0.68) % 1;
    const side = Math.floor(loop / 0.68) % 2 ? 1 : -1;
    const up = hop((beat - 0.16) / 0.74);
    const low = beat < 0.16 || beat > 0.9;
    const lift = low ? 0.2 : -0.34 - side * 0.12;
    return {
      y: -up * 78,
      crouch: low ? 22 : 0,
      tall: low ? 0.95 : 1 + up * 0.04,
      far: nudge(ARMS.farOpen, -0.22 + wave(t, 3) * 0.03, lift, -0.1, low ? 0 : 34),
      near: nudge(ARMS.nearOpen, 0.24 - wave(t, 3) * 0.03, lift - side * 0.06, -0.1, low ? 0 : -34),
      tilt: -8 + side * 6,
      lean: side * 5,
      kickL: side > 0 && !low ? 20 : 2,
      kickR: side < 0 && !low ? 32 : 4,
      pitch: 0.3,
      face: 'laugh',
      flap: 0.25,
      sign: 'spark',
      snap: 21,
    };
  },
  lose: wipeTears,
  // 受惊时手肘留在胸侧，两掌同时举到下巴两边，再随落地向下缓冲。
  shock: (t, touch) => {
    const lift = smooth(0.08, 0.23, t) * (1 - smooth(0.64, 0.91, t));
    const jump = bump(0.09, 0.43, t);
    const recoil = bump(0.37, 0.57, t);
    const hand = (side: -1 | 1): Limb => {
      if (t >= 0.805) return side < 0 ? ARMS.farRest : ARMS.nearRest;
      const at = touch(side < 0 ? 'far' : 'near', 'chest', 'startled', {
        dx: side * (4 - 10 * lift), dy: 62 - 49 * lift + 6 * recoil, z: 0.59,
        spin: side * (17 + 3 * recoil),
      });
      return { ...at, liftFromSide: true, bearing: -90 };
    };
    return {
      far: hand(-1), near: hand(1), y: -49 * jump, crouch: 10 * bump(0, 0.115, t) + 10 * recoil,
      shrug: 5 * lift, tilt: -2 * lift, pitch: 0.17 * lift,
      face: t < 0.04 || t >= 0.88 ? 'rest' : t < 0.17 || t > 0.7 ? 'oh' : 'shock',
      blink: 0, snap: 28,
    };
  },
  // 短促地举两次侧拳。拳头回到肩前时肘尖仍向下，另一只手自然垂在裙边。
  cheer: (t, touch) => {
    const jump = bump(0.13, 0.45, t) + bump(0.66, 0.98, t);
    const lift = bump(0.09, 0.48, t) + bump(0.6, 1.015, t);
    const drop = smooth(0.98, 1.37, t);
    const fist = touch('far', 'eye', 'cheer', {
      dx: -58 - 11 * lift, dy: 73 - 95 * lift + 32 * drop, z: 0.46,
      spin: 13 + 5 * lift, elbow: [-0.51, 1, -0.05],
    });
    const low = touch('near', 'down', 'rest');
    return {
      far: t >= 1.305 ? ARMS.farRest : { ...fist, liftFromSide: true, bearing: -91 - 9 * lift },
      near: t >= 1.36 ? ARMS.nearRest : { ...low, hand: 'tuck', spin: -42, at: [low.at[0] + 0.12 * lift, low.at[1] - 0.13 * lift, 0.18] },
      y: -43 * jump, kickR: jump * 22, lean: -3 * lift, hip: -4 * lift,
      tilt: -5 * lift, pitch: 0.24 * lift, crouch: 7 * (bump(0, 0.15, t) + bump(0.42, 0.61, t)),
      face: t < 0.095 || t > 1.42 ? 'rest' : t < 0.17 || t > 1.14 ? 'smile' : 'wave',
      blink: smooth(0.245, 0.305, t) * (1 - smooth(0.689, 0.74, t)), snap: 25,
    };
  },

  // ---------- 发表情时跟着演一段 ----------
  // 笑得前仰后合，手直拍
  laugh: (t, touch) => {
    const [rock, shake] = [wave(t, 0.85), wave(t, 4.2)];
    // 两声笑之间轻轻合颌换气，最后先收口再睁眼。
    let face: FaceName = 'beam';
    if (t >= 0.39 && t < 1.64) {
      if (t < 0.54 || t >= 1.54) face = 'wave';
      else face = t >= 0.82 && t < 1.24 ? 'giggle' : 'laugh';
    }
    return {
      far: nudge(ARMS.farOpen, -0.12, -0.12 + shake * 0.05, 0, shake * 5), near: touch('near', 'waist', 'hip', HIP),
      lean: 3 + rock * 6, hip: -4 - rock * 6, crouch: 6 + shake * 3, shrug: 4 + shake * 3, tilt: -10 - rock * 5, pitch: 0.6,
      face, blink: smooth(0.5, 0.57, t) * (1 - smooth(1.8, 1.86, t)), sign: 'spark', snap: 19,
    };
  },
  // 哇的一声哭出来，边哭边抹
  cry: wipeTears,
  angry,
  // 叉着腰，手指往下巴上一搭，冲你挑眉
  cool: (t, touch) => {
    // 托腮时指节贴着下巴，松开后沿肩下的小弧线送出小臂，再伸直食指。
    const chin = touch('far', 'chin', 'chin', { dx: -4, dy: -1 });
    const [x, y, z] = chin.at;
    const reach = smooth(1.205, 1.5, t);
    const accent = bump(1.48, 1.9, t);
    const back = smooth(2.02, 2.38, t);
    const turn = -77 - 101 * reach;
    const point = reach > 0.6;
    const far: Limb = t >= 2.055 ? ARMS.farRest : !reach ? chin : {
      hand: point ? 'point' : 'chin',
      at: [x * (1 - reach) - (1.025 + 0.02 * accent) * reach,
        y * (1 - reach) + 0.005 * reach + 0.16 * reach * (1 - reach),
        z * (1 - reach) + 0.22 * reach],
      // 手腕离开下巴后再转动小臂，给肘关节留出向外移动的空间。
      bearing: -68 - 110 * smooth(1.285, 1.49, t), spin: turn + (point ? 134 : 90), elbow: [-0.25, 1, -0.2],
      front: true, exposed: 0.45 * reach,
    };
    const near = t >= 2.14 ? ARMS.nearRest
      : touch('near', 'waist', 'hip', { ...HIP, dx: -8, dy: 2, spin: -7, z: 0.2 });
    const wink = t >= 1.63 && t < 2.01;
    return {
      far, near, pointProgress: smooth(1.37, 1.55, t),
      lean: (5 - 11 * reach) * (1 - back), hip: (-8 - 3 * reach) * (1 - back),
      tilt: (-8 + wave(t, 0.5) * 2 - 3 * reach) * (1 - back),
      yaw: (-0.4 + 0.3 * reach) * (1 - back), lookX: -2.4 * (1 - reach), pitch: 0.3,
      face: wink ? 'coy' : t >= 0.74 && t < 1.06 ? 'confident' : 'smile',
      sign: t >= 1.69 && t < 2.03 ? 'star' : undefined, snap: reach ? 24 : 13,
    };
  },
  // 收一下，再把大拇指往前一送
  like: (t) => {
    if (t < 0.16) return { far: clenched(-1, 0.18), near: ARMS.nearRest, crouch: 12, lean: -3, tilt: 0, face: 'smile', snap: 26 };
    const nod = Math.max(0, wave(t - 0.16, 1.5)) ** 2 * (1 - smooth(1.2, 1.7, t));
    const blink = smooth(0.73, 0.78, t) * (1 - smooth(0.86, 0.91, t))
      + smooth(1.12, 1.17, t) * (1 - smooth(1.25, 1.3, t));
    return {
      far: nudge(ARMS.thumb, -nod * 0.03, -nod * 0.05, nod * 0.08), near: ARMS.airy,
      lean: 6 - nod * 3, hip: -8, crouch: 2 + nod * 6, tilt: -12 + nod * 3, pitch: 0.2 - nod * 0.3, kickR: t < 1.7 ? 22 : 0,
      face: t < 0.61 || t >= 1.36 ? 'smile' : blink > 0.15 ? 'giggle' : 'wave',
      blink, sign: t > 0.24 ? 'star' : undefined, snap: 21,
    };
  },
  // 指腹在颊侧稍停，向内下方轻挠两次，再蜷手从胸前落回身侧。
  sweat: (t, touch) => {
    const pulse = (a: number, b: number, c: number, d: number) => smooth(a, b, t) * (1 - smooth(c, d, t));
    const lift = pulse(0.054, 0.405, 1.47, 2.03);
    const dip = pulse(0.53, 0.97, 1.135, 1.67);
    const rise = 1 - smooth(0.249, 0.405, t);
    const away = smooth(1.36, 1.545, t);
    const lower = smooth(1.632, 1.78, t);
    // 腕点由前臂弹簧跟随，提前不足三帧给目标，让指腹下压与手腕到达同拍。
    const { stroke, roll } = scratchMotion(t + 0.038);
    const spin = -4.2 + 9 * roll + 35 * lower;
    const bearing = -81 + 6.4 * roll + 18 * rise - 34 * pulse(0.025, 0.1, 0.138, 0.231) + 38 * lower;
    let far: Limb = t < 0.01 || t >= 2.11 ? ARMS.farRest : {
      ...touch('far', 'cheek', 'scratch', {
        dx: -10 + 10.5 * stroke - 7 * rise - 25 * away + 64 * lower,
        dy: 2.1 + 13.8 * stroke + 16 * rise + 32 * away + 63 * lower,
        spin,
        z: 0.555 + 0.051 * away - 0.023 * stroke,
        elbow: [-0.64 + 0.16 * lower, 1, 0.34],
      }),
      bearing,
      exposed: 0.14 * lift,
    };
    // 小臂绕到胸前再向下落，手仍轻握。先把腕点带回本人身侧，才放开手指。
    if (t > 1.733 && t < 2.11) {
      const down = touch('far', 'down', 'rest');
      const drop = smooth(1.733, 1.982, t);
      const arc = 4 * drop * (1 - drop);
      const turn = smooth(1.765, 2.048, t);
      const at = (i: number) => far.at[i] + (down.at[i] - far.at[i]) * drop;
      far = {
        ...far, at: [at(0) - 0.102 * arc, at(1), at(2) + 0.19 * arc],
        elbow: [-0.5 - 0.5 * drop, 1 - 0.9 * drop, 0.34 - 0.84 * drop],
        bearing: bearing + 174 * turn, spin: spin + 163 * turn,
      };
    }
    // 眼神先闪开，第二下挠到一半时眼睑压低，先松开嘴角再慢慢抬头。
    const glance = pulse(0.34, 0.59, 0.724, 0.912);
    const glanceBack = pulse(0.8, 1.01, 1.099, 1.345);
    const shy = pulse(0.064, 0.231, 0.32, 0.497);
    const sway = pulse(0.145, 0.555, 0.74, 1.33) - 0.65 * pulse(1.31, 1.74, 1.825, 2.103);
    return {
      far, near: nudge(ARMS.nearRest, 0.031 * sway, -0.021 * sway, 0.052 * lift, 3.8 * sway),
      hip: 2.9 * lift, lean: -1.42 * lift + 0.45 * dip, crouch: 1.9 * lift + 2.5 * dip,
      shrug: 2.4 * lift + 1.8 * shy - 1.2 * dip, tilt: -1.45 * lift - 4.1 * dip + 1.2 * shy,
      yaw: 0.205 * lift - 0.34 * glance + 0.13 * glanceBack, pitch: -0.086 * lift - 0.32 * dip,
      lookX: 2.25 * shy - 5.9 * glance + 2.61 * glanceBack - 0.75 * lift,
      lookY: 1.15 * shy + 2.7 * glance + 1.34 * dip,
      face: t < 0.07 || t >= 2.12 ? 'rest' : t < 1.205 ? 'uneasy' : 'relieved',
      blink: 0.09 * shy + 0.295 * pulse(0.659, 0.866, 1.168, 1.496) + 0.137 * bump(0.866, 1.167, t),
      sign: t > 0.476 && t < 1.085 ? 'sweat' : undefined, snap: 23 + 6 * lift,
    };
  },
  // 捧着脸冒小爱心
  love: (t, touch) => ({
    far: touch('far', 'cheek', 'cheek', { dx: -3, dy: 3 }), near: ARMS.airy,
    lean: 4 + wave(t, 0.9) * 4, hip: -5 - wave(t, 0.9) * 6, crouch: 3 + wave(t, 1.8) * 2.4, tilt: -12 + wave(t, 0.9) * 5, pitch: 0.2, kickR: 18 + wave(t, 0.9) * 8,
    // 双眼笑弯后先睁开一边，另一边多留一拍再睁开。
    face: t < 1 || t >= 1.39 ? 'beam' : t < 1.28 ? 'giggleWink' : 'giggle',
    blink: smooth(0.68, 0.75, t) * (1 - smooth(1.13, 1.2, t)), sign: 'heart', snap: 13,
  }),
};

/** 待机时隔几秒来一个的小动作；free 的要近手也空着。 */
export interface Fidget {
  length: number;
  free?: boolean;
  act: (t: number, touch: Touch) => Act;
}
/** 手掌沿脸颊外侧摆动。按眼睛与肩膀的相对位置取腕点，并给肘部留出弯曲余量。 */
function greeting(t: number, touch: Touch): Limb {
  if (t < 0.035 || t >= 2.065) return ARMS.farRest;
  const depth = 0.28;
  const [x, y] = touch('far', 'eye', 'wave', { dx: -73, dy: 35, z: depth }).at;
  const out = 0.5 + 0.5 * wave(t, 2, 0.27);
  const up = Math.max(0.34, Math.min(0.47, -y + 0.04)) - 0.115 * out;
  const room = Math.sqrt(0.98 ** 2 - depth ** 2 - up ** 2);
  const span = Math.min(room, Math.max(0.53, Math.min(0.875, -x)) + 0.145 * out);
  return {
    ...ARMS.wave, at: [-span, -up, depth], spin: 12 - 37 * out, bearing: -112 - 26 * out,
    elbow: [-0.74, 1, -0.16], liftFromSide: true, front: true,
  };
}

export const FIDGETS: readonly Fidget[] = [
  // 往旁边瞟一眼，再瞟回来
  { length: 2.4, act: (t) => {
    // 视线先行，随后转头，肩膀晚半拍；两次停顿之间回到正面。
    const hold = (a: number, b: number, c: number, d: number) => smooth(a, b, t) * (1 - smooth(c, d, t));
    const left = hold(0.065, 0.34, 0.92, 1.25);
    const right = hold(1.25, 1.73, 1.79, 2.19);
    const gaze = hold(1.21, 1.42, 1.96, 2.19);
    const weight = hold(1.37, 1.72, 1.86, 2.22) - hold(0.15, 0.44, 0.94, 1.26);
    return {
      face: 'glance', yaw: right - left, pitch: 0.82 * right - 0.11 * left,
      lookX: 9 * (gaze - hold(0, 0.15, 0.93, 1.14)), lookY: -6.9 * gaze,
      tilt: -7.6 * left + 2.3 * right, lean: 5.4 * weight, hip: 5 * weight,
      far: ARMS.farRest, near: ARMS.nearRest, blink: 0, snap: 17,
    };
  } },
  // 手指点着脸，歪头笑
  { length: 2.6, act: (t, touch) => {
    const tilt = smooth(0.42, 1.04, t) * (1 - smooth(1.41, 1.94, t));
    const far = t < 0.17 || t >= 1.94 ? ARMS.farRest : { ...touch('far', 'cheek', 'tap', {
      dx: -4.2, dy: 0.9 + 1.6 * bump(0.71, 1.37, t), spin: 1,
    }), bearing: -81 };
    return {
      far, near: ARMS.nearRest, tilt: 14 * tilt, lean: -2.2 * tilt, hip: 3.8 * tilt, pitch: 0.12 * tilt,
      face: t < 0.13 || t >= 2.32 ? 'rest' : t >= 0.9 && t < 1.47 ? 'cheekWink' : 'beam',
      blink: smooth(1.39, 1.46, t) * (1 - smooth(1.56, 1.63, t)),
      sign: t > 0.96 && t < 1.38 ? 'star' : undefined, snap: 24,
    };
  } },
  // 踮两下脚
  { length: 1.5, free: true, act: (t) => {
    const rise = bump(0.04, 0.65, t) + bump(0.7, 1.36, t);
    return { tiptoe: rise, crouch: 4 * (1 - rise), hip: 0, lean: 0, tilt: -4 + rise * 3, pitch: rise * 0.16, shrug: 2 * rise,
      far: nudge(ARMS.farRest, -0.06 * rise, -0.05 * rise), near: nudge(ARMS.nearRest, 0.06 * rise, -0.05 * rise),
      face: rise > 0.45 ? 'cat' : 'smile', snap: 20 };
  } },
  // 叉着腰得意
  { length: 2.8, free: true, act: (t, touch) => ({
    near: touch('near', 'waist', 'hip', HIP), hip: -8, lean: 5, tilt: -9 + wave(t, 0.5) * 2, pitch: 0.2, face: 'cat', snap: 10,
  }) },
  // 伸个懒腰
  { length: 2.6, free: true, act: (t) => {
    const k = smooth(0, 0.5, t) * (1 - smooth(1.9, 2.3, t));
    const stretch = (side: -1 | 1): Limb => ({
      at: [side * Math.cos(0.95 - 1.54 * k) * 0.975, Math.sin(0.95 - 1.54 * k) * 0.975, 0.16],
      hand: k > 0.24 ? 'fist' : side < 0 ? 'stillFar' : 'stillNear',
      spin: -side * 4, elbow: [side, 0.65, -0.3], front: k > 0.15,
    });
    return { far: stretch(-1), near: stretch(1), lean: 3 * k + wave(t, 0.55) * 2, hip: -3 * k, tilt: -6 * k, pitch: 0.25 * k, face: k > 0.3 ? 'laugh' : 'rest', snap: 10 };
  } },
  // 朝你挥手
  { length: 2.6, free: true, act: (t, touch) => ({
    far: greeting(t, touch), near: ARMS.nearRest,
    tilt: -13, hip: -8, lean: 7, kickR: 16,
    face: t < 0.12 || t >= 2.36 ? 'rest' : t < 2.15 ? 'wave' : 'smile',
    // 手掌向外摆时两眼一起笑弯，下一次摆手时已经睁开。
    blink: smooth(0.88, 0.97, t) * (1 - smooth(1.21, 1.30, t)),
    snap: 14,
  }) },
];

/** 端着一把牌：小臂横在胸前，手背朝外。 */
export const HOLD = (touch: Touch, t: number): Limb => touch('near', 'fan', 'grip', { dy: wave(t, BEAT, -0.15) * 1.8, z: 0.5, spin: wave(t, BEAT, -0.25) * 2, elbow: [0.9, 0.55, -0.4] });

export const MOODS: Record<Mood, (t: number, touch: Touch) => Act> = {
  normal: () => ({}),
  happy: (t) => ({ face: 'smile', crouch: 3 + wave(t, 0.8) * 3.4, tall: 1 - wave(t, 0.8, 0.08) * 0.009, tilt: -6 + wave(t, 0.4) * 5, hip: wave(t, 0.4, 0.06) * -6 }),
  sad: (t, touch) => ({ face: 'pout', shrug: -6, crouch: 5, pitch: -0.55, tilt: 3 + wave(t, 0.2) * 1.6, far: touch('far', 'down', 'rest'), near: touch('near', 'down', 'rest') }),
  smug: (t, touch) => ({ near: touch('near', 'waist', 'hip', HIP), face: 'sly', hip: -8, lean: 5, pitch: 0.25, tilt: -9 + wave(t, 0.3) * 2 }),
};
