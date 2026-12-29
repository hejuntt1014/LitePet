import { ISLAND } from '../art.ts';
import { whenWiped, wiped } from './kept.ts';
import { loadSheet, type Sheet } from './sheet.ts';
import { Camera, Vec, type Spot, type View } from './space.ts';
import { damp } from './tween.ts';

/**
 * 海岛：天空、海、沙滩、木台、牌桌。
 *
 * 所有东西都有真实的米制坐标，由同一个镜头投影，所以远近、遮挡、透视是一致的。
 * 不动的部分画一次存成三张底图（天和海 / 沙滩木台 / 桌子），镜头停下后每帧只贴图；
 * 云、海面的光、帆船、椰树叶、灯笼和小螃蟹每帧单独画。
 */
export const TABLE_TOP = 0.82;
export const TABLE_R = 1.62;
const DECK_R = 3.75;
const GROUND = -0.24;
const SEA = -0.55;

export type Rig = 'title' | 'lobby' | 'lounge' | 'table' | 'finale';
type Ctx = CanvasRenderingContext2D;
type P3 = [number, number, number];

/** 人连着头饰有多高，米。 */
const HIGH = 2.08;
/** 固定种子的随机数：每次画出来的木纹、沙粒都一样。 */
function dice(seed: number): () => number {
  let s = seed;
  return () => {
    s = (s * 16807) % 2147483647;
    return (s - 1) / 2147483646;
  };
}
const TAU = Math.PI * 2;

interface Prop {
  name: string;
  x: number;
  y: number;
  z: number;
  /** 1 表示画稿 100 单位 = 1 米。 */
  size: number;
  flip?: boolean;
  /** 脚下影子的半径，米。 */
  shade?: number;
}

const PROPS: Prop[] = [
  { name: 'hut', x: -5.9, y: GROUND, z: -6.3, size: 1.05, shade: 1.7 },
  { name: 'palm-trunk', x: -8.6, y: GROUND, z: -5.2, size: 1.1, shade: 0.5 },
  { name: 'boards', x: -3.55, y: GROUND, z: -7.4, size: 0.95, shade: 0.7 },
  { name: 'parasol', x: 4.7, y: GROUND, z: -6.4, size: 1, shade: 1.3 },
  { name: 'lounger', x: 5.5, y: GROUND, z: -5.7, size: 1.05, shade: 1 },
  { name: 'palm-trunk-2', x: 8.1, y: GROUND, z: -6.6, size: 1.15, shade: 0.5 },
  { name: 'castle', x: 2.5, y: GROUND, z: -7.2, size: 0.95, shade: 0.55 },
  { name: 'bush', x: -4.35, y: GROUND, z: -4.1, size: 0.95, shade: 0.8 },
  { name: 'bush', x: 4.6, y: GROUND, z: -3.6, size: 0.9, flip: true, shade: 0.8 },
  { name: 'sign', x: -4.9, y: GROUND, z: -2.3, size: 1, shade: 0.35 },
  { name: 'chest', x: 4.35, y: GROUND, z: -1.6, size: 0.95, shade: 0.7 },
  { name: 'bush', x: -5.4, y: GROUND, z: 0.2, size: 1.05, shade: 0.9 },
  { name: 'bush', x: 5.5, y: GROUND, z: 0.5, size: 1.05, flip: true, shade: 0.9 },
  { name: 'starfish', x: -1.6, y: GROUND, z: -5.6, size: 0.9 },
  { name: 'shell', x: 1.2, y: GROUND, z: -5.2, size: 0.8 },
  { name: 'starfish', x: 3.2, y: GROUND, z: -4.5, size: 0.8 },
  { name: 'shell', x: -4.3, y: GROUND, z: 2.4, size: 0.9 },
];
/** 木台后半圈的栏杆柱，外侧四根挂灯笼。 */
const POSTS = [-1.28, -0.86, -0.44, 0.44, 0.86, 1.28].map((a) => ({ x: Math.sin(a) * (DECK_R - 0.12), z: -Math.cos(a) * (DECK_R - 0.12), lit: Math.abs(a) > 0.5 }));

export class Scene {
  readonly camera = new Camera();
  /** 镜头停稳后的样子：界面上要一次摆到位的东西按它来算。 */
  readonly goal = new Camera();
  /** 界面留给舞台的空档，CSS 像素。 */
  frame: { left: number; top: number; right: number; bottom: number } | null = null;
  /** 一张成绩单连间隔多宽，CSS 像素。 */
  ticket = 240;
  /** 画布像素与 CSS 像素之比。 */
  ratio = 1;
  rich = true;
  /** 镜头跟得多紧；开局时放慢，和绕着桌子走的人合拍。 */
  pace = 4.2;
  private props: Sheet | null = null;
  private rig: Rig = 'title';
  private placed = false;
  private jolt = 0;
  private punch = 0;
  private time = Math.random() * 100;
  private far: HTMLCanvasElement | null = null;
  private near: HTMLCanvasElement | null = null;
  private table: { image: HTMLCanvasElement; x: number; y: number; w: number; h: number } | null = null;
  /** 海平线画在哪儿、海边在哪儿：俯视牌桌时真实的海平线在画面外，把海压扁一点让出天空。 */
  private skyline = 0;
  private shoreline = 0;
  private squeeze = 1;
  private painted = '';
  private still = 0;
  private readonly clouds = [
    { name: 'cloud-1', x: -34, y: 17, z: -95, size: 9, speed: 0.32 },
    { name: 'cloud-3', x: 14, y: 21, z: -100, size: 10, speed: 0.26 },
    { name: 'cloud-2', x: 52, y: 13, z: -90, size: 9, speed: 0.36 },
    { name: 'cloud-2', x: -72, y: 24, z: -92, size: 11, speed: 0.22 },
    { name: 'cloud-1', x: 84, y: 27, z: -98, size: 11, speed: 0.28 },
  ];
  private readonly glints = Array.from({ length: 46 }, (_, i) => {
    const r = dice(91 + i * 77);
    return { x: (r() - 0.5) * 60, z: -11 - r() ** 1.7 * 46, w: 0.5 + r() * 1.3, phase: r() * TAU, speed: 0.6 + r() * 0.9 };
  });

  get tall(): boolean {
    return this.camera.width / this.camera.height < 0.9;
  }

  /** 四家站在哪儿，下标是相对座位：竖屏把左右两位往后收，免得出画。 */
  get spots(): readonly (readonly [number, number])[] {
    return this.tall
      ? [[0, 2.5], [1.52, -1.05], [0, -2.2], [-1.52, -1.05]]
      : [[0, 2.5], [2.1, -0.4], [0, -2.12], [-2.1, -0.4]];
  }

