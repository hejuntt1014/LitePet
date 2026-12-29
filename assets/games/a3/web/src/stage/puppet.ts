import type { Emote } from '@a3/core';
import { FIGURES } from '../art.ts';
import { stampHem, stompLeg } from './angry.ts';
import { armBesideBody, armPath, besideBody, followElbow, traceArm, type ArmPath } from './armRest.ts';
import { drawAngryFx } from './angryFx.ts';
import { behindForearm, drawArm, heading, reach, solve, steer, type Arm, type ArmPose, type Sleeve, type V3 } from './arms.ts';
import { Spring, onSlice, spine, strand, type Point, type Slice } from './bend.ts';
import { drawCardBack, drawCardFace } from './cards.ts';
import { ARMS, CLIPS, FIDGETS, HOLD, LENGTH, MOODS, PICKUP_MS, RELEASE_MS, REST, SLAM_MS, smooth, wave, type Act, type Clip, type Delivery, type Fidget, type Limb, type Mood, type Pose, type Spot, type Touch } from './clips.ts';
import { packetCard, pickAt, playArm, type CardFrame } from './delivery.ts';
import { drawPlayHand } from './playHand.ts';
import { Glance } from './glance.ts';
import { FEATURES, Face, tint, type Feature, type Look } from './face.ts';
import { cardOn, drawHand, palmAxis, spotOn, type Hand, type Skin } from './hands.ts';
import { laughReach, naturalLaugh } from './laugh.ts';
import { scratchMotion } from './scratch.ts';
import { loadSheet, type Sheet } from './sheet.ts';
import { drawSign } from './signs.ts';
import { drawStompShoe, stompKnee, stompKneeOffset } from './stompShoe.ts';
import { damp } from './tween.ts';

export { RELEASE_MS, SLAM_MS, type Clip, type Mood } from './clips.ts';
export type PuppetLayer = 'all' | 'behindTable' | 'overTable';

/** 角色身高（米），不含呆毛和头饰。 */
export const HEIGHT = 1.8;
/** 画稿里脚底到头顶的高度；放到场景里等于 HEIGHT 米。 */
export const UNITS = 680;

/** 立绘斜着站，脸朝画面左边：l 是离镜头远的那只胳膊，r 是离镜头近的。 */
type Side = 'l' | 'r';
/** 画稿自带的关节位置和五官（art/rigs.mjs）。 */
interface Rig {
  neck: Point;
  /** 两只眼睛的正中间。 */
  face: Point;
  look: Look;
  /** rest 是静止时胳膊离竖直多少度，spin 是手指朝向的修正角。 */
  arms: Record<Side, { shoulder: Point; long: number; rest: number; spin?: number }>;
  /** 手比参考图大多少；still 是立绘上那两只手。 */
  palm: number;
  still: number;
  /** 立绘上的手是圆圆的一团，没画手指。 */
  mitt?: boolean;
  skin: Skin;
  sleeve: Omit<Sleeve, 'long'>;
}

/** 每层怎么动。没列出来的跟着头走。 */
interface Motion {
  /** head 跟着头；mane 披在背后的长发，只跟一半；body 跟着身子；leg 是一条腿。 */
  on: 'head' | 'mane' | 'body' | 'leg';
  /** 离镜头多近：转头时按远近错开，错开得越多越有立体感。 */
  near?: number;
  /** 绕自己的支点晃：用哪种甩动、幅度多大。 */
  swing?: [keyof Swing, number];
  /** 软的：越往梢上晃得越多，像真的头发。 */
  soft?: boolean;
}
type Swing = Record<'hair' | 'hang' | 'tip' | 'tail' | 'flap' | 'ear' | 'skirt', number>;
const MOTION: Record<string, Motion> = {
  tail: { on: 'body', near: -5, swing: ['tail', 1] },
  'skirt-back': { on: 'body', near: -3, swing: ['skirt', -0.7] },
  'wing-l': { on: 'body', near: -4, swing: ['flap', 1] },
  'wing-r': { on: 'body', near: -4, swing: ['flap', -1] },
  'hair-back': { on: 'mane', near: -2 },
  'twin-l': { on: 'head', near: -8, swing: ['hang', 1], soft: true },
  'twin-r': { on: 'head', near: -8, swing: ['hang', 1], soft: true },
  'ribbon-l': { on: 'head', near: -5, swing: ['hang', 0.5] },
  'ribbon-r': { on: 'head', near: -5, swing: ['hang', 0.5] },
  'bat-l': { on: 'head', near: -5, swing: ['flap', 0.6] },
  'bat-r': { on: 'head', near: -5, swing: ['flap', -0.6] },
  'leg-l': { on: 'leg' },
  'leg-r': { on: 'leg' },
  body: { on: 'body' },
  cape: { on: 'body', near: 1, swing: ['hair', 0.12] },
  sash: { on: 'body', swing: ['tail', 0.5] },
  'scarf-l': { on: 'body', swing: ['hair', 0.6] },
  'scarf-r': { on: 'body', swing: ['hair', 0.6] },
  scarf: { on: 'body', near: 1.5 },
  'hair-mid': { on: 'head', near: 3, swing: ['hang', 0.6], soft: true },
  'ear-l': { on: 'head', near: -4, swing: ['ear', 1] },
  'ear-r': { on: 'head', near: 2, swing: ['ear', -1] },
  /** 人的耳朵，长在脸上，不会抖。 */
  ear: { on: 'head', near: 5 },
  horns: { on: 'head', near: -1 },
  hat: { on: 'head', near: 2 },
  face: { on: 'head', near: 5 },
  bangs: { on: 'head', near: 8, swing: ['hair', 0.05] },
  bow: { on: 'head', near: 1, swing: ['ear', -0.4] },
  ahoge: { on: 'head', near: 3, swing: ['tip', 1] },
  flower: { on: 'head', near: 3 },
  star: { on: 'head', near: 4 },
  ribbon: { on: 'head', near: 2, swing: ['hang', 0.8], soft: true },
  tassel: { on: 'head', near: 3, swing: ['tip', 0.8], soft: true },
};
/** 五官贴在脸的最前面。 */
const FEATURE = 12;
const rad = (degrees: number) => (degrees * Math.PI) / 180;
const rotate = ([x, y]: Point, a: number): Point => [x * Math.cos(a) - y * Math.sin(a), y * Math.cos(a) + x * Math.sin(a)];
const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v));
/** 角度折回 -π 到 π。 */
const wrap = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));
const between = (a: V3, b: V3, k: number): V3 => [
  a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k,
];

type Joint = keyof Pose;
const JOINTS = Object.keys(REST) as Joint[];
/** 每个关节的弹簧：跟得多紧（乘在动作的 snap 上）、晃几下才停（越小越晃）。头比身子慢半拍。 */
const FEEL: Partial<Record<Joint, [number, number]>> = {
  y: [1.9, 0.95],
  crouch: [1.35, 0.42],
  tiptoe: [1.7, 0.85],
  tall: [1.35, 0.42],
  hip: [1.1, 0.6],
  lean: [1.15, 0.56],
  shrug: [1.3, 0.5],
  tilt: [0.95, 0.52],
  yaw: [1, 0.66],
  pitch: [0.95, 0.55],
  lookX: [1.9, 0.9],
  lookY: [1.9, 0.9],
};
const NORMAL_FEEL: [number, number] = [1.3, 0.62];

