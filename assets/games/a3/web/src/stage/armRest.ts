import { joints, steer, type ArmPose, type V3 } from './arms.ts';
import { WIPE_SECONDS, type Clip, type Limb, type Touch } from './clips.ts';
import type { Hand } from './hands.ts';

const clamp = (x: number, lo = 0, hi = 1) => Math.max(lo, Math.min(hi, x));
const mix = (a: number, b: number, k: number) => a + (b - a) * k;
const ease = (a: number, b: number, x: number) => {
  const k = clamp((x - a) / (b - a));
  return k * k * (3 - 2 * k);
};

// 跟随的是肘点和小臂在画面里的长度。分别限制两者的速率，沿已求出的掌轴
// 还原手腕，这样换向时不会出现腕跳到另一边或手掌与小臂脱开的中间帧。
const far = 9.4;
const project = ([x, y, z]: V3): V3 => [x / (1 - z / far), y / (1 - z / far), z];
const unproject = (x: number, y: number, z: number): V3 => [x * (1 - z / far), y * (1 - z / far), z];

export function followElbow(last: ArmPose, next: ArmPose, turn: number, dt: number): ArmPose {
  const prev = joints(last), goal = joints(next);
  const a = project(prev.elbow), b = project(goal.elbow);
  const w = project(prev.wrist), v = project(goal.wrist);
  const from = Math.hypot(w[0] - a[0], w[1] - a[1]);
  const to = Math.hypot(v[0] - b[0], v[1] - b[1]);
  const distance = Math.max(Math.hypot(b[0] - a[0], b[1] - a[1]), Math.abs(to - from));
  if (distance <= 3.1 * dt) return next;
  const k = 3.1 * dt / distance;
  const x = mix(a[0], b[0], k), y = mix(a[1], b[1], k), r = mix(from, to, k);
  return {
    elbow: unproject(x, y, mix(a[2], b[2], k)),
    hand: unproject(x + Math.cos(turn) * r, y + Math.sin(turn) * r, mix(w[2], v[2], k)),
    pole: next.pole,
  };
}

/** 手背沿着腰、胸、脸同侧的一条路径移动。抬肘动作来自肩的前伸和旋转，
 * 腕点在镜头中的平移幅度由小臂的缩短决定。 */
export interface ArmPath {
  pose: ArmPose;
  hand: Hand;
  flex: number;
  raised: boolean;
}

