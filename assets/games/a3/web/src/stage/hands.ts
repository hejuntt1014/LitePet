import type { Point } from './bend.ts';
import { gesturePalms, naturalCup, naturalOffer, naturalPalm, naturalPoint, naturalWaist, naturalWipe, openRefusal, openWave, scratchPaths, scratchTip, wristPath, SCRATCH_AXIS, type GestureHand } from './gestureHands.ts';
import type { ScratchMotion } from './scratch.ts';
import { drawWipeHand, WIPE } from './wipeHand.ts';

export type Hand = GestureHand | 'stillFar' | 'stillNear' | 'mittFar' | 'mittNear' | 'rest' | 'airy' | 'offer' | 'card' | 'pinch' | 'low' | 'toss' | 'tray' | 'limp' | 'open' | 'touch' | 'hip' | 'wave' | 'fist' | 'wipe' | 'point' | 'thumb' | 'cheek' | 'chin' | 'grip';

// 手势在原画中的腕点、触碰点和牌的四角。腕部求解和出牌共用这些坐标。
interface Drawing {
  at: Point;
  size: number;
  right?: true;
  tip?: Point;
  card?: readonly [Point, Point, Point, Point];
}
const HANDS: Record<Hand, Drawing> = {
  scratch: { at: [0, 0], size: 1, tip: [32, -37] },
  tap: { at: [0, 0], size: 1, tip: [23, -48] },
  pick: { at: [0, 0], size: 1, tip: [40, 10] },
  startled: { at: [0, 0], size: 1 },
  cheer: { at: [0, 0], size: 1, tip: [0, -41] },
  refuse: { at: [0, 0], size: 1 },
  tuck: { at: [0, 0], size: 1 },
  wipe: { ...WIPE, at: [...WIPE.at], tip: [...WIPE.tip] },
  stillFar: { at: [76, 475], size: 1 },
  stillNear: { at: [307, 476], size: 1, right: true },
  mittFar: { at: [61.5, 480.5], size: 1 },
  mittNear: { at: [317, 485], size: 1, right: true },
  rest: { at: [344, 331], size: 1, right: true },
  airy: { at: [1238, 308], size: 1, right: true },
  offer: { at: [357, 757], size: 1.02, right: true },
  card: { at: [1043, 275], size: 1, card: [[1034.6, 224], [1073, 217.4], [1086.4, 266], [1049, 273]] },
  pinch: { at: [611, 271], size: 1, card: [[567, 230.6], [604, 237.6], [639.5, 275.6], [602.4, 268.6]] },
  low: { at: [179, 301], size: 1, card: [[176, 290], [213.5, 314.5], [224, 339], [186.5, 314.5]] },
  toss: { at: [1474, 258], size: 1 },
  tray: { at: [176, 711], size: 1, card: [[108, 621], [159, 612], [171, 665], [119, 677]] },
  limp: { at: [628, 699], size: 1, tip: [676, 738], card: [[604, 771], [641, 752], [684, 807], [648, 826]] },
  open: { at: [1046, 735], size: 1 },
  touch: { at: [1503, 688], size: 1, tip: [1526.5, 636] },
  hip: { at: [1645, 745], size: 1.02, right: true, tip: [1619, 751] },
  wave: { at: [957, 108], size: 1.12 },
  fist: { at: [361, 497], size: 1.14, tip: [342, 479] },
  thumb: { at: [100, 100], size: 1.12, tip: [90.5, 65.8] },
  point: { at: [351, 111], size: 1.2 },
  cheek: { at: [0, 0], size: 1, tip: [-13, -42] },
  chin: { at: [0, 0], size: 1, tip: [-1, -28] },
  grip: { at: [1098, 229], size: 1.06, right: true, tip: [1083, 222] },
};

export interface Skin {
  natural?: boolean;
  fill: string;
  shade: string;
  line: string;
  /** 线条多粗，画稿单位。 */
  width: number;
}

/** 从腕点指向掌心的角度（度），与各手势的原始画稿同向。指尖和掌心不一定同向。 */
const PALM_AXIS: Record<Hand, number> = {
  scratch: SCRATCH_AXIS, tap: -72, pick: -12, startled: -90, cheer: -90, refuse: -90, tuck: 90,
  stillFar: 131, stillNear: 49, mittFar: 148, mittNear: 32,
  rest: 48, airy: -4, offer: 9, card: -112, pinch: -116, low: 42, toss: -146,
  tray: -154, limp: 28, open: 136, touch: -64, hip: 157, wave: -109,
  fist: -140, wipe: WIPE.axis, thumb: -137, point: -134, cheek: -90, chin: -90, grip: -159,
};

