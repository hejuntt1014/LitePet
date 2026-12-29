import assert from 'node:assert/strict';
import { existsSync, readdirSync, mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { game, qa, modules, read, tool } from './config.mjs';

const chromium=tool('playwright').chromium;
const cache=resolve(process.env.LOCALAPPDATA || '.', 'ms-playwright');
const installed=existsSync(cache)?readdirSync(cache).filter(n=>n.startsWith('chromium_headless_shell-'))
  .sort().reverse().map(n=>join(cache,n,'chrome-headless-shell-win64/chrome-headless-shell.exe')):[];
const executablePath=[process.env.CHROMIUM_PATH,chromium.executablePath(),...installed,
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe'].find(f=>f&&existsSync(f));
const baseCSP=read(game,'../../../src/games/package.rs').match(/const CSP: &str = "([^"]+)"/)?.[1];
assert(baseCSP?.includes("connect-src 'none'"));
const csp=baseCSP.includes('font-src')?baseCSP:baseCSP+'; font-src data:';
const bridge=read(game,'../bridge.js'), cpuBridge=read(game,'../a3-bridge.js');
const captures=join(qa,'react');
mkdirSync(captures,{recursive:true});

export async function harness({file,cpu=false,width=1120,height=630}){
  const html=read(file);
  const browser=await chromium.launch({headless:true,executablePath,args:['--disable-background-networking']});
  const context=await browser.newContext({offline:true,viewport:{width,height},deviceScaleFactor:1});
  const attempts=[],errors=[];
  await context.route('**/*',r=>{attempts.push(r.request().url().slice(0,120));return r.abort();});
  const page=await context.newPage();
  page.setDefaultTimeout(15000);
  page.on('pageerror',e=>{errors.push(String(e));console.error(String(e));});
  page.on('console',m=>{if(m.type()==='error'){errors.push(m.text().slice(0,320));console.error(errors.at(-1));}});
  const host=cpu ? await (await import('../cpu-test.mjs')).cpuHost(resolve(modules,'..'),game,page) : null;
  await page.setContent('<style>*{margin:0;border:0}iframe{display:block;width:100vw;height:100vh}</style><iframe sandbox="allow-scripts"></iframe>');
  async function open(saved=null) {
    const info={name:'搭档',owner:'玩家',mood:80,energy:90,level:2,lang:'zh',game:{id:'a3',version:1},theme:{},saved};
    const doc='<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="'+csp+'"><meta name="referrer" content="no-referrer"><script>'+
      bridge.replace('__LITEPET_INFO__',()=>JSON.stringify(info).replaceAll('<','\\u003c'))+'\n'+cpuBridge+'</script>'+html;
    await page.evaluate(srcdoc=>{
      const prior=document.querySelector('iframe');
      const frame=prior.cloneNode(false);
      window.events=[];
      window.onmessage=async ({data,source})=>{
        if(source!==frame.contentWindow||data?.litepet!==1)return;
        if(data.type==='a3.infer'){
          const response=window.__a3CPU?await window.__a3CPU(data.payload):{error:'当前模型不可用'};
          frame.contentWindow?.postMessage({litepet:1,kind:'a3.result',id:data.id,...response},'*');
        } else window.events.push(data);
      };
      prior.replaceWith(frame);
      frame.srcdoc=srcdoc;
    },doc);
    const frame=await page.locator('iframe').elementHandle().then(el=>el.contentFrame());
    await frame.locator('#stage.ready').waitFor({timeout:40000});
    await frame.locator('#splash').waitFor({state:'detached',timeout:15000});
    await frame.evaluate(()=>document.fonts.ready.then(()=>true));
    await frame.locator('html.drawn').waitFor({state:'attached'});
    assert(await frame.evaluate(()=>document.documentElement.style.getPropertyValue('--atlas').includes('data:image/webp;base64,')));
    const fonts=await frame.evaluate(()=>Array.from(document.fonts,f=>[f.family.replaceAll('"',''),f.status]));
    for(const name of ['ZCOOL KuaiLe','Baloo 2']){
      assert(fonts.some(([family,state])=>family===name&&state==='loaded'),'Missing '+name+' '+JSON.stringify(fonts));
    }
    return frame;
  }
  const shot=async name=>{
    await page.screenshot({path:join(captures,name+'.png')});
    console.log('Captured',name);
  };
  const events=()=>page.evaluate(()=>window.events||[]);
  const saved=()=>page.evaluate(()=>window.events.filter(e=>e.type==='save').at(-1)?.data);
  const hide=async hidden=>{
    await page.evaluate(hidden=>document.querySelector('iframe').contentWindow.postMessage({litepet:1,kind:'event',name:'visibility',data:{hidden}},'*'),hidden);
  };
  async function verify(){
    const messages=await events();
    assert.deepEqual(messages.filter(e=>['error','ask'].includes(e.type)),[]);
    assert.deepEqual(errors,[]);
    assert.deepEqual(attempts,[]);
  }
  async function close(){ await browser.close(); if(host)await host.close(); }
  return {page,open,hide,shot,events,saved,verify,close,host};
}
