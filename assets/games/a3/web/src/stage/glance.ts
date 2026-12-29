import type { Point } from './bend.ts';
import type { Brush, Layer } from './sheet.ts';

type Ctx = CanvasRenderingContext2D;
const limit = (x: number, a: number, b: number) => Math.max(a, Math.min(b, x));

// 耳孔高度处的左右脸廓。图集矩形还含透明边距和发际线，不是耳根的位置。
const temples: Record<string, Point> = {
  claude: [-95, 81], doubao: [-92, 82],
};

/** 张望时的头部投影。脸、前发和耳侧饰物分别绕颈根转动，五官留在面部曲面上。 */
export class Glance {
  private readonly width: number;
  private readonly centre: number;
  private readonly shell: number;
  private readonly front: number;
  private readonly lift: number;

  constructor(
    private readonly id: string,
    private readonly layers: ReadonlyMap<string, Layer>,
    private readonly eyes: Point,
    private readonly neck: Point,
    private readonly yaw: number,
    pitch: number,
    private readonly slope: number,
    private readonly unit: number,
    private readonly blend: number,
  ) {
    const face = layers.get('face')!;
    this.width = face.w;
    this.centre = face.x + face.w / 2;
    this.shell = (neck[0] - this.centre) * 0.42 * blend + this.width * (this.width < 145 ? 0.038 : 0.066) * yaw;
    this.front = (this.centre - eyes[0]) * blend + this.width * (layers.has('glasses') ? 0.083 : 0.116) * yaw;
    this.lift = pitch * this.width * (id === 'deepseek' ? 0.03 : this.width < 145 ? 0.043 : 0.062) * blend;
  }

  private project(u: number, name: string, depth: number, radius: number): Point {
    const axis = name === 'face' ? this.eyes[0] - this.width * 0.037 : this.centre;
    // 转向右侧时保留近颊的宽度，太阳穴比鼻梁更早转入侧面。
    const human = name === 'face' && this.width < 145;
    const near = human && u < axis ? 0.21 * Math.max(0, this.yaw) : 0;
    const longitude = limit((u - axis) / (this.width * (radius - near)), -Math.PI / 2, Math.PI / 2);
    const z = Math.cos(longitude) ** 2;
    const nose = 0.023;
    const ridge = human
      ? this.width * nose * Math.max(0, this.yaw) * z ** 2 : 0;
    return [
      u + this.shell + this.front * depth * z + ridge,
      -this.lift * (0.24 + depth * 0.76 * z) - this.slope * (u - this.centre) * 0.32 * this.blend,
    ];
  }

  /** 颈根固定在衣领，靠近下巴的部分随颈椎略向转头的一侧移动。 */
  torso(c: Ctx, brush: Brush): void {
    const { x, y, w, h } = this.layers.get('body')!;
    const end = this.neck[1] + 0.13 * this.width;
    const span = end - y;
    const shift = limit(this.shell * 0.42 + 0.08 * this.front, -0.043 * this.width, 0.042 * this.width);
    const rise = 0.9 * Math.max(0, this.lift);
    c.save();
    c.transform(1, 0, -shift / span, 1 + rise / span, shift * end / span, -rise * end / span);
    brush('body', [x, y, x + w, end + 0.5]);
    c.restore();
    brush('body', [x, end - 0.5, x + w, y + h]);
  }

  /** 高领披风的上缘在下颌下方，侧倾时两者之间仍要留着颈部。 */
  collar(c: Ctx, shade: string): void {
    if (this.id !== 'grok') return;
    const [x, y] = this.neck;
    const dx = this.shell * 0.75;
    c.fillStyle = shade;
    c.beginPath();
    c.moveTo(x + dx - 21, y - 25);
    c.lineTo(x + dx + 18, y - 25);
    c.lineTo(x + 12, y + 26);
    c.lineTo(x - 14, y + 26);
    c.fill();
  }

