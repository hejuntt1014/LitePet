/**
 * 存着反复用的画面：背景、图集、牌面、大字都只画一次。显存紧张或者从后台切回来时，
 * 浏览器可能把这些画布清空，不重画就一直黑着。存画面的地方在这里登记怎么重来。
 */
const again: (() => void)[] = [];

/** 画布被清空后要做的事：扔掉存着的，用到时会重画。只给一直在用的东西登记。 */
export const whenWiped = (redo: () => void): void => void again.push(redo);

export const redrawKept = (): void => again.forEach((redo) => redo());

let soon = 0;
/**
 * 盯着这块画布，它恢复了就把存着的全部重画。不能只盯主画面：断掉的时候它正好换了清晰度，
 * 浏览器就不再通知它。几十块会挨着恢复，等它们都好了只重画一次。
 */
export function watched(canvas: HTMLCanvasElement): HTMLCanvasElement {
  canvas.addEventListener('contextrestored', () => {
    clearTimeout(soon);
    soon = window.setTimeout(redrawKept, 60);
  });
  return canvas;
}

let probe: CanvasRenderingContext2D | null = null;

/** 不透明的画面变成全黑，就是被清空了。有的浏览器清空了不通知，只能看一眼。 */
export function wiped(image: HTMLCanvasElement | null): boolean {
  if (!image) return false;
  probe ??= document.createElement('canvas').getContext('2d', { willReadFrequently: true })!;
  probe.drawImage(image, image.width / 2, image.height / 2, 1, 1, 0, 0, 1, 1);
  const [r, g, b] = probe.getImageData(0, 0, 1, 1).data;
  return !r && !g && !b;
}
