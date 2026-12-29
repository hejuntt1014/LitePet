import type { HandType } from '@a3/core';
import { SUIT_COLORS, SUIT_PATHS } from './cards.ts';
import { whenWiped } from './kept.ts';
import { Vec, type Camera } from './space.ts';
import { ease, type Ease, type Tweens } from './tween.ts';

/** 粒子、冲击波、光柱、大字。八种牌型落桌的特效都在这里编排；位置全是米制的场景坐标。 */
type Ctx = CanvasRenderingContext2D;
const TAU = Math.PI * 2;
const rand = (a: number, b: number) => a + Math.random() * (b - a);
const channels = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
/** k > 0 往白里调，k < 0 往暗里调。 */
const tone = (hex: string, k: number) => `rgb(${channels(hex).map((v, i) => Math.round(k > 0 ? v + (255 - v) * k : v + ([58, 18, 44][i]! - v) * -k)).join()})`;
const alpha = (hex: string, a: number) => `rgba(${channels(hex).join()},${a})`;

// ---------------------------------------------------------------- 粒子的样子

type Shape = 'dot' | 'spark' | 'streak' | 'star' | 'puff' | 'petal' | 'paper' | 'shard' | 'flame' | 'coin' | 'drop' | 'heart' | `suit${0 | 1 | 2 | 3}`;
/** 翻着面飘的。 */
const FLUTTER = new Set<Shape>(['paper', 'petal', 'coin']);
/** 头朝着飞行方向的。 */
const HEADED = new Set<Shape>(['streak', 'drop', 'shard']);
const suitShape = (suit: number) => `suit${suit}` as Shape;

const starPath = (points: number, outer: number, inner: number): Path2D => {
  const path = new Path2D();
  for (let i = 0; i < points * 2; i += 1) {
    const [r, a] = [i % 2 ? inner : outer, (i * Math.PI) / points - Math.PI / 2];
    path.lineTo(Math.cos(a) * r, Math.sin(a) * r);
  }
  path.closePath();
  return path;
};
const suitPath = (suit: number): Path2D => {
  const path = new Path2D();
  path.addPath(new Path2D(SUIT_PATHS[suit]), new DOMMatrix([1.04, 0, 0, 1.04, -52, -52]));
  return path;
};
const OUTLINES: Partial<Record<Shape, () => Path2D>> = {
  star: () => starPath(5, 50, 25),
  petal: () => new Path2D('M0 52 C-46 20 -40 -40 -8 -50 Q0 -38 8 -50 C40 -40 46 20 0 52 Z'),
  paper: () => new Path2D('M-26 -38 Q0 -46 26 -38 L26 38 Q0 30 -26 38 Z'),
  shard: () => new Path2D('M-8 -52 L30 10 L4 50 L-26 6 Z'),
  flame: () => new Path2D('M4 -58 C10 -26 44 -8 36 26 C30 54 -30 58 -36 24 C-40 4 -20 -6 -18 -26 C-4 -18 2 -34 4 -58 Z'),
  drop: () => new Path2D('M0 -54 C10 -24 28 -4 28 18 C28 38 14 50 0 50 C-14 50 -28 38 -28 18 C-28 -4 -10 -24 0 -54 Z'),
  puff: () => {
    const path = new Path2D();
    for (const [x, y, r] of [[-20, 8, 27], [18, 10, 29], [0, -14, 30], [-34, 20, 17], [35, 22, 17]] as const) {
      path.moveTo(x + r, y);
      path.arc(x, y, r, 0, TAU);
    }
    return path;
  },
  heart: () => suitPath(2),
  suit0: () => suitPath(0),
  suit1: () => suitPath(1),
  suit2: () => suitPath(2),
  suit3: () => suitPath(3),
};

const stamps = new Map<string, HTMLCanvasElement>();
whenWiped(() => stamps.clear());
/** 每种形状配每种颜色画一次存着；实心的带描边、暗部和高光，和画面里的东西一个画风。 */
function stamp(shape: Shape, color: string): HTMLCanvasElement {
  const key = shape + color;
  let canvas = stamps.get(key);
  if (canvas) return canvas;
  canvas = document.createElement('canvas');
  canvas.width = canvas.height = 144;
  stamps.set(key, canvas);
  const c = canvas.getContext('2d')!;
  c.translate(72, 72);
  if (shape === 'dot') {
    const g = c.createRadialGradient(0, 0, 0, 0, 0, 62);
    g.addColorStop(0, '#fff');
    g.addColorStop(0.18, alpha(color, 0.95));
    g.addColorStop(0.45, alpha(color, 0.4));
    g.addColorStop(1, alpha(color, 0));
    c.fillStyle = g;
    c.fillRect(-72, -72, 144, 144);
  } else if (shape === 'spark') {
    const cross = (size: number, style: string) => {
      c.fillStyle = style;
      c.beginPath();
      c.moveTo(size, 0);
      for (let i = 1; i <= 4; i += 1) c.quadraticCurveTo(0, 0, Math.cos((i * Math.PI) / 2) * size, Math.sin((i * Math.PI) / 2) * size);
      c.fill();
    };
    const g = c.createRadialGradient(0, 0, 0, 0, 0, 40);
    g.addColorStop(0, alpha(color, 0.6));
    g.addColorStop(1, alpha(color, 0));
    c.fillStyle = g;
    c.fillRect(-40, -40, 80, 80);
    cross(66, color);
    cross(34, '#fff');
  } else if (shape === 'streak') {
    const g = c.createLinearGradient(0, -66, 0, 66);
    g.addColorStop(0, '#fff');
    g.addColorStop(0.25, color);
    g.addColorStop(1, alpha(color, 0));
    c.fillStyle = g;
    c.beginPath();
    c.moveTo(0, -66);
    c.quadraticCurveTo(13, -40, 0, 66);
    c.quadraticCurveTo(-13, -40, 0, -66);
    c.fill();
  } else if (shape === 'coin') {
    const disc = (r: number, style: string) => {
      c.fillStyle = style;
      c.beginPath();
      c.arc(0, 0, r, 0, TAU);
      c.fill();
    };
    disc(56, '#9a5a12');
    disc(50, color);
    disc(39, tone(color, -0.22));
    disc(35, tone(color, 0.25));
    c.fillStyle = '#9a5a12';
    c.font = '800 48px "Baloo 2", system-ui, sans-serif';
    c.textAlign = 'center';
    c.textBaseline = 'middle';
    c.fillText('A', 0, 5);
    c.fillStyle = 'rgba(255,255,255,.7)';
    c.beginPath();
    c.ellipse(-22, -26, 12, 6, -0.7, 0, TAU);
    c.fill();
  } else {
    const path = OUTLINES[shape]!();
    c.lineJoin = 'round';
    if (shape === 'flame') {
      c.fillStyle = color;
      c.fill(path);
      c.save();
      c.translate(0, 14);
      c.scale(0.58, 0.62);
      c.fillStyle = tone(color, 0.55);
      c.fill(path);
      c.restore();
    } else {
      const soft = shape === 'puff' || shape === 'drop';
      if (!soft) {
        c.strokeStyle = tone(color, -0.55);
        c.lineWidth = 9;
        c.stroke(path);
      }
      c.fillStyle = color;
      c.fill(path);
      c.save();
      c.clip(path);
      const g = c.createLinearGradient(0, -52, 0, 56);
      g.addColorStop(0, 'rgba(255,255,255,.5)');
      g.addColorStop(0.45, 'rgba(255,255,255,0)');
      g.addColorStop(0.55, alpha(soft ? '#5d86c9' : '#3a122c', 0));
      g.addColorStop(1, alpha(soft ? '#5d86c9' : '#3a122c', soft ? 0.32 : 0.26));
      c.fillStyle = g;
      c.fillRect(-72, -72, 144, 144);
      c.restore();
    }
  }
  return canvas;
}