export function armPath(
  clip: Clip, time: number, left: boolean, limb: Limb, home: Limb, touch: Touch,
): ArmPath | undefined {
  const shock = clip === 'shock';
  const wipe = clip === 'cry' || clip === 'lose';
  if (limb.hand === 'grip' || (!shock && (!left || (!wipe && clip !== 'love')))) return;
  const t = wipe ? time % WIPE_SECONDS : time;
  const level = (start: number, end: number) => ease(start, end, t);
  // 短促的惊讶先于落地展开双掌。捧脸稍作停留，擦泪从胸口斜向眼下。
  const k = shock ? level(0, 0.28) * (1 - level(0.57, 0.94))
    : wipe ? level(0.015, 0.47) * (1 - level(1.43, 1.90))
    : (0.86 * level(0.01, 0.41) + 0.14 * level(0.32, 0.69)) * (1 - level(1.66, 2.26));
  const out = left ? -1 : 1;
  const [hx, hy, hz] = project(home.at);
  const startX = Math.max(0.055, hx * out * 0.57), startY = Math.sqrt(0.49 ** 2 - startX ** 2);
  const start = Math.atan2(hy - startY, hx - startX * out);
  const homeLength = Math.hypot(hy - startY, hx - startX * out);
  let angle: number, length: number, x: number, y: number, wz: number, flex = 0;
  let hand: Hand;
  if (shock) {
    const drop = level(0.4, 0.64);
    const tilt = (left ? 21 : 13) + 7 * drop;
    const turn = Math.PI / 2 - out * (180 - tilt) * Math.PI / 180;
    angle = mix(start, turn, k);
    const sine = Math.sin(angle);
    // 双掌先朝向镜头，再展开。小臂朝向镜头时缩短投影，不扫过腹部。
    length = mix(0.108, mix(homeLength, 0.366 - 0.09 * drop, k), sine * sine);
    length = mix(homeLength, length, ease(0, 0.16, k));
    x = mix(startX, left ? 0.155 : 0.112, k);
    y = mix(startY, 0.444, k);
    wz = mix(hz, 0.16 + Math.sqrt(Math.max(0, 0.25 - length ** 2)), ease(0, 0.36, k));
    flex = -out * 0.27 * Math.sin(k * Math.PI);
    hand = k > 0.015 ? 'startled' : home.hand;
  } else {
    const rub = level(0.49, 0.82) * (1 - level(1.17, 1.46));
    const stroke = Math.sin((t - 0.73) * 15.6) * rub;
    const turn = (-67 + 23 * rub + 4 * stroke) * Math.PI / 180;
    const target = wipe ? touch('far', 'eye', 'wipe', {
      dx: -3 - 4 * stroke, dy: -6 + 2 * stroke, z: 0.37, spin: 90 + turn * 180 / Math.PI,
    }) : limb;
    const [tx, ty, tz] = project(target.at);
    // 用腕点反求肘尖，保持末端与眼角或脸颊的接触，肘不伸到对侧。
    const ex = Math.max(0.135, -tx + 0.11);
    const ey = Math.min(0.425, ty + Math.sqrt(Math.max(0.03, 0.47 ** 2 - (ex + tx) ** 2)));
    const end = wipe ? turn : Math.atan2(ty - ey, tx + ex);
    const along = tx * Math.cos(end) + ty * Math.sin(end);
    const cross = tx * Math.sin(end) - ty * Math.cos(end);
    const reach = along + Math.sqrt(Math.max(0, 0.49 ** 2 - cross ** 2));
    const r = wipe ? clamp(reach, 0.19, 0.46) : Math.hypot(tx + ex, ty - ey);
    const raisedX = -tx + Math.cos(end) * r, raisedY = ty - Math.sin(end) * r;
    angle = mix(start, end, wipe ? k : k + 0.23 * Math.sin(k * Math.PI));
    const bend = Math.sin(k * Math.PI) ** 2;
    length = mix(homeLength, r, k) * (1 - 0.56 * bend);
    x = mix(startX, raisedX, k) + (wipe ? 0.054 : 0.08) * bend;
    y = mix(startY, raisedY, k) + (wipe ? 0.066 : 0.102) * bend;
    if (!wipe) {
      // 捧脸时掌根从同侧髋骨移向耳下，肘只跟随一小段，不绕到胸口。
      const outside = mix(-hx, -tx, k) + 0.165 * bend;
      const horizontal = Math.cos(angle);
      if (horizontal > 0.01) length = Math.min(length, Math.max(0.212, (0.378 - outside) / horizontal));
      x = Math.min(0.392, outside + horizontal * length);
      y = Math.min(y, Math.sqrt(0.51 ** 2 - x ** 2));
    }
    wz = mix(hz, tz, k) + 0.25 * bend;
    hand = k > (wipe ? 0.046 : 0.28) ? (wipe ? 'wipe' : 'cheek') : home.hand;
    if (!wipe) flex = clamp((-90 + (limb.spin ?? 0)) * Math.PI / 180 - end, -0.62, 0.62) * k;
  }
  const ex = out * x;
  const ez = wz - Math.sqrt(Math.max(0, 0.25 - length ** 2));
  const pose = {
    hand: unproject(ex + length * Math.cos(angle), y + length * Math.sin(angle), wz),
    elbow: unproject(ex, y, ez),
    pole: home.elbow!,
  };
  return { pose, hand, flex, raised: k > 0.035 };
}

export function traceArm(path: ArmPath, last: ArmPose, previous: number, dt: number) {
  const aim = steer(path.pose, previous, dt);
  return { pose: followElbow(last, aim.pose, aim.turn, dt), turn: aim.turn };
}

/** 手臂经过腰侧时先朝镜头弯肘，然后向内抬起；回落时反走这条弧。 */
export function besideBody(x: number, side: number, arc: number): number {
  // 让手腕始终靠近同侧的肩，肘尖比腕更往外。弧顶在身体前方。
  return x - side * Math.min(0.075, Math.max(0, side * x)) * arc;
}

/**
 * 标准身材的肩肘腕。手接近胸前时，小臂大部分长度指向镜头。
 * 先用上臂半径和肩膀外侧的空间确定肘尖，再从肘到腕取连续的掌轴。
 * 这样双手抬放时两肘不会在胸口相交。手牌和擦眼仍沿用各自的触点求解。
 */