export function palmAxis(name: Hand, left: boolean, natural = false): number {
  let angle = PALM_AXIS[name];
  if (natural) {
    if (name === 'stillFar') angle = 135;
    if (name === 'stillNear') angle = 45;
    if (name === 'wave') angle = -105;
    if (name === 'open') angle = 135;
  }
  return ((left === !!HANDS[name].right ? 180 - angle : angle) * Math.PI) / 180;
}


/** 手腕中心为原点，掌轴向上。edge 从小指侧腕口沿指尖到拇指侧腕口；
 * 掌背朝外时拇指在另一边。起止两段按小臂实际粗细补成圆弧。
 */
interface Palm {
  light?: string;
  fold?: string;
  edge: string;
  crease: string;
  shade: string;
  /** 夹牌时覆在牌面上的手指。 */
  front?: { edge: string; crease: string };
}

const fan: Palm = {
  edge: 'C-14 -13 -16 -18 -19.2 -24.8 C-22 -31 -31 -38 -27 -41 C-23 -44 -15 -30 -13 -31 C-13 -33 -20 -51 -17 -54 C-12 -58 -9 -42 -5 -36 C-3 -34 -5 -58 -2 -61 C4 -65 2 -45 4 -37 C5 -33 11 -56 14 -56 C21 -57 13 -35 14 -28 C15 -25 20 -37 27 -34 C32 -30 22 -25 19 -15 Q16 -10 14 -8',
  shade: 'M7 -7Q-1 -15 12 -26Q10 -17 14 -14Q10 -8 7 -7M-11 -27Q-8 -32 0 -29L6 -25Q-3 -28 -11 -23Z',
  crease: 'M7 -8Q3 -14 10 -22M-11 -24Q-8 -26 -4 -26',
};

// 放松下垂时手背朝外，拇指贴近掌侧，食指、中指略弯曲。
const relaxed: Palm = {
  edge: 'C-14 -13 -18 -22 -18.4 -31 C-18.5 -38 -21 -47 -17.4 -49 C-14 -51 -11.1 -47 -10 -40 Q-9.4 -36 -8.8 -34 C-7 -42 -9 -52 -9 -57 C-9 -61 -5.8 -63 -3.2 -60.5 Q-.9 -65 3.1 -62.2 Q5 -61 5.5 -58 C8 -60 10.6 -58.1 11.4 -55 Q12 -53 12 -50.5 C15.1 -53 17.5 -50 17.8 -46 C19 -31 16.8 -21 14.6 -13 Q13.5 -10 12 -8',
  shade: 'M-16 -44Q-9 -34 -9 -29L-6 -36Q-3 -47 -6 -57L-9 -58L-8 -43L-9 -34Z M6 -58Q9 -48 6 -39Q8 -44 9 -54Z',
  crease: 'M-10.3 -30.5Q-9 -31 -8.8 -34 M-3.2 -60.5Q-.6 -50 -1.8 -39 M5.5 -58Q7.1 -48 5.4 -39 M12 -50.5Q12.5 -44 11 -39.5',
};

const folded: Palm = {
  edge: 'C-14.5 -11 -17.4 -16 -16.8 -20 Q-16 -23.8 -13 -24.2 Q-12.8 -28.4 -8.6 -28 Q-7.8 -31.7 -3.2 -30.4 Q-.7 -32.2 3 -30.3 C6 -30.5 10.8 -27.2 11.5 -23 Q17 -19 14.5 -12 L12 -8',
  shade: 'M-15 -18Q-10 -14 -4 -16L3 -19L7 -25Q8 -19 12 -17Q5 -11 -4 -12Z M-10 -27L-9 -19L-6 -18Z',
  crease: 'M-13 -24.2Q-10 -22.5 -10.3 -19 M-8.6 -28Q-6 -25 -6.5 -20 M-3.2 -30.4Q-.3 -27 -1.2 -21 M11.5 -23Q8 -25 5.2 -22L.2 -18 C-1.8 -16 1.4 -13.4 4 -15L8.2 -17.7 M-9.6 -17.8Q-5 -15.2 -1 -17',
};