// ---------------------------------------------------------------- 粒子

interface Particle {
  x: number; y: number; z: number;
  vx: number; vy: number; vz: number;
  gravity: number; drag: number;
  spin: number; turn: number;
  size: number; grow: number;
  age: number; life: number;
  glow: number; floor: number;
  shape: Shape; color: string;
}

export interface Burst {
  shape: Shape | Shape[];
  count: number;
  colors: string[];
  at: Vec;
  /** 出生点的随机半径。 */
  spread?: number;
  /** 向四周的速度范围。 */
  speed?: [number, number];
  /** 向上的速度范围。 */
  up?: [number, number];
  /** 整体朝一个方向喷。 */
  aim?: Vec;
  /** 迎着镜头炸成一个圆，烟花那样。 */
  ball?: boolean;
  gravity?: number;
  drag?: number;
  size?: [number, number];
  grow?: number;
  life?: [number, number];
  spin?: number;
  /** 1 为发光叠加，0 为实色。 */
  glow?: number;
  delay?: number;
}

const MAX = 700;
const point = new Vec();

export class Particles {
  /** 低画质时少放一些。 */
  density = 1;
  private readonly list: Particle[] = [];
  private readonly waiting: { delay: number; burst: Burst }[] = [];

  emit(burst: Burst): void {
    if (burst.delay) {
      this.waiting.push({ delay: burst.delay, burst: { ...burst, delay: 0 } });
      return;
    }
    const { shape, colors, at, aim, ball, spread = 0.05, speed = [0.5, 2], up = [0.5, 2], gravity = 4, drag = 1.2, size = [0.06, 0.12], grow = 0, life = [0.5, 1], spin = 6, glow = 0 } = burst;
    const shapes = Array.isArray(shape) ? shape : [shape];
    for (let i = 0; i < Math.ceil(burst.count * this.density); i += 1) {
      if (this.list.length >= MAX) return;
      const a = Math.random() * TAU;
      const v = rand(...speed);
      const o = Math.sqrt(Math.random()) * spread;
      this.list.push({
        x: at.x + Math.cos(a) * o,
        y: at.y + (ball ? Math.sin(a) * o : rand(0, spread * 0.4)),
        z: at.z + (ball ? 0 : Math.sin(a) * o),
        vx: Math.cos(a) * v + (aim?.x ?? 0),
        vy: (ball ? Math.sin(a) * v : rand(...up)) + (aim?.y ?? 0),
        vz: (ball ? 0 : Math.sin(a) * v) + (aim?.z ?? 0),
        gravity, drag, spin: rand(-spin, spin), turn: rand(0, TAU), size: rand(...size), grow,
        age: 0, life: rand(...life), glow, floor: at.y - 0.02,
        shape: shapes[Math.floor(Math.random() * shapes.length)]!,
        color: colors[Math.floor(Math.random() * colors.length)]!,
      });
    }
  }

  clear(): void {
    this.list.length = this.waiting.length = 0;
  }

  update(dt: number): void {
    for (let i = this.waiting.length - 1; i >= 0; i -= 1) {
      const item = this.waiting[i]!;
      item.delay -= dt;
      if (item.delay > 0) continue;
      this.waiting.splice(i, 1);
      this.emit(item.burst);
    }
    let n = 0;
    for (const p of this.list) {
      p.age += dt;
      if (p.age >= p.life) continue;
      const slow = Math.exp(-p.drag * dt);
      p.vx *= slow;
      p.vz *= slow;
      p.vy = p.vy * slow - p.gravity * dt;
      p.x += p.vx * dt;
      p.y += p.vy * dt;
      p.z += p.vz * dt;
      // 落回桌面弹一下
      if (p.gravity > 0 && p.y < p.floor && Math.hypot(p.x, p.z) < 1.65) {
        p.y = p.floor;
        p.vy *= -0.35;
      }
      p.turn = HEADED.has(p.shape) ? Math.atan2(p.vx, p.vy) : p.turn + p.spin * dt;
      this.list[n] = p;
      n += 1;
    }
    this.list.length = n;
  }

