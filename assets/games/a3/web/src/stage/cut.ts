import { UNKNOWN_COUNT, type Card } from '@a3/core';
import { sfx, type CutKind } from '../audio.ts';
import { get, newId, set } from '../store.ts';
import { bigCard } from './cards.ts';
import { PICKUP_MS } from './clips.ts';
import { whenWiped } from './kept.ts';
import { Particles, type Burst } from './fx.ts';
import { SLAM_MS, UNITS, createPuppet, type Puppet } from './puppet.ts';
import type { Scene } from './scene.ts';
import { Camera, Vec } from './space.ts';
import { ease, Tweens } from './tween.ts';

/**
 * 全屏特写：漫画分镜式的斜切色带、放射线、网点，角色带着白边冲到镜头前。
 * 画面在这里画，大字由界面层按 store.cut 同步播放。点一下就跳过。
 */
type Ctx = CanvasRenderingContext2D;
const TAU = Math.PI * 2;

interface Style {
  length: number;
  /** 底色由暗到亮，和速度线的颜色。 */
  colors: [string, string, string];
  /** burst：从角色身后炸开的放射线；dash：横向的速度线；rain：往下坠的线。 */
  lines: 'burst' | 'dash' | 'rain';
  /** 色带占屏幕高度的比例，大于 1 为满屏。 */
  band: number;
  tilt: number;
  /** 角色身高是屏幕高度的几倍，脸放在多高。 */
  zoom: number;
  face: number;
}
const STYLES: Record<CutKind, Style> = {
  declare: { length: 2700, colors: ['#7a0d1e', '#f5352b', '#ffd34d'], lines: 'burst', band: 1.4, tilt: 0.12, zoom: 1.16, face: 0.46 },
  four_one: { length: 1800, colors: ['#3a0a12', '#f0431c', '#ffb52e'], lines: 'burst', band: 0.7, tilt: -0.1, zoom: 1.02, face: 0.44 },
  straight_flush: { length: 1600, colors: ['#241066', '#7a3cf0', '#ffe27a'], lines: 'dash', band: 0.74, tilt: 0.1, zoom: 1.02, face: 0.44 },
  spade3: { length: 1500, colors: ['#10163f', '#3b4fc4', '#a9d5ff'], lines: 'dash', band: 0.5, tilt: -0.07, zoom: 0.9, face: 0.47 },
  spadeA: { length: 1500, colors: ['#1d0f3f', '#7340c9', '#e6b8ff'], lines: 'dash', band: 0.5, tilt: 0.07, zoom: 0.9, face: 0.47 },
  solo: { length: 1900, colors: ['#2a0830', '#c2238b', '#ffd34d'], lines: 'burst', band: 0.84, tilt: 0.1, zoom: 1.04, face: 0.45 },
  triumph: { length: 2100, colors: ['#c25a00', '#ffb021', '#fff3b0'], lines: 'burst', band: 1.4, tilt: 0.08, zoom: 0.84, face: 0.5 },
  flop: { length: 2100, colors: ['#1b2338', '#4a5a86', '#9fb3d9'], lines: 'rain', band: 0.84, tilt: -0.05, zoom: 0.8, face: 0.54 },
};

export interface Extra {
  /** 角色身后展开的牌。 */
  cards?: readonly Card[];
  /** 特写亮牌后手里还剩几张。 */
  remaining?: number | null;
  /** 报牌时另外三家的头像，各占一格露出惊恐的表情。 */
  rivals?: readonly string[];
  /** 角色这时候说的话；不放特写也照说。 */
  voice?: () => void;
}

/** 特写结束时展示在屏幕上的牌，回到牌桌时从此处继续。 */
export interface CutCard { x: number; y: number; angle: number; wide: number }
interface HeldCard extends CutCard { high: number; skew: number }

const hash = (n: number) => {
  const v = Math.sin(n * 78.233) * 43758.5453;
  return v - Math.floor(v);
};

