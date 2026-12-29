/** 极简补间：每个动画是一个 Promise，可整体加速或立刻收尾。 */
export type Ease = (t: number) => number;
export const ease = {
  linear: (t: number) => t,
  out: (t: number) => 1 - (1 - t) ** 3,
  in: (t: number) => t ** 3,
  inOut: (t: number) => (t < 0.5 ? 4 * t ** 3 : 1 - (-2 * t + 2) ** 3 / 2),
  /** 冲过头再弹回。 */
  back: (t: number) => 1 + 2.7 * (t - 1) ** 3 + 1.7 * (t - 1) ** 2,
  bounce: (t: number) => {
    const n = 7.5625;
    if (t < 1 / 2.75) return n * t * t;
    if (t < 2 / 2.75) return n * (t -= 1.5 / 2.75) * t + 0.75;
    if (t < 2.5 / 2.75) return n * (t -= 2.25 / 2.75) * t + 0.9375;
    return n * (t -= 2.625 / 2.75) * t + 0.984375;
  },
  elastic: (t: number) => (t === 0 || t === 1 ? t : 2 ** (-10 * t) * Math.sin(((t * 10 - 0.75) * 2 * Math.PI) / 3) + 1),
} satisfies Record<string, Ease>;

interface Running {
  wait: number;
  time: number;
  length: number;
  step: (k: number) => void;
  done: () => void;
}

export class Tweens {
  /** 全局倍速：落后太多时由导演调快。 */
  speed = 1;
  private readonly running = new Set<Running>();

  /** 在 ms 毫秒内反复调用 step(0→1)。 */
  run(ms: number, step: (k: number) => void, { curve = ease.out as Ease, delay = 0 } = {}): Promise<void> {
    return new Promise((resolve) => {
      const item: Running = { wait: delay, time: 0, length: Math.max(ms, 1), step: (t) => step(curve(t)), done: resolve };
      if (delay <= 0) item.step(0);
      this.running.add(item);
    });
  }

  wait(ms: number): Promise<void> {
    return this.run(ms, () => undefined);
  }

  update(dt: number): void {
    const ms = dt * 1000 * this.speed;
    for (const item of [...this.running]) {
      let left = ms;
      if (item.wait > 0) {
        item.wait -= ms;
        if (item.wait > 0) continue;
        left = -item.wait;
      }
      item.time += left;
      const t = Math.min(1, item.time / item.length);
      item.step(t);
      if (t >= 1) {
        this.running.delete(item);
        item.done();
      }
    }
  }

  /** 所有动画立刻到终点。 */
  finish(): void {
    for (const item of [...this.running]) {
      this.running.delete(item);
      item.step(1);
      item.done();
    }
  }

  get busy(): boolean {
    return this.running.size > 0;
  }
}

/** 与帧率无关的平滑逼近。 */
export const damp = (a: number, b: number, rate: number, dt: number): number => b + (a - b) * Math.exp(-rate * dt);
