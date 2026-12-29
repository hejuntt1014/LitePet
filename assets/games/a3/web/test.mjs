// Exercise the production bundle through the public controls, not the QA store.
import assert from 'node:assert/strict';
import { join } from 'node:path';
import * as E from '../engine/index.js';
import { game,qa,players } from './config.mjs';
import { harness } from './browser.mjs';

const file=process.argv.includes('--candidate') ? join(qa,'candidate.html') : join(game,'index.html');
const app=await harness({file});
const {page}=app;
let frame;
const wait=ms=>page.waitForTimeout(ms);
const test=id=>frame.getByTestId('a3-'+id);
const q=css=>frame.locator(css);
const btn=(name,scope=frame)=>scope.getByRole('button',{name,exact:true});
const close=()=>q('.panel .shut:visible').last().click();
const endCount=async()=>(await app.events()).filter(e=>e.type==='end').length;
const actionCount=async()=>(await app.saved())?.active?.match.moves.length??0;
const waitForMoves=n=>page.waitForFunction(n=>window.events.some(e=>e.type==='save'&&e.data?.active?.match.moves.length>=n),n,{timeout:30000});
async function menu(name){
  await btn('菜单').click();
  await frame.getByRole('menuitem',{name,exact:true}).click();
}
async function shot(name) {
  await wait(330);
  await app.shot(name);
}
function fixture(pass=false){
  const avatars=['gpt','claude','gemini','doubao'];
  for(let seed=1;seed<300;seed++){
    const state=E.newGame(avatars,{seed,declareNeedsBoth:pass,stakes:100});
    if(pass) {
      for(let i=0;i<80&&!E.isOver(state)&&!E.view(state).canPass;i++) assert(E.auto(state).ok);
    }
    const v=E.view(state);
    if(pass?!v.canPass:!v.canDeclare||v.turn!==0||!v.cards.includes(0))continue;
    const options={avatars,bots:['normal','normal','normal'],trustee:'normal',fast:true,stakes:100};
    return {version:2,options,settings:{cutscenes:true,sfx:0.18,voice:true},active:{
      gameId:'test-'+seed,round:1,playedAt:Date.now(),totals:[0,0,0,0],options,match:E.save(state),trustee:false
    }};
  }
  throw Error('No fixture found');
}

async function open(saved=null) {
  frame=await app.open(saved);
  assert.equal(await frame.evaluate(()=>typeof window.S),'undefined');
  await q('main.title').waitFor();
  assert(!/四人一桌|点选角色|首手带|深海来的女仆/.test(await q('main.title').innerText()));
}
async function restore(data) {
  await open(data);
  await test('resume').click();
  await q('main.table').waitFor();
  await q('.hand-row [data-card]').first().waitFor({timeout:15000});
}
async function playToEnd(){
  await menu('托管');
  await q('.actions').getByText(/托管.*接手/).waitFor();
  await app.hide(true);
  await wait(150);
  const paused=await actionCount();
  await wait(1150);
  assert.equal(await actionCount(),paused);
  await app.hide(false);
  await waitForMoves(paused+1);
  await app.shot('trustee');
  await q('.actions').getByText(/托管.*接手/).click();
  await menu('托管');
  await page.waitForFunction(()=>window.events.some(e=>e.type==='end'),null,{timeout:230000});
  await q('.result .score').first().waitFor({timeout:25000});
  await wait(2600);
  assert.equal(await q('.result .score').count(),4);
  assert.equal(await endCount(),1);
  const data=await app.saved();
  assert.equal(data.active,null);
  assert(E.isOver(E.restore(data.history[0].match)));
  await app.shot('result');
  return data;
}