export class Cutscene {
  /** 特写自己的粒子空间：一米等于半个屏幕高，原点在画面中央。 */
  private readonly camera = new Camera();
  private readonly particles = new Particles();
  private readonly tweens = new Tweens();
  private readonly mask = document.createElement('canvas');
  private dots = new Map<string, HTMLCanvasElement>();
  private hero: Puppet | null = null;
  private rivals: { puppet: Puppet; pop: number }[] = [];
  private cards: { image: HTMLCanvasElement; open: number }[] = [];
  /** 牌从画面上哪儿飞出来：甩牌的那只手。 */
  private from: HeldCard[] = [];
  private closing = false;
  private stop: (() => void) | null = null;
  private readonly cast = new Map<string, Promise<Puppet>>();
  private style: Style = STYLES.declare;
  private kind: CutKind = 'declare';
  private seed = 0;
  private side = 1;
  private time = 0;
  private open = 0;
  private flash = 0;
  private wobble = 0;
  /** 角色离开定格位置多远（屏宽的倍数）、放大多少。 */
  private slide = 0;
  private push = 1;
  private ghosts: { x: number; y: number; k: number; age: number }[] = [];

  constructor(private readonly scene: Scene) {
    this.camera.at.set(0, 0, 8);
    this.camera.look.set(0, 0, 0);
    this.camera.fov = (2 * Math.atan(1 / 8) * 180) / Math.PI;
    whenWiped(() => this.dots.clear());
  }

  get active(): boolean {
    return this.stop !== null;
  }

  /** 完全盖住了牌桌，下面不用再画。 */
  get covers(): boolean {
    return this.active && this.style.band > 1 && this.open > 0.98;
  }

  /** 提前备好角色，免得特写开场时才去下载。 */
  prepare(avatar: string): Promise<Puppet> {
    let puppet = this.cast.get(avatar);
    if (!puppet) {
      puppet = createPuppet(avatar);
      this.cast.set(avatar, puppet);
      puppet.catch(() => this.cast.delete(avatar));
    }
    return puppet;
  }

  skip(): void {
    this.stop?.();
  }

  async play(kind: CutKind, avatar: string, title: string, name: string, line = '', { cards = [], remaining, rivals = [], voice }: Extra = {}): Promise<CutCard[] | undefined> {
    if (!get().settings.cutscenes) {
      voice?.();
      return;
    }
    this.closing = false;
    const style = STYLES[kind];
    this.kind = kind;
    this.style = style;
    const late = new Promise<null>((resolve) => setTimeout(resolve, 700, null));
    const hero = await Promise.race([
      this.prepare(avatar)
        .then(async (puppet) => (await puppet.warm(this.unit * this.scene.ratio), puppet))
        .catch(() => null),
      late,
    ]);
    const others = await Promise.race([Promise.all(rivals.map((id) => createPuppet(id))).catch(() => []), late]);
    this.side = newId() % 2 ? 1 : -1; // 左右交替出场
    this.seed = Math.random() * 1000;
    this.hero = hero;
    this.rivals = (others ?? []).map((puppet) => ({ puppet, pop: 0 }));
    const { ratio, camera } = this.scene;
    this.cards = cards.map(() => ({ image: this.mask, open: 0 }));
    cards.forEach((card, i) => (this.cards[i]!.image = bigCard(card, Math.min(420, this.cardSpot(i).wide * ratio))));
    this.ghosts = [];
    this.flash = this.wobble = this.slide = 0;
    this.push = 1;
    this.particles.clear();
    this.particles.density = this.scene.rich ? 1 : 0.4;
    this.camera.width = camera.width;
    this.camera.height = camera.height;
    this.camera.update();

    let done = false;
    const over = new Promise<void>((resolve) => {
      this.stop = () => {
        if (done) return;
        done = true;
        resolve();
      };
    });
    const id = newId();
    set({ cut: { id, kind, title, name, line, length: style.length, side: this.side } });
    sfx.cut(kind);
    voice?.();
    const hidden = remaining === UNKNOWN_COUNT || remaining === null;
    const left = hidden ? 7 : (remaining ?? 0);
    if (hero) {
      hero.cards = cards.length > 1 ? hidden ? left : Math.min(13, cards.length + left) : 0;
      hero.load = [];
      hero.facing = 0;
      hero.tableFront = true;
      // 出手的那只手朝着大字那边
      hero.aim = this.side > 0 ? -1 : 1;
      hero.play(kind === 'flop' ? 'lose' : kind === 'triumph' ? 'win' : 'idle', 0);
      hero.mood(kind === 'flop' ? 'sad' : 'smug');
      for (let i = 0; i < 12; i += 1) hero.update(1 / 30);
    }
    this.enter(cards, left);
    void this.tweens.run(200, (k) => (this.open = k), { curve: ease.back });
    void this.tweens.wait(style.length).then(() => this.stop?.());
    await over;
    // 收场很快：色带合拢
    this.closing = true;
    const shown = this.from.length || this.cards.some((card) => card.open > 0);
    const handoff = kind === 'four_one' || kind === 'straight_flush'
      ? shown ? this.cards.map((_, i) => this.cardSpot(i)) : []
      : undefined;
    if (hero) hero.load = [];
    this.tweens.finish();
    this.stop = () => undefined;
    set((s) => (s.cut?.id === id ? { cut: null } : {}));
    await this.tweens.run(150, (k) => (this.open = 1 - k), { curve: ease.in });
    this.hero = null;
    this.rivals = [];
    this.cards = [];
    this.stop = null;
    return handoff;
  }

