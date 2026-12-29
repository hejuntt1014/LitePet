import type { Card } from '@a3/core';
import { ATLAS_COLUMNS, BACK, CARD_H, CARD_W, CELL_H, CELL_W, drawAtlas, drawFace } from './atlas.ts';
import { whenWiped } from './kept.ts';
import { Turn, Vec, cross, type Camera } from './space.ts';

export { CARD_H, CARD_W, SUIT_COLORS, SUIT_PATHS } from './atlas.ts';

/** 53 张圆角牌面，画在一张图集上；牌在场景里当成一块平板来贴。 */
let atlas: HTMLCanvasElement | null = null;
let small: HTMLCanvasElement | null = null;

/** 字体到货后重画一遍。 */
export function drawDeck(): void {
  const source = drawAtlas();
  const canvas = document.createElement('canvas');
  canvas.width = source.width;
  canvas.height = source.height;
  const c = canvas.getContext('2d')!;
  c.beginPath();
  for (let i = 0; i <= BACK; i += 1) c.roundRect((i % ATLAS_COLUMNS) * CELL_W + 1, Math.floor(i / ATLAS_COLUMNS) * CELL_H + 1, CELL_W - 2, CELL_H - 2, 24);
  c.clip();
  c.drawImage(source, 0, 0);
  atlas = canvas;
  // 缩略版：远处的牌直接缩太多会发虚
  small = document.createElement('canvas');
  small.width = canvas.width / 2.5;
  small.height = canvas.height / 2.5;
  const s = small.getContext('2d')!;
  s.imageSmoothingQuality = 'high';
  s.drawImage(canvas, 0, 0, small.width, small.height);
}

function stamp(c: CanvasRenderingContext2D, cell: number, x: number, y: number, w: number, h: number, tiny: boolean): void {
  if (!atlas) drawDeck();
  const image = tiny ? small! : atlas!;
  const k = tiny ? 1 / 2.5 : 1;
  c.drawImage(image, (cell % ATLAS_COLUMNS) * CELL_W * k, Math.floor(cell / ATLAS_COLUMNS) * CELL_H * k, CELL_W * k, CELL_H * k, x, y, w, h);
}

export const drawCardBack = (c: CanvasRenderingContext2D, x: number, y: number, w: number, h: number): void => stamp(c, BACK, x, y, w, h, true);
export const drawCardFace = (c: CanvasRenderingContext2D, card: Card, x: number, y: number, w: number, h: number): void => stamp(c, card, x, y, w, h, true);

/** 特写里用的大牌面：图集放大会糊，单独画一张。 */
export function bigCard(card: Card, width: number): HTMLCanvasElement {
  const canvas = document.createElement('canvas');
  const k = width / CELL_W;
  [canvas.width, canvas.height] = [Math.ceil(width), Math.ceil(CELL_H * k)];
  const c = canvas.getContext('2d')!;
  c.scale(k, k);
  c.beginPath();
  c.roundRect(1, 1, CELL_W - 2, CELL_H - 2, 24);
  c.clip();
  drawFace(c, card);
  return canvas;
}

/** 场景里的一张牌。 */
export interface CardSprite {
  card: Card;
  at: Vec;
  turn: Turn;
  scale: number;
  visible: boolean;
}

const blank = (paint: (c: CanvasRenderingContext2D) => void): HTMLCanvasElement => {
  const canvas = document.createElement('canvas');
  [canvas.width, canvas.height] = [CELL_W / 2, CELL_H / 2];
  paint(canvas.getContext('2d')!);
  return canvas;
};
let edge: HTMLCanvasElement | null = null;
let blot: HTMLCanvasElement | null = null;
whenWiped(() => (atlas = small = edge = blot = null));