/** 一条胳膊：手腕、胳膊肘各由三根弹簧牵着，在空间里走弧线。 */
class Reaching {
  hand: Hand;
  compact = false;
  private settling = false;
  exposed = 0;
  front = false;
  inFront = false;
  private returning?: { time: number; from: ArmPose; duration: number; held?: { fore: number; flex: number } };
  private lifting?: { time: number; from: ArmPose; fore: number; duration: number; guided: boolean };
  /** 手额外转了多少，弧度。 */
  turn = 0;
  /** 换手势的一瞬间缩一下，看不出是换的。 */
  readonly pop = new Spring(1);
  private readonly at: Spring[];
  private readonly pole: Spring[];
  private readonly flex: Spring;
  private palm: number;
  private fore: number;
  private wiping = false;
  private waveFromTap = false;
  pose: ArmPose;
  constructor(
    readonly sleeve: Sleeve,
    rest: Limb,
    private readonly left: boolean,
    private readonly mitt = false,
    private readonly underCape = false,
  ) {
    this.hand = rest.hand;
    this.at = rest.at.map((v) => new Spring(v));
    this.pole = (rest.elbow ?? [0, 1, 0]).map((v) => new Spring(v));
    this.turn = rad(rest.spin ?? 0);
    this.palm = this.axis + this.turn;
    this.pose = this.targetPose();
    const d = heading(this.pose);
    this.fore = Math.atan2(d[1], d[0]);
    this.flex = new Spring(wrap(this.palm - this.fore));
  }
  get drawing(): Hand {
    if (this.hand === 'rest') return this.left ? (this.mitt ? 'mittFar' : 'stillFar') : (this.mitt ? 'mittNear' : 'stillNear');
    if (this.mitt && this.hand === 'stillFar') return 'mittFar';
    if (this.mitt && this.hand === 'stillNear') return 'mittNear';
    return this.hand;
  }
  private get axis(): number {
    return palmAxis(this.drawing, this.left, this.sleeve.natural);
  }
  get palmAngle(): number {
    return this.axis + this.turn;
  }
  private targetPose(): ArmPose {
    const at = (list: Spring[]) => list.map((s) => s.value) as unknown as V3;
    return { hand: at(this.at), pole: at(this.pole) };
  }
  private followPath(path: ArmPath, dt: number): void {
    const next = traceArm(path, this.pose, this.fore, dt);
    this.returning = this.lifting = undefined;
    this.wiping = this.waveFromTap = this.settling = false;
    this.front = this.inFront = path.raised;
    this.exposed = 0;
    this.compact = path.raised;
    this.pose = next.pose;
    this.fore = next.turn;
    this.hand = path.hand;
    this.at.forEach((s, i) => { s.value = this.pose.hand[i]!; s.speed = 0; });
    this.pole.forEach((s, i) => { s.value = this.pose.pole[i]!; s.speed = 0; });
    this.pop.update(1, dt, 26, 0.55);
    this.flex.value = path.flex;
    this.flex.speed = 0;
    this.palm += clamp(wrap(this.fore + path.flex - this.palm), -12 * dt, 12 * dt);
    this.turn = wrap(this.palm - this.axis);
  }
  update(goal: Limb, rest: Limb, dt: number, snap: number, passWave = false, onCards = false, path?: ArmPath): void {
    if (path) return this.followPath(path, dt);
    const natural = this.sleeve.natural && !onCards;
    const low = (name: Hand) => name === 'rest' || name === 'stillFar' || name === 'stillNear';
    const down = low(goal.hand);
    const fingertip = (name: Hand) => name === 'scratch' || name === 'tap';
    const face = (name: Hand) => name === 'touch' || name === 'cheek' || name === 'chin' || fingertip(name);
    if (!goal.liftFromSide && !(face(goal.hand) && goal.front)) this.lifting = undefined;
    else if (!this.lifting && low(this.hand) && this.pose.hand[1] > 0.55) {
      const quick = goal.hand === 'cheer' || goal.hand === 'refuse';
      const duration = goal.hand === 'startled' ? (natural ? 0.235 : 0.17) : quick ? 0.245 : 0.33;
      const guided = quick || goal.hand === 'startled' || fingertip(goal.hand);
      this.lifting = { time: 0, from: this.pose, fore: this.fore, duration, guided };
    }
    // 手离开脸和胸口时绕身体外侧落下，前臂到达体侧后才允许衣身遮住它。
    if (!down) this.returning = undefined;
    else if (!this.returning && !low(this.hand) && (this.pose.hand[1] < 0.5 || this.hand === 'cheer' || this.hand === 'startled')) {
      const quick = this.hand === 'startled' || this.hand === 'refuse' || this.hand === 'cheer' || this.hand === 'pick';
      const held = fingertip(this.hand) || quick ? { fore: this.fore, flex: this.flex.value } : undefined;
      this.returning = { time: 0, from: this.pose, duration: quick ? (natural ? 0.31 : 0.27) : 0.38, held };
    }
    if (!down) this.settling = false;
    else if (this.returning?.held) this.settling = true;
    let elbow = goal.elbow ?? rest.elbow!;
    let at = goal.at;
    let w = snap * 1.3;
    let bearing = goal.bearing === undefined ? undefined : rad(goal.bearing);
    if (this.lifting) {
      const { from, fore } = this.lifting;
      const q = Math.min(1, (this.lifting.time += dt) / this.lifting.duration);
      const k = q * q * (3 - 2 * q), arc = 4 * k * (1 - k);
      const d = heading({ hand: at, pole: elbow });
      const angle = Math.atan2(d[1], d[0]);
      // 两边沿相反方向屈肘，手腕从同侧体外绕到脸前。
      const sign = this.left ? 1 : -1;
      const target = this.lifting.guided ? (bearing ?? angle) : angle;
      bearing = fore + sign * ((wrap((target - fore) * sign) + Math.PI * 2) % (Math.PI * 2)) * q;
      const x = from.hand[0] + (at[0] - from.hand[0]) * k;
      at = [
        natural ? besideBody(x, -sign, arc) : x - sign * 0.17 * arc,
        from.hand[1] + (at[1] - from.hand[1]) * k,
        from.hand[2] + (at[2] - from.hand[2]) * k + 0.22 * arc,
      ];
      w = Math.max(w, 30);
      if (q === 1) this.lifting = undefined;
    }
    if (this.returning) {
      const { from } = this.returning;
      const q = Math.min(1, (this.returning.time += dt) / this.returning.duration);
      const k = q * q * (3 - 2 * q), arc = 4 * k * (1 - k);
      const side = this.left ? -1 : 1;
      const through = (a: V3, b: V3, x: number, y: number, z: number): V3 => [
        a[0] + (b[0] - a[0]) * k + x * arc,
        a[1] + (b[1] - a[1]) * k + y * arc,
        a[2] + (b[2] - a[2]) * k + z * arc,
      ];
      at = through(from.hand, at, natural ? 0 : side * 0.33, 0, 0.28);
      if (natural) at = [besideBody(at[0], side, arc), at[1], at[2]];
      elbow = through(from.pole, elbow, side * (natural ? 0.25 : -0.42), 0.09, 0.24);
      if (this.returning.held) {
        // 食指先从颊侧离开，再随小臂沿身体外侧转下，避免掠过眼睛。
        const { fore } = this.returning.held;
        const home = heading({ hand: rest.at, pole: rest.elbow! });
        const angle = Math.atan2(home[1], home[0]);
        const arc = (wrap((fore - angle) * -side) + 2 * Math.PI) % (2 * Math.PI);
        bearing = fore + side * arc * smooth(this.returning.duration < 0.3 ? 0 : 0.23, 1, q);
      }
      w = Math.max(w, 23);
      if (q === 1) this.returning = undefined;
    }
    this.front = !!goal.front;
    this.exposed = damp(this.exposed, goal.exposed ?? 0, 26, dt);
    this.at.forEach((s, i) => s.update(at[i]!, dt, w, this.front || this.returning ? 0.9 : 0.75));
    this.pole.forEach((s, i) => s.update(elbow[i]!, dt, w, 0.85));
    // 快速切换时食指可能刚伸到牌边，小臂仍斜向下。让肘追腕，直到这次摆手结束。
    if (!goal.liftFromSide) this.waveFromTap = false;
    else if (this.hand === 'touch' && wrap(this.fore) > rad(23)) this.waveFromTap = true;
    const raising = low(this.hand) && this.pose.hand[1] > (fingertip(goal.hand) ? 0.73 : 0.57) && (face(goal.hand) || goal.hand === 'wave');
    const withdrawing = this.returning && (natural && this.hand === 'startled' ? this.pose.hand[1] < 0.88 : this.returning.time < (fingertip(this.hand) ? 0.245 : 0.16)) &&
      (face(this.hand) || this.hand === 'fist' || this.hand === 'cheer' || this.hand === 'startled');
    if (!raising && !withdrawing && goal.hand !== this.hand) [this.hand, this.pop.value] = [goal.hand, 0.9];
    this.pop.update(1, dt, 26, 0.55);
    // 换手势时保持真实掌心的朝向。每幅手稿自己的方向只在绘制时扣除。
    if (goal.hand === 'wipe' || (goal.exposed !== undefined && down)) this.wiping = true;
    else if (!down || this.returning) this.wiping = false;
    this.compact = goal.hand === 'startled' || goal.hand === 'cheer' || goal.hand === 'refuse' || passWave || fingertip(goal.hand) || this.settling;
    const tracking = this.compact || goal.hand === 'pick' || goal.hand === 'card';
    const locked = this.wiping || this.waveFromTap || tracking || (face(goal.hand) && !!goal.front);
    const guided = natural
      ? armBesideBody(this.targetPose(), this.pose, this.fore, dt, this.left, goal.hand, bearing, locked, tracking, passWave)
      : steer(this.targetPose(), this.fore, dt, bearing, locked, tracking);
    if (bearing === undefined && !guided.pose.elbow) this.wiping = this.settling = false;
    // 披肩下的肘先沿衣摆下缘前送，等小臂转向扇面后再抬至牌边。
    this.pose = this.underCape && goal.hand === 'pick'
      ? followElbow(this.pose, guided.pose, guided.turn, dt)
      : guided.pose;
    this.fore = guided.turn;
    const [x, y, z] = this.pose.hand;
    const settled = down && !this.returning && y > 0.62 && (this.left ? x < -0.09 : x > 0.06) && Math.hypot(x - goal.at[0], y - goal.at[1]) < 0.095;
    if (this.front || z > 0.26 || goal.hand === 'hip' || goal.hand === 'grip') this.inFront = true;
    else if (settled) this.inFront = false;
    const end = heading({ hand: at, pole: elbow });
    const target = this.axis + rad(goal.spin ?? 0);
    const limit = rad(this.front ? 37 : 49);
    const axis = natural && this.front ? this.fore : (bearing ?? Math.atan2(end[1], end[0]));
    const flex = this.returning?.held
      ? this.returning.held.flex * (1 - smooth(0.05, 0.2, this.returning.time))
      : goal.hand === 'rest' || this.returning || this.lifting || raising ? 0 : clamp(wrap(target - axis), -limit, limit);
    this.flex.update(flex, dt, Math.max(22, w), 0.87);
    const wanted = this.fore + clamp(this.flex.value, -limit, limit);
    this.palm += clamp(wrap(wanted - this.palm), -12 * dt, 12 * dt);
    this.turn = wrap(this.palm - this.axis);
  }
}