  get rigNow(): Rig {
    return this.rig;
  }

  constructor() {
    whenWiped(() => {
      this.far = this.near = this.table = null;
      this.painted = '';
    });
  }

  /** 存着的底图被浏览器清空了。 */
  get wiped(): boolean {
    return wiped(this.far);
  }

  async load(onProgress?: (ratio: number) => void): Promise<void> {
    this.props = await loadSheet(ISLAND, onProgress, 4);
    await this.props.prepare(1);
  }

  // ---------------------------------------------------------------- 镜头

  /**
   * 当前机位。远近和上下不写死：界面用 .frame 圈出一块空档，这里算出多大、放在哪儿，
   * 正好让该看见的人和牌都落在空档里，换什么屏幕都不会和界面互相压住。
   */
  view(rig: Rig): View {
    const { width: w, height: h } = this.camera;
    const frame = this.frame ?? { left: 0, top: h * 0.08, right: w, bottom: h * 0.92 };
    const { at, look, figures, low, most, sink = 0.5 } = this.shot(rig);
    const [a, l] = [new Vec(...at), new Vec(...look)];
    const eye = new Camera();
    eye.at.copy(a);
    eye.look.copy(l);
    eye.width = 0;
    eye.height = 2;
    eye.fov = 90;
    eye.lift = 0.5;
    eye.update(); // 焦距为 1、原点在主光轴上：投影出来的就是每像素焦距对应的位置
    let [top, bottom, reach] = [Infinity, -Infinity, 0];
    for (const [x, y, z, high] of figures) {
      const p = eye.project(new Vec(x, y, z));
      top = Math.min(top, p.y - high * p.scale);
      bottom = Math.max(bottom, p.y);
      reach = Math.max(reach, Math.abs(p.x) + 0.56 * (high / HIGH) * p.scale);
    }
    if (low) bottom = eye.project(new Vec(...low)).y;
    const [room, wide] = [Math.max(40, frame.bottom - frame.top), Math.max(40, frame.right - frame.left)];
    const focal = Math.min(room / (bottom - top), wide / 2 / reach, h * most);
    // 富余的高度按 sink 分给上下两边
    const y = frame.top + (room - (bottom - top) * focal) * sink - top * focal;
    // 空档不在正中时镜头平移过去，近大远小的错动是真的
    const [x, , z] = figures[0]!;
    const aside = (((frame.left + frame.right) / 2 - w / 2) / focal) * eye.project(new Vec(x, 0, z)).depth;
    a.x -= aside;
    l.x -= aside;
    return { at: a, look: l, lift: 0.5 - y / h, fov: (2 * Math.atan(h / 2 / focal) * 180) / Math.PI };
  }

  /** 每个机位站在哪儿看、必须看见谁（脚下 x y z 和身高）、最低要看到哪一点；most 是焦距上限，免得在空旷的大屏上顶到脸上。 */
  private shot(rig: Rig): { at: P3; look: P3; figures: (readonly [number, number, number, number])[]; low?: P3; most: number; sink?: number } {
    const { tall } = this;
    if (rig === 'title' || rig === 'finale') {
      const figures = this.line(rig).map(([x, y, z]) => [x, y, z, HIGH] as const);
      if (rig === 'title') return tall ? { at: [0, 2.5, 11.6], look: [0, 1.45, 3.2], figures, most: 2.2 } : { at: [0, 1.5, 10], look: [0, 1.32, 2.6], figures, most: 2 };
      return tall ? { at: [0, 1.7, 10.6], look: [0, 1.05, 2.5], figures, most: 2.4 } : { at: [0, 1.5, 9.2], look: [0, 1.05, 2.5], figures, most: 2 };
    }
    if (rig === 'lobby') return { at: [0, 1.5, tall ? 9 : 7.6], look: [0, 1.05, 2.4], figures: [[0, 0, 2.5, HIGH]], most: 2.6 };
    const size = this.size;
    const everyone = this.spots.map(([x, z]) => [x, 0, z, HIGH * size] as const);
    // 等人的时候站远些、高些：四个座位都看得见，近处那位不挡着桌子
    if (rig === 'lounge') return { at: tall ? [0, 6.4, 10.4] : [0, 5.2, 9.6], look: [0, 0.8, tall ? 0.2 : 0], figures: everyone.map(([x, y, z, high]) => [x * 1.08, y, z, high] as const), most: 1.9 };
    // 坐在自己的位子上看过去：桌面从手边一直铺到对家面前
    const figures = everyone.slice(1);
    const at: P3 = tall ? [0, 4.1, 6] : [0, 3, 4.5];
    const look: P3 = tall ? [0, 0.8, -0.2] : [0, 0.74, -0.35];
    return { at, look, figures, low: [0, TABLE_TOP, 1.1], most: 1.6, sink: tall ? 0.42 : 0.5 };
  }

  /** 台前这几位站在哪儿，脚下 x y z。 */
  line(rig: Rig): P3[] {
    const { tall, frame } = this;
    if (rig === 'lobby') return [[0, 0, 2.5]];
    if (rig === 'title')
      // 横屏一字排开，中间靠前；竖屏站两排，后排三位站在牌桌上
      return Array.from({ length: 6 }, (_, i) =>
        tall ? [((i % 3) - 1) * (i < 3 ? 0.98 : 1.06), i < 3 ? 0 : TABLE_TOP, (i < 3 ? 3.9 : 0.7) + (i % 3 === 1 ? 0.25 : 0)] : [(i - 2.5) * 1.06, 0, 3 - Math.abs(i - 2.5) * 0.24],
      );
    // 结算按名次站成一排。横屏每人脚下有一张成绩单，人小的时候得站开些，成绩单才不会叠在一起
    const gap = tall || !frame ? 0.88 : Math.max(1.7, Math.min(3.6, (this.ticket * HIGH * 1.08) / (frame.bottom - frame.top)));
    return Array.from({ length: 4 }, (_, place) => [(place - 1.5) * gap, 0, 2.5 - Math.abs(place - 1.5) * 0.12]);
  }

  /** 竖屏的桌子离得远，人画大一圈才看得清表情。 */
  get size(): number {
    return this.tall ? 1.2 : 1;
  }

  go(rig: Rig, instant = false): void {
    this.rig = rig;
    if (instant) this.placed = false;
    this.aim();
  }

