import { PERSONAS, SPADE_3, SPADE_A, rankOf, type Avatar, type GameEvent, type GameView, type RoomView, type Seat } from '@a3/core';
import { sfx } from '../audio.ts';
import { say, wording, type Line, type Manner } from '../say.ts';
import { get, lounging, relative, set, type TableUpdate } from '../store.ts';
import type { Cutscene, Extra } from './cut.ts';
import type { Effects } from './fx.ts';
import { arrange, type TableView } from './table.ts';
import { ease, type Tweens } from './tween.ts';

/**
 * 把服务器推来的事件排成一条时间线逐个演出。
 *
 * 局面以服务器为准：每批事件演完都按那一刻的局面校正一次；攒得太多就加速，
 * 页面在后台时直接跳到最新局面。演出永远不会影响能不能操作。
 */
export class Director {
  private queue: TableUpdate[] = [];
  private busy = false;
  /** 每次直接跳到最新局面就加一，正在演的那段据此作废。 */
  private era = 0;
  /** 上一次推来的牌局。 */
  private seen: GameView | null = null;
  /** 开局时大家走到打牌的位置，走完才发牌。 */
  private seating: Promise<void> | null = null;
  /** 桌上是空的，下一手随便出。 */
  private open = true;

  constructor(
    private readonly table: TableView,
    private readonly fx: Effects,
    private readonly cutscene: Cutscene,
    private readonly tweens: Tweens,
  ) {}

  push(update: TableUpdate): void {
    const me = this.me(update.room);
    const start = update.dealt && !document.hidden && get().dealing === 'seats';
    const seated = this.table.setSeats(update.room, me, lounging(update), start ? 'walk' : 'hop');
    if (start) this.seating = seated;
    // 只是有人上线、开关麦之类，牌局没动：别打断正在放的动画
    if (update.game === this.seen && update.events.length === 0 && !update.dealt) return;
    this.seen = update.game;
    if (document.hidden || !update.game || (update.events.length === 0 && !update.dealt)) {
      // 没有动画可放。前面还有没演完的就排在后面，免得把它们打断。
      if (this.busy && !document.hidden && update.game) this.queue.push(update);
      else this.snap(update);
      return;
    }
    this.queue.push(update);
    set({ calm: false });
    void this.run();
  }

  /** 丢掉所有没演完的，直接摆成这一刻的样子。 */
  snap(update: TableUpdate): void {
    this.era += 1;
    this.queue = [];
    this.cutscene.skip();
    this.tweens.finish();
    this.table.sync(update.game, this.me(update.room));
    if (update.game) this.idle(update.game, update.room);
    set({ settled: true, dealing: null, calm: true });
  }

  private me(room: RoomView | null): number | null {
    const { profile, replay } = get();
    if (replay) return replay.seat;
    const id = profile?.id;
    const seat = room?.seats.findIndex((player) => player?.userId === id) ?? -1;
    return seat < 0 ? null : seat;
  }

  private async run(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    try {
      while (this.queue.length) {
        this.tweens.speed = this.queue.length > 4 ? 3 : this.queue.length > 2 ? 1.7 : 1;
        const update = this.queue.shift()!;
        const era = this.era;
        await this.perform(update);
        if (era === this.era && this.queue.length === 0) {
          this.table.sync(update.game, this.me(update.room));
          if (update.game) this.idle(update.game, update.room);
        }
      }
    } finally {
      this.busy = false;
      this.tweens.speed = 1;
      set({ calm: true });
    }
  }

  private async perform({ game, room, events, dealt }: TableUpdate): Promise<void> {
    if (!game || !room) return;
    const me = this.me(room);
    const era = this.era;
    if (dealt) {
      await this.seating;
      this.seating = null;
      if (era !== this.era) return;
      set({ dealing: 'cards' });
      this.open = true;
      for (let rel = 1; rel < 4; rel += 1) this.table.act(rel, 'idle');
      sfx.start();
      await this.table.deal();
      if (era === this.era) set({ dealing: null });
    }
    for (const event of events) {
      if (era !== this.era) return;
      await this.stage(event, game, room, me);
    }
  }

