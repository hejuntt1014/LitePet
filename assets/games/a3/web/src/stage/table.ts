import { UNKNOWN_COUNT, detectHand, rankOf, straightValue, suitOf, type Card, type GameView, type HandType, type RoomView, type SeatView } from '@a3/core';
import { sfx } from '../audio.ts';
import { relative } from '../store.ts';
import { CARD_H, CARD_W, drawCard, drawShadow, tiltOf, type CardSprite } from './cards.ts';
import { LENGTH, PICKUP_MS } from './clips.ts';
import type { CutCard } from './cut.ts';
import { drawTitle, PASS_INK, plane, type Effects } from './fx.ts';
import { HEIGHT, RELEASE_MS, UNITS, createPuppet, type Clip, type Puppet, type PuppetLayer } from './puppet.ts';
import { whenWiped } from './kept.ts';
import { handRects } from './rects.ts';
import { TABLE_R, TABLE_TOP, type Scene } from './scene.ts';
import { Turn, Vec, type Camera } from './space.ts';
import { damp, ease, type Ease, type Tweens } from './tween.ts';

/** 牌桌上的一切：座位上的角色、桌面上打出的牌、飞来飞去的牌。下标 0–3 都是相对座位；等人的时候从 0 号座看过去，人人看到的一样。 */
type Ctx = CanvasRenderingContext2D;

interface Pose {
  at: Vec;
  turn: Turn;
  scale: number;
}
const pose = (at: Vec, turn: Turn, scale: number): Pose => ({ at, turn, scale });

interface Seat {
  /** 谁坐在这儿。 */
  who: string | null;
  /** 脚下的位置。 */
  at: Vec;
  /** 正在换座位，位置由动画管着。 */
  moving: boolean;
  /** 第几趟：没跳完又换了地方，前一趟就作废。 */
  trip: number;
  /** 开局时自己缩进左下角的头像，走到哪一步了，0–1。 */
  shrunk: number;
  ready: boolean;
  avatar: string | null;
  puppet: Puppet | null;
  /** 空位，摆一张凳子。 */
  empty: boolean;
  count: number;
  /** 掉线、托管时褪色。 */
  grey: boolean;
  /** 出场时从小变大。 */
  grown: number;
}

const vacant = (): Seat => ({ who: null, at: new Vec(), moving: false, trip: 0, shrunk: 0, ready: false, avatar: null, puppet: null, empty: false, count: 0, grey: false, grown: 1 });
const FLIP = Turn.axis('y', Math.PI);
const TAU = Math.PI * 2;
/** 开局时大家走到打牌的位置要多久，毫秒。 */
const WALK_MS = 950;
const smooth: Ease = (t) => t * t * (3 - 2 * t);

/** 桌面上的摆放顺序：成组的在前，顺子从小到大。 */
export function arrange(cards: readonly Card[], type: HandType): Card[] {
  if (type === 'straight' || type === 'straight_flush') return [...cards].sort((a, b) => straightValue(rankOf(a)) - straightValue(rankOf(b)));
  const count = (card: Card) => cards.filter((other) => rankOf(other) === rankOf(card)).length;
  return [...cards].sort((a, b) => count(b) - count(a) || b - a);
}

/** 让角色站在场景里的某一点，脚底对准那一点。squash 小于 1 时压扁。 */
export function stand(c: Ctx, scene: Scene, puppet: Puppet, at: Vec, size = 1, squash = 1, pass: PuppetLayer = 'all'): void {
  const p = scene.camera.project(at);
  const k = (p.scale * HEIGHT * size) / UNITS;
  c.save();
  c.translate(p.x, p.y);
  if (puppet.natural) c.scale(k, k);
  else c.scale(k * (2 - squash), k * squash);
  puppet.draw(c, k * scene.ratio, pass);
  c.restore();
}

/** 一个人在屏幕上的位置：头顶（x, y）、半个头宽 r、名牌挂在哪儿（fx, fy）。 */
export interface Anchor {
  x: number;
  y: number;
  r: number;
  fx: number;
  fy: number;
}

export class TableView {
  seats: Seat[] = [0, 1, 2, 3].map(vacant);
  private readonly piles: (CardSprite[] | null)[] = [null, null, null, null];
  /** 正在发、正在收的牌。 */
  private readonly loose = new Set<CardSprite>();
  /** 刚从指间飞出来的牌，落桌前扇面第一张盖在最上面。 */
  private readonly thrown = new Set<CardSprite>();
  /** 谁面前写着“不出”，以及它弹出来的程度。 */
  private readonly passes: (number | null)[] = [null, null, null, null];
  private passTitle: HTMLCanvasElement | null = null;
  /** 轮到谁，谁脚下亮一圈光。 */
  private lit = 0;
  private haloAt = 0;
  private halo = 0;
  private time = 0;
  private ticket = 0;
  /** 正在等人，四个座位都看得见。 */
  private lounge = false;