  private aim(): void {
    const { goal, camera } = this;
    const { at, look, fov, lift } = this.view(this.rig);
    goal.at.copy(at);
    goal.look.copy(look);
    Object.assign(goal, { fov, lift, width: camera.width, height: camera.height });
    goal.update();
  }

  resize(width: number, height: number): void {
    this.camera.width = width;
    this.camera.height = height;
    this.placed = false;
    this.painted = '';
  }

  shake(strength: number): void {
    this.jolt = Math.max(this.jolt, strength);
  }

  zoom(strength: number): void {
    this.punch = Math.max(this.punch, strength);
  }

  update(dt: number): void {
    this.time += dt;
    this.jolt = damp(this.jolt, 0, 7, dt);
    this.punch = damp(this.punch, 0, 5, dt);
    const { camera } = this;
    const view = this.view(this.rig);
    const { placed } = this;
    this.placed = true;
    let move = 0;
    const step = (now: number, goal: number, near = 0.008) => {
      const next = !placed || Math.abs(goal - now) < near ? goal : damp(now, goal, this.pace, dt);
      move += Math.abs(next - now);
      return next;
    };
    for (const axis of ['x', 'y', 'z'] as const) {
      camera.at[axis] = step(camera.at[axis], view.at[axis]);
      camera.look[axis] = step(camera.look[axis], view.look[axis]);
    }
    camera.fov = step(camera.fov, view.fov);
    camera.lift = step(camera.lift, view.lift, 0.0004);
    camera.update();
    this.still = move > 0 ? 0 : this.still + dt;
    this.aim();
    for (const cloud of this.clouds) {
      cloud.x += cloud.speed * dt;
      if (cloud.x > 110) cloud.x = -110;
    }
  }

  /** 震动、推近作用在整张画面上。 */
  quake(c: Ctx): void {
    const { width: w, height: h } = this.camera;
    const zoom = 1 + this.punch * 0.045 + this.jolt * 0.012;
    if (zoom < 1.0005) return;
    const t = this.time;
    c.translate(w / 2, h * 0.5);
    c.rotate(Math.sin(t * 67) * this.jolt * 0.011);
    c.scale(zoom, zoom);
    c.translate(-w / 2 + Math.sin(t * 71) * this.jolt * h * 0.016, -h * 0.5 + Math.sin(t * 83 + 1) * this.jolt * h * 0.016);
  }

  // ---------------------------------------------------------------- 投影辅助

  /** 世界里的一串点连成路径；离镜头太近的部分裁掉。 */
  private trace(c: Ctx, points: P3[], close = true): void {
    const { camera } = this;
    const NEAR = 0.22;
    const list = points.map(([x, y, z]) => {
      const p = new Vec(x, y, z);
      return { p, d: camera.project(p).depth, raw: this.depth(p) };
    });
    const out: Vec[] = [];
    list.forEach((a, i) => {
      if (!close && i === list.length - 1) {
        if (a.raw > NEAR) out.push(a.p);
        return;
      }
      const b = list[(i + 1) % list.length];
      if (a.raw > NEAR) out.push(a.p);
      if (a.raw > NEAR !== b.raw > NEAR) out.push(new Vec().mix(a.p, b.p, (NEAR - a.raw) / (b.raw - a.raw)));
    });
    out.forEach((p, i) => {
      const { x, y } = camera.project(p);
      if (i) c.lineTo(x, y);
      else c.moveTo(x, y);
    });
    if (close && out.length) c.closePath();
  }

  private depth(p: Vec): number {
    const { at, look } = this.camera;
    const f = look.clone().add(at, -1);
    return p.clone().add(at, -1).dot(f) / f.length;
  }

  private ring(r: number, y: number, from = 0, to = TAU, x = 0, z = 0, n = 96): P3[] {
    return Array.from({ length: n + 1 }, (_, i) => {
      const a = from + ((to - from) * i) / n;
      return [x + Math.sin(a) * r, y, z + Math.cos(a) * r] as P3;
    });
  }

  private fill(c: Ctx, points: P3[], style: string | CanvasGradient): void {
    c.beginPath();
    this.trace(c, points);
    c.fillStyle = style;
    c.fill();
  }

  private stroke(c: Ctx, points: P3[], style: string, metres: number, close = true, at = 0): void {
    c.beginPath();
    this.trace(c, points, close);
    c.strokeStyle = style;
    c.lineWidth = Math.max(0.5, metres * this.camera.project(new Vec(0, points[0][1], at)).scale);
    c.stroke();
  }

  /** 贴地的椭圆影子。 */
  shade(c: Ctx, x: number, y: number, z: number, r: number, alpha = 0.3): void {
    const p = this.camera.project(new Vec(x, y, z));
    const q = this.camera.project(new Vec(x, y, z - 0.1));
    const [rx, ry] = [r * p.scale, Math.max(2, Math.abs(q.y - p.y) * r * 10)];
    c.save();
    c.translate(p.x, p.y);
    c.scale(1, ry / rx);
    const g = c.createRadialGradient(0, 0, rx * 0.15, 0, 0, rx);
    g.addColorStop(0, `rgba(66,38,52,${alpha})`);
    g.addColorStop(0.6, `rgba(66,38,52,${alpha * 0.55})`);
    g.addColorStop(1, 'rgba(66,38,52,0)');
    c.fillStyle = g;
    c.fillRect(-rx, -rx, rx * 2, rx * 2);
    c.restore();
  }

  /** 海上的东西：压扁海面以后落在画面哪里。 */
  private offing(x: number, y: number, z: number): Spot {
    const p = this.camera.project(new Vec(x, y, z));
    const sea = this.camera.project(new Vec(x, SEA, z)).y;
    return { ...p, y: this.shoreline + (sea - this.shoreline) * this.squeeze + p.y - sea };
  }

  /** 在世界某处立一个道具。 */
  prop(c: Ctx, name: string, x: number, y: number, z: number, size = 1, flip = false, turn = 0): void {
    if (!this.props) return;
    this.put(c, name, z < -10 ? this.offing(x, y, z) : this.camera.project(new Vec(x, y, z)), size, flip, turn);
  }

  /** 道具都是立着画的：挂在它们身上的东西按脚下的位置往上量，别按透视去投影高处的点。 */
  private perch(x: number, z: number, aside: number, up: number): Spot {
    const p = this.camera.project(new Vec(x, 0, z));
    return { ...p, x: p.x + aside * p.scale, y: p.y - up * p.scale };
  }

