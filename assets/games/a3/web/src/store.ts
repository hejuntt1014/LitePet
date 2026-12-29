import { create } from 'zustand';
import type { CutKind } from './audio.ts';
import type { Pile } from './piles.ts';
import {
  DEFAULT_ROOM, ENGINE_IDS, type Card, type ChatMessage, type Emote, type EngineId, type GameEvent,
  type GameOpen, type GameView, type Profile, type ReplayDetail, type RequestName, type RoomOptions,
  type RoomView, type Seat, type StateMessage,
} from '@a3/core';

export type Modal = 'create' | 'profile' | 'replays' | 'rules' | 'settings' | 'match' | 'desktop';
export type Tongue = 'mandarin' | 'cantonese';
export interface Settings {
  sfx:number;
  voice:boolean;
  tongue:Tongue;
  cutscenes:boolean;
  quality:'auto'|'high'|'low';
  wide:boolean;
}
export interface Bubble {id:number;text?:string;emote?:Emote}
export interface Cut {id:number;kind:CutKind;title:string;line:string;name:string;length:number;side:number}

export interface State {
  phase:'boot'|'ready';
  stage:{progress:number;failed:boolean};
  link:'online';
  pending:RequestName[];
  profile:Profile|null;
  open:GameOpen|null;
  room:RoomView|null;
  game:GameView|null;
  engines:EngineId[];
  selected:Card[];
  sort:'rank'|'suit';
  piles:Pile[];
  counter:boolean;
  bubbles:Partial<Record<Seat,Bubble>>;
  chatLog:ChatMessage[];
  modal:Modal|null;
  toasts:{id:number;text:string;tone:'info'|'bad'|'good'}[];
  replay:ReplayDetail|null;
  step:{at:number;total:number}|null;
  openHands:Card[][]|null;
  cut:Cut|null;
  settled:boolean;
  calm:boolean;
  finale:boolean;
  dealing:'seats'|'cards'|null;
  settings:Settings;
  hidden:boolean;
  paused:boolean;
  hasSave:boolean;
  roomOptions:RoomOptions;
}

export function readSettings(input?:Partial<Settings>|null):Settings {
  return {
    sfx: typeof input?.sfx==='number' && Number.isFinite(input.sfx)?Math.max(0,Math.min(1,input.sfx)):0.8,
    voice:input?.voice!==false,
    tongue:input?.tongue==='cantonese'?'cantonese':'mandarin',
    cutscenes:input?.cutscenes!==false,
    quality:input?.quality==='high'||input?.quality==='low'?input.quality:'auto',
    wide:input?.wide===true,
  };
}

export const useStore=create<State>(()=>({
  phase:'boot',stage:{progress:0,failed:false},link:'online',pending:[],engines:[...ENGINE_IDS],
  profile:null,open:null,room:null,game:null,selected:[],sort:'rank',piles:[],counter:false,
  bubbles:{},chatLog:[],modal:null,toasts:[],replay:null,step:null,openHands:null,cut:null,
  settled:true,calm:true,finale:false,dealing:null,settings:readSettings(),
  hidden:false,paused:false,hasSave:false,roomOptions:structuredClone(DEFAULT_ROOM),
}));

export const set=useStore.setState;
export const get=useStore.getState;
let nextId=1;
export const newId=():number=>(nextId+=1);
export function toast(text:string,tone:'info'|'bad'|'good'='info'):void {
  const id=newId();
  set(s=>({toasts:[...s.toasts.slice(-2),{id,text,tone}]}));
  setTimeout(()=>set(s=>({toasts:s.toasts.filter(t=>t.id!==id)})),2600);
}

export function showBubble(seat:Seat,content:Omit<Bubble,'id'>,ms=2600):number {
  const id=newId();
  set(s=>({bubbles:{...s.bubbles,[seat]:{id,...content}}}));
  dropBubble(id,ms);
  return id;
}
export function dropBubble(id:number,ms:number):void {
  setTimeout(()=>set(s=>({bubbles:Object.fromEntries(Object.entries(s.bubbles).filter(([,b])=>b?.id!==id))})),ms);
}

export function saveSettings(patch:Partial<Settings>):void {
  set({settings:readSettings({...get().settings,...patch})});
}

export interface TableUpdate {
  room:RoomView|null;
  game:GameView|null;
  events:GameEvent[];
  dealt:boolean;
}
type Listener=(update:TableUpdate)=>void;
const listeners=new Set<Listener>();
export const onTable=(listener:Listener):(()=>void)=>{
  listeners.add(listener);
  return ()=>listeners.delete(listener);
};
export const emitTable=(update:TableUpdate):void=>listeners.forEach(listener=>listener(update));

export function applyState(message:StateMessage):void {
  const before=get();
  const {room,events}=message;
  let game=message.game;
  const same=room?.gameId===before.room?.gameId && room?.id===before.room?.id;
  if (same && game && !events.length && JSON.stringify(game)===JSON.stringify(before.game)) game=before.game;
  const fresh=!!game && !game.opened && game.declarer===null;
  const dealt=message.dealt ?? (fresh && !same && events.length===0);
  const held=new Set(game?.cards);
  const animated=listeners.size>0 && !before.stage.failed;
  set({
    room, game,
    selected:same?before.selected.filter(card=>held.has(card)):[],
    piles:same?before.piles.filter(pile=>pile.cards.every(card=>held.has(card))):[],
    settled:!animated || game?.phase!=='finished' || (same && before.settled && before.game?.phase==='finished'),
    dealing:dealt ? (animated?lounging(before)?'seats':'cards':null) : fresh && same ? before.dealing:null,
    ...(!same && {finale:false,counter:false,bubbles:{},chatLog:[],cut:null}),
  });
  emitTable({room,game,events,dealt});
  // A scene director claims an animation synchronously by clearing calm.
  // Audio-only listeners must not leave a new hand or a result locked.
  if (get().calm && (get().dealing || !get().settled)) set({dealing:null,settled:true});
}

const readers=new Set<(message:ChatMessage)=>void>();
export function onChat(reader:(message:ChatMessage)=>void):()=>void {
  readers.add(reader);
  return ()=>readers.delete(reader);
}
export function applyChat(message:ChatMessage):void {
  set(s=>({chatLog:[...s.chatLog.slice(-29),message]}));
  showBubble(message.seat,{text:message.text,emote:message.emote});
  readers.forEach(reader=>reader(message));
}

export function leaveTable():void {
  set({room:null,game:null,selected:[],piles:[],bubbles:{},chatLog:[],cut:null,
    settled:true,calm:true,finale:false,dealing:null,paused:false,counter:false,modal:null});
  emitTable({room:null,game:null,events:[],dealt:false});
}

export const now=():number=>Date.now();
export const lounging=({room,game}:Pick<State,'room'|'game'>):boolean=>
  !!room && room.status==='waiting' && room.round===0 && !game;
export const relative=(seat:number,me:number|null):number=>(seat-(me??0)+4)%4;
