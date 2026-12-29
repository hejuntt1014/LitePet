// Run from this folder with node test.mjs (Node 22). No assets or external modules.
import assert from 'node:assert/strict';
import {
  CHARACTERS, SEATS, apply, auto, beats, detectHand, hint, isOver, makeCard,
  newGame, pause, restore, save, tidyHand, view, withinRange,
} from './index.js';
import { createGame, canPass, legalPlays, STANDARD_RULES } from './game.js';

const ids = CHARACTERS.slice(0,4);
const cards = text => text.split(' ').map(token => makeCard(token[0],token.slice(1)));
const play = text => ({type:'play',cards:cards(text)});
const pass = {type:'pass'};
const declare = {type:'declare'};
const hand = text => detectHand(cards(text));
const sample = rows => ({
  game:createGame(rows.map(cards),STANDARD_RULES,1),
  playerIds:ids, paused:false, seed:0, difficulty:'normal',
});
const accepted = result => {assert.ok(result.ok,result.error);return result.events;};
const sum = values => values.reduce((a,b)=>a+b,0);

// Compare independently to the point schedule, not the reducer's own helper.
function expectedScores({teams,order,declarer,stakes}) {
  const solo = teams.indexOf('solo');
  if (solo >= 0) {
    const rank = order.indexOf(solo);
    const perRival = declarer === null ? [2,1,-1,-2][rank] : rank === 0 ? 4 : -4;
    return SEATS.map(s => stakes * perRival * (solo === s ? 3 : -1));
  }
  const team = teams[order[0]];
  const points = teams[order[1]] === team ? 2 : teams[order[2]] === team ? 1 : 0;
  return SEATS.map(s => !points ? 0 : (teams[s] === team ? 1 : -1) * points * stakes);
}

function contracts() {
  const fives = ['S10 DJ HQ CK SA', 'D4 D7 D9 DJ DK', 'S4 D4 H4 C5 D5',
    'S4 D4 H4 C4 D5', 'D3 D4 D5 D6 D7'].map(hand);
  assert.deepEqual(fives.map(h=>h.type),['straight','flush','full_house','four_one','straight_flush']);
  fives.slice(1).forEach((h,i)=>assert.ok(beats(h,fives[i])));
  assert.equal(hand('S4 D4 H4 C4'),null);
  assert.equal(beats(fives[3], hand('D4')),false);
  assert.equal(hand('H2 D3 H4 D5 D6'),null);
  assert.equal(withinRange(fives[4],{start:'4',end:'A'}),false);
  assert.equal(withinRange(fives[0],{start:'3',end:'K'}),false);
  assert.ok(beats(hand('D3'),hand('S2')) && beats(hand('S4'),hand('D4')));

  const game = sample(['D4 H3','D5 S6','S3 D8','SA D7']);
  for (const [action,seat] of [[pass,0],[play('H3'),0],[play('D5'),1],[play('D4 D4'),0],[{},0]]) {
    const before=structuredClone(game);
    assert.equal(apply(game,action,seat).ok,false);
    assert.deepEqual(before,game);
  }
  accepted(apply(game,play('D4')));
  for (const seat of [1,2,3]) accepted(apply(game,pass,seat));
  assert.equal(game.game.turn,0);
  assert.equal(game.game.last,null);
  accepted(apply(game,play('H3')));
  for (const seat of [1,2,3]) accepted(apply(game,pass,seat));
  assert.equal(game.game.turn,1);
  assert.equal(view(game,1).canPass,false);

  const last = sample(['D4 H3','S3','D6 S7','SA D7']);
  accepted(apply(last,play('D4')));
  assert.equal(canPass(last.game,1),false);
  assert.equal(apply(last,pass,1).ok,false);
  accepted(auto(last));
  assert.equal(last.game.hands[1].length,0);

  const early = sample(['D4 H3','D5 S6','S3 D8','SA D7']);
  accepted(apply(early,play('D4')));
  accepted(apply(early,pass,1));
  assert.equal(apply(early,declare,1).ok,false);
  accepted(apply(early,declare,3));
  assert.equal(early.game.turn,2);
  assert.equal(early.game.last.seat,0);
  assert.equal(apply(early,declare,2).ok,false);
  assert.deepEqual(view(early).teams,['opponent','opponent','opponent','solo']);
  const both = sample(['D4 D5','S3 SA','D6 H7','D7 H8']);
  both.game.rules={...STANDARD_RULES,declareNeedsBoth:true};
  assert.deepEqual(SEATS.map(s=>view(both,s).canDeclare),[false,true,false,false]);
  assert.equal(view(both,0).teams[1],null);

  const initial = newGame(ids,{seed:111});
  const snapshot = save(initial);
  const broken = [null,'','{',{}, {...snapshot,playerIds:ids.map(()=>ids[0])},
    {...snapshot,playerIds:['other',...ids.slice(1)]}, {...snapshot,range:{start:'2',end:'K'}},
    {...snapshot,seed:-1}, {...snapshot,stakes:1.1}, {...snapshot,paused:1},
    {...snapshot,moves:[[initial.game.turn]]}, {...snapshot,moves:[[initial.game.turn,0,0]]},
    {...snapshot,moves:[[0,-1],[1,-1]]}, {...snapshot,moves:[[4,0]]},
    {...snapshot,moves:Array(210).fill([2])}];
  broken.forEach(s=>assert.throws(()=>restore(s)));
  assert.deepEqual(snapshot, save(initial));
  const publicView = view(initial);
  for (const key of ['hands','seed','log','game']) assert.equal(key in publicView,false);
  assert.equal(publicView.revealedHands,null);
  assert.deepEqual(publicView.teams.slice(1),[null,null,null]);
  assert.deepEqual(view(initial,null).cards,[]);
  publicView.cards.length=0;
  assert.equal(view(initial).cards.length,13);
  const groups=tidyHand(view(initial).cards,initial.game.rules.range);
  assert.deepEqual(groups.flatMap(h=>h.cards).sort((a,b)=>b-a),view(initial).cards);
}