  private put(c: Ctx, name: string, p: Spot, size = 1, flip = false, turn = 0): void {
    if (!this.props || p.depth < 0.3) return;
    const k = (p.scale * size) / 100;
    c.save();
    c.translate(p.x, p.y);
    c.scale(flip ? -k : k, k);
    if (turn) c.rotate(turn);
    this.props.brush(c, k * this.ratio)(name);
    c.restore();
  }

  // ---------------------------------------------------------------- 底图

  private paintFar(c: Ctx): void {
    const { camera, skyline: horizon } = this;
    const { width: w, height: h } = camera;
    const random = dice(20261226);
    // 天空
    const sky = c.createLinearGradient(0, Math.min(-40, horizon - h * 0.75), 0, horizon);
    sky.addColorStop(0, '#3fb0f2');
    sky.addColorStop(0.45, '#8fd6f8');
    sky.addColorStop(0.8, '#d6f1f3');
    sky.addColorStop(1, '#fff0d2');
    c.fillStyle = sky;
    c.fillRect(-60, -60, w + 120, h + 120);
    // 太阳和光晕
    const sun = this.offing(30, 27, -90);
    sun.y = Math.min(sun.y, horizon - h * 0.02);
    const glow = c.createRadialGradient(sun.x, sun.y, 0, sun.x, sun.y, h * 0.62);
    glow.addColorStop(0, 'rgba(255,253,235,1)');
    glow.addColorStop(0.07, 'rgba(255,247,204,.95)');
    glow.addColorStop(0.12, 'rgba(255,240,190,.5)');
    glow.addColorStop(1, 'rgba(255,240,200,0)');
    c.fillStyle = glow;
    c.fillRect(-60, -60, w + 120, h + 120);

    // 海
    const shore = this.shoreline;
    const sea = c.createLinearGradient(0, horizon, 0, Math.max(horizon + 1, shore));
    sea.addColorStop(0, '#2c9bd8');
    sea.addColorStop(0.18, '#33b2dd');
    sea.addColorStop(0.55, '#4fd0d6');
    sea.addColorStop(1, '#a5ecdc');
    c.fillStyle = sea;
    c.fillRect(-60, horizon, w + 120, h - horizon + 60);
    const haze = c.createLinearGradient(0, horizon - 3, 0, horizon + (shore - horizon) * 0.12);
    haze.addColorStop(0, 'rgba(255,255,255,.7)');
    haze.addColorStop(1, 'rgba(255,255,255,0)');
    c.fillStyle = haze;
    c.fillRect(-60, horizon - 1, w + 120, (shore - horizon) * 0.14 + 2);
    // 海浪纹：一道道横向的浅色弧
    c.lineCap = 'round';
    for (let i = 0; i < 120; i += 1) {
      const z = -10.5 - random() ** 2 * 60;
      const x = (random() - 0.5) * (14 - z * 1.5);
      const p = this.offing(x, SEA, z);
      const len = (0.6 + random() * 1.6) * p.scale;
      c.strokeStyle = random() < 0.5 ? 'rgba(255,255,255,.4)' : 'rgba(20,120,180,.22)';
      c.lineWidth = Math.max(0.7, 0.05 * p.scale);
      c.beginPath();
      c.moveTo(p.x - len, p.y);
      c.quadraticCurveTo(p.x - len * 0.5, p.y - 0.09 * p.scale, p.x, p.y);
      c.quadraticCurveTo(p.x + len * 0.5, p.y + 0.09 * p.scale, p.x + len, p.y);
      c.stroke();
    }
    // 远处的岛和灯塔
    this.prop(c, 'isle-2', -46, SEA, -82, 6.2);
    this.prop(c, 'isle-2', 40, SEA, -88, 7, true);
    this.prop(c, 'isle', 10, SEA, -66, 3.2);
    this.prop(c, 'lighthouse', 30, SEA, -52, 3.6);
    this.prop(c, 'isle', -30, SEA, -58, 3.8, true);
  }