  private async stage(event: GameEvent, game: GameView, room: RoomView, me: number | null): Promise<void> {
    if (event.type === 'game_over') return this.finale(event.scores, game, room, me);
    const rel = relative(event.seat, me);
    const player = room.seats[event.seat];
    const avatar = player?.avatar ?? 'deepseek';
    const name = player?.nickname ?? '';
    const cut = (kind: Parameters<Cutscene['play']>[0], title: string, line = '', extra: Extra = {}) => this.cutscene.play(kind, avatar, title, name, line, extra);
    const voice = (line: Line, manner: Manner = {}) => say(event.seat, avatar, line, { side: [0, 0.35, 0, -0.35][rel], ...manner });
    const rivals = room.seats.filter((other, i) => other && i !== event.seat).map((other) => other!.avatar);
    switch (event.type) {
      case 'declared':
        await cut('declare', '报牌！', wording(avatar, 'declare')?.text ?? PERSONAS[avatar as Avatar]?.brag ?? '你们三个，一起上吧！', { rivals, voice: () => void voice('declare', { shout: true }) });
        this.table.act(rel, 'cheer');
        this.fx.confetti(this.table.pileCentre(rel).setY(1.2), 50);
        for (const other of [1, 2, 3]) if (other !== rel) this.table.act(other, 'shock');
        break;
      case 'played': {
        this.table.watch(rel);
        const era = this.era;
        // 四带一、同花顺先给特写，再砸牌。
        const index = event.seat;
        const call = (shout = false) => {
          const plain = event.hand === 'single' || event.hand === 'pair' || event.hand === 'triple';
          // 压别人的时候偶尔换句话说
          if (plain && !this.open && Math.random() < 0.18) void voice('beat');
          else void voice(event.hand, plain ? { which: rankOf(event.cards[0]!) } : { shout });
          // 这桌不显示张数的话，数字是假的，不会等于 1 和 2
          const left = game.counts[index];
          if (left === 1 || left === 2) void voice(left === 1 ? 'one' : 'two', { follow: true });
        };
        const special = event.hand === 'four_one' || event.hand === 'straight_flush' ? event.hand : null;
        const reveal = special ? await cut(special, special === 'four_one' ? '四带一' : '同花顺', '', {
          cards: arrange(event.cards, event.hand), remaining: game.counts[index], voice: () => call(true),
        }) : undefined;
        if (!special) call();
        if (this.era !== era) return;
        this.open = false;
        await this.table.play(rel, event.cards, event.hand, game.counts[index], reveal);
        if (event.hand === 'single' || event.hand === 'pair') await this.tweens.wait(90);
        else await this.tweens.wait(event.hand === 'four_one' || event.hand === 'straight_flush' ? 620 : 340);
        break;
      }
      case 'passed':
        // 说得出来就只听他说，说不出来才用音效垫上
        void voice('pass', { within: 0.25 }).then((said) => said || sfx.pass());
        await this.table.pass(rel);
        break;
      case 'revealed': {
        const { solo } = event;
        const card = event.mark === 'spade3' ? '♠3' : '♠A';
        await cut(solo ? 'solo' : event.mark, solo ? '独食！' : `${card} 亮了`, solo ? '♠3 和 ♠A 都是我的' : '', { cards: solo ? [SPADE_3, SPADE_A] : [event.mark === 'spade3' ? SPADE_3 : SPADE_A], voice: () => void voice(solo ? 'solo' : event.mark, { follow: true, shout: true }) });
        this.fx.coins(this.table.pileCentre(rel).setY(1), 14);
        break;
      }
      case 'finished': {
        const mine = this.table.pileCentre(0).setY(1.2);
        const titles = ['头游！', '二游', '三游', '末游'];
        this.fx.label(titles[event.rank - 1], event.rank === 1 ? ['#ffe58a', '#ffbd33'] : ['#d2f0f5', '#62b7d6'], rel === 0 ? mine : this.table.chestOf(rel), 0.34, 700);
        this.fx.confetti(rel === 0 ? mine : this.table.headOf(rel), event.rank === 1 ? 70 : 34);
        this.table.act(rel, 'cheer');
        sfx.place(event.rank);
        if (event.rank === 1) void voice('first', { follow: true });
        await this.tweens.wait(420);
        break;
      }
      case 'new_round':
        this.open = true;
        await this.tweens.wait(260);
        await this.table.sweep();
        break;
    }
  }

  private async finale(scores: number[], game: GameView, room: RoomView, me: number | null): Promise<void> {
    await this.tweens.wait(350);
    this.table.sync(game, me);
    for (let index = 0; index < 4; index += 1) this.table.act(relative(index, me), scores[index] > 0 ? 'win' : scores[index] < 0 ? 'lose' : 'idle');
    const single = game.declarer ?? game.teams.findIndex((team) => team === 'solo');
    if (single >= 0) {
      const player = room.seats[single]!;
      const won = scores[single] > 0;
      const declared = game.declarer !== null;
      const line = won ? 'triumph' : 'flop';
      const words = wording(player.avatar, line);
      await this.cutscene.play(won ? 'triumph' : 'flop', player.avatar, won ? (declared ? '单挑成功' : '独食成功') : declared ? '报牌翻车' : '独食翻车', player.nickname, words?.text ?? (won ? '一打三，拿下！' : '这把不算，再来！'), { voice: () => void say(single as Seat, player.avatar, line, { which: words?.which, shout: true }) });
    }
    const mine = me === null ? 0 : scores[me];
    // 一打三的那句刚说过，不再抢话
    if (me !== null && mine && single < 0) void say(me as Seat, room.seats[me]!.avatar, mine > 0 ? 'win' : 'lose');
    if (mine > 0) {
      sfx.win();
      this.fx.confetti(this.table.pileCentre(0).setY(1), 110);
      this.fx.coins(this.table.pileCentre(0).setY(1), 40);
    } else if (mine < 0) sfx.lose();
    await this.tweens.run(500, () => undefined, { curve: ease.linear });
    set({ settled: true });
  }

  /** 演完之后，让轮到的人显得在想牌。 */
  private idle(game: GameView, room: RoomView | null): void {
    const me = this.me(room);
    this.table.watch(game.phase === 'playing' ? relative(game.turn, me) : null);
    this.table.spotlight(game.phase === 'playing' ? relative(game.turn, me) : null);
    if (game.phase === 'finished') {
      for (let index = 0; index < 4; index += 1) this.table.act(relative(index, me), (game.scores?.[index] ?? 0) > 0 ? 'win' : (game.scores?.[index] ?? 0) < 0 ? 'lose' : 'idle');
      return;
    }
    for (let index = 0; index < 4; index += 1) {
      const rel = relative(index, me);
      if (rel === 0) continue;
      this.table.act(rel, game.turn === index ? 'think' : 'idle');
    }
  }
}