/** 牌面朝镜头时画正面，背对时画牌背。透视的收分很小，按平行四边形贴即可；底下露一线纸边，有厚度。 */
export function drawCard(c: CanvasRenderingContext2D, camera: Camera, { card, at, turn, scale }: CardSprite): void {
  const o = camera.project(at);
  const right = camera.project(turn.apply(CARD_W / 2, 0, 0).scale(scale).add(at));
  const up = camera.project(turn.apply(0, CARD_H / 2, 0).scale(scale).add(at));
  const [ax, ay, bx, by] = [right.x - o.x, right.y - o.y, o.x - up.x, o.y - up.y];
  const front = ax * by - ay * bx > 0;
  edge ??= blank((e) => {
    e.fillStyle = '#93a3bd';
    e.beginPath();
    e.roundRect(1, 1, CELL_W / 2 - 2, CELL_H / 2 - 2, 12);
    e.fill();
  });
  c.save();
  c.translate(o.x, o.y + 0.013 * o.scale);
  c.transform(ax, ay, bx, by, 0, 0);
  c.drawImage(edge, -1, -1, 2, 2);
  c.restore();
  c.save();
  c.transform(ax, ay, bx, by, o.x, o.y);
  // 牌背朝向镜头时横轴反转，抵消镜像，和手里牌背的字同向。
  if (!front) c.scale(-1, 1);
  stamp(c, front ? card : BACK, -1, -1, 2, 2, Math.hypot(ax, ay) < 40);
  c.restore();
}

/** 画面上看着是个平行四边形的牌，其实是怎么斜着的：right、down 是它的横边和竖边（米，y 向下），牌头往里倒。朝向相对镜头。 */
export function tiltOf([ax, ay]: readonly number[], [bx, by]: readonly number[]): { turn: Turn; scale: number } {
  const right = new Vec(ax! / CARD_W, -ay! / CARD_W);
  const up = new Vec(-bx! / CARD_H, by! / CARD_H);
  const [p, q, d] = [right.dot(right), up.dot(up), right.dot(up)];
  // 横边竖边本来一样长（按牌的比例）又互相垂直，照这个反推牌有多大、朝里歪了多少
  const scale = Math.sqrt((p + q + Math.hypot(p - q, 2 * d)) / 2);
  right.scale(1 / scale);
  up.scale(1 / scale);
  up.z = -Math.sqrt(Math.max(0, 1 - up.dot(up)));
  right.z = up.z < -0.01 ? -(right.x * up.x + right.y * up.y) / up.z : Math.sqrt(Math.max(0, 1 - right.dot(right)));
  return { turn: Turn.from(right, up, cross(right, up)), scale };
}

/** 牌投在桌面上的影子：飞得越高越淡越散。 */
export function drawShadow(c: CanvasRenderingContext2D, camera: Camera, { at, turn, scale }: CardSprite, ground: number): void {
  const high = Math.max(0, at.y - ground);
  const dark = 0.5 * (1 - high / 1.5);
  if (dark <= 0.02) return;
  blot ??= blank((b) => {
    // 只要影子不要本体：本体画到画布外面去
    b.shadowColor = '#24102a';
    b.shadowBlur = 16;
    b.shadowOffsetX = CELL_W;
    b.fillRect(18 - CELL_W, 18, CELL_W / 2 - 36, CELL_H / 2 - 36);
  });
  const spot = at.clone().setY(ground);
  spot.x += 0.025 + high * 0.12;
  spot.z += 0.03 + high * 0.1;
  const flat = (x: number, y: number) => camera.project(turn.apply(x, y, 0).scale(scale * (1.18 + high * 0.35)).setY(0).add(spot));
  const [o, right, up] = [camera.project(spot), flat(CARD_W / 2, 0), flat(0, CARD_H / 2)];
  c.save();
  c.globalAlpha *= dark;
  c.transform(right.x - o.x, right.y - o.y, o.x - up.x, o.y - up.y, o.x, o.y);
  c.drawImage(blot, -1, -1, 2, 2);
  c.restore();
}
