/**
 * 胳膊：不是贴图，是照着一根立体的袖管现画的。
 * 肩、肘、腕在空间里有前有后，袖子是一串粗细不同的圆，袖口是一个会转的圈。
 * 所以手朝镜头伸过来时袖子变短、袖口张开，摆到哪个角度、动到哪一步，画面都是完整的。
 *
 * 坐标：x 朝右，y 朝下，z 朝着看的人。长度先按胳膊长算（1 是伸直了的整条胳膊），画的时候再放大。
 */
import type { Point } from './bend.ts';

export type V3 = readonly [number, number, number];
export interface Cloth {
  fill: string;
  shade: string;
  /** 迎着光的那条边。 */
  light: string;
  line: string;
}
/** 袖子末端的一圈：袖口、花边、喇叭口。 */
export interface Hem {
  /** 收口、开口的半径，多长。 */
  r: readonly [number, number];
  long: number;
  /** 收口离手腕多远，负数在手腕后面；不写就是往回退四成。 */
  from?: number;
  cloth: Cloth;
  /** 花边一圈有几瓣，瓣和瓣之间凹进去多深（占长度的几成）；0 就是平的。 */
  waves: number;
  deep: number;
  /** 罗纹：竖着的一道道。 */
  ribs?: number;
  /** 和袖子是同一块布，接着的地方不留线。 */
  whole?: true;
  /** 沿着边绣的一圈线：离收口几成远。 */
  edge?: { at: number; color: string; width: number };
  /** 正面钉的一颗小金扣。 */
  gem?: { color: string; line: string; r: number };
}
export interface Sleeve {
  /** 与写实身材匹配的肩、肘、腕轮廓。 */
  natural?: boolean;
  /** 肩到手腕多长，画稿单位。 */
  long: number;
  /** 线条多粗。 */
  width: number;
  cloth: Cloth;
  /** 袖子各处的粗细：[从肩到腕走了几成, 半径]。 */
  girth: readonly (readonly [number, number])[];
  /** 袖口收拢处的褶子有几道。 */
  folds: number;
  /** 布松松地坠下来多少：蓬袖不会正正地套在胳膊上。 */
  sag: number;
  /** 上臂颜色独立的一截（露肩或短袖）：到几成为止、多粗。 */
  bare?: { to: number; r: number; cloth: Cloth };
  /** 箍在上臂的一圈；stripe 正中绣一道线，bloom 朝外的那侧别一朵小花。 */
  band?: { at: number; wide: number; r: number; cloth: Cloth; stripe?: { color: string; width: number }; bloom?: { color: string; line: string; r: number } };
  /** 绣的小星星：[几成处, 绕着袖子转多少度, 大小]。 */
  stars?: { at: readonly (readonly [number, number, number])[]; color: string };
  /** 从肩到腕的饰带，角度从正面朝手臂外侧量。 */
  stripes?: { color: string; width: number; turns: readonly number[] };
  /** 短袖或无袖时，小臂用肤色，手腕处不画袖口。 */
  cuff?: Hem;
  /** 从袖口里面露出来的花边。 */
  frill?: Hem;
}
/** 一条胳膊想摆成什么样：手腕在肩膀的哪个方向多远，胳膊肘往哪边拐。 */
export interface ArmPose {
  hand: V3;
  pole: V3;
  /** 转向过程中固定已求出的肘，避免腕点反过来又把肘拉走。 */
  elbow?: V3;
}

interface Knot {
  x: number;
  y: number;
  /** 离看的人多近，和 x、y 一样的单位。 */
  z: number;
  r: number;
}
export interface Arm {
  /** 袖口沿着前臂向后滑动的距离，占整条手臂的比例。 */
  recess: number;
  /** 从肩膀到袖口收口处的一串点。 */
  knots: Knot[];
  /** 收口在胳膊的几成处，knots 的最后一个就在那。 */
  end: number;
  /** 手腕处袖管的朝向。 */
  dir: V3;
  /** 手腕在画面上的位置，和离得近带来的放大。 */
  x: number;
  y: number;
  /** 手腕在肩膀前面多远，1 是一条胳膊。 */
  z: number;
  near: number;
  /** 手指顺着袖管伸出去的方向，弧度，0 朝右，顺时针为正。 */
  turn: number;
}

const STEPS = 22;
const FAR = 9.4;
const clamp = (v: number, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const mix = (a: number, b: number, k: number) => a + (b - a) * k;
const ease = (a: number, b: number, v: number) => {
  const k = clamp((v - a) / (b - a));
  return k * k * (3 - 2 * k);
};
const add = (a: V3, b: V3, k = 1): V3 => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k];
const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const unit = (a: V3): V3 => {
  const n = Math.hypot(...a) || 1;
  return [a[0] / n, a[1] / n, a[2] / n];
};
const girthAt = (table: Sleeve['girth'], s: number) => {
  const n = table.length - 1;
  const i = Math.min(n - 1, Math.max(0, table.findIndex(([at]) => at >= s) - 1));
  const at = (k: number) => table[clamp(k, 0, n)]!;
  const [[x0, y0], [x1, y1], [x2, y2], [x3, y3]] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
  const h = x2 - x1 || 1;
  const k = clamp((s - x1) / h);
  // 三次曲线，两头的斜率由左右邻居定
  const [m1, m2] = [((y2 - y0) / (x2 - x0 || 1)) * h, ((y3 - y1) / (x3 - x1 || 1)) * h];
  return (2 * k ** 3 - 3 * k * k + 1) * y1 + (k ** 3 - 2 * k * k + k) * m1 + (3 * k * k - 2 * k ** 3) * y2 + (k ** 3 - k * k) * m2;
};

/** 胳膊肘在哪、手腕在哪。甩出去时可以比胳膊长一点点。 */
export function joints({ hand, pole, elbow }: ArmPose): { elbow: V3; wrist: V3 } {
  if (elbow) return { elbow, wrist: hand };
  const far = clamp(Math.hypot(...hand), 0.16, 1.08);
  const to = unit(hand);
  const half = Math.max(0.5, far / 2 + 0.0005);
  const rise = Math.sqrt(Math.max(0, half * half - (far / 2) ** 2));
  const out = add(pole, to, -dot(pole, to));
  return { elbow: add([to[0] * (far / 2), to[1] * (far / 2), to[2] * (far / 2)], unit(out), rise), wrist: [to[0] * far, to[1] * far, to[2] * far] };
}
/** 肘和腕分别透视投影后的小臂朝向。袖口、手掌和反解触点共用这一条轴。 */
function direction(elbow: V3, wrist: V3): V3 {
  const [x, y, z] = unit(add(wrist, elbow, -1));
  const dx = x + (wrist[0] * z) / (FAR - wrist[2]);
  const dy = y + (wrist[1] * z) / (FAR - wrist[2]);
  return unit([dx, dy, z]);
}
export function heading(pose: ArmPose): V3 {
  const { elbow, wrist } = joints(pose);
  return direction(elbow, wrist);
}

/** 小臂从正对镜头转到另一侧时，投影方向可能一下变近半圈。
 * 肘和腕的深度不变，限制屏幕上小臂的转速，按这条连续的轴反投影出腕点。
 */
