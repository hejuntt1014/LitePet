import type { ReactNode } from 'react';

/**
 * 界面里手绘的底板。和场景用同一种画法：褐色墨线、平涂、硬边的暗面，不用渐变、白描边和发光。
 * 形状随内容拉伸，线条粗细不变（样式里的 .paint）。--paint 是面漆，--deep 是暗面，--line 是墨线。
 */

/** 一块刷了漆的木头：外圈的光、露在下面的木茬、漆面、暗面、墨线。 */
const Block = ({ name, box, face, shade, shine, drop = 4.5, children }: { name: string; box: string; face: string; shade: string; shine: string; drop?: number; children?: ReactNode }) => (
  <svg className={`paint ${name}`} viewBox={box} preserveAspectRatio="none" aria-hidden="true">
    <path className="lit" d={face} />
    <path className="edge" d={face} transform={`translate(0 ${drop})`} />
    <path className="face" d={face} />
    <path className="shade" d={shade} />
    {children}
    <path className="shine" d={shine} />
    <path className="rim" d={face} />
  </svg>
);

/** 一排海浪：从左往右 n 个，每个宽 w。 */
const waves = (n: number, w: number, h: number) => ` q${w / 2} ${h} ${w} 0`.repeat(n);

/** 船牌：渔船船头那种刷了漆的木牌，下半截画一道浪，边角掉了点漆。 */
export const Board = () => (
  <Block
    name="plank"
    box="0 0 160 60"
    face="M5.5 7C5 3.6 7.6 2.4 12 2.6C44 3.4 104 1 149 2C154.6 2.1 156.4 4.4 156 8.6C155.6 14 157.8 21 158.2 29C158.6 38 156.8 44 156.6 49.4C156.4 53.6 154 55 149.4 54.6C112 52.6 58 56.4 12.4 54.4C6.6 54.2 4 52.6 4.2 47.6C4.4 41 1.8 35 2 27C2.2 18 6 13 5.5 7Z"
    shade={`M2.6 34${waves(10, 15.55, 5.4)}C157.8 41 156.8 44 156.6 49.4C156.4 53.6 154 55 149.4 54.6C112 52.6 58 56.4 12.4 54.4C6.6 54.2 4 52.6 4.2 47.6C4.3 43 3 39 2.6 34Z`}
    shine="M13 7.2L40 7.8M47 7.9L53 7.9"
  >
    <path className="worn" d="M150 2.1L156 3.6L156 9L152.6 7L151.4 4.6ZM4.2 47.4L6.8 45.8L9 49.4L13 51.6L12 54.4L6.4 53.9ZM94 1.9L102 1.7L99.6 4.2L96.4 4.4Z" />
    <path className="grain" d="M16 13.6C40 11.4 70 15.4 104 12.8M26 25.6C60 23 100 28 146 23.8M118 11.8L144 10.8" />
  </Block>
);

/** 按钮：磨圆了边的木块。 */
export const Slab = () => (
  <Block
    name="slab"
    box="0 0 200 60"
    face="M17 3.4C60 1.6 128 2.6 182 2.8C192 3 197.6 8.4 198 18.4C198.6 28 198.2 36 196.800 43C195.2 51 191 54.4 182.6 54.6C128 56.2 66 55 17.6 55.4C8.4 55.4 3.2 51.2 2.2 42.4C1.2 33.8 1.4 24.6 2.8 15C4 7.4 8.8 3.8 17 3.4Z"
    shade="M1.800 35C50 42.500 148 43.800 198.200 33.400C198 37 197.500 40 196.800 43C195.2 51 191 54.4 182.6 54.6C128 56.2 66 55 17.6 55.4C8.4 55.4 3.2 51.2 2.2 42.4C1.900 40 1.800 37.500 1.800 35Z"
    shine="M12.5 13C16 10 23 9 33 8.900L62 8.700M69 8.800L76 8.800"
  />
);

/** 路牌：一头削尖的长木板，默认指左，样式里翻过来就指右。 */
export const Arrow = () => (
  <Block
    name="arrow"
    box="0 0 400 118"
    drop={6}
    face="M47 4.6C150 2.6 286 5.2 387 3.4C394 3.4 396.600 6.4 396.2 13C395 36 397.4 70 395.8 98.500C395.4 106 392 108.8 385.600 108.600C280 106.6 150 110 47.6 107.6C42 107.6 38.4 105.6 35.2 101.6L5.4 61.8C3 58.2 3 54.600 5.4 51.2L34.6 11.4C38 6.8 41.400 4.8 47 4.6Z"
    shade={`M14.6 74${waves(15, 25.4, 8.5)}C396.4 84 396.2 92 395.8 98.500C395.4 106 392 108.8 385.600 108.600C280 106.6 150 110 47.6 107.6C42 107.6 38.4 105.6 35.2 101.6Z`}
    shine="M52 11.500L118 10.800M130 10.900L144 10.900M43 14.500L26 38"
  >
    <path className="worn" d="M387 3.4L396.500 5L396 15L390 12L388.500 7ZM36 102L42 97L52 101L58 107.500L46 107.600ZM238 4.300L252 4.400L248 8.200L242 8Z" />
    <path className="grain" d="M66 27C130 23 210 30 300 25M40 52C130 47 260 56 388 49M320 34L384 31M60 92C120 88 170 94 230 91" />
  </Block>
);

