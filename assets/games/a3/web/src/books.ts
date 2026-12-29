import type { HandType } from '@a3/core';
import type { Tongue } from './store.ts';

/** 角色台词的目录：谁用哪种话录了哪些句子，该放哪一套。 */

export type Line =
  | HandType
  | 'beat' | 'pass' | 'two' | 'one' | 'declare' | 'spade3' | 'spadeA' | 'solo'
  | 'first' | 'win' | 'lose' | 'triumph' | 'flop' | 'quick';
/** 一句话，和它在文件里从哪到哪。 */
export interface Entry { text: string; opus: [from: number, to: number]; mp3: [from: number, to: number] }

/** 说哪句、第几种说法、写出来的字、Opus 多长、MP3 多长。 */
export type Rows = [Line, number, string, number, number][];
/** 和别的角色共用一套：用哪一套，报牌说里面的第几句。 */
export type Loan = [pack: string, declare: number];

/** 一个角色用一种话录的全部句子。single、pair、triple 按点数排，别的是几种说法。文件里一句挨着一句，长度加起来就知道每句在哪。 */
export interface Book { tongue: Tongue; avatar: string; /** 声音在哪个文件里 */ pack: string; lines: Partial<Record<Line, Entry[]>> }
export function read(tongue: Tongue, list: Record<string, Rows | Loan>): Book[] {
  const lent = (rows: Rows | Loan): rows is Loan => typeof rows[0] === 'string';
  const packs = Object.entries(list).flatMap(([avatar, rows]): Book[] => {
    if (lent(rows)) return [];
    const lines: Book['lines'] = {};
    let [opus, mp3] = [0, 0];
    for (const [line, which, text, small, big] of rows) (lines[line] ??= [])[which] = { text, opus: [opus, (opus += small)], mp3: [mp3, (mp3 += big)] };
    return [{ tongue, avatar, pack: avatar, lines }];
  });
  const loans = Object.entries(list).flatMap(([avatar, rows]): Book[] => {
    if (!lent(rows)) return [];
    const { pack, lines } = packs.find((book) => book.pack === rows[0])!;
    return [{ tongue, avatar, pack, lines: { ...lines, declare: [lines.declare![rows[1]]!] } }];
  });
  return [...packs, ...loans];
}

/** 这个角色该用哪一套：选了的那种优先，没有就用录了的那种。 */
export function bookOf(books: readonly Book[], avatar: string, tongue: Tongue): Book | undefined {
  const own = books.filter((book) => book.avatar === avatar);
  return own.find((book) => book.tongue === tongue) ?? own[0];
}
