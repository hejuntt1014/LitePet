import type { Card } from './cards.ts';
import type { Action, GameEvent, GameView, Seat } from './game.ts';

export const TURN_SECONDS = 25;
export const UNKNOWN_COUNT = -1;
export const MATCH_LEVELS = {
  low: { name: '新手场', stakes: 50 },
  mid: { name: '进阶场', stakes: 500 },
  high: { name: '高手场', stakes: 5000 },
} as const;
export type MatchLevel = keyof typeof MATCH_LEVELS;
export const LEVEL_IDS = Object.keys(MATCH_LEVELS) as MatchLevel[];
export const QUICK_MESSAGES = [
  '快点吧，花儿都谢了！', '不要走，决战到天亮！', '大家好，多多关照～', '这牌打得真漂亮！',
  '不好意思，我要出大牌了！', '有没有搞错？！', '等一下，我想想…', '合作愉快！',
] as const;
export const EMOTES = ['laugh', 'cry', 'angry', 'cool', 'like', 'sweat', 'love', 'shock'] as const;
export type Emote = (typeof EMOTES)[number];

export const AVATARS = ['deepseek', 'claude', 'gpt', 'gemini', 'grok', 'doubao'] as const;
export type Avatar = (typeof AVATARS)[number];
export const PERSONAS: Record<Avatar, { name: string; tagline: string; brag: string }> = {
  deepseek: { name: '鲸小蓝', tagline: '深海来的女仆，嘴硬爱摸鱼', brag: '你们三个，一起上吧！' },
  claude: { name: '小克', tagline: '半睁着眼，其实早算完了', brag: '结局，我已经看过了。' },
  gpt: { name: '龙小白', tagline: '自称本大人的白龙娘', brag: '跪下，迎接本大人！' },
  gemini: { name: '双子喵', tagline: '一人分饰两角的星彩猫', brag: '两只眼睛都看着你们哦。' },
  grok: { name: '格萝', tagline: '戴王冠的毒舌双马尾', brag: '就这？也配坐我对面？' },
  doubao: { name: '豆包', tagline: '第一个夸你的热心同桌', brag: '放心，我会赢得很温柔。' },
};

export const ENGINE_IDS = ['rl','ultra','normal','greedy'] as const;
export type EngineId = typeof ENGINE_IDS[number];
export interface EngineInfo { name: string; description: string; peeks: boolean }
export const ENGINE_INFO: Record<EngineId, EngineInfo> = {
  rl: { name: '老江湖', description: '看你出牌，猜你心思', peeks: false },
  ultra: { name: '透视眼', description: '看得见每个人的手牌', peeks: true },
  normal: { name: '小跟班', description: '根据桌面牌形和余牌推算', peeks: false },
  greedy: { name: '愣头青', description: '能压就压，适合新手', peeks: false },
};

export interface RoomOptions {
  rounds: 1|4|10|20|80;
  stakes: number;
  scoring:'points';
  straightStart:'3'|'4';
  straightEnd:'K'|'A';
  declareNeedsBoth:boolean;
  countMode:'live'|'two'|'one'|'hidden';
  untimed:boolean;
  trustee?:EngineId|'off';
  avatars?:Avatar[];
  bots?:EngineId[];
  quick?:boolean;
  fast?:boolean;
}

export const DEFAULT_ROOM: RoomOptions = {
  rounds:1, stakes:100, scoring:'points', straightStart:'3', straightEnd:'A',
  declareNeedsBoth:false, countMode:'live', untimed:true, trustee:'normal',
  avatars:['deepseek','claude','gpt','gemini'], bots:['normal','normal','normal'],
  quick:false, fast:false,
};

export interface SeatView {
  userId:string;
  nickname:string;
  avatar:Avatar;
  isBot:boolean;
  engine:EngineId|null;
  online:boolean;
  ready:boolean;
  trustee:boolean;
  total:number;
  voice:'off';
}

export interface RoomView {
  id:string;
  kind:'friend'|'match';
  level:MatchLevel|null;
  ownerId:string;
  options:RoomOptions;
  seats:(SeatView|null)[];
  status:'waiting'|'playing'|'settled'|'closed';
  round:number;
  gameId:string|null;
  deadline:number|null;
  dissolve:null;
  closedReason:string|null;
}

export interface StateMessage {
  room:RoomView|null;
  game:GameView|null;
  events:GameEvent[];
  dealt?:boolean;
}
export interface ChatMessage { id:number;seat:Seat;nickname:string;text?:string;emote?:Emote }
export interface Profile { id:string; nickname:string; avatar:Avatar; coins:number; games:number; wins:number }
export interface GameOpen { avatars:Avatar[]; fills:MatchLevel[]; trustee:EngineId }
export interface ReplaySummary {
  gameId:string;
  playedAt:number;
  kind:'friend'|'match';
  score:number;
  rank:number;
  nicknames:string[];
}
export interface ReplayDetail {
  gameId:string;
  playedAt:number;
  seat:Seat;
  hands:Card[][];
  options:RoomOptions;
  stakes:number;
  players:{nickname:string;avatar:Avatar}[];
  log:{seat:Seat;action:Action|{type:'skip'};at:number}[];
  scores:number[];
}

export interface Requests {
  sync: {};
  createRoom: {options:RoomOptions;start?:boolean};
  matchStart: {level:MatchLevel};
  resumeGame: {};
  leaveRoom: {};
  ready: {ready:boolean};
  declare: {};
  play: {cards:Card[]};
  pass: {};
  trustee: {on:boolean};
  pause: {on:boolean};
  speed: {fast:boolean};
  addBot: {seat:Seat;engine:EngineId;avatar?:Avatar};
  removeSeat: {seat:Seat};
  sit: {seat:Seat};
  chat: {text:string};
  emote: {emote:Emote};
}
export type RequestName = keyof Requests;
export type RequestPayload<N extends RequestName> = Requests[N];