  constructor(
    private readonly scene: Scene,
    private readonly fx: Effects,
    private readonly tweens: Tweens,
  ) {
    this.layout();
    whenWiped(() => (this.passTitle = null));
  }

  private get size(): number {
    return this.scene.size;
  }

  /** 画幅变化时重新安排站位。 */
  layout(): void {
    const { spots } = this.scene;
    this.seats.forEach((seat, i) => seat.moving || seat.at.set(spots[i]![0], 0, spots[i]![1]));
  }

  // ---------------------------------------------------------------- 座位

  /**
   * 按房间摆好角色。等人的时候（lounge）四个座位都看得见，自己也站在桌边；打牌时自己在镜头这边，不出现。
   * 人按 userId 认：换了座位的跳过去；how 是 'walk' 时大家绕着桌子走到各自的位置，自己缩进头像，走完才返回。
   */
  async setSeats(room: RoomView | null, me: number | null, lounge = false, how: 'hop' | 'walk' = 'hop'): Promise<void> {
    const view = lounge ? 0 : (me ?? 0);
    const before = this.seats;
    const { spots } = this.scene;
    const players = before.map((_, rel) => room?.seats[(rel + view) % 4] ?? null);
    const moves: Promise<void>[] = [];
    // 换了人但角色没换（比如下一桌、回放），也当成同一个，免得闪一下
    const known = (player: SeatView, rel: number) => before.find((seat) => seat.who === player.userId) ?? (before[rel]!.avatar === player.avatar && !players.some((other) => other?.userId === before[rel]!.who) ? before[rel]! : null);
    const next = players.map((player, rel) => (player && known(player, rel)) ?? vacant());
    for (const seat of before) if (!next.includes(seat)) this.leave(seat);
    this.seats = next;
    next.forEach((seat, rel) => {
      const player = players[rel]!;
      const from = before.indexOf(seat);
      seat.who = player?.userId ?? null;
      seat.grey = !!player && !player.isBot && (!player.online || player.trustee);
      seat.puppet?.grey(seat.grey ? 1 : 0);
      seat.empty = !!room && !player && (lounge || rel !== 0);
      const hidden = rel === 0 && !lounge;
      if (from >= 0 && from !== rel && this.lounge && how === 'walk') moves.push(this.walk(seat, from, me ?? 0, rel));
      else if (from >= 0 && from !== rel && this.lounge && lounge) moves.push(this.hop(seat, rel));
      else if (!seat.moving) seat.at.set(spots[rel]![0], 0, spots[rel]![1]);
      // 自己缩进头像
      if (hidden && seat.puppet && how === 'walk') moves.push(this.tuck(seat));
      if (hidden && seat.shrunk > 0) return;
      const avatar = hidden ? null : (player?.avatar ?? null);
      if (lounge && player?.ready && !seat.ready && !player.isBot) seat.puppet?.play('cheer');
      seat.ready = !!player?.ready;
      if (avatar === seat.avatar) return;
      if (seat.avatar) this.leave(seat, hidden);
      seat.avatar = avatar;
      if (avatar) void this.join(seat, avatar);
    });
    this.lounge = lounge;
    if (how === 'walk') this.scene.pace = 2.7;
    await Promise.all(moves);
    if (how === 'walk') this.scene.pace = 4.2;
  }

  /** 人走了，原地冒一团烟。 */
  private leave(seat: Seat, quiet = false): void {
    if (seat.puppet && !quiet) this.fx.puff(seat.at.clone().setY(0.5));
    seat.puppet = null;
    seat.avatar = null;
  }

  /** 从桌边跳到另一个座位。 */
  private async hop(seat: Seat, rel: number): Promise<void> {
    const from = seat.at.clone();
    const trip = (seat.trip += 1);
    seat.moving = true;
    seat.puppet?.play('cheer');
    await this.tweens.run(430, (k) => {
      if (trip !== seat.trip) return;
      const [x, z] = this.scene.spots[rel]!;
      seat.at.mix(from, new Vec(x, 0, z), k).setY(Math.sin(k * Math.PI) * 1.15);
    }, { curve: ease.linear });
    if (trip !== seat.trip) return;
    seat.moving = false;
    this.fx.puff(seat.at.clone().setY(0.15), ['#ffffff', '#ffeccc']);
    sfx.pop();
    this.watch(null);
    if (seat.puppet) seat.puppet.aim = seat.at.x > 0 ? -1 : 1;
  }