function roundTrip(state, stats) {
  const json = JSON.stringify(save(state));
  stats.maxSaveBytes = Math.max(stats.maxSaveBytes, Buffer.byteLength(json));
  const copy = restore(json);
  assert.deepEqual(copy,state);
  if (!isOver(state)) {
    pause(copy);
    const paused = restore(save(copy));
    assert.equal(view(paused).paused,true);
    assert.equal(view(paused).canDeclare,false);
    assert.equal(auto(paused).ok,false);
    assert.equal(apply(paused,declare).ok,false);
    assert.deepEqual(hint(paused),[]);
    assert.deepEqual(paused,copy);
    pause(copy,false);
    pause(paused,false);
    assert.deepEqual(paused,state);
    // Both branches must choose exactly the same next action.
    assert.deepEqual(auto(paused),auto(structuredClone(state)));
  }
  stats.roundTrips++;
  return copy;
}

function manualTurn(state, seed, steps) {
  const before = view(state);
  // Seat zero can declare before another seat opens. The lead must not move.
  if (!steps && before.canDeclare && seed % 8 === 0) {
    const result = apply(state,declare);
    assert.equal(view(state).turn,before.turn);
    return result;
  }
  if (before.turn !== 0) return auto(state);
  const suggested = hint(state, seed + steps);
  const skip = before.canPass && (!suggested.length || (seed + steps) % 4 === 0);
  const chosen = skip ? pass : {type:'play',cards:suggested};
  const answer = apply(state,chosen);
  assert.equal(answer.seat,0);
  assert.deepEqual(answer.action,chosen);
  return answer;
}

function playOut(seed, difficulty, stats, human = false) {
  const seats = SEATS.map(s=>CHARACTERS[(s+seed)%CHARACTERS.length]);
  const range = {start:seed&1?'3':'4',end:seed&2?'A':'K'};
  let state = newGame(seats,{seed,difficulty,range,declareNeedsBoth:!!(seed&4),stakes:1+seed%11});
  assert.deepEqual(view(state).counts,[13,13,13,13]);
  let steps = 0;
  let checkedHint = false;
  let overEvents = 0;
  const seen = new Set();
  while (!isOver(state)) {
    if (steps === 1 || steps === 12 || steps === 29) state = roundTrip(state,stats);
    const {game} = state;
    const seat = game.turn;
    assert.ok(game.hands[seat].length > 0);
    if (seat === 0 && !checkedHint) {
      const suggestions=legalPlays(game,0);
      const chosen=hint(state,seed);
      if (!suggestions.length) assert.deepEqual(chosen,[]);
      else assert.ok(suggestions.some(h=>h.cards.length===chosen.length && chosen.every(c=>h.cards.includes(c))));
      assert.deepEqual(chosen,hint(state,seed));
      checkedHint=true;
    }
    const result = human ? manualTurn(state,seed,steps) : auto(state);
    const events = accepted(result);
    if (result.seat !== seat) {
      assert.ok(human && result.action.type === 'declare' && result.seat === 0);
      assert.equal(game.turn,seat);
    }
    for (const event of events) {
      stats.events[event.type]=(stats.events[event.type]||0)+1;
      if(event.type === 'played') {
        if (!seen.size) assert.ok(event.cards.includes(0));
        assert.equal(detectHand(event.cards).type,event.hand);
        for(const card of event.cards){ assert.ok(!seen.has(card));seen.add(card); }
        stats.hands[event.hand]=(stats.hands[event.hand]||0)+1;
      }
      if(event.type === 'new_round'){
        assert.equal(game.last,null);
        assert.equal(game.turn,event.seat);
      }
      if(event.type === 'game_over') overEvents++;
    }
    assert.equal(seen.size+sum(game.hands.map(h=>h.length)),52);
    assert.ok(++steps<=209,'牌局没有结束');
  }
  const final = view(state);
  assert.equal(overEvents,1);
  assert.equal(final.step,steps);
  assert.deepEqual([...final.order].sort(),[0,1,2,3]);
  assert.equal(sum(final.scores),0);
  assert.deepEqual(final.scores,expectedScores(final));
  assert.deepEqual(final.revealedHands,state.game.hands);
  assert.equal(auto(state).ok,false);
  assert.equal(apply(state,pass).ok,false);
  roundTrip(state,stats);
  const outcome = final.declarer !== null ? 'declared' : final.teams.includes('solo') ? 'solo' : 'teams';
  stats.results[outcome]++;
  stats.games++;
  stats.steps+=steps;
  stats.maxSteps=Math.max(stats.maxSteps,steps);
}

contracts();
const count = Number(process.argv[2] ?? 128);
assert.ok(Number.isSafeInteger(count) && count > 0 && count <= 10000);
const stats = {games:0,steps:0,maxSteps:0,maxSaveBytes:0,roundTrips:0,results:{teams:0,solo:0,declared:0},events:{},hands:{}};
for(const difficulty of ['easy','normal','expert']) {
  for (let seed=0;seed<count;seed++) playOut(seed,difficulty,stats);
}
for (let seed=0;seed<count;seed++) playOut(seed+10000,'normal',stats,true);
console.log(JSON.stringify({...stats,humanGames:count},null,2));
