import { damp } from './tween.ts';

/**
 * 会动的五官。一个表情就是一组数字：上眼皮五个点、瞳孔大小、眉毛、嘴唇五个点、张多大……
 * 换表情时这些数字平滑地变过去，再照着把眼睛、眉毛、嘴画出来，所以中间每一帧都是完整的脸。
 * 平时（rest）不画，直接用立绘原来的五官；要变表情时两份交叠着换过去。
 * 每个角色的表情差异写在 look.own 里。
 *
 * 眼睛的单位：瞳孔中心是原点，x 朝外眼角为正，瞳孔半宽是 17；嘴的单位是立绘上的一个像素。
 */
type Five = readonly [number, number, number, number, number];
export interface Iris {
  /** 从上到下：睁大眼睛才露出来的最深处、上半、中间、下面、最亮处。 */
  deep: string;
  top: string;
  mid: string;
  low: string;
  glow: string;
  pupil: string;
  line: string;
}
/** 每个角色五官的位置、平时的形状和颜色，由 art/rigs.mjs 的 look 换算过来。 */
export interface Look {
  /** 画面左、右两只眼睛：瞳孔中心、横竖各缩放多少、眼眶比瞳孔往外偏多少。斜着看，远的那只更窄，瞳孔更靠鼻子。 */
  eyes: [Eye, Eye];
  iris: [Iris, Iris];
  /** 平时的上眼皮，从内眼角到外眼角。 */
  lid: Five;
  /** 睫毛的粗细，和上翘的小尖有多明显。 */
  thick: number;
  spike: number;
  /** 平时的眉毛：内端、中段、外端，眼睛的单位。 */
  brows: [Six, Six];
  bold: number;
  /** 平时的嘴：位置、大小、半宽、唇线。 */
  mouth: [number, number, number];
  /** 嘴到下巴的距离：嘴张大时往上让，不压到下巴。 */
  chin: number;
  wide: number;
  lip: Five;
  /** 张嘴时露出来的牙：row 是上面一排有多宽，fang 是两边的小虎牙有多大。 */
  bite: { row: number; fang: number };
  color: Record<'lash' | 'soft' | 'sheen' | 'brow' | 'ink' | 'blush' | 'inside' | 'tongue', string>;
  /** 这个角色自己的样子，盖在通用的表情上。 */
  own?: Partial<Record<FaceName, Expression>>;
}
type Eye = readonly [number, number, number, number, number];
type Six = readonly [number, number, number, number, number, number];

/** 眼皮五个点的横坐标。 */
const LID_X = [-19.5, -9.5, 4, 16.5, 25.5] as const;
/** 下眼皮，平时的高低。 */
const LOW_Y = [4.4, 16.6, 20.4, 16, 6] as const;

export interface Expression {
  /** 上眼皮；不写就用这个角色平时的。 */
  lid?: Five;
  /** 上唇线，从画面左到右；不写就用平时的。 */
  lip?: Five;
  /** 嘴的半宽。 */
  wide?: number;
  /** 下眼皮往上抬多少，1 是和上眼皮合上；负数是往下撑开。 */
  low?: number;
  /** 瞳孔的宽、高。 */
  irisW?: number;
  irisH?: number;
  /** 往哪边瞟。 */
  gazeX?: number;
  gazeY?: number;
  /** 闭上画面右边那只眼。 */
  wink?: number;
  /** 眨眼时弯起下眼睑，合成笑眼。 */
  smileBlink?: number;
  /** 眉头：正数八字眉，负数倒八字。 */
  frown?: number;
  /** 两条眉毛一起抬高多少。 */
  lift?: number;
  /** 只挑画面右边的眉毛。 */
  cock?: number;
  /** 皱眉时画面右边那条是平的。 */
  flat?: number;
  /** 嘴歪多少度，正数是画面右边的嘴角高。 */
  slant?: number;
  /** 嘴张开多深，0 是闭着，只画一条线。 */
  open?: number;
  /** 下巴那头有多宽；skew 是往画面右边鼓多少。 */
  jaw?: number;
  skew?: number;
  teeth?: number;
  /** 露出来的全是牙。 */
  grit?: number;
  /** 嘴张成圆的。 */
  round?: number;
  /** 咬着牙，嘴是方的。 */
  box?: number;
  /** 吐舌头。 */
  lick?: number;
  /** 鼓着腮帮子：嘴两头各鼓出一道弧。 */
  puff?: number;
  /** 只鼓画面右边那一侧。 */
  lone?: number;
  /** 撇嘴时嘴角的一小道褶子。 */
  tick?: number;
  /** 眼里的泪光；超过 1 就掉下来。 */
  tear?: number;
  blush?: number;
  /** 羞得脸上一片斜线。 */
  hatch?: number;
}
type Scalar = Exclude<keyof Expression, 'lid' | 'lip' | 'wide'>;
const PLAIN: Record<Scalar, number> = { low: 0, irisW: 1, irisH: 1, gazeX: 0, gazeY: 0, wink: 0, smileBlink: 0, frown: 0, lift: 0, cock: 0, flat: 0, slant: 0, open: 0, jaw: 0.8, skew: 0, round: 0, teeth: 0, grit: 0, box: 0, lick: 0, puff: 0, lone: 0, tick: 0, tear: 0, blush: 0, hatch: 0 };
const SCALARS = Object.keys(PLAIN) as Scalar[];
type Shape = Record<Scalar | 'wide', number> & { lid: number[]; lip: number[] };

/** 笑得眯起来、垂着眼合上、不耐烦地耷着、生气时外眼角吊起来、坏笑时吊得更斜、委屈时外眼角耷下来、羞得抬不起眼。 */
const JOY_LID: Five = [6.6, 1.1, -0.8, 2.9, 8.8];
const SHUT_LID: Five = [4.4, 9.8, 12, 10.2, 5];
const FLAT_LID: Five = [-0.6, -2, -2.6, -2.6, -1.4];
const CROSS_LID: Five = [1.2, -1.8, -4.2, -6, -6.4];
const SLY_LID: Five = [2.4, -1, -3.8, -6.4, -7.4];
const SAD_LID: Five = [-11.4, -13.4, -12.4, -8.8, -2.4];
const SHY_LID: Five = [-1, -3, -3.8, -3.6, -1.8];
/** 张嘴笑的上唇：几乎是平的，嘴角各往上翘一点。 */
const GRIN_LIP: Five = [-1.5, -1.7, -1.8, -1.4, -2.2];
const SMILE = { lift: 1.6, low: 0.03, lip: [-0.9, 2.1, 0.6, 1.8, -2.2], wide: 13.8, slant: 1.5, blush: 0.48 } satisfies Expression;
const GIGGLE = { lift: 2, low: 0.03, smileBlink: 1, lip: GRIN_LIP, wide: 14.5, open: 14.2, jaw: 0.92, slant: 1, blush: 0.82 } satisfies Expression;
const ANGRY = { lid: [1.3, -3.4, -9.4, -15.4, -11.5], low: 0.03, frown: -1.04, irisW: 0.89, gazeX: -4.2, gazeY: -1.1, blush: 1.42 } satisfies Expression;