  /** 绕着桌边一蹦一蹦地走：所有人朝同一个方向转同样多，座次不变。 */
  private async walk(seat: Seat, from: number, me: number, rel: number): Promise<void> {
    const steps = me === 3 ? 1 : -me;
    const trip = (seat.trip += 1);
    seat.moving = true;
    await this.tweens.run(WALK_MS, (k) => {
      if (trip !== seat.trip) return;
      const place = (from + steps * k + 4) % 4;
      const i = Math.floor(place);
      const [a, b] = [this.scene.spots[i % 4]!, this.scene.spots[(i + 1) % 4]!];
      const turn = ((place - i) * Math.PI) / 2;
      seat.at.set(a[0] * Math.cos(turn) + b[0] * Math.sin(turn), Math.abs(Math.sin(k * Math.PI * 3 * Math.abs(steps))) * 0.13, a[1] * Math.cos(turn) + b[1] * Math.sin(turn));
    }, { curve: smooth });
    if (trip !== seat.trip) return;
    seat.moving = false;
    const [x, z] = this.scene.spots[rel]!;
    seat.at.set(x, 0, z);
    if (seat.puppet) seat.puppet.aim = x > 0 ? -1 : 1;
  }

  /** 自己从桌边飞进左下角的头像。 */
  private async tuck(seat: Seat): Promise<void> {
    seat.shrunk = 1e-3;
    await this.tweens.run(WALK_MS * 0.8, (k) => (seat.shrunk = Math.max(1e-3, k)), { curve: smooth, delay: WALK_MS * 0.2 });
    seat.puppet = null;
    seat.avatar = null;
    seat.shrunk = 0;
    sfx.pop();
  }

  private async join(seat: Seat, avatar: string): Promise<void> {
    try {
      const puppet = await createPuppet(avatar);
      if (seat.avatar !== avatar || seat.puppet || !this.seats.includes(seat)) return;
      seat.puppet = puppet;
      puppet.cards = seat.count;
      puppet.tableFront = this.seats.indexOf(seat) === 2;
      puppet.grey(seat.grey ? 1 : 0);
      // 用靠桌子那只手出牌，另一只手端牌
      puppet.aim = seat.at.x > 0 ? -1 : 1;
      this.fx.puff(seat.at.clone().setY(0.4), ['#ffffff', '#fff3c4']);
      sfx.pop();
      if (!puppet.natural) puppet.play('cheer');
      this.watch(null);
      await this.tweens.run(340, (k) => (seat.grown = k), { curve: ease.back });
    } catch (error) {
      console.warn(`角色 ${avatar} 没能加载`, error);
      if (seat.avatar === avatar) seat.avatar = null; // 下次同步时再试
    }
  }

  /** 每一帧告诉各家的角色自己说话有多响。 */
  speak(levels: readonly number[]): void {
    this.seats.forEach((seat, rel) => seat.puppet && (seat.puppet.voice = levels[rel]!));
  }

  act(rel: number, clip: Clip): void {
    const puppet = this.seats[rel]!.puppet;
    if (!puppet) return;
    puppet.tableFront = rel === 2;
    puppet.play(clip);
  }

  puppetOf(rel: number): Puppet | null {
    return this.seats[rel]!.puppet;
  }

  /** 头顶位置，飞出去的东西从这儿起落。 */
  headOf(rel: number): Vec {
    return this.seats[rel]!.at.clone().setY(2.02 * this.size);
  }

  /** “头游”写在身上：不挡脸，也不会钻到屏幕上边的按钮底下。 */
  chestOf(rel: number): Vec {
    const { camera } = this.scene;
    const p = camera.project(this.seats[rel]!.at);
    return camera.unproject(p.x, p.y - 0.7 * p.scale * this.size, p.depth);
  }

  /** 界面挂名牌、放气泡用的坐标。人是立着画的，所以头在脚的正上方，不能按透视去投影头顶。 */
  anchorOf(rel: number, camera: Camera): Anchor {
    const { x, y, scale } = camera.project(this.seats[rel]!.at);
    const k = scale * this.size;
    const head = { x, y: y - 1.98 * k, r: 0.46 * k };
    // 桌子跟前那位（等人时才看得见）的牌子不能压着桌子：横屏在身子右边，竖屏在脚下
    if (rel === 0) return this.scene.tall ? { ...head, fx: x, fy: y } : { ...head, fx: x + 0.66 * k, fy: y - 0.42 * k };
    // 竖屏三位都挂在头顶；横屏左右两位挂在腿前，对家的腿被桌子挡着，挂在头的旁边
    if (this.scene.tall) return { ...head, fx: x, fy: head.y };
    return rel === 2 ? { ...head, fx: x + 0.62 * k, fy: y - 1.42 * k } : { ...head, fx: x, fy: y - 0.06 * k };
  }

