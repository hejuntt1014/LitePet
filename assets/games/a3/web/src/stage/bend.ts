/** 弯曲：身子、头发都不是硬棍。这里只算位置和角度，画在 puppet.ts。角度一律弧度，顺时针为正。 */
export type Point = [number, number];

/** 身子某个高度上的一截：挪到哪里、转了多少。 */
export interface Slice {
  x: number;
  y: number;
  turn: number;
}
/**
 * 脊柱：胯在 hip 高度，往左右挪 shift、往下沉 drop；从胯到脖子一共弯 lean，像弓一样均匀地弯。
 * 返回画稿里高度为 y 的那一截现在在哪。
 */
export function spine(hip: number, neck: number, shift: number, drop: number, lean: number) {
  const tall = hip - neck;
  return (y: number): Slice => {
    const up = hip - y;
    if (up <= 0 || Math.abs(lean) < 1e-4) return { x: shift, y: y + drop, turn: 0 };
    const arc = Math.min(up, tall);
    const a = (lean * arc) / tall;
    const r = tall / lean;
    const over = up - arc;
    return { x: shift + r * (1 - Math.cos(a)) + over * Math.sin(a), y: hip + drop - r * Math.sin(a) - over * Math.cos(a), turn: a };
  };
}
export const onSlice = (s: Slice, x: number): Point => [s.x + x * Math.cos(s.turn), s.y + x * Math.sin(s.turn)];

/** 沿发束逐段转向，保持每段原长。最后把发根或发饰的固定点放回原位。 */
export function strand(top: number, height: number, count: number, pivot: Point, turnAt: (k: number) => number): Slice[] {
  const step = height / count;
  const slices: Slice[] = [{ x: 0, y: 0, turn: turnAt(0) }];
  for (let i = 1; i <= count; i++) {
    const before = slices[i - 1]!;
    const turn = turnAt(i / count);
    const mid = (before.turn + turn) / 2;
    slices.push({ x: before.x - Math.sin(mid) * step, y: before.y + Math.cos(mid) * step, turn });
  }
  const at = (pivot[1] - top) / step;
  const i = Math.max(0, Math.min(count - 1, Math.floor(at)));
  const [a, b] = [slices[i]!, slices[i + 1]!];
  const dx = pivot[0] - a.x - (b.x - a.x) * (at - i);
  const dy = pivot[1] - a.y - (b.y - a.y) * (at - i);
  for (const slice of slices) {
    slice.x += dx;
    slice.y += dy;
  }
  return slices;
}

/** 弹簧：w 越大跟得越紧，z 小于 1 会冲过头再弹回来。 */
export class Spring {
  speed = 0;
  constructor(public value = 0) {}
  update(goal: number, dt: number, w: number, z: number): number {
    for (let left = dt; left > 1e-6; left -= 1 / 120) {
      const step = Math.min(left, 1 / 120);
      this.speed += ((goal - this.value) * w * w - 2 * z * w * this.speed) * step;
      this.value += this.speed * step;
    }
    return this.value;
  }
}
