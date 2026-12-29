import { RANKS, SPADE_3, SPADE_A, rankOf, suitOf, type Card } from '@a3/core';

/**
 * 牌面：运行时画在一张图集上，53 格共用一个材质。
 * 想要的是牌桌上隔着两米也一眼认得出：左上角大点数，右下角大花色，人头牌是海边主题的徽章。
 */
export const CARD_W = 0.62;
export const CARD_H = 0.87;
export const CELL_W = 240;
export const CELL_H = 337;
export const ATLAS_COLUMNS = 9;
export const ATLAS_ROWS = 6;
export const BACK = 52;

// 100×100 画布上的花色轮廓，中心在 (50, 50)。
export const SUIT_PATHS = [
  'M50 4 C60 22 74 38 90 50 C74 62 60 78 50 96 C40 78 26 62 10 50 C26 38 40 22 50 4 Z',
  'M50 5 C63 5 73 15 73 28 C73 33 71 38 68 42 C72 40 76 39 79 39 C90 39 98 47 98 58 C98 69 89 77 78 77 C70 77 62 73 57 66 C58 78 62 88 70 95 L30 95 C38 88 42 78 43 66 C38 73 30 77 22 77 C11 77 2 69 2 58 C2 47 10 39 21 39 C24 39 28 40 32 42 C29 38 27 33 27 28 C27 15 37 5 50 5 Z',
  'M50 93 C20 70 4 53 4 33 C4 18 15 8 28 8 C38 8 46 14 50 23 C54 14 62 8 72 8 C85 8 96 18 96 33 C96 53 80 70 50 93 Z',
  'M50 5 C66 26 96 42 96 63 C96 75 87 83 76 83 C68 83 61 79 57 72 C58 82 62 90 70 96 L30 96 C38 90 42 82 43 72 C39 79 32 83 24 83 C13 83 4 75 4 63 C4 42 34 26 50 5 Z',
] as const;
export const SUIT_COLORS = [
  { main: '#ff7a1f', dark: '#e2470d', light: '#ffc27a' },
  { main: '#2c9c5c', dark: '#12693b', light: '#8be0a8' },
  { main: '#ff3f52', dark: '#cf1532', light: '#ffa0a4' },
  { main: '#3b3f63', dark: '#1d1f3c', light: '#9aa0cf' },
] as const;

type Ctx = CanvasRenderingContext2D;

function roundRect(c: Ctx, x: number, y: number, w: number, h: number, r: number): void {
  c.beginPath();
  c.roundRect(x, y, w, h, r);
}

function suitMark(c: Ctx, suit: number, x: number, y: number, size: number, glossy = true): void {
  const path = new Path2D(SUIT_PATHS[suit]);
  const color = SUIT_COLORS[suit];
  c.save();
  c.translate(x - size / 2, y - size / 2);
  c.scale(size / 100, size / 100);
  const fill = c.createLinearGradient(0, 0, 0, 100);
  fill.addColorStop(0, color.main);
  fill.addColorStop(1, color.dark);
  c.fillStyle = fill;
  c.fill(path);
  if (glossy) {
    c.clip(path);
    c.globalAlpha = 0.55;
    c.fillStyle = color.light;
    c.beginPath();
    c.ellipse(34, 26, 17, 10, -0.6, 0, Math.PI * 2);
    c.fill();
    c.globalAlpha = 0.18;
    c.beginPath();
    c.ellipse(50, 8, 70, 42, 0, 0, Math.PI * 2);
    c.fill();
  }
  c.restore();
}