  /** 先画实的，再叠发光的；半透半光的粒子两遍各占一份。 */
  draw(c: Ctx, camera: Camera): void {
    if (this.list.length === 0) return;
    const m = c.getTransform();
    c.save();
    for (const glowing of [false, true]) {
      c.globalCompositeOperation = glowing ? 'lighter' : 'source-over';
      for (const p of this.list) {
        const share = glowing ? p.glow : 1 - p.glow;
        if (share < 0.03) continue;
        const { x, y, scale, depth } = camera.project(point.set(p.x, p.y, p.z));
        if (depth < 0.3) continue;
        const t = p.age / p.life;
        const r = (p.size * (1 + p.grow * t) * Math.min(1, t * 12) * (p.grow > 0 ? 1 : 1 - t * t * 0.6) * scale) / 2;
        const [cos, sin] = [Math.cos(p.turn) * r, Math.sin(p.turn) * r];
        const flat = FLUTTER.has(p.shape) ? Math.cos(p.turn * 1.7 + p.age * 5) : 1;
        c.setTransform((m.a * cos + m.c * sin) * flat, (m.b * cos + m.d * sin) * flat, -m.a * sin + m.c * cos, -m.b * sin + m.d * cos, m.a * x + m.c * y + m.e, m.b * x + m.d * y + m.f);
        c.globalAlpha = share * (t < 0.6 ? 1 : (1 - t) / 0.4);
        c.drawImage(stamp(p.shape, p.color), -1.12, -1.12, 2.24, 2.24);
      }
    }
    c.restore();
  }
}

// ---------------------------------------------------------------- 大字

const TITLE = '"ZCOOL KuaiLe", "PingFang SC", "Microsoft YaHei", sans-serif';
/** 上半截、下半截、描边。 */
export type Ink = [string, string, string?];
const INK = '#43281a';
export const PASS_INK: Ink = ['#fffaf0', '#ecd5a8'];

/** 手写招牌字：一圈墨线，漆面硬分成两色，底下一道实影。 */
export function drawTitle(text: string, [top, bottom, edge = INK]: Ink, size = 150): HTMLCanvasElement {
  const canvas = document.createElement('canvas');
  const c = canvas.getContext('2d')!;
  const font = `400 ${size}px ${TITLE}`;
  c.font = font;
  const pad = size * 0.3;
  canvas.width = Math.ceil(c.measureText(text).width + pad * 2);
  canvas.height = Math.ceil(size * 1.2 + pad * 2);
  c.font = font;
  c.textBaseline = 'middle';
  c.lineJoin = 'round';
  const y = canvas.height / 2;
  c.strokeStyle = edge;
  c.lineWidth = size * 0.21;
  c.strokeText(text, pad, y + size * 0.075);
  c.strokeText(text, pad, y);
  c.fillStyle = top;
  c.fillText(text, pad, y);
  c.save();
  c.beginPath();
  c.rect(0, y + size * 0.06, canvas.width, canvas.height);
  c.clip();
  c.fillStyle = bottom;
  c.fillText(text, pad, y);
  c.restore();
  return canvas;
}

export const LABELS: Record<HandType, { text: string; colors: Ink }> = {
  single: { text: '', colors: ['#fff', '#fff'] },
  pair: { text: '对子', colors: ['#ffe58a', '#ffbd33'] },
  triple: { text: '三张', colors: ['#cdf0bf', '#74c676'] },
  straight: { text: '顺子', colors: ['#d2f0f5', '#62b7d6'] },
  flush: { text: '同花', colors: ['#ffd9dc', '#f58398'] },
  full_house: { text: '三带二', colors: ['#ffe3a1', '#f89b45'] },
  four_one: { text: '四带一', colors: ['#ffdc7c', '#f26a4b'] },
  straight_flush: { text: '同花顺', colors: ['#fff2b0', '#ffc02e', '#452a5b'] },
};

/** 之后的坐标以桌面上半径 r 的圆为单位圆：画在里面的东西就贴着桌面。 */
export function plane(c: Ctx, camera: Camera, at: Vec, r: number): void {
  // 半径大的圈会伸到镜头跟前，透视拉得太长；按圆心附近的比例来画，圆心才不会跑偏
  const step = Math.min(r, 0.4);
  const o = camera.project(at);
  const right = camera.project(new Vec(at.x + step, at.y, at.z));
  const back = camera.project(new Vec(at.x, at.y, at.z - step));
  const front = camera.project(new Vec(at.x, at.y, at.z + step));
  const k = r / step;
  c.transform((right.x - o.x) * k, (right.y - o.y) * k, ((front.x - back.x) / 2) * k, ((front.y - back.y) / 2) * k, (o.x + (front.x + back.x) / 2) / 2, (o.y + (front.y + back.y) / 2) / 2);
}

// ---------------------------------------------------------------- 编排

type Paint = (c: Ctx, camera: Camera, k: number) => void;
interface Mark {
  /** under 在牌的下面，over 盖在牌上，top 连粒子也盖住。 */
  layer: 'under' | 'over' | 'top';
  glow: boolean;
  paint: Paint;
  k: number;
}
/** 0→1→0，中间撑住：淡入、停留、淡出。 */
const swell = (k: number, fade = 0.25) => Math.min(1, k / fade, (1 - k) / fade);

export class Effects {
  readonly particles = new Particles();
  private readonly marks = new Set<Mark>();
  private readonly labels = new Map<string, HTMLCanvasElement>();

  constructor(
    private readonly tweens: Tweens,
    private readonly jolt: (shake: number, zoom?: number) => void,
  ) {
    whenWiped(() => this.labels.clear());
  }

  update(dt: number): void {
    this.particles.update(dt);
  }

  /** 牌的下面：冲击波、浪、焦痕。 */
  drawUnder(c: Ctx, camera: Camera): void {
    this.paint(c, camera, 'under');
  }

  /** 牌的上面：光柱、火花、大字。 */
  drawOver(c: Ctx, camera: Camera): void {
    this.paint(c, camera, 'over');
    this.particles.draw(c, camera);
    this.paint(c, camera, 'top');
  }

  private paint(c: Ctx, camera: Camera, layer: Mark['layer']): void {
    for (const mark of this.marks) {
      if (mark.layer !== layer) continue;
      c.save();
      if (mark.glow) c.globalCompositeOperation = 'lighter';
      mark.paint(c, camera, mark.k);
      c.restore();
    }
  }

  private show(layer: Mark['layer'], ms: number, paint: Paint, { delay = 0, glow = false, curve = ease.linear as Ease } = {}): Promise<void> {
    const mark: Mark = { layer, glow, paint, k: 0 };
    return this.tweens
      .run(
        ms,
        (k) => {
          mark.k = k;
          this.marks.add(mark);
        },
        { curve, delay },
      )
      .then(() => {
        this.marks.delete(mark);
      });
  }