const cupped: Palm = {
  // 微弯的指腹沿脸颊外缘往上收，拇指藏在下颌后方。
  edge: 'C-14.9 -12.2 -19 -18.8 -19.5 -26.4 C-20.4 -30.2 -20.4 -37 -19.1 -39.2 Q-18.4 -41.2 -16.8 -41.2 C-15.7 -44.7 -12.1 -44.7 -11 -41.4 C-9 -42.4 -6.9 -40.9 -6.3 -37.7 Q-5 -29.5 -.8 -26.5 C4.4 -22.6 11 -20.5 11.7 -15 Q12 -11 10.3 -8',
  shade: 'M-19 -34 Q-17.5 -20 -10.1 -17.1 Q-13.6 -19.5 -17 -33Z M-11 -41.4Q-11 -31 -5.1 -27.9L-8.1 -35Z M6 -21Q10 -19 11 -13L9 -18Z',
  crease: 'M-16.8 -41.2Q-17.6 -34 -13.4 -26.3 M-11 -41.4 Q-10.6 -34.1 -6.8 -29.4 M-19.1 -39.2Q-20.2 -35.5 -18.2 -30.1',
};

// 拳背托在下巴下方，指节向脸侧卷起。
const chinRest: Palm = {
  edge: 'C-11.7 -15 -11.9 -21.1 -9 -25.6 Q-7.1 -29.3 -3.1 -28.5 Q-.1 -29.3 2.2 -27.7 Q7.9 -28.8 10.4 -25.3 C13.4 -24.8 15.4 -21.1 14 -18.7 Q17.1 -15.8 15.9 -12.5 Q17.7 -8.8 14.3 -6.5 Q13.7 -5 11.4 -6.7',
  shade: 'M10.4 -25.3Q10.5 -22 5 -21.7Q10 -21.3 14 -19.1Z M14 -18.7Q11 -16.7 6 -17.6Q11 -15.6 15.9 -12.5Z M15.7 -12.4Q11.8 -11 10 -6.5Q13 -11.9 16 -8.3Z',
  crease: 'M10.4 -25.3Q7.3 -25.8 5.8 -25 M14 -18.7Q10.9 -20.3 6.1 -19.8 M15.9 -12.5Q13.4 -14.2 10.2 -13.9 M11.4 -6.7Q12.9 -8.4 12.1 -10.2',
};

const restSmall: Palm = {
  edge: 'C-14 -14 -19 -22 -18 -30 C-17.6 -39 -13.4 -42 -10.4 -36 Q-8 -32 -7.3 -30 C-7 -37 -10 -49 -5.6 -52 Q-3.2 -54 -1 -51.6 Q4.1 -55.4 7.1 -50 Q12.6 -51 13.1 -45.5 C17.3 -45.7 18 -41.5 17.9 -36 Q17 -18 12.7 -8',
  shade: 'M-17 -33Q-9 -25 -5 -21L-7.3 -30Q-8 -27 -12 -28Z M8 -48Q12 -41 10.2 -31L9.3 -36Z',
  crease: 'M-7.3 -30Q-7 -27.8 -6 -26M-1 -51.6Q1 -44 0 -37 M7.1 -50Q9.2 -43 8 -36 M13.1 -45.5Q14 -40 13 -36',
};

/** 收拢的食指贴在中指上，先转出指节，再把指腹送直。 */
function pointEdge(progress: number): string {
  const bend = Math.min(1, Math.max(0, progress));
  const extend = bend * (0.54 + 0.46 * bend);
  const mix = (from: number, to: number) => from + (to - from) * extend;
  return 'C-13.8 -10 -19.6 -12.5 -20.7 -19.1 Q-21.8 -22.5 -20.2 -26.1 C-25.1 -31 -24 -37.5 -20.6 -40.9 Q-18.9 -43 -16.3 -43.3 C-14.3 -46.1 -10 -46.6 -7.6 -45.2 Q-2.3 -46.1 .9 -42.9'
    + ` C${mix(3.9, 1.6)} ${mix(-41.5, -49)} ${mix(2.6, 1.1)} ${mix(-43.3, -57.6)} ${mix(1, 2.1)} ${mix(-45.2, -63.2)}`
    + ` C${mix(-1.2, 3.4)} ${mix(-49.5, -71.2)} ${mix(5.8, 13)} ${mix(-53.5, -72.1)} 15 ${mix(-47.6, -64.1)}`
    + ` C${mix(17.6, 17.1)} ${mix(-45.3, -56.8)} ${mix(19.4, 17.4)} ${mix(-42, -48.3)} 20.6 -38.5`
    + ' C23.2 -29.7 22 -17.4 15.9 -11.4 Q14 -9 11.4 -7';
}