export const EXPRESSIONS = {
  rest: {},
  /** 张望时保留原来的嘴型，逐眼绘制转面后的眉睫与瞳孔。 */
  glance: {},
  /** 猫嘴，嘴角翘着。 */
  smile: SMILE,
  /** 捧脸和大笑间歇的抿嘴、轻笑、单眼轻笑。 */
  beam: { ...SMILE, smileBlink: 1, blush: 0.78 },
  giggle: GIGGLE,
  giggleWink: { ...GIGGLE, wink: 1, cock: 1.6 },
  /** 挥手时带笑看向对方，眨眼不打断笑容。 */
  wave: { lift: 2.2, low: 0.025, smileBlink: 1, lip: [-1.6, -1.6, -1.9, -1.4, -1.7], wide: 16, open: 21.2, jaw: 0.94, slant: 0.4, blush: 0.46 },
  /** 托腮时稍压低眼帘，闭唇挑起一边嘴角。 */
  confident: { lid: SLY_LID, low: 0.07, frown: -0.68, cock: 2.5, lip: [-0.5, 1.8, 0.9, 1.3, -2.5], wide: 14, slant: 4, blush: 0.32 },
  /** 挠脸时抿起嘴唇，再放松成轻轻的笑。 */
  uneasy: { low: 0.06, frown: 0.33, cock: 1.4, lip: [0.8, -0.9, 1.4, -1.2, 0.9], wide: 11.6, slant: 0.5, blush: 0.55 },
  relieved: { ...SMILE, wide: 12.8, slant: 0.6, blush: 0.53 },
  cheekWink: { ...SMILE, smileBlink: 1, wink: 1, cock: 1.5, blush: 0.72 },
  /** 低头逐张看牌，眉心微收。 */
  focused: { low: 0.05, frown: -0.42, lip: [0.4, 0.1, 0, -0.1, 0.1], wide: 6.8, blush: 0.3 },
  /** 不出时仍看着对方，眉心微收，嘴角轻轻向下。 */
  refuse: { lid: [-6.8, -12.8, -16.8, -16.9, -9.2], frown: -0.54, lip: [1.65, -0.6, -1.4, -0.6, 1.65], wide: 6.9 },
  /** 憋着气鼓腮，跺脚落地时才张嘴喊，目光始终盯着前方。 */
  angryPuff: { ...ANGRY, lip: [1.3, -0.9, -1.1, -0.7, 1.4], wide: 8.2, puff: 1.05 },
  angryYell: { ...ANGRY, lip: [-0.7, -8.6, -8.1, -13.6, -0.6], wide: 26.6, open: 32.4, round: 0.78, jaw: 1.23 },
  /** 眯起眼，抿着猫嘴笑。 */
  cat: { lid: JOY_LID, low: 1, lift: 1, lip: [-1.6, 2.2, 0.3, 2.2, -1.9], wide: 13.8, blush: 0.82 },
  /** 睁着眼，张嘴笑。 */
  happy: { lift: 3, low: 0.03, smileBlink: 1, lip: GRIN_LIP, wide: 17.4, open: 20, jaw: 0.96, skew: 0.18, slant: 3.5, teeth: 0.42, blush: 0.68 },
  /** 笑得眼睛眯成缝，大张着嘴。 */
  laugh: { lid: JOY_LID, low: 1, frown: 0.15, lift: 2, lip: GRIN_LIP, wide: 18.6, open: 26, jaw: 1.08, slant: 2.4, teeth: 0.24, blush: 0.82 },
  /** 张狂地笑：倒八字眉，眼皮压着。 */
  grin: { lid: SLY_LID, low: 0.1, frown: -1.2, lip: GRIN_LIP, wide: 18.4, open: 20, jaw: 1.06, skew: 0.3, slant: 5, teeth: 1, blush: 0.6 },
  /** 坏笑：一弯白牙往一边挑。 */
  sly: { lid: SLY_LID, low: 0.16, frown: -1.25, lip: [0, 3.4, 4.3, 3.2, -0.8], wide: 22, open: 10.6, jaw: 0.92, skew: 0.45, slant: 13, grit: 1, blush: 0.5 },
  /** 挤一只眼，吐舌头。 */
  wink: { lift: 3, cock: 3, wink: 1, lip: [-0.4, 2, -0.5, 0.8, -4.6], wide: 16.4, lick: 1, slant: 2, blush: 0.9 },
  /** 挤一只眼，抿着猫嘴。 */
  coy: { lift: 2, cock: 2, wink: 1, lip: [-0.9, 2, 0.7, 1.7, -2.6], wide: 14, slant: 3, blush: 0.58 },
  /** 不信：眼皮耷着往旁边瞟，嘴一撇。 */
  sceptic: { lid: FLAT_LID, frown: -0.9, cock: 5, gazeX: 8.6, lip: [4.4, 0.2, -2.2, -3.4, -4], wide: 11, tick: 1 },
  /** 气鼓鼓。 */
  pout: { lid: CROSS_LID, low: 0.04, frown: -1, lip: [0.6, 1, -1.7, 0.8, 0], wide: 9.4, puff: 1, blush: 0.6 },
  /** 不好意思。 */
  shy: { lid: SHY_LID, low: 0.05, frown: 0.9, gazeX: -3.4, gazeY: 2, lip: [-1.4, 2.1, -0.4, 2, -2.4], wide: 8.8, blush: 1, hatch: 1 },
  /** 哎？嘴张成一个小圆。 */
  oh: { lift: 5, low: -0.03, lip: [0, -7.2, -8.4, -7.2, 0], wide: 7.4, open: 16.6, jaw: 0.92, round: 1, slant: -6, blush: 0.5 },
  /** 吓一跳：眼白露出来一圈，嘴张圆。 */
  shock: { lid: [-12.6, -21.4, -24.6, -20, -7.4], low: -0.08, irisW: 0.84, irisH: 0.84, frown: 0.2, lift: 8, lip: [0, -7.4, -8.8, -7.4, 0], wide: 7.8, open: 17.6, jaw: 0.92, round: 1, blush: 0.3 },
  /** 想事情：眼睛往上瞟，嘴抿到一边。 */
  think: { lid: [-11, -16.4, -18, -14.6, -6.4], frown: 0.3, cock: 5, lip: [1.2, 0.4, -0.8, -0.4, 1.6], wide: 6.6, slant: -6, blush: 0.4 },
  /** 眼泪汪汪，嘴抖成波浪。 */
  cry: { lid: SAD_LID, low: 0.12, frown: 1.1, lip: [1.8, -2.2, 1.4, -2.2, 1.8], wide: 10, tear: 1.5, blush: 0.9 },
  /** 干笑：八字眉，咧着嘴露出一排牙。 */
  grimace: { frown: 0.9, lift: 3, low: 0.02, lip: [-1.8, 1.2, 1.9, 1.2, -2.2], wide: 13.4, open: 8.6, jaw: 1.04, grit: 1, box: 1, blush: 0.8 },
  /** 咬牙使劲。 */
  grit: { lid: CROSS_LID, low: 0.12, frown: -1.1, lip: [-0.9, -3.4, -4.2, -3.4, -0.9], wide: 9.6, open: 9, jaw: 1.1, grit: 1, box: 1, blush: 0.5 },
} satisfies Record<string, Expression>;
export type FaceName = keyof typeof EXPRESSIONS;
/** 立绘上会被表情替换的几层。 */
export type Feature = 'mouth-rest' | 'eye-white' | 'eye-iris' | 'eye-lash' | 'brows';
export const FEATURES: ReadonlySet<string> = new Set<Feature>(['mouth-rest', 'eye-white', 'eye-iris', 'eye-lash', 'brows']);

function shapeOf(look: Look, name: FaceName): Shape {
  if (name === 'glance') return shapeOf(look, 'rest');
  const e: Expression = { ...EXPRESSIONS[name], ...(name === 'beam' && look.own?.smile), ...look.own?.[name] };
  if (name === 'angryYell' || name === 'angryPuff') {
    const span = Math.abs(look.eyes[1][0] - look.eyes[0][0]) / look.mouth[2];
    e.wide = Math.min(e.wide!, span * (name === 'angryYell' ? 0.34 : 0.105));
    if (name === 'angryYell') e.open = Math.min(e.open!, span * 0.415);
  }
  // 挥手与轻笑比欢呼收敛些，嘴宽和下颌沿用角色自己的比例。
  const happy = look.own?.happy;
  const giggle = name === 'giggle' || name === 'giggleWink';
  if ((name === 'wave' || giggle) && happy && !look.own?.[name]) {
    e.wide = (happy.wide ?? EXPRESSIONS.happy.wide) * (giggle ? 0.81 : 0.92);
    e.open = (happy.open ?? EXPRESSIONS.happy.open) * (giggle ? 0.68 : 0.93);
    e.jaw = happy.jaw ?? e.jaw;
    e.slant = (happy.slant ?? EXPRESSIONS.happy.slant) * 0.5;
  }
  return { ...PLAIN, ...e, lid: [...(e.lid ?? look.lid)], lip: [...(e.lip ?? look.lip)], wide: e.wide ?? look.wide };
}
/** 哪些数字管嘴；剩下的除了脸红、眼泪都管眼睛和眉毛。 */
const LIPS: ReadonlySet<Scalar> = new Set<Scalar>(['slant', 'open', 'grit', 'lick', 'puff', 'tick']);
const QUIET: ReadonlySet<Scalar> = new Set<Scalar>(['jaw', 'skew', 'round', 'teeth', 'box', 'lone', 'blush', 'hatch', 'smileBlink']);
/** 0 到 1 的数字变一点就看得出来。 */
const FINE: ReadonlySet<Scalar> = new Set<Scalar>(['low', 'irisW', 'irisH', 'wink', 'frown', 'flat', 'grit', 'lick', 'puff', 'tick', 'tear']);

