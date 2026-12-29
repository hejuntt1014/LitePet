import { reach } from './arms.ts';
import type { Point } from './bend.ts';
import { smooth, type Delivery, type Limb } from './clips.ts';

export interface CardFrame {
  at: Point;
  right: Point;
  down: Point;
}

const rad = (degrees: number) => degrees * Math.PI / 180;
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const rotate = (x: number, y: number, a: number): Point => [x * Math.cos(a) - y * Math.sin(a), y * Math.cos(a) + x * Math.sin(a)];

/** 肩到腕的立体向量、前臂朝向和腕关节另弯的角度。角度沿送牌方向连续越过 -180°。 */
type Key = readonly [x: number, y: number, z: number, bearing: number, flex: number];
interface Stroke {
  draw: Key;
  wind: Key;
  send: Key;
  follow: Key;
  rebound: Key;
  settle: Key;
  /** 亮牌时的牌面转角、从捏点到牌心的横纵偏移（以牌宽、牌高为单位）。 */
  show: readonly [number, number, number];
}

// 从扇面抽出到落腕，每种出牌都保留自己的肘部路径、松指方向和回收落点。
const MOVES: Stroke[] = [
  { // 标准。抬肘抽牌，沿弧线送出，指尖小幅跟过落点。
    draw: [-0.35, 0.32, 0.47, -53, -3], wind: [-0.46, 0.39, 0.55, -76, -6],
    send: [-0.83, 0.49, 0.36, -204, -6], follow: [-0.84, 0.56, 0.29, -211, -9],
    rebound: [-0.65, 0.53, 0.44, -209, 4], settle: [-0.31, 0.71, 0.32, -232, -5],
    show: [-0.20, 0.32, -0.09],
  },
  { // 轻推。手立得更久，肘贴身，掌面平缓地平移出去。
    draw: [-0.30, 0.34, 0.50, -48, -4], wind: [-0.38, 0.45, 0.58, -81, 3],
    send: [-0.74, 0.51, 0.48, -201, -5], follow: [-0.77, 0.57, 0.38, -210, -5],
    rebound: [-0.59, 0.56, 0.49, -221, 1], settle: [-0.33, 0.76, 0.23, -236, -2],
    show: [-0.035, 0.31, -0.19],
  },
  { // 短送。从扇面低处拉开，靠近围裙翻牌，手几乎不越过落点。
    draw: [-0.13, 0.48, 0.46, -58, -7], wind: [-0.23, 0.55, 0.51, -91, -8],
    send: [-0.65, 0.49, 0.53, -199, -10], follow: [-0.67, 0.55, 0.46, -207, -14],
    rebound: [-0.43, 0.54, 0.43, -224, -4], settle: [-0.25, 0.69, 0.34, -246, -5],
    show: [-0.29, 0.20, 0.21],
  },
  { // 回腕。先把牌收到领口旁，出手后掌根向下画弧，指尖勾回腰前。
    draw: [-0.37, 0.13, 0.47, -56, -3], wind: [-0.41, 0.28, 0.55, -86, 6],
    send: [-0.80, 0.52, 0.39, -205, -10], follow: [-0.78, 0.63, 0.29, -214, -17],
    rebound: [-0.42, 0.67, 0.45, -236, -16], settle: [-0.11, 0.58, 0.38, -265, -14],
    show: [0.14, 0.31, -0.14],
  },
];

const SLAM: Stroke = {
  draw: [-0.47, 0.105, 0.49, -77, -8], wind: [-0.63, -0.50, 0.48, -96, -3],
  send: [-0.86, 0.42, 0.39, -194, -17], follow: [-0.80, 0.59, 0.35, -207, -10],
  rebound: [-0.74, 0.32, 0.50, -190, -5], settle: [0.01, 0.59, 0.49, -321, -5],
  show: [-0.165, -0.11, -0.33],
};

const mix = (a: Key, b: Key, k: number): Key => [
  lerp(a[0], b[0], k), lerp(a[1], b[1], k), lerp(a[2], b[2], k),
  lerp(a[3], b[3], k), lerp(a[4], b[4], k),
];

/** 扇面里最左一张的夹取点，位于上边缘向下 10%、左边缘向右 18%。 */
export const pickAt = (angle: number) => rotate(-0.32 * 62, -36 - 0.4 * 88, angle);