/** 行李牌：小工具按钮，左头削角，绳孔另用样式画（免得拉扁）。 */
export const Label = () => (
  <Block
    name="label"
    box="0 0 120 40"
    drop={2.6}
    face="M15 2.8C50 2 86 3 113.600 2.400C117 2.400 118.400 4 118.400 7.400C118 15 118.800 25 118 31.400C117.600 34.400 116.400 35.600 113.400 35.600C84 35 46 36.200 14.600 35.400C12 35.300 10.400 34.400 9 32.400L2.600 21.800C1.600 20 1.600 18 2.600 16.200L10 5.400C11.400 3.400 12.800 2.900 15 2.800Z"
    shade="M8 30.800C50 28 90 31 118.200 29.400L118 31.400C117.600 34.400 116.400 35.600 113.400 35.600C84 35 46 36.200 14.600 35.400C12 35.300 10.400 34.400 9 32.400Z"
    shine="M18 7L44 6.600"
  />
);

/** 插在牌子角上的燕尾小旗。 */
export const Flag = ({ children }: { children: ReactNode }) => (
  <i className="flag">
    <svg className="paint" viewBox="0 0 64 26" preserveAspectRatio="none" aria-hidden="true">
      <path className="cloth" d="M3 3.4C20 1.8 44 3.8 61 2.2L52.6 13.2L61.4 23.6C42 24.8 20 22.4 2.6 24C4 17 1.6 10 3 3.4Z" />
    </svg>
    {children}
  </i>
);

/** 名次：从成绩单上沿挂下来的一条锦旗，字竖着写。 */
export const Pennant = ({ place }: { place: number }) => (
  <i className={`rank r${place}`}>
    <svg className="paint" viewBox="0 0 40 80" preserveAspectRatio="none" aria-hidden="true">
      <path className="cloth" d="M3 2.600C14 1.600 27 3.200 37 2.400C38.400 26 36.400 50 37.200 75.500L20.400 64L3.400 76C2.400 52 4.200 28 3 2.600Z" />
      <path className="stitch" d="M9 8C8.400 26 9.400 44 8.800 62M31.200 8C31.800 26 30.800 44 31.400 62" />
    </svg>
    {['头游', '二游', '三游', '末游'][place - 1]}
  </i>
);

/** 成绩单：撕下来的一张小票，底边是锯齿，纸上印着横格。 */
export const Slip = () => (
  <svg className="paint slip" viewBox="0 0 220 130" preserveAspectRatio="none" aria-hidden="true">
    {['fall', 'face'].map((name) => (
      <path key={name} className={name} d={`M4 4.500C70 2.800 150 5.600 216.400 3.800C217.800 40 215.800 78 216.800 116${'l-7.600 8.500l-7.600 -8.500'.repeat(14)}C2.800 80 5.200 42 4 4.500Z`} />
    ))}
    <path className="ruled" d="M10 44H210M10 84H210" />
  </svg>
);

/** 沙滩上的更衣小屋：竖条纹的墙、大斜顶，匹配的三个场次各住一间。 */
export const Hut = () => {
  // 墙的上沿跟着屋顶斜
  const top = (x: number) => 26 + Math.abs(x - 110) * 0.84;
  return (
    <svg className="paint hut" viewBox="0 0 220 270" preserveAspectRatio="none" aria-hidden="true">
      <path className="fall" d="M18 262H202V268H18Z" />
      <path className="wall" d={`M30 ${top(30)}L110 26L190 ${top(190)}V262H30Z`} />
      {[50, 90, 130, 170].map((x) => (
        <path key={x} className="stripe" d={`M${x - 10} ${top(x - 10)}L${x + 10} ${top(x + 10)}V262H${x - 10}Z`} />
      ))}
      <path className="under" d={`M30 ${top(30)}L110 26L190 ${top(190)}V${top(190) + 17}L110 48L30 ${top(30) + 17}Z`} />
      <path className="rim" d={`M30 ${top(30)}V262H190V${top(190)}`} />
      <path className="roof" d="M110 4.500C112 4.500 113.600 5.400 115.400 7L213 91.500C216 94.500 216.200 98 213.600 101L206.500 109C203.600 112 200.400 112 197.200 109.400L110 34.500L22.800 109.400C19.600 112 16.400 112 13.500 109L6.400 101C3.800 98 4 94.500 7 91.500L104.600 7C106.400 5.400 108 4.500 110 4.500Z" />
      <path className="shine" d="M20 91L84 35.500M91 29.500L97 24.300" />
      <path className="step" d="M24 254H196C198 254 199 255 199 257V265C199 267 198 268 196 268H24C22 268 21 267 21 265V257C21 255 22 254 24 254Z" />
    </svg>
  );
};