  // ---------------------------------------------------------------- 构图

  private get tall(): boolean {
    return this.scene.camera.width / this.scene.camera.height < 0.9;
  }

  /** 一个画稿单位多少像素。竖屏按宽度来，让头发刚好撑满两边。 */
  private get unit(): number {
    const { width, height } = this.scene.camera;
    return this.tall ? (width * (0.62 + this.style.zoom * 0.62)) / 780 : (height * this.style.zoom) / UNITS;
  }

  /** 脸定格的位置。竖屏的大字压在胸口，脸放高一些。 */
  private get spot(): [number, number] {
    const { width, height } = this.scene.camera;
    return this.tall ? [width / 2, height * (this.style.face - 0.1)] : [width * (0.5 + this.side * 0.26), height * this.style.face];
  }

  private burst(burst: Omit<Burst, 'at'> & { x?: number; y?: number }): void {
    const { width: w, height: h } = this.scene.camera;
    const [x, y] = this.spot;
    this.particles.emit({ ...burst, at: new Vec((((burst.x ?? x / w) - 0.5) * w * 2) / h, -((burst.y ?? y / h) - 0.5) * 2, 0) });
  }

  /** 角色的走位和定格那一下。 */
  private enter(cards: readonly Card[], left: number): void {
    const { kind, hero, tweens } = this;
    const hit = (strength: number, colors: string[]) => {
      this.flash = 0.9;
      void tweens.run(260, (k) => (this.flash = 0.9 * (1 - k)));
      this.wobble = strength;
      this.burst({ shape: ['spark', 'star', 'shard'], count: 46, colors, spread: 0.3, ball: true, speed: [0.6, 2.4], gravity: 0.6, drag: 1.4, size: [0.05, 0.16], life: [0.5, 1.3], spin: 8, glow: 0.2 });
      this.burst({ shape: 'streak', count: 26, colors: ['#ffffff', ...colors], spread: 0.5, ball: true, speed: [2.2, 4], gravity: 0, drag: 2, size: [0.2, 0.5], life: [0.25, 0.5], glow: 0.6 });
    };
    const spread = (from: number, gap = 55) => this.cards.forEach((card, i) => void tweens.run(420, (k) => (card.open = k), { delay: from + i * gap, curve: ease.out }));
    this.from = [];
    if (kind === 'declare') {
      // 从远处一路冲到镜头前，急停定格，再缓缓逼近；随后三位对手的格子逐个弹出来，踩着三连号
      hero?.play('declare');
      this.push = 0.02;
      void tweens
        .run(520, (k) => (this.push = 0.02 + 1.02 * k), { curve: ease.in })
        .then(() => {
          hit(1, ['#ffd34d', '#ffffff', '#ff7a1f']);
          void tweens.run(2100, (k) => (this.push = 1.04 + 0.07 * k), { curve: ease.linear });
        });
      this.rivals.forEach((rival, i) => {
        void tweens.run(240, (k) => (rival.pop = k), { delay: [840, 1020, 1200][i], curve: ease.back });
        void tweens.wait([840, 1020, 1200][i]!).then(() => {
          rival.puppet.play('shock');
          this.wobble = Math.max(this.wobble, 0.4);
        });
      });
      return;
    }
    this.slide = 1;
    const throws = hero && (kind === 'four_one' || kind === 'straight_flush' || kind === 'solo');
    if (throws) {
      // 攥着牌冲进来，站定亮一下相，再全甩出去
      hero.load = cards;
      hero.play('slam');
      void tweens.run(PICKUP_MS, (k) => {
        if (k === 1) hero.cards = left;
      }, { curve: ease.linear });
      void tweens.wait(SLAM_MS).then(() => {
        if (this.closing) return;
        const [x, y, k] = this.stand;
        this.from = cards.map((_, i) => {
          const { at, right, down } = hero.hand('throw', i, cards.length);
          const width = Math.max(0.001, Math.hypot(...right));
          return {
            x: x + at[0] * k, y: y + at[1] * k, angle: Math.atan2(right[1], right[0]), wide: width * k,
            high: ((right[0] * down[1] - right[1] * down[0]) / width) * k,
            skew: ((right[0] * down[0] + right[1] * down[1]) / width) * k,
          };
        });
        hero.load = [];
        this.wobble = Math.max(this.wobble, 0.6);
        sfx.throw(kind === 'straight_flush' ? 'straight_flush' : 'four_one');
        spread(0, 0);
      });
    } else spread(kind === 'four_one' || kind === 'straight_flush' ? 120 : 240);
    void tweens
      .run(280, (k) => (this.slide = 1 - k), { curve: ease.out })
      .then(() => {
        hit(kind === 'four_one' ? 0.9 : 0.45, kind === 'flop' ? ['#cfdcf5', '#8ba0cc'] : [this.style.colors[2], '#ffffff', '#ffe27a']);
        void tweens.run(this.style.length, (k) => (this.slide = -0.03 * k), { curve: ease.linear });
      });
    if (kind === 'triumph') for (let i = 0; i < 7; i += 1) this.burst({ shape: ['paper', 'star'], count: 12, colors: ['#ff5f6d', '#ffffff', '#4bd0ff', '#7be08a', '#c98bff'], x: 0.1 + i * 0.13, y: -0.08, spread: 0.2, speed: [0, 0.5], up: [-0.6, 0], gravity: 0.9, drag: 0.8, size: [0.06, 0.12], life: [1.4, 2.2], spin: 9, delay: 0.25 + i * 0.12 });
  }

