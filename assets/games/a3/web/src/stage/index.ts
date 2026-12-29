import type { Seat } from '@a3/core';
import { Progress } from '../assets.ts';
import { sfx } from '../audio.ts';
import { get, lounging, onChat, onTable, relative, set, useStore, type State } from '../store.ts';
import { FIGURES } from '../art.ts';
import { mouthOf } from '../say.ts';
import { drawDeck } from './cards.ts';
import { Cutscene } from './cut.ts';
import { Director } from './director.ts';
import { Effects } from './fx.ts';
import { redrawKept, watched } from './kept.ts';
import { Pace, Stride } from './pace.ts';
import { createPuppet, type Clip, type Mood, type Puppet } from './puppet.ts';
import { Scene, type Rig } from './scene.ts';
import { Vec } from './space.ts';
import { TableView, stand, type Anchor } from './table.ts';
import { ease, Tweens } from './tween.ts';

/**
 * 舞台的入口。界面层只通过 store 和它来往：
 * 界面 → 舞台：store 的变化与 onTable 事件流；舞台 → 界面：cut、settled、dealing、finale、stage。
 */

/** 台前的角色：标题页合影、大厅里的自己、结算时的四人。 */
interface Actor {
  puppet: Puppet;
  /** 结算时是哪一家。 */
  rel?: number;
  /** 从左数第几个；竖屏标题页是先前排后后排。 */
  place: number;
  at: Vec;
  /** 离地多高、压扁多少：从天上掉下来落地那一下。 */
  high: number;
  squash: number;
  /** 入场动作已经交给角色，之后才接收新的互动。 */
  entered: boolean;
}
interface Role {
  id: string;
  /** 结算时对应的相对座位。 */
  rel?: number;
  clip?: Clip;
  mood?: Mood;
}