  /** 角色手里的牌在场景里的位置、角度和大小：飞出去的牌从这儿起步，和手里那张严丝合缝。 */
  private inHand(rel: number, which: 'throw' | 'hold', index: number, total: number): Pose {
    const seat = this.seats[rel]!;
    const { camera } = this.scene;
    if (!seat.puppet) return pose(this.headOf(rel), camera.facing, 0.28);
    const p = camera.project(seat.at);
    const unit = (HEIGHT * this.size * Math.max(0.01, seat.grown)) / UNITS;
    const { at, right, down } = seat.puppet.hand(which, index, total);
    const { turn, scale } = tiltOf([right[0] * unit, right[1] * unit], [down[0] * unit, down[1] * unit]);
    return pose(camera.unproject(p.x + at[0] * unit * p.scale, p.y + at[1] * unit * p.scale, p.depth), camera.facing.times(turn), scale);
  }

  private setHand(rel: number, count: number): void {
    const seat = this.seats[rel]!;
    seat.count = rel === 0 ? 0 : count === UNKNOWN_COUNT ? 7 : count;
    if (seat.puppet) {
      seat.puppet.cards = seat.count;
      seat.puppet.receiving = false;
    }
  }

  // ---------------------------------------------------------------- 桌面上的牌

  /** 各家出牌的位置，牌微微立起来朝向镜头。 */
  private pilePose(rel: number, index: number, total: number): Pose {
    const { tall } = this.scene;
    const scale = tall ? 0.94 : 0.74;
    const [x, z] = [[0, 0.8], [tall ? 0.9 : 0.98, -0.12], [0, -0.82], [tall ? -0.9 : -0.98, -0.12]][rel]!;
    // 牌多时收紧间距，四家的牌各占一方，互不相压；竖屏看下去更陡，前后错得开，可以摆宽一些
    const gap = Math.min(CARD_W * scale * 0.56, ((rel % 2 ? (tall ? 1.24 : 0.96) : tall ? 1.3 : 1.1) - CARD_W * scale) / Math.max(1, total - 1));
    const off = index - (total - 1) / 2;
    const tilt = tall ? 0.22 : 0.3;
    const at = new Vec(x! + off * gap, TABLE_TOP + 0.012 + (Math.sin(tilt) * CARD_H * scale) / 2 + index * 0.007, z! + index * 0.004 + Math.abs(off) * 0.012);
    return pose(at, Turn.euler(-Math.PI / 2 + tilt, 0, -off * 0.045), scale);
  }

  pileCentre(rel: number): Vec {
    return this.pilePose(rel, 0, 1).at.setY(TABLE_TOP + 0.02);
  }

  /** “不出”写在哪儿：各家出牌的地方，对家的往桌子中间挪，别压住手里的牌。 */
  wordAt(rel: number): Vec {
    return this.pileCentre(rel).add(new Vec(0, 0.1, rel === 2 ? 0.34 : 0));
  }

  private clearPile(rel: number): void {
    for (const card of this.piles[rel] ?? []) this.thrown.delete(card);
    this.piles[rel] = null;
    this.passes[rel] = null;
  }

  /** 直接摆成某个局面的样子，不播动画。 */
  sync(game: GameView | null, me: number | null): void {
    this.ticket += 1;
    this.loose.clear();
    this.thrown.clear();
    for (let index = 0; index < 4; index += 1) {
      const rel = relative(index, me);
      const rest = game?.phase === 'finished' ? (game.revealedHands?.[index] ?? null) : null;
      this.setHand(rel, !game || rest ? 0 : game.counts[index]!);
      const move = game?.trick[index] ?? null;
      // 终局时，没出完的人把余牌摊在自己面前。
      const left = !!rest && rest.length > 0;
      const cards = left ? rest : move?.type === 'play' ? move.cards : [];
      const shown = this.piles[rel] ?? [];
      if (cards.length !== shown.length || !cards.every((card) => shown.some((sprite) => sprite.card === card))) {
        const order = left ? [...cards].sort((a, b) => b - a) : arrange(cards, detectHand(cards)?.type ?? 'single');
        this.piles[rel] = order.length ? order.map((card, i) => this.sprite(card, this.pilePose(rel, i, order.length))) : null;
      }
      this.passes[rel] = !left && move?.type === 'pass' ? 1 : null;
    }
  }

  private sprite(card: Card, { at, turn, scale }: Pose, visible = true): CardSprite {
    return { card, at: at.clone(), turn, scale, visible };
  }

  /** 沿弧线飞过去；spin 是绕牌面转的圈数。 */
  private fly(sprite: CardSprite, target: Pose | (() => Pose), { ms, delay = 0, lift = 0.3, spin = 0, curve = ease.inOut as Ease, via }: { ms: number; delay?: number; lift?: number; spin?: number; curve?: Ease; via?: Vec }): Promise<void> {
    let from: Pose | null = null;
    const middle = via ?? new Vec();
    return this.tweens.run(
      ms,
      (k) => {
        from ??= pose(sprite.at.clone(), sprite.turn, sprite.scale);
        const to = typeof target === 'function' ? target() : target;
        if (!via) {
          middle.mix(from.at, to.at, 0.5);
          middle.y += lift;
        }
        const j = 1 - k;
        sprite.at.set(0, 0, 0).add(from.at, j * j).add(middle, 2 * j * k).add(to.at, k * k);
        const turn = Turn.mix(from.turn, to.turn, Math.min(1, Math.max(0, k)));
        sprite.turn = spin ? turn.times(Turn.axis('z', spin * TAU * j)) : turn;
        sprite.scale = from.scale + (to.scale - from.scale) * k;
      },
      { curve, delay },
    );
  }

