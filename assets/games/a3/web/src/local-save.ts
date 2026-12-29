import {AVATARS, ENGINE_IDS, ENGINE_INFO, PERSONAS, SEATS, TURN_SECONDS, deal, seededRandomInt,
  type Avatar, type EngineId, type Profile, type RoomOptions, type ReplayDetail, type ReplaySummary,
  type Card} from '@a3/core';
import {E, type Match} from '../core/engine.ts';
import {get,readSettings} from './store.ts';
import type {Pile} from './piles.ts';

export interface Archive {
  gameId:string;
  playedAt:number;
  options:RoomOptions;
  match:ReturnType<typeof E.save>;
  times:number[];
}
export interface Checkpoint extends Archive {
  round:number;
  totals:number[];
  trustee:boolean;
  remaining:number;
  piles:Pile[];
  selected:Card[];
}
type Host={
  info?:{saved?:unknown};
  save?:(value:unknown)=>void;
  end?:(value:{result:'win'|'lose'|'draw';summary:string})=>void;
  move?:(pose:string)=>void;
  on?:(name:string, fn:(v:{hidden?:boolean})=>void)=>void;
};
export const host=()=>(globalThis as typeof globalThis & {pet?:Host}).pet;
export const isAvatar=(id:unknown):id is Avatar=>AVATARS.includes(id as Avatar);
export const isEngine=(id:unknown):id is EngineId=>ENGINE_IDS.includes(id as EngineId);
const object=(v:unknown):Record<string,unknown>=>v && typeof v==='object' && !Array.isArray(v)?v as Record<string,unknown>:{};
const list=(v:unknown):unknown[]=>Array.isArray(v)?v:[];
const validNumber=(n:unknown,min:number,max:number,otherwise=0):number=>
  typeof n==='number' && Number.isSafeInteger(n) && n>=min && n<=max?n:otherwise;
const choice=<T extends string|number>(values:readonly T[],n:unknown,fallback:T):T=>
  values.includes(n as T)?n as T:fallback;

export function optionsFor(input:unknown,actor:Avatar):RoomOptions {
  const raw=object(input);
  const prior=list(raw.avatars);
  // If the human chooses an occupied character, swap those seats only.
  const rest=prior.slice(1,4).map(id=>id===actor?prior[0]:id).filter(isAvatar);
  const avatars=[...new Set<Avatar>([actor,...rest,...AVATARS])].slice(0,4);
  const engine=isEngine(raw.engine)?raw.engine:'normal';
  const picked=list(raw.bots);
  const bots:EngineId[]=[0,1,2].map(i=>isEngine(picked[i])?picked[i]:engine);
  const trustee=raw.trustee==='off'?'off':isEngine(raw.trustee)&&!ENGINE_INFO[raw.trustee].peeks?raw.trustee:'normal';
  return {
    rounds:choice([1,4,10,20,80] as const,raw.rounds,1),
    stakes:validNumber(raw.stakes,1,10000,100), scoring:'points',
    straightStart:raw.straightStart==='4'?'4':'3', straightEnd:raw.straightEnd==='K'?'K':'A',
    declareNeedsBoth:raw.declareNeedsBoth===true,
    countMode:choice(['live','one','two','hidden'] as const,raw.countMode,'live'),
    untimed:raw.untimed!==false, trustee, avatars,bots,quick:raw.quick===true,fast:raw.fast===true,
  };
}

export function profileFor(avatar:Avatar,score=0,games=0,wins=0):Profile {
  return {id:'self', avatar,nickname:PERSONAS[avatar].name,coins:score,games,wins};
}

function unpack(value:unknown,finished:boolean):Archive|null {
  const record=object(value);
  if(!record.match) return null;
  let match:Match;
  try { match=E.restore(record.match); } catch {return null;}
  if (E.isOver(match)!==finished) return null;
  const held=match.game;
  const options=optionsFor({...object(record.options), avatars:match.playerIds, stakes:held.stakes,
    straightStart:held.rules.range.start, straightEnd:held.rules.range.end,
    declareNeedsBoth:held.rules.declareNeedsBoth, quick:match.quick},match.playerIds[0]);
  const gameId=typeof record.gameId==='string' && /^[a-z0-9_-]{1,60}$/.test(record.gameId)?record.gameId:'a3-'+match.seed;
  const playedAt=validNumber(record.playedAt,0,8640000000000000,Date.now());
  const saved=list(record.times);
  const times=held.log.map((_,i)=>validNumber(saved[i],0,1e12,i*1000));
  return {gameId,playedAt,options,times,match:E.save(match)};
}