/**
 * 分层角色：立绘拆成几十层，各自平移、旋转、弯曲。静止时拼起来就是原画。
 * 脚踩在地上，腿、胯、脊柱、头一节带一节；胳膊和手是照立体的样子现画的。每一节都用弹簧追目标，
 * 头发、尾巴、裙摆、耳朵再慢半拍。坐标用画稿的单位：脚底是原点，头顶约 -680。
 */
export class Puppet {
  /** 常规头身比的角色，四肢按关节转动。 */
  readonly natural: boolean;
  /** 手里的牌数。 */
  cards = 0;
  /** 第一张牌正在飞来，先抬手等牌，手里暂时还没有牌背。 */
  receiving = false;
  /** 正要打出去的牌，夹在举起来的那只手里。 */
  load: readonly number[] = [];
  /** 看向哪边：-1 画面左，1 画面右；看着某人时用。 */
  facing = 0;
  /** 正对镜头的一家从胸前向前下方送牌。 */
  tableFront = false;
  /** 身子朝哪边站：1 画面右，-1 画面左。立绘朝左，朝右就整个镜像。 */
  aim: -1 | 1 = -1;
  /** 这个人此刻说话有多响，0–1；嘴跟着张合。 */
  voice = 0;
  /** 闲着时会不会自己找点小动作。 */
  restless = true;
  private said = 0;
  private readonly rig: Rig;
  /** 胯的高度：腿从这里往下长。 */
  private readonly hip: number;
  private readonly pose: Pose = { ...REST };
  private readonly joints = Object.fromEntries(JOINTS.map((key) => [key, new Spring(REST[key])])) as Record<Joint, Spring>;
  private readonly arms: Record<Side, Reaching>;
  private readonly rest: Record<Side, Limb>;
  private readonly features: Face;
  private readonly hair = new Spring();
  private readonly tip = new Spring();
  private readonly tail = new Spring();
  private readonly skirt = new Spring();
  private clip: Clip = 'idle';
  /** 正在演发出来的表情，演完接着做 after。 */
  private acting = false;
  private after: Clip = 'idle';
  /** 发了一句话，嘴还要动多久（秒）。 */
  private chatter = 0;
  private clock = Math.random() * 20;
  private time = 0;
  /** 这回用哪种演法，0 到 1。 */
  private take = 0;
  private sourceCount = 1;
  private pickupFrom?: ArmPose;
  private feeling: Mood = 'normal';
  private act: Act = {};
  private blink = 2 + Math.random() * 2;
  private fidget: Fidget | null = null;
  private fidgetTime = 0;
  /** 连续保持中立姿势的时间。给上一次动作的手臂留出回落时间。 */
  private resting = 0;
  private boredom = 3 + Math.random() * 5;
  private greyNow = 0;
  private greyGoal = 0;
  private lastX = 0;
  private sign: Act['sign'];
  private signTime = 0;
  private signAlpha = 0;

  constructor(
    readonly id: string,
    private readonly sheet: Sheet<Rig>,
  ) {
    const rig = sheet.meta;
    const natural = false;
    this.natural = natural;
    this.rig = this.natural
      ? { ...rig, sleeve: { ...rig.sleeve, natural: true }, skin: { ...rig.skin, natural: true }, palm: rig.palm * 0.88 }
      : rig;
    this.features = new Face(this.rig.look, this.natural ? this.rig.skin.fill : undefined);
    this.hip = sheet.layers.get('leg-r')!.y + 10;
    const { arms, sleeve } = this.rig;
    this.rest = { l: this.settle('l', ARMS.farRest), r: this.settle('r', ARMS.nearRest) };
    this.arms = {
      l: new Reaching({ ...sleeve, long: arms.l.long }, this.rest.l, true, this.rig.mitt, natural && sheet.layers.has('cape')),
      r: new Reaching({ ...sleeve, long: arms.r.long }, this.rest.r, false, this.rig.mitt),
    };
  }
  /** 动作是照通用的身材编的；静止的胳膊按各人立绘上的角度摆。 */
  private settle(side: Side, limb: Limb): Limb {
    // 空着的陪衬手顺着衣摆垂下，长臂的捧脸在一轮结束前沿体侧放回。
    if (this.natural && limb.hand === 'airy') {
      const home = this.rest[side];
      if (this.clip !== 'love') return home;
      const sway = smooth(0.13, 0.92, this.time) * (1 - smooth(1.25, 1.85, this.time));
      return { ...home, at: between(home.at, limb.at, 0.61 * sway), spin: (home.spin ?? 0) - 13 * sway };
    }
    if (this.natural && limb.hand === 'tuck') {
      const home = this.rest[side];
      return { ...home, at: between(home.at, limb.at, 0.24) };
    }
    // 长臂从身侧抬拳，避免握拳的第一拍小臂朝向镜头、袖口盖住手指。
    if (this.natural && side === 'l' && this.clip === 'like') return { ...limb, liftFromSide: true };
    if (limb.hand !== 'stillFar' && limb.hand !== 'stillNear') return limb;
    const [x, y] = (side === 'l' ? ARMS.farRest : ARMS.nearRest).at;
    const { rest, spin } = this.rig.arms[side];
    const a = rad(rest) - Math.atan2(Math.abs(x), y);
    const [sin, cos] = [Math.sin(side === 'l' ? a : -a), Math.cos(a)];
    // 手指自然顺着小臂下垂。
    const offset = spin ?? (this.natural ? (45 - rest) * (side === 'l' ? -1 : 1) : 0);
    return { ...limb, spin: (limb.spin ?? 0) + offset, at: [limb.at[0] * cos - limb.at[1] * sin, limb.at[0] * sin + limb.at[1] * cos, limb.at[2]] };
  }

  /** 脸的中心，画稿坐标；特写按它来构图。 */
  get face(): Point {
    const [x, y] = this.rig.face;
    return [x * this.flip, y];
  }
  private get flip(): 1 | -1 {
    return this.aim > 0 ? -1 : 1;
  }

  /** 提前备好 unit 倍大小的图，免得放大的头几帧发虚。 */
  async warm(unit: number): Promise<void> {
    await this.sheet.prepare(unit);
  }

  /** 指定 from 时从该秒重新演起，正常同步同一个循环动作时保留进度。 */
  play(clip: Clip, from?: number): void {
    const loops = !LENGTH[clip];
    if (this.clip === clip && loops && from === undefined) return;
    // 待机和思考可等表情结束，牌局结果则要立即切换。
    if (this.acting && (clip === 'idle' || clip === 'think')) {
      this.after = clip;
      return;
    }
    this.acting = false;
    this.clip = clip;
    this.time = from ?? 0;
    if (clip === 'lose' || clip === 'cry') this.features.update('cry', 0.1, { blink: 0, snap: 55 });
    if (clip === 'angry') this.features.update('angryPuff', 0.1, { blink: 0, snap: 55 });
    this.resting = 0;
    if (clip === 'play' || clip === 'slam') {
      this.sourceCount = clamp(Math.max(this.cards, this.load.length), 1, 13);
      this.pickupFrom = this.arms.l.pose;
    }
    this.take = Math.random();
    if (this.fidget) this.finishFidget();
    else if (clip === 'idle') this.boredom = 3 + Math.random() * 5;
  }

  /** 手头没事。 */
  get free(): boolean {
    return this.clip === 'idle' && !this.fidget;
  }

  get canReact(): boolean {
    return this.free && this.resting >= 0.4;
  }

  /** 发了个表情，跟着演一段。正忙着出牌、报牌就算了。 */
  express(emote: Emote): void {
    if (LENGTH[this.clip] && !this.acting) return;
    const after = this.acting ? this.after : this.clip;
    this.play(emote);
    [this.acting, this.after] = [true, after];
  }

  /** 打字说了句话：嘴跟着动一会儿。 */
  chat(length: number): void {
    this.chatter = clamp(length * 0.16, 0.7, 2.6);
  }

  mood(mood: Mood): void {
    this.feeling = mood;
  }

  /** 0 正常，1 褪色（掉线、托管）。 */
  grey(amount: number): void {
    this.greyGoal = amount;
  }