  // ---------- 零件 ----------

  /** 贴着桌面扩散的冲击波。 */
  ring(at: Vec, color: string, radius: number, ms = 480, delay = 0, thickness = 0.16): void {
    void this.show(
      'under',
      ms,
      (c, camera, k) => {
        const [edge, wide, a] = [0.98 * k, thickness * (1 - k * 0.7), 1 - k * k];
        if (edge < 0.02) return;
        plane(c, camera, at, radius);
        const g = c.createRadialGradient(0, 0, Math.max(0, edge - wide), 0, 0, edge);
        g.addColorStop(0, alpha(color, 0));
        g.addColorStop(1, alpha(color, a * (radius > 1.3 ? 0.55 : 0.9)));
        c.fillStyle = g;
        c.beginPath();
        c.arc(0, 0, edge, 0, TAU);
        c.fill();
        c.strokeStyle = `rgba(255,255,255,${a})`;
        c.lineWidth = 0.022 * (1 - k * 0.6);
        c.stroke();
      },
      { delay, curve: ease.out },
    );
  }

  /** 漫画式的拍击线：一圈短促的放射线。 */
  tap(at: Vec, color: string, radius: number, count = 10): void {
    const turn = Math.random() * TAU;
    const long = Array.from({ length: count }, () => rand(0.7, 1.15));
    void this.show('under', 300, (c, camera, k) => {
      plane(c, camera, at, radius);
      c.fillStyle = color;
      const [from, to] = [0.42 + ease.out(k) * 0.5, 0.5 + ease.out(Math.min(1, k * 1.8)) * 0.5];
      long.forEach((l, i) => {
        const a = turn + (i * TAU) / count;
        const w = 0.055 * (1 - k);
        c.beginPath();
        c.moveTo(Math.cos(a) * from * l, Math.sin(a) * from * l);
        c.lineTo(Math.cos(a - w) * to * l * 1.02, Math.sin(a - w) * to * l * 1.02);
        c.lineTo(Math.cos(a) * to * l * 1.16, Math.sin(a) * to * l * 1.16);
        c.lineTo(Math.cos(a + w) * to * l * 1.02, Math.sin(a + w) * to * l * 1.02);
        c.fill();
      });
    });
  }

  /** 从桌面升起的光柱。 */
  beam(at: Vec, color: string, radius: number, height: number, ms = 900, delay = 0, strength = 0.8): void {
    void this.show(
      'over',
      ms,
      (c, camera, k) => {
        const [r, h] = [radius * (0.6 + k * 0.6), height * (0.3 + Math.min(1, k * 3) * 0.7)];
        const foot = camera.project(at).y;
        const g = c.createLinearGradient(0, foot, 0, camera.project(new Vec(at.x, at.y + h, at.z)).y);
        g.addColorStop(0, alpha(color, strength));
        g.addColorStop(0.35, alpha(color, strength * 0.5));
        g.addColorStop(0.7, alpha(color, strength * 0.14));
        g.addColorStop(1, alpha(color, 0));
        c.fillStyle = g;
        const fade = Math.min(1, k / 0.12, (1 - k) / 0.45);
        const n = 16;
        const side = (i: number, wide: number, y: number) => {
          const a = -Math.PI / 2 + (Math.PI * i) / n;
          return camera.project(new Vec(at.x + Math.sin(a) * r * wide, y, at.z + Math.cos(a) * r * 0.5));
        };
        for (let i = 0; i < n; i += 1) {
          c.globalAlpha = fade * (0.6 + 0.4 * Math.sin(i * 3.9 + k * 9) * Math.sin(i * 1.57 - k * 5));
          const [a, b, d, e] = [side(i, 1, at.y), side(i + 1, 1, at.y), side(i + 1, 1.25, at.y + h), side(i, 1.25, at.y + h)];
          c.beginPath();
          c.moveTo(a.x, a.y);
          c.lineTo(b.x, b.y);
          c.lineTo(d.x, d.y);
          c.lineTo(e.x, e.y);
          c.fill();
        }
      },
      { delay, glow: true },
    );
  }

  /** 牌底下转着的放射光。 */
  rays(at: Vec, color: string, radius: number, ms = 900): void {
    void this.show(
      'under',
      ms,
      (c, camera, k) => {
        plane(c, camera, at, radius * (0.5 + 0.5 * ease.out(Math.min(1, k * 2.5))));
        c.rotate(k * 1.1);
        const g = c.createRadialGradient(0, 0, 0.1, 0, 0, 1);
        g.addColorStop(0, alpha(color, 0.9 * swell(k)));
        g.addColorStop(1, alpha(color, 0));
        c.fillStyle = g;
        c.beginPath();
        for (let i = 0; i < 12; i += 1) {
          const a = (i * TAU) / 12;
          c.moveTo(0, 0);
          c.lineTo(Math.cos(a) * 1.05, Math.sin(a) * 1.05);
          c.lineTo(Math.cos(a + 0.26) * 1.05, Math.sin(a + 0.26) * 1.05);
        }
        c.fill();
      },
      { glow: true },
    );
  }

  /** 从 a 飞到 b 的彩带。 */
  trail(from: Vec, to: Vec, colors: string[], lift = 0.5, ms = 520, width = 0.07): void {
    const at = new Vec();
    let last = 0;
    void this.tweens.run(
      ms,
      (k) => {
        for (; last <= k; last += 0.035) {
          at.mix(from, to, last);
          at.y += Math.sin(last * Math.PI) * lift;
          this.particles.emit({ shape: ['spark', 'dot'], count: 2, colors, at, spread: 0.05, speed: [0, 0.25], up: [-0.1, 0.25], gravity: 0.3, size: [width, width * 2.2], life: [0.3, 0.65], glow: 0.7 });
        }
      },
      { curve: ease.linear },
    );
  }

