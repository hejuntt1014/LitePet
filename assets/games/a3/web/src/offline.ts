import {AVATARS, ENGINE_IDS, ENGINE_INFO, LEVEL_IDS, MATCH_LEVELS, EMOTES, SEATS,
  type GameEvent, type RequestName, type Requests, type RoomOptions} from '@a3/core';
import {E, fallbackAction} from '../core/engine.ts';
import {applyChat,applyState,get,set,newId,toast,leaveTable,useStore} from './store.ts';
import {host,details,summary,localData,persist,profileFor,optionsFor,isAvatar,isEngine,
  type Archive, type Checkpoint} from './local-save.ts';
import {LocalTable} from './local-table.ts';

let current:LocalTable|null=null;
let suspended:Checkpoint|null=null;
let history:Archive[]=[];
let timer:ReturnType<typeof setTimeout>|null=null;
let job:AbortController|null=null;
let booted=false;
let watching=false;
let hiddenByHost=false;

function save() {
  if (!booted) return;
  if (current?.running()) suspended=current.checkpoint();
  if(get().hasSave!==!!suspended)set({hasSave:!!suspended});
  persist(suspended,history);
}
function display(events:GameEvent[]=[],dealt=false) {
  if (!current) return;
  applyState({room:current.room(),game:current.view(),events,dealt});
}

function stop() {
  if (timer!==null)clearTimeout(timer);
  timer=null;
  job?.abort();
  job=null;
  if (current?.deadline) {
    current.remaining=current.left();
    current.deadline=null;
  }
}

function after(events:GameEvent[]) {
  const t=current!;
  stop();
  t.resetClock();
  const mine=t.record(events);
  if (mine!==null) {
    const p=get().profile!;
    set({profile:profileFor(p.avatar,p.coins+mine,p.games+1,p.wins+Number(mine>0))});
    history=[t.archive(),...history].slice(0,24);
    suspended=null;
  }
  display(events);
  save();
  if (mine!==null) {
    host()?.end?.({result:mine>0?'win':mine<0?'lose':'draw',summary:'茂名 A3 地主，本局 '+(mine>0?'+':'')+mine+' 分。'});
    host()?.move?.(mine>0?'happy':mine<0?'sad':'wave');
  }
  schedule();
}

function blocked():boolean {
  const s=get();
  return s.hidden || s.paused || !!s.modal || !!s.replay;
}

async function advance(t:LocalTable) {
  timer=null;
  if(t!==current || !t.running() || blocked())return;
  const m=t.match!;
  const seat=m.game.turn;
  if(seat===0 && !t.trustee) {
    if(t.options.trustee==='off') {
      const result=E.apply(m,fallbackAction(m.game,0),0);
      if(result.ok)after(result.events);
      return;
    }
    t.trustee=true;
    display();
  }
  const token=job=new AbortController();
  const engine=t.engine(seat);
  m.difficulty=engine;
  const result=t.failed.has(engine)?E.fallback(m):await E.autoAsync(m,{signal:token.signal});
  if(job!==token||token.signal.aborted||current!==t)return;
  job=null;
  if(result.ok)after(result.events);
  else if(!result.cancelled) {
    t.failed.add(engine);
    toast(ENGINE_INFO[engine].name+'暂不可用，本局由小跟班代打','info');
    const safe=E.fallback(m);
    if(safe.ok)after(safe.events);
    else {set({paused:true});toast(safe.error,'bad');}
  }
}

function schedule() {
  const t=current;
  if(!t?.running() || job || timer!==null || blocked())return;
  const s=get();
  if(!s.calm || s.dealing || s.cut || !s.room || s.room.gameId!==t.gameId) return;
  const human=t.match!.game.turn===0 && !t.trustee;
  if(human && t.options.untimed)return;
  const delay=human?t.remaining:t.options.fast?130:t.match!.game.last?540:790;
  if(human){
    t.deadline=Date.now()+delay;
    set({room:t.room()});
  }
  timer=setTimeout(()=>void advance(t).catch(error=>{
    job=null;
    if(t===current) {set({paused:true});toast(error instanceof Error?error.message:'牌手暂不可用','bad');}
  }),delay);
}

function sync() {
  if(!current?.running())return;
  if (blocked()) {
    stop();
    E.pause(current.match!,true);
    if(get().room?.deadline)set({room:current.room()});
    save();
  } else {
    E.pause(current.match!,false);
    schedule();
  }
}

function exit() {
  stop();
  save();
  current=null;
  leaveTable();
}

