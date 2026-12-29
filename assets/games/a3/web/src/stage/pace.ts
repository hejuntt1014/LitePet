/** 每帧超过这么多毫秒算卡（大约每秒 38 帧）。 */
const SLOW = 26;
const TARGET = 17;
/** 攒够这么多毫秒的帧才下一次结论。 */
const WINDOW = 1_200;

/**
 * 自动画质：一直卡就把清晰度降下来。
 * 降了也没变快，说明不是清晰度的事（比如手机开了省电，系统只给 30 帧），那就还原，不再折腾。
 */
export class Pace {
  /** 清晰度打几折。 */
  scale = 1;
  private times: number[] = [];
  private spent = 0;
  private strikes = 0;
  private before: { scale: number; ms: number } | null = null;
  private done = false;

  /** 记下一帧用了多少毫秒；清晰度要跟着变时返回 true。 */
  tick(ms: number): boolean {
    if (this.done) return false;
    this.times.push(ms);
    this.spent += ms;
    if (this.spent < WINDOW || this.times.length < 8) return false;
    const typical = this.times.sort((a, b) => a - b)[this.times.length >> 1]!;
    this.times = [];
    this.spent = 0;

    const { before } = this;
    this.before = null;
    if (before && typical > before.ms * 0.9) {
      this.done = true;
      this.scale = before.scale;
      return true;
    }
    // 连着两回都卡才动手，免得被一时的加载拖累
    this.strikes = typical > SLOW ? this.strikes + 1 : 0;
    if (this.strikes < 2) return false;
    this.strikes = 0;
    this.before = { scale: this.scale, ms: typical };
    this.scale *= Math.sqrt(TARGET / typical);
    return true;
  }
}

/** 每一小步最多走这么多毫秒，走大了弹簧和粒子会乱飞。 */
const STRIDE = 50;

/**
 * 每帧让动画往前走多少。
 * 一直画得慢的手机照真实时间走，不变成慢动作、越演越落后；偶尔卡一下就从断的地方接着放，不跳过去。
 */
export class Stride {
  /** 平常一帧多少毫秒。 */
  private usual = TARGET;

  /** 这一帧要走的几小步，单位秒。 */
  next(gap: number): number[] {
    this.usual += (Math.min(gap, 500) - this.usual) * 0.2;
    const total = Math.min(gap, Math.max(STRIDE, this.usual * 1.2));
    const count = Math.max(1, Math.ceil(total / STRIDE));
    return Array<number>(count).fill(total / count / 1000);
  }
}