  /** 一道卷着白沫的浪，贴着牌的后面从左推到右。 */
  private wave(pile: Vec, ms = 780): void {
    // 左右座的浪头往桌心收，对家身前的浪低一点。
    const at = new Vec(pile.x * 0.8, pile.y, Math.max(-0.61, pile.z));
    const reach = Math.abs(pile.x) > 0.6 ? 0.56 : 0.72;
    const peak = pile.z < -0.6 ? 0.33 : 0.48;
    const crest = (k: number) => -reach * 1.15 + reach * 2.3 * k;
    void this.show('under', ms, (c, camera, k) => {
      const rise = Math.sin(Math.PI * Math.min(1, k * 1.03)) ** 0.6;
      for (const [lag, high, z, top, deep] of [[0.22, peak * 0.7, -0.25, '#8fdcff', '#1577c8'], [0, peak, -0.17, '#d4f7ff', '#1f9be6']] as const) {
        const line: { x: number; y: number; h: number }[] = [];
        for (let i = 0; i <= 80; i += 1) {
          const x = reach * 1.25 * (i / 40 - 1);
          const edge = Math.min(1, i / 12, (80 - i) / 12);
          const d = x - crest(k) + lag;
          // 迎面陡、背后缓，浪尖往前卷
          const h = high * rise * edge * (d > 0 ? Math.exp(-d * d * 24) : Math.exp(-d * d * 4)) * (1 + 0.04 * Math.sin(x * 19 + k * 26));
          if (h < 0.012) continue;
          const p = camera.project(new Vec(at.x + x + (h / high) ** 3 * 0.13, at.y + h, at.z + z));
          line.push({ x: p.x, y: p.y, h });
        }
        if (line.length < 3) continue;
        const base = camera.project(new Vec(at.x, at.y, at.z + z));
        const g = c.createLinearGradient(0, base.y - high * base.scale, 0, base.y);
        g.addColorStop(0, alpha(top, 0.97));
        g.addColorStop(0.45, alpha(deep, 0.95));
        g.addColorStop(1, alpha(deep, 0.35));
        c.beginPath();
        c.moveTo(line[0]!.x, base.y);
        for (const p of line) c.lineTo(p.x, p.y);
        c.lineTo(line.at(-1)!.x, base.y);
        c.fillStyle = g;
        c.fill();
        // 浪背上的两道水纹和浪尖的白沫，越靠近浪尖越粗
        c.lineJoin = c.lineCap = 'round';
        for (const [drop, wide, style] of [[0.62, 0.014, 'rgba(255,255,255,.5)'], [0.36, 0.012, 'rgba(255,255,255,.35)'], [0, 0.05, '#ffffff']] as const) {
          c.strokeStyle = style;
          for (let i = 1; i < line.length; i += 1) {
            const [p, q] = [line[i - 1]!, line[i]!];
            c.lineWidth = Math.max(0.6, wide * base.scale * Math.min(1, (q.h / high) * 1.5));
            c.beginPath();
            c.moveTo(p.x, p.y + (base.y - p.y) * drop);
            c.lineTo(q.x, q.y + (base.y - q.y) * drop);
            c.stroke();
          }
        }
      }
    });
    let last = 0;
    void this.tweens.run(
      ms,
      (k) => {
        for (; last <= k; last += 0.045) {
          const spray = new Vec(at.x + crest(last) + 0.08, at.y + peak * Math.sin(Math.PI * last), at.z - 0.18);
          this.particles.emit({ shape: ['drop', 'drop', 'dot'], count: 4, colors: ['#ffffff', '#bdeeff', '#5cc8f7'], at: spray, spread: 0.08, speed: [0.1, 0.36], up: [0.45, 1.1], aim: new Vec(0.6, 0, 0.1), gravity: 4.6, drag: 0.8, size: [0.04, 0.1], life: [0.28, 0.52] });
        }
      },
      { curve: ease.linear },
    );
  }

  /** 牌后面升起一个大花色。 */
  private emblem(at: Vec, suit: number, ms = 1150): void {
    const { main, dark, light } = SUIT_COLORS[suit]!;
    const path = suitPath(suit);
    void this.show('under', ms, (c, camera, k) => {
      const p = camera.project(new Vec(at.x, at.y + 0.42, at.z - 0.3));
      const size = ((0.56 * ease.back(Math.min(1, k * 3.2))) / 52) * p.scale;
      c.globalAlpha = Math.min(1, (1 - k) / 0.35);
      c.translate(p.x, p.y);
      c.rotate(Math.sin(k * 9) * 0.05);
      c.scale(size, size);
      c.lineJoin = 'round';
      c.strokeStyle = dark;
      c.lineWidth = 22;
      c.stroke(path);
      c.strokeStyle = '#fff';
      c.lineWidth = 13;
      c.stroke(path);
      const g = c.createLinearGradient(0, -50, 0, 50);
      g.addColorStop(0, light);
      g.addColorStop(0.5, main);
      g.addColorStop(1, dark);
      c.fillStyle = g;
      c.fill(path);
    });
  }

  /** 漫画里的爆炸云：几层锯齿星，从里往外撑开。 */
  private boom(at: Vec, size: number, ms = 560): void {
    const teeth = 15;
    const jag = Array.from({ length: teeth * 2 }, (_, i) => (i % 2 ? rand(0.5, 0.64) : rand(0.86, 1.14)));
    void this.show(
      'over',
      ms,
      (c, camera, k) => {
        const p = camera.project(new Vec(at.x, at.y + 0.28, at.z));
        c.translate(p.x, p.y);
        c.scale(p.scale * size, p.scale * size * 0.8);
        c.globalAlpha = Math.min(1, (1 - k) / 0.4);
        for (const [i, [r, color]] of ([[1.1, '#6d0b12'], [1, '#f0371c'], [0.78, '#ff9a26'], [0.54, '#ffe27a'], [0.3, '#ffffff']] as const).entries()) {
          const grown = r * ease.back(Math.min(1, Math.max(0, k * 3.4 - i * 0.1))) * (1 + k * 0.14);
          if (grown <= 0) continue;
          c.beginPath();
          jag.forEach((j, n) => {
            const a = (n * Math.PI) / teeth + i * 0.13 + k * 0.2;
            c.lineTo(Math.cos(a) * j * grown, Math.sin(a) * j * grown);
          });
          c.closePath();
          c.fillStyle = color;
          c.fill();
        }
      },
      { glow: false },
    );
  }

