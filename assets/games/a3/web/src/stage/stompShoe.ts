import { tint } from './face.ts';

type Ctx = CanvasRenderingContext2D;
type Style = 'bow' | 'strap' | 'ribbon' | 'star' | 'slipper';
interface Leg {
  knee: number;
  offset: number;
  calf: number;
  ankle: number;
  skin: string;
  shadow: string;
  edge: string;
  style: Style;
  width: number;
  upper: string;
  sole: string;
  line: string;
  trim: string;
  sock?: string;
}

// 抬起的是立绘左腿，膝宽、离地高度、相对腿层中线的偏移按原画量取。
const leg = (
  knee: number, offset: number, calf: number, ankle: number, skin: string, shadow: string, edge: string,
  style: Style, width: number, upper: string, sole: string, line: string, trim: string, sock?: string,
): Leg => ({ knee, offset, calf, ankle, skin, shadow, edge, style, width, upper, sole, line, trim, sock });

const legs: Record<string, Leg> = {
  deepseek: leg(120, 9.25, 62, 53, '#fbded6', '#e4aaa5', '#673847', 'bow', 83, '#343866', '#625e80', '#23203f', '#f3c17b', '#f6edf2'),
  claude: leg(110, 7.5, 50, 41, '#fde7db', '#efb89e', '#693123', 'strap', 72, '#fff6ee', '#bda09a', '#5b3229', '#f69141', '#fff5ed'),
  gpt: leg(130, 8.5, 50, 42, '#fcede6', '#edc5c3', '#492d3b', 'ribbon', 65, '#fdf5f8', '#c1afc6', '#3e2637', '#f3d7e7', '#fff4fd'),
  gemini: leg(140, 13.25, 49, 47, '#ffefe6', '#f3c8c0', '#53293a', 'star', 84, '#f6ecf6', '#554ea0', '#251941', '#ffca77', '#fff6fc'),
  grok: leg(110, 6.25, 53, 45, '#6b5050', '#35212b', '#291622', 'star', 70, '#493842', '#302631', '#20131d', '#ffce83'),
  doubao: leg(130, 1.5, 80, 86, '#302726', '#211816', '#140d0d', 'slipper', 96, '#f9f4f1', '#9e9291', '#241c1a', '#f3ece9'),
};

export const stompKnee = (id: string) => (legs[id] ?? legs.deepseek).knee;
export const stompKneeOffset = (id: string) => (legs[id] ?? legs.deepseek).offset;

interface StompFoot {
  dx: number;
  dy: number;
  lift: number;
  grey: number;
  /** 从膝心指向髋关节的局部向量。 */
  thigh?: readonly [number, number];
}

type Paint = string | CanvasGradient;
const mix = (from: number, to: number, k: number) => from + (to - from) * k;