export function steer(pose: ArmPose, previous: number, dt: number, bearing?: number, keepWrist = false, tracking = false): { pose: ArmPose; turn: number } {
  const { elbow, wrist } = joints(pose);
  const ratio = (FAR - wrist[2]) / (FAR - elbow[2]);
  const x = elbow[0] * ratio, y = elbow[1] * ratio;
  const dx = wrist[0] - x, dy = wrist[1] - y;
  const r = Math.hypot(dx, dy);
  const delta = (bearing ?? Math.atan2(dy, dx)) - previous;
  const arc = Math.atan2(Math.sin(delta), Math.cos(delta));
  const speed = 10.5 * dt;
  const turn = previous + clamp(arc, -speed, speed);
  if (bearing !== undefined || (keepWrist && Math.abs(arc) > speed)) {
    // 指节有接触目标时优先固定腕点。沿给定方向反求肘的位置，短臂和长臂各自保留肩下空间。
    const wx = wrist[0] * FAR / (FAR - wrist[2]), wy = wrist[1] * FAR / (FAR - wrist[2]);
    const ux = Math.cos(turn), uy = Math.sin(turn);
    const lateral = wx * uy - wy * ux;
    const room = wx * ux + wy * uy + Math.sqrt(Math.max(0, 0.52 ** 2 - lateral ** 2));
    // 胸前竖掌时前臂会在垂线两边反复摆动，肘到腕的长度只随肩腕间距变化。
    const outside = !tracking && ux < -0.01 ? (wx + 0.1) / ux : 1;
    const native = Math.atan2(dy, dx) - turn;
    const aligned = 1 - ease(0, 0.45, Math.abs(Math.atan2(Math.sin(native), Math.cos(native))));
    const rest = keepWrist ? Math.max(ease(0.74, 0.9, wrist[1]), tracking && bearing !== undefined ? 0 : aligned) : 0;
    const length = mix(clamp(Math.min(room, outside), 0.2, 0.49), r * FAR / (FAR - wrist[2]), rest);
    const z = mix(wrist[2] - Math.sqrt(Math.max(0, 0.25 - length ** 2)), elbow[2], rest);
    const depth = 1 - z / FAR;
    const hinge: V3 = [(wx - ux * length) * depth, (wy - uy * length) * depth, z];
    return { pose: { hand: wrist, pole: pose.pole, elbow: hinge }, turn };
  }
  if (Math.abs(arc) <= speed) return { pose, turn };
  const hand: V3 = [x + r * Math.cos(turn), y + r * Math.sin(turn), wrist[2]];
  return { pose: { hand, pole: pose.pole, elbow }, turn };
}

/** 给定肩到触点的偏移、腕到指尖的偏移和伸到身前的距离，反求腕点。 */
export function reach(target: Point, tip: Point, turn: number, depth: number, long: number): V3 {
  const [x, y] = [target[0] / long, target[1] / long];
  const u = x - (tip[0] * Math.cos(turn) - tip[1] * Math.sin(turn)) / long;
  const v = y - (tip[0] * Math.sin(turn) + tip[1] * Math.cos(turn)) / long;
  // 调深度会同时改变透视大小，连同腕点一起求解。伸直时只留一点伸展余量。
  const a = 1 + (x * x + y * y) / (FAR * FAR);
  const b = (x * u + y * v) / FAR;
  const room = (b + Math.sqrt(Math.max(0, b * b - a * (u * u + v * v - 1.025 ** 2)))) / a;
  const z = Math.min(depth, Math.max(0.1, room));
  return [u - (x * z) / FAR, v - (y * z) / FAR, z];
}

/** 两段一样长的胳膊：折角磨圆，从肩膀到手腕取一串点，投到画面上。 */
export function solve(shoulder: Point, sleeve: Sleeve, pose: ArmPose, exposed = 0, clearance = 0): Arm {
  const { elbow, wrist } = joints(pose);
  const soft = sleeve.natural
    ? clamp(0.13 + 1.45 * girthAt(sleeve.girth, 0.5), 0.23, 0.4) + 0.12 * ease(0.7, 1, Math.hypot(...wrist))
    : 0.52;
  const at = (s: number): V3 => {
    const t = s * 2;
    if (t <= 1 - soft) return [elbow[0] * t, elbow[1] * t, elbow[2] * t];
    const fore = add(wrist, elbow, -1);
    if (t >= 1 + soft) return add(elbow, fore, t - 1);
    const u = (t - 1 + soft) / (2 * soft);
    const [a, b] = [add([0, 0, 0], elbow, 1 - soft), add(elbow, fore, soft)];
    return [0, 1, 2].map((i) => (1 - u) ** 2 * a[i]! + 2 * u * (1 - u) * elbow[i]! + u * u * b[i]!) as unknown as V3;
  };
  const { long, cuff } = sleeve;
  const recess = cuff ? exposed * (sleeve.natural ? 0.105 : 0.17) : 0;
  const root = cuff ? rootOf(cuff) - recess : 0;
  const end = 1 + Math.min(0, root) + (cuff?.whole ? cuff.long * 0.6 : 0);
  const place = (s: number) => {
    const [x, y, z] = at(s);
    const near = FAR / (FAR - z);
    return { x: shoulder[0] + x * long * near, y: shoulder[1] + y * long * near, z, near };
  };
  const tight = sleeve.band ? sleeve.band.at + sleeve.band.wide : 0;
  const knots = Array.from({ length: STEPS + 1 }, (_, i) => {
    const s = (i / STEPS) * end;
    const { x, y, z, near } = place(s);
    const drop = sleeve.sag * Math.sin(Math.PI * clamp((s - tight) / (1 + root - tight))) ** 2;
    return { x, y: y + drop * long * near, z: z * long, r: girthAt(sleeve.girth, s) * long * near };
  });
  // 无袖的远臂从背心后面伸出。肘尖留在衣身外侧，肩头和腕点不挪动。
  if (clearance) {
    const index = Math.round(STEPS * 0.44);
    const move = Math.max(0, knots[index]!.x - shoulder[0] + long * clearance);
    for (let i = 1; i < index * 2; i++) knots[i]!.x -= move * Math.sin((Math.PI * i) / (2 * index)) ** 2;
  }
  const dir = direction(elbow, wrist);
  const last = place(1);
  return { knots, end, dir, recess, x: last.x, y: last.y, z: last.z, near: last.near, turn: Math.atan2(dir[1], dir[0]) };
}
/** 袖口收口的地方离手腕多远。 */
const rootOf = (hem: Hem) => hem.from ?? -0.42 * hem.long;

/** 第 i 个节点处袖管的朝向：画面上往哪走，朝不朝着看的人（1 是正对着）。 */
function axis(knots: readonly Knot[], i: number): { x: number; y: number; z: number } {
  const [p, q] = [knots[Math.max(0, i - 1)]!, knots[Math.min(knots.length - 1, i + 1)]!];
  const [dx, dy, dz] = [q.x - p.x, q.y - p.y, q.z - p.z];
  const flat = Math.hypot(dx, dy) || 1e-3;
  return { x: dx / flat, y: dy / flat, z: dz / Math.hypot(flat, dz) };
}
/**
 * 从 from 到 to 的一截袖管：一圈圈的布，斜着看是椭圆，侧着看是一条线，前后两圈的两头连起来。
 * round 时第一圈画成整个圆，是圆圆的肩头。
 */