  update(dt: number): void {
    const wasFree = this.free;
    this.clock += dt;
    this.time += dt;
    // 长帧可能越过松手时刻，飞牌取得起点前保留夹牌姿势。
    if (this.load.length && (this.clip === 'play' || this.clip === 'slam')) {
      this.time = Math.min(this.time, ((this.clip === 'play' ? RELEASE_MS : SLAM_MS) - 1) / 1000);
    }
    if (this.time > (LENGTH[this.clip] ?? Infinity)) {
      const next = this.acting ? this.after : 'idle';
      this.acting = false;
      this.play(next);
    }
    const free = this.clip === 'idle' || this.clip === 'think';
    const { holding, touch } = this;
    const laughing = this.natural && this.clip === 'laugh';
    this.act = laughing ? naturalLaugh(this.time, this.rest, holding ? HOLD(touch, this.clock) : undefined)
      : { ...CLIPS[this.clip](this.clip === 'idle' ? this.clock : this.time, touch, this.take, this.cards) };
    if (this.clip === 'idle') Object.assign(this.act, MOODS[this.feeling](this.clock, touch), this.fiddle(dt));
    this.resting = wasFree && this.free ? this.resting + dt : 0;
    if (!laughing && (holding || this.act.delivery)) {
      const hold = HOLD(touch, this.clock);
      if (holding && this.clip === 'angry' && this.act.near?.hand === 'hip') {
        // 叉腰时手牌随掌心落到腰侧，仍用握牌手型描绘扇面。
        const { at, elbow } = this.act.near;
        const k = smooth(0, 0.1, this.time) * (1 - smooth(1.04, 1.2, this.time));
        this.act.near = {
          ...hold, at: between(hold.at, [at[0] + 0.06, at[1], 0.38], k),
          elbow: between(hold.elbow!, elbow!, k), front: true,
        };
      } else if (holding || this.act.delivery!.time * 1000 < PICKUP_MS + 50) {
        this.act.near = hold;
      }
    }
    const goal: Pose = { ...REST };
    for (const key of JOINTS) goal[key] = this.act[key] ?? REST[key];
    const toward = this.act.face === 'glance' ? 0 : this.facing * this.flip;
    goal.yaw += toward * (free ? 0.6 : 0.35);
    goal.lookX += toward * 1.8;
    if (this.natural) {
      // 长腿人物的动作重心在上半身。起落只平移，腰和膝盖分别绕关节转。
      goal.tall = 1;
      goal.roll = 0;
      if (this.act.stamp === undefined) goal.hip = goal.crouch = 0;
      goal.lean = clamp(goal.lean * 0.42, -4, 4);
      goal.tilt = clamp(goal.tilt * 0.58, -8, 8);
      goal.shrug *= 0.42;
      goal.y *= this.clip === 'win' ? 0.32 : 0.65;
      goal.kickL = clamp(goal.kickL * 0.24, 0, 7);
      goal.kickR = clamp(goal.kickR * 0.24, 0, 7);
    } else if (!this.act.stamp) {
      goal.crouch = Math.min(goal.crouch * 0.8, -this.hip * 0.1);
    }
    const { joints, pose } = this;
    const snap = this.act.snap ?? 9;
    const flying = pose.y < -4;
    for (const key of JOINTS) {
      const [w, z] = FEEL[key] ?? NORMAL_FEEL;
      pose[key] = joints[key].update(goal[key], dt, snap * w, z);
    }
    if (pose.y > 0) [pose.y, joints.y.value] = [0, 0];
    // 脚一落地，膝盖顺势往下一沉再弹起来
    if (!this.natural && flying && pose.y >= -4) joints.crouch.speed += clamp(joints.y.speed, 0, 500) * 0.5;
    pose.crouch = this.act.stamp
      ? clamp(pose.crouch, -7, -this.hip * 0.18)
      : clamp(pose.crouch, -4, -this.hip * 0.13);
    pose.tiptoe = clamp(pose.tiptoe, 0, 1);
    const near = this.settle('r', this.act.near ?? ARMS.nearRest);
    const path = (side: Side, limb: Limb) => this.natural
      ? armPath(this.clip, this.time, side === 'l', limb, this.rest[side], touch) : undefined;
    this.arms.r.update(near, this.rest.r, dt, holding ? Math.max(12, snap) : snap, false, holding, path('r', near));
    if (this.act.delivery) this.act.far = this.delivering(this.act.delivery);
    const far = this.settle('l', this.act.far ?? ARMS.farRest);
    this.arms.l.update(far, this.rest.l, dt, snap, this.clip === 'pass' && far.hand === 'wave', !!this.act.delivery || (holding && this.clip === 'think'), path('l', far));
    // 惯性：头转得越快、身体动得越猛，甩得越大
    const push = pose.x + pose.hip - this.lastX;
    this.lastX = pose.x + pose.hip;
    const sink = joints.y.speed + joints.crouch.speed;
    this.hair.update(-pose.tilt * 0.5 - pose.lean * 0.55 - push * 0.7 + wave(this.clock, 0.21) * 1.1, dt, 7.7, 0.36);
    this.tip.update(-pose.tilt * 1.2 - pose.lean * 0.6 + pose.y * 0.1 + clamp(sink * 0.05, -26, 26) + wave(this.clock, 0.33) * 2.5, dt, 11, 0.27);
    this.tail.update(wave(this.clock, 0.3) * 6 - pose.lean * 1.4 + pose.y * 0.12, dt, 5.1, 0.31);
    this.skirt.update(clamp(-joints.hip.speed * 0.09 - joints.lean.speed * 0.07 - pose.lean * 0.25, -18, 18) + wave(this.clock, 0.23) * 1.2, dt, 9, 0.3);
    this.greyNow = damp(this.greyNow, this.greyGoal, 5, dt);
    this.chatter -= dt;
    // 一个字张一次嘴，有大有小
    const words = this.chatter > 0 ? Math.max(0, wave(this.clock, 3.4)) ** 0.7 * (0.5 + 0.42 * Math.abs(wave(this.clock, 0.83))) : 0;
    const voice = Math.max(this.voice, words);
    this.said = damp(this.said, voice, voice > this.said ? 45 : 18, dt);
    this.blink -= dt;
    if (this.blink < -0.17) this.blink = Math.random() < 0.18 ? 0.12 : 2 + Math.random() * 3.5;
    const blink = this.act.blink ?? (this.blink < 0 ? 1 - Math.abs(this.blink + 0.085) / 0.085 : 0);
    this.features.lookX = pose.lookX;
    this.features.lookY = pose.lookY * 0.8;
    this.features.turn = this.act.face === 'glance' ? clamp(pose.yaw, -1, 1) * this.glanceBlend : undefined;
    this.features.glasses = this.sheet.layers.has('glasses');
    // 大厅张望结束前交回站姿五官，让切回完整站姿时的嘴型连续。
    const resume = this.act.face === 'glance' && this.fidget && this.fidgetTime >= this.fidget.length - 0.08;
    this.features.update(resume ? 'rest' : this.act.face ?? 'rest', dt, { blink, said: this.said, flap: this.act.flap, grey: this.greyNow, snap: Math.max(13, snap) });
    if (this.act.sign !== this.sign && this.signAlpha < 0.05) [this.sign, this.signTime] = [this.act.sign, 0];
    this.signTime += dt;
    this.signAlpha = damp(this.signAlpha, this.act.sign && this.act.sign === this.sign ? 1 : 0, 14, dt);
  }

  /** 大厅从图册站姿进入张望并在最后一拍回正。 */
  private get glanceBlend(): number {
    if (!this.fidget) return 1;
    const end = this.fidget.length;
    return smooth(0, 0.1, this.fidgetTime) * (1 - smooth(end - 0.17, end, this.fidgetTime));
  }

  private finishFidget(): void {
    this.fidget = null;
    this.fidgetTime = 0;
    this.boredom = 5 + Math.random() * 7;
    this.resting = 0;
  }

  /** 闲着没事时，隔几秒来个小动作。 */
  private fiddle(dt: number): Act {
    if (this.fidget) {
      this.fidgetTime += dt;
      if (this.fidgetTime < this.fidget.length) return this.fidget.act(this.fidgetTime, this.touch);
      this.finishFidget();
    }
    this.boredom -= dt;
    if (this.restless && this.boredom < 0 && this.feeling !== 'sad' && this.feeling !== 'smug') {
      const list = FIDGETS.filter((f) => !f.free || !this.cards);
      this.fidget = list[Math.floor(Math.random() * list.length)]!;
      this.fidgetTime = 0;
    }
    return {};
  }

  private get holding(): boolean {
    return (this.cards > 0 || this.receiving) && this.clip !== 'win' && this.clip !== 'lose';
  }

