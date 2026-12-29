/** 舞台的空间：单位米，x 向右、y 向上、z 朝镜头。画面是 2D 的，位置和远近由这里的镜头统一换算。 */
export class Vec {
  x: number;
  y: number;
  z: number;
  constructor(x = 0, y = 0, z = 0) {
    this.x = x;
    this.y = y;
    this.z = z;
  }
  set(x: number, y: number, z: number): this {
    this.x = x;
    this.y = y;
    this.z = z;
    return this;
  }
  setY(y: number): this {
    this.y = y;
    return this;
  }
  copy(v: Vec): this {
    return this.set(v.x, v.y, v.z);
  }
  clone(): Vec {
    return new Vec(this.x, this.y, this.z);
  }
  add(v: Vec, k = 1): this {
    return this.set(this.x + v.x * k, this.y + v.y * k, this.z + v.z * k);
  }
  scale(k: number): this {
    return this.set(this.x * k, this.y * k, this.z * k);
  }
  mix(a: Vec, b: Vec, t: number): this {
    return this.set(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t);
  }
  dot(v: Vec): number {
    return this.x * v.x + this.y * v.y + this.z * v.z;
  }
  get length(): number {
    return Math.hypot(this.x, this.y, this.z);
  }
}
export const cross = (a: Vec, b: Vec) => new Vec(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x);

/** 朝向，用来插值牌的翻转。 */
export class Turn {
  constructor(
    public x = 0,
    public y = 0,
    public z = 0,
    public w = 1,
  ) {}
  static axis(axis: 'x' | 'y' | 'z', angle: number): Turn {
    const s = Math.sin(angle / 2);
    return new Turn(axis === 'x' ? s : 0, axis === 'y' ? s : 0, axis === 'z' ? s : 0, Math.cos(angle / 2));
  }
  /** 先绕 z，再绕 y，再绕 x。 */
  static euler(x: number, y: number, z: number): Turn {
    return Turn.axis('x', x).times(Turn.axis('y', y)).times(Turn.axis('z', z));
  }
  /** 转过之后，三根轴（右、上、前）各指着哪边。 */
  static from(r: Vec, u: Vec, f: Vec): Turn {
    const four = [r.x + u.y + f.z, r.x - u.y - f.z, u.y - r.x - f.z, f.z - r.x - u.y];
    const top = four.indexOf(Math.max(...four));
    const long = Math.sqrt(1 + four[top]!) / 2;
    const k = 0.25 / long;
    if (top === 0) return new Turn((u.z - f.y) * k, (f.x - r.z) * k, (r.y - u.x) * k, long);
    if (top === 1) return new Turn(long, (u.x + r.y) * k, (f.x + r.z) * k, (u.z - f.y) * k);
    if (top === 2) return new Turn((u.x + r.y) * k, long, (u.z + f.y) * k, (f.x - r.z) * k);
    return new Turn((f.x + r.z) * k, (u.z + f.y) * k, long, (r.y - u.x) * k);
  }
  times(b: Turn): Turn {
    const { x, y, z, w } = this;
    return new Turn(w * b.x + x * b.w + y * b.z - z * b.y, w * b.y - x * b.z + y * b.w + z * b.x, w * b.z + x * b.y - y * b.x + z * b.w, w * b.w - x * b.x - y * b.y - z * b.z);
  }
  static mix(a: Turn, b: Turn, t: number): Turn {
    let dot = a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w;
    const sign = dot < 0 ? -1 : 1;
    dot = Math.min(1, Math.abs(dot));
    const angle = Math.acos(dot);
    const s = Math.sin(angle);
    const p = s < 1e-4 ? 1 - t : Math.sin((1 - t) * angle) / s;
    const q = (s < 1e-4 ? t : Math.sin(t * angle) / s) * sign;
    return new Turn(a.x * p + b.x * q, a.y * p + b.y * q, a.z * p + b.z * q, a.w * p + b.w * q);
  }
  apply(vx: number, vy: number, vz: number): Vec {
    const { x, y, z, w } = this;
    const tx = 2 * (y * vz - z * vy);
    const ty = 2 * (z * vx - x * vz);
    const tz = 2 * (x * vy - y * vx);
    return new Vec(vx + w * tx + y * tz - z * ty, vy + w * ty + z * tx - x * tz, vz + w * tz + x * ty - y * tx);
  }
}

export interface View {
  at: Vec;
  look: Vec;
  /** 竖直视角，度。 */
  fov: number;
  /** 画面整体上移的比例：给下方的手牌、按钮让位。 */
  lift: number;
}

export interface Spot {
  x: number;
  y: number;
  /** 这个深度上一米等于多少像素。 */
  scale: number;
  depth: number;
}

export class Camera {
  readonly at = new Vec(0, 3, 8);
  readonly look = new Vec(0, 1, 0);
  fov = 40;
  lift = 0;
  width = 1;
  height = 1;
  focal = 1;
  private right = new Vec(1, 0, 0);
  private up = new Vec(0, 1, 0);
  private front = new Vec(0, 0, -1);

  update(): void {
    this.front = this.look.clone().add(this.at, -1);
    this.front.scale(1 / this.front.length);
    this.right = cross(this.front, new Vec(0, 1, 0));
    this.right.scale(1 / this.right.length);
    this.up = cross(this.right, this.front);
    this.focal = this.height / (2 * Math.tan((this.fov * Math.PI) / 360));
  }

  project(p: Vec): Spot {
    const v = p.clone().add(this.at, -1);
    const depth = Math.max(0.05, v.dot(this.front));
    const scale = this.focal / depth;
    return { x: this.width / 2 + v.dot(this.right) * scale, y: this.height * (0.5 - this.lift) - v.dot(this.up) * scale, scale, depth };
  }

  /** 画面上的一点，在离镜头 depth 米处对应哪里。 */
  unproject(x: number, y: number, depth: number): Vec {
    const scale = this.focal / depth;
    return this.at
      .clone()
      .add(this.front, depth)
      .add(this.right, (x - this.width / 2) / scale)
      .add(this.up, (this.height * (0.5 - this.lift) - y) / scale);
  }

  /** 正对镜头的朝向。 */
  get facing(): Turn {
    return Turn.from(this.right, this.up, this.front.clone().scale(-1));
  }

  /** 地平线在画面上的高度。 */
  get horizon(): number {
    return this.height * (0.5 - this.lift) - (this.focal * -this.front.y) / Math.hypot(this.front.x, this.front.z);
  }
}