function tube(knots: readonly Knot[], from: number, to: number, round = false, roundEnd = false): Path2D {
  const p = new Path2D();
  let last: [Point, Point] | null = null;
  for (let i = from; i <= to; i += 1) {
    const { x, y, r } = knots[i]!;
    const d = axis(knots, i);
    // 侧着看也留一点弧度，鼓起来的地方才是圆的
    const thick = (round && i === from) || (roundEnd && i === to) ? r : r * Math.max(i === to ? 0.1 : 0.3, Math.abs(d.z));
    const a = Math.atan2(d.y, d.x);
    p.moveTo(x + thick * Math.cos(a), y + thick * Math.sin(a));
    p.ellipse(x, y, thick, r, a, 0, Math.PI * 2);
    const now: [Point, Point] = [[x - d.y * r, y + d.x * r], [x + d.y * r, y - d.x * r]];
    if (last) {
      // 相邻截面在弯肘内侧可能交叉。分成同绕向三角形，避免负面积留下细小的描边孔。
      const connect = ([x0, y0]: Point, [x1, y1]: Point, [x2, y2]: Point) => {
        p.moveTo(x0, y0);
        if ((x1 - x0) * (y2 - y0) >= (y1 - y0) * (x2 - x0)) {
          p.lineTo(x1, y1);
          p.lineTo(x2, y2);
        } else {
          p.lineTo(x2, y2);
          p.lineTo(x1, y1);
        }
        p.closePath();
      };
      connect(last[0], now[0], now[1]);
      connect(last[0], now[1], last[1]);
    }
    last = now;
  }
  return p;
}

type Ctx = CanvasRenderingContext2D;
type Tint = (color: string) => string;
/** 一截袖管的中心和大小，渐变照着它铺。 */
interface Box {
  x: number;
  y: number;
  r: number;
}
function boxOf(knots: readonly Knot[], from: number, to: number): Box {
  let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const { x, y, r } of knots.slice(from, to + 1)) [x0, y0, x1, y1] = [Math.min(x0, x - r), Math.min(y0, y - r), Math.max(x1, x + r), Math.max(y1, y + r)];
  return { x: (x0 + x1) / 2, y: (y0 + y1) / 2, r: Math.hypot(x1 - x0, y1 - y0) / 2 };
}
/** 上色：光从上面来。朝上的边提亮一道，底下和靠袖口的一头是柔和的暗面。down 是袖管伸出去的方向。 */
function paint(c: Ctx, shape: Path2D, cloth: Cloth, { x, y, r }: Box, rim: number, down: Point, t: Tint, lit = true): void {
  const alpha = c.globalAlpha;
  c.save();
  c.clip(shape);
  c.fillStyle = t(lit ? cloth.light : cloth.fill);
  c.fill(shape);
  c.save();
  c.translate(rim * 0.12, rim * 0.8);
  c.clip(shape);
  c.translate(-rim * 0.12, -rim * 0.8);
  c.fillStyle = t(cloth.shade);
  c.fill(shape);
  // 亮面一层层往光那边错开，露出来的就是暗面，边是软的
  const n = Math.hypot(down[0] + 0.5, down[1] + 0.9) || 1;
  const [ux, uy] = [(down[0] + 0.5) / n, (down[1] + 0.9) / n];
  c.fillStyle = t(cloth.fill);
  for (const [step, strength] of [[1.1, 0.4], [1.9, 0.5], [2.7, 1]] as const) {
    c.save();
    c.translate(-ux * rim * step, -uy * rim * step);
    c.globalAlpha = alpha * strength;
    c.fill(shape);
    c.restore();
  }
  c.restore();
  const g = c.createLinearGradient(x - down[0] * r * 0.1, y - down[1] * r * 0.1, x + down[0] * r, y + down[1] * r);
  g.addColorStop(0, `${t(cloth.shade)}00`);
  g.addColorStop(1, t(cloth.shade));
  c.fillStyle = g;
  c.globalAlpha = alpha * 0.38;
  c.fill(shape);
  c.restore();
}

/** 两侧沿手臂的法向取点，肩、腕用椭圆合拢。向镜头折得很深时保留截面的厚度。 */
function contour(knots: readonly Knot[], from: number, to: number, shoulder: boolean, wrist: boolean): Path2D {
  const edges: [Point[], Point[]] = [[], []];
  const p = new Path2D();
  const cap = (i: number, round: boolean, start: number) => {
    const { x, y, r } = knots[i]!;
    const d = axis(knots, i);
    p.ellipse(x, y, r * (round ? 1 : Math.max(0.1, Math.abs(d.z))), r, Math.atan2(d.y, d.x), start, start + Math.PI);
  };
  let previous;
  for (let i = from; i <= to; i += 1) {
    const { x, y, r } = knots[i]!;
    const d = axis(knots, i);
    if (previous) {
      const left = knots[i - 1]!;
      const step = Math.hypot(x - left.x, y - left.y);
      const turn = Math.hypot(d.x - previous.x, d.y - previous.y);
      if (turn * Math.max(r, left.r) > step || Math.abs(d.z) > 0.976) {
        return tube(knots, from, to, shoulder, wrist);
      }
    }
    previous = d;
    edges[0].push([x + d.y * r, y - d.x * r]);
    edges[1].push([x - d.y * r, y + d.x * r]);
  }
  const side = (edge: Point[]) => {
    for (let i = 1; i + 1 < edge.length; i += 1) {
      const [x, y] = edge[i]!, [u, v] = edge[i + 1]!;
      p.quadraticCurveTo(x, y, (x + u) / 2, (y + v) / 2);
    }
    p.lineTo(...edge.at(-1)!);
  };
  p.moveTo(...edges[0][0]!);
  side(edges[0]);
  cap(to, wrist, -Math.PI / 2);
  side(edges[1].reverse());
  cap(from, shoulder, Math.PI / 2);
  p.closePath();
  return p;
}

/** 连续包住上臂和小臂的色层。亮面沿轮廓内收，手腕处与掌心同色。 */
function shadeArm(c: Ctx, cloth: Cloth, shape: Path2D, knots: Knot[], from: number, to: number, round: boolean, skin: boolean, t: Tint): void {
  const alpha = c.globalAlpha;
  c.save();
  c.fillStyle = t(cloth.shade);
  c.fill(shape);
  c.clip(shape);
  c.fillStyle = t(cloth.fill);
  // 各截面的半径各自缩放，屈肘时内侧的色层也能连续地转过弯。
  for (const [fall, opacity] of [[0.03, 0.27], [0.09, 0.34], [0.17, 0.44], [0.28, 0.56], [0.43, 0.76]] as const) {
    const inner = knots.map(({ x, y, z, r }, i) => {
      const inset = r * fall * (skin ? ease(0, 3.5, to - i) : 1);
      return { x: x - inset * 0.18, y: y - inset * 0.43, z, r: r - inset };
    });
    c.globalAlpha = alpha * opacity;
    c.fill(contour(inner, from, to, round, skin));
  }
  const glow = (x: number, y: number, r: number, color: string, strength: number) => {
    const g = c.createRadialGradient(x, y, 0, x, y, r);
    g.addColorStop(0, t(color));
    g.addColorStop(1, `${t(color)}00`);
    c.globalAlpha = alpha * strength;
    c.fillStyle = g;
    c.fillRect(x - r, y - r, 2 * r, 2 * r);
  };
  const a = knots[from]!;
  if (round) glow(a.x - a.r * 0.25, a.y - a.r * 0.34, 2.4 * a.r, cloth.light, 0.4);
  // 屈肘时，肘弯的暗面落在两段手臂之间。
  const mid = Math.round(STEPS / 2);
  if (from < mid && mid < to) {
    const b = knots[mid]!, d = knots[to]!;
    const dx = (a.x + d.x) / 2 - b.x, dy = (a.y + d.y) / 2 - b.y;
    const amount = Math.hypot(dx, dy) / b.r;
    if (amount > 0.4) glow(b.x + dx / amount, b.y + dy / amount, b.r * 1.75, cloth.shade, 0.35 * ease(0.4, 2.2, amount));
  }
  c.restore();
}