const shapes: Record<Exclude<Hand, 'wipe'>, Palm> = {
  ...gesturePalms,
  stillFar: relaxed, stillNear: relaxed, mittFar: restSmall, mittNear: restSmall, rest: relaxed,
  wave: fan, open: fan, airy: fan, fist: folded, cheek: cupped, chin: chinRest,
  hip: {
    // 拇指压在腰侧，四个指节沿掌背斜向收拢。
    edge: 'C-14 -11.4 -19.4 -12.6 -21.8 -19.1 C-24.9 -25.1 -23 -31.4 -19.4 -32.2 Q-17.9 -33.2 -15.7 -32.8 C-13.4 -37.8 -7.4 -38.9 -4.3 -36 C-.3 -37.5 3.3 -36.1 5.1 -32.1 C8 -33.2 11.6 -31.6 12.4 -28.6 C13.3 -24 13.1 -21.5 15.7 -17.8 C18.1 -14.4 18.1 -9.7 12.2 -6.8',
    shade: 'M-22.8 -33.5 C-20.3 -31.4 -19.8 -29 -17.6 -27 C-17.5 -24.2 -18.7 -21 -16.5 -16.1 Q-16.4 -24.2 -12.7 -29.1 C-9.6 -32.1 -7 -30.5 -8 -26.6 Q-6.2 -34.2 -1.6 -32.7 C3.6 -32.6 1.5 -28.5 1.4 -23.5 L5 -28.9 C9.3 -31.7 10.1 -25.2 13 -24.9 L10 -35 L-7 -43Z M13.8 -24.2Q10 -16 7.8 -13 C12 -14 14.8 -13.6 17.3 -15.7Z',
    crease: 'M-15.7 -32.8 C-17.4 -29.4 -17.4 -22.1 -15.6 -18.6 M-4.3 -36 C-7.4 -31.6 -8.3 -24.3 -8.5 -20.8 M5.1 -32.1 Q1.6 -26 2.6 -18.3',
  },
  // 手背朝外，食指点脸，其余三指顺次弯向虎口。
  touch: {
    edge: 'C-11.6 -12 -13 -18 -12.4 -23 C-11.5 -35 -8 -48 -5.4 -54 Q-4.1 -57.9 -1.3 -57 C3 -56.2 .4 -45 .8 -36.1 Q7 -36.4 9.2 -32.1 Q13 -32 14.4 -27.2 C19.5 -25 19 -17 14.1 -13.6 Q12.6 -10.5 10.7 -8',
    shade: 'M.8 -36.1Q-.2 -30 3 -25L4 -31Q6 -31 9.2 -32.1Z M-12.3 -24Q-8 -13 -6 -10L-4 -6Q-11 -11 -12.3 -24Z M9 -15L5 -11Q11 -11 15 -18Z',
    crease: 'M.8 -36.1Q.4 -32 2.6 -29.7 M9.2 -32.1Q8.9 -27 10.4 -24.2 M14.4 -27.2Q14 -23 14.5 -21 M6.6 -16.6Q10 -15.7 13 -18.1',
  },
  point: {
    // 食指沿手背弧线伸出，拇指搭在收拢的三指上。
    edge: pointEdge(1),
    shade: 'M-11 -7 C-20 -14 -13 -19.3 -12.2 -23.5 C-11.5 -26 -16 -27 -13.4 -29.7 Q-9.2 -33.4 -4.5 -29.1 C-6 -33.3 -3.6 -37 2.4 -38.2 L4 -42 Q3.4 -53 4.5 -66 L1 -67 L0 -43 C-6 -44.5 -10 -41.6 -12.3 -39.1 C-11 -36 -12.9 -32 -16 -31.5 C-20.8 -30.8 -21.8 -36 -23 -37 L-26 -17 Z M-15.1 -43.6 C-14.2 -38 -18.8 -35 -16.4 -30.4 L-12.7 -31.7 Q-13 -37 -10.3 -43Z',
    crease: 'M-20.2 -26.1 Q-18 -28.9 -13.2 -29.3 M-16.3 -43.3 Q-19 -37.4 -16.8 -32.4 M-7.6 -45.2 C-13.1 -42 -14.8 -36.7 -12.3 -31.1 M.9 -42.9 Q1 -38.6 -2.7 -35.7 M4.7 -30.1 C.3 -34.8 -5.3 -36.1 -10 -33.1 C-14.4 -30.4 -14.4 -26.5 -11.5 -23.9 Q-9.6 -21.9 -11.8 -19.4',
  },
  thumb: {
    edge: 'C-17 -11 -19.7 -16 -17.2 -19.4 C-18.2 -22.9 -15 -25.6 -13.1 -25.6 C-13 -29.1 -9.5 -31.5 -6.6 -30.5 C-5 -34.6 0 -34.3 2.6 -31.6 Q6 -28 8.6 -26.8 C11.7 -28.8 12.3 -33 17.4 -34.6 Q21.5 -36.1 22.4 -32.4 C23.3 -27.5 17 -23.8 16.8 -18.1 Q16.2 -12.4 12.4 -8',
    shade: 'M-16 -17Q-10 -14 -8 -18L-1 -25Q2 -29 5 -26Q4 -18 -3 -14Q-9 -12 -16 -17M13 -16Q12 -21 9 -23Q15 -23 16.7 -27Z',
    crease: 'M-17.2 -19.4Q-13.5 -19.6 -8 -16.1 M-13.1 -25.6Q-7 -24.5 -3.6 -21.6 M-6.6 -30.5Q-1.5 -30 1.6 -26.3 M2.6 -31.6 C8.8 -26.7 6 -24.1 1.6 -26.3Q1 -20 -3.6 -21.6Q-3.6 -16.6 -8 -16.1 M11.8 -22.7Q13.6 -19.2 11.4 -15',
  },
  // 四指从掌背向牌背扣拢。牌扇在掌根之后绘制。
  grip: {
    edge: 'C-14 -12 -15 -17 -13.3 -22.3 Q-12 -29 -7.9 -31.7 Q-4.5 -34 -1.8 -31.1 Q2.3 -34.1 5.2 -29.4 Q7.4 -26 7.6 -23.3 Q12 -24 13 -20 Q15.9 -16.6 11.5 -8',
    shade: 'M-7 -30Q-3 -24 -7 -20Q-4 -21 -2 -27L-1 -30 M4 -28Q7 -21 3 -17Q7 -18 9 -22L6 -26 M10 -19Q12 -12.5 9 -10L13 -12Z',
    crease: 'M-1.8 -31.1Q-.5 -25 -4.8 -19.3 M7.6 -23.3Q7.1 -19.4 3 -14.6 M11.9 -20 Q11.5 -16 8.6 -12.3',
  },
  offer: {
    edge: 'C-14 -11 -15 -16 -14 -23 L-17 -36 C-17.5 -39 -14.5 -41 -12.9 -38 Q-10 -35 -8 -30 L-11 -44.1 C-12 -50 -6.4 -49 -5.8 -45 L-3 -33 L-3.8 -49 Q-1.7 -56 2 -51 L4 -34 L6 -46 C7 -51 12 -50 12.4 -45 L12 -27 Q16 -32 20 -31.5 C25 -30 19 -23 17 -19 L12 -8',
    shade: 'M9 -26Q3 -18 8 -11.7Q14 -17 11 -22Z M-13 -22Q-7 -26 2 -23Q-4 -26.8 -13 -25Z',
    crease: 'M12 -27Q7 -21 7 -15 M-8 -23Q-3 -24 0 -22',
  },
  // 甩牌时食指先伸，余指略弯，拇指离开牌角。
  toss: {
    edge: 'C-15 -14 -15 -20 -17 -23 L-23 -35 C-25.4 -40 -21 -41.4 -18 -37 L-12 -30 L-19 -47 Q-20 -52 -15 -51 Q-11 -49 -6 -34 L-7 -53 C-7 -59 -.4 -59 .4 -53 L1.5 -34 L10.7 -54 C14 -61 20 -57 18 -51 L12 -27 C17 -29 22 -35 26 -31.4 Q29 -28 22 -22 Q16 -15 13 -8',
    shade: 'M15 -26Q8 -22 13 -12L20 -22 M-13 -23Q-9 -26 0 -24L-10 -28Z',
    crease: 'M12 -26Q8 -22 10 -16 M-11 -23Q-5.5 -26 -1 -23',
  },
  tray: {
    edge: 'C-16 -17 -14 -27 -13 -37 C-13 -46 -12 -49 -8.2 -48 Q-6.9 -53 -4 -53 Q-1 -59 3 -56 C8 -53.1 4.2 -38 7.3 -29 L11 -23 Q14 -31 19 -30 C24 -28 16 -19 16 -14 Q15 -10 12 -8',
    shade: 'M-13 -37Q-9 -28 -5 -21Q-10 -25 -13 -31Z M10 -23Q4 -20 9 -12 Q13 -15 13 -20Z M-3 -45 Q-5 -34 1 -31Z',
    crease: 'M-8.2 -48 Q-7.2 -38 -6.3 -34 M-4 -53Q-.9 -45 -2.9 -38 M2.8 -49 Q4.1 -45 2.3 -41 M11 -23 Q8 -19 10 -16',
  },
  limp: {
    edge: 'C-17 -15 -18 -25 -13 -40 L-9 -51 Q-6 -55 -4 -51 L-4 -46 L-1 -59 Q1.3 -63 4 -61 L4 -53 C6 -62 12 -65 13.4 -60 L12 -48 Q17 -53 18 -49 C20 -44 13 -34 12 -28 Q22 -32 23 -28 C24 -24 19 -23 15 -15 L11.5 -8',
    shade: 'M-14 -35Q-10 -28 -4 -22L-11 -23 M11 -43Q8 -34 12 -27L7 -32 Z',
    crease: 'M-4 -51Q-6 -43 -6 -38 M4 -53L1 -40 M12 -48L8 -38 M12 -28Q11 -24 14 -20',
  },
  card: {
    edge: 'C-17 -12 -22 -18 -21 -23 Q-25 -30 -20.7 -34.8 Q-19 -39 -13 -38.5 Q-7 -39 -4.7 -34.8 Q-3 -41 -4.6 -53 Q-9 -64.8 -4 -67 Q1 -68.8 5.4 -62 Q9 -56 8.4 -40.7 Q8.3 -34 12 -28 Q20 -24 16 -13 L12 -8',
    shade: 'M-20 -34Q-13 -28 -6 -29Q-9 -22 -17 -24 M-15 -16Q-8 -12 -2 -17L-4 -12 M7 -42L4 -31L10 -29Z',
    crease: 'M-20.7 -34.8 Q-13 -30 -8.1 -31 Q-3 -31 -4.7 -34.8 M-21 -23 Q-17 -22 -10 -23 M-5.7 -27Q-3 -23 -7 -21',
    front: { edge: 'M-1 -23 Q4 -28 12 -26 C17 -24 15 -20 10 -19 L4 -16 Q-1 -14 -1 -23Z', crease: 'M8 -25Q12 -24 12 -21' },
  },
  pinch: {
    edge: 'C-15.3 -14 -21 -21 -21 -29.5 Q-19 -36 -13 -32 L-7 -27 Q-3 -33 2 -29 L7 -23 Q11 -29 15 -25 Q18 -22 16 -16 Q14 -12 11 -8',
    shade: 'M-13 -23 Q-9 -17 -4 -19 Q-6 -12 -14 -16Z',
    crease: 'M-7 -27L-5 -23 M5 -25Q7 -20 5 -18',
    front: { edge: 'M-15 -18 L-21 -29 C-24 -36 -20 -38 -16 -34 L-10 -28 Q-3 -29 0 -24 Q5 -23 7 -18 Q12.6 -18 13 -14 C12 -8 8 -7 -1 -8 Q-9 -8 -15 -18Z', crease: 'M-10 -28L-10 -20 M0 -24L-1 -15 M7 -18L6 -12' },
  },
  low: {
    edge: 'C-13.8 -14 -17 -22 -15.8 -30 L-14 -36 Q-12 -40 -9 -38.4 Q-5 -42 -1 -38 Q4 -39 6 -35 Q12 -36 14 -29 Q18 -20 12 -8',
    shade: 'M-9 -34Q-8 -23 -2 -21Q-6 -20 -11 -25Z',
    crease: 'M-9 -38.4Q-9 -35 -7 -31 M-1 -38L1 -28 M6 -35L8 -27',
    front: { edge: 'M13 -17Q12 -24 3 -26 L-4 -26Q-9 -26 -9 -22 Q-9 -19 -4 -19 Q-.6 -18 1 -15 Q8 -9 13 -17Z', crease: 'M-2 -25Q-5 -22 -2 -20 M3 -21Q7 -18 6 -16' },
  },
};