type Point = readonly [number, number];
type Cubic = readonly [Point, Point, Point, Point];
/** 过这几个点的平滑曲线，拆成一段段三次贝塞尔。 */
function smooth(xs: readonly number[], ys: readonly number[], back = false): Cubic[] {
  const n = xs.length;
  const at = (i: number): Point => {
    const k = Math.min(n - 1, Math.max(0, back ? n - 1 - i : i));
    return [xs[k]!, ys[k]!];
  };
  return Array.from({ length: n - 1 }, (_, i) => {
    const [p0, p1, p2, p3] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
    return [p1, [p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6], [p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6], p2];
  });
}
/** 接着当前的笔画画曲线；back 是倒着走。 */
function through(c: Path2D, xs: readonly number[], ys: readonly number[], back = false): void {
  const parts = smooth(xs, ys, back);
  c.lineTo(...parts[0]![0]);
  for (const [, a, b, p] of parts) c.bezierCurveTo(...a, ...b, ...p);
}
/** 蘸水笔的线：沿着曲线走，粗细随 width 变（0 是起笔，1 是收笔）。 */
function ink(c: CanvasRenderingContext2D, parts: readonly Cubic[], width: (t: number) => number): void {
  const steps = 9;
  const line: [number, number][] = [];
  for (const [k, [a, b, d, e]] of parts.entries())
    for (let i = k ? 1 : 0; i <= steps; i += 1) {
      const t = i / steps;
      const u = 1 - t;
      const f = [u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t] as const;
      line.push([a[0] * f[0] + b[0] * f[1] + d[0] * f[2] + e[0] * f[3], a[1] * f[0] + b[1] * f[1] + d[1] * f[2] + e[1] * f[3]]);
    }
  const n = line.length - 1;
  const shape = new Path2D();
  const side = (i: number, s: number) => {
    const [p, q] = [line[Math.max(0, i - 1)]!, line[Math.min(n, i + 1)]!];
    const [dx, dy] = [q[0] - p[0], q[1] - p[1]];
    const r = (width(i / n) / 2 / (Math.hypot(dx, dy) || 1)) * s;
    shape.lineTo(line[i]![0] - dy * r, line[i]![1] + dx * r);
  };
  for (let i = 0; i <= n; i += 1) side(i, 1);
  for (let i = n; i >= 0; i -= 1) side(i, -1);
  shape.closePath();
  c.fill(shape);
  // 起笔收笔是圆头
  for (const i of [0, n]) {
    c.beginPath();
    c.arc(...line[i]!, width(i / n) / 2, 0, Math.PI * 2);
    c.fill();
  }
}
const mix = (a: number, b: number, k: number) => a + (b - a) * k;
const clamp = (v: number, a = 0, b = 1) => Math.min(b, Math.max(a, v));
/** 斜着看时眼眶往外偏 off，靠鼻子那头留在原地，睫毛才盖得住瞳孔。 */
const slide = (x: number, off: number) => x + off * clamp((x + 21) / 13);

/** 褪色时的颜色，和 sheet.ts 里图集褪色的算法一致。 */
const tints = new Map<string, string>();
export function tint(color: string, grey: number): string {
  if (grey < 0.02) return color;
  const key = `${color}${Math.round(grey * 12)}`;
  let out = tints.get(key);
  if (!out) {
    const [r, g, b] = [1, 3, 5].map((i) => Number.parseInt(color.slice(i, i + 2), 16)) as [number, number, number];
    const light = 0.3 * r + 0.59 * g + 0.11 * b;
    const faded = [120, 132, 160].map((v) => light * 0.72 + v * 0.28);
    out = `#${[r, g, b].map((v, i) => Math.round(mix(v, faded[i]!, Math.round(grey * 12) / 12)).toString(16).padStart(2, '0')).join('')}`;
    tints.set(key, out);
  }
  return out;
}

export class Face {
  private readonly goals = new Map<FaceName, Shape>();
  private readonly now: Shape;
  private clock = 0;
  private grey = 0;
  /** 眼皮：0 是表情本来的样子，1 闭上。 */
  private blink = 0;
  private said = 0;
  /** 立绘原来的五官换成现画的，换到了几成。 */
  private eyeMix = 0;
  private lipMix = 0;
  lookX = 0;
  lookY = 0;
  /** 张望时的转面量。负值朝画面左侧，正值朝右侧。 */
  turn: number | undefined;
  glasses = false;
  private glancing = false;
  /** 眼距相对于通用表情画稿的比例。 */
  readonly scale: number;
  private readonly lipLight: string;

  constructor(private readonly look: Look, skin?: string) {
    this.now = shapeOf(look, 'rest');
    this.scale = Math.min(1, Math.abs(look.eyes[1][0] - look.eyes[0][0]) / 80);
    // 唇边反光随肤色变化。
    this.lipLight = skin?.replace(/[\da-f]{2}/gi, (hex) => Math.round(mix(Number.parseInt(hex, 16), 255, 0.28)).toString(16).padStart(2, '0')) ?? '#fffaf7';
  }

  private goal(name: FaceName): Shape {
    let goal = this.goals.get(name);
    if (!goal) this.goals.set(name, (goal = shapeOf(this.look, name)));
    return goal;
  }

  /** said 是说话有多响，嘴跟着张合；flap 是笑或喊的时候嘴自己一张一合的幅度。 */
  update(name: FaceName, dt: number, { blink = 0, said = 0, flap = 0, grey = 0, snap = 18 }): void {
    this.clock += dt;
    this.glancing = name === 'glance';
    // 落脚的喊声很短，开口和收口都要及时跟上。
    if (name === 'angryPuff' || name === 'angryYell') snap = Math.max(snap, 80);
    [this.blink, this.said, this.grey] = [blink, said, grey];
    const { now } = this;
    const [rest, goal] = [this.goal('rest'), this.goal(name)];
    let [eyes, lips] = [0, 0];
    for (const key of SCALARS) {
      const to = key === 'open' && flap ? goal.open * (1 - flap * (0.5 + 0.5 * Math.sin(this.clock * 21))) : goal[key];
      now[key] = damp(now[key], to, snap, dt);
      if (QUIET.has(key)) continue;
      const gap = Math.abs(now[key] - rest[key]) * (FINE.has(key) ? 8 : 1);
      if (LIPS.has(key)) lips = Math.max(lips, gap);
      else eyes = Math.max(eyes, gap);
    }
    now.wide = damp(now.wide, goal.wide, snap, dt);
    lips = Math.max(lips, Math.abs(now.wide - rest.wide));
    for (let i = 0; i < 5; i += 1) {
      now.lid[i] = damp(now.lid[i]!, goal.lid[i]!, snap, dt);
      const shake = name === 'cry' ? Math.sin(this.clock * 26 + i * 2.1) * 0.6 : 0;
      now.lip[i] = damp(now.lip[i]!, goal.lip[i]! + shake, snap, dt);
      eyes = Math.max(eyes, Math.abs(now.lid[i]! - rest.lid[i]!));
      lips = Math.max(lips, Math.abs(now.lip[i]! - rest.lip[i]!));
    }
    const toward = (v: number, drawn: boolean) => clamp(v + (drawn ? dt : -dt) / 0.07);
    this.eyeMix = this.glancing ? 1 : toward(this.eyeMix, name !== 'rest' || eyes > 0.7 || blink > 0.02);
    this.lipMix = this.glancing ? 1 : toward(this.lipMix, name !== 'rest' || lips > 0.5 || said > 0.05);
  }