/** 肩到袖口共用上臂轴线，弯肘时袖边沿上臂收拢。 */
function shortSleeve(c: Ctx, sleeve: Sleeve, arm: Arm, side: -1 | 1, joined: boolean, t: Tint, skin?: Path2D): void {
  const { long, width, cloth, bare, band } = sleeve;
  const { knots, dir } = arm;
  if (!bare || !band) return;
  const start = knots[0]!, end = knots[8]!;
  const dx = end.x - start.x, dy = end.y - start.y;
  const length = Math.max(long * 0.3, Math.hypot(dx, dy) * STEPS / 8);
  const shoulder = long * bare.r, trim = long * band.r;
  const d = axis(knots, 5);
  const curl = trim * clamp(side * 0.08 + d.z * 0.54, -0.14, 0.35);
  const flex = ease(0.12, 1.2, 1 - d.x * dir[0] - d.y * dir[1]);
  const extent = band.at + band.wide;
  const pull = flex * Math.max(0, extent - 0.35);
  const y0 = length * (band.at - 0.78 * pull), y1 = length * (extent - pull);
  // 近侧肩头的外轮廓在衣身下方，衣身前只留逐渐显出的腋下线。
  c.save();
  if (skin) {
    c.save();
    c.clip(skin);
    c.translate(start.x, start.y);
    c.rotate(Math.atan2(dy, dx) - Math.PI / 2);
    const shadow = c.createLinearGradient(0, y1 - Math.max(0, curl), 0, y1 + trim * 0.65);
    shadow.addColorStop(0, t(cloth.shade));
    shadow.addColorStop(1, `${t(cloth.shade)}00`);
    c.globalAlpha *= 0.7;
    c.fillStyle = shadow;
    c.fillRect(-trim, y0 - trim, 2 * trim, y1 - y0 + 2 * trim);
    c.restore();
  }
  c.translate(start.x, start.y);
  c.rotate(Math.atan2(dy, dx) - Math.PI / 2);
  const fabric = (path: Path2D, material: Cloth, broad: number, merge = false) => {
    const edge = c.createLinearGradient(-broad, 0, broad, 0);
    edge.addColorStop(0, t(material.shade));
    edge.addColorStop(0.23, t(material.fill));
    edge.addColorStop(0.68, t(material.fill));
    edge.addColorStop(1, t(material.shade));
    if (merge && joined && skin) {
      const line = c.createLinearGradient(0, 0, 0, y0);
      line.addColorStop(0, `${t(material.line)}00`);
      line.addColorStop(1, t(material.line));
      c.strokeStyle = line;
    } else c.strokeStyle = t(material.line);
    c.lineWidth = 2 * width;
    c.stroke(path);
    c.fillStyle = edge;
    c.fill(path);
  };
  const shoulderPath = new Path2D();
  const join = y0 + (y1 - y0) * 0.42;
  shoulderPath.arc(0, 0, shoulder, Math.PI, 2 * Math.PI);
  shoulderPath.quadraticCurveTo(shoulder * 0.98, join / 2, trim * 0.94, join);
  shoulderPath.quadraticCurveTo(0, join - 2 * curl, -trim * 0.94, join);
  shoulderPath.quadraticCurveTo(-shoulder * 0.98, join / 2, -shoulder, 0);
  shoulderPath.closePath();
  fabric(shoulderPath, bare.cloth, Math.max(shoulder, trim * 0.94), true);
  const rim = new Path2D();
  rim.moveTo(-trim * 0.98, y0);
  rim.quadraticCurveTo(0, y0 - 2 * curl, trim * 0.98, y0);
  rim.lineTo(trim, y1);
  rim.quadraticCurveTo(0, y1 - 2 * curl, -trim, y1);
  rim.closePath();
  fabric(rim, band.cloth, trim);
  if (band.stripe) {
    const y = mix(y0, y1, 0.52);
    c.clip(rim);
    c.beginPath();
    c.moveTo(-trim, y);
    c.quadraticCurveTo(0, y - 2 * curl, trim, y);
    c.strokeStyle = t(band.stripe.color);
    c.lineWidth = Math.min((y1 - y0) * 0.65, long * band.stripe.width);
    c.stroke();
  }
  c.restore();
}

/** 袖管表面上的一点：s 是第几个节点（可以是小数），turn 是绕着袖管转的角度，0 正对着看的人。curl 让绕着袖子的一圈多弯一点。 */
function surface(knots: readonly Knot[], s: number, turn: number, curl = 0): { x: number; y: number; front: number } {
  const i = clamp(Math.floor(s), 0, STEPS - 1);
  const k = s - i;
  const [a, b] = [knots[i]!, knots[i + 1]!];
  const [x, y, r] = [mix(a.x, b.x, k), mix(a.y, b.y, k), mix(a.r, b.r, k)];
  const d = axis(knots, Math.round(s));
  // 袖管朝镜头来，绕着它的一圈就看成椭圆，正面那条线往肩膀那边收
  const lift = clamp(d.z + curl, -0.9, 0.9) * Math.cos(turn) * r;
  return { x: x - d.y * Math.sin(turn) * r - d.x * lift, y: y + d.x * Math.sin(turn) * r - d.y * lift, front: Math.cos(turn) };
}
/** 从 a 到 b 收尖的一笔。 */
function stroke(c: Ctx, points: readonly Point[], wide: number): void {
  const n = points.length - 1;
  c.beginPath();
  const side = (i: number, s: number) => {
    const [p, q] = [points[Math.max(0, i - 1)]!, points[Math.min(n, i + 1)]!];
    const [dx, dy] = [q[0] - p[0], q[1] - p[1]];
    const k = ((wide / 2) * (1 - i / n) * s) / (Math.hypot(dx, dy) || 1);
    c.lineTo(points[i]![0] - dy * k, points[i]![1] + dx * k);
  };
  for (let i = 0; i <= n; i += 1) side(i, 1);
  for (let i = n; i >= 0; i -= 1) side(i, -1);
  c.closePath();
  c.fill();
}