  update(dt: number): void {
    if (!this.active) return;
    this.time += dt;
    this.tweens.update(dt);
    this.particles.update(dt);
    this.hero?.update(dt);
    for (const { puppet } of this.rivals) puppet.update(dt);
    this.wobble *= Math.exp(-dt * 6);
    for (const ghost of this.ghosts) ghost.age += dt;
    this.ghosts = this.ghosts.filter((ghost) => ghost.age < 0.22);
    if (this.kind === 'four_one' && this.open > 0.9 && Math.random() < dt * 40) {
      this.burst({ shape: 'flame', count: 3, colors: ['#ffd23d', '#ff7a1f', '#ff3b1f'], x: Math.random(), y: 0.5 + this.style.band / 2, spread: 0.1, speed: [0, 0.2], up: [0.5, 1.2], gravity: -0.4, drag: 1, size: [0.12, 0.28], life: [0.4, 0.8], spin: 1, glow: 0.2 });
    }
    if (this.kind === 'straight_flush' && Math.random() < dt * 30) this.burst({ shape: ['spark', 'star'], count: 2, colors: ['#ffe27a', '#ffffff', '#c9a6ff', '#8fe4ff'], x: Math.random(), y: 0.2 + Math.random() * 0.6, spread: 0.1, speed: [0, 0.2], up: [0, 0.3], gravity: 0, size: [0.06, 0.18], life: [0.3, 0.7], glow: 0.3 });
  }

  // ---------------------------------------------------------------- 画