  private paintNear(c: Ctx): void {
    const { camera } = this;
    const { width: w, height: h } = camera;
    const random = dice(41);
    // 沙滩：湿沙、泡沫、干沙
    const coast = (z: number, wobble: number, seed: number): P3[] => {
      const edge: P3[] = [];
      for (let x = -30; x <= 30; x += 0.5) edge.push([x, GROUND, z + Math.sin(x * 0.55 + seed) * wobble + Math.sin(x * 1.37 + seed * 2) * wobble * 0.4 + x * x * 0.004]);
      return [...edge, [30, GROUND, 16], [-30, GROUND, 16]]; // 一直铺到镜头背后，屏幕再长也看不到头
    };
    this.fill(c, coast(-10.4, 0.34, 1), 'rgba(214,250,240,.75)');
    this.fill(c, coast(-10.05, 0.3, 1.3), '#ffffff');
    this.fill(c, coast(-9.86, 0.3, 1.3), '#e2bd85');
    this.fill(c, coast(-9.2, 0.36, 2.1), '#edcd97');
    const near = camera.project(new Vec(0, GROUND, 2)).y;
    const far = camera.project(new Vec(0, GROUND, -8.8)).y;
    const sand = c.createLinearGradient(0, far, 0, near);
    sand.addColorStop(0, '#fdeabd');
    sand.addColorStop(0.5, '#fbdfa6');
    sand.addColorStop(1, '#f3cc8b');
    this.fill(c, coast(-8.75, 0.32, 2.6), sand);
    // 沙纹和沙粒
    for (let i = 0; i < 90; i += 1) {
      const p = camera.project(new Vec((random() - 0.5) * 24, GROUND, -8.2 + random() * 12));
      if (p.depth < 0.6) continue;
      const len = (0.12 + random() * 0.4) * p.scale;
      c.strokeStyle = random() < 0.6 ? 'rgba(214,160,92,.35)' : 'rgba(255,250,226,.6)';
      c.lineWidth = Math.max(0.6, 0.022 * p.scale);
      c.beginPath();
      c.moveTo(p.x - len, p.y);
      c.quadraticCurveTo(p.x, p.y - len * 0.16, p.x + len, p.y);
      c.stroke();
    }
    for (let i = 0; i < 260; i += 1) {
      const p = camera.project(new Vec((random() - 0.5) * 24, GROUND, -8.4 + random() * 12));
      if (p.depth < 0.6) continue;
      c.fillStyle = random() < 0.5 ? 'rgba(200,146,84,.45)' : 'rgba(255,255,240,.7)';
      c.fillRect(p.x, p.y, Math.max(1, 0.02 * p.scale), Math.max(0.8, 0.012 * p.scale));
    }

    // 木台：侧面、投影、木板
    this.shade(c, 0.1, GROUND, 0.15, DECK_R * 1.22, 0.42);
    this.fill(c, this.ring(DECK_R, GROUND), '#8c5530');
    this.fill(c, this.ring(DECK_R, -0.07), '#a9693a');
    c.save();
    c.beginPath();
    this.trace(c, this.ring(DECK_R, 0));
    c.fillStyle = '#e3aa6a';
    c.fill();
    c.clip();
    const tones = ['#e8b173', '#dfa464', '#edba80', '#d99c5c', '#e4aa6b'];
    const board = 0.36;
    for (let z = -DECK_R, row = 0; z < DECK_R; z += board, row += 1) {
      let x = -DECK_R - random() * 1.6;
      while (x < DECK_R) {
        const len = 1.5 + random() * 1.3;
        this.fill(c, [[x, 0, z], [x + len, 0, z], [x + len, 0, z + board], [x, 0, z + board]], tones[Math.floor(random() * tones.length)]);
        // 木纹
        for (let k = 0; k < 3; k += 1) {
          const gz = z + board * (0.2 + random() * 0.6);
          const gx = x + random() * len * 0.5;
          this.stroke(c, [[gx, 0, gz], [gx + len * 0.2, 0, gz + 0.012], [gx + len * (0.3 + random() * 0.2), 0, gz]], 'rgba(158,96,46,.32)', 0.012, false, z);
        }
        this.stroke(c, [[x, 0, z], [x, 0, z + board]], 'rgba(122,70,32,.75)', 0.02, false, z);
        for (const nz of [0.08, board - 0.08]) {
          const p = camera.project(new Vec(x + 0.07, 0, z + nz));
          if (p.depth < 0.5) continue;
          c.fillStyle = 'rgba(110,64,32,.7)';
          c.beginPath();
          c.ellipse(p.x, p.y, 0.017 * p.scale, 0.009 * p.scale, 0, 0, TAU);
          c.fill();
        }
        x += len;
      }
      this.stroke(c, [[-DECK_R, 0, z], [DECK_R, 0, z]], 'rgba(122,70,32,.72)', 0.022, false, z);
      this.stroke(c, [[-DECK_R, 0, z + 0.03], [DECK_R, 0, z + 0.03]], 'rgba(255,232,190,.42)', 0.014, false, z);
    }
    // 台面的光：中间亮、边上暗
    const middle = camera.project(new Vec(0, 0, 0));
    const light = c.createRadialGradient(middle.x + 0.4 * middle.scale, middle.y - middle.scale, 0, middle.x, middle.y, 3.9 * middle.scale);
    light.addColorStop(0, 'rgba(255,244,206,.4)');
    light.addColorStop(0.55, 'rgba(255,240,200,.05)');
    light.addColorStop(1, 'rgba(120,56,30,.3)');
    c.fillStyle = light;
    c.fillRect(-60, 0, w + 120, h + 60);
    c.restore();
    this.stroke(c, this.ring(DECK_R, 0), '#8c5530', 0.035, true, -DECK_R);
    this.stroke(c, this.ring(DECK_R - 0.07, 0), '#f6cf97', 0.05, true, -DECK_R);

    // 道具：远的先画
    for (const { name, x, y, z, size, flip, shade } of [...PROPS].sort((a, b) => a.z - b.z)) {
      if (shade) this.shade(c, x + shade * 0.18, y, z + 0.04, shade, 0.34);
      this.prop(c, name, x, y, z, size, flip);
    }
    // 栏杆和垂下来的绳子
    for (const { x, z } of [...POSTS].sort((a, b) => a.z - b.z)) {
      this.shade(c, x + 0.05, 0, z, 0.22, 0.35);
      this.prop(c, 'post', x, 0, z, 1);
    }
    for (const { x, z, lit } of POSTS) if (lit) this.prop(c, 'hook', x, 0, z, 1, x > 0);
    for (const [a, b] of [[0, 1], [1, 2], [3, 4], [4, 5]]) {
      for (const [drop, high] of [[0.17, 0.68], [0.13, 0.38]] as const) {
        const rope = Array.from({ length: 17 }, (_, i) => {
          const t = i / 16;
          return this.perch(POSTS[a].x + (POSTS[b].x - POSTS[a].x) * t, POSTS[a].z + (POSTS[b].z - POSTS[a].z) * t, 0, high - drop * 4 * t * (1 - t));
        });
        c.lineCap = 'round';
        for (const [style, wide] of [['#8f6238', 0.052], ['#f3dfb6', 0.032]] as const) {
          c.beginPath();
          rope.forEach((p, i) => (i ? c.lineTo(p.x, p.y) : c.moveTo(p.x, p.y)));
          c.strokeStyle = style;
          c.lineWidth = Math.max(0.5, wide * rope[8]!.scale);
          c.stroke();
        }
      }
    }
    // 对家和左右两家脚下各一块坐垫；竖屏看下去只露出一弯边，像桌子长了耳朵，不画
    if (this.tall) return;
    this.spots.slice(1).forEach(([x, z], i) => {
      const [color, rim] = i === 1 ? ['#8fdcd0', '#4aa99f'] : ['#ffc48a', '#e0903f'];
      this.fill(c, this.ring(0.62, 0.005, 0, TAU, x, z, 48), rim);
      this.fill(c, this.ring(0.55, 0.012, 0, TAU, x, z, 48), color);
      this.stroke(c, this.ring(0.44, 0.012, 0, TAU, x, z, 48), 'rgba(255,255,255,.75)', 0.025, true, z);
    });
  }