try {
  await open();
  await shot('home');
  await btn('我').click();
  assert.deepEqual(await q('.cast [role=radio]').evaluateAll(nodes=>nodes.map(n=>n.dataset.avatar)),players);
  await shot('choose');
  await q('[data-avatar=claude]').click();
  await test('options').click();
  await shot('options');
  await test('bot-1').click();
  await q('[data-engine=grand]').waitFor();
  const modelNames=await q('[data-engine]').evaluateAll(nodes=>nodes.map(n=>n.dataset.engine));
  assert(E.ONNX_ENGINES.every(id=>modelNames.includes(id)));
  assert.match(await q('[data-engine=ultra]').innerText(),/看得见|透视/);
  await shot('models');
  await q('[data-engine=normal]').click();
  await test('seat-1').click();
  await q('.cast [data-avatar=grok]').click();
  await frame.getByRole('radio',{name:'加快',exact:true}).click();
  await test('deal').click();
  await q('main.table').waitFor();
  await q('.hand .card').first().waitFor({timeout:20000});
  const first=await app.saved();
  assert.equal(first.active.options.avatars[0],'claude');
  assert.equal(first.active.options.avatars[1],'grok');
  assert.equal(first.active.options.fast,true);
  await q('.tools').waitFor({timeout:30000});
  await shot('dealt');
  await menu('暂停');
  await shot('paused');
  await btn('回大厅').click();
  await test('resume').waitFor();
  const checkpoint=await app.saved();
  await app.verify();
  await open(checkpoint);
  await shot('resume');
  await test('options').click();
  await test('deal').click();
  await test('confirm-new').waitFor();
  await btn('返回',q('.panel').last()).click();
  await close();
  await test('resume').click();
  await q('main.table').waitFor();
  await app.verify();

  await restore(fixture());
  await btn('提示').waitFor();
  await wait(650);
  await app.shot('turn');
  const cards=q('.hand [data-card]');
  assert.equal(await cards.count(),13);
  const a=await cards.nth(1).boundingBox(),b=await cards.nth(4).boundingBox();
  await page.mouse.move(a.x+18,a.y+42);
  await page.mouse.down();
  await page.mouse.move(b.x+18,b.y+42,{steps:16});
  await page.mouse.up();
  assert.equal(await q('.hand [aria-pressed=true]').count(),4);
  assert.equal((await app.saved()).active.selected.length,4);
  await app.shot('drag');
  await q('.tools .tidy').click();
  await q('.hand .pile').first().waitFor();
  await q('.tools .sort').click();
  await btn('提示').click();
  assert.equal(await q('.hand [data-card="0"][aria-pressed=true]').count(),1);
  await btn('出牌').click();
  await waitForMoves(1);
  await btn('记牌器').click();
  assert.equal(await q('.bar .counter>div').count(),13);
  await shot('counter');
  await btn('记牌器').click();
  await app.verify();

  const following=fixture(true);
  await restore(following);
  const pass=frame.getByRole('button',{name:/^(不出|要不起)$/});
  await pass.waitFor();
  await shot('follow');
  await pass.click();
  await waitForMoves(following.active.match.moves.length+1);
  assert.deepEqual((await app.saved()).active.match.moves[following.active.match.moves.length],[0]);
  await app.verify();

  await restore(fixture());
  // The original flame button sways continuously. Hit its live centre.
  const badge=frame.getByRole('button',{name:/报牌/});
  await badge.waitFor();
  const box=await badge.boundingBox();
  await page.mouse.click(box.x+box.width/2,box.y+box.height/2);
  await q('.cut.declare').waitFor();
  await shot('declare');
  await page.mouse.click(525,320);
  await q('.cut').waitFor({state:'detached'});
  assert.deepEqual((await app.saved()).active.match.moves[0],[0,-1]);
  const record=await playToEnd();
  await btn('再来一局').click();
  await q('.hand .card').first().waitFor();
  assert.equal(await endCount(),1);
  await app.verify();
  await open(record);
  await btn('回放').click();
  await q('.replays .btn').first().click();
  await q('.replay-bar').waitFor();
  await btn('下一步').click();
  await shot('replay');
  await btn('退出').click();
  await test('start').waitFor();
  assert.equal(await endCount(),0);
  await app.verify();
  console.log('A3 production iframe passed: roles, models, deal, pause, resume, drag, sort, hints, pass, declare, autoplay, settlement, replay.');
} catch(error) {
  await app.shot('error');
  console.error((await app.events()).filter(e=>e.type==='error'));
  console.error(await frame?.locator('body').innerText().catch(()=>'(no body)'));
  throw error;
} finally {await app.close();}