  draw(c: Ctx): void {
    if (!this.active) return;
    if (this.open <= 0) {
      // 色带合拢这一帧仍由特写画牌，帧尾导演才会把同一叠交给牌桌。
      if (this.closing && (this.kind === 'four_one' || this.kind === 'straight_flush')) this.fan(c);
      return;
    }
    const { style, side, time, scene } = this;
    const { width: w, height: h } = scene.camera;
    const [dark, main, light] = style.colors;
    const tilt = -style.tilt * side;
    const half = (style.band * this.open * h) / 2;
    const long = Math.hypot(w, h) * 0.62;
    const full = style.band > 1;
    c.save();
    c.translate(w / 2, h / 2);
    c.rotate(Math.sin(time * 74) * this.wobble * 0.02);
    c.scale(1 + this.wobble * 0.02, 1 + this.wobble * 0.02);
    c.translate(-w / 2 + Math.sin(time * 61) * this.wobble * h * 0.014, -h / 2 + Math.sin(time * 83) * this.wobble * h * 0.014);
    // 色带外压暗牌桌
    if (!full) {
      c.fillStyle = `rgba(10,6,24,${0.62 * Math.min(1, this.open)})`;
      c.fillRect(-w * 0.1, -h * 0.1, w * 1.2, h * 1.2);
    }

    /** 色带的一条边：撕纸一样的小锯齿。 */
    const rim = (up: boolean): [number, number][] => {
      const n = Math.ceil((long * 2) / (h * 0.055));
      return Array.from({ length: n + 1 }, (_, i) => [-long + (i * long * 2) / n, (up ? -1 : 1) * (half + (hash(i + (up ? 50 : 0) + this.seed) - 0.5) * h * 0.02)]);
    };
    const [top, bottom] = [rim(true), rim(false)];
    const line = (points: [number, number][], move = true) => points.forEach(([x, y], i) => (i || !move ? c.lineTo(x, y) : c.moveTo(x, y)));
    const band = () => {
      c.translate(w / 2, h / 2);
      c.rotate(tilt);
    };

    c.save();
    band();
    c.beginPath();
    line(top);
    line([...bottom].reverse(), false);
    c.closePath();
    c.clip();
    const fill = c.createLinearGradient(0, h * 0.5 * Math.min(1, style.band), side * w * 0.2, -h * 0.5 * Math.min(1, style.band));
    fill.addColorStop(0, dark);
    fill.addColorStop(0.62, main);
    fill.addColorStop(1, light);
    c.fillStyle = fill;
    c.fillRect(-long, -h, long * 2, h * 2);
    const [faceX, faceY] = this.spot;
    // 放射线的中心在角色背后
    const centre: [number, number] = [faceX - w / 2, faceY + h * 0.08 - h / 2];
    if (style.lines === 'burst') this.rays(c, centre, long * 1.5, main, light);
    else if (style.lines === 'dash') this.dashes(c, long, h, light);
    else this.rain(c, long, h, light);
    this.halftone(c, dark, long, h * Math.min(1, style.band));
    c.restore();

    const edging = (points: [number, number][], inward: number) => {
      c.lineJoin = 'round';
      c.beginPath();
      line(points);
      c.strokeStyle = '#fff';
      c.lineWidth = h * 0.02;
      c.stroke();
      c.beginPath();
      line(points.map(([x, y]) => [x, y + inward * h * 0.022]));
      c.strokeStyle = light;
      c.lineWidth = h * 0.007;
      c.stroke();
    };
    if (!full) {
      c.save();
      band();
      edging(top, 1);
      edging(bottom, -1);
      c.restore();
    }

    // 火星留在出牌者背后，别盖住手势和牌面。
    const behind = this.cards.length > 1;
    if (behind) {
      c.save();
      this.particles.draw(c, this.camera);
      c.restore();
    }
    // 角色：头可以探出上沿，下半身留在色带里
    c.save();
    if (!full) {
      c.beginPath();
      c.save();
      band();
      c.moveTo(-long, -h * 2);
      c.lineTo(long, -h * 2);
      line([...bottom].reverse(), false);
      c.closePath();
      c.restore();
      c.clip();
    }
    // 一张牌从肩后探出来；一把牌摆在最前面，撕边也不挡
    const single = this.cards.length === 1;
    if (single) this.fan(c);
    this.star(c);
    c.restore();
    if (!full) {
      c.save();
      band();
      edging(bottom, -1);
      c.restore();
    }
    if (!single) this.fan(c);
    if (this.rivals.length) this.panels(c);
    if (!behind) {
      c.save();
      this.particles.draw(c, this.camera);
      c.restore();
    }
    if (this.flash > 0.01) {
      c.fillStyle = `rgba(255,255,255,${this.flash})`;
      c.fillRect(-w * 0.1, -h * 0.1, w * 1.2, h * 1.2);
    }
    c.restore();
  }