// 平直掌轴上的腕根宽度以 1/4 画稿单位分档，其余线稿各缓存一次。
const profiles = new WeakMap<Palm, { edge: Map<number, Path2D>; shade: Path2D; crease: Path2D; light?: Path2D; fold?: Path2D; front?: [Path2D, Path2D] }>();
function paths(shape: Palm, wrist: number, pointProgress: number, bend?: number) {
  let profile = profiles.get(shape);
  if (!profile) {
    profile = {
      edge: new Map(),
      shade: new Path2D(shape.shade),
      crease: new Path2D(shape.crease),
      light: shape.light ? new Path2D(shape.light) : undefined,
      fold: shape.fold ? new Path2D(shape.fold) : undefined,
      front: shape.front && [new Path2D(shape.front.edge), new Path2D(shape.front.crease)],
    };
    profiles.set(shape, profile);
  }
  const r = bend === undefined ? Math.round(wrist * 4) / 4 : wrist;
  const moving = (shape === shapes.point && pointProgress < 1) || bend !== undefined;
  let body = moving ? undefined : profile.edge.get(r);
  if (!body) {
    // 两边都从腕点切线起笔。轮廓在掌根处开口，不给手腕画横向封边。
    const edge = shape === shapes.point && pointProgress < 1 ? pointEdge(pointProgress) : shape.edge;
    body = wristPath(r, edge, bend);
    if (!moving) profile.edge.set(r, body);
  }
  return { body, shade: profile.shade, crease: profile.crease, front: profile.front, light: profile.light, fold: profile.fold };
}

