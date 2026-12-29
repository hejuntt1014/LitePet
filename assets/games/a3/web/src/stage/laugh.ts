import type { V3 } from './arms.ts';
import { smooth, type Act, type Limb } from './clips.ts';
import type { FaceName } from './face.ts';

/** 掌心转向上方的同时，另一只手贴上腰侧。收势时指尖先松开。 */
export const laughReach = (t: number) => smooth(0.075, 0.28, t) * (1 - smooth(1.76, 2.1, t));

const mix = (a: V3, b: V3, k: number): V3 => [
  a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k,
];

function lift(home: Limb, goal: Limb, k: number): Limb {
  return {
    ...goal, at: mix(home.at, goal.at, k),
    elbow: mix(home.elbow!, goal.elbow!, k), front: k > 0.04,
  };
}

function expression(t: number): FaceName {
  if (t < 0.09 || t >= 2.07) return 'rest';
  if (t < 0.39 || t >= 1.69) return 'beam';
  if (t < 0.535 || t >= 1.555) return 'wave';
  if (t < 0.825 || t >= 1.245) return 'laugh';
  return t < 0.98 || t >= 1.14 ? 'giggle' : 'beam';
}

/** 长臂角色的两声笑。肩先往上提，掌心随后朝下轻拍，第二拍更深。 */
export function naturalLaugh(time: number, rest: { l: Limb; r: Limb }, hold?: Limb): Act {
  const pulse = (start: number, peak: number, end: number) =>
    smooth(start, peak, time) * (1 - smooth(peak, end, time));
  const k = laughReach(time);
  const reach = smooth(0.075, 0.28, time) * (1 - smooth(1.76, 2.045, time));
  const rock = pulse(0.38, 0.65, 0.93) + pulse(1.12, 1.39, 1.67);
  const dip = 0.58 * pulse(0.615, 0.746, 0.909) + 1.12 * pulse(1.325, 1.462, 1.634);
  const prepare = pulse(1.17, 1.315, 1.425);
  const breath = pulse(0.79, 1.02, 1.27) + pulse(1.53, 1.725, 1.965);
  const far: Limb = {
    at: [-0.36 + 0.024 * dip, 0.616 - 0.036 * (rock + prepare) + 0.208 * dip, 0.54 - 0.14 * dip],
    hand: 'open', elbow: [-0.2, 1, -0.4], spin: -32 + (48 - 31 * dip) * k,
  };
  const near: Limb = {
    at: [hold ? 0.155 : 0.091, 0.613, hold ? 0.38 : 0.21],
    hand: hold ? 'grip' : 'hip', elbow: [1, 0.08, -0.12], spin: hold ? hold.spin : -76 + 71 * k,
  };
  return {
    far: k > 0 ? lift(rest.l, far, reach) : undefined,
    near: k > 0 ? lift(hold ?? rest.r, near, reach) : hold,
    lean: k * (0.9 + 7.8 * rock - 5.7 * breath),
    tilt: k * (-3.2 + 10.3 * rock - 6.1 * breath),
    pitch: k * (0.3 + 1.05 * rock - 0.7 * breath),
    shrug: k * (3 + 9 * rock - 7 * dip - 4 * breath),
    face: expression(time), blink: smooth(0.496, 0.565, time) * (1 - smooth(1.8, 1.872, time)),
    snap: 32, sign: time > 0.37 && time < 1.735 ? 'spark' : undefined,
  };
}