  private paintTable(c: Ctx): void {
    const { camera } = this;
    const y = TABLE_TOP;
    this.shade(c, 0.1, 0.005, 0.12, TABLE_R * 1.28, 0.5);
    // 一圈竹筒围成的底座，绑两道麻绳
    const side = (r1: number, y1: number, r2: number, y2: number, style: string | CanvasGradient, from = -Math.PI / 2, to = Math.PI / 2, n = 40) => {
      const [a, b] = [this.ring(r1, y1, from, to, 0, 0, n), this.ring(r2, y2, to, from, 0, 0, n)];
      this.fill(c, [...a, ...b], style);
    };
    const [R1, R2, high] = [1.36, 1.3, y - 0.12];
    side(R1, high, R2, 0, '#7a4a26', -Math.PI / 2 - 0.2, Math.PI / 2 + 0.2);
    const poles = 34;
    const random = dice(7);
    for (let i = 0; i < poles; i += 1) {
      const [a0, a1] = [-Math.PI / 2 - 0.1 + ((Math.PI + 0.2) * i) / poles, -Math.PI / 2 - 0.1 + ((Math.PI + 0.2) * (i + 1)) / poles];
      const at = (a: number, h: number): P3 => {
        const r = R2 + ((R1 - R2) * h) / high;
        return [Math.sin(a) * r, h, Math.cos(a) * r];
      };
      const [l, r] = [camera.project(new Vec(...at(a0, high * 0.5))), camera.project(new Vec(...at(a1, high * 0.5)))];
      // 光从右上方来：右边亮、左边暗
      const lit = 0.5 + 0.5 * Math.sin((a0 + a1) / 2 - 0.35 + 0.9);
      const tone = random() * 0.12;
      const g = c.createLinearGradient(l.x, 0, r.x, 0);
      const mix = (k: number) => `rgb(${[222, 170, 98].map((v, j) => Math.round((v - [96, 92, 60][j]! * (1 - k)) * (0.86 + tone))).join()})`;
      g.addColorStop(0, mix(lit * 0.35));
      g.addColorStop(0.4, mix(0.45 + lit * 0.55));
      g.addColorStop(1, mix(lit * 0.2));
      this.fill(c, [at(a0, high), at(a1, high), at(a1, 0), at(a0, 0)], g);
      // 竹节
      const knot = 0.12 + random() * 0.42;
      this.stroke(c, [at(a0 + 0.008, knot), at(a1 - 0.008, knot)], 'rgba(104,62,26,.75)', 0.013, false, 1.2);
      this.stroke(c, [at(a0 + 0.008, knot + 0.014), at(a1 - 0.008, knot + 0.014)], 'rgba(255,232,178,.5)', 0.008, false, 1.2);
    }
    for (const h of [0.2, 0.5]) {
      const r = R2 + ((R1 - R2) * h) / high + 0.012;
      side(r, h + 0.03, r, h - 0.03, '#8f6238');
      side(r + 0.004, h + 0.022, r + 0.004, h - 0.02, '#ecd3a2');
      for (let i = 0; i < 90; i += 1) {
        const a = -Math.PI / 2 + (Math.PI * i) / 90;
        this.stroke(c, [[Math.sin(a) * r, h + 0.022, Math.cos(a) * r], [Math.sin(a + 0.02) * r, h - 0.02, Math.cos(a + 0.02) * r]], 'rgba(150,104,56,.7)', 0.008, false, 1.2);
      }
    }
    // 桌面投下来的影子，和贴近地面的暗部
    for (const [from, to, alpha] of [[high, high - 0.3, 0.46], [0, 0.16, 0.34]] as const) {
      const [p, q] = [camera.project(new Vec(0, from, R1)), camera.project(new Vec(0, to, R1))];
      const g = c.createLinearGradient(0, p.y, 0, q.y);
      g.addColorStop(0, `rgba(58,26,26,${alpha})`);
      g.addColorStop(1, 'rgba(58,26,26,0)');
      side(R1 + 0.02, Math.max(from, to), R1 + 0.02, Math.min(from, to), g, -Math.PI / 2 - 0.1, Math.PI / 2 + 0.1);
    }
    // 桌沿下挂一圈彩旗边
    const scallops = 44;
    const skirt = (drop: number, phase: number): P3[] =>
      Array.from({ length: 353 }, (_, i) => {
        const a = -Math.PI / 2 - 0.12 + ((Math.PI + 0.24) * i) / 352;
        return [Math.sin(a) * (TABLE_R - 0.04), y - 0.1 - drop * (0.55 + 0.45 * Math.abs(Math.sin((a + phase) * scallops * 0.5))), Math.cos(a) * (TABLE_R - 0.04)];
      });
    const top = this.ring(TABLE_R - 0.04, y - 0.08, Math.PI / 2 + 0.12, -Math.PI / 2 - 0.12, 0, 0, 80);
    this.fill(c, [...skirt(0.19, 0), ...top], '#e2574d');
    this.fill(c, [...skirt(0.125, Math.PI / scallops), ...top], '#fff3dd');
    this.stroke(c, skirt(0.125, Math.PI / scallops), '#e8b04a', 0.012, false, 1.4);
    // 桌沿厚度
    side(TABLE_R, y - 0.01, TABLE_R, y - 0.13, '#8a4f28');
    side(TABLE_R + 0.005, y - 0.01, TABLE_R + 0.005, y - 0.055, '#c98246');
    this.stroke(c, this.ring(TABLE_R + 0.005, y - 0.055, -Math.PI / 2, Math.PI / 2, 0, 0, 60), 'rgba(90,44,20,.7)', 0.014, false, 1.5);

    // 木圈，用一段段深浅不同的木料拼成
    const near = camera.project(new Vec(0, y, TABLE_R * 0.8));
    const far = camera.project(new Vec(0, y, -TABLE_R));
    const wood = c.createLinearGradient(0, far.y, 0, near.y);
    wood.addColorStop(0, '#f6c98c');
    wood.addColorStop(0.5, '#e6a862');
    wood.addColorStop(1, '#d08b48');
    this.fill(c, this.ring(TABLE_R, y), wood);
    for (let i = 0; i < 16; i += 1) {
      const a = (i * TAU) / 16 + 0.1;
      if (i % 2) this.fill(c, [...this.ring(TABLE_R - 0.012, y, a, a + TAU / 16, 0, 0, 10), ...this.ring(1.45, y, a + TAU / 16, a, 0, 0, 10)], 'rgba(150,84,36,.16)');
      this.stroke(c, [[Math.sin(a) * 1.44, y, Math.cos(a) * 1.44], [Math.sin(a) * TABLE_R, y, Math.cos(a) * TABLE_R]], 'rgba(122,66,30,.6)', 0.014, false, Math.cos(a) * 1.5);
    }
    this.stroke(c, this.ring(TABLE_R - 0.022, y), 'rgba(255,240,206,.85)', 0.016);
    this.stroke(c, this.ring(TABLE_R, y), '#7d4522', 0.014);
    // 金边和桌布
    this.fill(c, this.ring(1.46, y), '#8a4f28');
    this.fill(c, this.ring(1.447, y), '#f3bf4f');
    this.stroke(c, this.ring(1.44, y), '#fff0b8', 0.008);
    this.fill(c, this.ring(1.42, y), '#0c6f78');
    const middle = camera.project(new Vec(0, y, 0));
    const cloth = c.createRadialGradient(middle.x, middle.y - 0.1 * middle.scale, 0, middle.x, middle.y, 1.5 * middle.scale);
    cloth.addColorStop(0, '#3cc7b8');
    cloth.addColorStop(0.55, '#22a5a3');
    cloth.addColorStop(1, '#12808c');
    this.fill(c, this.ring(1.4, y), cloth);
    c.save();
    c.beginPath();
    this.trace(c, this.ring(1.4, y));
    c.clip();
    // 青海波暗纹，只留外圈
    for (let ring = 0; ring < 5; ring += 1) {
      const r = 1.33 - ring * 0.105;
      const n = 44 - ring * 4;
      for (let i = 0; i < n; i += 1) {
        const a = ((i + (ring % 2) / 2) * TAU) / n;
        const [cx, cz] = [Math.sin(a) * r, Math.cos(a) * r];
        for (const k of [0.088, 0.055]) {
          const arc: P3[] = Array.from({ length: 9 }, (_, j) => {
            const b = a - Math.PI / 2 + (Math.PI * j) / 8;
            return [cx + Math.sin(b) * k, y, cz + Math.cos(b) * k];
          });
          this.stroke(c, arc, `rgba(214,255,244,${0.2 - ring * 0.034})`, 0.009, false, cz);
        }
      }
    }
    // 桌沿投在布上的影子
    this.stroke(c, this.ring(1.4, y), 'rgba(4,52,66,.45)', 0.05);
    c.restore();
    this.stroke(c, this.ring(0.82, y), 'rgba(255,236,168,.55)', 0.012);
    this.stroke(c, this.ring(0.785, y), 'rgba(255,236,168,.3)', 0.007);
    // 罗盘星：长短八角
    for (const [n, long, short, turn, a, b] of [[4, 0.44, 0.13, Math.PI / 4, '#2aa7a2', '#1b8f92'], [4, 0.66, 0.15, 0, '#ffe19a', '#e9a93f']] as const) {
      for (let i = 0; i < n; i += 1) {
        const at = (i * TAU) / n + turn;
        const tip: P3 = [Math.sin(at) * long, y, Math.cos(at) * long];
        for (const s of [-1, 1]) {
          const bend = at + (s * Math.PI) / n;
          this.fill(c, [[0, y, 0], tip, [Math.sin(bend) * short, y, Math.cos(bend) * short]], s < 0 ? a : b);
        }
      }
    }
    this.fill(c, this.ring(0.2, y), '#0f7480');
    this.fill(c, this.ring(0.185, y), '#ffd76a');
    this.fill(c, this.ring(0.155, y), '#168d95');
    // 中间的 A3 字样，近似成平行四边形贴上去
    const right = camera.project(new Vec(0.1, y, 0));
    const down = camera.project(new Vec(0, y, 0.1));
    c.save();
    c.transform((right.x - middle.x) / 100, (right.y - middle.y) / 100, (down.x - middle.x) / 100, (down.y - middle.y) / 100, middle.x, middle.y);
    c.font = '800 150px "Baloo 2", system-ui, sans-serif';
    c.textAlign = 'center';
    c.textBaseline = 'middle';
    c.fillStyle = '#fff3c4';
    c.fillText('A3', 0, 14);
    c.restore();
    // 迎光的高光
    const shine = c.createLinearGradient(0, far.y, 0, middle.y);
    shine.addColorStop(0, 'rgba(255,255,240,.34)');
    shine.addColorStop(1, 'rgba(255,255,255,0)');
    this.fill(c, this.ring(1.4, y), shine);
    // 桌角的零食饮料，摆在两家中间，不挡出牌的地方
    const front = this.tall ? ([['snack', -1.14, 0.94, 0.7], ['juice', 1.16, 0.96, 0.84]] as const) : ([['snack', -0.94, 1.08, 0.66], ['juice', 0.94, 1.1, 0.7]] as const);
    const treats = [['coconut', 0.98, -1.12, 0.82], ['juice', -1.0, -1.08, 0.8], ...front] as const;
    for (const [name, x, z, size] of treats) {
      this.shade(c, x + 0.05, y + 0.004, z + 0.02, 0.2 * size + 0.05, 0.5);
      this.prop(c, name, x, y + 0.004, z, size);
    }
  }