  // ---------- 骨架 ----------
  /** 鞋尖固定，鞋跟绕前掌抬起。踝点随鞋转，膝盖和身子随踝点平移。 */
  private get ankleShift(): Point {
    if (!this.pose.tiptoe) return [0, 0];
    const [x, y] = rotate([39, -68], -rad(12) * this.pose.tiptoe);
    return [x - 39, y + 68];
  }
  /** 身子某个高度上的一截现在在哪。 */
  private slice(y: number): Slice {
    const { pose, rig, hip } = this;
    if (this.natural) {
      const turn = rad(pose.lean);
      const shift = pose.tiptoe > 0.001 ? this.ankleShift : undefined;
      return {
        x: pose.hip + (hip - y) * Math.sin(turn) + (shift?.[0] ?? 0),
        y: pose.crouch + hip + (y - hip) * Math.cos(turn) + (shift?.[1] ?? 0),
        turn,
      };
    }
    const at = spine(hip, rig.neck[1], pose.hip, pose.crouch, rad(pose.lean))(y);
    if (pose.tiptoe) {
      const [dx, dy] = this.ankleShift;
      at.x += dx;
      at.y += dy;
    }
    const up = clamp((hip - y) / (hip - rig.neck[1]), 0, 1);
    // 吸气时胸口往上抬一点；耸肩时肩膀和领口跟着起来
    at.y -= wave(this.clock, 0.28) * 1.4 * up + pose.shrug * 0.45 * clamp((up - 0.6) / 0.4, 0, 1);
    return at;
  }
  /** 头转了多少度：自己的倾斜，加上身子带过来的一部分。 */
  private get headTurn(): number {
    return this.pose.tilt + this.pose.lean * 0.4;
  }
  private get headDrop(): number {
    const dip = this.act.stamp ? this.act.stamp.impact * 13 - this.act.stamp.lift * 5 : 0;
    return dip - this.pose.pitch * 1.5 - this.said * 3 + this.pose.shrug * 0.35 - wave(this.clock, 0.28) * 0.6;
  }
  /** 头上的一点现在在哪。 */
  private onHead([x, y]: Point): Point {
    const { neck } = this.rig;
    const [nx, ny] = onSlice(this.slice(neck[1]), neck[0]);
    const a = rad(this.headTurn);
    const { yaw, pitch } = this.pose;
    const scale = this.features.scale;
    const dx = x - neck[0] + yaw * FEATURE * scale - Math.abs(yaw) * 0.05 * (x - this.rig.face[0]);
    const dy = y - neck[1] - (pitch + this.said * 0.45) * 6 * scale;
    return [nx + yaw * 2 * scale + dx * Math.cos(a) - dy * Math.sin(a), ny + this.headDrop + dx * Math.sin(a) + dy * Math.cos(a)];
  }
  private onBody([x, y]: Point): Point {
    return onSlice(this.slice(y), x);
  }
  private shoulder(side: Side): Point {
    const [x, y] = this.onBody(this.rig.arms[side].shoulder);
    return [x + (this.natural ? 0 : this.pose.yaw * 1.5), y - this.pose.shrug * 0.75];
  }

  /** 端着的那把牌，拳头握在哪。 */
  private get grasp(): Point {
    const { arms, neck } = this.rig;
    return [neck[0] + 8, Math.max(neck[1] + 92, arms.r.shoulder[1] + arms.r.long * 0.52)];
  }
  /** 要让手碰到身上某处，手腕该在哪。 */
  private readonly touch: Touch = (role, spot, hand, { dx = 0, dy = 0, z, spin, elbow, index = 0 } = {}) => {
    const { rig, grasp } = this;
    const side: Side = role === 'far' ? 'l' : 'r';
    const out = side === 'l' ? -1 : 1;
    const { shoulder, long, rest } = rig.arms[side];
    // 披肩下的持牌臂贴近腰侧，肘弯从金边下面露出来。
    if (side === 'r' && hand === 'grip' && this.sheet.layers.has('cape')) elbow = [0.55, 1, -0.45];
    if (spot === 'down') {
      // 垂手时保留每人原画的肩腕偏角，肘微微外展，掌心顺着小臂落下。
      const a = rad(rest * (this.natural ? 1 : 0.9));
      const z = side === 'l' ? -0.06 : 0.1;
      const span = Math.sqrt(0.994 ** 2 - z * z);
      return { hand: 'rest', at: [out * span * Math.sin(a), span * Math.cos(a), z], elbow: [out, 0.1, -0.38] };
    }
    const { eyes, mouth, chin } = rig.look;
    const eye = eyes[side === 'l' ? 0 : 1];
    const scale = this.features.scale;
    const [sx, sy] = this.shoulder(side);
    const scratch = hand === 'scratch' && this.clip === 'sweat' ? scratchMotion(this.time) : undefined;
    const tip = spotOn(hand, 'tip', side === 'l', rig.palm, scratch);
    if (spot === 'chest' && (hand === 'startled' || hand === 'refuse' || hand === 'wave' || hand === 'cheer')) {
      // 胸前的手势以两肩的中点为准。短臂人物不必随摇头把手横移到另一侧。
      const a = rig.arms.l.shoulder, b = rig.arms.r.shoulder;
      const centre = (a[0] + b[0]) * 0.5;
      const halfWidth = Math.max((b[0] - a[0]) * 0.5, rig.palm * (this.natural ? 62 : 73));
      const [x, y] = this.onBody([centre + out * halfWidth + dx * scale, (a[1] + b[1]) * 0.5 + dy * scale]);
      return {
        hand, spin, at: reach([x - sx, y - sy], [0, 0], 0, z ?? 0.55, long),
        elbow: elbow ?? [out * 0.52, 1, 0.04], front: true,
      };
    }
    if (spot === 'fan' && hand === 'pick') {
      // 按实际扇面的牌序取得上边缘，移动时在相邻的两张牌之间连续滑过。
      const held = this.arm('r');
      const [px, py] = this.fanPivot(held.near);
      const n = clamp(this.cards, 1, 13);
      const a = this.fanAngle(clamp(index, 0, n - 1), n);
      const [u, v] = rotate([dx * scale, -80 + dy * scale], a);
      const target: Point = [held.x + px + u - sx, held.y + py + v - sy];
      return {
        hand, spin: spin ?? 0, at: reach(target, tip, rad(spin ?? 0), z ?? 0.52, long),
        elbow: elbow ?? [-0.6, 0.9, -0.45], front: true,
      };
    }
    if (spot === 'cheek' && (hand === 'tap' || hand === 'scratch')) {
      const spread = Math.abs(eyes[1][0] - eyes[0][0]);
      const below = eye[1] + 20.6 * eye[3] + (this.natural ? 19 : 13) * scale + (this.sheet.layers.has('glasses') ? 4 : 0);
      const [x, y] = this.onHead([mouth[0] + out * (this.natural ? 0.48 : 0.35) * spread + dx * scale, below + dy * scale]);
      const angle = spin ?? 0;
      return {
        hand, spin: angle, at: reach([x - sx, y - sy], tip, rad(angle), z ?? 0.54, long),
        elbow: elbow ?? [out * 0.56, 1, 0.38], front: true,
      };
    }
    const spots: Record<Exclude<Spot, 'down'>, [Point, boolean]> = {
      cheek: hand === 'cheek'
        ? [[eye[0] + out * 20 * this.features.scale, eye[1] + 20 * eye[3] + 4], true]
        : [[eye[0] - out * 6 * this.features.scale, Math.max(eye[1] + 21 * eye[3] + 3, mouth[1] - 6 * this.features.scale)], true],
      chin: [[mouth[0] - 6 * this.features.scale, mouth[1] + chin * mouth[2]], true],
      mouth: [[mouth[0], mouth[1]], true],
      eye: [[eye[0] + out * 11.8 * eye[2], eye[1] + 18.6 * eye[3] + 2], true],
      brow: [[eye[0] + out * 8 * this.features.scale, eye[1] - 34 * this.features.scale], true],
      waist: [[shoulder[0] - out * long * 0.16, shoulder[1] + long * 0.78], false],
      chest: [[rig.neck[0] - 6, shoulder[1] + 40], false],
      // 远手来点牌时，点的是扇面靠它那边的牌
      fan: [side === 'r' ? grasp : [grasp[0] + 4, grasp[1] - 45], false],
    };
    const [[px, py], onHead] = spots[spot];
    const unit = hand === 'wipe' || hand === 'cheer' ? scale : 1;
    const contactY = hand === 'wipe' ? Math.max(eye[1] + 5 * eye[3], py + dy * unit) : py + dy * unit;
    const [x, y] = onHead ? this.onHead([px + dx * unit, contactY]) : this.onBody([px + dx, py + dy]);
    const target: Point = [x - sx, y - sy];
    const depth = z ?? (onHead ? 0.6 : 0.52);
    if (hand === 'wipe' || hand === 'cheer') {
      const turn = rad(spin ?? 13);
      return { at: reach(target, tip, turn, depth, long), hand, spin, elbow, front: true };
    }
    if (!onHead) {
      return { at: reach(target, tip, rad(spin ?? 0), depth, long), hand, spin, elbow };
    }
    // 手贴脸时，肘向下、略往外展。转动掌心会改变腕点，所以位置和角度一起求。
    const pole: V3 = elbow ?? [out * 0.22, 1, 0.6];
    const base = palmAxis(hand, side === 'l', this.natural);
    const initial = rad(spin ?? (hand === 'chin' ? 11 : -12));
    let turn = initial;
    for (let i = 0; i < 3; i += 1) {
      const d = heading({ hand: reach(target, tip, turn, depth, long), pole });
      const error = wrap(Math.atan2(d[1], d[0]) - base - turn);
      turn = hand === 'cheek' || hand === 'chin'
        ? clamp(turn + error * 0.21, initial - rad(7), initial + rad(7))
        : clamp(turn + error * 0.58, initial - rad(40), initial + rad(45));
    }
    return { at: reach(target, tip, turn, depth, long), hand, spin: (turn * 180) / Math.PI, elbow: pole, front: true };
  };

  private arm(side: Side): Arm {
    const { sleeve, pose, exposed } = this.arms[side];
    return solve(this.shoulder(side), sleeve, pose, exposed, side === 'l' && this.sleeveless ? 0.145 : 0);
  }

  private get sleeveless(): boolean {
    return this.natural && !this.rig.sleeve.bare && !this.rig.sleeve.cuff && !this.sheet.layers.has('cape');
  }

  private get stretch(): Point {
    if (this.act.stamp) return [1, 1];
    const y = this.natural ? 1 : 1 + clamp((this.pose.tall - 1) * 0.55 - this.joints.y.speed * 0.000025, -0.035, 0.035);
    return [1 + (1 - y) * 0.7, y];
  }

