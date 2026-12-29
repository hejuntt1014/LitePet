import type { Act } from './clips.ts';

type Sign = NonNullable<Act['sign']>;
const TAU = Math.PI * 2;

const star = (c: CanvasRenderingContext2D, x: number, y: number, r: number) => {
  c.beginPath();
  c.moveTo(x, y - r);
  c.quadraticCurveTo(x, y, x + r * 0.72, y);
  c.quadraticCurveTo(x, y, x, y + r);
  c.quadraticCurveTo(x, y, x - r * 0.72, y);
  c.quadraticCurveTo(x, y, x, y - r);
};

/**
 * 头边的漫画符号。原点在脸中心，单位是画稿单位；t 是出现了多久（秒），alpha 淡入淡出。
 */
export function drawSign(c: CanvasRenderingContext2D, sign: Sign, t: number, side: -1 | 1, alpha: number): void {
  c.save();
  c.globalAlpha *= alpha;
  c.lineJoin = c.lineCap = 'round';
  const pop = Math.min(1, t * 6) * (1 + 0.35 * Math.max(0, 1 - t * 4));
  switch (sign) {
    // 额头上一排黑线，旁边一缕丧气
    case 'gloom': {
      const g = c.createLinearGradient(0, -150, 0, -34);
      g.addColorStop(0, 'rgba(52,64,120,.85)');
      g.addColorStop(1, 'rgba(52,64,120,0)');
      c.strokeStyle = g;
      c.lineWidth = 4.4;
      c.beginPath();
      for (let i = 0; i < 6; i += 1) {
        const x = side * (26 + i * 15);
        c.moveTo(x, -140 + i * 7);
        c.lineTo(x, -140 + i * 7 + (i % 2 ? 62 : 84) * Math.min(1, t * 2.4));
      }
      c.stroke();
      break;
    }
    // 四周闪星星
    case 'spark': {
      for (let i = 0; i < 6; i += 1) {
        const beat = (t * 1.1 + i * 0.37) % 1;
        const angle = -Math.PI * (0.02 + (((i * 0.61) % 1) * 0.96));
        const far = 178 + ((i * 53) % 40);
        c.save();
        c.globalAlpha *= Math.sin(beat * Math.PI);
        star(c, Math.cos(angle) * far, Math.sin(angle) * far * 0.92 - 20, 10 + Math.sin(beat * Math.PI) * 13);
        c.fillStyle = i % 2 ? '#fff6c4' : '#ffd75e';
        c.fill();
        c.strokeStyle = 'rgba(214,138,20,.75)';
        c.lineWidth = 2;
        c.stroke();
        c.restore();
      }
      break;
    }
    // 琢磨中：气泡里三个点依次冒出来
    case 'dots': {
      c.translate(side * 146, -150);
      c.scale(pop, pop);
      c.beginPath();
      c.ellipse(0, 0, 40, 26, 0, 0, TAU);
      c.fillStyle = 'rgba(255,255,255,.96)';
      c.fill();
      c.strokeStyle = 'rgba(80,98,140,.55)';
      c.lineWidth = 2.6;
      c.stroke();
      for (const [x, y, r] of [[-32, 30, 6.5], [-42, 43, 3.6]] as const) {
        c.beginPath();
        c.arc(x * side, y, r, 0, TAU);
        c.fill();
        c.stroke();
      }
      c.fillStyle = '#5a6b95';
      for (let i = 0; i < 3; i += 1) {
        const lit = Math.max(0, Math.sin(t * 5 - i * 0.9));
        c.beginPath();
        c.arc((i - 1) * 18, -lit * 6, 5.4, 0, TAU);
        c.fill();
      }
      break;
    }
    // 吓一跳：头顶上迸出来的几道
    case 'bang': {
      c.translate(side * 96, -150);
      for (const [angle, long, wide] of [[-1.42, 30, 6.4], [-0.98, 40, 7.6], [-0.52, 34, 6.8], [-0.1, 24, 5.4]] as const) {
        const [cos, sin] = [Math.cos(angle) * side, Math.sin(angle)];
        const [from, to] = [30 + 10 * pop, 30 + 10 * pop + long * Math.min(1, pop)];
        c.beginPath();
        c.moveTo(cos * from + sin * wide * 0.35, sin * from - cos * wide * 0.35);
        c.lineTo(cos * to + sin * wide, sin * to - cos * wide);
        c.lineTo(cos * to - sin * wide, sin * to + cos * wide);
        c.lineTo(cos * from - sin * wide * 0.35, sin * from + cos * wide * 0.35);
        c.closePath();
        c.fillStyle = '#ffe27a';
        c.strokeStyle = '#d99a2b';
        c.lineWidth = 2.4;
        c.stroke();
        c.fill();
      }
      break;
    }
    // 气鼓鼓：头两边喷出两小团白气
    case 'puff': {
      for (const s of [-1, 1] as const) {
        const beat = (t * 1.25) % 1;
        const out = 1 - (1 - beat) ** 2;
        c.save();
        c.globalAlpha *= Math.min(1, beat * 9, (1 - beat) * 3.4);
        c.translate(s * (132 + out * 34), -34 - out * 12);
        c.scale(s * (0.6 + out * 0.5), 0.6 + out * 0.5);
        c.beginPath();
        c.moveTo(-20, 6);
        c.quadraticCurveTo(-8, 9, -4, 14);
        c.bezierCurveTo(4, 22, 16, 18, 15, 10);
        c.bezierCurveTo(27, 9, 28, -7, 17, -8);
        c.bezierCurveTo(17, -20, 0, -21, -3, -11);
        c.bezierCurveTo(-10, -14, -14, -6, -11, -1);
        c.quadraticCurveTo(-16, 1, -20, 6);
        c.closePath();
        c.fillStyle = '#fff';
        c.fill();
        c.strokeStyle = '#6a6f96';
        c.lineWidth = 2.6;
        c.stroke();
        c.restore();
      }
      break;
    }
    // 小爱心一颗接一颗往上冒
    case 'heart': {
      for (let i = 0; i < 4; i += 1) {
        const beat = (t * 0.62 + i * 0.27) % 1;
        if (t * 0.62 + i * 0.27 < 1 && i) continue;
        const r = 17 + ((i * 7) % 9);
        c.save();
        c.globalAlpha *= Math.min(1, beat * 7, (1 - beat) * 3);
        c.translate(side * (146 + ((i * 37) % 46)) + Math.sin(beat * 6 + i) * 9, -44 - beat * 150);
        c.rotate(Math.sin(beat * 5 + i * 2) * 0.24);
        c.scale((r / 20) * (0.7 + beat * 0.4), (r / 20) * (0.7 + beat * 0.4));
        c.beginPath();
        c.moveTo(0, 18);
        c.bezierCurveTo(-30, -2, -20, -24, -8, -20);
        c.quadraticCurveTo(-2, -18, 0, -11);
        c.quadraticCurveTo(2, -18, 8, -20);
        c.bezierCurveTo(20, -24, 30, -2, 0, 18);
        c.closePath();
        c.strokeStyle = '#c23a62';
        c.lineWidth = 4.4;
        c.stroke();
        c.fillStyle = '#ff7f9f';
        c.fill();
        c.fillStyle = 'rgba(255,255,255,.8)';
        c.beginPath();
        c.ellipse(-9, -11, 4, 2.6, -0.6, 0, TAU);
        c.fill();
        c.restore();
      }
      break;
    }
    // 侧发上的汗珠从耳下滑落，收小后消失。
    case 'sweat': {
      const slip = Math.min(1, t / 0.79) ** 2;
      const size = 0.78 * Math.min(1, t / 0.092) * (1 - 0.38 * slip);
      c.translate(side * (118 - 4.2 * slip), 51 + 19 * slip);
      c.scale(size * side, size * (1 + slip * 0.21));
      c.beginPath();
      c.moveTo(2, -26);
      c.bezierCurveTo(8, -12, 17, -4, 15, 8);
      c.bezierCurveTo(13, 20, -9, 21, -12, 8);
      c.bezierCurveTo(-14, -2, -2, -12, 2, -26);
      c.closePath();
      c.strokeStyle = '#3f7fb4';
      c.lineWidth = 4;
      c.stroke();
      const water = c.createLinearGradient(0, -22, 0, 17);
      water.addColorStop(0, '#589cdc');
      water.addColorStop(0.65, '#91d3ff');
      water.addColorStop(1, '#d0f2ff');
      c.fillStyle = water;
      c.fill();
      c.beginPath();
      c.moveTo(-7, 6);
      c.quadraticCurveTo(-6, 12, 1, 12.5);
      c.strokeStyle = 'rgba(255,255,255,.95)';
      c.lineWidth = 3.4;
      c.stroke();
      c.beginPath();
      c.ellipse(-3.2, -5.1, 2.1, 3.7, 0.36, 0, TAU);
      c.fillStyle = '#f3fcff';
      c.fill();
      break;
    }
    // 眨眼时飞出去的一颗星，后面拖着一道弧
    case 'star': {
      const out = 1 - (1 - Math.min(1, t * 2.6)) ** 3;
      const [sx, sy] = [side * (74 + out * 78), 4 - out * 46];
      c.strokeStyle = '#ffd566';
      c.lineWidth = 3.4;
      c.beginPath();
      c.moveTo(side * (66 + out * 16), 10 - out * 8);
      c.quadraticCurveTo(side * (92 + out * 22), 6 - out * 14, sx - side * 14, sy + 10);
      c.stroke();
      c.translate(sx, sy);
      c.rotate(side * (0.24 + (1 - out) * 2.4 + Math.sin(t * 5) * 0.08));
      c.scale(0.4 + 0.6 * out, 0.4 + 0.6 * out);
      c.beginPath();
      for (let i = 0; i < 10; i += 1) {
        const a = -Math.PI / 2 + (i * TAU) / 10;
        const r = i % 2 ? 8.4 : 18;
        c.lineTo(Math.cos(a) * r, Math.sin(a) * r);
      }
      c.closePath();
      c.strokeStyle = '#c98a1f';
      c.lineWidth = 5;
      c.stroke();
      c.strokeStyle = c.fillStyle = '#ffe07a';
      c.lineWidth = 2;
      c.fill();
      c.stroke();
      break;
    }
  }
  c.restore();
}