  /**
   * 画五官的某一层，traced 画立绘原来的那份。
   * 换的时候先让新的盖上去，再撤掉底下旧的，中间不会透出皮肤来。
   */
  paint(c: CanvasRenderingContext2D, layer: Feature, traced: () => void): void {
    const mixed = layer === 'mouth-rest' ? this.lipMix : this.eyeMix;
    const alpha = c.globalAlpha;
    if (mixed < 1) {
      c.globalAlpha = alpha * Math.min(1, 2 - 2 * mixed);
      traced();
    }
    c.globalAlpha = alpha * Math.min(1, 2 * mixed);
    if (mixed > 0) {
      if (layer === 'mouth-rest') this.mouth(c);
      else if (layer === 'eye-iris') this.eyes(c);
      else if (layer === 'eye-lash') this.lashes(c);
      else if (layer === 'brows') this.brows(c);
    }
    c.globalAlpha = alpha;
    if (layer === 'eye-white') this.cheeks(c);
    if (layer === 'eye-lash') this.tears(c);
  }

  /** 上眼皮、下眼皮此刻的形状。 */
  private lids(right: boolean): { up: number[]; low: number[]; shut: number } {
    const { now, blink } = this;
    const wink = right ? now.wink * now.wink * (3 - 2 * now.wink) : 0;
    const joy = clamp(now.smileBlink + Math.max(now.low, wink));
    const lift = this.glancing
      ? clamp(-this.lookY, 0, 5) * 0.68 + clamp(now.lid[2]! + 11, 0, 7) * clamp(Math.abs(this.lookX) / 9) * 0.43
      : 0;
    const up = LID_X.map((_, i) => {
      const open = mix(now.lid[i]! - lift * (1 - Math.abs(i - 2) * 0.38), JOY_LID[i]!, wink);
      return mix(open, mix(Math.max(open, SHUT_LID[i]!), JOY_LID[i]!, joy), blink);
    });
    const raise = mix(mix(now.low, 1, wink), 1, mix(blink * blink, blink, joy));
    // 大眼角色上望时下睑也会上提，贴着虹膜下缘，不露出一圈眼白。
    const follow = this.glancing && this.scale > 0.8 ? clamp(-this.lookY, 0, 5.6) * 0.8 : 0;
    const low = LOW_Y.map((y, i) => {
      const rest = y - follow * (1 - 0.14 * Math.abs(i - 2));
      return raise < 0 ? rest - raise * (i === 0 || i === 4 ? 8 : 20) : mix(rest, up[i]! + 0.5, raise);
    });
    return { up, low, shut: clamp((raise - 0.45) / 0.5) };
  }

  /** 画之前把坐标移到某只眼睛上；right 是画面右边那只。 */
  private at(c: CanvasRenderingContext2D, right: boolean, paint: (iris: Iris, off: number) => void): void {
    const { eyes, iris } = this.look;
    const [x, y, kx, ky, off] = eyes[right ? 1 : 0];
    c.save();
    const side = right ? 1 : -1;
    if (this.glancing) {
      // 原画朝左，转向右侧时远近眼逐渐交换宽度。眉毛、睫毛、眼白共用这组坐标。
      const head = clamp(this.turn ?? 0, -1, 1);
      const other = eyes[right ? 0 : 1];
      const depth = this.glasses ? 0.55 : 1;
      const swap = Math.max(0, head) * depth;
      const left = Math.max(0, -head) * depth;
      const far = right && this.scale > 0.8 ? swap * 0.82 : swap;
      const width = mix(kx, other[2], far) * (1 + left * (right ? 0.025 : -0.12));
      // 远眼向面内收，近眼留在刘海外侧。眼镜下只在镜片中央微调。
      const spread = eyes[1][0] - eyes[0][0];
      const shift = this.glasses
        ? -spread * (right ? 0.013 : 0.043) * Math.abs(head)
        : -head * spread * (side * head > 0 ? 0.041 : 0.035 + 0.045 * this.scale * Math.max(0, head));
      c.translate(x + shift, y);
      c.scale(side * width, mix(ky, other[3], swap * 0.6));
      paint(iris[right ? 1 : 0], mix(off, other[4], swap));
    } else {
      c.translate(x, y);
      c.scale(side * kx, ky);
      paint(iris[right ? 1 : 0], off);
    }
    c.restore();
  }

  /** 眼白和瞳孔。 */
  private eyes(c: CanvasRenderingContext2D): void {
    const { now, grey } = this;
    const large = this.glancing && this.scale > 0.8;
    const t = (color: string) => tint(color, grey);
    for (const right of [false, true]) {
      const { up, low, shut } = this.lids(right);
      if (shut >= 1) continue;
      this.at(c, right, (iris, off) => {
        const xs = LID_X.map((v) => slide(v, off));
        const white = new Path2D();
        white.moveTo(xs[0]!, up[0]!);
        through(white, xs, up);
        through(white, xs, low, true);
        white.closePath();
        /** 瞳孔能露出来的地方：靠鼻子那边没有眼眶拦着，转过去也是完整的一圈。 */
        const room = new Path2D();
        const loose = 1 - clamp(low[2]! < up[2]! + 1 ? 1 : now.low);
        const rightward = large ? clamp(this.lookX / 9) : 0;
        const wide = [xs[0]! - 8 - 3 * rightward, xs[1]! - 2 - 2 * rightward, xs[2]!, xs[3]!, xs[4]!];
        room.moveTo(wide[0]!, up[0]! + 1.4);
        through(room, wide, [up[0]! + 1.4, up[1]!, up[2]!, up[3]!, up[4]!]);
        through(room, wide, [low[0]! + 7 * loose, low[1]! + 4 * loose, low[2]! + (0.8 + rightward) * loose, low[3]! + 2 * rightward * loose, low[4]!], true);
        room.closePath();
        c.save();
        c.save();
        c.clip(white);
        // 靠鼻子那边的眼白化进皮肤里
        const edge = c.createLinearGradient(-19.5, 0, -15.5, 0);
        edge.addColorStop(0, 'rgba(255,255,255,0)');
        edge.addColorStop(1, large ? 'rgba(255,250,249,0.92)' : '#fff');
        c.fillStyle = edge;
        c.fillRect(-24, -44, 66, 80);
        c.restore();
        c.clip(room);
        // 大眼的内眼角不截断虹膜，让自然的椭圆轮廓一直延伸到鼻侧。
        if (this.glancing && !large) c.clip(white);
        const { irisW: w, irisH: h } = now;
        // 往旁边看：靠鼻子那边转不了多少，眼珠转过去瞳孔也跟着变窄
        const turn = (this.lookX + now.gazeX) * (right ? 1 : -1);
        // 张望时两只瞳孔朝同一方向先行，并给内眼角和镜框留出余量。
        const gaze = this.glancing
          ? clamp(turn * (1 + 0.16 * rightward), -7.8 - 2.6 * rightward, 8.8 + 1.6 * rightward) * (this.glasses ? 0.87 : 1)
          : turn < 0 ? turn * 0.45 : turn;
        const gazeY = this.glancing ? Math.max(this.lookY * (large ? 0.64 : 1), now.lid[2]! * 0.33) : this.lookY;
        const narrow = this.glancing ? 1 - (large ? 0.002 : 0.015) * Math.abs(gaze) : 1 - 0.018 * Math.abs(now.gazeX);
        const place = () => {
          c.translate(gaze, gazeY + now.gazeY + (1 - h) * 5);
          c.scale((right ? w : -w) * narrow, h);
        };
        c.save();
        place();
        this.iris(c, iris, t);
        c.restore();
        // 睫毛投在眼球上的影子，分两层淡下去
        for (const [drop, alpha] of [[7.4, 0.13], [4.6, 0.19]] as const) {
          const shade = new Path2D();
          shade.moveTo(xs[0]!, up[0]! - 30);
          through(shade, xs, up.map((y, i) => y + (i === 0 ? drop * 0.3 : drop)));
          shade.lineTo(40, -50);
          shade.lineTo(-24, -50);
          c.fillStyle = `rgba(86,72,136,${alpha})`;
          c.fill(shade);
        }
        c.save();
        place();
        // 高光跟着眼皮往下走，眼睛眯着也有神
        c.fillStyle = '#fff';
        const lid = up[2]! - now.gazeY - (this.glancing ? gazeY : 0);
        const heavy = clamp((lid + 16) / 12);
        for (const [x, y, r] of [[-4.4, Math.max(-11, lid + 4.4), mix(4.3, 2.5, heavy)], [5, Math.max(-12.6, lid + 3.4), mix(1.3, 1, heavy)]] as const) {
          c.beginPath();
          c.arc(x, y, r, 0, Math.PI * 2);
          c.fill();
        }
        c.restore();
        const { tear } = now;
        if (tear > 0.05) {
          // 泪光：下眼皮上兜着的一汪水
          const sway = Math.sin(this.clock * 7) * 0.5;
          const pool = c.createLinearGradient(0, 9, 0, 22);
          pool.addColorStop(0, 'rgba(226,245,255,0)');
          pool.addColorStop(0.35, `rgba(226,245,255,${0.34 * Math.min(1, tear)})`);
          pool.addColorStop(1, `rgba(226,245,255,${0.7 * Math.min(1, tear)})`);
          c.fillStyle = pool;
          c.fillRect(-24, 9, 66, 24);
          c.fillStyle = `rgba(255,255,255,${0.95 * Math.min(1, tear * 1.4)})`;
          for (const [px, py, r] of [[-7.4, 11.4, 3], [7.6, 9.6, 2], [12.6, 13, 1.2]] as const) {
            c.beginPath();
            c.arc(px + sway, py, r, 0, Math.PI * 2);
            c.fill();
          }
        }
        c.restore();
      });
    }
  }