  /** 牌从哪里出发：自己从屏幕上的手牌，别人从角色扬起的手里。 */
  private origin(rel: number, card: Card, index: number, total: number): Pose {
    const { camera } = this.scene;
    if (rel !== 0) return this.inHand(rel, 'throw', index, total);
    const rect = handRects.get(card);
    const depth = 2.4;
    const x = rect ? rect.x + rect.width / 2 : camera.width / 2 + index * 20;
    const y = rect ? rect.y + rect.height / 2 : camera.height * 0.86;
    return pose(camera.unproject(x, y, depth), camera.facing, ((rect?.width ?? 90) * depth) / camera.focal / CARD_W);
  }

  /** 特写中亮过的牌直接从镜头里的位置落桌，不再回到手里。 */
  private revealed(card: CutCard, goal: Pose): Pose {
    const { camera } = this.scene;
    const depth = camera.project(goal.at).depth;
    return pose(camera.unproject(card.x, card.y, depth), camera.facing.times(Turn.axis('z', -card.angle)), (card.wide * depth) / (camera.focal * CARD_W));
  }

  /** 同一手牌一起飞。松手沿手腕来向，低弧落桌后只剩贴着桌面的减速滑动。 */
  private async toss(sprites: CardSprite[], goals: Pose[], earlier: Vec | undefined, type: HandType, land: (i: number) => void): Promise<void> {
    const { camera } = this.scene;
    const heavy = type === 'four_one' || type === 'straight_flush';
    const ms = heavy ? 260 : 230 + (sprites.length - 1) * 9;
    const start = camera.project(sprites[0]!.at);
    const before = earlier && camera.project(earlier);
    const routes = sprites.map((card, i) => {
      const goal = goals[i]!;
      const a = camera.project(card.at);
      const b = camera.project(goal.at);
      const [dx, dy] = [b.x - a.x, b.y - a.y];
      const square = dx * dx + dy * dy;
      // 一叠牌在离手时有共同的速度。落点铺开时各自保留朝前的分量。
      const contact = 0.69 + (type === 'full_house' && i >= 3 ? 0.1 : i * 0.012);
      const velocityScale = (ms * contact) / 60;
      const [vx, vy] = before ? [(start.x - before.x) * velocityScale, (start.y - before.y) * velocityScale] : [dx, dy];
      const projected = square > 1 ? (vx * dx + vy * dy) / square : 0;
      const speed = projected > 0.04 ? Math.min(1.55, Math.max(0.66, projected)) : 1;
      const side = projected > 0.04 ? Math.max(-0.58, Math.min(0.58, (vx * dy - vy * dx) / (square * projected))) * speed : 0;
      const lift = Math.min(Math.sqrt(square) * 0.04, b.scale * (heavy ? 0.085 : 0.045));
      return { card, goal, a, b, dx, dy, speed, side, lift, contact, turn: card.turn, startSize: card.scale * a.scale, endSize: goal.scale * b.scale, landed: false };
    });
    await this.tweens.run(ms, (t) => {
      routes.forEach((r, i) => {
        const { a, b, dx, dy, card, goal, contact } = r;
        const u = Math.min(1, t / contact);
        const v = 1 - u;
        const slip = 0.1;
        // 三次 Hermite 曲线的末速等于滑行初速，触桌时不急停、不倒退。
        const endSpeed = (2 * slip * contact) / (1 - contact);
        const along = t < contact
          ? (1 - slip) * smooth(u) + r.speed * u * v * v - endSpeed * u * u * v
          : 1 - slip * ((1 - t) / (1 - contact)) ** 2;
        const across = r.side * u * v * v;
        const x = a.x + dx * along + dy * across;
        const y = a.y + dy * along - dx * across - r.lift * 16 * u * u * v * v;
        const depth = a.depth + (b.depth - a.depth) * along;
        card.at.copy(t === 1 ? goal.at : camera.unproject(x, y, depth));
        card.turn = Turn.mix(r.turn, goal.turn, smooth(u));
        // 掌间小牌与桌面可读尺寸差距大，滑到终点才完成缩放。
        card.scale = ((r.startSize + (r.endSize - r.startSize) * smooth(t)) * depth) / camera.focal;
        if (t >= contact && !r.landed) {
          r.landed = true;
          land(i);
        }
      });
    }, { curve: ease.linear });
  }

