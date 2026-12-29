import { rankOf } from './cards.js';
import { canPass, viewGame, SEATS } from './game.js';
import { detectHand } from './hands.js';
import { rankPlays, tidyHand } from './hint.js';
import { greedy, ultra } from './engines/index.js';
import { winningMoves } from './engines/endgame.js';

function confident(view) {
  if (!view.canDeclare) return false;
  const power = view.cards.filter(card => rankOf(card) >= 10).length;
  if (power < 4) return false;
  const groups = tidyHand(view.cards, view.rules.range);
  return groups.length <= 4 || (groups.length === 5 && power >= 5);
}

function normal(view, mayPass) {
  if (confident(view)) return {type:'declare'};
  const options = rankPlays(view);
  if (!options.length) return {type:'pass'};
  const first = options[0].hand;
  const play = hand => ({type:'play',cards:hand.cards});
  if (first.cards.length === view.cards.length) return play(first);

  // With two seats left, every unseen card can be inferred from the public table.
  const active = SEATS.filter(s => view.counts[s] > 0);
  if (active.length === 2) {
    const known = new Set([...view.played,...view.cards]);
    const theirs = Array.from({length:52},(_,i) => i).filter(card => !known.has(card));
    const table = view.last && {
      hand: detectHand(view.last.cards),
      ownerOut: view.counts[view.last.seat] === 0 && view.passes === 0,
    };
    const moves = options.map(o => o.hand);
    if (mayPass) moves.push(null);
    const winners = new Set(winningMoves(moves,view.cards,theirs,table,view.rules.range,8000));
    if (winners.size) {
      const best = moves.find(move => winners.has(move));
      return best ? play(best) : {type:'pass'};
    }
  }
  if (mayPass && view.last) {
    const mine = view.teams[view.seat];
    const teammate = mine !== 'solo' && view.teams[view.last.seat] === mine;
    if (teammate || options[0].score < -0.4) return {type:'pass'};
  }
  return play(first);
}

export function choose(game, seat, difficulty) {
  // The original open-hand opponent is opt-in. Never use it for human autoplay.
  if (difficulty === 'expert' && seat !== 0) return ultra(game,seat);
  const mine = viewGame(game,seat);
  return difficulty === 'easy' ? greedy(mine) : normal(mine,canPass(game,seat));
}