  /** 炸过之后桌布上的焦痕，慢慢褪掉。 */
  private scorch(at: Vec, radius: number): void {
    const jag = Array.from({ length: 40 }, (_, i) => (i % 2 ? rand(0.55, 0.72) : rand(0.78, 1)));
    void this.show('under', 2400, (c, camera, k) => {
      plane(c, camera, at, radius);
      c.globalAlpha = Math.min(1, (1 - k) / 0.6);
      const g = c.createRadialGradient(0, 0, 0, 0, 0, 1);
      g.addColorStop(0, 'rgba(40,14,20,.78)');
      g.addColorStop(0.55, 'rgba(52,20,24,.5)');
      g.addColorStop(1, 'rgba(60,24,24,0)');
      c.fillStyle = g;
      c.beginPath();
      jag.forEach((j, i) => c.lineTo(Math.cos((i * TAU) / 40) * j, Math.sin((i * TAU) / 40) * j));
      c.fill();
    });
  }

  /** 牌后面架起一道彩虹，从左画到右。 */
  private rainbow(at: Vec, ms = 1700): void {
    void this.show('under', ms, (c, camera, k) => {
      const p = camera.project(new Vec(at.x, at.y - 0.05, at.z - 0.42));
      const sweep = Math.PI * ease.inOut(Math.min(1, k * 2.6));
      c.globalAlpha = Math.min(1, (1 - k) / 0.3) * 0.92;
      c.translate(p.x, p.y);
      c.scale(p.scale, p.scale);
      const r = Math.min(1.62, (camera.width * 0.44) / p.scale);
      c.lineWidth = 0.074;
      for (const [i, color] of ['#ff5f6d', '#ff9f3d', '#ffe14d', '#6fe08a', '#4cc6ff', '#6f86ff', '#c48bff'].entries()) {
        c.strokeStyle = color;
        c.beginPath();
        c.arc(0, 0, r - i * 0.072, Math.PI, Math.PI + sweep);
        c.stroke();
      }
      c.strokeStyle = 'rgba(255,255,255,.8)';
      c.lineWidth = 0.022;
      c.beginPath();
      c.arc(0, 0, r + 0.045, Math.PI, Math.PI + sweep);
      c.stroke();
      // 两头的云
      const puff = stamp('puff', '#ffffff');
      const pop = (x: number, from: number) => {
        const s = 0.8 * ease.back(Math.min(1, Math.max(0, (k - from) * 6)));
        if (s > 0) c.drawImage(puff, x - s / 2, -s * 0.66, s, s);
      };
      pop(0.2 - r, 0);
      pop(r - 0.2, 0.34);
    });
  }

  /** 周围暗下来，只留出牌的地方。 */
  dim(at: Vec, strength: number, ms: number): void {
    void this.show('under', ms, (c, camera, k) => {
      const p = camera.project(at);
      const g = c.createRadialGradient(p.x, p.y, 0, p.x, p.y, 3.4 * p.scale);
      const a = strength * swell(k, 0.18);
      g.addColorStop(0, `rgba(24,10,58,${a * 0.1})`);
      g.addColorStop(0.45, `rgba(24,10,58,${a * 0.75})`);
      g.addColorStop(1, `rgba(16,6,44,${a})`);
      c.fillStyle = g;
      c.fillRect(-60, -60, camera.width + 120, camera.height + 120);
    });
  }

  /** 整个画面白一下。 */
  private flash(strength: number, ms = 220): void {
    void this.show('over', ms, (c, camera, k) => {
      c.fillStyle = `rgba(255,252,230,${strength * (1 - k)})`;
      c.fillRect(-60, -60, camera.width + 120, camera.height + 120);
    });
  }

  private firework(at: Vec, colors: string[], delay: number): void {
    this.particles.emit({ shape: 'streak', count: 24, colors, at, ball: true, spread: 0.04, speed: [1.6, 2.5], gravity: 1.6, drag: 2.4, size: [0.16, 0.3], life: [0.5, 0.85], glow: 0.5, delay });
    this.particles.emit({ shape: 'spark', count: 12, colors: ['#ffffff', ...colors], at, ball: true, spread: 0.1, speed: [0.4, 1.7], gravity: 1, drag: 2, size: [0.08, 0.2], life: [0.6, 1.1], glow: 0.6, delay: delay + 0.05 });
  }

  /** 悬在牌上方的花字。burst 为真时背后衬一朵漫画爆炸框。 */
  label(text: string, colors: Ink, at: Vec, height = 0.34, hold = 620, burst = false): void {
    if (!text) return;
    let image = this.labels.get(text);
    if (!image) {
      image = drawTitle(text, colors);
      this.labels.set(text, image);
    }
    const picture = image;
    const total = 300 + hold + 240;
    const jag = Array.from({ length: 28 }, (_, i) => (i % 2 ? rand(0.74, 0.8) : rand(0.98, 1.12)));
    void this.show('top', total, (c, camera, k) => {
      const ms = k * total;
      const [come, go] = [Math.min(1, ms / 300), Math.max(0, (ms - 300 - hold) / 240)];
      const p = camera.project(new Vec(at.x, at.y + go * 0.18, at.z));
      const h = height * 1.6 * (2.2 - 1.2 * ease.back(come)) * p.scale;
      const w = (h * picture.width) / picture.height;
      // 窄屏上左右两家的字别伸出画面
      const x = Math.max(w * 0.5 + 4, Math.min(camera.width - w * 0.5 - 4, p.x));
      c.globalAlpha = Math.min(1, come * 3) * (1 - go);
      c.translate(x, p.y);
      c.rotate(-0.05 + Math.sin(ms / 160) * 0.012);
      if (burst) {
        const grow = ease.back(Math.min(1, ms / 260)) * (1 + Math.sin(ms / 70) * 0.015);
        for (const [size, color] of [[1.09, colors[2] ?? INK], [1.03, '#ffc93c'], [0.95, '#fff0b8']] as const) {
          c.beginPath();
          jag.forEach((j, i) => c.lineTo(Math.cos((i * Math.PI) / 14) * j * w * 0.6 * size * grow, Math.sin((i * Math.PI) / 14) * j * h * 0.74 * size * grow));
          c.closePath();
          c.fillStyle = color;
          c.fill();
        }
      }
      c.drawImage(picture, -w / 2, -h / 2, w, h);
    });
  }

  // ---------- 牌落桌时的特效，每种牌型一套 ----------