function readPaused(value:unknown):Checkpoint|null {
  const record=object(value);
  const base=unpack(record,false);
  if (!base) return null;
  const totals=SEATS.map(i=>validNumber(list(record.totals)[i],-1e8,1e8));
  const owned=E.restore(base.match).game.hands[0];
  const loose=new Set(owned);
  const piles:Pile[]=[];
  for(const item of list(record.piles).slice(0,6)){
    const pile=object(item);
    const group=list(pile.cards);
    if(group.length<2||group.length>13||new Set(group).size!==group.length||
      !group.every((card):card is Card=>typeof card==='number' && loose.has(card))) continue;
    piles.push({cards:[...group],hue:validNumber(pile.hue,0,12,piles.length)});
    group.forEach(card=>loose.delete(card));
  }
  const selected=[...new Set(list(record.selected).slice(0,13)
    .filter((card):card is Card=>typeof card==='number' && owned.includes(card)))];
  const full=TURN_SECONDS*1000;
  return {...base,round:validNumber(record.round,1,base.options.rounds,1),totals,
    trustee:record.trustee===true&&base.options.trustee!=='off',
    remaining:validNumber(record.remaining,0,full,full),piles,selected};
}

export function localData() {
  const saved=object(host()?.info?.saved);
  const input=saved.version===1 || saved.version===2?saved:{};
  const legacy=input.version===1;
  const old=object(input.options);
  const ids=list(legacy?old.ids:old.avatars);
  const avatar=isAvatar(ids[0])?ids[0]:'deepseek';
  const book=object(input.book);
  const games=validNumber(book.rounds,0,1e9);
  const profile=profileFor(avatar,validNumber(book.score,-1e12,1e12),games,validNumber(book.wins,0,games));
  const oldEngine=old.difficulty==='easy'?'greedy':old.difficulty==='expert'?'ultra':old.difficulty;
  const range=typeof old.range==='string'?old.range:'3A';
  const options=optionsFor(legacy?{avatars:ids,engine:oldEngine,quick:old.quick,fast:old.speed==='fast',
    straightStart:range[0],straightEnd:range[1],declareNeedsBoth:old.declare==='both'}:old,avatar);
  const suspended=readPaused(legacy?{match:input.match,options}:input.active);
  const history=list(input.history).slice(0,24).map(entry=>unpack(entry,true))
    .filter((r):r is Archive=>r!==null);
  const settings=readSettings(object(input.settings));
  return {profile,options,settings,sort:input.sort==='suit'?'suit' as const:'rank' as const,suspended,history};
}

export function persist(active:Checkpoint|null,history:Archive[]):void {
  const {profile,settings,roomOptions,sort}=get();
  if (!profile) return;
  host()?.save?.({version:2,book:{score:profile.coins,rounds:profile.games,wins:profile.wins},
    options:roomOptions,settings,sort,active,history:history.slice(0,24)});
}

export function summary(record:Archive):ReplaySummary {
  const {game}=E.restore(record.match);
  return {gameId:record.gameId,playedAt:record.playedAt,kind:'friend',score:game.scores![0],
    rank:game.order.indexOf(0)+1,nicknames:record.options.avatars!.map(id=>PERSONAS[id].name)};
}

export function details(record:Archive):ReplayDetail {
  const {game,seed,playerIds}=E.restore(record.match);
  return {gameId:record.gameId,playedAt:record.playedAt,seat:0,hands:deal(seededRandomInt(seed)),
    options:structuredClone(record.options),stakes:game.stakes,
    players:playerIds.map(avatar=>({nickname:PERSONAS[avatar].name,avatar})),
    log:game.log.map((entry,i)=>({...entry,at:record.times[i]})),scores:game.scores!};
}