/** 以膝盖为原点、鞋底最低点为落点；小腿正面盖住大腿末端。 */
export function drawStompShoe(c: Ctx, id: string, side: -1 | 1, { dx, dy, lift, grey, thigh }: StompFoot): void {
  const part = legs[id] ?? legs.deepseek;
  const { style, width, calf, ankle } = part;
  const x = -side * dx;
  const t = (color: string) => tint(color, grey);
  const a = Math.sin(Math.PI * 0.47 * lift);
  const at = (from: number, to: number) => mix(from, to, a);
  const broad = style === 'slipper';
  const sx = width * at(1, broad ? 0.98 : 1.16) / 100;
  const rise = style === 'bow' ? width * 1.26 : width * (broad ? 1.02 : 1.18);
  const sy = at(width, Math.min(dy * 0.77, rise)) / 100;
  const ink = t(part.line), trim = t(part.trim), upper = t(part.upper), sole = t(part.sole);
  c.save();
  c.scale(-side, 1);
  c.lineJoin = c.lineCap = 'round';

  const paint = (path: Path2D | string, color: Paint | null, edge?: Paint, thickness = 2) => {
    const shape = typeof path === 'string' ? new Path2D(path) : path;
    if (color) { c.fillStyle = color; c.fill(shape); }
    if (edge) { c.strokeStyle = edge; c.lineWidth = thickness; c.stroke(shape); }
    return shape;
  };
  const oval = (cx: number, cy: number, rx: number, ry: number, color: Paint, edge?: Paint, tilt = 0) => {
    const path = new Path2D();
    path.ellipse(cx, cy, rx, ry, tilt, 0, Math.PI * 2);
    paint(path, color, edge, 1.6);
  };
  const gradient = (x0: number, y0: number, x1: number, y1: number, ...colors: string[]) => {
    const tint = c.createLinearGradient(x0, y0, x1, y1);
    colors.forEach((color, i) => tint.addColorStop(i / (colors.length - 1), color));
    return tint;
  };
  const fade = (opacity: number, draw: () => void) => {
    c.save(); c.globalAlpha *= opacity; draw(); c.restore();
  };

  // 膝盖半圆与小腿共用外轮廓。前移时踝中心在鞋跟上方，小腿肚略朝外鼓出。
  const r = calf / 2, s = Math.min(ankle / 2, sx * 39);
  const baggy = broad;
  const endX = x + (baggy ? 2 : at(width * 0.17, width * 0.11));
  const endY = dy - sy * (baggy ? 51 : 42);
  const bulge = baggy ? 5 : 2;
  const hasCuff = !!part.sock;
  const sockTop = at(-90,-102);
  const sockY = Math.max(0.26, (dy + sockTop * sy) / endY);
  const cuffX = endX * sockY * sockY * (3 - 2 * sockY);
  const cuffHalf = mix(r, s, sockY) + bulge * Math.sin(Math.PI * sockY) * 0.48;
  const legShape = new Path2D();
  legShape.moveTo(-r, 0);
  legShape.bezierCurveTo(-r, -r * 1.31, r, -r * 1.31, r, 0);
  legShape.bezierCurveTo(r + bulge, endY * 0.39, endX + s - bulge, endY * 0.75, endX + s, endY);
  legShape.bezierCurveTo(endX + s, endY + s, endX - s, endY + s, endX - s, endY);
  legShape.bezierCurveTo(endX - s - 1, endY * 0.7, -r - bulge, endY * 0.52, -r, 0);
  const slope = r * endX / endY;
  const skin = gradient(-r, slope, r, -slope, t(part.shadow), t(part.skin), t(part.skin), t(part.skin), t(part.shadow));
  const edge = t(part.edge);
  const [tx, ty] = thigh ?? [r * a, -r * (1 - a)];
  const span = Math.max(0.01, Math.hypot(tx, ty));
  const ux = (-side * tx / span) * r, uy = (ty / span) * r;
  // 大腿与小腿在膝关节内侧相接，只在膝头朝外的一面勾实线。
  const kneeEdge = gradient(-ux, -uy, ux, uy, edge, edge, edge, edge + '38', edge + '0b');
  c.save();
  if (hasCuff) {
    c.beginPath(); c.rect(-256, -2 * r, 512, 2 * r + sockY * endY + 18 * sy); c.clip();
  }
  paint(legShape, skin);
  c.save();
  c.beginPath(); c.rect(-2 * r, -2 * r, r * 4, 2.15 * r); c.clip();
  paint(legShape, null, kneeEdge, 1.85);
  c.restore();
  c.save();
  c.beginPath(); c.rect(-256, 0.15 * r, 512, dy); c.clip();
  paint(legShape, null, edge, 1.85);
  c.restore();
  c.save();
  c.clip(legShape);
  const light = c.createRadialGradient(-0.32 * r, -0.32 * r, 0, 0, 0, r);
  light.addColorStop(0, baggy ? '#fff7ed0c' : '#fff7ed25'); light.addColorStop(1, '#ffffff00');
  c.fillStyle = light;
  c.fillRect(-r, -r, 2 * r, 2 * r);
  c.restore();
  c.restore();

  // 以鞋长为单位绘制踝、鞋面和鞋底。前掌先向镜头转，脚跟随后抬起。
  c.translate(x, dy);
  c.scale(sx, sy);
  if (style === 'bow') {
    c.translate(0, -45 + 4 * a);
    c.rotate(-a * 0.14);
    c.translate(0, 45);
  }
  if (hasCuff) {
    c.save();
    const mid = (cuffX - x) / sx + (style === 'bow' ? 8 * a : 0);
    const top = (sockY * endY - dy) / sy;
    const band = t(part.sock ?? part.upper);
    const wide = Math.max(15, (cuffHalf + 1.8) / sx);
    const reach = at(14, 12) - mid, h = -top - at(28, 46);
    c.translate(mid, top);
    const lip = wide + 2.5;
    const sock = paint(`M${-wide} 0 Q${-wide + reach * 0.73} ${h * 0.65} ${reach - 20} ${h} L${reach + 25} ${h} Q${wide + reach * 0.61} ${h * 0.57} ${wide} 0Z`,
      band, ink, 1.75);
    c.save(); c.clip(sock);
    fade(0.17, () => paint(`M${-wide - 1} 4Q0 16 ${wide - 7} 7L${reach + 8} ${h + 1}H${wide + 22}V-4H${-wide - 1}Z`, ink));
    c.restore();
    c.rotate(Math.max(-0.34, Math.min(0.34, -0.76 * endX / endY)));
    if (style === 'bow' || style === 'strap' || style === 'star' || style === 'ribbon') {
      c.scale(lip / 36, style === 'bow' ? 1 : 0.78);
      const cuff = paint('M-36 1 C-40 -9 -30 -15 -23 -12 Q-17 -19 -8 -13 Q-1 -17 8 -13 Q18 -17 24 -10 C34 -12 41 0 35 7 Q35 16 23 13 Q15 20 5 14 Q-3 21 -12 13 Q-22 17 -28 11 Q-39 12 -36 1Z', gradient(0, -12, 0, 18, band, band, t('#c5b4c8')), t('#645268'), 1.9);
      c.save(); c.clip(cuff);
      fade(0.52, () => paint('M-24 -12Q-29 -6 -24 1M-12 14Q-14 10 -11 6M4 14Q9 9 7 5M24 -9Q27 -1 23 5', null, t('#c3b3c4'), 3));
      c.restore();
    } else {
      paint(`M${-lip} -3 Q0 0 ${lip} -3 L${lip + 1} 10 Q0 16 ${-lip - 1} 10Z`, band, ink, 1.75);

    }
    c.restore();
  }

  const bow = style === 'bow';
  const rim = at(style === 'star' ? -63 : -48, -77);
  const toe = at(-34, -102);
  const shoe = new Path2D();
  shoe.moveTo(-48, at(-12, -67));
  shoe.bezierCurveTo(-48, toe + 5, -35, toe - 3, -18, toe);
  shoe.bezierCurveTo(-3, toe - 1, 19, rim + 19, 36, rim);
  shoe.quadraticCurveTo(43, rim - 8, 46, rim + 9);
  shoe.bezierCurveTo(48, at(-25, -54), 51, at(-14, -36), 47, at(-9, -17));
  shoe.quadraticCurveTo(44, -4, 26, -5);
  shoe.bezierCurveTo(-7, at(-5, -3), -42, at(4, -37), -48, at(-12, -67));
  const upperShape = paint(shoe, upper, ink, 2.5);
  c.save(); c.clip(upperShape);
  fade(0.30, () => paint(shoe, gradient(-32, toe, 30, -14, upper, upper, ink)));
  c.restore();
  c.save(); c.clip(upperShape);
  fade(0.32, () => oval(-30, toe + 10, 9, 3, '#ffffff', undefined, -0.15));
  fade(0.2, () => paint(`M-25 ${toe + 7}Q0 ${toe + 32} 45 ${rim + 10}`, null, '#ffffff', 2.4));
  if (id === 'grok') paint(`M-49 ${at(-14,-72)}Q-16 ${at(-10,-89)} 47 ${at(-20,-37)}`, null, trim, 4);
  c.restore();

  // 彩色鞋扣在鞋面上，鞋尖抬高时被鞋底逐渐遮住。
  c.save();
  c.translate(at(style === 'ribbon' ? -2 : -14, -9), toe);
  c.rotate(at(0.05, 0.22));
  if (bow) {
    c.scale(at(1, 0.79), at(1, 0.58));
    const gold = gradient(0, -11, 0, 11, t('#fff0ba'), trim, t('#bb7544'));
    const brown = t('#593744');
    paint('M0 0 C-11 -13 -18 -11 -23 0 Q-28 13 -14 10 L0 4 Q17 18 22 4 C28 -11 18 -15 3 -3 Z', gold, brown, 2.3);
    paint('M-18 -3Q-10 -5 -5 0M6 0Q13 -5 16 -4', null, t('#a86640'), 1.7);
    oval(0, 0, 5.2, 6.3, gold, brown);
    oval(-1.2, -2.3, 1.8, 1.3, t('#fff2cc'));
  } else if (style === 'strap') {
    paint('M-14 -13Q0 -20 24 -14L21 3Q0 -2 -16 0Z', trim, ink, 2);
    paint('M1 -14L-2 -2', null, t('#fff1b6'), 3);
  } else if (style === 'ribbon') {
    paint('M-20 -21L28 1M22 -24L-20 3', null, ink, 7);
    paint('M-20 -21L28 1M22 -24L-20 3', null, trim, 4);
  } else if (style === 'star') {
    paint('M0 -17L7 -7L17 -3L10 6L11 16L0 13L-12 16L-10 5L-17 -4L-5 -7Z', trim, ink, 2);
    if (id === 'gemini') paint('M0 -10L4 -4L11 -1L6 4L7 10L0 8L-7 10L-6 3L-10 -2L-3 -5Z', sole);
  }
  c.restore();

  // 低角度时只露出一线鞋底；抬膝时显出宽前掌、内收足弓和圆跟。
  const bottom = new Path2D();
  bottom.moveTo(-48, at(-10, -64));
  bottom.bezierCurveTo(-48, at(-5, -102), -9, at(-6, -105), 9, at(-10, -78));
  bottom.bezierCurveTo(23, at(-12, -60), 45, at(-18, -40), 47, at(-12, -21));
  bottom.bezierCurveTo(48, at(-5, -5), 28, 0, 17, -2);
  bottom.bezierCurveTo(2, at(-5, -2), -7, at(1, -12), at(-15, -20), at(0, -28));
  bottom.quadraticCurveTo(-49, at(0, -42), -48, at(-10, -64));
  const outsole = paint(bottom, sole, ink, 2.5);
  c.save(); c.clip(outsole);
  fade(0.3, () => paint(bottom, null, '#ffffff', 6.2));
  if (a > 0.035) fade(0.54 * a, () => {
    for (let i = 0; i < 8; i++) {
      const v = at(-6, -79) + i * 10.7 * a;
      const d = `M-55 ${v + 13 * a}Q-4 ${v + 1.5 * a} 55 ${v - 11 * a}`;
      paint(d, null, ink, 1.7);
    }
  });
  c.restore();
  c.restore();
}