export function armBesideBody(
  pose: ArmPose, last: ArmPose, previous: number, dt: number, left: boolean, hand: Hand,
  bearing: number | undefined, locked: boolean, tracking: boolean, passWave: boolean,
): { pose: ArmPose; turn: number } {
  const side = left ? -1 : 1;
  const [x, y, z] = pose.hand;
  const u = side * x / (1 - z / far);
  const v = y / (1 - z / far);
  // 伸到远处的手、夹牌、持牌和擦眼都有单独的对位路径。
  if (hand === 'grip' || hand === 'card' || hand === 'pick') return steer(pose, previous, dt, bearing, locked, tracking);
  if (hand === 'point' || (hand === 'wave' && !passWave) || hand === 'hip' || hand === 'fist' ||
      hand === 'open' || hand === 'thumb' || hand === 'limp') {
    const guided = steer(pose, previous, dt, bearing, locked, tracking);
    return { ...guided, pose: followElbow(last, guided.pose, guided.turn, dt) };
  }
  const lift = ease(0.94, 0.035, v);
  const bend = 4 * lift * (1 - lift);
  const rest = Math.max(0.055, u * 0.57);
  const out = Math.max(0.09, 0.12 + 0.58 * u);
  const ex = clamp(mix(rest, out, lift) + 0.185 * bend, 0.045, 0.4);
  const upper = Math.sqrt(0.49 ** 2 - ex ** 2);
  const fore = Math.sqrt(Math.max(0.01, 0.49 ** 2 - (u - ex) ** 2));
  const ey = Math.min(upper, v + fore);
  const dz = Math.sqrt(Math.max(0.01, 0.25 - (ex - u) ** 2 - (ey - v) ** 2));
  const depth = clamp(z - dz, -0.26, 0.33);
  const scale = 1 - depth / far;
  const elbow: V3 = [side * ex * scale, ey * scale, depth];
  const guided = steer({ ...pose, elbow }, previous, dt);
  // 小臂转至水平的一瞬主要是朝向镜头，绝不能用平面的整段臂长横扫躯干。
  // 角速度受限时让肘和腕一起移到肩外，保留原本的掌轴和同侧手的活动空间。
  const inward = -side * Math.cos(guided.turn);
  const vertical = Math.sin(guided.turn);
  const passing = 1 - ease(-0.12, -0.78, vertical) * ease(0.26, 0, v);
  const sweep = ease(0.02, 0.94, inward) * passing;
  if (inward <= 0 || passing === 0) {
    let next = followElbow(last, guided.pose, guided.turn, dt);
    const home = hand === 'stillFar' || hand === 'stillNear' || hand === 'rest';
    // 大幅挥手后手腕沿体侧下行。转到水平时小臂会变长，肘部随腕一起内收，
    // 避免在已落到腰侧后又向外弹起。
    if (home && next.elbow && side * last.hand[0] > 0.36) {
      const before = project(last.hand), wrist = project(next.hand), hinge = project(next.elbow);
      const dx = clamp(side * wrist[0] - Math.max(u, side * before[0]), 0, Math.max(0, side * hinge[0] - 0.1));
      const dy = clamp(Math.min(v, before[1]) - wrist[1], 0, 0.04);
      next = {
        elbow: unproject(hinge[0] - side * dx, hinge[1] + dy, hinge[2]),
        hand: unproject(wrist[0] - side * dx, wrist[1] + dy, wrist[2]),
        pole: next.pole,
      };
    }
    return { ...guided, pose: next };
  }
  const space = 0.165 * Math.max(sweep, ease(0.48, 0.78, v) * ease(0, 0.44, inward));
  const room = mix(Math.min(u, 0), space, passing);
  const len = mix(clamp(Math.hypot(ex - u, ey - v), 0.2, 0.49), 0.216, sweep);
  const lateral = Math.min(0.395, Math.max(ex, inward * len + room));
  const down = Math.min(ey, Math.sqrt(0.5 ** 2 - lateral ** 2));
  const length = Math.min(len, (lateral - room) / inward);
  const sx = side * (lateral - inward * length);
  const sy = down + vertical * length;
  const ez = mix(depth, 0.02, sweep);
  const wz = mix(z, ez + Math.sqrt(0.25 - length * length), sweep);
  return {
    turn: guided.turn,
    pose: followElbow(last, {
      hand: unproject(sx, sy, wz),
      elbow: unproject(side * lateral, down, ez),
      pole: pose.pole,
    }, guided.turn, dt),
  };
}