export function playArm(m: Delivery, shoulder: Point, long: number, palm: number, pick: Point, front: boolean, eyeOffset = 0): Limb {
  const stroke = m.slam ? SLAM : MOVES[m.style];
  // 拇指和食指交叠处在手稿 (0,-32)。从实际扇面反求手腕，最后一张和满手牌共用同一解。
  const pickAngle = -16;
  const source = reach([pick[0] - shoulder[0], pick[1] - shoulder[1]], [0, -32 * palm], rad(90 + pickAngle), 0.51, long);
  const grip: Key = [...source, -11, pickAngle + 11];
  const pull = mix(grip, stroke.draw, m.draw);
  let wind = mix(pull, stroke.wind, m.wind);
  if (m.slam) {
    // 大牌先平移到眼角以外再举起。给最外侧牌角及拇指留出宽度，避免五张扇面掠过眼睛。
    const lane = Math.max(-0.87, (eyeOffset - 67) / long);
    const side = Math.min(lane, lerp(stroke.draw[0], stroke.wind[0], m.wind));
    const x = lerp(grip[0], side, m.draw + 0.42 * m.draw * (1 - m.draw));
    wind = [x, wind[1], wind[2], wind[3], wind[4]];
  }
  const lay = mix(wind, stroke.send, m.send);
  const through = mix(lay, stroke.follow, m.follow);
  const bounce = mix(through, stroke.rebound, m.rebound);
  let [x, y, z, bearing, flex] = mix(bounce, stroke.settle, m.settle);
  if (m.slam) {
    // 先垂肘贴肋，让还伸在前方的手指自然下沉。腕点绕过腰侧后才翻掌回到扇面边。
    const { settle, rest } = m;
    const arc = settle * (1 - settle);
    const fold = 0.24 * settle + 0.76 * smooth(1.69, 2.23, m.time);
    bearing = lerp(bounce[3], stroke.settle[3], fold);
    x -= 0.06 * arc;
    y += (0.8 + 1.04 * settle) * arc + 0.76 * rest * (1 - rest);
    z -= 0.55 * arc;
  }
  // 正对镜头时把横向送臂的一部分转为向前伸，出牌端距肩膀的长度保持不变。
  const forward = front ? m.send * (1 - m.settle) * (m.slam ? 0.33 : 1) : 0;
  const across = x * (1 - 0.49 * forward);
  const depth = Math.sqrt(Math.max(0, z * z + x * x - across * across));
  const fore = bearing - 19 * forward;
  // 长臂举牌时限制手腕高度。
  const height = Math.max(-(34 + 11 * smooth(0.22, 0.36, 32 * palm / long)) / long, y);
  return {
    at: [across, height, depth], hand: 'card', spin: fore + flex + 112, bearing: fore,
    elbow: [-0.54 - 0.16 * m.wind, 1, 0.07], front: true,
    exposed: (0.31 * m.lift + 0.47 * m.send) * (1 - m.settle),
  };
}

/** 夹点是整叠牌的转轴。牌背绕它翻面，亮牌时略散开，着桌时压扁并滑到指腹下。 */
export function packetCard(
  m: Delivery, slot: number, count: number, mirror: 1 | -1, grip: Point,
  firstAngle: number, sourceAngle: number, front: boolean,
): CardFrame {
  const i = mirror < 0 ? count - slot - 1 : slot;
  const q = i - (count - 1) / 2;
  const [showAngle, holdX, holdY] = (m.slam ? SLAM : MOVES[m.style]).show;
  const { draw, reveal, press } = m;
  // 牌和牌间距一起随透视收窄。翻到正侧面的一刻只看到叠在一起的纸边。
  const side = Math.abs(1 - 2 * reveal);
  const angle = lerp(firstAngle, showAngle, draw) + side * lerp(sourceAngle - firstAngle, q * 0.145, draw);
  const width = lerp(62, 50, draw) * Math.max(0.03, side);
  const height = lerp(88, 70, draw);
  const [rx, ry] = rotate(width, 0, angle);
  const [dx, dy] = rotate(0, height, angle);
  const [ux, uy] = rotate(55, front ? 1 : 5, q * 0.048);
  const [vx, vy] = rotate(front ? -8 : -27, front ? 40 : 37, q * 0.048);
  const right: Point = [lerp(rx, ux, press), lerp(ry, uy, press)];
  const down: Point = [lerp(dx, vx, press), lerp(dy, vy, press)];
  // 起手时，每张牌还在原扇面各自的角度上；抽离后共用食指落点。转腕时沿牌缘滑动。
  const [px, py] = pickAt(firstAngle);
  const [sx, sy] = pickAt(sourceAngle);
  const u = lerp(lerp(0.32, holdX, draw), front && !m.slam ? -0.19 : -0.35, press);
  const v = lerp(lerp(0.40, holdY, draw), 0.37, press) + 0.68 * press * (1 - press);
  const spread = lerp(m.slam ? 13 : 10.4, 14, press) * draw;
  return {
    at: [
      grip[0] + u * right[0] + v * down[0] + side * ((sx - px) * (1 - draw) + q * spread),
      grip[1] + u * right[1] + v * down[1] + side * ((sy - py) * (1 - draw) + Math.abs(q) * 0.8 * draw),
    ],
    right: [mirror * right[0], mirror * right[1]], down,
  };
}
