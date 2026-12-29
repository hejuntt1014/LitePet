// The JavaScript reducer mutates phase, turn, order and scores after the deal.
// Its public state is wider than the literal shape returned by the initializer.
import * as engine from '../../engine/index.js';
import {fallbackAction as conservative} from '../../engine/safety.js';
import type {Action,GameEvent,GameState,Seat,Rules} from './game.ts';
import type {Avatar,EngineId} from './protocol.ts';

export interface Match {
  game:GameState;
  playerIds:Avatar[];
  seed:number;
  difficulty:EngineId;
  quick:boolean;
  paused:boolean;
}

interface SavedMatch extends Rules {
  version:1;
  seed:number;
  difficulty:EngineId;
  quick:boolean;
  paused:boolean;
  playerIds:Avatar[];
  stakes:number;
  moves:number[][];
}
type Result={ok:true;events:GameEvent[];seat:Seat;action:Action}|{ok:false;error:string;cancelled?:boolean};
interface LocalEngine {
  newGame(playerIds:Avatar[], options:Rules & {stakes:number; quick?:boolean}):Match;
  apply(match:Match,action:Action,seat:Seat):Result;
  autoAsync(match:Match,options:{signal:AbortSignal}):Promise<Result>;
  fallback(match:Match):Result;
  pause(match:Match,paused:boolean):void;
  isOver(match:Match):boolean;
  save(match:Match):SavedMatch;
  restore(source:unknown):Match;
}

export const E=engine as unknown as LocalEngine;
export const fallbackAction=conservative as (state:GameState,seat:Seat)=>Action;