  private fanPivot(near: number): Point {
    const [x, y] = spotOn('grip', 'tip', false, this.rig.palm * near);
    return [x + (this.natural ? -5 : 3), y + (this.natural ? 0 : 6)];
  }

  private fanAngle(i: number, n: number): number {
    const tilt = -0.14 + this.slice(this.grasp[1]).turn + rad(this.hair.value * 0.4);
    const offset = (i - (n - 1) / 2) * Math.min(0.13, 1.15 / n);
    // 抽走左侧的牌时，余牌先保持原扇面各自的角度，再随抽牌进度向掌心合拢。
    const draw = this.act.delivery?.draw ?? 1;
    const removed = this.sourceCount - n;
    if (draw < 1 && removed > 0 && n === this.cards) {
      const start = (i + removed - (this.sourceCount - 1) / 2) * Math.min(0.13, 1.15 / this.sourceCount);
      return tilt + start + (offset - start) * draw;
    }
    return tilt + offset;
  }

  /** 始终在近手扇面上取最左侧的牌，远手的指腹落在同一个夹点。 */
  private delivering(m: Delivery): Limb {
    const nearHand = this.arm('r');
    const [px, py] = this.fanPivot(nearHand.near);
    const [dx, dy] = pickAt(this.fanAngle(0, this.sourceCount));
    const grab: Point = [nearHand.x + px + dx, nearHand.y + py + dy];
    const eyeOffset = this.rig.look.eyes[0][0] - this.rig.arms.l.shoulder[0];
    const arm = playArm(m, this.shoulder('l'), this.rig.arms.l.long, this.rig.palm, grab, this.tableFront, eyeOffset);
    // 初始腕位来自上一动作，取牌只插值位置，掌轴从起手一刻就转向扇面。
    const start = this.pickupFrom;
    if (start && m.lift < 1) {
      return { ...arm, at: between(start.hand, arm.at, m.lift), elbow: between(start.pole, arm.elbow!, m.lift) };
    }
    if (!m.rest) return arm;
    const home = this.rest.l;
    const [x, y] = heading({ hand: home.at, pole: home.elbow! });
    const aim = rad(arm.bearing ?? 0);
    const bearing = aim + wrap(Math.atan2(y, x) - aim) * m.rest;
    return {
      ...arm, at: between(arm.at, home.at, m.rest), elbow: between(arm.elbow!, home.elbow!, m.rest),
      bearing: bearing * 180 / Math.PI, spin: bearing * 180 / Math.PI + 112, exposed: (arm.exposed ?? 0) * (1 - m.rest),
    };
  }

  private packet(m: Delivery, i: number, n: number, near: number): CardFrame {
    const { palmAngle, pop } = this.arms.l;
    const grip = rotate([32 * this.rig.palm * near * pop.value, 0], palmAngle);
    const index = this.flip < 0 ? n - i - 1 : i;
    return packetCard(m, i, n, this.flip, grip, this.fanAngle(0, this.sourceCount), this.fanAngle(index, this.sourceCount), this.tableFront);
  }

  /** 画稿坐标中的牌心和横竖两条边。扇面、指间牌的顺序均与绘制一致。 */
  hand(which: 'throw' | 'hold', index?: number, total?: number): { at: Point; right: Point; down: Point } {
    const side = which === 'throw' ? 'l' : 'r';
    const { x, y, near } = this.arm(side);
    const { hand, turn, pop } = this.arms[side];
    const { pose, rig, flip } = this;
    let offset: Point, right: Point, down: Point;
    if (which === 'hold') {
      const n = clamp(total ?? this.cards, 1, 13);
      const a = this.fanAngle(clamp(index ?? (n - 1) / 2, 0, n - 1), n);
      const [px, py] = this.fanPivot(near);
      const [dx, dy] = rotate([0, -36], a);
      offset = [px + dx, py + dy];
      right = rotate([62 * flip, 0], a);
      down = rotate([0, 88], a);
    } else if (this.act.delivery) {
      const n = clamp(total ?? this.load.length, 1, 5);
      const stamp = this.packet(this.act.delivery, clamp(index ?? 0, 0, n - 1), n, near);
      [offset, right, down] = [stamp.at, stamp.right, stamp.down];
    } else {
      const held = cardOn(hand, true, rig.palm * near * pop.value);
      offset = rotate(held.at, turn);
      right = rotate([held.right[0] * flip, held.right[1] * flip], turn);
      down = rotate(held.down, turn);
    }
    const [kx, ky] = this.stretch;
    const vector = ([u, v]: Point): Point => {
      const [a, b] = rotate([u * kx, v * ky], rad(pose.roll));
      return [a * flip, b];
    };
    const [px, py] = vector([x + offset[0], y + offset[1]]);
    return {
      at: [px + pose.x * flip, py + pose.y],
      right: vector(right),
      down: vector(down),
    };
  }

  // ---------- 画 ----------
  /** 桌沿在身体前面，送牌的前臂在桌沿前面。 */
  get overTable(): boolean {
    return !!this.act.delivery && this.arms.l.inFront;
  }

