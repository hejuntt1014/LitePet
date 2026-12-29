import type { Slice } from './bend.ts';
import type { Act, Limb, Touch } from './clips.ts';

export const STAMP_SECONDS = 1.2;
const ramp = (a: number, b: number, time: number) => {
  const k = Math.max(0, Math.min(1, (time - a) / (b - a)));
  return k * k * (3 - 2 * k);
};

function akimbo(touch: Touch, side: -1 | 1): Limb {
  const wrist = touch(side < 0 ? 'far' : 'near', 'waist', 'hip', {
    dx: side * 17, dy: -17, z: 0.19, spin: -12 * side,
    elbow: [side, 0.05, -0.12],
  });
  return { ...wrist, front: true };
}

/** 鞋先向前摆，再向下跺。落地后脚留在外侧，身体回弹，发梢和裙边最后落回。 */
export function stampPose(t: number) {
  const lift = (0.8 * ramp(0.074, 0.308, t) + 0.2 * ramp(0.22, 0.4, t)) * (1 - ramp(0.4, 0.552, t));
  const reach = (0.74 * ramp(0.1, 0.213, t) + 0.26 * ramp(0.19, 0.4, t))
    * (1 - 0.16 * ramp(0.5, 0.59, t)) * (1 - ramp(0.79, 0.986, t));
  const impact = ramp(0.514, 0.589, t) * (1 - ramp(0.6, 0.756, t));
  const gust = ramp(0.536, 0.682, t) * (1 - ramp(0.709, 0.955, t));
  return { lift, reach, impact, gust };
}
export type StampPose = ReturnType<typeof stampPose>;

export function angry(time: number, touch: Touch): Act {
  const stamp = stampPose(time);
  const { lift, impact, gust } = stamp;
  return {
    far: akimbo(touch, -1), near: akimbo(touch, 1), stamp,
    hip: 17 * lift - 13 * impact - 8 * gust,
    crouch: -6 * lift + 26 * impact + 4 * gust,
    lean: 1.25 * lift - 1.65 * impact,
    tilt: -1.9 * lift + 2.4 * impact - 0.8 * gust,
    pitch: -0.3 - 0.08 * lift - 0.85 * impact,
    shrug: 3 + 8 * lift - 7 * impact,
    face: time >= 0.546 && time < 0.759 ? 'angryYell' : 'angryPuff',
    blink: 0, snap: time < 0.11 ? 48 : 36,
  };
}

/** 腿与脚的坐标在人物镜像前求解。同一侧跺下，另一只脚从头到尾留在原地。 */
export function stompLeg(
  centre: number, hip: number, side: -1 | 1, stamp: StampPose, shift: number, crouch: number, kneeHeight: number,
) {
  const lift = side < 0 ? stamp.lift : 0;
  const long = ramp(252, 288, -hip);
  const short = 1 - ramp(190, 224, -hip);
  const reach = stamp.reach * Math.min(76, -hip * 0.425) + 18 * long * lift + 20 * short * ramp(0, 0.47, lift);
  const footX = centre - (side < 0 ? reach : 0);
  // 长腿角色的膝盖接近腰部时便转动脚掌，留出手腕与膝盖之间的空隙。
  const shin = kneeHeight * 0.92 + 39 * short + long * Math.max(0, 184 - kneeHeight);
  const peak = Math.min(232, -hip + 38 - shin);
  const footY = -lift * ((1 - long) * -hip * 0.64 + long * peak);
  // 大腿向镜头折，膝盖在髋和前掌之间，小腿向前探。
  const forward = 0.78 - long * 0.12;
  const kneeX = centre + (footX - centre) * forward + shift * (1 - forward) - (7 - long * 4) * lift;
  const kneeY = footY - kneeHeight - (shin - kneeHeight) * lift;
  const ankle = Math.max(-100, hip * 0.32);
  const length = ankle - hip;
  const dx = footX - centre - shift, dy = length - crouch;
  const distance = Math.hypot(dx, dy);
  // 支撑腿屈膝时向外弯，脚踝以下保持鞋的原形。
  const knee = side * 0.16 * Math.sqrt(Math.max(0, length * length - distance * distance));
  const bendX = knee * dy / distance, bendY = -knee * dx / distance;
  const planted = (y: number): Slice => {
    if (y >= ankle) return { x: footX, y, turn: 0 };
    const k = Math.max(0, (y - hip) / length);
    const q = k - 0.5;
    const curve = Math.abs(q) < 0.12 ? 0.88 - q * q / 0.12 : 1 - Math.abs(q) * 2;
    const tangent = -2 * Math.max(-1, Math.min(1, q / 0.12));
    const angle = Math.atan2(-(dx + tangent * bendX), dy + tangent * bendY);
    return {
      x: centre + shift + dx * k + bendX * curve,
      y: y + crouch * (1 - k) + bendY * curve,
      turn: angle * 0.48 * ramp(0, 0.28, k) * (1 - ramp(0.64, 1, k)),
    };
  };
  return { footX, footY, kneeX, kneeY, planted };
}

/** 鲸小蓝的裙边会随膝盖翻起，露出内衬。内侧在腿后，外侧白褶覆在膝盖上缘。 */
export function stampHem(c: CanvasRenderingContext2D, front: boolean, color: (hex: string) => string) {
  c.save();
  c.lineCap = c.lineJoin = 'round';
  const paint = (d: string, fill: string, edge?: string, width = 2) => {
    const path = new Path2D(d);
    c.fillStyle = color(fill);
    c.fill(path);
    if (!edge) return;
    c.strokeStyle = color(edge);
    c.lineWidth = width;
    c.stroke(path);
  };
  if (!front) {
    paint('M-44-14 Q-32-53 13-39 C37-32 40-7 56 9 Q65 25 53 29 Q34 28 2 12 Q-49 17-44-14Z', '#656b93', '#39354f');
    paint('M-25-22 Q-45-36-52-16 Q-57-3-47 3 Q-49 14-31 19 L-7-14Z', '#c2b6c8', '#534860');
    paint('M-49-7 Q-45-13-33-12 Q-44-10-47-2Z', '#968da9');
  } else {
    paint('M-42-18 Q-37-45-11-46 C18-51 32-31 43-12 Q51 6 62 10 Q67 14 55 19 Q38 11 26-9 C6-39-24-38-42-18Z', '#262345', '#443752');
    paint('M-43-17 Q-32-45-2-44 Q20-44 39-14 L37-13 Q16-40-2-40 Q-26-41-43-17Z', '#525887');
    paint('M-42-18 C-33-41-9-44 8-34 C31-23 39 4 58 18 Q47 23 41 15 Q30 15 25-1 Q15-4 9-19 Q-3-17-14-26 Q-32-28-42-18Z', '#fbf0f5', '#534860');
    paint('M-42-18 Q-28-31-12-30 L-4-24 Q-17-30-23-22 Q-29-24-42-18Z', '#d6c9da');
    paint('M10-20 Q11-27 15-28 Q13-19 19-10Z M25-2 L28-12 Q28-3 35 6Z M41 14 L41 6 L48 16Z', '#c9bcd0');
  }
  c.restore();
}