  /** 左右角度改变时，颊面沿视线压缩，耳侧与鼻尖的平移量不同。 */
  private surface(c: Ctx, brush: Brush, name: string, depth: number, radius: number): void {
    const { x, y, w, h } = this.layers.get(name)!;
    const human = name === 'face' && this.width < 145;
    const n = limit(Math.ceil(w * this.unit / 7), human ? 36 : 14, 72);
    const step = w / n;
    let p = this.project(x, name, depth, radius);
    const lift = name === 'bangs' && (this.id === 'deepseek' || this.id === 'gemini')
      ? 0.073 * Math.max(0, this.yaw) : 0;
    const turn = human ? Math.max(0, this.yaw) : 0;
    // 颧骨、鼻梁与下巴分区。下颌向颈根回收，不把鼻尖的侧移传给整个下巴。
    const nose = this.eyes[1] + 0.135 * this.width;
    const jaw = 0.32;
    for (let i = 0; i < n; i++) {
      const start = x + i * step;
      const next = this.project(start + step, name, depth, radius);
      const stamp = (from: number, to: number, shear: number) => {
        c.save();
        c.transform((next[0] - p[0]) / step, (next[1] - p[1]) / step, shear, 1 - lift, p[0] - shear * nose, p[1] + y * lift);
        c.translate(-start, 0);
        brush(name, [start - 0.75, from, start + step + 0.75, to]);
        c.restore();
      };
      if (turn) {
        stamp(y, nose + 0.6, 0.075 * turn);
        stamp(nose - 0.6, y + h, -jaw * turn);
      } else stamp(y, y + h, 0);
      p = next;
    }
  }

  features(c: Ctx): void {
    c.translate(this.eyes[0] + this.shell + this.front, this.eyes[1] - this.lift);
    c.rotate(-this.slope * 0.65 * this.blend);
    c.scale(1 - 0.11 * this.yaw ** 2, 1);
    c.translate(-this.eyes[0], -this.eyes[1]);
  }

  /** 近侧耳饰随转动露出，远侧绕到发际线后，保持同一个头部轮廓。 */
  private pair(c: Ctx, brush: Brush, name: string): void {
    const { x, y, w, h } = this.layers.get(name)!;
    const bow = name === 'bow';
    const pointed = name === 'ear-r';
    const centre = this.centre + this.shell;
    const shift = this.front * (bow ? 0.18 : 0.26);
    for (const side of [-1, 1]) {
      const k = limit((1 - side * (this.yaw + this.blend - 1)) / 2, 0, 1);
      if (!bow && k < 0.07) continue;
      const size = bow ? 0.75 + 0.25 * k : 0.52 + 0.48 * k;
      const span = bow ? this.width * (0.563 + 0.39 * (1 - k) ** 2) : this.width * 0.46 + (pointed ? w * 0.29 : 0);
      const base = temples[this.id]?.[side < 0 ? 0 : 1];
      const [tx, ty] = !bow && !pointed && base !== undefined
        ? this.project(base - side * 2, 'face', 1.12, 0.55)
        : [centre + shift + side * span, -this.lift * 0.22];
      c.save();
      if (bow) {
        // 远侧蝴蝶结转往耳后，经过发际弧线自然遮住。
        c.beginPath();
        c.ellipse(centre + shift, -548, this.width * 0.744, 141, 0, 0, Math.PI * 2);
        c.clip();
      } else {
        const opacity = limit((k - 0.07) / 0.4, 0, 1);
        c.globalAlpha *= opacity * opacity * (3 - 2 * opacity);
      }
      const origin = x + w / 2;
      const anchor = side < 0 ? tx : origin + (tx - origin) * this.blend;
      c.translate(anchor, y + h / 2 + ty);
      c.scale(side * size, 0.55 + 0.45 * size);
      c.translate(-x - w / 2, -y - h / 2);
      brush(name);
      c.restore();
    }
  }


