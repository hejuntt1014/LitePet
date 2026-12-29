/** Embedded layers, portraits and table decorations for the six A3 players. */
import figure_deepseek from './art/characters/deepseek.svg?url';
import figure_claude from './art/characters/claude.svg?url';
import figure_gpt from './art/characters/gpt.svg?url';
import figure_gemini from './art/characters/gemini.svg?url';
import figure_grok from './art/characters/grok.svg?url';
import figure_doubao from './art/characters/doubao.svg?url';

import portrait_deepseek from './art/characters/deepseek.webp?url';
import portrait_claude from './art/characters/claude.webp?url';
import portrait_gpt from './art/characters/gpt.webp?url';
import portrait_gemini from './art/characters/gemini.webp?url';
import portrait_grok from './art/characters/grok.webp?url';
import portrait_doubao from './art/characters/doubao.webp?url';

import icon_book from './art/icons/book.svg?url';
import icon_cards from './art/icons/cards.svg?url';
import icon_coin from './art/icons/coin.svg?url';
import icon_coins from './art/icons/coins.svg?url';
import icon_crown from './art/icons/crown.svg?url';
import icon_gift from './art/icons/gift.svg?url';
import icon_house from './art/icons/house.svg?url';
import icon_key from './art/icons/key.svg?url';
import icon_replay from './art/icons/replay.svg?url';
import icon_trophy from './art/icons/trophy.svg?url';

export { default as ISLAND } from './art/props.svg?url';

export const FIGURES: Record<string, string> = {
  deepseek: figure_deepseek,
  claude: figure_claude,
  gpt: figure_gpt,
  gemini: figure_gemini,
  grok: figure_grok,
  doubao: figure_doubao,
};

export const PORTRAITS: Record<string, string> = {
  deepseek: portrait_deepseek,
  claude: portrait_claude,
  gpt: portrait_gpt,
  gemini: portrait_gemini,
  grok: portrait_grok,
  doubao: portrait_doubao,
};

export const ICONS: Record<string, string> = {
  book: icon_book,
  cards: icon_cards,
  coin: icon_coin,
  coins: icon_coins,
  crown: icon_crown,
  gift: icon_gift,
  house: icon_house,
  key: icon_key,
  replay: icon_replay,
  trophy: icon_trophy,
};