  /** 镜头停稳了。 */
  get steady(): boolean {
    return this.still >= 0.04;
  }

  /** 底图该重画就重画：镜头动的时候画粗一点赶时间，停稳后补一张清楚的。 */
  private refresh(): void {
    const { camera } = this;
    const { width: w, height: h } = camera;
    const ratio = this.steady ? this.ratio : Math.min(this.ratio * 0.6, Math.max(0.5, Math.sqrt(500_000 / (w * h))));
    const key = [camera.at.x, camera.at.y, camera.at.z, camera.look.x, camera.look.y, camera.look.z, camera.fov, camera.lift, w, h, ratio, this.props?.version ?? 0].map((v) => v.toFixed(4)).join();
    if (key === this.painted) return;
    this.painted = key;
    // 四周多画一圈，震动时不露边
    const pad = 0.03;
    this.shoreline = camera.project(new Vec(0, SEA, -10)).y;
    this.skyline = Math.min(this.shoreline - 8, Math.max(camera.horizon, h * (this.tall ? 0.135 : 0.105)));
    this.squeeze = Math.min(1, (this.shoreline - this.skyline) / Math.max(1, this.shoreline - camera.horizon));
    const keep = this.ratio;
    this.ratio = ratio;
    const sheet = (old: HTMLCanvasElement | null, alpha: boolean, paint: (c: Ctx) => void): HTMLCanvasElement => {
      const canvas = old ?? document.createElement('canvas');
      const [bw, bh] = [Math.ceil(w * (1 + pad * 2) * ratio), Math.ceil(h * (1 + pad * 2) * ratio)];
      if (canvas.width !== bw || canvas.height !== bh) [canvas.width, canvas.height] = [bw, bh];
      const c = canvas.getContext('2d', { alpha })!;
      c.setTransform(1, 0, 0, 1, 0, 0);
      if (alpha) c.clearRect(0, 0, bw, bh);
      c.setTransform(ratio, 0, 0, ratio, w * pad * ratio, h * pad * ratio);
      c.lineJoin = 'round';
      paint(c);
      return canvas;
    };
    this.far = sheet(this.far, false, (c) => this.paintFar(c));
    this.near = sheet(this.near, true, (c) => this.paintNear(c));
    // 桌子单独一张，人站在它后面
    const left = camera.project(new Vec(-TABLE_R * 1.35, 0, 0.4)).x;
    const right = camera.project(new Vec(TABLE_R * 1.35, 0, 0.4)).x;
    const top = camera.project(new Vec(0, TABLE_TOP + 0.62, -TABLE_R)).y;
    const x = Math.max(-w * pad, Math.min(left, right) - 0.2 * w);
    const y = Math.max(-h * pad, top);
    const [tw, th] = [Math.min(w * (1 + pad), right + 0.2 * w) - x, h * (1 + pad) - y];
    const image = this.table?.image ?? document.createElement('canvas');
    const [iw, ih] = [Math.max(1, Math.ceil(tw * ratio)), Math.max(1, Math.ceil(th * ratio))];
    if (image.width !== iw || image.height !== ih) [image.width, image.height] = [iw, ih];
    const t = image.getContext('2d')!;
    t.setTransform(1, 0, 0, 1, 0, 0);
    t.clearRect(0, 0, iw, ih);
    t.setTransform(ratio, 0, 0, ratio, -x * ratio, -y * ratio);
    t.lineJoin = 'round';
    this.paintTable(t);
    this.table = { image, x, y, w: tw, h: th };
    this.ratio = keep;
  }