  /** 鲸小蓝转向时，两颊随头骨移动。下巴圆弧压在颈根上，和眼睛共用同一条横轴。 */
  private whale(c: Ctx, tint: (color: string) => string): void {
    const q = this.yaw;
    const x = this.centre + this.shell * 0.72;
    const up = Math.max(0, q);
    const chin = x - 9 * q - 5 + 19 * up;
    const chinY = -433 - 6 * up;
    const left = x - 82 + 8 * up;
    const right = x + 84;
    const skin = new Path2D();
    skin.moveTo(left, -514);
    skin.bezierCurveTo(left - 4, -587, x - 47, -642, x + 1, -642);
    skin.bezierCurveTo(x + 47, -642, right + 6, -595, right, -511);
    skin.bezierCurveTo(right - 1, -475, right - 1, -458, right - 15, -449);
    skin.bezierCurveTo(right - 30, -439 - 4 * up, chin + 32, chinY, chin, chinY);
    skin.bezierCurveTo(chin - 26, chinY, left + 20, -436 - 4 * up, left + 9, -449 - 12 * up);
    skin.bezierCurveTo(left + 2, -456 - 12 * up, left - 1, -480, left, -514);
    skin.closePath();
    const grad = c.createRadialGradient(x, -479, 35, x, -492, 106);
    grad.addColorStop(0, tint('#fee3df'));
    grad.addColorStop(0.63, tint('#fad9d1'));
    grad.addColorStop(1, tint('#dfacac'));
    c.fillStyle = grad;
    c.fill(skin);
    c.strokeStyle = tint('#24193d');
    c.lineWidth = 2.4;
    c.lineJoin = 'round';
    c.stroke(skin);
    c.clip(skin);
    for (const side of [-1, 1]) {
      const u = x + side * 56 + this.yaw * 12;
      const blush = c.createRadialGradient(u, -479, 0, u, -479, 27);
      blush.addColorStop(0, 'rgba(251, 127, 133, .18)');
      blush.addColorStop(1, 'rgba(251, 127, 133, 0)');
      c.fillStyle = blush;
      c.fillRect(u - 28, -507, 56, 56);
    }
  }

  /** 以眼窝中点带动前发、颊面与发饰，向上看时颈部不额外拉长。 */
  orient(c: Ctx): void {
    if (this.id !== 'deepseek' || this.yaw <= 0) return;
    const x = this.eyes[0] + this.shell + this.front;
    c.translate(x, this.eyes[1] + this.yaw * 3);
    c.rotate(-0.218 * this.yaw);
    c.translate(-x, -this.eyes[1]);
  }

  neckShift(y: number): number {
    if (this.id !== 'deepseek') return 0;
    const k = limit((this.neck[1] + 26 - y) / 47, 0, 1);
    return 9 * this.yaw * k * k * (3 - 2 * k);
  }

  draw(c: Ctx, brush: Brush, name: string, tint: (color: string) => string): boolean {
    if (name === 'face') {
      if (this.layers.has('ear')) this.pair(c, brush, 'ear');
      if (this.id === 'deepseek') this.whale(c, tint);
      else this.surface(c, brush, name, 1.12, 0.55);
    } else if (name === 'ear') {
      // 回到本人的斜侧站姿时，耳廓的内缘重新露到脸层前面。
      c.globalAlpha *= 1 - this.blend;
      brush(name);
    } else if (name === 'hat' && this.id === 'deepseek') {
      this.attachment(c, name);
      c.beginPath();
      c.moveTo(89, -693);
      c.quadraticCurveTo(98, -692, 97, -679);
      c.quadraticCurveTo(98, -677, 104, -675);
      c.lineTo(84, -659);
      c.fillStyle = tint('#eae0ef');
      c.fill();
      c.strokeStyle = tint('#736581');
      c.lineWidth = 2;
      c.stroke();
      brush(name);
    } else if (name === 'bangs') this.surface(c, brush, name, 0.83, 0.72);
    else if (name === 'bow' && this.layers.has('ear-l')) this.pair(c, brush, name);
    else if (name === 'ear-r' && !this.layers.has('ear-l')) this.pair(c, brush, name);
    else return false;
    return true;
  }

  attachment(c: Ctx, name: string): void {
    const back = name === 'hair-back' || name.startsWith('twin-') || name === 'bun';
    const front = name === 'ahoge' || name === 'hat' || name === 'hair-mid';
    const short = name === 'hair-back' && this.layers.get(name)!.h < this.width * 1.45;
    const shift = short ? 0.48 : back ? -0.33 : front ? 0.51 : 0.14;
    const lock = this.id === 'deepseek' && name === 'hair-mid' ? Math.max(0, this.yaw) : 0;
    c.translate(this.shell + this.front * shift - 23 * lock, this.lift * (back ? 0.12 : -0.26) - 4 * lock);
    if (name === 'ear-l' || name === 'ear-r') {
      const side = name === 'ear-l' ? -1 : 1;
      const { x, w } = this.layers.get(name)!;
      const root = x + w * (side < 0 ? 0.8 : 0.2);
      c.translate(root, 0);
      c.scale(1 - 0.22 * side * this.yaw, 1);
      c.translate(-root, 0);
    }
  }
}