const point = (cx: number, cy: number, r: number, a: number) => `${(cx + Math.cos(a) * r).toFixed(1)} ${(cy + Math.sin(a) * r).toFixed(1)}`;
const band = (a: number) => `M${point(50, 50, 47, a - 0.36)}A47 47 0 0 1 ${point(50, 50, 47, a + 0.36)}L${point(50, 50, 33.5, a + 0.36)}A33.5 33.5 0 0 0 ${point(50, 50, 33.5, a - 0.36)}Z`;
/** 救生圈：套在自己的头像外面。 */
export const Lifebuoy = () => (
  <svg className="buoy" viewBox="0 0 100 100" aria-hidden="true" fill="none" stroke="var(--line)" strokeLinejoin="round">
    <circle cx="50" cy="50" r="40.2" stroke="#fff8ea" strokeWidth="13.6" />
    <path d={[0.785, 2.356, 3.927, 5.498].map(band).join('')} fill="#e5553f" strokeWidth="2.4" />
    <path d="M14.6 41A36.4 36.4 0 0 1 41 14.7" stroke="#fff" strokeWidth="3" strokeLinecap="round" opacity=".75" />
    <circle cx="50" cy="50" r="47" strokeWidth="3.4" />
    <circle cx="50" cy="50" r="33.5" strokeWidth="3" />
  </svg>
);

/** 汽水瓶盖的一圈褶子。 */
const CAP = `M${point(50, 50, 43.6, 0)}${Array.from({ length: 17 }, (_, i) => `Q${point(50, 50, 53, ((i + 0.5) * Math.PI * 2) / 17)} ${point(50, 50, 43.6, ((i + 1) * Math.PI * 2) / 17)}`).join('')}Z`;
/** 圆按钮的底：一枚瓶盖。 */
export const Cap = () => (
  <svg className="cap" viewBox="0 0 100 106" aria-hidden="true" fill="none" stroke="var(--line)" strokeLinejoin="round">
    <path d={CAP} transform="translate(0 6)" fill="var(--line)" strokeWidth="4" />
    <path d={CAP} fill="var(--paint)" strokeWidth="4" />
    <circle cx="50" cy="50" r="34.5" strokeWidth="2.2" opacity=".3" />
    <path d="M21.5 38A31 31 0 0 1 36 22.4" stroke="#fff" strokeWidth="4" strokeLinecap="round" opacity=".85" />
  </svg>
);

/** 站在路牌顶上的海鸥。 */
export const Gull = () => (
  <svg className="gull" viewBox="0 0 74 62" aria-hidden="true" fill="none" stroke="var(--line)" strokeWidth="2.8" strokeLinecap="round" strokeLinejoin="round">
    <path d="M33 47V57M33 57L27.500 59.500M33 57L38 59.500M42 47V57M42 57L36.500 59.500M42 57L47 59.500" stroke="#d9702c" />
    <path d="M58 33.500L72 35.500L62.500 41.500L52 42Z" fill="#5d6f78" />
    <path d="M13 13.500C15.500 5.500 27.500 4.500 31 12.500C32.500 17 32.500 20.500 36.500 22C49 24 58.500 30 63 37.500C56 46.500 43 50 32 47.500C21 45 15.500 36.500 16 27C16 22.500 12 19 13 13.500Z" fill="#fffdf6" />
    <path d="M31 28.500C41 24.500 53 28.500 66 38.500C54 43 40 42.500 33 37C30.500 34.500 29.500 31.500 31 28.500Z" fill="#a9bcc4" />
    <path d="M36 33C43 31.500 50 34 56 37.500" strokeWidth="2" />
    <path d="M13.200 13L3.500 17.500C6 20 10 20 14.200 19Z" fill="#f4a53a" />
    <circle cx="20.500" cy="13.500" r="1.300" fill="var(--line)" />
  </svg>
);