  // ---------------------------------------------------------------- 每帧

  /** 桌子后面的一切。 */
  drawBack(c: Ctx): void {
    this.refresh();
    const { camera, time, skyline: horizon } = this;
    const { width: w, height: h } = camera;
    c.drawImage(this.far!, -w * 0.03, -h * 0.03, w * 1.06, h * 1.06);
    if (horizon > -h * 0.1) {
      c.save();
      c.beginPath();
      c.rect(-60, -60, w + 120, horizon + 60);
      c.clip();
      c.globalAlpha = 0.95;
      for (const { name, x, y, z, size } of this.clouds) this.prop(c, name, x, y, z, size);
      c.restore();
      // 海鸥
      for (let i = 0; i < 3; i += 1) {
        const a = time * 0.11 + i * 2.2;
        this.prop(c, 'gull', Math.sin(a) * 17 + 4, 8.5 + i * 1.3 + Math.sin(time * 0.9 + i) * 0.5, -36 + Math.cos(a) * 9, 2.4 + Math.sin(time * 5 + i * 2) * 0.25, Math.cos(a) < 0);
      }
    }
    // 海面闪光与帆船
    c.save();
    c.lineCap = 'round';
    c.strokeStyle = '#fff';
    for (const { x, z, w: wide, phase, speed } of this.glints) {
      const p = this.offing(x + Math.sin(time * 0.2 + phase) * 0.6, SEA, z);
      if (p.y < -10 || p.x < -40 || p.x > w + 40) continue;
      const on = Math.sin(time * speed + phase);
      if (on < 0.1) continue;
      c.globalAlpha = on * 0.75;
      c.lineWidth = Math.max(0.8, 0.045 * p.scale);
      c.beginPath();
      c.moveTo(p.x - (wide * p.scale * on) / 2, p.y);
      c.lineTo(p.x + (wide * p.scale * on) / 2, p.y);
      c.stroke();
    }
    c.restore();
    this.prop(c, 'boat', -13 + Math.sin(time * 0.04) * 9, SEA + Math.sin(time * 1.1) * 0.08, -34, 2, false, Math.sin(time * 0.9) * 0.05);
    // 涌上来又退下去的浪边，沙滩和道具盖在上面
    const surge = Math.sin(time * 0.55) * 0.5 + 0.5;
    c.beginPath();
    for (let i = 0; i <= 40; i += 1) {
      const x = -18 + i * 0.9;
      const p = camera.project(new Vec(x, GROUND, -9.9 + surge * 0.55 + Math.sin(x * 0.7 + 1.3) * 0.26 + x * x * 0.004));
      if (i) c.lineTo(p.x, p.y);
      else c.moveTo(p.x, p.y);
    }
    c.strokeStyle = `rgba(255,255,255,${0.95 - surge * 0.45})`;
    c.lineWidth = Math.max(1, 0.12 * camera.project(new Vec(0, GROUND, -9.6)).scale);
    c.lineCap = 'round';
    c.stroke();
    c.drawImage(this.near!, -w * 0.03, -h * 0.03, w * 1.06, h * 1.06);
    // 椰树叶随风摇
    const sway = Math.sin(time * 0.8) * 0.035 + Math.sin(time * 1.9) * 0.012;
    this.prop(c, 'palm-crown', -8.6 + 0.64 * 1.1, GROUND + 4.7 * 1.1, -5.2, 1.15, false, sway);
    this.prop(c, 'palm-crown', 8.1 - 0.46 * 1.15, GROUND + 3.9 * 1.15, -6.6, 1.1, true, -sway * 0.9);
    // 灯笼
    for (const [i, { x, z, lit }] of POSTS.entries()) if (lit) this.put(c, 'lantern', this.perch(x, z, x < 0 ? 0.24 : -0.24, 0.88), 0.85, false, Math.sin(time * 1.3 + i * 1.7) * 0.09);
    // 横着溜达的小螃蟹：横屏在右边的沙滩上，不从人头后面钻出来
    const walk = Math.sin(time * 0.17);
    this.prop(c, 'crab', this.tall ? walk * 2.4 - 0.6 : 3.05 + walk * 0.7, GROUND + Math.abs(Math.sin(time * 7)) * 0.02 * Math.abs(Math.cos(time * 0.17)), this.tall ? -4.9 : -4.2, 0.85, false, Math.sin(time * 7) * 0.05);
  }

  drawTable(c: Ctx): void {
    if (this.table) c.drawImage(this.table.image, this.table.x, this.table.y, this.table.w, this.table.h);
  }

  /** 画面两角的近景叶子，压出纵深。 */
  drawFront(c: Ctx): void {
    if (!this.props) return;
    const { width: w, height: h } = this.camera;
    const inGame = this.rig === 'table';
    if (inGame) return;
    const size = Math.min(h * 0.0011, w * 0.0013) * (this.tall ? 1.1 : 1);
    const brush = this.props.brush(c, size * this.ratio);
    for (const side of [-1, 1]) {
      c.save();
      c.translate(side < 0 ? -w * 0.012 : w * 1.012, h * (this.rig === 'lobby' || this.rig === 'finale' ? 1.09 : 1.03));
      c.scale(side < 0 ? size : -size, size);
      c.rotate(-0.1 + Math.sin(this.time * 0.9 + side) * 0.022);
      brush('fore');
      c.restore();
    }
  }
}
