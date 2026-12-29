/** 挠脸时手腕和指尖共用的局部姿态。 */
export interface ScratchMotion {
  /** 食指回钩，0 伸开、1 蜷起。 */
  curl: number;
  /** 指腹抵住脸颊的力度。 */
  pressure: number;
  /** 从向外翻掌到向内压腕。 */
  roll: number;
  /** 指尖沿脸颊向内下方滑过的比例。 */
  stroke: number;
}

/** 先贴住，再轻轻挠两下。第一下拖得长，第二下略短，回到颊侧稍停才松手。 */
export function scratchMotion(t: number): ScratchMotion {
  const ease = (a: number, b: number) => {
    const k = Math.max(0, Math.min(1, (t - a) / (b - a)));
    return k * k * (3 - 2 * k);
  };
  const pulse = (a: number, b: number, c: number, d: number) => ease(a, b) * (1 - ease(c, d));
  const first = pulse(0.562, 0.707, 0.73, 0.864);
  const second = pulse(0.889, 0.997, 1.025, 1.161);
  const stroke = first + 0.83 * second;
  const contact = pulse(0.408, 0.54, 1.354, 1.479);
  const grip = pulse(0.048, 0.168, 0.206, 0.362);
  const lower = pulse(1.675, 1.864, 2.085, 2.23);
  const open = pulse(0.16, 0.325, 0.4, 0.55) + pulse(1.356, 1.547, 1.63, 1.78);
  return {
    curl: 0.24 + 0.56 * grip - 0.15 * open + 0.12 * contact + 0.56 * stroke + 0.73 * lower,
    pressure: contact * (0.42 + 0.51 * stroke + 0.07 * pulse(0.51, 0.555, 0.59, 0.67)),
    roll: -0.71 * open + 0.14 * contact + 0.6 * stroke + 0.69 * lower,
    stroke,
  };
}