  /** 从中心往外炸开的线：底下一圈慢慢转的宽条，上面是不停跳动的尖刺。 */
  private rays(c: Ctx, [x, y]: [number, number], r: number, main: string, light: string): void {
    c.save();
    c.translate(x, y);
    c.fillStyle = light;
    c.globalAlpha = 0.3;
    c.beginPath();
    for (let i = 0; i < 14; i += 1) {
      const a = (i * TAU) / 14 + this.time * 0.25;
      c.moveTo(0, 0);
      c.lineTo(Math.cos(a) * r, Math.sin(a) * r);
      c.lineTo(Math.cos(a + 0.22) * r, Math.sin(a + 0.22) * r);
    }
    c.fill();
    const glow = c.createRadialGradient(0, 0, 0, 0, 0, r * 0.42);
    glow.addColorStop(0, light);
    glow.addColorStop(1, `${main}00`);
    c.globalAlpha = 0.75;
    c.fillStyle = glow;
    c.fillRect(-r, -r, r * 2, r * 2);
    c.globalAlpha = 0.92;
    c.fillStyle = '#fff8dc';
    c.beginPath();
    const beat = Math.floor(this.time * 14) * 3.1;
    for (let i = 0; i < 96; i += 1) {
      if (hash(i + beat) < 0.5) continue;
      const a = (i * TAU) / 96;
      const from = r * (0.3 + hash(i + 5 + beat) * 0.32);
      const wide = 0.007 + hash(i + 9) * 0.016;
      c.moveTo(Math.cos(a) * from, Math.sin(a) * from);
      c.lineTo(Math.cos(a - wide) * r, Math.sin(a - wide) * r);
      c.lineTo(Math.cos(a + wide) * r, Math.sin(a + wide) * r);
    }
    c.fill();
    c.restore();
  }

  /** 横着掠过去的速度线。 */
  private dashes(c: Ctx, long: number, h: number, light: string): void {
    c.fillStyle = light;
    for (let i = 0; i < 46; i += 1) {
      const y = (hash(i + 21) - 0.5) * h * 0.9;
      const [size, thick] = [long * (0.25 + hash(i + 3) * 0.7), h * (0.002 + hash(i + 9) ** 3 * 0.016)];
      const travel = long * 2 + size;
      const x = -long - size + ((hash(i + 40) + this.time * (0.7 + hash(i) * 1.5)) % 1) * travel;
      const at = this.side > 0 ? -x - size : x;
      c.globalAlpha = 0.25 + hash(i + 77) * 0.5;
      c.beginPath();
      c.moveTo(at, y);
      c.quadraticCurveTo(at + size * 0.5, y - thick, at + size, y);
      c.quadraticCurveTo(at + size * 0.5, y + thick, at, y);
      c.fill();
    }
    c.globalAlpha = 1;
  }

  /** 垂头丧气时往下坠的竖线。 */
  private rain(c: Ctx, long: number, h: number, light: string): void {
    c.strokeStyle = light;
    c.lineCap = 'round';
    for (let i = 0; i < 70; i += 1) {
      const x = (hash(i + 21) * 2 - 1) * long;
      const size = h * (0.06 + hash(i + 3) * 0.16);
      const y = -h * 0.6 + ((hash(i + 40) + this.time * (0.5 + hash(i) * 0.6)) % 1) * h * 1.2;
      c.globalAlpha = 0.18 + hash(i + 77) * 0.3;
      c.lineWidth = h * 0.003;
      c.beginPath();
      c.moveTo(x, y);
      c.lineTo(x - size * 0.08, y + size);
      c.stroke();
    }
    c.globalAlpha = 1;
  }

  /** 漫画网点：靠下沿大，往上越来越小。 */
  private halftone(c: Ctx, dark: string, long: number, high: number): void {
    const cell = Math.max(10, high / 34);
    const key = `${dark}:${Math.round(cell * 10)}`;
    let tile = this.dots.get(key);
    if (!tile) {
      tile = document.createElement('canvas');
      tile.width = Math.round(cell * 2);
      tile.height = Math.ceil(high * 0.62);
      const d = tile.getContext('2d')!;
      d.fillStyle = dark;
      for (let row = 0; row * cell < tile.height + cell; row += 1) {
        const r = cell * 0.62 * ((row * cell) / tile.height) ** 0.9;
        for (const x of row % 2 ? [cell * 0.5, cell * 1.5] : [0, cell, cell * 2]) {
          d.beginPath();
          d.arc(x, row * cell, r, 0, TAU);
          d.fill();
        }
      }
      this.dots.clear();
      this.dots.set(key, tile);
    }
    c.save();
    c.translate(-long, high / 2 - tile.height);
    c.globalAlpha = 0.42;
    c.fillStyle = c.createPattern(tile, 'repeat-x')!;
    c.fillRect(0, 0, long * 2, tile.height);
    c.restore();
  }