/** 原点在腕骨中心。left 是画面左手。turn 是前臂在手掌局部坐标系的方向。 */
export function drawHand(
  c: CanvasRenderingContext2D,
  name: Hand,
  left: boolean,
  scale: number,
  skin: Skin,
  t: (color: string) => string,
  card?: (c: CanvasRenderingContext2D, flip: boolean) => void,
  bare = false,
  wrist = 0,
  turn = Math.PI,
  pointProgress = 1,
  usePassWave = false,
  openProgress = 1,
  scratch?: ScratchMotion,
  naturalOpen = 1,
  posture?: 'waist' | 'cup',
): void {
  if (name === 'wipe' && !skin.natural) return drawWipeHand(c, left, scale, skin, t, wrist);
  const r = wrist ? wrist / scale : name === 'cheek' ? 8 : 9.5;
  const hanging = name === 'stillNear' || name === 'stillFar' || name === 'rest';
  const restingOrRaised = skin.natural && (hanging || name === 'startled');
  const softLight = skin.natural && (restingOrRaised || posture || name === 'open' || name === 'point' || name === 'wipe');
  const shape = () => {
    if (name === 'wipe') return naturalWipe(naturalOpen);
    if (name === 'point' && skin.natural) return naturalPoint(pointProgress);
    if (name === 'open' && skin.natural) return naturalOffer(left, naturalOpen);
    if (posture === 'waist') return naturalWaist(naturalOpen);
    if (posture === 'cup') return naturalCup(naturalOpen);
    if (restingOrRaised) return naturalPalm(left, hanging ? 0 : naturalOpen);
    if (name === 'wave' && usePassWave) return openWave(openProgress);
    if (name === 'refuse') return openRefusal(openProgress);
    return shapes[name];
  };
  const axis = palmAxis(name, left, skin.natural);
  const flex = turn - axis;
  const bend = bare && skin.natural ? Math.atan2(Math.sin(flex), Math.cos(flex)) * (left ? 1 : -1) : undefined;
  const finger = scratch ?? (skin.natural && name === 'scratch'
    ? { curl: 1 - 0.7 * naturalOpen, roll: (1 - naturalOpen) * 0.58, pressure: 0, stroke: 0 }
    : undefined);
  const path = name === 'scratch' && finger ? scratchPaths(r, finger, bend) : paths(shape(), r, pointProgress, bend);
  const alpha = c.globalAlpha;
  const fill = t(skin.fill), shadow = t(skin.shade), ink = t(skin.line);
  const width = skin.width / scale;
  const sculpted = name === 'point' || name === 'hip' || !!path.light;
  const height = name === 'airy' ? 0.86 : name === 'open' && !skin.natural ? 0.94 : 1;
  const begin = () => {
    c.save();
    c.rotate(axis + Math.PI / 2);
    c.scale(left ? scale : -scale, scale * height);
    c.lineJoin = 'round';
    c.lineCap = 'butt';
    c.lineWidth = width * 2;
    c.strokeStyle = ink;
  };
  const details = (crease: Path2D) => {
    c.lineCap = 'round';
    c.strokeStyle = ink;
    c.lineWidth = Math.min(1.65, width * 0.71);
    c.globalAlpha = alpha * (path.light ? 0.47 : sculpted ? 0.59 : 0.78);
    c.stroke(crease);
  };
  begin();
  if (sculpted) {
    c.globalAlpha = alpha * 0.86;
    c.lineWidth = width * 1.87;
  }
  // 露腕时让前臂的明暗延续到掌根，描边只在腕骨朝外的一侧显现。
  const blend = (color: string, from: number, to: number, axis = bend) => {
    if (axis === undefined) return color;
    const dx = r * Math.sin(axis), dy = -r * Math.cos(axis);
    const gradient = c.createLinearGradient(dx * from, dy * from, dx * to, dy * to);
    gradient.addColorStop(0, color + '00');
    gradient.addColorStop(1, color);
    return gradient;
  };
  c.strokeStyle = blend(ink, -0.12, 0.035, bend === undefined ? undefined : bend / 2);
  c.stroke(path.body);
  c.globalAlpha = alpha;
  c.fillStyle = blend(fill, -0.58, 0);
  c.fill(path.body);
  c.clip(path.body);
  const shade = c.createLinearGradient(0, 0, 0, -20);
  shade.addColorStop(0, shadow + '00');
  shade.addColorStop(1, shadow);
  c.strokeStyle = shade;
  c.globalAlpha = alpha * (bare ? 0.48 : 0.32);
  c.lineWidth = 6.5;
  c.stroke(path.body);
  c.globalAlpha = alpha * 0.67;
  c.fillStyle = shade;
  c.fill(path.shade);
  if (sculpted) {
    // 掌背受光，指缝用透明软边向两边渐隐。
    const light = c.createRadialGradient(7, -36, 1, 7, -36, 22);
    light.addColorStop(0, '#fff7ec');
    light.addColorStop(1, '#fff7ec00');
    c.globalAlpha = alpha * (softLight ? 0.18 : 0.44);
    c.fillStyle = light;
    c.fill(path.body);
    if (name === 'point') {
      // 拇指和中指交叠的褶窝，沿虎口向掌侧淡出。
      const fold = c.createRadialGradient(-14.8, -30, 1, -14.8, -30, 15);
      fold.addColorStop(0, ink);
      fold.addColorStop(0.6, shadow);
      fold.addColorStop(1, shadow + '00');
      c.globalAlpha = alpha * 0.26;
      c.fillStyle = fold;
      c.fill(path.shade);
    }
    c.lineCap = 'round';
    c.strokeStyle = shadow;
    c.globalAlpha = alpha * 0.48;
    c.lineWidth = 4.6;
    c.stroke(path.crease);
  }
  if (path.light && path.fold) {
    c.globalAlpha = alpha * (softLight ? 0.075 : 0.18);
    c.fillStyle = '#fff6e9';
    c.fill(path.light);
    c.globalAlpha = alpha * 0.15;
    c.fillStyle = ink;
    c.fill(path.fold);
  }
  details(path.crease);
  c.restore();

  const art = HANDS[name];
  if (art.card && card) {
    const [a, b, , d] = art.card;
    const flip = left === !!art.right;
    const k = art.size * scale;
    c.save();
    c.scale(flip ? -k : k, k);
    c.translate(-art.at[0], -art.at[1]);
    c.transform(b[0] - a[0], b[1] - a[1], d[0] - a[0], d[1] - a[1], a[0], a[1]);
    card(c, flip);
    c.restore();
  }
  if (path.front) {
    begin();
    const [finger, crease] = path.front;
    c.lineWidth = width * 1.45;
    c.stroke(finger);
    c.fillStyle = fill;
    c.fill(finger);
    c.clip(finger);
    c.strokeStyle = shadow;
    c.globalAlpha = alpha * 0.56;
    c.lineWidth = 4;
    c.stroke(finger);
    details(crease);
    c.restore();
  }
}