export function watchLink() {
  if (watching)return;
  watching=true;
  const visible=()=>set({hidden:hiddenByHost||document.hidden});
  if(typeof document!=='undefined') {
    document.addEventListener('visibilitychange',visible);
    host()?.on?.('visibility',v=>{hiddenByHost=!!v?.hidden;visible();});
    visible();
  }
  useStore.subscribe((s,old)=>{
    if(!booted)return;
    if(!s.room && old.room && !old.replay && current) {
      stop();
      current=null;
    }
    const changedHand=s.room===old.room && (s.piles!==old.piles || s.selected!==old.selected);
    if(s.settings!==old.settings || s.sort!==old.sort || changedHand && !s.replay)save();
    if(s.hidden!==old.hidden||s.paused!==old.paused||s.modal!==old.modal)sync();
    if(s.calm!==old.calm||s.dealing!==old.dealing||s.cut!==old.cut)queueMicrotask(schedule);
  });
}

export async function loadOpen() {
  set({open:{avatars:[...AVATARS],fills:[...LEVEL_IDS],trustee:'normal'},engines:[...ENGINE_IDS]});
}

export async function resume() {
  if(booted)return;
  watchLink();
  if(!get().open)void loadOpen();
  const data=localData();
  suspended=data.suspended;
  history=data.history;
  set({phase:'ready',profile:data.profile,roomOptions:data.options,settings:data.settings,
    sort:data.sort,hasSave:!!suspended});
  booted=true;
}

export const api={
  async update({avatar}:{avatar?:string}) {
    const p=get().profile!;
    if(!isAvatar(avatar))throw Error('请选择角色');
    set({profile:profileFor(avatar,p.coins,p.games,p.wins),roomOptions:optionsFor(get().roomOptions,avatar)});
    save();
  },
  async replays(){return history.map(summary);},
  async replay(id:string){
    const item=history.find(record=>record.gameId===id);
    if(!item)throw Error('没有找到这局牌的记录');
    return details(item);
  },
};

function begin(options:RoomOptions,start:boolean) {
  const avatar=isAvatar(options.avatars?.[0])?options.avatars[0]:get().profile!.avatar;
  const setup=optionsFor(options,avatar);
  const t=new LocalTable(setup);
  if(start)t.deal();
  stop(); current=t;
  const p=get().profile!;
  set({profile:profileFor(avatar,p.coins,p.games,p.wins),roomOptions:setup,modal:null,paused:false});
  display([],start);
  save();
  sync();
}

export type Command = { [N in RequestName]: [N,Requests[N]] }[RequestName];
export function request(...[name,p]:Command):void {
  if(name==='createRoom')return begin(p.options,p.start===true);
  if(name==='matchStart') {
    const level=MATCH_LEVELS[p.level];
    return begin({...get().roomOptions,rounds:1,stakes:level?.stakes??100},true);
  }
  if(name==='leaveRoom')return exit();
  if(name==='resumeGame') {
    if (!suspended)throw Error('没有未完成的牌局');
    const saved=suspended;
    stop();
    current=LocalTable.restore(saved);
    const profile=get().profile!;
    set({profile:profileFor(saved.options.avatars![0]!,profile.coins,profile.games,profile.wins),
      roomOptions:structuredClone(saved.options),paused:false,modal:null});
    display();
    set({piles:structuredClone(saved.piles),selected:[...saved.selected]});
    sync();
    return;
  }
  const t=current;
  if(!t || get().replay)throw Error('请先入座');
  switch(name){
    case 'sync':return display();
    case 'pause':set({paused:!!p.on});return;
    case 'speed':
      t.options.fast=!!p.fast;
      set({roomOptions:structuredClone(t.options)});
      stop();display();save();schedule();return;
    case 'ready':
      if(!p.ready)return;
      t.deal();display([],true);save();sync();return;
    case 'addBot':
      if(!SEATS.includes(p.seat)||!isEngine(p.engine))throw Error('请选择电脑牌友');
      t.replace(p.seat,p.engine,isAvatar(p.avatar)?p.avatar:undefined);
      set({roomOptions:structuredClone(t.options)});
      display();save();return;
    case 'removeSeat':
      if(t.match || !SEATS.includes(p.seat) || p.seat===0)throw Error('不能移走这个座位');
      t.empty.add(p.seat);display();return;
    case 'sit':throw Error('请在开局前选择牌友');
    case 'chat': {
      const text=p.text.trim().slice(0,60);
      if(!text)throw Error('请输入文字');
      applyChat({id:newId(),seat:0,nickname:get().profile!.nickname,text});
      return;
    }
    case 'emote': {
      if(!EMOTES.includes(p.emote))throw Error('请选择表情');
      applyChat({id:newId(),seat:0,nickname:get().profile!.nickname,emote:p.emote});
      return;
    }
  }
  if(!t.running())throw Error('牌局已经结束');
  if(blocked())throw Error('请先继续牌局');
  if(name==='trustee') {
    if(t.options.trustee==='off')throw Error('本桌不允许托管');
    stop();
    t.trustee=!!p.on;
    t.resetClock();
    display();save();schedule();return;
  }
  if(t.trustee)throw Error('请先接手牌局');
  const result=E.apply(t.match!,name==='play'?{type:'play',cards:p.cards}:{type:name},0);
  if(!result.ok)throw Error(result.error);
  after(result.events);
}