/** 人头牌徽章。每个都画在以 (0,0) 为中心、约 120×130 的范围里。 */
const emblems: Record<string, (c: Ctx, suit: number) => void> = {
  // J：船舵
  J(c, suit) {
    const { main, dark, light } = SUIT_COLORS[suit];
    c.lineCap = 'round';
    for (let i = 0; i < 8; i += 1) {
      const a = (i * Math.PI) / 4;
      c.strokeStyle = '#a8642a';
      c.lineWidth = 13;
      c.beginPath();
      c.moveTo(Math.cos(a) * 14, Math.sin(a) * 14);
      c.lineTo(Math.cos(a) * 58, Math.sin(a) * 58);
      c.stroke();
      c.fillStyle = '#ffd36b';
      c.beginPath();
      c.arc(Math.cos(a) * 61, Math.sin(a) * 61, 8.5, 0, 7);
      c.fill();
      c.strokeStyle = '#7c431a';
      c.lineWidth = 2.5;
      c.stroke();
    }
    for (const [r, w, color] of [[40, 19, '#7c431a'], [40, 14, '#d98a3d'], [43, 3, '#ffd9a0']] as const) {
      c.strokeStyle = color;
      c.lineWidth = w;
      c.beginPath();
      c.arc(0, 0, r, 0, 7);
      c.stroke();
    }
    const g = c.createRadialGradient(-6, -7, 2, 0, 0, 22);
    g.addColorStop(0, light);
    g.addColorStop(0.5, main);
    g.addColorStop(1, dark);
    c.fillStyle = g;
    c.beginPath();
    c.arc(0, 0, 20, 0, 7);
    c.fill();
    c.strokeStyle = '#fff';
    c.lineWidth = 3;
    c.stroke();
  },
  // Q：珍珠贝
  Q(c, suit) {
    const { main, dark, light } = SUIT_COLORS[suit];
    const shell = (flip: number) => {
      c.save();
      c.scale(1, flip);
      const g = c.createLinearGradient(0, -58, 0, 8);
      g.addColorStop(0, light);
      g.addColorStop(0.55, main);
      g.addColorStop(1, dark);
      c.beginPath();
      c.moveTo(0, 8);
      for (let i = 0; i <= 6; i += 1) {
        const a = Math.PI + (Math.PI * i) / 6;
        const b = Math.PI + (Math.PI * (i + 0.5)) / 6;
        const x = Math.cos(a) * 58;
        const y = Math.sin(a) * 54;
        if (i === 0) c.quadraticCurveTo(-52, 6, x, y);
        if (i < 6) c.quadraticCurveTo(Math.cos(b) * 74, Math.sin(b) * 68, Math.cos(a + Math.PI / 6) * 58, Math.sin(a + Math.PI / 6) * 54);
      }
      c.quadraticCurveTo(52, 6, 0, 8);
      c.fillStyle = g;
      c.fill();
      c.lineJoin = 'round';
      c.strokeStyle = dark;
      c.lineWidth = 3.5;
      c.stroke();
      c.strokeStyle = 'rgba(255,255,255,.65)';
      c.lineWidth = 3;
      for (let i = 1; i < 6; i += 1) {
        const a = Math.PI + (Math.PI * i) / 6;
        c.beginPath();
        c.moveTo(0, 2);
        c.lineTo(Math.cos(a) * 50, Math.sin(a) * 46);
        c.stroke();
      }
      c.restore();
    };
    c.save();
    c.translate(0, 26);
    c.scale(0.98, 0.52);
    shell(-1);
    c.restore();
    c.save();
    c.translate(0, 8);
    shell(1);
    c.restore();
    const g = c.createRadialGradient(-7, 16, 2, 0, 22, 22);
    g.addColorStop(0, '#fff');
    g.addColorStop(0.6, '#fff3f6');
    g.addColorStop(1, '#d9b8cf');
    c.fillStyle = g;
    c.beginPath();
    c.arc(0, 23, 20, 0, 7);
    c.fill();
    c.strokeStyle = '#c294b3';
    c.lineWidth = 2.5;
    c.stroke();
    c.fillStyle = '#fff';
    c.beginPath();
    c.ellipse(-7, 15, 6, 4, -0.6, 0, 7);
    c.fill();
  },
  // K：皇冠
  K(c, suit) {
    const { main, dark, light } = SUIT_COLORS[suit];
    const body = new Path2D('M-56 -18 L-30 6 L0 -46 L30 6 L56 -18 L46 40 Q0 52 -46 40 Z');
    const g = c.createLinearGradient(0, -46, 0, 46);
    g.addColorStop(0, '#fff0a8');
    g.addColorStop(0.45, '#ffc93d');
    g.addColorStop(1, '#ee8f12');
    c.lineJoin = 'round';
    c.strokeStyle = '#a65a08';
    c.lineWidth = 7;
    c.stroke(body);
    c.fillStyle = g;
    c.fill(body);
    c.save();
    c.clip(body);
    c.fillStyle = 'rgba(255,255,255,.4)';
    c.beginPath();
    c.ellipse(-20, -6, 30, 22, 0.6, 0, 7);
    c.fill();
    c.restore();
    const band = new Path2D('M-47 24 Q0 36 47 24 L45 42 Q0 53 -45 42 Z');
    c.fillStyle = dark;
    c.fill(band);
    for (const [x, y, r] of [[-56, -20, 9], [0, -50, 11], [56, -20, 9]] as const) {
      const p = c.createRadialGradient(x - 3, y - 4, 1, x, y, r);
      p.addColorStop(0, '#fff');
      p.addColorStop(0.35, light);
      p.addColorStop(1, main);
      c.fillStyle = p;
      c.beginPath();
      c.arc(x, y, r, 0, 7);
      c.fill();
      c.strokeStyle = '#a65a08';
      c.lineWidth = 2.5;
      c.stroke();
    }
    for (const x of [-26, 0, 26]) {
      c.fillStyle = x ? '#fff3c4' : light;
      c.beginPath();
      c.ellipse(x, 36 + (x ? -2 : 0), 6, 5, 0, 0, 7);
      c.fill();
    }
    suitMark(c, suit, 0, 4, 34);
  },
};