  /** 瞳孔：上深下亮，光从下面透上来。 */
  private iris(c: CanvasRenderingContext2D, iris: Iris, t: (color: string) => string): void {
    const round = new Path2D();
    round.ellipse(0, 0, 17.2, 20.6, 0, 0, Math.PI * 2);
    c.save();
    c.clip(round);
    const base = c.createLinearGradient(0, -21, 0, 4);
    base.addColorStop(0, t(iris.deep));
    base.addColorStop(0.55, t(iris.top));
    base.addColorStop(1, t(iris.top));
    c.fillStyle = base;
    c.fillRect(-18, -21, 36, 42);
    const hill = (y: number, rx: number, ry: number, from: string, to: string) => {
      const fill = c.createLinearGradient(0, y - ry, 0, 21);
      fill.addColorStop(0, t(from));
      fill.addColorStop(1, t(to));
      c.fillStyle = fill;
      c.beginPath();
      c.ellipse(0, y, rx, ry, 0, 0, Math.PI * 2);
      c.fill();
    };
    hill(20, 25, 20.5, iris.mid, iris.low);
    hill(23, 14.5, 12.5, iris.low, iris.glow);
    const glow = c.createRadialGradient(0, 13.5, 0, 0, 13.5, 7);
    glow.addColorStop(0, t(iris.glow));
    glow.addColorStop(0.55, t(iris.glow));
    glow.addColorStop(1, `${iris.glow}00`);
    c.fillStyle = glow;
    c.fillRect(-8, 6, 16, 15);
    c.fillStyle = t(iris.pupil);
    c.beginPath();
    c.ellipse(0, -0.5, 3.9, 7.6, 0, 0, Math.PI * 2);
    c.fill();
    c.restore();
    // 上半圈靠边的地方暗下去，才像个球
    const rim = c.createLinearGradient(0, -14, 0, 7);
    rim.addColorStop(0, `${iris.line}42`);
    rim.addColorStop(1, `${iris.line}00`);
    c.strokeStyle = rim;
    c.lineWidth = 4;
    c.beginPath();
    c.ellipse(0, 0, 14.4, 17.8, 0, 0, Math.PI * 2);
    c.stroke();
    const ring = c.createLinearGradient(0, -10, 0, 21);
    ring.addColorStop(0, t(iris.line));
    ring.addColorStop(1, t(iris.top));
    c.strokeStyle = ring;
    c.lineWidth = 1.7;
    c.beginPath();
    c.ellipse(0, 0, 16.5, 19.9, 0, 0, Math.PI * 2);
    c.stroke();
    c.fillStyle = 'rgba(255,226,160,.9)';
    c.beginPath();
    c.arc(1, -5.8, 1, 0, Math.PI * 2);
    c.fill();
  }

  /**
   * 睫毛。睁着时上缘三个朝外的小尖，最下面那个最长，再往下收成眼角；
   * 笑眯着时是一弯月牙：上缘翘两根小睫毛，外端斜斜地一刀切下来。两种外形的点一一对应，闭到几成就变到几成。
   */
  private open(up: number[], shut: number, off: number): Path2D {
    const [y0, y1, y2, , y4] = up as [number, number, number, number, number];
    /** 上缘比眼皮平缓：从最高处往外眼角走了多少。瞪圆了的时候弧要跟着眼皮走，不然外侧会堆出一大块。 */
    const steep = clamp((y4 - y2 - 12) / 6);
    const { thick: t } = this.look;
    const spike = this.look.spike * (1 - 0.35 * steep);
    const at = (k: number, above: number) => y2 + (y4 - y2) * mix(k, Math.min(1, k * 2.1), steep) - above * t;
    const wide: Point[] = [
      [-21, y0 + 1.6],
      [-18, mix(y0, y1, 0.5) - 1.6 * t], [-14, y1 - 4.4 * t], [-8.6, y1 - 7 * t],
      [-5, y2 - 8.6 * t], [2, y2 - 9.6 * t], [8, at(0.04, 9.2)],
      [13.4, at(0.07, 9)], [17 + spike, at(0.1, 8.4 + 4.6 * spike)],
      [16.8 + spike, at(0.14, 8.4 + spike)], [19.6, at(0.17, 7.6)],
      [26, at(0.22, 6.8)], [30 + 4.4 * spike, at(0.34, 3.6 + 2.2 * spike)],
      [30.6, at(0.42, 3.4)], [30.2, at(0.58, 2)],
      [33.6, at(0.84, 0.8)], [38.4 + 4 * spike, y4 + 0.2],
      [33.4, y4 + 2.2], [30.8, y4 + 6.4],
      [28.6, y4 + 10.6], [25.6, y4 + 18],
      [27.4, y4 + 8], [LID_X[4], y4],
    ];
    const smile: Point[] = [
      [-22.4, y0 + 2.2],
      [-19.6, y0 - 3.6 * t], [-13.5, y1 - 5.4 * t], [-8.6, y1 - 6.8 * t],
      [-3.7, y1 - 8.6 * t], [2, y2 - 8.5 * t], [8, y2 - 8.4 * t],
      [14.4, y2 - 7.3 * t], [16.8 + 4.4 * spike, y2 - (6.4 + 3.6 * spike) * t],
      [18.8, y2 - 7 * t], [19.4, y2 - 5.4 * t],
      [23.6, y2 - 1.6 * t], [24.8 + 4.2 * spike, y4 - (11 + 2 * spike) * t],
      [25.6, y4 - 11 * t], [25.6, y4 - 9.4 * t],
      [28.4, y4 - 6 * t], [30 + 4 * spike, y4 - 7.4 * t],
      [30.6, y4 - 4.8 * t], [28.8, y4 - 2.6 * t],
      [27.6, y4 - 1 * t], [26.4, y4 + 0.8],
      [26, y4 + 0.6], [LID_X[4], y4],
    ];
    const q = wide.map(([x, y], i): Point => [slide(mix(x, smile[i]![0], shut), off), mix(y, smile[i]![1], shut)]);
    const p = new Path2D();
    p.moveTo(...q[0]!);
    p.bezierCurveTo(...q[1]!, ...q[2]!, ...q[3]!);
    p.bezierCurveTo(...q[4]!, ...q[5]!, ...q[6]!);
    for (let i = 7; i < q.length; i += 2) p.quadraticCurveTo(...q[i]!, ...q[i + 1]!);
    through(p, LID_X.map((x) => slide(x, off)), up, true);
    p.closePath();
    return p;
  }