  /** 第 i 张牌亮在哪儿、转多少、多宽。 */
  private cardSpot(i: number): CutCard {
    const { side, tall, cards } = this;
    const { width: w, height: h } = this.scene.camera;
    const [x, y] = this.spot;
    const n = cards.length;
    const off = i - (n - 1) / 2;
    // 只有一张：从角色肩后探出来，朝大字那边；竖屏大字在下面，就高过头顶
    if (n === 1) return tall ? { x: w * (0.5 - side * 0.3), y: h * 0.2, angle: -side * 0.17, wide: w * 0.28 } : { x: x - side * h * 0.26, y: y - h * 0.1, angle: -side * 0.2, wide: h * 0.35 };
    // 竖屏的两张：一左一右，跟袖口齐平，不挡脸
    if (n === 2 && tall) return { x: x + off * w * 0.7, y: y + h * 0.07, angle: off * 0.4, wide: w * 0.26 };
    // 其余的跟大字排在一起，斜度也一样：横屏在大字上方，竖屏在下方，一张都不挡
    const lean = side * 0.087;
    const wide = tall ? w * 0.2 : Math.min(h * 0.205, w * 0.11) * (n === 2 ? 1.15 : 1);
    const step = wide * (n === 2 ? 1.1 : 0.82);
    const [cx, cy] = tall ? [w / 2, h * 0.8] : [w * (0.5 - side * 0.255), h * 0.2];
    return { x: cx + off * step * Math.cos(lean), y: cy + off * step * Math.sin(lean) + (off * off - 1) * step * 0.05, angle: lean + off * 0.075, wide };
  }

  /** 从掌中每张牌的实际四角开始，按最短角度转正，向大字旁边铺开。 */
  private fan(c: Ctx): void {
    const { cards, side } = this;
    const [x, y] = this.spot;
    const { width: w, height: h } = this.scene.camera;
    const held = this.from.length > 0 && cards[0]!.open < 0.5;
    for (let n = 0; n < cards.length; n++) {
      const i = held ? cards.length - n - 1 : n;
      const { image, open } = cards[i]!;
      const start = this.from[i];
      if (!open && !start) continue;
      const { x: tx, y: ty, angle, wide } = this.cardSpot(i);
      const high = (wide * 337) / 240;
      const fromX = start?.x ?? x + this.slide * side * w * 0.7;
      const fromY = start?.y ?? y + h * 0.16;
      const turn = (start?.angle ?? angle + side * 0.15) - angle;
      const k = 1 - open;
      c.save();
      c.translate(fromX + (tx - fromX) * open, fromY + (ty - fromY) * open);
      c.rotate(angle + Math.atan2(Math.sin(turn), Math.cos(turn)) * k);
      c.transform(wide * open + (start?.wide ?? wide * 0.3) * k, 0, (start?.skew ?? 0) * k, high * open + (start?.high ?? high * 0.3) * k, 0, 0);
      c.shadowColor = 'rgba(20,4,30,.55)';
      c.shadowBlur = 18 * this.scene.ratio * open;
      c.drawImage(image, -0.5, -0.5, 1, 1);
      c.restore();
    }
  }

  /** 角色的脚底在画面上哪儿、一个画稿单位多少像素。 */
  private get stand(): [number, number, number] {
    const [x, y] = this.spot;
    const [fx, fy] = this.hero?.face ?? [0, 0];
    const k = this.unit * this.push;
    // 特写以头肩为主。常规头身比的眼位较高，给胸前的手势留出大字上方的位置。
    const anchor = this.hero?.natural ? Math.max(fy, -UNITS * 0.72) : fy;
    return [x + this.slide * this.side * this.scene.camera.width * 0.9 - fx * k, y - anchor * k, k];
  }