export function drawFace(c: Ctx, card: Card): void {
  const rank = rankOf(card);
  const suit = suitOf(card);
  const name = RANKS[rank];
  const color = SUIT_COLORS[suit];
  const special = card === SPADE_3 || card === SPADE_A;
  const paper = c.createLinearGradient(0, 0, 0, CELL_H);
  paper.addColorStop(0, special ? '#fffbe6' : '#ffffff');
  paper.addColorStop(1, special ? '#ffe6a0' : '#eef4fb');
  c.fillStyle = paper;
  c.fillRect(0, 0, CELL_W, CELL_H);

  if (special) {
    // 身份牌：放射金光 + 双线金框
    c.save();
    c.translate(CELL_W * 0.6, CELL_H * 0.62);
    for (let i = 0; i < 20; i += 1) {
      c.rotate(Math.PI / 10);
      c.fillStyle = 'rgba(255,190,40,.17)';
      c.beginPath();
      c.moveTo(0, 0);
      c.lineTo(260, -20);
      c.lineTo(260, 20);
      c.fill();
    }
    c.restore();
    const gold = c.createLinearGradient(0, 0, CELL_W, CELL_H);
    gold.addColorStop(0, '#ffe894');
    gold.addColorStop(0.3, '#f5a91c');
    gold.addColorStop(0.5, '#fff2b5');
    gold.addColorStop(0.72, '#f0a014');
    gold.addColorStop(1, '#ffe187');
    c.strokeStyle = gold;
    c.lineWidth = 17;
    roundRect(c, 8, 8, CELL_W - 16, CELL_H - 16, 21);
    c.stroke();
    c.strokeStyle = '#c67c0c';
    c.lineWidth = 2;
    roundRect(c, 17, 17, CELL_W - 34, CELL_H - 34, 14);
    c.stroke();
  } else {
    c.strokeStyle = 'rgba(120,146,190,.55)';
    c.lineWidth = 5;
    roundRect(c, 2, 2, CELL_W - 4, CELL_H - 4, 24);
    c.stroke();
  }

  // 左上角：点数 + 小花色。叠牌时只露这一条。
  const x = special ? 60 : 53;
  const top = special ? 26 : 14;
  c.textAlign = 'center';
  c.textBaseline = 'alphabetic';
  c.fillStyle = color.dark;
  c.font = `800 ${name === '10' ? 88 : 104}px "Baloo 2", "Arial Rounded MT Bold", system-ui, sans-serif`;
  if (name === '10') {
    c.save();
    c.translate(x + 1, top + 74);
    c.scale(0.86, 1.06);
    c.fillText('10', 0, 0);
    c.restore();
  } else c.fillText(name, x, top + 77);
  suitMark(c, suit, x, top + 118, 52, false);

  const cx = CELL_W * 0.6;
  const cy = CELL_H * 0.665;
  if (name in emblems) {
    c.save();
    c.translate(cx, cy);
    c.scale(1.2, 1.2);
    emblems[name](c, suit);
    c.restore();
  } else if (special) {
    suitMark(c, suit, cx, cy + 2, 158);
    c.fillStyle = '#ffd34d';
    c.font = '800 66px "Baloo 2", system-ui, sans-serif';
    c.lineJoin = 'round';
    c.strokeStyle = '#7a4300';
    c.lineWidth = 10;
    c.strokeText(name, cx, cy + 34);
    c.fillText(name, cx, cy + 34);
  } else suitMark(c, suit, cx + 2, cy + 6, name === 'A' ? 166 : 138);
}