  /** 单张牌落下的小动静；step 是第几张。 */
  touch(type: HandType, at: Vec, step: number, suit: number): void {
    const { particles } = this;
    const color = SUIT_COLORS[suit]!;
    const dust = (count: number) => particles.emit({ shape: 'puff', count, colors: ['#ffffff', '#e6fff6'], at, spread: 0.18, speed: [0.4, 0.9], up: [0.05, 0.2], gravity: -0.1, drag: 3, size: [0.07, 0.13], grow: 0.8, life: [0.25, 0.45] });
    if (type === 'single') {
      dust(5);
      this.tap(at, 'rgba(255,255,255,.85)', 0.62, 9);
    } else if (type === 'pair') {
      dust(3);
      this.tap(at, '#ffe27a', 0.6, 9);
      particles.emit({ shape: ['spark', 'star'], count: 8, colors: ['#fff3a6', '#ffc93d', '#ffffff'], at, spread: 0.2, speed: [0.5, 1.2], up: [0.6, 1.4], gravity: 2.4, size: [0.08, 0.16], life: [0.4, 0.7], glow: 0.25 });
    } else if (type === 'triple') {
      this.ring(at, ['#7dffb0', '#37e08a', '#c9ff8a'][step] ?? '#7dffb0', 0.55 + step * 0.24, 420);
      this.tap(at, '#eaffb0', 0.6 + step * 0.1, 11);
      particles.emit({ shape: 'star', count: 5 + step * 2, colors: ['#5fe39a', '#fff27a'], at, spread: 0.12, speed: [0.7, 1.4], up: [0.8, 1.6 + step * 0.3], gravity: 5, size: [0.08, 0.14], life: [0.45, 0.75] });
      this.jolt(0.12 + step * 0.05);
    } else if (type === 'straight') {
      particles.emit({ shape: ['drop', 'dot'], count: 7, colors: ['#ffffff', '#a8e8ff', '#4bbdf5'], at, spread: 0.14, speed: [0.3, 0.9], up: [0.9 + step * 0.2, 1.6 + step * 0.3], gravity: 5, size: [0.05, 0.12], life: [0.35, 0.7] });
    } else if (type === 'flush') {
      particles.emit({ shape: suitShape(suit), count: 6, colors: [color.main, color.light], at, spread: 0.15, speed: [0.5, 1.4], up: [1.1, 2.1], gravity: 2.4, drag: 1.6, size: [0.09, 0.17], life: [0.7, 1.2], spin: 3 });
    } else if (type === 'full_house') {
      particles.emit({ shape: 'star', count: 5, colors: step < 3 ? ['#ffb12e', '#ff7a1f'] : ['#ff5fa2', '#ffd1e6'], at, spread: 0.14, speed: [0.6, 1.4], up: [0.9, 1.7], gravity: 5, size: [0.08, 0.15], life: [0.5, 0.8] });
      if (step === 2 || step === 4) this.tap(at, step === 2 ? '#ffd34d' : '#ffb3d4', 0.8, 12);
      dust(2);
    } else if (type === 'four_one') {
      particles.emit({ shape: 'flame', count: 10, colors: ['#ffd23d', '#ff7a1f', '#ff3b1f'], at, spread: 0.22, speed: [0.5, 1.5], up: [0.8, 2.2], gravity: -0.6, drag: 2, size: [0.12, 0.26], life: [0.35, 0.65], spin: 1.5, glow: 0.3 });
      this.jolt(0.3);
    } else {
      this.beam(at, color.light, 0.2, 2.6, 800);
      particles.emit({ shape: [suitShape(suit), 'spark'], count: 9, colors: [color.main, color.light, '#ffffff', '#ffe27a'], at, spread: 0.12, speed: [0.3, 1], up: [1.6, 3.2], gravity: 2, drag: 1, size: [0.09, 0.2], life: [0.6, 1.1], glow: 0.3 });
      this.jolt(0.2);
    }
  }

  /** 整手牌刚出手时的铺垫：浪比牌先到，火光先亮起来。 */
  prelude(type: HandType, at: Vec): void {
    if (type === 'straight') this.wave(at);
    else if (type === 'four_one') this.dim(at, 0.55, 1500);
    else if (type === 'straight_flush') this.dim(at, 0.8, 3100);
  }