  /** 出牌：牌型不同，飞行方式和落地特效都不同。返回时牌已落定。 */
  async play(rel: number, cards: readonly Card[], type: HandType, left: number | null, reveal?: readonly CutCard[]): Promise<void> {
    const ticket = this.ticket;
    const order = arrange(cards, type);
    const seat = this.seats[rel]!;
    let earlier: Vec | undefined;
    if (reveal) {
      if (left !== null) this.setHand(rel, left);
      if (rel !== 0) this.act(rel, 'idle');
    } else if (rel !== 0) {
      if (seat.puppet) seat.puppet.load = order;
      this.act(rel, 'play');
      // 食指还在挑牌时，牌仍留在另一只手里。切到夹牌姿势的同一帧再扣张数。
      if (left !== null) void this.tweens.run(PICKUP_MS, (k) => {
        if (k === 1 && ticket === this.ticket && this.seats[rel] === seat) this.setHand(rel, left);
      }, { curve: ease.linear });
      void this.tweens.run(RELEASE_MS - 60, (k) => {
        if (k === 1 && ticket === this.ticket && seat.puppet?.load === order) earlier = this.inHand(rel, 'throw', 0, order.length).at;
      }, { curve: ease.linear });
      await this.tweens.wait(RELEASE_MS);
      if (ticket !== this.ticket) {
        if (seat.puppet?.load === order) seat.puppet.load = [];
        return;
      }
    }
    // 先逐张记下扇面里的真实位置和角度，再松手。
    const goals = order.map((_, i) => this.pilePose(rel, i, order.length));
    const origins = order.map((card, i) => reveal
      ? reveal[i] ? this.revealed(reveal[i]!, goals[i]!) : goals[i]!
      : this.origin(rel, card, i, order.length));
    if (seat.puppet?.load === order) seat.puppet.load = [];
    this.clearPile(rel);
    if (!reveal) sfx.throw(type);
    const centre = this.pileCentre(rel);
    this.fx.prelude(type, centre);
    const start = origins[0]!.at;
    const sprites = order.map((card, i) => this.sprite(card, origins[i]!));
    if (rel !== 0 && !reveal) for (const sprite of sprites) this.thrown.add(sprite);
    this.piles[rel] = sprites;
    const suit = suitOf(order[type === 'four_one' ? 0 : order.length - 1]!);
    const land = (i: number) => {
      this.thrown.delete(sprites[i]!);
      if (ticket !== this.ticket) return;
      sfx.land(type, i, order[i]!);
      this.fx.touch(type, sprites[i]!.at.clone().setY(TABLE_TOP + 0.02), i, suitOf(order[i]!));
    };
    if (type === 'four_one' || type === 'straight_flush') sfx.charge(type);
    // 最后一手给手臂留足收势时间，避免欢呼从出手中途起跳。
    const recover = !reveal && rel !== 0 && left === 0 ? this.tweens.wait(LENGTH.play! * 1000 - RELEASE_MS) : undefined;
    if (reveal?.length === 0) sprites.forEach((_, i) => land(i));
    else await this.toss(sprites, goals, earlier, type, land);
    if (ticket !== this.ticket) return;
    if (type !== 'single') {
      sfx.finish(type);
      this.fx.finish(type, centre, suit, start);
    }
    // 大牌会吓到别人
    if (type === 'four_one' || type === 'straight_flush') for (const other of [1, 2, 3]) if (other !== rel) this.act(other, 'shock');
    if (recover) await recover;
  }

  async pass(rel: number): Promise<void> {
    this.clearPile(rel);
    this.act(rel, 'pass');
    await this.tweens.run(220, (k) => (this.passes[rel] = k), { curve: ease.back });
  }

  /** 一轮结束：桌面的牌收成一叠滑走。 */
  async sweep(): Promise<void> {
    const ticket = this.ticket;
    const sprites = this.piles.flatMap((pile) => pile ?? []);
    this.piles.fill(null);
    this.passes.fill(null);
    if (sprites.length === 0) return;
    for (const sprite of sprites) this.loose.add(sprite);
    sfx.sweep();
    const stack = Turn.euler(-Math.PI / 2, 0, 0.3);
    await Promise.all(sprites.map((sprite, i) => this.fly(sprite, pose(new Vec(0, TABLE_TOP + 0.02 + i * 0.006, 0), stack.times(Turn.axis('z', (i % 5) * 0.12)), 0.5), { ms: 230, lift: 0.1, delay: i * 9 })));
    if (ticket !== this.ticket) return;
    this.fx.puff(new Vec(0, TABLE_TOP + 0.1, 0));
    await Promise.all(sprites.map((sprite) => this.fly(sprite, pose(new Vec(0, TABLE_TOP + 0.9, -0.2), sprite.turn, 0.01), { ms: 190, lift: 0, curve: ease.in })));
    for (const sprite of sprites) this.loose.delete(sprite);
  }