  /**
   * 以脚底为原点画出来。unit 是一个画稿单位对应的设备像素数，用来挑合适清晰度的图。
   */
  draw(c: CanvasRenderingContext2D, unit: number, pass: PuppetLayer = 'all'): void {
    if (pass === 'overTable' && !this.overTable) return;
    const { pose, rig, sheet, hip, said, greyNow } = this;
    const { yaw } = pose;
    const pitch = pose.pitch + said * 0.45;
    const layer = sheet.brush(c, unit, greyNow);
    const t = (color: string) => tint(color, greyNow);
    const twitch = Math.max(0, wave(this.clock, 0.19)) ** 24 * wave(this.clock, 7) * 9;
    const stamp = this.act.stamp;
    const gust = stamp?.gust ?? 0;
    const hair = this.hair.value;
    const swing: Swing = {
      hair,
      hang: hair * 0.9 - pose.tilt * 0.35 - gust * 7,
      tip: this.tip.value,
      tail: this.tail.value - gust * 7,
      flap: wave(this.clock, 0.55) * 6 + Math.max(0, -pose.y) * 0.25,
      ear: hair * 0.3 + twitch + wave(this.clock, 0.4) * 1.6 + clamp(this.joints.y.speed * 0.02, -9, 9),
      skirt: this.skirt.value,
    };
    const turn = (degrees: number, [x, y]: Point) => {
      if (!degrees) return;
      c.translate(x, y);
      c.rotate(rad(degrees));
      c.translate(-x, -y);
    };
    /** 切几条：每两条之间错开不到半个像素，轮廓才看不出是切的。wide 是离中线最远多远，bent 是一共弯了多少弧度。 */
    const count = (wide: number, bent: number) => Math.round(clamp((wide * Math.abs(bent) * unit) / 0.9, 5, 72));
    /**
     * 横着切成一条条，画成弯的。at 给出画稿里高度为 y 的那条线（中点在 x0）挪到哪、转多少；
     * 每条都斜着拉到下一条的位置上，边对边接得上，轮廓不会一节一节的。
     */
    const strips = (name: string, n: number, x0: number, at: (y: number, index: number) => Slice) => {
      const { x, y, w, h } = sheet.layers.get(name)!;
      const tall = h / n;
      const wide = Math.max(x0 - x, x + w - x0);
      let top = at(y, 0);
      for (let i = 0; i < n; i += 1) {
        const from = y + tall * i;
        const low = at(from + tall, i + 1);
        const a = (top.turn + low.turn) / 2;
        const lap = 0.6 + (wide * Math.abs(low.turn - top.turn)) / 2;
        c.save();
        c.transform(Math.cos(a), Math.sin(a), (low.x - top.x) / tall, (low.y - top.y) / tall, top.x, top.y);
        c.translate(-x0, -from);
        layer(name, [x, from - (i ? lap : 0), x + w, from + tall + (i < n - 1 ? lap : 0)]);
        c.restore();
        top = low;
      }
    };
    /** 绕着 pivot 弯：从上到下 k 从 0 到 1，每处转的角度不同。 */
    const bend = (name: string, pivot: Point, angle: (k: number) => number) => {
      const { x, y, w, h } = sheet.layers.get(name)!;
      const n = count(Math.max(pivot[0] - x, x + w - pivot[0]), rad(angle(1) - angle(0)));
      const chain = strand(y, h, n, pivot, (k) => rad(angle(k)));
      strips(name, n, pivot[0], (_, i) => chain[i]!);
    };
    /** 移到身子高度 y 的那一截上，跟着它一起动。 */
    const onBody = (y: number, near = 0) => {
      const at = this.slice(y);
      c.translate(at.x + yaw * (1.5 + near), at.y);
      c.rotate(at.turn);
      c.translate(0, -y);
    };

    // ---------- 腿：脚踩在原地，胯动到哪儿腿就斜到哪儿 ----------
    let forwardShin: (() => void) | undefined;
    let leftFoot = 0, rightFoot = 0;
    const leg = (name: string) => {
      const kick = name === 'leg-l' ? pose.kickL : pose.kickR;
      const { x, y, w, h } = sheet.layers.get(name)!;
      const centre = x + w / 2;
      if (stamp) {
        const left = name === 'leg-l';
        const knee = stompKnee(this.id);
        const { footX, footY, kneeX, kneeY, planted } = stompLeg(centre, hip, left ? -1 : 1, stamp, pose.hip, pose.crouch, knee);
        if (left) leftFoot = footX;
        else rightFoot = footX;
        if (!left || stamp.lift < 0.045) {
          strips(name, Math.min(32, Math.ceil(h / 9)), centre, planted);
          return;
        }
        // 大腿绕髋转到膝盖，小腿移到裙前，鞋底随膝盖升高转向镜头。
        const offset = stompKneeOffset(this.id);
        // 屈髋时大腿根部藏在腰带内，避免矩形腿层的顶边翻出裙下。
        const flex = Math.max(stamp.lift, stamp.reach * 0.72);
        const rootX = centre + pose.hip + flex * (this.natural ? 3 : 12);
        const rootY = hip + pose.crouch - flex * Math.min(this.natural ? 12 : 55, w * 0.57);
        const dx = kneeX - rootX, dy = kneeY - rootY;
        c.save();
        c.translate(rootX + offset, rootY);
        c.rotate(Math.atan2(-dx, dy));
        c.scale(1, Math.hypot(dx, dy) / Math.max(1, -knee - hip));
        c.translate(-centre - offset, -hip);
        layer(name, [x, y, x + w, -knee + 1]);
        c.restore();
        const rim = this.id === 'deepseek' && stamp.lift >= 0.18;
        forwardShin = () => {
          c.save();
          c.translate(kneeX + offset, kneeY);
          if (rim) stampHem(c, false, t);
          const shin = { dx: footX - kneeX - offset, dy: footY - kneeY, lift: stamp.lift, grey: greyNow, thigh: [-dx, -dy] as Point };
          drawStompShoe(c, this.id, -1, shin);
          if (rim) stampHem(c, true, t);
          c.restore();
        };
        // 还没把裙口顶起时，膝盖仍在原有白褶后面。
        if (this.id === 'deepseek' && !rim) {
          forwardShin();
          forwardShin = undefined;
        }
        return;
      }
      const rising = pose.tiptoe > 0.001;
      const toe = x + w * 0.16;
      const hinge: Point = rising ? [toe + 39, -68] : [centre, this.natural ? Math.max(y + 30, -UNITS / 4) : y + h * 0.5];
      // 身子晃动时围绕脚底转，鞋和小腿保持同一朝向。
      const angle = rising ? -rad(12) * pose.tiptoe : this.natural ? -rad(clamp(kick, 0, 8)) * clamp(-pose.y / 15, 0, 1) : -rad(clamp(kick * 0.7, 0, 22));
      c.save();
      if (!this.natural) {
        c.translate(centre, 0);
        c.rotate(Math.atan2(pose.hip, -hip));
        c.scale(1, 1 + clamp(pose.crouch / hip, -0.055, 0.02));
        c.translate(-centre, 0);
      }
      if (rising) c.translate(...this.ankleShift);
      if (Math.abs(angle) < 0.004) layer(name);
      else {
        // 分界线平分关节夹角，接缝两侧各留一像素。
        for (const side of [-1, 1]) {
          c.save();
          c.translate(...hinge);
          c.rotate(angle / 2);
          c.beginPath();
          c.rect(-w, side < 0 ? -h : -1, w * 2, h + 1);
          c.clip();
          c.rotate((side * angle) / 2);
          c.translate(-hinge[0], -hinge[1]);
          layer(name);
          c.restore();
        }
      }
      c.restore();
    };
    // ---------- 身子：一条条顺着脊柱摆，裙摆再甩一点 ----------
    const body = () => {
      const { x, y, w, h } = sheet.layers.get('body')!;
      const hang = Math.max(1, y + h - hip);
      if (this.natural && !(stamp && hang > 50)) {
        c.save();
        onBody(hip, -1.5);
        if (glance) glance.torso(c, layer);
        else layer('body');
        c.restore();
        return;
      }
      const sway = clamp(this.skirt.value, -hang * 0.07, hang * 0.07);
      const hike = stamp ? (stamp.lift * 0.78 + stamp.reach * 0.22) * Math.min(82, w * 0.18) : 0;
      strips('body', Math.max(stamp ? 48 : 12, count(Math.max(-x, x + w), this.slice(y).turn - this.slice(y + h).turn)), 0, (py) => {
        const at = this.slice(py);
        // 腰以下越往裙边晃得越多
        const low = clamp((py - hip) / hang, 0, 1);
        // 膝盖只顶起抬脚那一侧的裙边，腰带和袖口仍然跟着腰。
        const flare = smooth(22, 45, hang) * smooth(Math.max(y, y + h - Math.max(189, hang)), y + h, py);
        const hem = hike * flare;
        return { x: at.x + yaw * 1.5 - sway * low * low + (glance?.neckShift(py) ?? 0), y: at.y - hem * 0.49 - gust * 21 * flare, turn: at.turn + hem / w };
      });
    };

    // ---------- 胳膊和手 ----------
    const arms = { l: this.arm('l'), r: this.arm('r') };
    /** 伸到身前来的：上臂压在头发底下，小臂和手盖在最上面。 */
    const front = (side: Side) => this.arms[side].inFront;
    const arm = (side: Side, part: 'root' | 'all' | 'upper' | 'fore') => {
      const { sleeve, hand, turn: twist, pop } = this.arms[side];
      const at = arms[side];
      const still = hand === 'stillFar' || hand === 'stillNear' || hand === 'rest';
      const name = this.arms[side].drawing;
      const passWave = name === 'wave' && this.clip === 'pass' && side === 'l';
      const open = name === 'refuse' || passWave
        ? smooth(0.19, 0.34, this.time) * (1 - smooth(1.15, 1.3, this.time)) : 1;
      const push = hand === 'refuse' ? (1 - 0.2 * open) * (1 + 0.18 * smooth(0.36, 0.76, at.z)) : 1;
      const scale = (still ? rig.still : rig.palm) * at.near * pop.value * push;
      const radius = sleeve.cuff
        ? Math.min((name === 'cheek' ? 8 : name === 'wipe' ? 12.2 : 9.5) * scale, sleeve.cuff.r[1] * sleeve.long * at.near * 0.83)
        : at.knots.at(-1)!.r;
      const grip = side === 'r' && this.holding && hand === 'grip';
      // 手腕露出时让小臂盖住牌角，手和小臂连续。
      const coveredShoulder = this.natural && !sleeve.cuff && sheet.layers.has('cape');
      const fanBehind = grip && this.natural && !sleeve.cuff && (coveredShoulder || at.dir[0] < -0.38) && (part === 'fore' || part === 'all');
      const fan = () => {
        c.save();
        c.translate(at.x, at.y);
        this.fan(c, at.near);
        c.restore();
      };
      if (fanBehind) fan();
      const delivery = side === 'l' ? this.act.delivery : undefined;
      const pinching = !!delivery && this.load.length > 0;
      const compact = this.arms[side].compact || passWave;
      const overLip = pinching || hand === 'pick'
        || (!!rig.mitt && (hand === 'wave' || hand === 'open' || hand === 'airy' || hand === 'touch' || hand === 'fist' || hand === 'tap' || hand === 'scratch'));
      drawArm(c, sleeve, at, side === 'l' ? -1 : 1, part, side === 'r' || (front(side) && !this.sleeveless), () => {
        c.save();
        c.translate(at.x, at.y);
        if (grip && !sleeve.cuff && !fanBehind) this.fan(c, at.near);
        if (delivery) {
          const direction = this.arms.l.palmAngle + Math.PI / 2;
          c.rotate(direction);
          drawPlayHand(c, delivery, scale, rig.skin, t, radius, () => {
            c.rotate(-direction);
            if (!this.load.length || delivery.time * 1000 < PICKUP_MS) return;
            c.save();
            behindForearm(c, at, radius);
            this.drawPacket(c, delivery, at.near, unit);
            c.restore();
            // 抽离牌扇前，近手仍捏住整叠的下沿，远手只压在所选牌的上沿。
            const support = this.arms.r;
            if (support.hand === 'grip' && delivery.draw < 0.88) {
              const other = arms.r;
              const k = rig.palm * other.near * support.pop.value;
              const r = rig.sleeve.cuff ? Math.min(9.5 * k, rig.sleeve.cuff.r[1] * support.sleeve.long * other.near * 0.83) : other.knots.at(-1)!.r;
              c.save();
              c.translate(other.x - at.x, other.y - at.y);
              c.rotate(support.palmAngle);
              c.beginPath();
              c.rect(0.7 * r, -40 * k, 54 * k, 80 * k);
              c.clip();
              c.rotate(support.turn - support.palmAngle);
              drawHand(c, 'grip', false, k, rig.skin, t, undefined, !rig.sleeve.cuff, r, other.turn - support.turn);
              c.restore();
            }
          }, rig);
        } else {
          c.rotate(twist);
          const pointProgress = side === 'l' && name === 'point' ? this.act.pointProgress : undefined;
          const skin = name === 'refuse' ? { ...rig.skin, width: rig.skin.width * (1 - 0.16 * open) } : rig.skin;
          const scratch = name === 'scratch' && this.clip === 'sweat' ? scratchMotion(this.time) : undefined;
          // 从垂手到亮出手心，以腕点的实际高度驱动指节展开和翻面。
          const height = 0.95 - this.arms[side].pose.hand[1];
          const relaxedWaist = this.natural && this.clip === 'laugh' && name === 'hip';
          const cup = this.natural && this.clip === 'love' && side === 'l' && (name === 'cheek' || name === 'stillFar');
          let naturalOpen = 1;
          if (this.natural) {
            if (cup) naturalOpen = smooth(0.065, 1.16, height);
            else if (name === 'startled') naturalOpen = smooth(0.03, 0.61, height);
            else if (name === 'wipe') naturalOpen = clamp(height / 0.82, 0, 1);
            else if (name === 'scratch' && !scratch) naturalOpen = smooth(0.02, 0.85, -Math.sin(this.arms[side].palmAngle));
            else if (relaxedWaist || (this.clip === 'laugh' && name === 'open')) {
              naturalOpen = laughReach(this.time);
            } else if (name === 'open') naturalOpen = smooth(0.04, 0.29, height);
          }
          const lifted = cup ? rig.palm * at.near : scale;
          const handScale = lifted * naturalOpen + rig.still * at.near * (1 - naturalOpen);
          drawHand(c, name, side === 'l', handScale, skin, t, undefined, !sleeve.cuff, radius, at.turn - twist,
            pointProgress, passWave, open, scratch, naturalOpen, cup ? 'cup' : relaxedWaist ? 'waist' : undefined);
        }
        c.restore();
      }, t, overLip || this.arms[side].front || hand === 'fist' || (hand === 'rest' && !!rig.mitt) || (front(side) && still), {
        angle: this.arms[side].palmAngle, radius, skin: rig.skin,
        fan: grip && sleeve.cuff ? fan : undefined, overLip, compact,
        underCape: side === 'r' && hand === 'grip' && sheet.layers.has('cape'), coveredShoulder,
      });
    };

    // ---------- 从后往前 ----------
    const neck = this.slice(rig.neck[1]);
    const [nx, ny] = onSlice(neck, rig.neck[0]);
    const faceScale = this.features.scale;
    const [eyeL, eyeR] = rig.look.eyes;
    const glance = this.features.turn === undefined ? undefined : new Glance(
      this.id, sheet.layers, rig.face, rig.neck, this.features.turn, pitch,
      Math.atan2(eyeR[1] - eyeL[1], eyeR[0] - eyeL[0]), unit, this.glanceBlend,
    );
    const onHead = (near: number, drop: number) => c.translate(nx - rig.neck[0] + yaw * near * faceScale, ny - rig.neck[1] + drop);
    c.save();
    c.scale(this.flip, 1);
    c.translate(pose.x, pose.y);
    if (pose.roll) c.rotate(rad(pose.roll));
    // 往上蹿时拉长一点，落下来压扁一点
    c.scale(...this.stretch);
    if (pass === 'overTable') {
      arm('l', 'fore');
      c.restore();
      return;
    }
    for (const name of sheet.order) {
      const motion = MOTION[name];
      const on = motion?.on ?? 'head';
      if (on === 'leg') {
        leg(name);
        continue;
      }
      if (name === 'body') {
        // 手越过胸前时，肩头在衣身下描边，整条上臂从肩到肘在衣身前连续绘制。
        arm('l', front('l') ? (this.sleeveless ? 'upper' : 'root') : 'all');
        arm('r', 'root');
        body();
        forwardShin?.();
        if (glance) {
          c.save();
          c.translate(nx - rig.neck[0], ny - rig.neck[1]);
          glance.collar(c, t(rig.skin.shade));
          c.restore();
        }
        if (front('l') && !this.sleeveless) arm('l', 'upper');
        arm('r', front('r') ? 'upper' : 'all');
        continue;
      }
      const near = motion?.near ?? 0;
      const { pivot, x, y, w, h } = sheet.layers.get(name)!;
      const sway = motion?.swing && pivot ? swing[motion.swing[0]] * motion.swing[1] : 0;
      c.save();
      if (on === 'body') {
        onBody(pivot?.[1] ?? y + h / 2, near);
        if (sway) turn(sway, pivot!);
        layer(name);
        c.restore();
        continue;
      }
      if (on === 'mane') {
        // 头顶跟着头走，发梢留在背后慢慢跟
        onHead(near, this.headDrop);
        glance?.attachment(c, name);
        const root = clamp((rig.neck[1] - y) / h, 0, 1);
        // 短发只随头摆，长发从发根到发梢逐渐扬起。按发束宽度限制曲率，避免内侧折叠。
        const spread = Math.max(rig.neck[0] - x, x + w - rig.neck[0]);
        const sweep = gust * Math.min(17, (1 - root) * h * 24 / spread);
        if (sweep) turn(-sweep * 0.45, rig.neck);
        bend(name, rig.neck, (k) => {
          const tail = clamp((k - root) / Math.max(0.01, 1 - root), 0, 1);
          return this.headTurn * (1 - 0.72 * tail * tail * (3 - 2 * tail)) + (hair * 0.9 - sweep) * tail;
        });
        c.restore();
        continue;
      }
      onHead(2, this.headDrop);
      turn(this.headTurn, rig.neck);
      glance?.orient(c);
      if (glance?.draw(c, layer, name, t)) {
        c.restore();
        continue;
      }
      if (FEATURES.has(name) || name === 'glasses') {
        // 五官随转头平移，并朝转的方向略微收窄
        if (glance) glance.features(c);
        else {
          c.translate(rig.face[0] + yaw * FEATURE * faceScale, -pitch * 6 * faceScale);
          c.scale(1 - Math.abs(yaw) * 0.05, 1);
          c.translate(-rig.face[0], 0);
        }
        if (name === 'glasses') layer(name);
        else this.features.paint(c, name as Feature, () => {
          if (name !== 'eye-iris') return layer(name);
          const [, , kx, ky] = rig.look.eyes[1];
          c.save();
          c.translate(this.features.lookX * Math.min(1, kx), this.features.lookY * Math.min(1, ky));
          layer(name);
          c.restore();
        });
      } else {
        if (glance) glance.attachment(c, name);
        else c.translate(yaw * near * faceScale, -pitch * near * 0.4 * faceScale);
        if (sway && motion!.soft) bend(name, pivot!, (k) => sway * (0.35 + 1.3 * k));
        else {
          if (sway) turn(sway, pivot!);
          layer(name);
        }
      }
      c.restore();
    }
    if (front('r')) arm('r', 'fore');
    if (front('l') && !(pass === 'behindTable' && this.overTable)) arm('l', 'fore');
    if (stamp) {
      drawAngryFx(c, this.time, [this.onHead([eyeL[0], eyeL[1]]), this.onHead([eyeR[0], eyeR[1]])], leftFoot, rightFoot, this.id);
    }
    if (this.sign && this.signAlpha > 0.02) {
      const [x, y] = this.onHead(rig.face);
      c.translate(x, y);
      const scale = 0.4 + 0.6 * faceScale;
      c.scale(scale, scale);
      drawSign(c, this.sign, this.signTime, 1, this.signAlpha);
    }
    c.restore();
  }

