import {ENGINE_INFO, PERSONAS, SEATS, TURN_SECONDS, UNKNOWN_COUNT, viewGame,
  type Avatar, type EngineId, type GameEvent, type GameView, type RoomOptions, type RoomView, type Seat, type SeatView} from '@a3/core';
import {E, type Match} from '../core/engine.ts';
import {get} from './store.ts';
import {type Archive, type Checkpoint} from './local-save.ts';

export const TURN_MS=TURN_SECONDS*1000;
export const LOCAL_ID='self';

export class LocalTable {
  readonly options:RoomOptions;
  readonly id:string;
  gameId:string|null=null;
  match:Match|null=null;
  round=0;
  started=0;
  times:number[]=[];
  trustee=false;
  totals=[0,0,0,0];
  deadline:number|null=null;
  remaining=TURN_MS;
  empty=new Set<Seat>();
  failed=new Set<EngineId>();

  constructor(options:RoomOptions) {
    this.options=structuredClone(options);
    this.id='A3';
  }

  static restore(record:Checkpoint):LocalTable {
    const t=new LocalTable(record.options);
    t.match=E.restore(record.match);
    E.pause(t.match,false);
    t.round=record.round;
    t.totals=[...record.totals];
    t.gameId=record.gameId;
    t.started=record.playedAt;
    t.times=[...record.times];
    t.trustee=record.trustee;
    t.remaining=record.remaining;
    return t;
  }

  running():boolean {return !!this.match && !E.isOver(this.match);}

  deal():void {
    if (this.running()) throw Error('这局还没有结束');
    if (this.empty.size) throw Error('请先选好三位电脑牌友');
    if (this.round>=this.options.rounds) {
      this.round=0;
      this.totals.fill(0);
    }
    const {avatars,straightStart:start,straightEnd:end,declareNeedsBoth,stakes,quick}=this.options;
    this.match=E.newGame(avatars!,{range:{start,end},declareNeedsBoth,stakes,quick});
    this.round++;
    this.started=Date.now();
    this.times=[];
    this.gameId=this.started.toString(36)+'-'+this.match!.seed.toString(36);
    this.trustee=false;
    this.failed.clear();
    this.resetClock();
  }

  resetClock():void {
    this.deadline=null;
    this.remaining=TURN_MS;
  }
  left():number {return this.deadline===null?this.remaining:Math.max(0,this.deadline-Date.now());}

  engine(seat:Seat):EngineId {
    if (seat!==0) return this.options.bots![seat-1]!;
    const helper=this.options.trustee;
    return helper && helper!=='off' && !ENGINE_INFO[helper].peeks?helper:'normal';
  }

  seat(seat:Seat):SeatView|null {
    if (this.empty.has(seat)) return null;
    const avatar=this.options.avatars![seat]!;
    const choice=this.engine(seat);
    return {
      userId:seat===0?LOCAL_ID:'bot-'+seat, avatar,nickname:PERSONAS[avatar].name,
      isBot:seat!==0, engine:seat===0?null:this.failed.has(choice)?'normal':choice, ready:seat!==0||this.running(),
      online:true,trustee:seat===0&&this.trustee&&this.running(),total:this.totals[seat]!,voice:'off',
    };
  }

  room():RoomView {
    const status=!this.match?'waiting':this.running()?'playing':this.round===this.options.rounds?'closed':'settled';
    return {id:this.id,kind:'friend',level:null,ownerId:LOCAL_ID,options:structuredClone(this.options),
      seats:SEATS.map(s=>this.seat(s)),status,round:this.round,gameId:this.gameId,deadline:this.deadline,
      dissolve:null,closedReason:null};
  }

  view():GameView|null {
    if(!this.match) return null;
    const game=viewGame(this.match.game,0);
    if (this.running()) {
      const limit={live:13,two:2,one:1,hidden:-1}[this.options.countMode];
      game.counts=game.counts.map((count,seat)=>seat===0 || count===0 || count<=limit?count:UNKNOWN_COUNT);
    }
    return game;
  }

  replace(seat:Seat,engine:EngineId,avatar?:Avatar):void {
    if(this.match || seat===0) throw Error('只能在开局前调整电脑座位');
    const actors=this.options.avatars!;
    if (avatar && avatar!==actors[seat]) {
      const index=actors.indexOf(avatar);
      if(index===0)throw Error('这位角色已经由你选择');
      if(index>0)actors[index]=actors[seat]!;
      actors[seat]=avatar;
    }
    this.options.bots![seat-1]=engine;
    this.empty.delete(seat);
  }

  archive():Archive {
    return {gameId:this.gameId!,playedAt:this.started,options:structuredClone(this.options),match:E.save(this.match!),times:[...this.times]};
  }

  checkpoint():Checkpoint {
    const {piles,selected}=get();
    return {...this.archive(),round:this.round,totals:[...this.totals],remaining:this.left(),
      trustee:this.trustee,piles:structuredClone(piles),selected:[...selected]};
  }

  record(events:GameEvent[]):number|null {
    this.times.push(Math.max(this.times.at(-1)??0,Date.now()-this.started));
    const end=events.find(event=>event.type==='game_over');
    if(!end)return null;
    this.totals=end.scores.map((n,i)=>n+this.totals[i]!);
    return end.scores[0]!;
  }
}