export async function startStage(canvas: HTMLCanvasElement): Promise<void> {
  const c = canvas.getContext('2d', { alpha: false })!;
  const scene = new Scene();
  const tweens = new Tweens();
  const fx = new Effects(tweens, (shake, zoom = 0) => {
    scene.shake(shake);
    if (zoom) scene.zoom(zoom);
  });
  const table = new TableView(scene, fx, tweens);
  const cutscene = new Cutscene(scene);
  const director = new Director(table, fx, cutscene, tweens);
  let ready = false;

  // ---------- 画幅与清晰度 ----------
  const pace = new Pace();
  const sharpen = () => {
    const { clientWidth: w, clientHeight: h } = canvas;
    const { quality } = get().settings;
    const low = quality === 'low';
    // 像素总数封顶：4K 屏和高倍率手机没必要画满
    const cap = low ? 1_100_000 : 4_200_000;
    const best = Math.min(devicePixelRatio, low ? 1.25 : 2.5, Math.sqrt(cap / (w * h)));
    // 自动降清晰度有个底，再低就看不清了：手机 1.2 倍，大窗口 0.7 倍
    const floor = Math.max(0.7, Math.min(1.2, Math.sqrt(700_000 / (w * h))));
    scene.ratio = quality === 'auto' ? Math.max(Math.min(best, floor), best * pace.scale) : best;
    canvas.width = Math.round(w * scene.ratio);
    canvas.height = Math.round(h * scene.ratio);
  };
  const fit = () => {
    const { clientWidth: w, clientHeight: h } = canvas;
    const low = get().settings.quality === 'low';
    scene.rich = !low;
    fx.particles.density = low ? 0.45 : 1;
    sharpen();
    scene.resize(w, h);
    scene.ticket = parseFloat(getComputedStyle(document.documentElement).fontSize) * 11.9;
    measure();
    table.layout();
    if (ready) follow(get());
  };
  addEventListener('resize', fit);
  // iPhone 转屏时 resize 来得早，拿到的可能还是旧尺寸；排完版再对一次
  new ResizeObserver(() => (canvas.clientWidth !== scene.camera.width || canvas.clientHeight !== scene.camera.height) && fit()).observe(canvas);

  // ---------- 台前的角色 ----------
  let cast: Actor[] = [];
  let shown = { key: '' };
  let encore = 0;
  const interval = () => cast.length > 1 ? 1 + Math.random() : 6 + Math.random() * 5;
  /** 结算时各相对座位站在第几个，角色还没落地就先定下来，成绩单按它摆。 */
  let marks: number[] = [];
  const showCast = (key: string, roles: Role[], wait = 0) => {
    if (key === shown.key) return;
    // 连续换人时旧立绘保留到新图就绪。即使选回同一个人，也只接受最后一次请求。
    const replacing = key.startsWith('lobby:') && shown.key.startsWith('lobby:') && cast.length > 0;
    const request = { key };
    shown = request;
    if (!replacing) cast = [];
    marks = [];
    roles.forEach(({ rel }, i) => rel !== undefined && (marks[rel] = i));
    roles.forEach(async ({ id, rel, clip = 'cheer', mood = 'normal' }, i) => {
      try {
        const puppet = await createPuppet(id);
        if (shown !== request) return;
        // 结算从动作开头演，按每个人实际入场的时刻错开。
        if (rel !== undefined) {
          puppet.mood(mood);
          puppet.play(clip);
        }
        const actor: Actor = { puppet, rel, place: i, at: new Vec(), high: replacing ? 0 : 4, squash: 1, entered: false };
        if (replacing) cast = [actor];
        else cast.push(actor);
        lineUp();
        // 从天而降，落地压一下再弹起来
        if (!replacing) await tweens.run(420, (k) => (actor.high = 4 * (1 - k)), { curve: (t) => t * t, delay: wait + i * 90 });
        if (shown !== request) return;
        fx.puff(new Vec(actor.at.x, actor.at.y + 0.1, actor.at.z + 0.2), ['#ffffff', '#ffeccc']);
        if (!puppet.natural) {
          // 触地时从原比例逐步蓄力再弹回，避免第一帧突然变宽。
          void tweens.run(460, (k) => (actor.squash = 1 - 0.07 * Math.sin(2 * Math.PI * k) * (1 - k) ** 1.4), { curve: ease.linear });
        }
        if (rel === undefined) {
          if (!puppet.natural) puppet.play(clip);
          if (key.startsWith('lobby:')) encore = interval();
        }
        actor.entered = true;
      } catch (error) {
        if (shown !== request) return;
        if (replacing) cast = [];
        console.warn(`角色 ${id} 没能加载`, error);
      }
    });
  };

  /** 各就各位。每帧都摆一次，转屏、改窗口大小时人跟着挪。 */
  const lineUp = () => {
    if (cast.length === 0) return;
    const spots = scene.line(scene.rigNow);
    for (const { puppet, place, at } of cast) {
      at.set(...(spots[place] ?? spots[0]!));
      // 站成微微的弧形，身子朝里，都看着镜头中间
      puppet.aim = at.x < -0.1 ? 1 : -1;
      puppet.facing = Math.max(-1, Math.min(1, -at.x * 0.16));
    }
    cast.sort((a, b) => a.at.z - b.at.z);
  };

  /** 名牌、气泡、成绩单挂在哪儿：写成 CSS 变量 --x1 --y1 … 镜头移动时每帧跟着走，不惊动 React。 */
  const published: string[] = [];
  const publishAnchors = () => {
    const camera = marks.length ? scene.goal : scene.camera;
    const spots = marks.length ? scene.line('finale') : [];
    for (let rel = 0; rel < 4; rel += 1) {
      const at = marks.length ? spots[marks[rel]!] : undefined;
      const p = at && camera.project(new Vec(...at));
      const anchor: Anchor = p ? { x: p.x, y: p.y - 1.98 * p.scale, r: 0.46 * p.scale, fx: p.x, fy: p.y } : table.anchorOf(rel, camera);
      const values = Object.entries(anchor).map(([name, value]) => [`--${name}${rel}`, `${Math.round(value * 2) / 2}px`] as const);
      const key = values.join();
      if (key === published[rel]) continue;
      published[rel] = key;
      for (const [name, value] of values) document.documentElement.style.setProperty(name, value);
    }
  };
  /** 界面留给舞台的空档变了，镜头跟着重新取景。 */
  const measure = () => {
    const box = document.querySelector('.frame')?.getBoundingClientRect();
    if (box && box.height > 0) scene.frame = { left: box.left, top: box.top, right: box.right, bottom: box.bottom };
  };

  const rigOf = (state: State): Rig => {
    if (!state.room) return 'title';
    if (lounging(state)) return 'lounge';
    return state.game?.phase === 'finished' && state.settled && !state.replay && state.room.seats.every(Boolean) ? 'finale' : 'table';
  };
  const atTable = () => scene.rigNow === 'table' || scene.rigNow === 'lounge';
  const titleCast = Object.keys(FIGURES);
  const follow = (state: State) => {
    const rig = rigOf(state);
    scene.go(rig);
    if (get().finale !== (rig === 'finale')) set({ finale: rig === 'finale' });
    if (rig === 'table' || rig === 'lounge' || state.phase === 'boot') showCast('', []);
    else if (rig === 'title') {
      showCast(`title:${titleCast}`, titleCast.map((id) => ({ id })));
    } else if (rig === 'lobby') {
      const id = state.profile?.avatar ?? 'deepseek';
      showCast(`lobby:${id}`, [{ id }]);
    } else {
      const { room, game } = state;
      const me = state.replay ? state.replay.seat : room!.seats.findIndex((seat) => seat?.userId === state.profile?.id);
      showCast(
        `finale:${room!.gameId}`,
        game!.order.map((seat) => {
          const score = game!.scores![seat]!;
          return {
            id: room!.seats[seat]!.avatar,
            rel: relative(seat, me),
            clip: score > 0 ? 'win' : score < 0 ? 'lose' : 'idle',
            mood: score > 0 ? 'happy' : score < 0 ? 'sad' : 'normal',
          } satisfies Role;
        }),
        650,
      );
      publishAnchors();
    }
  };

  // 标题页的人轮流耍宝，大厅里那位也会自己找点乐子；点一下谁，谁马上有反应
  const reactions: Clip[] = ['cheer', 'shock', 'declare', 'laugh', 'like', 'love', 'cool', 'angry'];
  const reacted = new WeakMap<Puppet, Clip>();
  const tapped = new WeakSet<Puppet>();
  const pick = <T>(list: readonly T[]): T => list[Math.floor(Math.random() * list.length)]!;
  let star: Puppet | undefined;
  const react = (puppet: Puppet, manual: boolean) => {
    const previous = reacted.get(puppet);
    const clip = pick(reactions.filter((one) => one !== previous));
    reacted.set(puppet, clip);
    puppet.play(clip);
    if (manual) puppet.mood('happy');
    star = puppet;
    encore = interval();
  };
  const quiet = () => (scene.rigNow !== 'title' && scene.rigNow !== 'lobby') || cast.length === 0;
  const entertain = (dt: number) => {
    if (quiet()) {
      encore = 2;
      return;
    }
    if (get().modal) return;
    const available = ({ entered, puppet }: Actor) => entered && puppet.canReact;
    const pressed = cast.find((actor) => tapped.has(actor.puppet) && available(actor));
    if (pressed) {
      tapped.delete(pressed.puppet);
      return react(pressed.puppet, true);
    }
    encore -= dt;
    if (encore > 0) return;
    const next = cast.filter((actor) => available(actor) && (cast.length === 1 || actor.puppet !== star));
    if (next.length) react(pick(next).puppet, false);
    else encore = 0.25;
  };
  canvas.addEventListener('pointerdown', (event) => {
    if (cutscene.active) return cutscene.skip();
    if (quiet()) return;
    const away = (actor: Actor) => Math.abs(scene.camera.project(actor.at).x - event.clientX);
    const { puppet } = cast.reduce((best, actor) => (away(actor) < away(best) ? actor : best));
    // 连点同一个人只排一次，等表情或小动作结束、双手回稳后再演。
    tapped.add(puppet);
    sfx.pop();
  });

  // ---------- 与 store 对接 ----------
  /** 我坐在哪个座位。 */
  const seatOfMe = () => {
    const { room, profile } = get();
    return Math.max(0, room?.seats.findIndex((seat) => seat?.userId === profile?.id) ?? 0);
  };
  /** 桌子从哪个座位看过去：等人的时候人人一样，打牌时从自己这边。 */
  const viewSeat = () => (lounging(get()) ? 0 : seatOfMe());
  useStore.subscribe((state, before) => {
    if (state.hidden !== before.hidden || state.paused !== before.paused) syncClock();
    if (state.settings.quality !== before.settings.quality) fit();
    if (state.room !== before.room || state.phase !== before.phase || state.settled !== before.settled || state.replay !== before.replay || state.profile?.avatar !== before.profile?.avatar || state.open !== before.open) follow(state);
    // 同桌的人一到齐就把特写用的角色备好
    if (state.room?.seats !== before.room?.seats) for (const seat of state.room?.seats ?? []) if (seat) void cutscene.prepare(seat.avatar).catch(() => undefined);
  });
  let receivedTable = false;
  onTable((update) => {
    receivedTable = true;
    director.push(update);
  });
  // 发表情、发短句，桌边的人跟着演
  onChat(({ seat, emote, text }) => {
    const rel = relative(seat, viewSeat());
    for (const puppet of [table.puppetOf(rel), cast.find((actor) => actor.rel === rel)?.puppet]) {
      if (emote) puppet?.express(emote);
      else if (text) puppet?.chat(text.length);
    }
  });
  document.addEventListener('visibilitychange', syncClock);
  watched(canvas);

  // ---------- 主循环 ----------
  const paint = () => {
    c.setTransform(scene.ratio, 0, 0, scene.ratio, 0, 0);
    if (!cutscene.covers) {
      c.save();
      scene.quake(c);
      scene.drawBack(c);
      const playing = atTable();
      if (playing) table.drawSeats(c);
      scene.drawTable(c);
      if (playing) {
        table.drawSeats(c, true);
        fx.drawUnder(c, scene.camera);
        table.drawCards(c);
      }
      for (const { puppet, at, high, squash } of cast) {
        scene.shade(c, at.x, at.y + 0.012, at.z, 0.44 / (1 + high * 0.4), 0.45 / (1 + high));
        stand(c, scene, puppet, new Vec(at.x, at.y + high, at.z), 1, squash);
      }
      if (!playing) fx.drawUnder(c, scene.camera);
      fx.drawOver(c, scene.camera);
      scene.drawFront(c);
      c.restore();
    }
    cutscene.draw(c);
  };
  /** 谁在说话谁动嘴。 */
  const speak = () => {
    const { room } = get();
    const view = viewSeat();
    const levels = [0, 1, 2, 3].map((rel) => {
      const seat = ((view + rel) % 4) as Seat;
      return room ? mouthOf(seat) : 0;
    });
    table.speak(levels);
    for (const { puppet, rel } of cast) puppet.voice = rel === undefined ? 0 : levels[rel]!;
  };
  let last = 0;
  let beat = 0;
  const stride = new Stride();
  let animation = 0;
  const asleep = () => document.hidden || get().hidden || get().paused;
  function syncClock(): void {
    if (!ready) return;
    if (asleep()) {
      cancelAnimationFrame(animation);
      animation = 0;
    } else if (!animation) {
      if (scene.wiped) redrawKept();
      // The local table freezes with the window: resume the same card flight.
      last = performance.now();
      animation = requestAnimationFrame(frame);
    }
  }
  const frame = (now: number) => {
    animation = 0;
    if (asleep()) return;
    animation = requestAnimationFrame(frame);
    // 省电模式每秒 30 帧
    if (get().settings.quality === 'low' && now - last < 30) return;
    // 启动后头一帧的时间戳可能比启动那一刻还早
    const gap = Math.max(0, now - last);
    last = now;
    // 只看镜头停稳时的平常画面；切到后台再回来的那一帧不算
    if (get().settings.quality === 'auto' && scene.steady && !cutscene.active && gap < 1000 && pace.tick(gap)) sharpen();
    speak();
    for (const dt of stride.next(gap)) {
      scene.update(dt);
      // 特写期间桌面动画暂停，免得错过。
      if (!cutscene.active) {
        table.update(dt);
        tweens.update(dt);
        fx.update(dt);
      }
      lineUp();
      entertain(dt);
      for (const { puppet, high } of cast) if (high < 4) puppet.update(dt);
      cutscene.update(dt);
    }
    beat += 1;
    if (beat % 4 === 0) measure();
    if (get().room) publishAnchors();
    paint();
  };

  fit();
  const progress = new Progress((ratio) => set({ stage: { progress: Math.min(0.99, ratio), failed: false } }));
  await scene.load(progress.track('scene'));
  // 牌面和大字要等字体，最多等两秒半
  await Promise.race([Promise.all([document.fonts.load('800 64px "Baloo 2"'), document.fonts.load('64px "ZCOOL KuaiLe"', '顺子')]), new Promise((resolve) => setTimeout(resolve, 2500))]).catch(() => undefined);
  drawDeck();
  ready = true;
  follow(get());
  scene.go(rigOf(get()), true);
  syncClock();
  const { room, game } = get();
  // A saved room can arrive before startStage subscribes. Run seat setup
  // once in that case. An in-flight local deal must keep its animation queue.
  if (room && !receivedTable) director.push({ room, game, events: [], dealt: false });
  set({ stage: { progress: 1, failed: false } });
}