  /** 端着的一把牌，牌背朝外，从拳头里往上展开。原点是手腕。 */
  private fan(c: CanvasRenderingContext2D, near: number): void {
    const n = Math.min(this.cards, 13);
    c.save();
    c.translate(...this.fanPivot(near));
    // 往脸那边斜一点，跟着身子一起歪
    for (let i = 0; i < n; i += 1) {
      c.save();
      c.rotate(this.fanAngle(i, n));
      // 整个人镜像过时，牌背上的字要翻回来
      c.scale(this.flip, 1);
      drawCardBack(c, -31, -80, 62, 88);
      c.restore();
    }
    c.restore();
  }

  /** 先从扇面抽出牌背，翻面一次，最后随手掌压向桌心。 */
  private drawPacket(c: CanvasRenderingContext2D, m: Delivery, near: number, unit: number): void {
    if (m.time * 1000 < PICKUP_MS || !this.load.length) return;
    const n = Math.min(this.load.length, 5);
    for (let i = n - 1; i >= 0; i -= 1) {
      const { at, right, down } = this.packet(m, i, n, near);
      c.save();
      c.transform(right[0] / 62, right[1] / 62, down[0] / 88, down[1] / 88, at[0], at[1]);
      c.imageSmoothingQuality = 'high';
      if (m.reveal < 0.5) drawCardBack(c, -31, -44, 62, 88);
      else {
        drawCardFace(c, this.load[i]!, -31, -44, 62, 88);
        c.beginPath();
        c.roundRect(-30.6, -43.6, 61.2, 87.2, 6);
        c.setTransform(1, 0, 0, 1, 0, 0);
        c.strokeStyle = '#5d6684';
        c.lineWidth = unit * 1.3;
        c.stroke();
      }
      c.restore();
    }
  }
}

export async function createPuppet(id: string, onProgress?: (ratio: number) => void): Promise<Puppet> {
  const sheet = await loadSheet<Rig>(FIGURES[id] ?? FIGURES.deepseek!, onProgress, 2, 1.35);
  const puppet = new Puppet(id, sheet);
  await puppet.warm(1);
  return puppet;
}