  /** 发牌：牌堆在桌心，一圈圈飞向四家；自己的那份由界面层的手牌动画接上。 */
  async deal(rounds = 13): Promise<void> {
    const ticket = this.ticket;
    for (let rel = 0; rel < 4; rel += 1) {
      this.clearPile(rel);
      this.setHand(rel, 0);
    }
    const flat = Turn.axis('x', Math.PI / 2);
    const stack = Array.from({ length: 12 }, (_, i) => {
      const sprite = this.sprite(0, pose(new Vec(0, TABLE_TOP + 0.02 + i * 0.012, 0), flat, 0.72));
      this.loose.add(sprite);
      return sprite;
    });
    await Promise.all(
      stack.map((sprite, i) => {
        const { y } = sprite.at;
        return this.tweens.run(260, (k) => (sprite.at.y = y + (1 - k) * 1.6), { curve: ease.bounce, delay: i * 14 });
      }),
    );
    const { camera } = this.scene;
    const flights: Promise<void>[] = [];
    for (let i = 0; i < rounds * 4; i += 1) {
      const rel = (i + 1) % 4;
      const delay = i * 17;
      const deal = async () => {
        await this.tweens.wait(delay);
        if (ticket !== this.ticket) return;
        if (i % 4 === 0) sfx.deal();
        const sprite = this.sprite(0, pose(new Vec(0, TABLE_TOP + 0.18, 0), flat, 0.72));
        this.loose.add(sprite);
        const index = i >> 2;
        const catcher = this.seats[rel]!.puppet;
        if (rel !== 0 && index === 0 && catcher) catcher.receiving = true;
        // 第一张起飞时就抬手。扇面会随手腕、镜头和牌数移动，落点每帧重新投影。
        const goal = () => {
          if (rel !== 0) {
            const target = this.inHand(rel, 'hold', index, index + 1);
            return pose(target.at, target.turn.times(FLIP), target.scale);
          }
          const [x, y] = [camera.width * (0.5 + (index - 6) * 0.05), camera.height * 0.95];
          return pose(camera.unproject(x, y, 2.4), camera.facing.times(FLIP), (Math.min(110, camera.width * 0.17) * 2.4) / camera.focal / CARD_W);
        };
        await this.fly(sprite, goal, { ms: 270, lift: rel === 0 ? 0.25 : 0.5, spin: 1 });
        this.loose.delete(sprite);
        if (rel !== 0 && ticket === this.ticket) this.setHand(rel, index + 1);
      };
      flights.push(deal());
      if (i % 5 === 4) {
        const top = stack.pop();
        if (top) void this.tweens.wait(delay).then(() => this.loose.delete(top));
      }
    }
    await Promise.all(flights);
    for (const sprite of stack) this.loose.delete(sprite);
  }

  /** 把光环挪到某一家脚下；自己和没人时收起来。 */
  spotlight(rel: number | null): void {
    this.lit = rel ? 1 : 0;
    if (!rel) return;
    if (this.haloAt !== rel) this.halo = 0;
    this.haloAt = rel;
  }

  /** 让所有人看向某一家（0 是自己，也就是镜头）；没有目标时看着桌子。 */
  watch(rel: number | null): void {
    this.seats.forEach(({ at, puppet }, i) => {
      if (!puppet) return;
      const table = -Math.sign(at.x) * 0.55;
      if (rel === null || rel === i) puppet.facing = table;
      else if (rel === 0) puppet.facing = table * 0.5;
      else puppet.facing = Math.max(-1, Math.min(1, (this.seats[rel]!.at.x - at.x) / 2.1));
    });
  }

  update(dt: number): void {
    this.time += dt;
    this.halo = damp(this.halo, this.lit, 9, dt);
    // 跟随导演的追帧速度，牌和手按同一时钟到达释放点。
    const elapsed = dt * this.tweens.speed;
    const steps = Math.max(1, Math.ceil(elapsed * 30));
    for (const { puppet } of this.seats) if (puppet) {
      for (let i = 0; i < steps; i++) puppet.update(elapsed / steps);
    }
  }

  // ---------------------------------------------------------------- 画

