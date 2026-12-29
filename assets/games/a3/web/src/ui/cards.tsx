import type { CSSProperties } from 'react';
import { cardLabel, type Card } from '@a3/core';
import { ATLAS_COLUMNS, ATLAS_ROWS, drawAtlas } from '../stage/atlas.ts';

/** 界面里的牌和桌上的牌用同一张图集，两边看起来是同一副牌。 */
let ready: Promise<void> | null = null;
export function prepareCards(): Promise<void> {
  ready ??= (async () => {
    await Promise.race([Promise.all([document.fonts.load('800 64px "Baloo 2"')]), new Promise((resolve) => setTimeout(resolve, 2500))]).catch(() => undefined);
    const blob = await new Promise<Blob | null>((resolve) => drawAtlas().toBlob(resolve, 'image/webp', 0.92));
    if (!blob) throw new Error('牌面图集导不出来');
    // 沙盒只允许 data: 图片。异步编码整副牌，给开场动画留出主线程。
    const atlas = await new Promise<string>((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(reader.result as string);
      reader.onerror = () => reject(reader.error);
      reader.readAsDataURL(blob);
    });
    document.documentElement.style.setProperty('--atlas', `url("${atlas}")`);
    document.documentElement.classList.add('drawn');
  })();
  return ready;
}

export const cellStyle = (card: Card): CSSProperties => ({
  backgroundSize: `${ATLAS_COLUMNS * 100}% ${ATLAS_ROWS * 100}%`,
  backgroundPosition: `${((card % ATLAS_COLUMNS) / (ATLAS_COLUMNS - 1)) * 100}% ${(Math.floor(card / ATLAS_COLUMNS) / (ATLAS_ROWS - 1)) * 100}%`,
});

/** 只看不点的小牌。 */
export const MiniCard = ({ card }: { card: Card }) => <i className="mini-card" style={cellStyle(card)} role="img" aria-label={cardLabel(card)} />;
export const MiniCards = ({ cards }: { cards: readonly Card[] }) => (
  <span className="mini-cards" style={{ '--n': cards.length } as CSSProperties}>
    {cards.map((card) => (
      <MiniCard key={card} card={card} />
    ))}
  </span>
);
