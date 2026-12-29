import type {RequestName, RequestPayload, Seat} from '@a3/core';
import {request,type Command} from './offline.ts';
import {get,set,toast} from './store.ts';
export {api, loadOpen, resume, watchLink} from './offline.ts';

export async function attempt(action:()=>Promise<unknown>):Promise<boolean> {
  try {
    await action();
    return true;
  } catch(error) {
    toast(error instanceof Error?error.message:'操作失败','bad');
    return false;
  }
}

export async function send<N extends RequestName>(name:N,payload?:RequestPayload<N>):Promise<boolean> {
  if(get().pending.includes(name))return false;
  set(s=>({pending:[...s.pending,name]}));
  try {
    request(...[name,payload??{}] as Command);
    return true;
  } catch(error) {
    toast(error instanceof Error?error.message:'操作失败','bad');
    return false;
  } finally {
    set(s=>({pending:s.pending.filter(n=>n!==name)}));
  }
}

export async function sit(seat:Seat):Promise<void> {
  await send('sit',{seat});
}
