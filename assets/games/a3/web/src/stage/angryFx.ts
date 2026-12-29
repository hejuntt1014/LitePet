import type { Point } from './bend.ts';

type Ctx = CanvasRenderingContext2D;
type Eyes = readonly [Point, Point];
const clamp = (x: number, min = 0, max = 1) => Math.min(max, Math.max(min, x));
const ease = (a: number, b: number, t: number) => {
  const x = clamp((t - a) / (b - a));
  return x * x * (3 - 2 * x);
};

/** 相对双眼中点的刘海空位。太阳花、星形发饰或护目镜占据外侧时向内收。 */
const fringe: Record<string, Point> = {
  claude: [26, -43], gemini: [26, -48],
};

/** 两眼连线给出头部的倾斜和比例。四根弯起的怒筋贴着右侧刘海，踩实的一瞬撑开。 */
function vein(c: Ctx, time: number, [[lx, ly], [rx, ry]]: Eyes, id: string): void {
  const angle = Math.atan2(ry - ly, rx - lx);
  const unit = clamp(Math.hypot(rx - lx, ry - ly) / 40.5, 0.96, 2.42);
  const pulse = ease(0.525, 0.6, time) * (1 - ease(0.603, 0.751, time));
  c.save();
  c.translate((lx + rx) / 2, (ly + ry) / 2);
  c.rotate(angle);
  c.scale(unit, unit);
  c.translate(...(fringe[id] ?? [43, -46]));
  c.scale(1 + pulse * 0.07, 1.065 + pulse * 0.115);
  c.rotate(-0.39);
  c.lineCap = c.lineJoin = 'round';
  c.beginPath();
  for (let i = 0; i < 4; i++) {
    c.moveTo(-3.9, -11.3);
    c.bezierCurveTo(-3.7, -8.9, -3.05, -5.4, -5, -4.35);
    c.quadraticCurveTo(-6.7, -3.35, -11.2, -3.5);
    c.rotate(Math.PI / 2);
  }
  c.lineWidth = 6;
  c.strokeStyle = 'rgba(46,30,73,0.68)';
  c.stroke();
  c.lineWidth = 4.55;
  c.strokeStyle = '#c34c50';
  c.stroke();
  c.lineWidth = 3.55;
  c.strokeStyle = '#fa8578';
  c.stroke();
  c.restore();
}

/** 下落轨迹在鞋外侧微微弯向小腿。两端收尖，中间一根最长。 */
function streaks(c: Ctx, time: number): void {
  const strength = ease(0.446, 0.49, time) * (1 - ease(0.521, 0.578, time));
  if (!strength) return;
  c.save();
  c.translate(0, 3 + (time - 0.5) * 230);
  const stroke = (x: number, top: number, bottom: number, bend: number, width: number, opacity: number) => {
    const mid = (top + bottom) / 2;
    const ink = c.createLinearGradient(0, top, 0, bottom);
    ink.addColorStop(0, '#504d8400');
    ink.addColorStop(0.45, '#504d84');
    ink.addColorStop(1, '#504d8400');
    c.save();
    c.globalAlpha *= strength * opacity;
    c.fillStyle = ink;
    c.beginPath();
    c.moveTo(x, top);
    c.quadraticCurveTo(x - bend - width, mid, x - 3, bottom);
    c.quadraticCurveTo(x - bend + width, mid, x, top);
    c.fill();
    c.restore();
  };
  stroke(-42, -109, -54, 2.8, 1.3, 0.61);
  stroke(-31, -132, -42, 6.6, 1.75, 0.94);
  stroke(-28.5, -119, -56, 6.1, 1.5, 0.7);
  stroke(-22, -82, -48, 1.4, 1.15, 0.78);
  stroke(-13, -94, -55, 1.1, 1.06, 0.38);
  c.restore();
}

/** 从鞋尖向外炸开的短光芒，尖端不封边。 */
function ray(c: Ctx, x: number, y: number, dx: number, dy: number, width: number, strength: number): void {
  const size = Math.hypot(dx, dy) * strength;
  const paint = (color: string, edge: string) => {
    const g = c.createLinearGradient(0, 0, size, 0);
    g.addColorStop(0, edge);
    g.addColorStop(0.75, color);
    return g;
  };
  c.save();
  c.translate(x, y);
  c.rotate(Math.atan2(dy, dx));
  c.beginPath();
  c.moveTo(0, 0);
  c.quadraticCurveTo(size * 0.19, -width * 0.23, size, -width * 0.5);
  c.lineTo(size, width * 0.5);
  c.quadraticCurveTo(size * 0.24, width * 0.22, 0, 0);
  c.fillStyle = paint('#feda5d', '#feda5d90');
  c.fill();
  c.strokeStyle = paint('#ed7d20', '#ed7d2000');
  c.lineJoin = 'round';
  c.lineWidth = 1.35;
  c.stroke();
  c.restore();
}