  /** 垂着眼的睫毛：一道往下弯的弧，外侧几根朝下。 */
  private closed(up: number[], thick: number, off: number): Path2D {
    const p = new Path2D();
    const xs = LID_X.map((x) => slide(x, off));
    p.moveTo(-22, up[0]! - 1.4);
    through(p, xs, up);
    p.lineTo(29 + off, up[4]! - 2.4);
    through(p, xs, up.map((y, i) => y - [0.8, 3, 3.8, 3.7, 2.2][i]! * thick), true);
    p.closePath();
    for (const [from, near, k, lean, long] of [[8.6, 2, 0.36, 1.4, 4.4], [15.4, 2, 0.9, 3, 5.6], [21.6, 3, 0.56, 4.8, 5.2]] as const) {
      const x = from + off;
      const y = mix(up[near]!, up[near + 1]!, k) - 0.8;
      p.moveTo(x - 1.5, y);
      p.quadraticCurveTo(x + lean * 0.2, y + long * 0.6, x + lean, y + long);
      p.quadraticCurveTo(x + lean * 0.8, y + long * 0.4, x + 1.6, y - 0.6);
      p.closePath();
    }
    return p;
  }

  /** 睫毛、双眼皮和眼角。 */
  private lashes(c: CanvasRenderingContext2D): void {
    const { look, grey } = this;
    const t = (color: string) => tint(color, grey);
    for (const right of [false, true]) {
      const { up, shut } = this.lids(right);
      const [y0, y1, y2, , y4] = up as [number, number, number, number, number];
      const thick = look.thick * mix(1, 0.94, shut);
      const droop = clamp((y2 - (y0 + y4) / 2) / 4);
      this.at(c, right, (_, off) => {
        const shape = droop > 0.5 ? this.closed(up, look.thick, off) : this.open(up, shut, off);
        const fill = c.createLinearGradient(-20, -8, 40, 14);
        fill.addColorStop(0, t(look.color.soft));
        fill.addColorStop(0.15, t(look.color.lash));
        fill.addColorStop(0.64, t(look.color.lash));
        fill.addColorStop(0.92, t(look.color.soft));
        c.fillStyle = fill;
        c.fill(shape);
        const alpha = c.globalAlpha;
        c.lineCap = 'round';
        // 睫毛上一道微微的反光
        if (droop <= 0.5) {
          c.strokeStyle = t(look.color.sheen);
          c.globalAlpha = alpha * 0.55;
          c.lineWidth = 1.7 * thick;
          c.beginPath();
          c.moveTo(off - 4, mix(y1, y2, 0.55) - 5 * thick);
          c.quadraticCurveTo(off + 4, y2 - 6.6 * thick, off + 13, mix(y2, y4, 0.1) - 5.4 * thick);
          c.stroke();
        }
        // 双眼皮：一道肉色的细褶，靠鼻子那头重，往外淡掉
        const crease = mix(1, 1.9, droop) * (1 - 0.17 * clamp((y2 + 13) / 8) * (1 - shut));
        const fold: Cubic = [[slide(-18.4, off), mix(y0, y1, 0.3) - (10 * thick + 0.6) * crease], [slide(-12.6, off), y1 - (13.4 * thick + 0.6) * crease], [off, y2 - (14.6 * thick + 1) * crease], [off + 14.6, mix(y2, y4, 0.08) - (12.6 * thick + 1) * crease]];
        c.fillStyle = t(look.color.ink);
        c.globalAlpha = alpha * 0.62;
        ink(c, [fold], (v) => 1.5 * Math.sin(Math.PI * Math.min(1, 0.16 + v * 0.8)) ** 0.8);
        c.globalAlpha = alpha;
      });
    }
  }

  /** 眉毛画在刘海上面，才看得清是高兴还是生气。 */
  private brows(c: CanvasRenderingContext2D): void {
    const { look, now, grey } = this;
    const { lift, cock, flat } = now;
    const [down, sad, more] = [clamp(-now.frown), clamp(now.frown), clamp(-now.frown - 1)];
    for (const right of [false, true])
      this.at(c, right, () => {
        const [ix, iy, mx, my, ox, oy] = look.brows[right ? 1 : 0];
        // 近眼转宽时保留眉心锚点，长而浓的眉尾不能越过鬓角。
        if (this.glancing && !right && look.bold > 4) {
          const turn = clamp(this.turn ?? 0) * clamp((look.bold - 4) / 2);
          c.translate(ix, 0);
          c.scale(1 - 0.3 * turn, 1);
          c.translate(-ix, 0);
        }
        const raise = lift + (right ? cock : -cock * 0.3);
        const even = right ? flat : 0;
        // 生气：眉头压到睫毛上，眉尾挑起来；难过：眉头抬着、眉尾垂下去
        const pull = (rest: number, angry: number, blue: number) => mix(mix(rest, angry, down), blue, sad);
        const inner: Point = [pull(ix, mix(-25, -28, even), ix - 1.5), pull(iy, mix(-12, -21, even) - 6 * more, Math.max(iy, -41)) - raise];
        const outer: Point = [pull(ox, mix(17, 13, even) - 10 * more, ox + 2), pull(oy, mix(-32, -25, even) - 22 * more, Math.max(oy, -36) + 5) - raise * 0.75];
        const [dx, dy] = [outer[0] - inner[0], outer[1] - inner[1]];
        // 平时是一道拱，使劲时眉头先往下一顿再挑上去
        const [bow, lean] = [((my - (iy + oy) / 2) * 4) / 3, ((mx - (ix + ox) / 2) * 4) / 3];
        const calm = 1 - Math.max(down, sad);
        const dip = 5.4 * down * (1 - 0.6 * even) + 3 * sad;
        const curve: Cubic = [
          inner,
          [inner[0] + dx * 0.32 + lean * calm, inner[1] + dy * 0.32 + bow * calm + dip],
          [inner[0] + dx * 0.68 + lean * calm, inner[1] + dy * 0.68 + bow * calm + dip * 0.7],
          outer,
        ];
        const start = look.bold > 1.5 ? 0.74 : 0.36;
        c.fillStyle = tint(look.color.brow, grey);
        ink(c, [curve], (v) => 2.35 * look.bold * (1 + (look.bold > 1.5 ? 0.1 : 0.42) * down) * (Math.min(1, start + v * 2.4) * (1 - v ** 1.7) ** 0.85 + 0.07));
      });
  }

