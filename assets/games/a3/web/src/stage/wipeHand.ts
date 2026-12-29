import type { Skin } from './hands.ts';

/** 侧握时用食指靠近眼角，腕口顺着前臂。 */
export const WIPE = { at: [0, 0], size: 1.38, tip: [13, -24], axis: -90 } as const;

export function drawWipeHand(
  c: CanvasRenderingContext2D,
  left: boolean,
  scale: number,
  skin: Skin,
  t: (color: string) => string,
  wrist: number,
): void {
  scale *= WIPE.size;
  const r = wrist ? wrist / scale : 9.5;
  const width = skin.width / scale;
  const fill = t(skin.fill), shade = t(skin.shade), line = t(skin.line);
  c.save();
  c.scale(left ? scale : -scale, scale);
  c.lineCap = 'butt';
  c.lineJoin = 'round';

  // 从小指侧到食指侧是一道完整的手背弧线。并拢的指节只在内侧起伏。
  const hand = new Path2D();
  hand.moveTo(-r, 0.35);
  hand.bezierCurveTo(-r, -5.4, -6.7, -15.1, -1.3, -20.1);
  hand.bezierCurveTo(2.5, -23.8, 8.1, -24.9, 13, -24.5);
  hand.bezierCurveTo(18, -24.2, 21.5, -22.4, 20.9, -18.8);
  hand.bezierCurveTo(23.6, -17.4, 24.4, -14.8, 23.1, -12.6);
  hand.bezierCurveTo(23.9, -9.6, 20.9, -7, 17.9, -5.6);
  hand.bezierCurveTo(14.8, -3.3, r, -3.2, r, 0.35);
  c.strokeStyle = line;
  c.lineWidth = width * 2;
  c.stroke(hand);
  c.fillStyle = fill;
  c.fill(hand);
  c.clip(hand);

  const alpha = c.globalAlpha;
  const rim = c.createLinearGradient(0, 0, 0, -16);
  rim.addColorStop(0, shade + '00');
  rim.addColorStop(1, shade);
  c.globalAlpha = alpha * 0.4;
  c.strokeStyle = rim;
  c.lineWidth = 4.4;
  c.stroke(hand);

  // 拇指收在四指下，指腹的阴影沿着短褶线向掌侧收拢。
  c.fillStyle = shade;
  c.globalAlpha = alpha * 0.7;
  c.fill(new Path2D('M3.3 -10 Q6.4 -5.6 9 -7 L13.1 -9 L17.8 -11.8 L23 -13.7 Q22.1 -11.3 18 -10.4 Q16 -7.9 13.6 -7.8 Q10 -5.2 6.7 -5.2 Q3.4 -6.8 3.3 -10 M5.7 -2 Q9.6 -3.6 17.4 -5.3 Q10.3 -1.4 7.9 2Z'));
  c.lineCap = 'round';
  c.strokeStyle = line;
  c.globalAlpha = alpha * 0.58;
  c.lineWidth = Math.min(1.5, width * 0.72);
  c.stroke(new Path2D('M4.1 -10 Q6.1 -6.2 8.6 -7.1 Q11.5 -7.7 13.1 -9 Q15.7 -9.4 17.9 -11.6 Q20.6 -11.5 23 -13.7 M10.6 -13.6 Q12.8 -11.3 13.1 -9 M15.4 -18.1 Q18 -15.9 17.9 -11.6'));
  c.restore();
}
