import type { Card } from '@a3/core';

/** 手牌在屏幕上的位置，由界面层登记；自己出牌时，舞台上的牌从这里飞向桌面。 */
export const handRects = new Map<Card, DOMRect>();