  private mouth(c: CanvasRenderingContext2D): void {
    const { look, now, said, grey } = this;
    const t = (color: string) => tint(color, grey);
    const [x, y, k] = look.mouth;
    // 说话：在表情的嘴型上再张开，越响越圆
    const talk = clamp(said * 1.25);
    const purse = talk * (1 - clamp((now.open - 2) / 8));
    const lip = now.lip.map((v, i) => mix(v, [-1, -3.4, -4.4, -3.4, -1][i]!, purse));
    const beam = this.blink * now.smileBlink;
    const open = Math.max(now.open * (1 + beam * 0.05 - talk * 0.2), talk * 14);
    const wide = mix(now.wide * (1 + beam * 0.035), 9.6 - talk * 1.4, purse);
    const jaw = mix(now.jaw, 1, talk * 0.6);
    const { box, grit, skew, puff, lone, tick } = now;
    const round = now.round * (1 - talk);
    const lick = now.lick * (1 - talk);
    const xs = [-1, -0.52, 0, 0.52, 1].map((v) => v * wide);
    const line = t(look.color.ink);
    c.save();
    // 张大时整张嘴往上让，别压到下巴
    const turn = this.glancing ? clamp(this.turn ?? 0, -1, 1) : 0;
    const [a, b] = look.eyes;
    const parallax = mix(0.018, 0.068, clamp((this.scale - 0.6) / 0.32));
    const shift = turn * (b[0] - a[0]) * parallax + Math.max(0, turn) * ((a[0] + b[0]) / 2 - x);
    c.translate(x + shift, y - Math.max(0, lip[2]! + Math.max(open, lick * 17) + 8.5 - look.chin) * k);
    c.rotate((-now.slant * Math.PI) / 180);
    c.scale(k * (1 - 0.06 * Math.abs(turn)), k);
    c.lineCap = c.lineJoin = 'round';
    if (open < 1.6) {
      if (lick > 0.03) this.tongue(c, lip, wide, lick, t);
      // 两头重、中间轻
      c.fillStyle = line;
      ink(c, smooth(xs, lip), (v) => 1.5 - 0.55 * Math.exp(-(((v - 0.54) / 0.17) ** 2)));
      // 嘴两头鼓出来的弧
      for (const s of [-1, 1] as const) {
        const [ex, ey] = [s * wide, lip[s < 0 ? 0 : 4]!];
        if (puff > 0.03 && (s > 0 || lone < 0.5)) ink(c, [[[ex + 5 * s * puff, ey - 8.2 * puff], [ex + 0.6 * s, ey - 5 * puff], [ex - 1.4 * s, ey + 2 * puff], [ex + 3.6 * s * puff, ey + 7.6 * puff]]], (v) => 1.5 - 1.6 * Math.abs(v - 0.45));
      }
      if (tick > 0.03) ink(c, [[[wide - 1.4, lip[4]! - 5 * tick], [wide + 0.4, lip[4]! - 2.4 * tick], [wide + 1.6, lip[4]! + 1.4 * tick], [wide + 3, lip[4]! + 4.8 * tick]]], (v) => 1.5 - 1.5 * Math.abs(v - 0.5));
      c.restore();
      return;
    }
    const bottom = lip[2]! + open;
    const [l, r] = [lip[0]!, lip[4]!];
    const low = skew * wide * 0.14;
    // 笑时让上唇在嘴角先拐一个小圆弧，再沿同一条切线接到下唇。
    const soft = (1 - box) * (1 - grit) * (1 - round);
    const radius = soft * Math.min(wide * 0.2, open * 0.24);
    const half = (s: 1 | -1): Cubic => {
      const from = (s > 0 ? r : l) + radius;
      const lean = skew * s;
      const bulge = wide * (1 + (0.03 + 0.12 * lean) * (1 - soft - round) + 0.26 * box);
      const chin = wide * mix(jaw * (0.74 - 0.13 * soft) * (1 + 0.3 * lean), 0.86, box);
      return [[wide * s, from], [bulge * s, from + (bottom - from) * mix(0.6 + 0.1 * lean, 0.5, box)], [low + chin * s, bottom], [low, bottom]];
    };
    const [right, left] = [half(1), half(-1)];
    // 说话的圆口从两侧收拢，微笑保留上唇中央的自然起伏。
    const top = smooth(xs, lip).map((part, i): Cubic => {
      if (i !== 0 && i !== 3) return part;
      const [s, from, to] = i ? [1, r, lip[3]!] : [-1, l, lip[1]!];
      const a = i ? part[2] : part[1], b = i ? part[1] : part[2];
      const side: Point = [mix(a[0], wide * s, round + soft), mix(mix(a[1], from, soft), mix(from, to, 0.41), round) - radius * 0.38];
      const rise: Point = [mix(b[0], wide * 0.818 * s, round), mix(b[1], mix(from, to, 0.787), round)];
      return i ? [part[0], rise, side, right[0]] : [left[0], side, rise, part[3]];
    });
    const outline = new Path2D();
    outline.moveTo(...left[0]);
    for (const [, a, b, p] of top) outline.bezierCurveTo(...a, ...b, ...p);
    outline.bezierCurveTo(...right[1], ...right[2], ...right[3]);
    outline.bezierCurveTo(...left[2], ...left[1], ...left[0]);
    outline.closePath();
    // 嘴边一圈浅浅的亮边，像是鼓起来的
    const alpha = c.globalAlpha;
    // 唇线刚刚分开时，口腔与反光一起淡入，避免收嘴时闪一道白边。
    c.globalAlpha *= clamp((open - 1.6) / 3.4);
    c.strokeStyle = `${t(this.lipLight)}9e`;
    c.lineWidth = 4.6 - soft * 0.8;
    c.stroke(outline);
    c.save();
    c.clip(outline);
    if (grit < 1) {
      c.fillStyle = t(look.color.inside);
      c.fillRect(-40, -40, 80, 90);
      // 上唇底下再暗一层
      const shade = c.createLinearGradient(0, lip[2]!, 0, lip[2]! + open * 0.4);
      shade.addColorStop(0, 'rgba(70,12,24,.34)');
      shade.addColorStop(1, 'rgba(70,12,24,0)');
      c.fillStyle = shade;
      c.fillRect(-40, -40, 80, 90);
      // 舌面从上唇投下的阴影中露出，越靠近下唇颜色越亮。
      const height = open * (0.74 + 0.1 * now.smileBlink);
      const flesh = c.createLinearGradient(0, bottom - height, 0, bottom);
      flesh.addColorStop(0, t(look.color.inside));
      flesh.addColorStop(0.21, t(look.color.tongue));
      flesh.addColorStop(1, t(look.color.tongue));
      c.fillStyle = flesh;
      c.beginPath();
      c.ellipse(low * 0.7 + wide * 0.06, bottom + open * 0.02, wide * 0.94, height, 0, 0, Math.PI * 2);
      c.fill();
      const light = c.createLinearGradient(0, bottom - open * 0.6, 0, bottom);
      light.addColorStop(0, 'rgba(255,255,255,0)');
      light.addColorStop(1, 'rgba(255,255,255,.15)');
      c.fillStyle = light;
      c.fillRect(-40, -40, 80, 90);
      c.fillStyle = t('#fffdfb');
      // 上牙是贴着上唇的一弯，两头在嘴角里面就收尖了
      const row = now.teeth * look.bite.row * Math.min(4.8, open * 0.23);
      if (row > 0.3) {
        const teeth = new Path2D();
        const edge = [mix(l, lip[1]!, 0.5), lip[1]!, lip[2]!, lip[3]!, mix(r, lip[3]!, 0.5)];
        teeth.moveTo(-0.8 * wide, edge[0]! - 4);
        through(teeth, [-0.8, -0.48, 0, 0.48, 0.8].map((v) => v * wide), edge.map((v, i) => v + [0, 0.84, 1, 0.84, 0][i]! * row));
        teeth.lineTo(0.8 * wide, edge[4]! - 4);
        teeth.closePath();
        c.fill(teeth);
      }
      // 小虎牙
      const fang = now.teeth * look.bite.fang * Math.min(7, open * 0.34);
      if (fang > 0.4)
        for (const [s, size] of [[-1, 0.8], [1, 1]] as const) {
          const [fx, fy] = [s * wide * 0.74, mix(lip[s < 0 ? 1 : 3]!, s < 0 ? l : r, 0.45)];
          c.beginPath();
          c.moveTo(fx - fang * 0.5, fy - 1);
          c.quadraticCurveTo(fx - fang * 0.2 * s, fy + fang * 0.7 * size, fx + fang * 0.12 * s, fy + fang * size);
          c.quadraticCurveTo(fx + fang * 0.4, fy + fang * 0.4 * size, fx + fang * 0.5, fy - 1);
          c.fill();
        }
    }
    if (grit > 0.02) {
      c.globalAlpha = alpha * grit;
      const enamel = c.createLinearGradient(0, lip[2]!, 0, bottom);
      for (const [stop, color] of [[0, '#ded8ec'], [0.3, '#fdfcff'], [0.72, '#f6f3fd'], [1, '#d6cfe6']] as const) enamel.addColorStop(stop, t(color));
      c.fillStyle = enamel;
      c.fillRect(-40, -40, 80, 90);
      // 牙缝从两边伸进来，越往里越淡，中间是反光
      const seam = (v: number) => mix(lip[2]!, bottom, 0.5) - v * v * mix(open * 0.62, 0, box);
      c.fillStyle = line;
      for (const [s, end] of [[-1, 0.52], [1, 0.36]] as const) ink(c, [[[wide * 1.02 * s, seam(1)], [wide * 0.86 * s, seam(0.86)], [wide * 0.68 * s, seam(0.68)], [wide * end * s, seam(end)]]], (v) => 1 * (1 - v) + 0.06);
      c.globalAlpha = alpha;
    }
    c.restore();
    // 上唇细，嘴角重，越往下巴越轻；咬牙时底下正中断开一截
    c.fillStyle = line;
    for (const s of [right, left]) ink(c, [s], (v) => mix(1.7 - 0.75 * v - 0.28 * soft, Math.max(0, 1.75 - 1.1 * v) * clamp((0.9 - v) * 9), box));
    c.globalAlpha = alpha;
    ink(c, top, (v) => 1.05 + (0.75 - 0.38 * soft) * Math.abs(2 * v - 1) ** 4);
    c.restore();
  }