/** 手里那张牌的中心、两条边和正反方向。 */
export function cardOn(name: Hand, left: boolean, scale: number): { at: Point; right: Point; down: Point; mirror: boolean } {
  const { card, size, right } = HANDS[name];
  const mirror = left === !!right;
  const k = size * scale;
  const [a, b, , d] = card ?? [[0, 0], [46, 0], [46, 64], [0, 64]];
  const edge = (to: Point): Point => [(to[0] - a[0]) * k * (mirror ? -1 : 1), (to[1] - a[1]) * k];
  return { at: spotOn(name, card ? 'card' : 'tip', left, scale), right: edge(b as Point), down: edge(d as Point), mirror };
}

/** 手上的某一点离手腕多远，按 drawHand 的朝向和大小：tip 是去碰东西的那一点，card 是手里那张牌的中心。 */
export function spotOn(name: Hand, spot: 'tip' | 'card', left: boolean, scale: number, scratch?: ScratchMotion): Point {
  const { at, card, size, right } = HANDS[name];
  const tip = name === 'scratch' && scratch ? scratchTip(scratch) : HANDS[name].tip;
  // 变换矩阵采用左上、右上和左下三点，实际中心在右上到左下的中点。
  const point = spot === 'tip' ? tip : card && [(card[1][0] + card[3][0]) / 2, (card[1][1] + card[3][1]) / 2];
  if (!point) return [0, 0];
  const k = size * scale;
  return [(point[0]! - at[0]) * k * (left === !!right ? -1 : 1), (point[1]! - at[1]) * k];
}