function flash(c: Ctx, time: number, span: number): void {
  const burst = ease(0.572, 0.597, time);
  const alpha = burst * (1 - ease(0.626, 0.694, time));
  if (!alpha) return;
  c.save();
  c.globalAlpha *= alpha;
  const length = 0.65 + 0.35 * burst;
  ray(c, -36, -35, -35, -24, 12.4, length);
  ray(c, -27, -40, -20, -39, 12.4, length);
  ray(c, span + 30, -26, 35, -23, 12.7, length);
  c.globalAlpha *= 0.76;
  ray(c, 27, -17, 13, -14, 3.2, length);
  c.globalAlpha *= 0.44;
  ray(c, 27, -12, 15, -2, 2.7, length);
  ray(c, -26, -19, -9, -8, 1.9, length);
  c.restore();
}

/** 贴地的尘尾先散掉，较大的气泡离地后裂开，只留浅色弧边。 */
function dust(c: Ctx, time: number, span: number): void {
  const appear = ease(0.575, 0.604, time);
  if (!appear || time >= 0.87) return;
  const split = ease(0.618, 0.7, time);
  const drift = clamp((time - 0.6) / 0.26);
  const paint = (path: string, opacity: number) => {
    if (opacity <= 0) return;
    const shape = new Path2D(path);
    c.save();
    c.globalAlpha *= opacity;
    const tint = c.createLinearGradient(-1, -9, 1, 12);
    tint.addColorStop(0, '#faf2f4');
    tint.addColorStop(0.67, '#f5edf1');
    tint.addColorStop(1, '#e2d7e1');
    c.fillStyle = tint;
    c.fill(shape);
    c.lineWidth = 1.2;
    c.lineCap = c.lineJoin = 'round';
    c.strokeStyle = '#94869f';
    c.stroke(shape);
    c.restore();
  };
  c.save();
  c.globalAlpha *= appear;
  const wave = (1 - split) * 0.94;
  paint('M-38 -7 Q-43 -7 -47 -10 Q-45 -5 -38 -7', wave * 0.36);
  c.save();
  c.translate(-65 - 9 * appear - 6 * drift + 6 * split, -13 - 7 * appear - 13 * drift);
  c.scale(0.65 + 0.35 * appear, 0.5 + 0.5 * appear);
  paint('M-14 8 C-25 6 -23 -6 -13 -7 C-15 -18 1 -22 8 -13 Q12 -9 8 -4 Q10 -2 10 2 C15 -3 22 1 20 7 Q17 15 8 9 Q-3 17 -14 8Z', wave);
  paint('M-11 6 C-19 7 -21 -5 -12 -6 C-17 -13 -3 -25 3 -15 Q7 -11 3 -9 M-11 6 Q-2 12 -2 4', split * (1 - ease(0.693, 0.831, time)) * 0.66);
  c.restore();
  c.translate(span, 0);
  paint('M39 -5 Q47 -6 49 -11 C53 -18 59 -9 51 -7 Q44 -4 39 -5 M58 -8 Q66 -3 69 -14', wave * 0.78);
  c.translate(67 + 10 * appear + 8 * drift, -15 - 6 * appear - 13 * drift);
  c.scale(0.67 + 0.33 * appear, 0.5 + 0.5 * appear);
  paint('M-7 1 C-15 0 -10 -17 -2 -10 Q1 -8 0 -6 C12 -8 17 6 7 10 Q-4 15 -5 7 Q-4 3 -7 1Z', wave);
  c.translate(-12, 0);
  paint('M-7 -5 C-3 -13 10 -8 7 -1 Q6 3 1 4 M-10 6 Q-3 2 -10 -2', split * (1 - ease(0.714, 0.87, time)) * 0.68);
  c.restore();
}

/** 位于整身镜像和缩放之内。眼睛用当帧屏幕投影，冲击点锚定鞋底，不随头部起伏。 */
export function drawAngryFx(c: Ctx, time: number, eyes: Eyes, left: number, right: number, id = ''): void {
  vein(c, time, eyes, id);
  if (time < 0.446 || time > 0.87) return;
  const span = right - left;
  const unit = clamp(1.83 + (eyes[1][0] - eyes[0][0] - 42) * 0.0078, 1.8, 2.24);
  c.save();
  c.translate(left, 0);
  c.scale(unit, unit);
  streaks(c, time);
  // 长裙和垂下的星饰占据右脚外侧，冲击线落在饰物以外。
  const rightEdge = span / unit + (id === 'gpt' ? 43 : id === 'gemini' ? 20 : 0);
  flash(c, time, rightEdge);
  dust(c, time, rightEdge);
  c.restore();
}