  /** 吐出来的舌头，挂在唇线底下。 */
  private tongue(c: CanvasRenderingContext2D, lip: number[], wide: number, out: number, t: (color: string) => string): void {
    const [w, top, low] = [wide * 0.64, lip[2]! + 0.6, lip[2]! + 17 * out];
    const shape = new Path2D();
    shape.moveTo(-w - 0.6, mix(lip[1]!, top, 0.3));
    shape.bezierCurveTo(-w - 0.8, mix(top, low, 0.62), -w * 0.66, low, -0.4, low);
    shape.bezierCurveTo(w * 0.66, low, w + 0.4, mix(top, low, 0.62), w, mix(lip[3]!, top, 0.3));
    shape.closePath();
    c.strokeStyle = `${t(this.lipLight)}99`;
    c.lineWidth = 4.2;
    c.stroke(shape);
    const flesh = c.createLinearGradient(0, top, 0, low);
    flesh.addColorStop(0, t(this.look.color.tongue));
    flesh.addColorStop(0.3, t('#f8a9a3'));
    flesh.addColorStop(1, t(this.look.color.tongue));
    c.fillStyle = flesh;
    c.fill(shape);
    c.strokeStyle = t(this.look.color.ink);
    c.lineWidth = 1.2;
    c.stroke(shape);
    c.globalAlpha *= 0.55;
    c.beginPath();
    c.moveTo(-0.6, top + 1.6);
    c.lineTo(-0.6, mix(top, low, 0.44));
    c.stroke();
    c.globalAlpha /= 0.55;
  }

  /** 脸红。 */
  private cheeks(c: CanvasRenderingContext2D): void {
    const { look, now, grey } = this;
    const { blush: red, hatch } = now;
    if (hatch > 0.03) {
      // 两边脸颊连着鼻梁，一片又细又密的斜线
      const [[x0, y0], [x1, y1]] = look.eyes;
      const [cx, cy, half] = [(x0 + x1) / 2, (y0 + y1) / 2 + 25 * this.scale, (Math.abs(x1 - x0) * 0.76) / this.scale];
      c.save();
      c.translate(cx, cy);
      c.rotate(Math.atan2(y1 - y0, x1 - x0));
      c.scale(this.scale, this.scale);
      c.globalAlpha *= hatch;
      const flush = c.createRadialGradient(0, 0, 0, 0, 0, 1);
      flush.addColorStop(0, `${look.color.blush}a8`);
      flush.addColorStop(0.5, `${look.color.blush}80`);
      flush.addColorStop(1, `${look.color.blush}00`);
      c.save();
      c.scale(half * 1.12, 16);
      c.fillStyle = flush;
      c.fillRect(-1, -1, 2, 2);
      c.restore();
      c.fillStyle = tint('#e06d6a', grey);
      const alpha = c.globalAlpha;
      // 两颊长而密、鼻梁上淡，长短高低都不齐
      const count = 29;
      for (let i = 0; i < count; i += 1) {
        const v = (2 * i) / (count - 1) - 1;
        const side = Math.abs(v);
        const long = 4.8 + 2.6 * side ** 0.8 * (1.25 - side) * 1.6 + ((i * 7) % 5) * 0.62;
        const [x, y] = [v * half * 0.94 + Math.sin(i * 2.7) * 0.9, Math.sin(i * 1.9) * 1.9 + 1.4 * side];
        c.globalAlpha = alpha * (0.26 + 0.3 * side) * clamp((1.08 - side) * 5) * (0.75 + 0.25 * Math.sin(i * 3.3));
        ink(c, [[[x - long * 0.7, y + long * 0.8], [x - long * 0.24, y + long * 0.28], [x + long * 0.24, y - long * 0.28], [x + long * 0.7, y - long * 0.8]]], (w) => 0.92 * Math.sin(Math.PI * clamp(w, 0.08, 0.92)));
      }
      c.restore();
    }
    if (red > 0.02)
      for (const right of [false, true])
        this.at(c, right, () => {
          c.globalAlpha *= Math.min(1, red);
          c.translate(9, 29);
          const glow = c.createRadialGradient(0, 0, 0, 0, 0, 1);
          glow.addColorStop(0, tint(look.color.blush, grey));
          glow.addColorStop(1, `${look.color.blush}00`);
          c.save();
          const spread = 1 + Math.max(0, red - 1) * 0.8;
          c.scale(20 * spread, 11.5 * spread);
          c.fillStyle = glow;
          c.globalAlpha *= 0.8;
          c.fillRect(-1, -1, 2, 2);
          c.restore();
          // 几道斜斜的红线
          c.fillStyle = tint('#e0736c', grey);
          c.globalAlpha *= 0.62 * (1 - hatch);
          const lean = right ? 1 : -1;
          for (const [x, long] of [[-7.8, 3], [-3.8, 3.9], [0.4, 4.2], [4.4, 3.9], [8.4, 3]] as const)
            ink(c, [[[x - 0.56 * long * lean, long], [x - 0.2 * long * lean, long * 0.35], [x + 0.2 * long * lean, -long * 0.35], [x + 0.56 * long * lean, -long]]], (v) => 1.15 * Math.sin(Math.PI * clamp(v, 0.1, 0.9)));
        });
  }

  /** 眼泪：一颗一颗顺着脸颊往下掉，两边错开。 */
  private tears(c: CanvasRenderingContext2D): void {
    const { tear } = this.now;
    if (tear <= 1) return;
    for (const right of [false, true]) {
      const run = (this.clock * 0.62 + (right ? 0.45 : 0)) % 1;
      const fall = run * run;
      const size = Math.min(1, (tear - 1) * 2) * Math.min(1, run * 5) * (1 - clamp((run - 0.86) / 0.14));
      if (size <= 0.03) continue;
      this.at(c, right, () => {
        c.translate(12 + fall * 3, 20 + fall * 30);
        c.scale(size, size);
        const drop = new Path2D();
        drop.moveTo(0, -8.5);
        drop.bezierCurveTo(1.4, -4.6, 5.2, -1.4, 5.2, 2.6);
        drop.bezierCurveTo(5.2, 5.8, 2.9, 8, 0, 8);
        drop.bezierCurveTo(-2.9, 8, -5.2, 5.8, -5.2, 2.6);
        drop.bezierCurveTo(-5.2, -1.4, -1.4, -4.6, 0, -8.5);
        const water = c.createLinearGradient(0, -8, 0, 8);
        water.addColorStop(0, tint('#c9efff', this.grey));
        water.addColorStop(1, tint('#7cc9f6', this.grey));
        c.fillStyle = water;
        c.fill(drop);
        c.strokeStyle = tint('#4b9ad6', this.grey);
        c.lineWidth = 1.1;
        c.stroke(drop);
        c.fillStyle = 'rgba(255,255,255,.95)';
        c.beginPath();
        c.ellipse(-1.7, 2.6, 1.3, 2, 0.4, 0, Math.PI * 2);
        c.fill();
      });
    }
  }
}
