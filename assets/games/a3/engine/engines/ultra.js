// A3 · packages/core/src/engines/ultra.ts
const toCode = (card) => (card & 3) << 4 | ((card >> 2) + 2) % 13 + 1;
const toCard = (code) => ((code & 15) - 1 + 11) % 13 * 4 + (code >> 4);
const minRunStart = 4;
let maxRunStart = 10;
const logic = {
  /** 牌型编号，用于 switch/case 分发 */
  cardType: {
    自己出牌: 0,
    单张: 1,
    对子: 2,
    三张: 3,
    顺子: 4,
    同花: 5,
    三带二: 6,
    四带一: 7,
    同花顺: 8
  },
  /** 特殊牌的 hex 编码 */
  cardCode: {
    方片A: 13,
    方片2: 1,
    方片3: 2,
    方片4: 3,
    方片5: 4,
    方片J: 10,
    黑桃A: 61,
    黑桃3: 50
  },
  /** 逻辑值常量: L4=4(最小) ... LA=14(A) ... L3=16(最大) */
  cardLogic: {
    L4: 4,
    L5: 5,
    L6: 6,
    L7: 7,
    L8: 8,
    L9: 9,
    L10: 10,
    LJ: 11,
    LQ: 12,
    LK: 13,
    LA: 14,
    L2: 15,
    L3: 16
  },
  maxScore: 10,
  getCardString(cards) {
    const cardsStr = [];
    cards.forEach((element) => {
      let str = "";
      switch (this.getColorValue(element)) {
        case 0:
          str += "方块";
          break;
        case 1:
          str += "梅花";
          break;
        case 2:
          str += "红桃";
          break;
        case 3:
          str += "黑桃";
          break;
        default:
          str += "错误牌值:" + element;
          break;
      }
      switch (this.getCardValue(element)) {
        case 1:
          str += "A";
          break;
        case 11:
          str += "J";
          break;
        case 12:
          str += "Q";
          break;
        case 13:
          str += "K";
          break;
        default:
          str += this.getCardValue(element);
          break;
      }
      cardsStr.push(str);
    });
    return cardsStr;
  },
  /** 将牌数组转为 { code: true } 的哈希表，用于 O(1) 查找某张牌是否存在 */
  getAllCardObject(cards) {
    const obj = {};
    cards.forEach((element) => {
      obj[element] = true;
    });
    return obj;
  },
  /**
   * 检查 card 是否是全场最大的牌（没有其他任何人能压过）
   * 遍历所有其他人的手牌，看是否存在同类型且更大的牌
   */
  checkCardIsBigger(card, allCard) {
    if (card.length == 0) return false;
    if (card.length < 5) {
      for (let i = 0; i < allCard.length; i++) {
        if (allCard[i] == null || allCard[i].length == 0) continue;
        const otherLogicArray = this.getLogicArray(allCard[i]);
        for (let ii = this.getLogicValue(card[0]); ii < otherLogicArray.length; ii++) {
          if (ii > this.getLogicValue(card[0])) {
            if (otherLogicArray[ii] >= card.length) return false;
            continue;
          }
          if (otherLogicArray[ii] >= card.length && ii == this.getLogicValue(card[0])) {
            const otherCardObj = this.getAllCardObject(allCard[i]);
            for (let checkColor = this.getColorValue(card[card.length - 1]); checkColor < 4; checkColor++) {
              const checkCode = this.getCardCode(checkColor, ii);
              if (otherCardObj[checkCode]) return false;
            }
          }
        }
      }
    }
    return true;
  },
  /** 获取牌面数值: A→1, 2→2, 3→3, 4→4, ..., K→13 */
  getCardValue(card) {
    let value = card & 15;
    if (value == 13) value = 0;
    value = value + 1;
    return value;
  },
  /**
   * 获取逻辑排序值（决定牌的大小顺序）
   * 4=4, 5=5, ..., K=13, A=14, 2=15, 3=16
   * 值越大牌越大，3是最大的
   */
  getLogicValue(card) {
    if (card == 0) return 0;
    let value = this.getCardValue(card);
    if (value <= 3) value += 13;
    return value;
  },
  /** 根据花色索引和逻辑值反推牌的 hex 编码 */
  getCardCode(color, logicValue) {
    if (logicValue > 14) logicValue -= 13;
    logicValue -= 1;
    return 16 * color + logicValue;
  },
  /** 获取花色索引: 方块=0, 梅花=1, 红桃=2, 黑桃=3 */
  getColorValue(card) {
    return (card & 240) / 16;
  },
  /**
   * 生成逻辑值频率数组
   * logicArray[v] = 手中逻辑值为v的牌的数量
   * 例如: 手持两个K → logicArray[13] = 2
   */
  getLogicArray(cards) {
    const data = new Array(this.getLogicValue(2) + 1);
    for (let i = 0; i < this.getLogicValue(2) + 1; i++) data[i] = 0;
    cards.forEach((element) => {
      const lv = this.getLogicValue(element);
      data[lv]++;
    });
    return data;
  },
  /** 生成花色频率数组: colorArray[花色索引] = 该花色的牌数 */
  getColorArray(cards) {
    const data = new Array(4);
    for (let i = 0; i < 4; i++) data[i] = 0;
    cards.forEach((element) => {
      const color = this.getColorValue(element);
      data[color]++;
    });
    return data;
  },
  /** 从 cards 中取出 count 张逻辑值为 outLogicVal 的牌（会修改原数组！） */
  outLogicCard(cards, outLogicVal, count) {
    count = !count ? 1 : count;
    let outCount = 0;
    const outCards = [];
    for (let i = 0; i < cards.length; i++) {
      if (this.getLogicValue(cards[i]) == outLogicVal) {
        outCards.push(cards[i]);
        cards.splice(i, 1);
        outCount++;
        i--;
        if (outCount >= count) break;
        continue;
      }
    }
    return outCards;
  },
  /** 从 cards 中取出 count 张花色为 outColor 的牌（会修改原数组！） */
  outColorCard(cards, outColor, count) {
    count = !count ? 1 : count;
    let outCount = 0;
    const outCards = [];
    for (let i = 0; i < cards.length; i++) {
      if (this.getColorValue(cards[i]) == outColor) {
        outCards.push(cards[i]);
        cards.splice(i, 1);
        outCount++;
        i--;
        if (outCount >= count) break;
        continue;
      }
    }
    return outCards;
  },
  /** 从 cards 中取出编码为 cardCodeValue 的那张牌（会修改原数组！） */
  outCodeCard(cards, cardCodeValue) {
    for (let i = 0; i < cards.length; i++) {
      if (cards[i] == cardCodeValue) {
        const card = cards[i];
        cards.splice(i, 1);
        return [card];
      }
    }
    return [];
  },
  /** 从 cards 中批量移除 cardCodeArray 里所有牌（会修改原数组！） */
  outCodeCardArray(cards, cardCodeArray) {
    for (let index = 0; index < cardCodeArray.length; index++) {
      const cardCodeValue = cardCodeArray[index];
      for (let i = 0; i < cards.length; i++) {
        if (cards[i] == cardCodeValue) {
          cards.splice(i, 1);
          break;
        }
      }
    }
  },
  /**
   * 查找所有出现 checkCount 次的逻辑值
   * 例如 checkCount=2 → 找所有对子; checkCount=4 → 找所有四条
   * include23: 是否包含2和3（大牌通常不参与拆分）
   */
  checkSameCard(card, checkCount, logicArray, include23) {
    if (!logicArray) logicArray = this.getLogicArray(card);
    const data = [];
    for (let i = 0; i < logicArray.length; i++) {
      if (!include23 && (i == this.getLogicValue(this.cardCode.方片2) || i == this.getLogicValue(this.cardCode.方片3))) continue;
      if (logicArray[i] == checkCount) data.push(i);
    }
    return data;
  },
  /**
   * 从小到大查找能压过 lastOutCard 的牌
   * @param minLogic 最小逻辑值限制
   * @param maxLogic 最大逻辑值限制
   * @param brokenPair 是否允许拆对子/三条来出牌
   * @param iAFirst 是否优先出黑桃A
   */
  outLookingCard(cards, pack0LogicArray, minLogic, maxLogic, lastOutCard, brokenPair, iAFirst) {
    if (!pack0LogicArray) pack0LogicArray = this.getLogicArray(cards);
    if (!minLogic) minLogic = -1;
    if (!maxLogic) maxLogic = pack0LogicArray.length;
    minLogic = this.getLogicValue(lastOutCard[0]) > minLogic ? this.getLogicValue(lastOutCard[0]) : minLogic;
    const lastOutLength = lastOutCard.length;
    for (let i = minLogic; i < maxLogic; i++) {
      if (pack0LogicArray[i] < lastOutLength) continue;
      if (!brokenPair && pack0LogicArray[i] != lastOutLength) continue;
      if (i > this.getLogicValue(lastOutCard[0])) {
        if (iAFirst && i == this.cardLogic.LA && lastOutLength == 1) {
          if (this.getAllCardObject(cards)[this.cardCode.黑桃A]) return [this.cardCode.黑桃A];
        }
        return this.outLogicCard(cards, i, lastOutLength);
      }
      const cardObj = this.getAllCardObject(cards);
      const lastMaxColor = this.getColorValue(lastOutCard[lastOutCard.length - 1]);
      for (let color = lastMaxColor + 1; color < 4; color++) {
        if (i == this.cardLogic.LA && lastOutLength == 1) {
          if (this.getAllCardObject(cards)[this.cardCode.黑桃A]) return [this.cardCode.黑桃A];
        }
        const nextColorCard = 16 * color + lastOutCard[0] % 16;
        if (cardObj[nextColorCard]) {
          const outCard = this.outCodeCard(cards, nextColorCard);
          if (outCard.length < lastOutLength) {
            outCard.push(...this.outLogicCard(cards, i, lastOutLength - 1));
          }
          return outCard;
        }
      }
      continue;
    }
    return [];
  },
  /** 从大到小查找能压过 lastOutCard 的牌（优先出大牌版本） */
  outLookingCardDESC(cards, pack0LogicArray, minLogic, maxLogic, lastOutCard, brokenPair, iAFirst) {
    if (!pack0LogicArray) pack0LogicArray = this.getLogicArray(cards);
    if (!minLogic) minLogic = -1;
    if (!maxLogic) maxLogic = pack0LogicArray.length;
    minLogic = this.getLogicValue(lastOutCard[0]) > minLogic ? this.getLogicValue(lastOutCard[0]) : minLogic;
    const lastOutLength = lastOutCard.length;
    for (let i = maxLogic - 1; i >= minLogic; i--) {
      if (pack0LogicArray[i] < lastOutLength) continue;
      if (!brokenPair && pack0LogicArray[i] != lastOutLength) continue;
      if (i > this.getLogicValue(lastOutCard[0])) {
        if (iAFirst && i == this.cardLogic.LA && lastOutLength == 1) {
          if (this.getAllCardObject(cards)[this.cardCode.黑桃A]) return [this.cardCode.黑桃A];
        }
        return this.outLogicCard(cards, i, lastOutLength);
      }
      const cardObj = this.getAllCardObject(cards);
      const lastMaxColor = this.getColorValue(lastOutCard[lastOutCard.length - 1]);
      for (let color = lastMaxColor + 1; color < 4; color++) {
        if (i == this.cardLogic.LA && lastOutLength == 1) {
          if (this.getAllCardObject(cards)[this.cardCode.黑桃A]) return [this.cardCode.黑桃A];
        }
        const nextColorCard = 16 * color + lastOutCard[0] % 16;
        if (cardObj[nextColorCard]) {
          const outCard = this.outCodeCard(cards, nextColorCard);
          if (outCard.length < lastOutLength) {
            outCard.push(...this.outLogicCard(cards, i, lastOutLength - 1));
          }
          return outCard;
        }
      }
      continue;
    }
    return [];
  },
  /**
   * 计算散牌的"手数"（需要几手才能出完 pack[0] 里的散牌）
   * 同时找出最大的一手牌，判断它是否全场最大
   */
  getHandCardCount(packCard, pack0LogicArray, _checkNum, allCard, selfStation) {
    const result = {
      handCount: 0,
      handCards: [],
      mybestCard: [],
      bestCardIsBigger: false
    };
    const tmpPack0 = packCard[0].card.concat();
    for (let i = 0; i < pack0LogicArray.length; i++) {
      if (pack0LogicArray[i] != 0) {
        const num = pack0LogicArray[i] == 4 ? 3 : pack0LogicArray[i];
        const cards = this.outLogicCard(tmpPack0, i, num);
        if (pack0LogicArray[i] == 4) {
          result.handCards.push(this.outLogicCard(tmpPack0, i, 1));
        }
        result.handCards.push(cards);
        result.mybestCard = cards;
      }
    }
    result.handCount = result.handCards.length + packCard.length - 1;
    if (result.handCards.length > 0) {
      const tmpAllCard = allCard.concat();
      tmpAllCard[selfStation] = [];
      result.bestCardIsBigger = this.checkCardIsBigger(result.mybestCard, tmpAllCard);
    }
    return result;
  },
  /**
   * 判断是否应该为了压单张而出牌
   * 统计比 singleCard 小的单张数量，如果 < 2 则不该浪费大牌去压
   */
  runOutForSingle(cardObj, cardLogicArray, singleCard) {
    let smallCard = 0;
    for (let i = 0; i < cardLogicArray.length; i++) {
      if (cardLogicArray[i] != 1) continue;
      if (i < this.getLogicValue(singleCard)) smallCard++;
      if (i == this.getLogicValue(singleCard)) {
        let checkCard = singleCard - 16;
        while (checkCard > 0) {
          if (cardObj[checkCard]) {
            smallCard++;
            break;
          }
          checkCard -= 16;
        }
      }
    }
    return smallCard < 2;
  },
  /**
   * 计算同花/顺子组合的评分
   * 分数越高 → 使用的牌越"不值钱"，越适合组成5张组合
   * 小单张被消耗加分，大牌被消耗扣分
   */
  getColorOrRunScore(cards, packCards) {
    const allCardLogicArray = this.getLogicArray(cards);
    const flatPack = Array.isArray(packCards[0]) ? packCards.flat() : packCards;
    const allPackLogicArray = this.getLogicArray(flatPack);
    let score = 0;
    for (let i = 0; i < allPackLogicArray.length; i++) {
      if (allPackLogicArray[i] == 0) continue;
      if (i <= this.cardLogic.L10) {
        if (allCardLogicArray[i] == 1) score += 3;
        continue;
      }
      if (i <= this.cardLogic.LK) {
        if (allCardLogicArray[i] == 1) score += 2;
        if (allCardLogicArray[i] == 2) score += 1;
        continue;
      }
      if (i <= this.cardLogic.L2) {
        score -= 1;
        continue;
      }
      if (i == this.cardLogic.L3) {
        score -= 2;
        continue;
      }
    }
    return score;
  },
  /** 检查是否可以组成顺子，返回得分最高的顺子的逻辑值数组(长度5)或空数组 */
  checkRun(cards, logicArray) {
    if (cards.length < 5) return [];
    if (!logicArray) logicArray = this.getLogicArray(cards);
    let maxScore = -100;
    let maxScoreRun = [];
    for (let i = minRunStart; i <= maxRunStart; i++) {
      let faild = false;
      const run = [];
      for (let ii = i; ii < i + 5; ii++) {
        if (logicArray[ii] == 0) {
          i = ii;
          faild = true;
          break;
        }
        run.push(ii);
      }
      if (!faild) {
        const tempCard = cards.concat();
        const tempRunCard = [];
        run.forEach((element) => {
          tempRunCard.push(this.outLogicCard(tempCard, element, 1));
        });
        const score = this.getColorOrRunScore(cards, tempRunCard);
        if (score > maxScore) {
          maxScore = score;
          maxScoreRun = run.concat();
        }
      }
    }
    return maxScoreRun;
  },
  /**
   * 比较两手牌大小（仅用于单张和对子）
   * 先比逻辑值，相同则比花色
   */
  compareCard(card0, card1) {
    if (card0.length != card1.length) return false;
    if (card0.length <= 2) {
      if (this.getLogicValue(card0[0]) != this.getLogicValue(card1[0])) {
        return this.getLogicValue(card0[0]) > this.getLogicValue(card1[0]);
      }
      if (card0.length == 1) {
        return this.getColorValue(card0[0]) > this.getColorValue(card1[0]);
      } else {
        return Math.max(this.getColorValue(card0[0]), this.getColorValue(card0[1])) > Math.max(this.getColorValue(card1[0]), this.getColorValue(card1[1]));
      }
    }
    return false;
  }
};
const pack = {
  /**
   * 核心拆牌函数
   * 输入: 一组牌(hex编码数组)
   * 输出: PackedCard数组, [0]=散牌, [1..n]=各种5张组合
   * 拆牌按优先级依次尝试: 四带一×2→四带一+同花/顺→三带二+同花/顺→
   * 同花×2→三带二×2→顺子+同花→顺子×2→同花顺→单组同花/顺→四条→三条
   * 最后为四条补单张、三条补对子组成三带二
   */
  packCard(cards) {
    const packed = [];
    let index = 0;
    packed[index] = { type: logic.cardType.单张, card: [] };
    packed[index].card = cards.concat();
    index++;
    let lessCardObj = {};
    let logicArray = [];
    let colors = [];
    let colorValue = [0, 0, 0, 0];
    let fourNum = [];
    let threeNum = [];
    const checkCardInfo = (checkCard) => {
      lessCardObj = logic.getAllCardObject(checkCard);
      logicArray = logic.getLogicArray(checkCard);
      colors = [];
      colorValue = logic.getColorArray(checkCard);
      for (let i = colorValue.length - 1; i >= 0; i--) {
        if (colorValue[i] >= 5) colors.push(i);
      }
      fourNum = logic.checkSameCard(checkCard, 4, logicArray);
      threeNum = logic.checkSameCard(checkCard, 3, logicArray);
    };
    checkCardInfo(packed[0].card);
    if (packed[0].card.length >= 10) {
      if (fourNum.length == 2) {
        for (let ii = 0; ii < fourNum.length; ii++) {
          packed[index] = { type: logic.cardType.四带一, card: [] };
          packed[index].card = logic.outLogicCard(packed[0].card, fourNum[ii], 4);
          index++;
        }
        checkCardInfo(packed[0].card);
      }
    }
    let tempPacked = this.packFourOrThreeWithColorOrRun(4, packed[0].card, fourNum, colors);
    if (tempPacked.length != 0) {
      packed[index++] = tempPacked[0];
      packed[index++] = tempPacked[1];
      checkCardInfo(packed[0].card);
    }
    tempPacked = this.packFourOrThreeWithColorOrRun(3, packed[0].card, threeNum, colors);
    if (tempPacked.length != 0) {
      packed[index++] = tempPacked[0];
      packed[index++] = tempPacked[1];
      checkCardInfo(packed[0].card);
    }
    if (packed[0].card.length >= 10 && colors.length == 2) {
      for (let i = 0; i < colors.length; i++) {
        packed[index] = { type: logic.cardType.同花, card: [] };
        packed[index].card = logic.outColorCard(packed[0].card, colors[i], 5);
        index++;
      }
      checkCardInfo(packed[0].card);
    }
    if (packed[0].card.length >= 6) {
      if (threeNum.length == 2) {
        for (let ii = 0; ii < threeNum.length; ii++) {
          packed[index] = { type: logic.cardType.三张, card: [] };
          packed[index].card = logic.outLogicCard(packed[0].card, threeNum[ii], 3);
          index++;
        }
        checkCardInfo(packed[0].card);
      }
    }
    if (packed[0].card.length >= 10 && colors.length == 1) {
      const sameColor = colors[0];
      const lessColor = colorValue[sameColor] - 5;
      for (let i = minRunStart; packed[0].card.length >= 5 && i <= maxRunStart; i++) {
        let faild = false;
        let useColorCount = 0;
        const runUseCard = [];
        for (let ii = i; ii < i + 5; ii++) {
          if (logicArray[ii] == 0) {
            i = ii;
            faild = true;
            break;
          }
          let useColor = false;
          let useCard = 0;
          for (let checkColor = sameColor; checkColor < sameColor + 4; checkColor++) {
            const checkCard = logic.getCardCode(checkColor % 4, ii);
            if (lessCardObj[checkCard]) {
              useCard = checkCard;
              useColor = checkColor == sameColor;
            }
          }
          runUseCard.push(useCard);
          if (useColor) {
            useColorCount++;
            if (useColorCount > lessColor) {
              faild = true;
              break;
            }
          }
        }
        if (!faild) {
          packed[index] = { type: logic.cardType.顺子, card: [] };
          for (let ii = 0; ii < runUseCard.length; ii++) {
            packed[index].card.push(...logic.outCodeCard(packed[0].card, runUseCard[ii]));
          }
          logicArray = logic.getLogicArray(packed[0].card);
          index++;
          packed[index] = { type: logic.cardType.同花, card: [] };
          packed[index].card = logic.outColorCard(packed[0].card, sameColor, 5);
          index++;
          checkCardInfo(packed[0].card);
        }
      }
    }
    if (packed[0].card.length >= 10) {
      const tempCard = packed[0].card.concat();
      let tempLA = logic.getLogicArray(tempCard);
      const run1 = logic.checkRun(tempCard, tempLA);
      if (run1.length == 5) {
        for (let ii = 0; ii < run1.length; ii++) logic.outLogicCard(tempCard, run1[ii]);
        tempLA = logic.getLogicArray(tempCard);
        const run2 = logic.checkRun(tempCard, tempLA);
        if (run2.length == 5) {
          packed[index] = { type: logic.cardType.顺子, card: [] };
          for (let ii = 0; ii < run1.length; ii++) packed[index].card.push(...logic.outLogicCard(packed[0].card, run1[ii]));
          index++;
          packed[index] = { type: logic.cardType.顺子, card: [] };
          for (let ii = 0; ii < run2.length; ii++) packed[index].card.push(...logic.outLogicCard(packed[0].card, run2[ii]));
          index++;
          checkCardInfo(packed[0].card);
        }
      }
    }
    for (let value = minRunStart; value <= maxRunStart; value++) {
      if (packed[0].card.length < 5) break;
      for (let color = 0; color < 4; color++) {
        if (packed[0].card.length < 5) break;
        let faild = false;
        for (let ii = 0; ii < 5; ii++) {
          if (!lessCardObj[logic.getCardCode(color, value + ii)]) {
            faild = true;
            break;
          }
        }
        if (!faild) {
          packed[index] = { type: logic.cardType.同花顺, card: [] };
          for (let ii = 0; ii < 5; ii++) {
            packed[index].card.push(...logic.outCodeCard(packed[0].card, logic.getCardCode(color, value + ii)));
          }
          index++;
          checkCardInfo(packed[0].card);
        }
      }
    }
    {
      let colorMaxScore = 0;
      let colorCards = [];
      let runMaxScore = 0;
      let runCards = [];
      if (colors.length > 0) {
        const color = colors[0];
        colorCards = this.getColorCard(color, logicArray, lessCardObj, 1, 5, null, logic.cardLogic.L10);
        colorCards.push(...this.getColorCard(color, logicArray, lessCardObj, 1, 5 - colorCards.length, logic.cardLogic.L10, logic.cardLogic.LA));
        colorCards.push(...this.getColorCard(color, logicArray, lessCardObj, 2, 5 - colorCards.length, null, logic.cardLogic.LA));
        colorCards.push(...this.getColorCard(color, logicArray, lessCardObj, 3, 5 - colorCards.length, null, logic.cardLogic.LA));
        colorCards.push(...this.getColorCard(color, logicArray, lessCardObj, null, 5 - colorCards.length, logic.cardLogic.LA, logic.cardLogic.L3));
        colorCards.push(...this.getColorCard(color, logicArray, lessCardObj, null, 5 - colorCards.length, logic.cardLogic.L3, null));
        if (colorCards.length < 5) {
          colorCards = [];
        } else {
          colorMaxScore = logic.getColorOrRunScore(packed[0].card, colorCards);
        }
      }
      const runLogic = logic.checkRun(packed[0].card, logicArray);
      if (runLogic.length == 5) {
        const tmpCard = packed[0].card.concat();
        for (let ii = 0; ii < runLogic.length; ii++) {
          runCards.push(...logic.outLogicCard(tmpCard, runLogic[ii]));
        }
        runMaxScore = logic.getColorOrRunScore(packed[0].card, runCards);
      }
      if (runMaxScore > colorMaxScore && runMaxScore >= 5) {
        packed[index] = { type: logic.cardType.顺子, card: runCards };
        index++;
        logic.outCodeCardArray(packed[0].card, runCards);
        checkCardInfo(packed[0].card);
      }
      if (colorMaxScore > runMaxScore && colorMaxScore >= 5) {
        packed[index] = { type: logic.cardType.同花, card: colorCards };
        index++;
        logic.outCodeCardArray(packed[0].card, colorCards);
        checkCardInfo(packed[0].card);
      }
    }
    if (fourNum.length > 0) {
      if (packed[0].card.length >= 5) {
        packed[index] = { type: logic.cardType.四带一, card: [] };
        packed[index].card = logic.outLogicCard(packed[0].card, fourNum[0], 4);
        index++;
      } else {
        packed[index] = { type: logic.cardType.三张, card: [] };
        packed[index].card = logic.outLogicCard(packed[0].card, fourNum[0], 3);
        index++;
      }
      checkCardInfo(packed[0].card);
    }
    if (threeNum.length > 0) {
      packed[index] = { type: logic.cardType.三张, card: [] };
      packed[index].card = logic.outLogicCard(packed[0].card, threeNum[0], 3);
      index++;
      checkCardInfo(packed[0].card);
    }
    let haveP4 = false;
    packed.forEach((element) => {
      if (element.type == logic.cardType.四带一 && element.card.length == 4) {
        haveP4 = false;
        for (let i = 0; i < logicArray.length; i++) {
          if (logicArray[i] == 1) {
            if (i == logic.cardLogic.L4 && lessCardObj[logic.cardCode.方片4]) {
              haveP4 = true;
              continue;
            }
            if (haveP4 && i >= logic.cardLogic.L2) {
              element.card.push(...logic.outCodeCard(packed[0].card, logic.cardCode.方片4));
              checkCardInfo(packed[0].card);
              break;
            }
            element.card.push(...logic.outLogicCard(packed[0].card, i, 1));
            checkCardInfo(packed[0].card);
            break;
          }
        }
        if (element.card.length == 4 && haveP4) {
          element.card.push(...logic.outLogicCard(packed[0].card, 4, 1));
          checkCardInfo(packed[0].card);
        }
        if (element.card.length == 4) {
          for (let i = 0; i < logicArray.length; i++) {
            if (logicArray[i] > 1) {
              element.card.push(...logic.outLogicCard(packed[0].card, i, 1));
              checkCardInfo(packed[0].card);
              break;
            }
          }
        }
      }
      if (element.type == logic.cardType.三张 && element.card.length == 3) {
        for (let i = 0; i < logic.cardLogic.L2; i++) {
          if (logicArray[i] >= 2) {
            if (i == logic.cardLogic.L4 && lessCardObj[logic.cardCode.方片4]) {
              continue;
            }
            if (haveP4 && i >= logic.cardLogic.LA) {
              element.card.push(...logic.outLogicCard(packed[0].card, 4, 2));
              checkCardInfo(packed[0].card);
              break;
            }
            element.type = logic.cardType.三带二;
            element.card.push(...logic.outLogicCard(packed[0].card, i, 2));
            checkCardInfo(packed[0].card);
            break;
          }
        }
      }
    });
    let threeCount = 0;
    let lastIndex = -1;
    for (let i = 1; i < packed.length; i++) {
      const element = packed[i];
      if (element.type == logic.cardType.三张) {
        threeCount++;
        if (threeCount == 2) {
          const pair = logic.outLogicCard(packed[i].card, logic.getLogicValue(packed[i].card[0]), 2);
          const single = logic.outLogicCard(packed[i].card, logic.getLogicValue(packed[i].card[0]), 1);
          packed.splice(i, 1);
          packed[lastIndex].type = logic.cardType.三带二;
          packed[lastIndex].card.push(...pair);
          packed[0].card.push(...single);
          break;
        }
        lastIndex = i;
      }
    }
    packed.forEach((ele) => {
      if (ele.type == logic.cardType.顺子) {
        const oldCard = ele.card[ele.card.length - 1];
        if (logicArray[logic.getLogicValue(oldCard)] > 0) {
          for (let i = 3; i > logic.getColorValue(oldCard); i--) {
            const cardCode = logic.getCardCode(i, logic.getLogicValue(oldCard));
            if (lessCardObj[cardCode]) {
              logic.outCodeCard(packed[0].card, cardCode);
              ele.card[ele.card.length - 1] = cardCode;
              packed[0].card.push(oldCard);
              break;
            }
          }
        }
      }
    });
    return packed.sort(this.comparePack);
  },
  /** 比较两个组合的大小（用于排序和判断能否压过） */
  comparePack(pack1, pack2) {
    const compType = pack1.type - pack2.type;
    const cardType = pack1.type;
    if (compType == 0) {
      if (cardType == logic.cardType.三带二 || cardType == logic.cardType.四带一) {
        const mainCount = cardType == logic.cardType.三带二 ? 3 : 4;
        const getMainValue = (cards) => {
          const freq = new Map();
          for (const c of cards) {
            const v = logic.getLogicValue(c);
            freq.set(v, (freq.get(v) ?? 0) + 1);
          }
          for (const [v, cnt] of freq) {
            if (cnt >= mainCount) return v;
          }
          return logic.getLogicValue(cards[0]);
        };
        return getMainValue(pack1.card) - getMainValue(pack2.card);
      }
      pack1.card.sort((a, b) => logic.getLogicValue(a) * 16 + logic.getColorValue(a) - (logic.getLogicValue(b) * 16 + logic.getColorValue(b)));
      pack2.card.sort((a, b) => logic.getLogicValue(a) * 16 + logic.getColorValue(a) - (logic.getLogicValue(b) * 16 + logic.getColorValue(b)));
      const pack1BigCard = pack1.card[pack1.card.length - 1];
      const pack2BigCard = pack2.card[pack2.card.length - 1];
      if (cardType != logic.cardType.同花 && cardType != logic.cardType.同花顺) {
        if (cardType == logic.cardType.顺子) {
          if (logic.getLogicValue(pack1BigCard) == logic.getLogicValue(pack2BigCard)) {
            return logic.getColorValue(pack1BigCard) - logic.getColorValue(pack2BigCard);
          }
        }
        return logic.getLogicValue(pack1.card[pack1.card.length - 1]) - logic.getLogicValue(pack2.card[pack2.card.length - 1]);
      }
      const color1 = logic.getColorValue(pack1.card[0]);
      const color2 = logic.getColorValue(pack2.card[0]);
      if (color1 !== color2) return color1 - color2;
      return logic.getLogicValue(pack1BigCard) - logic.getLogicValue(pack2BigCard);
    }
    return compType;
  },
  /** 从指定花色中按条件选取牌（用于组同花） */
  getColorCard(color, logicArray, lessCardObj, sameNum, max, minLogicValue, maxLogicValue) {
    if (max <= 0) return [];
    if (!maxLogicValue) maxLogicValue = logicArray.length;
    if (!minLogicValue) minLogicValue = logic.cardLogic.L4;
    const colorCards = [];
    for (let i = minLogicValue; i < maxLogicValue; i++) {
      if (sameNum && logicArray[i] != sameNum) continue;
      if (lessCardObj[logic.getCardCode(color, i)]) {
        colorCards.push(logic.getCardCode(color, i));
        if (colorCards.length >= max) break;
      }
    }
    return colorCards;
  },
  /**
   * 尝试将四条/三条与同花或顺子组合拆分
   * type=4: 四带一 + 同花/顺子
   * type=3: 三带二 + 同花/顺子
   * 选择评分最高的组合方案
   */
  packFourOrThreeWithColorOrRun(type, cards, sameNum, colors) {
    if (cards.length < 5 + type || sameNum.length == 0) return [];
    const cardType = type == 3 ? logic.cardType.三张 : logic.cardType.四带一;
    let maxScore = -100;
    let maxScorePack = [];
    for (let sameIndex = 0; sameIndex < sameNum.length; sameIndex++) {
      const tempCard = cards.concat();
      const threeOrForeCard = logic.outLogicCard(tempCard, sameNum[sameIndex], type);
      if (colors.length >= 1) {
        const tempColorArray = logic.getColorArray(tempCard);
        for (let i = 0; i < tempColorArray.length; i++) {
          if (tempColorArray[i] < 5) continue;
          const checkPairCard = tempCard.concat();
          let hasPair = false;
          if (type == 3) {
            for (let idx = 0; idx < checkPairCard.length - 1; idx++) {
              if (logic.getLogicValue(checkPairCard[0]) == logic.cardLogic.L2) break;
              if (logic.getLogicValue(checkPairCard[idx]) == logic.getLogicValue(checkPairCard[idx + 1]) && logic.getColorValue(checkPairCard[idx]) != i && logic.getColorValue(checkPairCard[idx + 1]) != i) {
                hasPair = true;
              }
            }
            if (!hasPair && tempColorArray[i] > 5) {
              for (let idx = 0; idx < checkPairCard.length - 1; idx++) {
                if (logic.getLogicValue(checkPairCard[idx]) == logic.getLogicValue(checkPairCard[idx + 1])) {
                  hasPair = true;
                  logic.outCodeCard(checkPairCard, checkPairCard[idx]);
                  logic.outCodeCard(checkPairCard, checkPairCard[idx]);
                  break;
                }
              }
            }
          }
          const colorResult = logic.outColorCard(checkPairCard, i, 5);
          let score = logic.getColorOrRunScore(tempCard, colorResult);
          const PackCard = [];
          PackCard[0] = { type: cardType, card: threeOrForeCard };
          PackCard[1] = { type: logic.cardType.同花, card: colorResult };
          if (type == 3 && (hasPair || logic.outLookingCard(checkPairCard, null, null, null, [0, 0], true, false).length > 0)) {
            score += 100;
          }
          if (score > maxScore) {
            maxScorePack = PackCard;
          }
        }
      }
      const run = logic.checkRun(tempCard);
      if (run.length == 5) {
        let score = logic.getColorOrRunScore(tempCard, run);
        const checkPairCard = tempCard.concat();
        const PackCard = [];
        PackCard[0] = { type: cardType, card: threeOrForeCard };
        PackCard[1] = { type: logic.cardType.顺子, card: [] };
        for (let i = 0; i < run.length; i++) {
          PackCard[1].card.push(...logic.outLogicCard(checkPairCard, run[i]));
        }
        if (type == 3 && logic.outLookingCard(checkPairCard, null, null, null, [0, 0], true, false).length > 0) {
          score += 100;
        }
        if (score > maxScore) {
          maxScorePack = PackCard;
        }
      }
    }
    if (maxScorePack.length != 0) {
      for (let i = 0; i < maxScorePack.length; i++) {
        logic.outCodeCardArray(cards, maxScorePack[i].card);
      }
    }
    return maxScorePack;
  }
};
const partner = {
  friend: 1,
  enemy: -1,
  unknow: 0,
  /**
   * 分析所有玩家的敌友关系
   * 核心逻辑:
   * 1. 独食模式: 独食者为敌，其他所有人为友
   * 2. 已知♠A/♠3持有者: 与自己同阵营为友，否则为敌
   * 3. 未知时: 根据出牌历史和剩余牌数推断
   */
  getPartnetInfo(allCard, selfStation, lastStation, iDoubleNTPeople, i3UpGradePeople, iAUpGradePeople, lastOutCard, A3IsOut) {
    const result = {
      partnerInfo: [0, 0, 0, 0],
      early: true,
      lastIsFriend: false,
      lastIsEnemy: false,
      lastEnemyCard: null,
      lastEnemyStation: 255,
      nextIsEnemy: false,
      nextIsFriend: false,
      nextIsDoubltNT: false,
      nextCard: [],
      lessPlayer: 0,
      doubleNTIsEnemy: false,
      selfIsDoubleA3: false
    };
    let lastIsNM = false;
    if (iDoubleNTPeople == void 0) return result;
    const selfCard = allCard[selfStation];
    result.doubleNTIsEnemy = iDoubleNTPeople != 255 && iDoubleNTPeople != selfStation;
    for (let i = 0; i < allCard.length; i++) {
      if (allCard[i].length <= 2) result.early = false;
    }
    if (iDoubleNTPeople == 255) {
      if (!result.early || i3UpGradePeople != 255 || iAUpGradePeople != 255 || A3IsOut) {
        result.early = false;
        for (let station = 0; station < allCard.length; station++) {
          for (let i = 0; i < allCard[station].length; i++) {
            if (allCard[station][i] == logic.cardCode.黑桃A) iAUpGradePeople = station;
            if (allCard[station][i] == logic.cardCode.黑桃3) i3UpGradePeople = station;
          }
        }
      } else {
        for (let i = 0; i < lastOutCard.length; i++) {
          if (logic.getLogicValue(lastOutCard[i]) == logic.cardLogic.LA) {
            lastIsNM = true;
            break;
          }
        }
      }
      for (let i = 0; i < selfCard.length; i++) {
        if (selfCard[i] == logic.cardCode.黑桃A) iAUpGradePeople = selfStation;
        if (selfCard[i] == logic.cardCode.黑桃3) i3UpGradePeople = selfStation;
      }
      if (iAUpGradePeople == selfStation && i3UpGradePeople == selfStation) result.selfIsDoubleA3 = true;
    } else {
      iAUpGradePeople = 255;
      i3UpGradePeople = 255;
      const nextIdx = (selfStation + 1) % 4;
      if (nextIdx == iDoubleNTPeople) result.nextIsDoubltNT = true;
    }
    const selfIsA3 = iDoubleNTPeople == selfStation || i3UpGradePeople == selfStation || iAUpGradePeople == selfStation;
    let lessUserCount = 0;
    let less1User = 0;
    for (let i = 0; i < 4; i++) {
      if (i == selfStation) continue;
      if (allCard[i].length != 0) {
        lessUserCount++;
        less1User = i;
      }
      if (lastIsNM && i == lastStation) {
        result.partnerInfo[i] = selfIsA3 ? this.enemy : this.friend;
      }
      if (iDoubleNTPeople == i || i3UpGradePeople == i || iAUpGradePeople == i) {
        result.partnerInfo[i] = selfIsA3 ? this.friend : this.enemy;
        continue;
      }
      if ((iDoubleNTPeople != 255 || i3UpGradePeople != 255 && iAUpGradePeople != 255) && result.partnerInfo[i] == this.unknow) {
        result.partnerInfo[i] = selfIsA3 ? this.enemy : this.friend;
      }
    }
    if (lessUserCount == 1) result.partnerInfo[less1User] = this.enemy;
    for (let i = 0; i < 4; i++) {
      if (allCard[i].length > 0) result.lessPlayer++;
      if (allCard[i].length == 1 && result.partnerInfo[i] == this.unknow) {
        result.partnerInfo[i] = selfIsA3 ? this.enemy : this.friend;
      }
    }
    result.lastIsFriend = lastStation != selfStation && result.partnerInfo[lastStation] == this.friend;
    result.lastIsEnemy = lastOutCard.length > 0 && lastStation != selfStation && result.partnerInfo[lastStation] == this.enemy;
    let maybeFriendCount = 0;
    for (let i = 1; i < 4; i++) {
      const chairID = (selfStation + i) % 4;
      if (allCard[chairID].length > 0 && result.partnerInfo[chairID] != this.enemy) maybeFriendCount++;
    }
    if (maybeFriendCount >= 1) {
      for (let i = 1; i < 4; i++) {
        const chairID = (selfStation + i) % 4;
        if (allCard[chairID].length > 0) {
          result.nextIsEnemy = result.partnerInfo[chairID] == this.enemy;
          result.nextIsFriend = result.partnerInfo[chairID] == this.friend;
          result.nextCard = allCard[chairID].concat();
          break;
        }
      }
    }
    for (let i = 0; i < 4; i++) {
      if (result.partnerInfo[i] == this.unknow && allCard[i].length != 0 && i != selfStation) {
        result.lastEnemyStation = 255;
        result.lastEnemyCard = null;
        break;
      }
      if (result.partnerInfo[i] == this.enemy && result.lastEnemyCard == null && allCard[i].length != 0) {
        result.lastEnemyStation = i;
        result.lastEnemyCard = allCard[i];
        continue;
      }
      if (result.partnerInfo[i] == this.enemy && result.lastEnemyCard && allCard[i].length != 0) {
        result.lastEnemyStation = 255;
        result.lastEnemyCard = null;
        break;
      }
    }
    return result;
  }
};
const ai = {
  /**
   * 主出牌决策函数
   * 流程:
   * 1. 准备数据: 排序手牌、获取敌友信息、拆分手牌
   * 2. 特殊处理: 三条归入散牌、敌人即将走完时拆牌等
   * 3. 判断敌人/友方即将走完的情况
   * 4. 独食模式特殊处理
   * 5. 按牌型分支决策(自由出牌/单张/对子/三张/五张)
   */
  outCard(data) {
    data.lastOutCard.card = data.lastOutCard.card == null ? [] : data.lastOutCard.card;
    data.tableCardData[data.selfStation].sort((a, b) => {
      return logic.getLogicValue(a) * 16 + logic.getColorValue(a) - (logic.getLogicValue(b) * 16 + logic.getColorValue(b));
    });
    const selfStation = data.selfStation;
    const allCard = [[], [], [], []];
    for (let i = 0; i < 4; i++) {
      if (!data.tableCardData[i]) continue;
      for (let ii = 0; ii < data.tableCardData[i].length; ii++) {
        if (data.tableCardData[i][ii] != 0) allCard[i].push(data.tableCardData[i][ii]);
      }
    }
    const selfCard = allCard[selfStation];
    const lastOutCard = data.lastOutCard.card;
    const lastStation = lastOutCard.length == 0 ? selfStation : data.lastOutCard.station;
    const cardType = lastOutCard == 0 ? logic.cardType.自己出牌 : data.lastOutCard.cardType;
    const partnerInfo = partner.getPartnetInfo(
      allCard,
      selfStation,
      lastStation,
      data.iDoubleNTPeople,
      data.i3UpGradePeople,
      data.iAUpGradePeople,
      lastOutCard,
      data.A3IsOut
    );
    let packCard = pack.packCard(selfCard);
    if (packCard.length == 2 && packCard[1].type == logic.cardType.三张 && selfCard.length == 3) {
      packCard.splice(1, 1);
      packCard[0].card.push(...selfCard);
    }
    if (packCard[0].card.length == 0 && cardType != logic.cardType.自己出牌) {
      for (let i = 1; i < packCard.length; i++) {
        const ele = packCard[i];
        if (ele.type != logic.cardType.三张) continue;
        if (logic.getLogicValue(ele.card[0]) >= logic.cardLogic.LJ) {
          packCard[0].card.push(...ele.card);
          packCard.splice(i, 1);
          i--;
          continue;
        }
      }
    }
    let allEnemy = true;
    for (let i = 0; i < partnerInfo.partnerInfo.length; i++) {
      if (i == selfStation) continue;
      if (allCard[i].length == 0) continue;
      if (partnerInfo.partnerInfo[i] != partner.enemy) {
        allEnemy = false;
        break;
      }
    }
    let pack0LogicArray = logic.getLogicArray(packCard[0].card);
    if (allEnemy && lastOutCard.length > 0 && lastOutCard.length <= 2 && logic.getLogicValue(lastOutCard[0]) < logic.cardLogic.LK) {
      let hasBigger = false;
      for (let i = pack0LogicArray.length - 1; i >= 0; i--) {
        if (pack0LogicArray[i] >= lastOutCard.length) {
          hasBigger = true;
          break;
        }
      }
      if (!hasBigger) {
        if (lastOutCard.length == 1) {
          let maxIndex = 0;
          let maxLogic = 0;
          for (let i = 1; i < packCard.length; i++) {
            let tempMaxLogic = 0;
            for (let ii = 0; ii < packCard[i].card.length; ii++) {
              if (logic.getLogicValue(packCard[i].card[ii]) > tempMaxLogic) {
                tempMaxLogic = logic.getLogicValue(packCard[i].card[ii]);
              }
            }
            if (tempMaxLogic > maxLogic) {
              maxLogic = tempMaxLogic;
              maxIndex = i;
            }
          }
          if (maxIndex != 0) {
            packCard[0].card.push(...packCard[maxIndex].card);
            packCard.splice(maxIndex, 1);
          }
        }
      }
    }
    let enemyWillGo = false;
    let friendWillGo = false;
    let enemyWillGoLogic = 0;
    let firendWillGoLogic = 0;
    if (cardType == logic.cardType.单张 && selfCard.length != 1 || cardType == logic.cardType.对子 && selfCard.length != 2) {
      for (let i = 0; i < partnerInfo.partnerInfo.length; i++) {
        if (i == selfStation) continue;
        if (i == lastStation) continue;
        if (allCard[i].length == lastOutCard.length) {
          if (logic.compareCard(allCard[i], lastOutCard)) {
            if (partnerInfo.partnerInfo[i] == partner.enemy) {
              enemyWillGo = true;
              enemyWillGoLogic = logic.getLogicValue(allCard[i][0]);
              if (partnerInfo.doubleNTIsEnemy) break;
            }
            if (partnerInfo.partnerInfo[i] == partner.friend) {
              friendWillGo = true;
              firendWillGoLogic = logic.getLogicValue(allCard[i][0]);
            }
          }
        }
      }
      if (!enemyWillGo && friendWillGo) {
        const maxLogic = firendWillGoLogic > logic.cardLogic.LJ ? logic.cardLogic.LJ : firendWillGoLogic;
        const outCard = logic.outLookingCard(packCard[0].card, pack0LogicArray, null, maxLogic, lastOutCard, false);
        if (outCard.length > 0) return outCard;
        return [];
      }
    }
    let selfWillGo = false;
    if (lastOutCard.length <= 2) {
      if (logic.outLookingCard(selfCard.concat(), null, null, null, lastOutCard, false, false).length == selfCard.length) {
        selfWillGo = true;
      }
    }
    if (!selfWillGo && selfCard.length == 5 && lastOutCard.length == 5 && cardType >= logic.cardType.顺子) {
      const tmpSelfPack = pack.packCard(selfCard.concat());
      for (let i = 1; i < tmpSelfPack.length; i++) {
        if (pack.comparePack(tmpSelfPack[i], { type: cardType, card: lastOutCard }) > 0) {
          selfWillGo = true;
          break;
        }
      }
    }
    if (partnerInfo.doubleNTIsEnemy && cardType) {
      if (selfWillGo) return selfCard;
      if (data.oneOnOneStation && data.oneOnOneStation != selfStation) return [];
      const oneOnOneCard = this.oneOnOne(allCard[selfStation], allCard[data.iDoubleNTPeople], lastOutCard, cardType);
      if (oneOnOneCard.length > 0) return oneOnOneCard;
    }
    if (partnerInfo.doubleNTIsEnemy && lastOutCard.length <= 2 && logic.outLookingCard(packCard[0].card.concat(), pack0LogicArray, null, null, lastOutCard, true, false).length == 0) {
      let ourFrienCanKickHim = false;
      for (let i = 1; i < 4; i++) {
        const station = (selfStation + i) % 4;
        if (station == data.iDoubleNTPeople) break;
        if (logic.outLookingCard(allCard[station].concat(), logic.getLogicArray(allCard[station]), null, null, lastOutCard, true, false).length > 0) {
          ourFrienCanKickHim = true;
          break;
        }
      }
      let emenyWillGoPair = false;
      if (lastOutCard.length == 2) {
        const enemyCard = allCard[data.iDoubleNTPeople].concat();
        const enemyLogicArray = logic.getLogicArray(enemyCard);
        const enemyOutCard = logic.outLookingCard(enemyCard, enemyLogicArray, null, logic.cardLogic.L2, lastOutCard, true, false);
        emenyWillGoPair = enemyOutCard.length > 0;
      }
      if (enemyWillGo || lastOutCard.length == 1 && logic.getLogicValue(lastOutCard[0]) < logic.cardLogic.LK || emenyWillGoPair || partnerInfo.lastIsEnemy && !ourFrienCanKickHim) {
        while (packCard.length > 1) {
          packCard[0].card.push(...packCard[1].card);
          packCard.splice(1, 1);
        }
      }
    }
    pack0LogicArray = logic.getLogicArray(packCard[0].card);
    if (partnerInfo.lastIsEnemy && lastStation == partnerInfo.lastEnemyStation && partnerInfo.lastEnemyCard && partnerInfo.lastEnemyCard.length <= 2 && (cardType == logic.cardType.单张 || cardType == logic.cardType.对子)) {
      let ourFrienCanKickHim = false;
      for (let i = 1; i < 4; i++) {
        const station = (selfStation + i) % 4;
        if (station == data.iDoubleNTPeople) break;
        if (logic.outLookingCard(allCard[station].concat(), logic.getLogicArray(allCard[station]), null, null, lastOutCard, true, false).length > 0) {
          ourFrienCanKickHim = true;
          break;
        }
      }
      const tempLogic0Card = packCard[0].card.concat();
      const tryOutCard = logic.outLookingCard(tempLogic0Card, pack0LogicArray, null, null, lastOutCard, true);
      if (tryOutCard.length == 0 && !ourFrienCanKickHim) {
        packCard = [];
        packCard[0] = { type: logic.cardType.单张, card: selfCard };
        pack0LogicArray = logic.getLogicArray(packCard[0].card);
      }
    }
    let smallCard = 0;
    let bigCard = 0;
    let smallPairCount = 0;
    for (let i = 0; i < pack0LogicArray.length; i++) {
      if (pack0LogicArray[i] == 0) continue;
      if (i < logic.cardLogic.LJ) {
        if (pack0LogicArray[i] == 1) smallCard++;
        else smallPairCount++;
      } else if (i >= logic.cardLogic.LJ && i < logic.cardLogic.LA) {
        if (pack0LogicArray[i] >= 2) bigCard++;
        else smallCard++;
      } else if (i >= logic.cardLogic.LA) {
        bigCard += pack0LogicArray[i];
      }
    }
    smallCard = smallCard + smallPairCount;
    if (cardType == logic.cardType.单张 && selfCard.length != 1 || cardType == logic.cardType.对子 && selfCard.length != 2 && !enemyWillGo) {
      if (allCard[lastStation].length == 0) {
        if (!enemyWillGo) {
          const nextRoundStation = lastStation + 1;
          for (let i = 0; i < 3; i++) {
            const chairID = (nextRoundStation + i) % 4;
            if (allCard[chairID].length > 0) {
              if (chairID == selfStation || partnerInfo.partnerInfo[chairID] == partner.friend) {
                if (lastOutCard.length == 1) {
                  const outCard = logic.outLookingCard(packCard[0].card, null, null, logic.cardLogic.LQ, lastOutCard, false, false);
                  if (outCard.length >= 0) return outCard;
                }
                return [];
              }
              break;
            }
          }
        }
      }
    }
    const cardObj = logic.getAllCardObject(selfCard);
    const pack0CardObj = logic.getAllCardObject(packCard[0].card);
    if (cardType != logic.cardType.自己出牌 && partnerInfo.lastIsFriend && partnerInfo.lastEnemyCard && partnerInfo.lastEnemyCard.length == 1 && !logic.runOutForSingle(pack0CardObj, pack0LogicArray, partnerInfo.lastEnemyCard[0]) && partnerInfo.nextIsEnemy && !enemyWillGo) {
      return [];
    }
    switch (cardType) {
      // ─── 自由出牌（没有需要跟的牌） ───
      case logic.cardType.自己出牌: {
        if (cardObj[logic.cardCode.方片4]) {
          for (let i = 1; i < packCard.length; i++) {
            for (let ii = 0; ii < packCard[i].card.length; ii++) {
              if (packCard[i].card[ii] != logic.cardCode.方片4) continue;
              return packCard[i].card;
            }
          }
          return logic.outLogicCard(packCard[0].card, 4, pack0LogicArray[4]);
        }
        if (selfCard.length == 5) {
          if (packCard[0].card.length == 5) {
            let singleCardLogic = 0, pairCardLogic = 0, threeCardLogic = 0, fourCardLogic = 0;
            for (let i = 0; i < pack0LogicArray.length; i++) {
              switch (pack0LogicArray[i]) {
                case 1:
                  singleCardLogic = i;
                  break;
                case 2:
                  pairCardLogic = i;
                  break;
                case 3:
                  threeCardLogic = i;
                  break;
                case 4:
                  fourCardLogic = i;
                  break;
              }
            }
            if (threeCardLogic != 0 && pairCardLogic != 0) {
              const outCard = logic.outLogicCard(packCard[0].card, threeCardLogic, 3);
              return outCard.concat(logic.outLogicCard(packCard[0].card, pairCardLogic, 2));
            }
            if (fourCardLogic != 0 && singleCardLogic != 0) {
              const outCard = logic.outLogicCard(packCard[0].card, fourCardLogic, 4);
              return outCard.concat(logic.outLogicCard(packCard[0].card, singleCardLogic, 1));
            }
          }
        }
        if (data.iDoubleNTPeople != 255 && data.iDoubleNTPeople != selfStation) {
          for (let i = 1; i < 4; i++) {
            const station = (selfStation + i) % 4;
            if (station == data.iDoubleNTPeople) break;
            if (allCard[station].length == 1) {
              if (partnerInfo.partnerInfo[station] == partner.friend) {
                if (!logic.compareCard([selfCard[0]], allCard[station])) return [selfCard[0]];
              }
            }
          }
        }
        if (selfCard.length > 2 && !partnerInfo.doubleNTIsEnemy) {
          for (let i = 1; i < 4; i++) {
            const tmStation = (selfStation + i) % 4;
            if (allCard[tmStation].length == 0) continue;
            if (partnerInfo.partnerInfo[tmStation] != partner.friend) continue;
            if (allCard[tmStation].length > 2) break;
            const tmCards = allCard[tmStation];
            const checkAllCard = allCard.concat();
            checkAllCard[selfStation] = [];
            checkAllCard[tmStation] = [];
            if (tmCards.length == 1 && logic.checkCardIsBigger(tmCards, checkAllCard)) {
              const tmLogic = logic.getLogicValue(tmCards[0]);
              for (let j = 4; j < tmLogic; j++) {
                if (pack0LogicArray[j] >= 1) return logic.outLogicCard(packCard[0].card, j, 1);
              }
            }
            if (tmCards.length == 2 && logic.getLogicValue(tmCards[0]) == logic.getLogicValue(tmCards[1])) {
              if (logic.checkCardIsBigger(tmCards, checkAllCard)) {
                const tmLogic = logic.getLogicValue(tmCards[0]);
                for (let j = 4; j < tmLogic; j++) {
                  if (pack0LogicArray[j] >= 2) return logic.outLogicCard(packCard[0].card, j, 2);
                }
              }
            }
            break;
          }
        }
        let enemyHaveNo5Card = true;
        for (let i = 0; i < 4; i++) {
          if (i == selfStation) continue;
          if (allCard[i].length < 5) continue;
          if (partnerInfo.partnerInfo[i] != partner.enemy) continue;
          enemyHaveNo5Card = false;
          break;
        }
        if (enemyHaveNo5Card && packCard.length > 1) return packCard[1].card;
        const handCardInfo = logic.getHandCardCount(packCard, pack0LogicArray, 0, allCard, selfStation);
        if (handCardInfo.handCount <= 2) {
          if (handCardInfo.handCards.length == 2) {
            let singleCards = [];
            let pairCards = [];
            handCardInfo.handCards.forEach((ele) => {
              if (ele.length == 1) singleCards = ele;
              else if (ele.length == 2) pairCards = ele;
            });
            if (singleCards.length != 0 && pairCards.length != 0) {
              const singleLogic = logic.getLogicValue(singleCards[0]);
              const pairLogic = logic.getLogicValue(pairCards[0]);
              const tmpAllCard = allCard.concat();
              tmpAllCard[selfStation] = [];
              if (partnerInfo.lastEnemyCard && partnerInfo.lastEnemyCard.length == 1) return pairCards;
              if (logic.checkCardIsBigger(singleCards, tmpAllCard)) return singleCards;
              if (logic.checkCardIsBigger(pairCards, tmpAllCard)) return pairCards;
              if (singleLogic < logic.cardLogic.L10 && pairLogic > logic.cardLogic.L10) return singleCards;
              if (singleLogic < logic.cardLogic.L10 && pairLogic <= logic.cardLogic.L10) return pairCards;
              if (singleLogic >= logic.cardLogic.L10) return pairCards;
            }
            if (handCardInfo.handCards.length == 2) {
              const weakHand = handCardInfo.handCards[0];
              const strongHand = handCardInfo.handCards[1];
              const tmpAllCard2 = allCard.concat();
              tmpAllCard2[selfStation] = [];
              if (logic.checkCardIsBigger(strongHand, tmpAllCard2)) {
                return weakHand;
              }
            }
          }
          if (handCardInfo.handCards.length == 1 && packCard.length == 2) {
            const tmpAllCard3 = allCard.concat();
            tmpAllCard3[selfStation] = [];
            const comboUnbeatable = (() => {
              for (let ei = 0; ei < 4; ei++) {
                if (ei == selfStation || allCard[ei].length < 5) continue;
                if (partnerInfo.partnerInfo[ei] == partner.friend) continue;
                const ePack = pack.packCard(allCard[ei].concat());
                for (let ek = 1; ek < ePack.length; ek++) {
                  if (pack.comparePack(ePack[ek], packCard[1]) > 0) return false;
                }
              }
              return true;
            })();
            if (comboUnbeatable && handCardInfo.handCards[0].length > 0) {
              return handCardInfo.handCards[0];
            }
          }
          if (handCardInfo.bestCardIsBigger && !partnerInfo.nextIsFriend) return handCardInfo.mybestCard;
        }
        if (partnerInfo.lastEnemyCard && partnerInfo.lastEnemyCard.length <= 2) {
          if (packCard.length > 1) return packCard[1].card;
          if (handCardInfo.handCount == 1) return handCardInfo.handCards[0];
          if (partnerInfo.lastEnemyCard.length == 1) {
            for (let i = 0; i < pack0LogicArray.length; i++) {
              if (pack0LogicArray[i] == 2) return logic.outLogicCard(packCard[0].card, i, 2);
            }
            const minLogic2 = logic.getLogicValue(partnerInfo.lastEnemyCard[0]) < logic.cardLogic.LJ ? logic.cardLogic.LJ : logic.getLogicValue(partnerInfo.lastEnemyCard[0]);
            const outCard = logic.outLookingCard(packCard[0].card, pack0LogicArray, minLogic2, null, partnerInfo.lastEnemyCard, false, false);
            if (outCard.length != 0) return outCard;
            for (let i = pack0LogicArray.length - 1; i >= 0; i--) {
              if (pack0LogicArray[i] != 0) {
                const cardNum = pack0LogicArray[i] >= 4 ? 3 : pack0LogicArray[i];
                return logic.outLogicCard(packCard[0].card, i, cardNum);
              }
            }
          }
          if (partnerInfo.lastEnemyCard.length == 2) {
            const enemyPairLogic = logic.getLogicValue(partnerInfo.lastEnemyCard[0]);
            for (let i = enemyPairLogic + 1; i < pack0LogicArray.length; i++) {
              if (pack0LogicArray[i] == 1) return logic.outLogicCard(packCard[0].card, i, 1);
            }
            let bigger = 0;
            for (let i = pack0LogicArray.length - 1; i >= 0; i--) {
              if (pack0LogicArray[i] != 0) {
                bigger = i;
                break;
              }
            }
            for (let i = 0; i < bigger; i++) {
              if (pack0LogicArray[i] == 1) return logic.outLogicCard(packCard[0].card, i, 1);
            }
          }
        }
        if (partnerInfo.nextIsEnemy && partnerInfo.nextCard.length <= 2) {
          if (packCard.length > 1) return packCard[1].card;
          if (handCardInfo.handCount == 1) return handCardInfo.handCards[0];
          if (partnerInfo.nextCard.length == 1) {
            let outLogic2 = logic.outLookingCard(packCard[0].card, pack0LogicArray, null, logic.cardLogic.LA, [0, 0], false);
            if (outLogic2.length > 0) return outLogic2;
            outLogic2 = logic.outLookingCard(packCard[0].card, pack0LogicArray, null, logic.cardLogic.L2, partnerInfo.nextCard, true);
            if (outLogic2.length > 0) return outLogic2;
          }
          if (partnerInfo.nextCard.length == 2) {
            let outLogic2 = logic.outLookingCard(packCard[0].card, pack0LogicArray, null, logic.cardLogic.L2, [0], false);
            if (outLogic2.length > 0) return outLogic2;
            outLogic2 = logic.outLookingCard(packCard[0].card, pack0LogicArray, null, logic.cardLogic.LA, [0], true);
            if (outLogic2.length > 0) return outLogic2;
          }
        }
        let nextEnemyLessSingleCard = 0;
        for (let i = 1; i < 4; i++) {
          const station = (selfStation + i) % 4;
          if (allCard[station].length == 1) {
            if (partnerInfo.partnerInfo[station] == partner.enemy) {
              nextEnemyLessSingleCard = allCard[station][0];
              continue;
            }
            if (partnerInfo.partnerInfo[station] == partner.friend) {
              let outCard = logic.outLookingCard(packCard[0].card, pack0LogicArray, nextEnemyLessSingleCard, logic.getLogicValue(allCard[station][0]), [logic.cardCode.方片4], false);
              if (outCard.length > 0) return outCard;
              outCard = logic.outLookingCard(packCard[0].card, pack0LogicArray, nextEnemyLessSingleCard, logic.getLogicValue(allCard[station][0]), [logic.cardCode.方片4], true);
              if (outCard.length > 0) return outCard;
            }
          }
        }
        if (handCardInfo.handCount == 3) {
          if (handCardInfo.bestCardIsBigger) {
            for (let i = logic.getLogicValue(handCardInfo.mybestCard[0]) - 1; i >= 0; i--) {
              if (pack0LogicArray[i] == handCardInfo.mybestCard.length) {
                return logic.outLogicCard(packCard[0].card, i, pack0LogicArray[i]);
              }
            }
          }
          if (handCardInfo.handCards.length >= 2) {
            const nextBiggerCard = handCardInfo.handCards[handCardInfo.handCards.length - 2];
            const tmpAllCard = allCard.concat();
            tmpAllCard[selfStation] = [];
            if (logic.checkCardIsBigger(nextBiggerCard, tmpAllCard)) {
              for (let i = logic.getLogicValue(nextBiggerCard[0]) - 1; i >= 0; i--) {
                if (pack0LogicArray[i] == nextBiggerCard.length) {
                  return logic.outLogicCard(packCard[0].card, i, pack0LogicArray[i]);
                }
              }
            }
          }
        }
        if (partnerInfo.doubleNTIsEnemy && packCard.length >= 2) {
          const doubleNTPack = pack.packCard(allCard[data.iDoubleNTPeople]);
          if (doubleNTPack.length == 1) return packCard[1].card;
          if (packCard[0].card.length == 0) return packCard[1].card;
          if (handCardInfo.handCount <= 2 && allCard[data.iDoubleNTPeople] >= 7) return packCard[1].card;
          if (packCard.length >= 3) {
            if (pack.comparePack(packCard[packCard.length - 1], doubleNTPack[doubleNTPack.length - 1]) > 0 && allCard[data.iDoubleNTPeople] >= 7) return packCard[1].card;
            if (pack.comparePack(packCard[1], doubleNTPack[doubleNTPack.length - 1]) > 0) return packCard[1].card;
          }
          if (packCard.length == 2) {
            if (pack.comparePack(packCard[1], doubleNTPack[doubleNTPack.length - 1]) > 0) {
              if (handCardInfo.handCount <= 2) return packCard[1].card;
            }
          }
        } else {
          if (packCard.length > 1 && (packCard[0].card.length <= 4 || partnerInfo.nextIsDoubltNT)) {
            if (packCard[1].type <= logic.cardType.同花) return packCard[1].card;
          }
          if (packCard.length > 1 && (packCard[0].card.length <= 2 || partnerInfo.nextIsDoubltNT)) {
            return packCard[1].card;
          }
        }
        if (partnerInfo.nextIsDoubltNT) {
          const bestOutNum = allCard[data.iDoubleNTPeople].length == 1 ? 2 : 1;
          for (let i = 0; i < logic.cardLogic.LK; i++) {
            if (bestOutNum == 1 && i < logic.cardLogic.LJ) continue;
            if (pack0LogicArray[i] == bestOutNum) return logic.outLogicCard(packCard[0].card, i, bestOutNum);
          }
        }
        const outSingleOrPair = (minLogic, maxLogic, count) => {
          for (let i = minLogic; i < maxLogic; i++) {
            if (pack0LogicArray[i] >= count) {
              const cardNum = pack0LogicArray[i] >= 4 ? 3 : pack0LogicArray[i];
              return logic.outLogicCard(packCard[0].card, i, cardNum);
            }
          }
          return [];
        };
        if (partnerInfo.nextIsDoubltNT) {
          let outCard = outSingleOrPair(logic.cardLogic.L4, logic.cardLogic.LA, 2);
          if (outCard.length != 0) return outCard;
          outCard = outSingleOrPair(logic.cardLogic.LK, logic.cardLogic.L2, 1);
          if (outCard.length != 0) return outCard;
          for (let i = logic.cardLogic.LK; i >= 0; i--) {
            if (pack0LogicArray[i] > 0) {
              const cardNum = pack0LogicArray[i] >= 4 ? 3 : pack0LogicArray[i];
              return logic.outLogicCard(packCard[0].card, i, cardNum);
            }
          }
        }
        if (nextEnemyLessSingleCard != 0) {
          if (packCard.length > 1) return packCard[1].card;
          let outCard = outSingleOrPair(logic.cardLogic.L4, logic.cardLogic.LJ, 2);
          if (outCard.length != 0) return outCard;
          let haveBigSingle = false;
          let BigPairCount = 0;
          for (let i = logic.cardLogic.L10; i < pack0LogicArray.length; i++) {
            if (pack0LogicArray[i] == 1) {
              haveBigSingle = true;
              break;
            }
            if (pack0LogicArray[i] == 2) BigPairCount++;
          }
          let OutBigPair = true;
          if (!haveBigSingle) OutBigPair = BigPairCount <= 0;
          if (OutBigPair) {
            outCard = outSingleOrPair(logic.cardLogic.L4, logic.cardLogic.LA, 2);
            if (outCard.length != 0) return outCard;
          }
          outCard = outSingleOrPair(nextEnemyLessSingleCard, logic.cardLogic.LA, 1);
          if (outCard.length != 0) return outCard;
        }
        for (let spi = 0; spi < logic.cardLogic.LJ; spi++) {
          if (pack0LogicArray[spi] == 2) return logic.outLogicCard(packCard[0].card, spi, 2);
        }
        return outSingleOrPair(0, pack0LogicArray.length, 1);
      }
      // ─── 跟单张 ───
      case logic.cardType.单张: {
        if (partnerInfo.lastIsFriend && allCard[lastStation].length == 1 && selfCard.length != 1 && !enemyWillGo) {
          const outCard = logic.outLookingCard(packCard[0].card, pack0LogicArray, null, logic.cardLogic.LK, lastOutCard, false, false);
          if (outCard.length > 0) return outCard;
          return [];
        }
        if (partnerInfo.lastEnemyCard && partnerInfo.lastEnemyCard.length <= 2) {
          let bigger = 0;
          for (let i = pack0LogicArray.length - 1; i >= 0; i--) {
            if (pack0LogicArray[i] == 1) {
              bigger = i;
              break;
            }
            if (pack0LogicArray[i] == 2) {
              bigger = i + 1;
              break;
            }
          }
          bigger = partnerInfo.lastEnemyCard.length == 2 ? bigger : pack0LogicArray.length;
          bigger = partnerInfo.lastIsFriend && allCard[lastStation].length > 0 && logic.getLogicValue(lastOutCard[0]) >= logic.cardLogic.LA ? 0 : bigger;
          for (let i = bigger - 1; i >= logic.getLogicValue(lastOutCard[0]); i--) {
            if (pack0LogicArray[i] == 0) continue;
            if (i == logic.getLogicValue(lastOutCard[0])) {
              for (let color = logic.getColorValue(lastOutCard[0]) + 1; color < 4; color++) {
                const nextColorCard = 16 * color + lastOutCard[0] % 16;
                if (pack0CardObj[nextColorCard]) return [nextColorCard];
              }
              continue;
            }
            return logic.outLogicCard(packCard[0].card, i, 1);
          }
        }
        const handCards = [];
        let mybestCardSingle = [];
        const tmpPack0 = packCard[0].card.concat();
        for (let i = 0; i < pack0LogicArray.length; i++) {
          if (pack0LogicArray[i] != 0) {
            const num = pack0LogicArray[i] == 4 ? 3 : pack0LogicArray[i];
            const cards = logic.outLogicCard(tmpPack0, i, num);
            if (pack0LogicArray[i] == 4) handCards.push(logic.outLogicCard(tmpPack0, i, 1));
            handCards.push(cards);
            if (pack0LogicArray[i] == 1) mybestCardSingle = cards;
          }
        }
        if (handCards.length > 0 && handCards.length + packCard.length - 1 <= 2) {
          if (mybestCardSingle.length == 1 && logic.getLogicValue(mybestCardSingle[0]) > logic.getLogicValue(lastOutCard[0])) {
            const tmpAllCard = allCard.concat();
            tmpAllCard[selfStation] = [];
            if (handCards.length + packCard.length - 1 == 1) return mybestCardSingle;
            if (logic.checkCardIsBigger(mybestCardSingle, tmpAllCard)) {
              if (partnerInfo.lastIsFriend && allCard[lastStation].length > 0 && !partnerInfo.doubleNTIsEnemy && !enemyWillGo) return [];
              return mybestCardSingle;
            }
          }
        }
        const BlackAFirst = !cardObj[logic.cardCode.黑桃3] && data.i3UpGradePeople != selfStation && data.iDoubleNTPeople == 255;
        const BlackALast = partnerInfo.selfIsDoubleA3 && data.iDoubleNTPeople == 255;
        if (partnerInfo.nextIsDoubltNT) {
          if (logic.getLogicValue(lastOutCard[0]) < logic.cardLogic.LK) {
            let topUpCard = logic.outLookingCardDESC(packCard[0].card, pack0LogicArray, logic.cardLogic.LK, logic.cardLogic.L2, lastOutCard, false, BlackAFirst);
            if (topUpCard.length != 0) return topUpCard;
            topUpCard = logic.outLookingCardDESC(packCard[0].card, pack0LogicArray, logic.cardLogic.LK, logic.cardLogic.L2, lastOutCard, true, BlackAFirst);
            if (topUpCard.length != 0) return topUpCard;
            topUpCard = logic.outLookingCard(packCard[0].card, pack0LogicArray, logic.cardLogic.L2, null, lastOutCard, true, BlackAFirst);
            if (topUpCard.length != 0) return topUpCard;
            topUpCard = logic.outLookingCardDESC(packCard[0].card, pack0LogicArray, null, null, lastOutCard, true, BlackAFirst);
            if (topUpCard.length != 0) return topUpCard;
          }
        } else {
          if (enemyWillGo) {
            const outSmallCard3 = logic.outLookingCard(packCard[0].card, pack0LogicArray, enemyWillGoLogic, logic.cardLogic.L3, lastOutCard, false, BlackAFirst);
            if (outSmallCard3.length != 0) return outSmallCard3;
          }
          let outSmallCard = logic.outLookingCard(packCard[0].card, pack0LogicArray, null, logic.cardLogic.L2, lastOutCard, false, BlackAFirst);
          if (!!partnerInfo.early && BlackALast && outSmallCard.length > 0 && outSmallCard[0] == logic.cardCode.黑桃A) {
            outSmallCard = [];
          }
          if (outSmallCard.length != 0) return outSmallCard;
        }
        if (!enemyWillGo && partnerInfo.lastIsFriend && allCard[lastStation].length > 0 && selfCard.length > 3) {
          if (logic.getLogicValue(lastOutCard[0]) >= logic.cardLogic.LA) return [];
        }
        let enemyAdd = partnerInfo.lastIsEnemy ? allCard[lastStation].length > 0 && allCard[lastStation].length <= 2 ? 1 : 0 : 0;
        enemyAdd = enemyWillGo ? enemyAdd + 1 : enemyAdd;
        enemyAdd = partnerInfo.lastIsEnemy && partnerInfo.doubleNTIsEnemy ? enemyAdd + 1 : enemyAdd;
        enemyAdd = !partnerInfo.early && allEnemy ? enemyAdd + 1 : enemyAdd;
        enemyAdd = data.iDoubleNTPeople == selfStation ? 2 : enemyAdd;
        enemyAdd = partnerInfo.early && partnerInfo.selfIsDoubleA3 && data.iAUpGradePeople == 255 && data.i3UpGradePeople == 255 ? enemyAdd - 1 : enemyAdd;
        if (data.iDoubleNTPeople == 255) enemyAdd = partnerInfo.early ? enemyAdd - 1 : enemyAdd;
        enemyAdd = partnerInfo.nextIsDoubltNT && enemyWillGo ? enemyAdd + 100 : enemyAdd;
        {
          let dangerEnemyCount = 0;
          for (let dei = 0; dei < 4; dei++) {
            if (dei == selfStation) continue;
            if (partnerInfo.partnerInfo[dei] != partner.enemy) continue;
            if (allCard[dei].length > 0 && allCard[dei].length <= 3) dangerEnemyCount++;
          }
          if (dangerEnemyCount >= 2) enemyAdd += 2;
        }
        if (bigCard + enemyAdd >= smallCard || partnerInfo.lastEnemyCard && partnerInfo.lastEnemyCard.length != 0) {
          if (enemyWillGo && !partnerInfo.lastEnemyCard) {
            for (let i = 0; i < 4; i++) {
              if (i != selfStation && partnerInfo.partnerInfo[i] == partner.enemy && allCard[i].length == 1 && allCard[i][0] == logic.cardCode.黑桃3) return [];
            }
          }
          let outBigCard = logic.outLookingCard(packCard[0].card, pack0LogicArray, logic.cardLogic.LA, logic.cardLogic.L3, lastOutCard, true, BlackAFirst);
          if (outBigCard.length != 0) return outBigCard;
          const minBrokenPairLogic = partnerInfo.lastEnemyCard ? logic.cardLogic.LJ : logic.cardLogic.LA;
          outBigCard = logic.outLookingCardDESC(packCard[0].card, pack0LogicArray, minBrokenPairLogic, logic.cardLogic.L3, lastOutCard, true, BlackAFirst);
          if (outBigCard.length != 0) return outBigCard;
          let selfOut3 = 0;
          const beginColor = logic.getLogicValue(lastOutCard[0]) == logic.cardLogic.L3 ? logic.getColorValue(lastOutCard[0]) + 1 : 0;
          for (let color = beginColor; color < 4; color++) {
            const nextColorCard = 16 * color + logic.cardCode.方片3;
            if (pack0CardObj[nextColorCard]) selfOut3 = nextColorCard;
          }
          if (selfOut3 != 0) {
            if (partnerInfo.lastIsEnemy && partnerInfo.doubleNTIsEnemy) {
              for (let i = 1; i < 4; i++) {
                const station = (selfStation + i) % 4;
                if (station == data.iDoubleNTPeople) break;
                const tempCard = allCard[station].concat();
                const tempPackCard = pack.packCard(tempCard);
                const friendWillOut = logic.outLookingCard(tempPackCard[0].card, null, logic.cardLogic.LA, null, lastOutCard, false, false);
                if (friendWillOut.length > 0) {
                  if (logic.compareCard([selfOut3], friendWillOut)) return [];
                }
              }
            }
            return [selfOut3];
          }
        }
        const outSmallCard2 = logic.outLookingCardDESC(packCard[0].card, pack0LogicArray, null, logic.cardLogic.LA, lastOutCard);
        if (outSmallCard2.length != 0) return outSmallCard2;
        if (selfCard.length == 2 && logic.getLogicValue(selfCard[0]) > logic.getLogicValue(lastOutCard[0])) return [selfCard[0]];
        break;
      }
      // ─── 跟对子 ───
      case logic.cardType.对子: {
        if (partnerInfo.lastIsFriend && allCard[lastStation].length > 0 && allCard[lastStation].length <= 2 && allCard[selfStation].length != 2 && allCard[selfStation].length > 3) return [];
        if (partnerInfo.lastIsEnemy && partnerInfo.lastEnemyCard && partnerInfo.lastEnemyCard.length <= 2) {
          for (let i = pack0LogicArray.length - 1; i > logic.getLogicValue(lastOutCard[0]); i--) {
            if (pack0LogicArray[i] >= 2) return logic.outLogicCard(packCard[0].card, i, 2);
          }
        }
        const handCards2 = [];
        let mybestCardPair = [];
        let mybestCardSingle2 = [];
        const tmpPack02 = packCard[0].card.concat();
        for (let i = 0; i < pack0LogicArray.length; i++) {
          if (pack0LogicArray[i] != 0) {
            const num = pack0LogicArray[i] == 4 ? 3 : pack0LogicArray[i];
            const cards = logic.outLogicCard(tmpPack02, i, num);
            if (pack0LogicArray[i] == 4) handCards2.push(logic.outLogicCard(tmpPack02, i, 1));
            handCards2.push(cards);
            if (pack0LogicArray[i] == 1) mybestCardSingle2 = cards;
            if (pack0LogicArray[i] == 2) mybestCardPair = cards;
          }
        }
        if (handCards2.length > 0 && handCards2.length + packCard.length - 1 <= 2) {
          if (mybestCardPair.length == 2 && logic.getLogicValue(mybestCardPair[0]) > logic.getLogicValue(lastOutCard[0])) {
            const tmpAllCard = allCard.concat();
            tmpAllCard[selfStation] = [];
            if (handCards2.length + packCard.length - 1 == 1) return mybestCardPair;
            if (logic.checkCardIsBigger(mybestCardSingle2, tmpAllCard), partnerInfo.lastIsFriend && allCard[lastStation].length > 0 && !partnerInfo.doubleNTIsEnemy && !enemyWillGo) return [];
            if (logic.checkCardIsBigger(mybestCardPair, tmpAllCard)) return mybestCardPair;
          }
        }
        if (partnerInfo.nextIsEnemy) {
          const topUpCard = logic.outLookingCard(packCard[0].card, pack0LogicArray, logic.cardLogic.L10, logic.cardLogic.LA, lastOutCard);
          if (topUpCard.length != 0) return topUpCard;
        } else {
          const outSmallCard = logic.outLookingCard(packCard[0].card, pack0LogicArray, null, logic.cardLogic.LJ, lastOutCard);
          if (outSmallCard.length != 0) return outSmallCard;
        }
        let enemyAdd2 = partnerInfo.lastIsEnemy ? allCard[lastStation].length > 0 && allCard[lastStation].length <= 2 ? 2 : 1 : 0;
        enemyAdd2 = enemyWillGo ? enemyAdd2 + 1 : enemyAdd2;
        enemyAdd2 = partnerInfo.doubleNTIsEnemy ? enemyAdd2 + 1 : enemyAdd2;
        enemyAdd2 = partnerInfo.lastIsEnemy && partnerInfo.doubleNTIsEnemy ? enemyAdd2 + 2 : enemyAdd2;
        enemyAdd2 = partnerInfo.lastIsFriend && allCard[lastStation] > 2 ? enemyAdd2 - 1 : enemyAdd2;
        if (!partnerInfo.doubleNTIsEnemy) enemyAdd2 = partnerInfo.early ? enemyAdd2 - 1 : enemyAdd2;
        let brokenedPair = false;
        if (enemyWillGo || bigCard + enemyAdd2 >= smallCard || partnerInfo.lastEnemyCard && partnerInfo.lastEnemyCard.length != 0) {
          brokenedPair = true;
          let outBigCard = logic.outLookingCard(packCard[0].card, pack0LogicArray, logic.cardLogic.LJ, logic.cardLogic.LK, lastOutCard);
          if (outBigCard.length != 0) return outBigCard;
          if (!partnerInfo.lastIsFriend && bigCard + enemyAdd2 >= smallCard + 1 || enemyWillGo) {
            const maxLogic3 = bigCard + enemyAdd2 >= smallCard + 3 ? null : logic.cardLogic.L3;
            const outPair2 = logic.outLookingCard(packCard[0].card, pack0LogicArray, null, maxLogic3, lastOutCard, true);
            if (outPair2.length != 0) return outPair2;
          }
        }
        const topUpCard2 = logic.outLookingCard(packCard[0].card, pack0LogicArray, null, logic.cardLogic.LJ, lastOutCard);
        if (topUpCard2.length != 0) return topUpCard2;
        if (partnerInfo.lastIsFriend || !brokenedPair) return [];
        for (let i = 0; i < packCard.length; i++) {
          if (logic.getLogicValue(packCard[i].card[0]) < logic.cardLogic.LJ) continue;
          if (packCard[i].type == logic.cardType.三张 && logic.getLogicValue(packCard[i].card[0]) > logic.getLogicValue(lastOutCard[0])) {
            return logic.outLogicCard(packCard[i].card, logic.getLogicValue(packCard[i].card[0]), 2);
          }
        }
        if (enemyWillGo || partnerInfo.doubleNTIsEnemy) {
          for (let i = 1; i < packCard.length; i++) {
            if (packCard[i].type != logic.cardType.三带二) continue;
            if (packCard[i].type == logic.cardType.三带二 && logic.getLogicValue(packCard[i].card[3]) > logic.getLogicValue(lastOutCard[0])) {
              return logic.outLogicCard(packCard[i].card, logic.getLogicValue(packCard[i].card[3]), 2);
            }
          }
        }
        break;
      }
      // ─── 跟三张 ───
      case logic.cardType.三张: {
        if (partnerInfo.lastIsFriend && allCard[lastStation].length > 0 && allCard[lastStation].length <= 2) return [];
        for (let i = 0; i < packCard.length; i++) {
          if (packCard[i].type == logic.cardType.三张 && logic.getLogicValue(packCard[i].card[0]) > logic.getLogicValue(lastOutCard[0])) return packCard[i].card;
        }
        if (partnerInfo.lastIsFriend) return [];
        for (let i = 0; i < packCard.length; i++) {
          if (packCard[i].type == logic.cardType.三带二 && logic.getLogicValue(packCard[i].card[0]) > logic.getLogicValue(lastOutCard[0])) {
            return logic.outLogicCard(packCard[i].card, logic.getLogicValue(packCard[i].card[0]), 3);
          }
        }
        break;
      }
      // ─── 跟五张组合 (顺子/同花/三带二/四带一/同花顺) ───
      case logic.cardType.顺子:
      case logic.cardType.同花:
      case logic.cardType.三带二:
      case logic.cardType.四带一:
      case logic.cardType.同花顺: {
        if (selfCard.length < 5) return [];
        const onlyPack = packCard[0].card.length == 0;
        if (partnerInfo.lastIsFriend && allCard[lastStation].length > 0 && allCard[lastStation].length <= 2 && allCard[selfStation].length != 5 && !onlyPack) return [];
        let maxType = partnerInfo.lastIsFriend && allCard[lastStation].length > 0 ? logic.cardType.对子 : logic.cardType.同花顺;
        maxType = packCard[0].card.length == 0 ? logic.cardType.同花顺 : maxType;
        maxType = allCard[selfStation].length == 5 ? logic.cardType.同花顺 : maxType;
        for (let i = 1; i < packCard.length; i++) {
          if (packCard[i].type > maxType) continue;
          if (pack.comparePack(packCard[i], { type: cardType, card: lastOutCard }) > 0) return packCard[i].card;
        }
        if ((partnerInfo.lastEnemyCard && partnerInfo.lastEnemyCard.length <= 2 || partnerInfo.doubleNTIsEnemy) && partnerInfo.lastIsEnemy) {
          for (let i = 1; i < 4; i++) {
            const testStation = (selfStation + i) % 4;
            if (testStation == data.iDoubleNTPeople) break;
            const allPack = pack.packCard(allCard[testStation]);
            for (let ii = 1; ii < allPack.length; ii++) {
              if (pack.comparePack(allPack[ii], { type: cardType, card: lastOutCard }) > 0) return [];
            }
          }
          const allCardLogicArray = logic.getLogicArray(selfCard);
          const fourNum = logic.checkSameCard(selfCard, 4, allCardLogicArray, true);
          const threeNum = logic.checkSameCard(selfCard, 3, allCardLogicArray, true);
          if (fourNum.length > 0) {
            for (let i = 0; i < fourNum.length; i++) {
              let tempCard = selfCard.concat();
              const outCard = logic.outLogicCard(tempCard, fourNum[0], 4);
              let tempLA = logic.getLogicArray(tempCard);
              outCard.push(...logic.outLookingCard(tempCard, tempLA, null, null, [0], false, false));
              if (outCard < 5) {
                outCard.push(...logic.outLookingCard(tempCard, tempLA, null, null, [0], true, false));
                if (outCard.length == 5) {
                  if (pack.comparePack({ type: logic.cardType.四带一, card: outCard }, { type: cardType, card: lastOutCard }) > 0) return outCard;
                }
              }
            }
          }
          if (threeNum.length > 0) {
            let tempCard = selfCard.concat();
            const outCard = logic.outLogicCard(tempCard, threeNum[0], 3);
            let tempLA = logic.getLogicArray(tempCard);
            outCard.push(...logic.outLookingCard(tempCard, tempLA, null, null, [0, 0], false, false));
            if (outCard < 5) {
              outCard.push(...logic.outLookingCard(tempCard, tempLA, null, null, [0, 0], true, false));
            }
            if (outCard.length == 5) {
              if (pack.comparePack({ type: logic.cardType.三带二, card: outCard }, { type: cardType, card: lastOutCard }) > 0) return outCard;
            }
          }
        }
        break;
      }
    }
    return [];
  },
  /**
   * 独食模拟：模拟完整对局判断能否独食成功
   * 通过模拟自己独食后的出牌过程，看能否最先走完
   */
  doubleNT(data) {
    if (data.iDoubleNTPeople != 255) return 0;
    const allCard = [[], [], [], []];
    for (let i = 0; i < 4; i++) {
      if (data.tableCardData[i] == null) data.tableCardData[i] = [];
      if (!data.tableCardData[i]) continue;
      for (let ii = 0; ii < data.tableCardData[i].length; ii++) {
        if (data.tableCardData[i][ii] != 0) allCard[i].push(data.tableCardData[i][ii]);
      }
      data.tableCardData[i] = allCard[i];
    }
    if (allCard[data.selfStation].length != 13) return 0;
    const logicArray = logic.getLogicArray(allCard[data.selfStation]);
    const cardObj = logic.getAllCardObject(allCard[data.selfStation]);
    if (logicArray[logic.cardLogic.L3] < 2 && !cardObj[logic.cardCode.黑桃3]) return 0;
    const simdata = JSON.parse(JSON.stringify(data));
    simdata.iDoubleNTPeople = data.selfStation;
    for (let step = 0; step < 400; step += 1) {
      const outCard = this.outCard(simdata);
      let outCardType = 0;
      switch (outCard.length) {
        case 1:
          outCardType = logic.cardType.单张;
          break;
        case 2:
          outCardType = logic.cardType.对子;
          break;
        case 3:
          outCardType = logic.cardType.三张;
          break;
        case 5: {
          if (logic.checkSameCard(outCard, 4, logic.getLogicArray(outCard)).length != 0) {
            outCardType = logic.cardType.四带一;
            break;
          }
          if (logic.checkSameCard(outCard, 3, logic.getLogicArray(outCard)).length != 0) {
            outCardType = logic.cardType.三带二;
            break;
          }
          const run = logic.checkRun(outCard);
          const colorArray = logic.getColorArray(outCard);
          let sameColor = false;
          for (let i = 0; i < colorArray.length; i++) {
            if (colorArray[i] == 5) {
              sameColor = true;
              break;
            }
          }
          if (run.length > 0 && sameColor) {
            outCardType = logic.cardType.同花顺;
            break;
          }
          if (sameColor) {
            outCardType = logic.cardType.同花;
            break;
          }
          if (run.length > 0) {
            outCardType = logic.cardType.顺子;
            break;
          }
          break;
        }
      }
      if (outCard.length > 0) {
        simdata.lastOutCard = { card: outCard, cardType: outCardType, station: simdata.selfStation };
        for (let i = 0; i < outCard.length; i++) logic.outCodeCard(simdata.tableCardData[simdata.selfStation], outCard[i]);
        if (simdata.tableCardData[simdata.selfStation].length == 0) return simdata.selfStation == data.selfStation ? 1 : 0;
      }
      simdata.selfStation = (simdata.selfStation + 1) % 4;
      if (simdata.selfStation == simdata.lastOutCard.station) simdata.lastOutCard.card = [];
    }
    return 0;
  },
  /**
   * 1v1对决策略（与独食者单挑时的特殊出牌逻辑）
   * 核心思想: 找到一手牌能压过对手且对手无法反压，同时自己剩余手数 ≤ 1
   */
  oneOnOne(player0Card, player1Card, lastOutCard, lastOutType) {
    if (lastOutCard.length == 3) return [];
    const player0Pack = pack.packCard(player0Card);
    let result = [];
    if (lastOutCard.length == 1 || lastOutCard.length == 2) {
      result = logic.outLookingCardDESC(player0Pack[0].card.concat(), null, null, null, lastOutCard, false, false);
      if (result.length == 0) return [];
      if (logic.outLookingCard(player1Card.concat(), null, null, null, result, false, false).length > 0) return [];
    }
    const player0Pack0LogicArray = logic.getLogicArray(player0Pack[0].card);
    const player1Pack = pack.packCard(player1Card);
    if (lastOutCard.length == 5) {
      if (player0Pack.length == 1) return [];
      if (pack.comparePack(player0Pack[player0Pack.length - 1], { card: lastOutCard, type: lastOutType }) > 0) {
        result = player0Pack[player0Pack.length - 1].card;
      } else {
        return [];
      }
    }
    if (player1Pack.length > 1) {
      for (let i = 1; i < player0Pack.length; i++) {
        if (pack.comparePack(player1Pack[player1Pack.length - 1], player0Pack[i]) > 0) return [];
      }
    }
    let otherBigCount = 0;
    for (let i = 0; i < player0Pack0LogicArray.length; i++) {
      if (player0Pack0LogicArray[i].length == 0) continue;
      const outCard = logic.outLogicCard(player0Pack[0].card.concat(), i, player0Pack0LogicArray[i]);
      const player1TempCard = player1Card.concat();
      if (logic.outLookingCard(player1TempCard, null, null, null, outCard, true, false).length > 0) {
        otherBigCount++;
      } else if (result.length == 0) {
        result = outCard;
      }
    }
    if (result.length == 0 || otherBigCount > 1) return [];
    return result;
  }
};
function toData(input) {
  maxRunStart = input.range.end === "K" ? 9 : 10;
  const key = (code) => logic.getLogicValue(code) * 16 + logic.getColorValue(code);
  return {
    selfStation: input.seat,
    tableCardData: input.hands.map((hand) => hand.map(toCode)),
    lastOutCard: input.last ? { card: input.last.cards.map(toCode).sort((a, b) => key(a) - key(b)), cardType: input.last.type, station: input.last.seat } : { card: null, cardType: 0, station: input.seat },
    iDoubleNTPeople: input.solo ?? 255,
    i3UpGradePeople: input.spade3By ?? 255,
    iAUpGradePeople: input.spadeABy ?? 255,
    A3IsOut: input.spade3By !== null || input.spadeABy !== null,
    oneOnOneStation: null
  };
}
const ultraPlay = (input) => ai.outCard(toData(input)).map(toCard);
const ultraDeclare = (input) => ai.doubleNT(toData(input)) === 1;
export {
  ultraDeclare,
  ultraPlay
};