/** 花边的一瓣瓣：瓣是圆的，瓣和瓣之间是尖的凹口。宽窄不匀才像布。 */
const warp = (turn: number) => turn + 0.2 * Math.sin(turn * 2 + 0.6) + 0.11 * Math.sin(turn * 3 + 2);
const petal = (hem: Hem, turn: number) => (hem.waves ? (Math.abs(Math.sin((warp(turn) * hem.waves) / 2 + 0.5)) ** 0.85 - 0.6) * (1.5 + 0.35 * Math.sin(turn * 5 + 1)) : 0);
/** 袖口那一圈。 */
interface Ring {
  /** 收口、开口上的点；turn 从 0 到 2π，正弦为正的半圈靠近镜头。 */
  at: (end: 0 | 1, turn: number) => Point;
  /** 从哪到哪看得见外面：正弦大于它。 */
  seen: number;
}
function ring(arm: Arm, long: number, hem: Hem): Ring {
  const [dx, dy, dz] = arm.dir;
  const m = Math.max(0.05, Math.hypot(dx, dy));
  const a: V3 = [-dy / m, dx / m, 0];
  const b: V3 = [(-dx * dz) / m, (-dy * dz) / m, m];
  const size = long * arm.near;
  const root = rootOf(hem) - arm.recess;
  return {
    at: (end, turn) => {
      const [sin, cos] = [Math.sin(turn), Math.cos(turn)];
      const wave = end ? petal(hem, turn) * hem.deep : 0;
      const r = hem.r[end] * (1 + wave * 0.42) * size;
      const along = (root + (end ? hem.long * (1 + wave) : 0)) * size;
      return [arm.x + (a[0] * cos + b[0] * sin) * r + dx * along, arm.y + (a[1] * cos + b[1] * sin) * r + dy * along];
    },
    seen: (((hem.r[1] - hem.r[0]) / hem.long) * dz) / m,
  };
}
const ringPath = (r: Ring, end: 0 | 1, from = 0, to = Math.PI * 2, steps = 90): Point[] => Array.from({ length: steps + 1 }, (_, i) => r.at(end, from + ((to - from) * i) / steps));
/** 把点连起来；round 时在相邻两点中间拐弯，边是圆的。 */
const trace = (c: Ctx, points: readonly Point[], round = false) => {
  c.beginPath();
  const n = points.length;
  if (!round) for (const [x, y] of points) c.lineTo(x, y);
  else
    for (let i = 0; i < n; i += 1) {
      const [[x, y], [u, v]] = [points[i]!, points[(i + 1) % n]!];
      if (!i) c.moveTo((points[n - 1]![0] + x) / 2, (points[n - 1]![1] + y) / 2);
      c.quadraticCurveTo(x, y, (x + u) / 2, (y + v) / 2);
    }
  c.closePath();
};

interface PalmRoot {
  angle: number;
  radius: number;
  skin: { fill: string; shade: string; line: string; width: number };
  fan?: () => void;
  overLip: boolean;
  compact?: boolean;
  underCape?: boolean;
  coveredShoulder?: boolean;
}

/** 夹牌时指腹在牌前，腕骨和小臂仍挡住贴近身体的牌角。此时原点已在手腕。 */
export function behindForearm(c: Ctx, arm: Arm, radius: number): void {
  const { x, y, knots } = arm;
  const mask = (px: number, py: number, r: number) => {
    const outside = new Path2D();
    outside.rect(-512, -512, 1024, 1024);
    outside.moveTo(px + r, py);
    outside.arc(px, py, r, 0, 2 * Math.PI);
    c.clip(outside, 'evenodd');
  };
  mask(0, 0, radius);
  for (let i = STEPS; i >= STEPS / 2; i--) {
    const p = knots[i]!;
    const dx = p.x - x, dy = p.y - y;
    if (Math.abs(dx) > 160 || Math.abs(dy) > 160) break;
    mask(dx, dy, Math.min(p.r, Math.hypot(dx, dy) + 0.6 * radius));
  }
}

/** 袖口向着镜头时，掌根后面能看见向袖中收回的一段手腕。
 * 腕根沿掌轴开口；藏在袖中的一端略宽，逐渐转到小臂的方向。
 */
function insideWrist(c: Ctx, arm: Arm, long: number, cuff: Hem, root: PalmRoot, t: Tint): void {
  if (arm.dir[2] < 0.015 && arm.recess < 0.001) return;
  const { radius: r, angle, skin } = root;
  const depth = cuff.r[1] * long * arm.near;
  const exposed = arm.recess * long * arm.near * Math.hypot(arm.dir[0], arm.dir[1]);
  const span = depth * 1.55 + Math.abs(rootOf(cuff)) * long + exposed;
  const bend = Math.sin(angle - arm.turn) * Math.min(r, depth * 0.48);
  c.save();
  trace(c, ringPath(ring(arm, long, cuff), 1), true);
  c.translate(arm.x, arm.y);
  c.rotate(arm.turn);
  if (exposed > 0.01) c.rect(-exposed, -1.8 * r, exposed + 2 * r, 3.6 * r);
  c.clip();
  c.rotate(angle - arm.turn);
  const flesh = new Path2D();
  flesh.moveTo(1.75, -r);
  flesh.bezierCurveTo(-r, -r, -span * 0.7, bend - r * 1.07, -span, bend - r * 1.2);
  flesh.lineTo(-span, bend + r * 1.2);
  flesh.bezierCurveTo(-span * 0.7, bend + r * 1.07, -r, r, 1.75, r);
  c.strokeStyle = t(skin.line);
  c.lineWidth = 2 * skin.width;
  c.lineCap = 'butt';
  c.stroke(flesh);
  const side = c.createLinearGradient(0, -r, 0, r);
  side.addColorStop(0, t(skin.shade));
  side.addColorStop(0.26, t(skin.fill));
  side.addColorStop(0.74, t(skin.fill));
  side.addColorStop(1, t(skin.shade));
  c.fillStyle = side;
  c.fill(flesh);
  const shadow = c.createLinearGradient(1, 0, -exposed - depth * Math.max(0.3, arm.dir[2]), 0);
  shadow.addColorStop(0, `${t(skin.shade)}00`);
  shadow.addColorStop(0.78, t(skin.shade));
  shadow.addColorStop(1, t(crease({ ...cuff.cloth, shade: skin.shade })));
  c.fillStyle = shadow;
  c.fill(flesh);
  // 掌根处与手稿使用相同的肤色，阴影沿腕面向袖内渐深。
  const join = c.createLinearGradient(-6, 0, 0, 0);
  join.addColorStop(0, `${t(skin.fill)}00`);
  join.addColorStop(1, t(skin.fill));
  c.fillStyle = join;
  c.fill(flesh);
  c.restore();
}

/** 褶子的颜色：暗面再深一点。 */
const mixed = new Map<string, string>();
function crease({ shade, line }: Cloth): string {
  const key = shade + line;
  let color = mixed.get(key);
  if (!color) {
    const at = (hex: string, i: number) => parseInt(hex.slice(1 + i * 2, 3 + i * 2), 16);
    color = `#${[0, 1, 2].map((i) => Math.round(mix(at(shade, i), at(line, i), 0.42)).toString(16).padStart(2, '0')).join('')}`;
    mixed.set(key, color);
  }
  return color;
}

/**
 * 画一条胳膊。side 是身子的哪一侧，-1 画面左。part 分几次画：
 *   root 近处的肩膀，垫在身子后面，露出来的才是轮廓；body 画完以后再画别的部分，接着肩膀的地方就没有线了。
 *   upper 是肩膀到胳膊肘，压在头发底下；fore 是小臂、袖口和手，可以盖到脸和头发上面；all 是 upper 加 fore。
 * joined 说明肩膀已经画过了。hand 由外面来画，这里只管它该在袖口前面还是后面。
 */