  /** 桌边的人和空凳子，远的先画。near 是桌子跟前、盖在桌子上面的那一批，否则是桌子后面和两旁的。 */
  drawSeats(c: Ctx, near = false): void {
    const { scene, size } = this;
    if (near) {
      for (const seat of this.seats) {
        if (seat.at.z <= 0.9 && !seat.shrunk && seat.puppet?.overTable) {
          stand(c, scene, seat.puppet, seat.at, size * Math.max(0.01, seat.grown), 1, 'overTable');
        }
      }
    }
    const here = this.seats.filter(({ at }) => at.z > 0.9 === near).sort((a, b) => a.at.z - b.at.z);
    for (const seat of here) {
      const { x, y, z } = seat.at;
      if (seat === this.seats[this.haloAt] && this.halo > 0.01) this.drawHalo(c, seat.at);
      if (seat.puppet) {
        if (seat.shrunk) this.drawTucked(c, seat, seat.puppet);
        else {
          scene.shade(c, x, 0.012, z, (0.42 * size) / (1 + y * 0.5), 0.45 / (1 + y));
          stand(c, scene, seat.puppet, seat.at, size * Math.max(0.01, seat.grown), 1, near ? 'all' : 'behindTable');
        }
      } else if (seat.empty) {
        // 对家那张往外挪一点，坐垫才露得出桌沿
        const back = z < -1.6 ? z - 0.22 : z;
        scene.shade(c, x + 0.04, 0.012, back, 0.42 * size, 0.42);
        scene.prop(c, 'stool', x, 0, back, size);
      }
    }
  }

  /** 往左下角的头像飞，越飞越小。 */
  private drawTucked(c: Ctx, seat: Seat, puppet: Puppet): void {
    const { scene, size } = this;
    const { shrunk: k } = seat;
    const box = document.querySelector('.plate.own .avatar')?.getBoundingClientRect();
    const p = scene.camera.project(seat.at);
    const goal = box ? { x: box.left + box.width / 2, y: box.bottom, scale: box.height / HEIGHT } : { x: 0, y: scene.camera.height, scale: 0 };
    const mix = (a: number, b: number) => a + (b - a) * k;
    const s = (mix(p.scale * size, goal.scale) * HEIGHT) / UNITS;
    c.save();
    c.translate(mix(p.x, goal.x), mix(p.y, goal.y) - Math.sin(k * Math.PI) * scene.camera.height * 0.06);
    c.scale(s, s);
    puppet.draw(c, s * scene.ratio);
    c.restore();
  }

  private drawHalo(c: Ctx, at: Vec): void {
    const beat = 0.5 + 0.5 * Math.sin(this.time * 4);
    c.save();
    plane(c, this.scene.camera, at.clone().setY(0.014), 0.86);
    c.globalAlpha = this.halo;
    const g = c.createRadialGradient(0, 0, 0.1, 0, 0, 1);
    g.addColorStop(0, 'rgba(255,226,110,.75)');
    g.addColorStop(0.6, 'rgba(255,205,70,.42)');
    g.addColorStop(1, 'rgba(255,190,50,0)');
    c.fillStyle = g;
    c.fillRect(-1, -1, 2, 2);
    c.strokeStyle = '#fff6c2';
    c.lineWidth = 0.045;
    c.beginPath();
    c.arc(0, 0, 0.7, 0, TAU);
    c.stroke();
    c.strokeStyle = '#ffb92e';
    c.lineWidth = 0.05;
    c.setLineDash([0.36, 0.2]);
    c.lineDashOffset = -this.time * 0.5;
    c.beginPath();
    c.arc(0, 0, 0.84 + beat * 0.04, 0, TAU);
    c.stroke();
    c.restore();
  }

  /** 桌面上和半空中的牌：先铺影子，再从远到近画牌，飞着的盖在最上面。 */
  drawCards(c: Ctx): void {
    const { camera } = this.scene;
    const all = [2, 1, 3, 0].flatMap((rel) => this.piles[rel] ?? []).concat([...this.loose]).filter((sprite) => sprite.visible);
    for (const sprite of all) if (Math.hypot(sprite.at.x, sprite.at.z) < TABLE_R) drawShadow(c, camera, sprite, TABLE_TOP + 0.004);
    const airborne = (sprite: CardSprite) => sprite.at.y > TABLE_TOP + 0.36;
    for (const sprite of all) if (!this.thrown.has(sprite) && !airborne(sprite)) drawCard(c, camera, sprite);
    for (const sprite of all) if (!this.thrown.has(sprite) && airborne(sprite)) drawCard(c, camera, sprite);
    // 与 Puppet.drawPacket 的指间牌顺序一致，落桌后恢复牌堆顺序。
    if (this.thrown.size) for (const sprite of all.reverse()) if (this.thrown.has(sprite)) drawCard(c, camera, sprite);
    this.passes.forEach((grown, rel) => {
      if (grown === null) return;
      this.passTitle ??= drawTitle('不出', PASS_INK, 96);
      const p = camera.project(this.wordAt(rel));
      const h = 0.36 * p.scale * grown;
      const w = (h * this.passTitle.width) / this.passTitle.height;
      c.drawImage(this.passTitle, p.x - w / 2, p.y - h / 2, w, h);
    });
  }

  /** 离开牌桌。 */
  clear(): void {
    this.sync(null, null);
    void this.setSeats(null, null);
  }
}