export function drawBack(c: Ctx): void {
  c.fillStyle = '#ffffff';
  c.fillRect(0, 0, CELL_W, CELL_H);
  const g = c.createLinearGradient(0, 0, CELL_W, CELL_H);
  g.addColorStop(0, '#3fc4ff');
  g.addColorStop(0.5, '#1c86ee');
  g.addColorStop(1, '#5a5cf0');
  c.fillStyle = g;
  roundRect(c, 13, 13, CELL_W - 26, CELL_H - 26, 18);
  c.fill();
  c.save();
  c.clip();
  // 青海波纹
  c.lineWidth = 3;
  for (let row = 0; row < 14; row += 1) {
    for (let col = -1; col < 6; col += 1) {
      const x = col * 48 + (row % 2) * 24 + 12;
      const y = row * 26 + 26;
      for (const r of [24, 16, 8]) {
        c.strokeStyle = `rgba(255,255,255,${r === 24 ? 0.28 : 0.17})`;
        c.beginPath();
        c.arc(x, y, r, Math.PI, 0);
        c.stroke();
      }
    }
  }
  c.restore();
  c.strokeStyle = 'rgba(255,255,255,.75)';
  c.lineWidth = 3;
  roundRect(c, 21, 21, CELL_W - 42, CELL_H - 42, 12);
  c.stroke();
  // 中央徽章
  const cx = CELL_W / 2;
  const cy = CELL_H / 2;
  c.fillStyle = '#fff';
  c.beginPath();
  c.arc(cx, cy, 58, 0, 7);
  c.fill();
  const badge = c.createRadialGradient(cx - 16, cy - 20, 6, cx, cy, 54);
  badge.addColorStop(0, '#ffe680');
  badge.addColorStop(1, '#ff9d1e');
  c.fillStyle = badge;
  c.beginPath();
  c.arc(cx, cy, 50, 0, 7);
  c.fill();
  c.textAlign = 'center';
  c.textBaseline = 'middle';
  c.font = '800 62px "Baloo 2", system-ui, sans-serif';
  c.lineJoin = 'round';
  c.strokeStyle = '#b3500a';
  c.lineWidth = 11;
  c.strokeText('A3', cx, cy + 6);
  c.fillStyle = '#fff';
  c.fillText('A3', cx, cy + 6);
}

export function drawAtlas(): HTMLCanvasElement {
  const canvas = document.createElement('canvas');
  canvas.width = CELL_W * ATLAS_COLUMNS;
  canvas.height = CELL_H * ATLAS_ROWS;
  const c = canvas.getContext('2d')!;
  for (let i = 0; i <= BACK; i += 1) {
    c.save();
    c.translate((i % ATLAS_COLUMNS) * CELL_W, Math.floor(i / ATLAS_COLUMNS) * CELL_H);
    c.beginPath();
    c.rect(0, 0, CELL_W, CELL_H);
    c.clip();
    if (i === BACK) drawBack(c);
    else drawFace(c, i);
    c.restore();
  }
  // 最后一格留作侧边的纯白。
  c.fillStyle = '#f4f8ff';
  c.fillRect((BACK + 1) % ATLAS_COLUMNS * CELL_W, Math.floor((BACK + 1) / ATLAS_COLUMNS) * CELL_H, CELL_W, CELL_H);
  return canvas;
}