export function drawArm(c: Ctx, sleeve: Sleeve, arm: Arm, side: -1 | 1, part: 'root' | 'all' | 'upper' | 'fore', joined: boolean, hand: () => void, t: Tint = (v) => v, frontHand = false, palm?: PalmRoot): void {
  const { knots, dir, end } = arm;
  const { long, cloth, cuff, width, bare, band } = sleeve;
  /** 胳膊的几成处是第几个节点。 */
  const step = (at: number) => clamp(at / end) * STEPS;
  // 短袖的肤色从饰边内侧开始，两种颜色在饰边下衔接。
  const seam = band && !cuff ? Math.ceil(step(band.at + band.wide * 0.4)) : Math.round(step(band?.at ?? bare?.to ?? 0));
  const first = bare ? Math.max(1, seam) : 0;
  const elbow = Math.max(first, Math.round(step(0.44)));
  /** 小臂朝镜头伸过来：袖子鼓起的那一头单独成形，投影落在上臂上。 */
  const bold = ease(0.3, 0.66, dir[2]);
  /** 手朝后伸，从袖口后面出来；再往后，连袖口都被袖子挡住。 */
  const behind = !frontHand && dir[2] < -0.05;
  const away = !frontHand && dir[2] < -0.5;
  c.lineJoin = c.lineCap = 'round';

  const rim = long * 0.045;
  const down: Point = [dir[0], dir[1]];
  const outlined = (shape: Path2D, look: Cloth, box: Box, along: Point = down) => {
    c.strokeStyle = t(look.line);
    c.lineWidth = width * 2;
    c.stroke(shape);
    paint(c, shape, look, box, rim, along, t);
  };
  /** 上臂的独立色块。 */
  const naked = () => {
    const thin = knots.map((k) => ({ ...k, r: bare!.r * long }));
    const shape = tube(thin, 0, Math.min(STEPS, first + (band && !cuff ? 0 : 1)), true);
    const box = boxOf(thin, 0, first);
    if (part !== 'root' && joined && !cuff) merged(shape, box, bare!.cloth, thin[0]!.r);
    else outlined(shape, bare!.cloth, box);
  };
  /** 肩膀接着身子：离肩膀越近线越细，到肩头就没了，亮边也不要。 */
  const merged = (shape: Path2D, box: Box, fabric = cloth, r = knots[0]!.r) => {
    const { x, y } = knots[0]!;
    const beyond = (far: number, draw: () => void) => {
      const out = new Path2D();
      out.rect(x - 9999, y - 9999, 19998, 19998);
      out.arc(x, y, r * far + width, 0, Math.PI * 2);
      c.save();
      c.clip(out, 'evenodd');
      draw();
      c.restore();
    };
    c.strokeStyle = t(fabric.line);
    for (const [far, wide] of [[1.12, 0.35], [1.5, 0.6], [1.9, 0.82], [2.3, 1]] as const)
      beyond(far, () => {
        c.lineWidth = width * 2 * wide;
        c.stroke(shape);
      });
    paint(c, shape, fabric, box, rim, down, t, false);
    beyond(1.25, () => paint(c, shape, fabric, box, rim, down, t));
  };
  /** 肩头由衣身和手臂共同描边。前臂绕到身前时，仍沿整条手臂取明暗。 */
  const natural = () => {
    const draw = (list: Knot[], from: number, to: number, fabric: Cloth, flesh: boolean) => {
      const root = list[from]!;
      const shape = contour(list, from, to, from === 0, flesh);
      if (joined && !from && part !== 'root') {
        const g = c.createRadialGradient(root.x, root.y, root.r, root.x, root.y, 2.12 * root.r);
        g.addColorStop(0, `${t(fabric.line)}00`);
        g.addColorStop(1, t(fabric.line));
        c.strokeStyle = g;
      } else c.strokeStyle = t(fabric.line);
      c.lineWidth = 2 * width;
      c.stroke(shape);
      shadeArm(c, fabric, shape, list, from, to, from === 0, flesh, t);
      return shape;
    };
    if (part === 'root') {
      if (bare) shortSleeve(c, sleeve, arm, side, joined, t);
      else draw(knots, 0, elbow, cloth, false);
      return;
    }
    // 披肩前缘须压住下落的手臂，掌心仍由腕部层单独绘制。
    if (part === 'fore' && palm?.coveredShoulder && !palm.underCape && dir[1] >= 0) return;
    const upper = axis(knots, 5);
    const across = upper.x * dir[0] + upper.y * dir[1] < -0.08;
    if (part === 'fore' && !cuff && !palm?.underCape && across) {
      // 前臂回折到上臂前方时只描肘腕段，避免把上臂边线截进皮肤。
      const front = knots.slice(Math.floor(STEPS / 2));
      const shape = contour(front, 0, front.length - 1, true, true);
      const { x, y, r } = front[0]!;
      const dx = knots[0]!.x - x, dy = knots[0]!.y - y;
      const reach = r / Math.max(r, Math.hypot(dx, dy));
      const ax = x + dx * reach, ay = y + dy * reach;
      const join = c.createRadialGradient(ax, ay, 0.42 * r, ax, ay, 1.22 * r);
      join.addColorStop(0, t(cloth.line) + '00');
      join.addColorStop(1, t(cloth.line));
      c.strokeStyle = join;
      c.lineWidth = 2 * width;
      c.stroke(shape);
      shadeArm(c, cloth, shape, front, 0, front.length - 1, false, true, t);
      return;
    }
    c.save();
    if (part === 'fore') {
      const edge = band ? step(band.at + band.wide) : palm?.underCape ? step(0.68) : 0;
      const cover = knots.map((k) => ({ ...k, r: k.r + width * 1.5 }));
      c.clip(tube(cover, Math.max(elbow, Math.ceil(edge)), STEPS, true, !cuff));
    }
    const start = bare && band ? Math.max(1, Math.floor(step(band.at * 0.56))) : first;
    const whole = draw(knots, start, STEPS, cloth, !cuff);
    if (cuff) details(whole);
    if (bare) {
      // 手向外伸时，前臂的补绘仍藏在短袖下缘。只有回折到袖子前方时才盖住饰边。
      if (part !== 'fore' || !across) shortSleeve(c, sleeve, arm, side, joined, t, whole);
    }
    c.restore();
  };
  if (part === 'root') {
    if (sleeve.natural) return natural();
    if (bare) naked();
    else outlined(tube(knots, 0, elbow, true), cloth, boxOf(knots, 0, STEPS));
    return;
  }
  const sleeves = () => {
    if (sleeve.natural) return natural();
    const [whole, upper, front] = [tube(knots, first, STEPS, !bare), tube(knots, first, elbow, !bare), tube(knots, elbow, STEPS)];
    const box = boxOf(knots, first, STEPS);
    if (part !== 'fore') {
      if (bare && (!joined || !cuff || (side < 0 && part === 'upper'))) naked();
      if (joined && !bare) merged(whole, box);
      else outlined(whole, cloth, box);
    } else {
      // 小臂单独盖在最上面：和上臂接着的地方不留线
      c.strokeStyle = t(cloth.line);
      c.lineWidth = width * 2;
      c.stroke(front);
      c.save();
      c.clip(upper);
      c.strokeStyle = t(cloth.fill);
      c.lineWidth = width * 2.2;
      c.stroke(front);
      c.restore();
      c.save();
      c.clip(front);
      paint(c, whole, cloth, box, rim, down, t);
      c.restore();
    }
    if (bold > 0.02) {
      const alpha = c.globalAlpha;
      // 鼓起来的袖头在上臂投下一圈柔和的影子
      c.save();
      c.clip(upper);
      c.strokeStyle = t(cloth.shade);
      for (const [wide, strength] of [[0.3, 0.28], [0.19, 0.4], [0.08, 0.6]] as const) {
        c.globalAlpha = alpha * bold * strength;
        c.lineWidth = long * wide;
        c.stroke(front);
      }
      c.restore();
      if (part !== 'upper') {
        c.globalAlpha = alpha * bold;
        paint(c, front, cloth, boxOf(knots, elbow, STEPS), rim * 1.1, down, t);
        c.globalAlpha = alpha;
      }
    }
    if (part !== 'upper') details(whole);
  };
  const details = (whole: Path2D) => {
    c.save();
    c.clip(whole);
    const alpha = c.globalAlpha;
    /** 顺着袖管的一道褶：从 at 走 far 那么远，越走越细。 */
    const fold = (at: number, far: number, turn: number, wide: number) => {
      const line = [0, 0.3, 0.65, 1].map((k) => {
        const { x, y } = surface(knots, clamp((at + far * k) / end) * STEPS, turn * (1 + (far < 0 ? 0.16 : -0.1) * k) + 0.1 * Math.sin(k * 3 + at * 9));
        return [x, y] as Point;
      });
      stroke(c, line, wide * long);
    };
    // 软软的宽褶打底，细线压在上面：靠袖口的一头收拢，靠臂环的一头撑开
    const n = sleeve.folds;
    for (let i = 0; i < n; i += 1) {
      const turn = ((i + 0.5) / n - 0.5) * 2.3 + 0.12 * Math.sin(i * 5);
      const far = 0.13 + 0.07 * Math.abs(Math.sin(i * 2.3 + 0.8));
      c.fillStyle = t(cloth.shade);
      c.globalAlpha = alpha * 0.6;
      fold(end, -far * 1.25, turn + 0.1, 0.085);
      c.fillStyle = t(crease(cloth));
      c.globalAlpha = alpha * 0.5;
      fold(end, -far, turn, 0.016);
    }
    if (n && band) {
      const from = band.at + band.wide;
      for (const [turn, far] of [[-0.75, 0.1], [0.05, 0.14], [0.8, 0.09]] as const) {
        c.fillStyle = t(cloth.shade);
        c.globalAlpha = alpha * 0.5;
        fold(from, far * 1.5, turn + 0.08, 0.06);
        c.fillStyle = t(crease(cloth));
        c.globalAlpha = alpha * 0.42;
        fold(from, far, turn, 0.014);
      }
    }
    c.globalAlpha = alpha;
    if (sleeve.stripes) {
      c.strokeStyle = t(sleeve.stripes.color);
      c.lineWidth = long * sleeve.stripes.width;
      // 深屈肘时前臂挡住上臂，只沿各自可见的一段画饰带。
      const up = axis(knots, 4), low = axis(knots, STEPS - 2);
      const folded = ease(0.1, 0.85, -up.x * low.x - up.y * low.y);
      const start = part === 'fore' ? Math.round(mix(first, step(0.58), folded)) : first;
      const stop = part === 'upper' ? Math.round(mix(STEPS, step(0.42), folded)) : STEPS;
      for (const turn of sleeve.stripes.turns) {
        c.beginPath();
        for (let i = start; i <= stop; i += 1) {
          const { x, y } = surface(knots, i, (-side * turn * Math.PI) / 180);
          c.lineTo(x, y);
        }
        c.stroke();
      }
    }
    if (sleeve.stars) {
      c.strokeStyle = t(sleeve.stars.color);
      for (const [at, turn, size] of sleeve.stars.at) {
        const { x, y, front } = surface(knots, step(at), (turn * Math.PI) / 180);
        if (front < 0.2) continue;
        const a = arm.turn + 0.5;
        c.lineWidth = long * 0.017;
        c.beginPath();
        for (const b of [a, a + Math.PI / 2]) {
          c.moveTo(x - Math.cos(b) * size * long, y - Math.sin(b) * size * long);
          c.lineTo(x + Math.cos(b) * size * long, y + Math.sin(b) * size * long);
        }
        c.stroke();
      }
    }
    c.restore();
  };
  const bands = () => {
    if (!band || part === 'fore' || (sleeve.natural && bare)) return;
    const [i, j] = [step(band.at), step(band.at + band.wide)];
    const fat = knots.map((k) => ({ ...k, r: band.r * long }));
    const curl = side > 0 ? 0.34 : -0.12;
    const edge = (s: number, more = 0) => Array.from({ length: 17 }, (_, n) => {
      const { x, y } = surface(fat, s, (n / 16 - 0.5) * Math.PI, curl + more);
      return [x, y] as Point;
    });
    const loop = new Path2D();
    for (const [x, y] of [...edge(i, 0.1), ...edge(j).reverse()]) loop.lineTo(x, y);
    loop.closePath();
    outlined(loop, band.cloth, boxOf(fat, Math.floor(i), Math.ceil(j)));
    if (band.stripe) {
      c.save();
      c.clip(loop);
      c.strokeStyle = t(band.stripe.color);
      c.lineWidth = band.stripe.width * long;
      c.beginPath();
      for (const [x, y] of edge(mix(i, j, 0.58), 0.05)) c.lineTo(x, y);
      c.stroke();
      c.restore();
    }
    if (band.bloom) {
      const { color, line, r } = band.bloom;
      // 朝外的那一侧：离身子远的那条边
      const at = (turn: number) => surface(fat, mix(i, j, 0.62), turn, curl);
      const [a, b] = [at(1.05), at(-1.05)];
      const out = (a.x - knots[0]!.x) * side + (knots[0]!.y - a.y) > (b.x - knots[0]!.x) * side + (knots[0]!.y - b.y) ? a : b;
      const size = r * long;
      const lean = Math.atan2(out.y - knots[0]!.y, out.x - knots[0]!.x);
      const petals = [...Array.from({ length: 5 }, (_, n) => [Math.cos(lean + (n * Math.PI * 2) / 5) * 1.12, Math.sin(lean + (n * Math.PI * 2) / 5) * 1.12, 1] as const), [0, 0, 0.62] as const];
      for (const pass of [0, 1] as const)
        for (const [dx, dy, k] of petals) {
          c.beginPath();
          c.arc(out.x + dx * size, out.y + dy * size, size * k * 0.82, 0, Math.PI * 2);
          c.strokeStyle = t(line);
          c.lineWidth = width * (pass ? 0.9 : 2);
          if (!pass || k > 0.8) c.stroke();
          c.fillStyle = t(color);
          if (pass) c.fill();
        }
    }
  };
  const cuffs = () => {
    if (part === 'upper') return;
    if (!cuff) return hand();
    // 朝前摊掌或握拳时袖口随腕抬起，开口在掌根处收成窄椭圆。
    const wrist = sleeve.frill ?? cuff;
    const opening: Arm = palm?.compact ? {
      ...arm,
      dir: [Math.cos(arm.turn) * 0.989, Math.sin(arm.turn) * 0.989, 0.148],
      recess: Math.max(0, rootOf(wrist) + wrist.long - 0.148 * wrist.r[1] - 0.022),
    } : arm;
    const outline = (look: Cloth) => {
      c.strokeStyle = t(look.line);
      c.lineWidth = width * 2;
      c.stroke();
    };
    // 靠里的那半圈；朝着镜头时，往袖口里越深越暗
    const inside = (hem: Hem) => {
      const look = hem.cloth;
      trace(c, ringPath(ring(opening, long, hem), 1), true);
      outline(look);
      const size = long * arm.near;
      const deep = c.createRadialGradient(arm.x, arm.y, hem.r[0] * size * 0.62, arm.x, arm.y, hem.r[1] * size * 1.05);
      const open = sleeve.natural && hem.whole;
      deep.addColorStop(0, t(open ? look.line : crease(look)));
      deep.addColorStop(open ? 0.62 : 0.3, t(look.shade));
      deep.addColorStop(1, t(!hem.whole && dir[2] > 0.45 ? look.fill : look.shade));
      c.fillStyle = deep;
      c.fill();
    };
    /** 朝外、看得见的那一面。 */
    const outside = (hem: Hem) => {
      const look = hem.cloth;
      const r = ring(opening, long, hem);
      if (r.seen >= 0.96) return;
      const alpha = c.globalAlpha;
      const from = Math.asin(clamp(r.seen, -0.9, 0.96));
      const [lip, root] = [ringPath(r, 1, from, Math.PI - from), ringPath(r, 0, from, Math.PI - from).reverse()];
      const loop = new Path2D();
      for (const [x, y] of [...lip, ...root]) loop.lineTo(x, y);
      loop.closePath();
      if (hem.whole) {
        // 和袖子连着：只描两边和开口
        c.beginPath();
        c.moveTo(...root.at(-1)!);
        for (const [x, y] of lip) c.lineTo(x, y);
        c.lineTo(...root[0]!);
        outline(look);
        paint(c, loop, look, boxOf(knots, 0, STEPS), rim, down, t, false);
      } else {
        c.strokeStyle = t(look.line);
        c.lineWidth = width * 2;
        c.stroke(loop);
        c.fillStyle = t(look.fill);
        c.fill(loop);
      }
      c.save();
      c.clip(loop);
      const between = (turn: number, k: number): Point => {
        const [a, b] = [r.at(0, turn), r.at(1, turn)];
        return [mix(a[0], b[0], k), mix(a[1], b[1], k)];
      };
      if (hem.ribs) {
        c.strokeStyle = t(look.line);
        c.globalAlpha = alpha * 0.8;
        c.lineWidth = width * 0.6;
        c.beginPath();
        for (let i = 0; i < hem.ribs; i += 1) {
          const turn = ((i + 0.5) / hem.ribs) * Math.PI;
          c.moveTo(...between(turn, 0.06));
          c.lineTo(...between(turn, 0.94));
        }
        c.stroke();
      } else if (hem.waves) {
        // 收口处攒在一起，暗一点；每个凹口往里折一道
        c.fillStyle = t(look.shade);
        for (const [k, strength] of [[0.5, 0.28], [0.34, 0.4], [0.18, 0.55]] as const) {
          c.globalAlpha = alpha * strength;
          c.beginPath();
          for (let i = 0; i <= 24; i += 1) c.lineTo(...between(from + ((Math.PI - from * 2) * i) / 24, 0));
          for (let i = 24; i >= 0; i -= 1) c.lineTo(...between(from + ((Math.PI - from * 2) * i) / 24, k * (0.8 + 0.35 * Math.sin(i * 1.7))));
          c.fill();
        }
        for (let i = 0; i <= 120; i += 1) {
          const turn = from + ((Math.PI - from * 2) * i) / 120;
          const at = (warp(turn) * hem.waves) / 2 + 0.5;
          const next = (warp(turn + (Math.PI - from * 2) / 120) * hem.waves) / 2 + 0.5;
          if (Math.floor(at / Math.PI) === Math.floor(next / Math.PI)) continue;
          c.fillStyle = t(look.shade);
          c.globalAlpha = alpha * 0.75;
          c.beginPath();
          c.moveTo(...between(turn, 1));
          c.lineTo(...between(turn + 0.17, 0.2));
          c.lineTo(...between(turn - 0.03, 0.1));
          c.fill();
          c.fillStyle = t(crease(look));
          c.globalAlpha = alpha * 0.85;
          stroke(c, [between(turn, 1.02), between(turn + 0.02, 0.7), between(turn + 0.05, 0.42)], width * 1.1);
          stroke(c, [between(turn + 0.24, 0), between(turn + 0.22, 0.22), between(turn + 0.19, 0.42)], width * 0.9);
        }
      }
      if (hem.edge) {
        const { at, color, width: wide } = hem.edge;
        c.globalAlpha = alpha;
        c.strokeStyle = t(color);
        c.lineWidth = wide * long;
        c.beginPath();
        for (let i = 0; i <= 30; i += 1) c.lineTo(...between(from + ((Math.PI - from * 2) * i) / 30, at));
        c.stroke();
      }
      c.restore();
      if (hem.gem) {
        const [x, y] = between(Math.PI * 0.52, 0.24);
        c.beginPath();
        c.ellipse(x, y, hem.gem.r * long * 1.35, hem.gem.r * long, arm.turn + Math.PI / 2, 0, Math.PI * 2);
        c.strokeStyle = t(hem.gem.line);
        c.lineWidth = width * 1.1;
        c.stroke();
        c.fillStyle = t(hem.gem.color);
        c.fill();
      }
    };
    const hems = sleeve.frill ? [cuff, sleeve.frill] : [cuff];
    // 袖口的前缘盖在腕根上。向后折回的手若仍在脸前，手掌留在前层。
    const crossed = !palm?.compact && (palm?.overLip || (frontHand && dir[2] < -0.05));
    if (behind) {
      palm?.fan?.();
      hand();
    } else {
      for (const hem of hems) inside(hem);
      palm?.fan?.();
      if (palm) insideWrist(c, opening, long, wrist, palm, t);
      if (!crossed) hand();
    }
    for (const hem of [...hems].reverse()) outside(hem);
    if (crossed && !behind) hand();
  };
  // 没有袖口时，腕骨的轮廓垫在手掌和小臂后面，最后只在交界处抹掉横线。
  const wrist = !sleeve.natural && !cuff && part !== 'upper' ? knots[STEPS] : undefined;
  const joint = () => {
    c.beginPath();
    c.arc(wrist!.x, wrist!.y, wrist!.r, 0, Math.PI * 2);
    c.fillStyle = t(cloth.fill);
  };
  if (wrist) {
    joint();
    c.strokeStyle = t(cloth.line);
    c.lineWidth = width * 2;
    c.stroke();
    c.fill();
  }
  if (away) {
    cuffs();
    sleeves();
    bands();
  } else {
    sleeves();
    bands();
    cuffs();
  }
  if (wrist) {
    joint();
    c.fill();
  }
}