  /** 整手牌落定后的收尾。 */
  finish(type: HandType, at: Vec, suit: number, from: Vec): void {
    if (type === 'single') return;
    const { text, colors } = LABELS[type];
    const above = new Vec(at.x, at.y + 0.78, at.z);
    const color = SUIT_COLORS[suit]!;
    const { particles } = this;
    if (type === 'pair') {
      this.ring(at, '#ffd34d', 0.8, 420);
      for (const side of [-1, 1]) particles.emit({ shape: ['heart', 'star'], count: 4, colors: ['#ff7aa8', '#ffc93d'], at: new Vec(at.x + side * 0.22, at.y + 0.1, at.z), spread: 0.08, speed: [0.1, 0.4], up: [1.2, 2], aim: new Vec(side * 0.4, 0, 0), gravity: 3, size: [0.09, 0.15], life: [0.6, 0.9], spin: 3 });
      this.label(text, colors, above, 0.25, 320);
    } else if (type === 'triple') {
      this.ring(at, '#ffffff', 1.15, 520, 60, 0.3);
      this.rays(at, '#9dffc4', 0.95, 700);
      this.label(text, colors, above, 0.29, 380);
    } else if (type === 'straight') {
      this.ring(at, '#5fd0ff', 1.3, 560);
      particles.emit({ shape: ['drop', 'spark'], count: 26, colors: ['#ffffff', '#a8e8ff', '#4bbdf5'], at, spread: 0.6, speed: [0.5, 1.6], up: [1.4, 3], gravity: 4.8, size: [0.06, 0.14], life: [0.5, 1] });
      this.label(text, colors, above, 0.33, 480);
    } else if (type === 'flush') {
      this.emblem(at, suit);
      this.ring(at, color.main, 1.4, 620, 0, 0.35);
      particles.emit({ shape: ['petal', suitShape(suit)], count: 44, colors: [color.main, color.light, '#ffffff'], at, spread: 0.6, speed: [0.8, 2.6], up: [1.4, 3.2], gravity: 1.5, drag: 1.5, size: [0.08, 0.2], life: [1, 1.9], spin: 4 });
      this.label(text, colors, above, 0.35, 560);
      this.jolt(0.15);
    } else if (type === 'full_house') {
      this.ring(at, '#ff8a2b', 1.2, 500);
      this.ring(at, '#ff5fa2', 1.55, 560, 130);
      this.rays(at, '#ffcf6b', 1.2, 950);
      // 左右两支礼花筒对着喷
      for (const side of [-1, 1]) particles.emit({ shape: ['paper', 'paper', 'streak'], count: 34, colors: ['#ff5f6d', '#ffd34d', '#4bd0ff', '#7be08a', '#c98bff'], at: new Vec(at.x + side * 0.85, at.y, at.z), spread: 0.05, speed: [0, 0.7], up: [2.4, 4.4], aim: new Vec(-side * 1.1, 0, 0), gravity: 4.2, drag: 1.1, size: [0.09, 0.17], life: [1, 1.8], spin: 12 });
      this.firework(new Vec(at.x - 0.7, at.y + 1.25, at.z - 0.3), ['#ffd34d', '#ff8a2b'], 0.14);
      this.firework(new Vec(at.x + 0.75, at.y + 1.45, at.z - 0.3), ['#ff8ac0', '#ff5fa2'], 0.32);
      this.label(text, colors, above, 0.37, 620);
      this.jolt(0.28, 0.3);
    } else if (type === 'four_one') {
      this.explode(at);
      this.label(text, colors, above.setY(at.y + 1.02), 0.36, 820, true);
      this.jolt(1, 1);
    } else {
      this.flash(0.55, 320);
      this.rainbow(at);
      this.rays(at, '#ffe27a', 1.5, 1500);
      this.beam(at, '#ffd98a', 0.95, 4.2, 1500, 0, 0.3);
      this.beam(at, color.light, 0.5, 5, 1300, 120, 0.3);
      for (let i = 0; i < 3; i += 1) this.ring(at, [color.main, '#ffe27a', '#ffffff'][i]!, 1.4 + i * 0.6, 700, i * 130, 0.3);
      particles.emit({ shape: [suitShape(suit), 'spark', 'star'], count: 80, colors: [color.main, color.light, '#ffe27a', '#ffffff'], at, spread: 0.8, speed: [1, 3.6], up: [2.5, 5.5], gravity: 3, drag: 1.1, size: [0.09, 0.26], life: [1.1, 2.1], spin: 5, glow: 0.2 });
      for (const [i, x] of [-1, 1, 0].entries()) this.firework(new Vec(at.x + x * 1.1, at.y + 1.4 + (i % 2) * 0.4, at.z - 0.4), [['#ffe27a', '#ffb021'], ['#9ee7ff', '#4cc6ff'], ['#e0b3ff', '#b06bff']][i]!, 0.25 + i * 0.22);
      this.label(text, colors, above.setY(at.y + 0.92), 0.4, 1000, true);
      this.trail(from, at, ['#ffffff', '#ffe27a', color.main], 1.4, 380, 0.12);
      this.jolt(0.8, 1);
    }
  }

  private explode(at: Vec): void {
    const { particles } = this;
    this.flash(0.8, 200);
    this.scorch(at, 1.05);
    this.boom(at, 0.95);
    particles.emit({ shape: 'flame', count: 40, colors: ['#ffc83d', '#ff8a1f', '#ff3018'], at, spread: 0.4, speed: [1.6, 4], up: [0.8, 3.4], gravity: -0.5, drag: 2.6, size: [0.16, 0.42], grow: 0.3, life: [0.35, 0.8], spin: 3, glow: 0.35 });
    particles.emit({ shape: 'shard', count: 26, colors: ['#5a2a1a', '#ff8a3c', '#ffd35a'], at, spread: 0.2, speed: [2, 5], up: [2, 5], gravity: 9, drag: 0.6, size: [0.06, 0.14], life: [0.6, 1.1], spin: 14 });
    particles.emit({ shape: 'streak', count: 22, colors: ['#ffe27a', '#ffffff', '#ff9a3c'], at: new Vec(at.x, at.y + 0.2, at.z), ball: true, spread: 0.2, speed: [2.6, 5], gravity: 1.5, drag: 2.4, size: [0.2, 0.42], life: [0.3, 0.6], glow: 0.6 });
    particles.emit({ shape: 'puff', count: 24, colors: ['#6a5560', '#8d7480', '#b9a3a8'], at, spread: 0.5, speed: [0.9, 2.2], up: [0.5, 1.7], gravity: -0.5, drag: 1.8, size: [0.2, 0.4], grow: 1.3, life: [0.8, 1.6], spin: 1, delay: 0.12 });
    this.ring(at, '#fff3b0', 1.7, 420, 0, 0.4);
    this.ring(at, '#ff5a26', 2.4, 640, 70, 0.3);
  }

  /** 庆祝：彩纸从四周喷出。 */
  confetti(at: Vec, count = 80): void {
    this.particles.emit({ shape: ['paper', 'star', 'heart'], count, colors: ['#ff5f6d', '#ffd34d', '#4bd0ff', '#7be08a', '#c98bff', '#ffffff'], at, spread: 0.3, speed: [0.6, 2.4], up: [3, 5.6], gravity: 3.6, drag: 1.2, size: [0.08, 0.15], life: [1.4, 2.6], spin: 11 });
  }

  coins(at: Vec, count = 30): void {
    this.particles.emit({ shape: 'coin', count, colors: ['#ffd34d', '#ffc23a'], at, spread: 0.2, speed: [0.5, 1.6], up: [2.6, 4.6], gravity: 7, drag: 0.5, size: [0.14, 0.22], life: [0.9, 1.5], spin: 6 });
  }

  /** 角色出现、离开时脚下的一团烟。 */
  puff(at: Vec, colors = ['#ffffff']): void {
    this.particles.emit({ shape: 'puff', count: 10, colors, at, spread: 0.3, speed: [0.5, 1.1], up: [0.05, 0.4], gravity: -0.1, drag: 2.6, size: [0.14, 0.27], grow: 0.8, life: [0.3, 0.6] });
  }
}