  /** 角色本人：先铺一层加粗的白边，再画本体，像贴纸。 */
  private star(c: Ctx): void {
    const { hero, side, scene } = this;
    if (!hero) return;
    const { width: w, height: h } = scene.camera;
    const [x, y, k] = this.stand;
    // 剪影：半分辨率足够
    const res = Math.min(1, scene.ratio) * 0.5;
    const [mw, mh] = [Math.ceil(w * res), Math.ceil(h * res)];
    if (this.mask.width !== mw || this.mask.height !== mh) [this.mask.width, this.mask.height] = [mw, mh];
    const m = this.mask.getContext('2d')!;
    m.setTransform(1, 0, 0, 1, 0, 0);
    m.globalCompositeOperation = 'source-over';
    m.clearRect(0, 0, mw, mh);
    m.setTransform(res * k, 0, 0, res * k, res * x, res * y);
    hero.draw(m, k * scene.ratio);
    m.setTransform(1, 0, 0, 1, 0, 0);
    m.globalCompositeOperation = 'source-in';
    m.fillStyle = this.style.colors[0];
    m.fillRect(0, 0, mw, mh);
    // 冲进来时拖着残影
    if (Math.abs(this.slide) > 0.02 && this.slide > 0) this.ghosts.push({ x: this.slide * side * w * 0.9, y: 0, k: 1, age: 0 });
    for (const ghost of this.ghosts) {
      c.globalAlpha = 0.28 * (1 - ghost.age / 0.22);
      c.drawImage(this.mask, ghost.x - this.slide * side * w * 0.9, 0, w, h);
    }
    c.globalAlpha = 0.5;
    c.drawImage(this.mask, side * -h * 0.022, h * 0.026, w, h);
    c.globalAlpha = 1;
    m.fillStyle = '#ffffff';
    m.fillRect(0, 0, mw, mh);
    const thick = Math.min(h * 0.0095, w * 0.015);
    for (let i = 0; i < 12; i += 1) c.drawImage(this.mask, Math.cos((i * TAU) / 12) * thick, Math.sin((i * TAU) / 12) * thick, w, h);
    c.save();
    c.translate(x, y);
    c.scale(k, k);
    hero.draw(c, k * scene.ratio);
    c.restore();
  }

  /** 三位对手各占一个斜格子，瞪大眼睛直哆嗦。 */
  private panels(c: Ctx): void {
    const { width: w, height: h } = this.scene.camera;
    const { tall, side } = this;
    const [pw, ph] = tall ? [w * 0.3, Math.min(h * 0.14, w * 0.33)] : [w * 0.135, h * 0.25];
    const lean = ph * 0.22;
    this.rivals.forEach(({ puppet, pop }, i) => {
      if (pop <= 0) return;
      const x = tall ? w * (0.18 + i * 0.32) : w * (side > 0 ? 0.105 + i * 0.148 : 0.895 - (2 - i) * 0.148);
      const y = tall ? h * 0.985 - ph / 2 : h * 0.835;
      c.save();
      c.translate(x + Math.sin(this.time * 70 + i * 2) * h * 0.0022, y + (1 - pop) * h * 0.3);
      c.rotate((i - 1) * 0.02);
      const frame = (grow: number) => {
        c.beginPath();
        c.moveTo(-pw / 2 + lean / 2 - grow, -ph / 2 - grow);
        c.lineTo(pw / 2 + lean / 2 + grow, -ph / 2 - grow);
        c.lineTo(pw / 2 - lean / 2 + grow, ph / 2 + grow);
        c.lineTo(-pw / 2 - lean / 2 - grow, ph / 2 + grow);
        c.closePath();
      };
      frame(h * 0.012);
      c.fillStyle = '#3a0508';
      c.fill();
      frame(h * 0.007);
      c.fillStyle = '#ffffff';
      c.fill();
      frame(0);
      c.clip();
      const g = c.createLinearGradient(0, -ph / 2, 0, ph / 2);
      g.addColorStop(0, '#2d3a86');
      g.addColorStop(1, '#8fb0ff');
      c.fillStyle = g;
      c.fillRect(-pw, -ph, pw * 2, ph * 2);
      // 背后竖着的惊恐线
      c.strokeStyle = 'rgba(12,16,60,.55)';
      c.lineWidth = Math.max(1, h * 0.0026);
      c.beginPath();
      for (let n = 0; n < 16; n += 1) {
        const lx = -pw * 0.6 + (n * pw * 1.2) / 15;
        c.moveTo(lx, -ph / 2);
        c.lineTo(lx, -ph / 2 + ph * (0.2 + hash(n + i * 9) * 0.4));
      }
      c.stroke();
      const k = Math.max(ph / 330, pw / 330);
      c.scale(k, k);
      c.translate(-puppet.face[0], -puppet.face[1] + 34);
      puppet.draw(c, k * this.scene.ratio);
      c.restore();
    });
  }
}
