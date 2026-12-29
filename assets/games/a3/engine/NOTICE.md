# 茂名 A3 地主离线引擎

## 来源与授权

茂名 A3 地主由 hejuntt1014 创作。离线引擎基于 a3-3d 的 packages/core 与 apps/server/src/onnx，随 LitePet 分发。A3 项目代码和模型的版权由原作者保留。第三方组件与素材见[署名及许可](../web/THIRD_PARTY.md)。

本目录的运行代码仅包含本地牌局、出牌提示和电脑决策。角色图片、声音、音乐、网络协议、账户与支付等功能均不在引擎内。生成浏览器可执行 JavaScript 时使用原项目本地已有的 esbuild。运行时不需要 esbuild、Node.js 或 npm 包。模型打法通过 LitePet 的本地 CPU 推理组件调用 1 个 ONNX 文件，规则打法独立运行。

## 文件对应关系

下表中的 src 以 a3-3d/packages/core 为根目录。

| 本目录 | A3 源码 |
| --- | --- |
| cards.js | src/cards.ts |
| hands.js | src/hands.ts |
| game.js | src/game.ts |
| hint.js | src/hint.ts |
| safety.js | src/safety.ts |
| engines/index.js | src/engines/index.ts 中的 greedy、ultra |
| engines/ultra.js | src/engines/ultra.ts 的离线决策逻辑 |
| engines/endgame.js | src/engines/endgame.ts |

index.js 提供本地四人牌局、操作、提示、视图和存档接口。bots.js 负责难度选择和电脑决策。easy 使用贪心策略。normal（小跟班）只使用本座手牌和公开信息，在只剩两位玩家时依据已出的牌推算对手手牌。expert 使用原版可读取四家手牌的 RuleUltra，玩家本人托管时仍采用普通难度的公开信息策略。

## 本地模型打法

onnx 目录中的 snapshot、grand-encoding、grand、rnad、rl、dmc、branch、worlds、rehearsal 和 files 对应 a3-3d/apps/server/src/onnx 的同名模块。models.js 管理选牌和报牌，tensor.js 只负责本地张量结构、独立批次拆分与校验。

| ID | 名称 | 模型 |
| --- | --- | --- |
| rl | 老江湖 | rl |

老江湖的输入只基于本座手牌和公开的出牌记录。

## 接口与验证

座位 0 为玩家，其余三个座位为本地电脑。每张牌用 0 至 51 表示，点数按 4、5、6、7、8、9、10、J、Q、K、A、2、3 排列，每点依次是 ♦、♣、♥、♠。首手必须带 ♦4。只允许出 1、2、3 或 5 张牌。五张牌从小到大为顺子、同花、三带二、四带一、同花顺。四张同点数的牌要带一张其他牌，不能跨张数压制其他牌型。积分仅用于本地结算。

- newGame(playerIds, options) 接受四个不同的角色 ID，以及可选的 seed、range、declareNeedsBoth、stakes、difficulty、quick。
- view(state) 返回玩家可见的手牌、各家张数、公开身份、局势与可用操作。只能在终局看到其余三家的剩余手牌。
- apply(state, action) 执行玩家的一步操作。auto(state) 同步执行一步规则打法。await autoAsync(state, {signal}) 适用于全部打法。每次成功都会返回本步事件。暂停、手动出牌或 AbortSignal 取消都会让旧结果失效。
- 模型不可用时，调用方可以重试，或在玩家选择后调用 fallback(state) 执行一步普通策略。该操作不改变已保存的模型偏好。
- hint(state, index) 按顺序循环给出合法牌组。没有牌可压时返回空数组。
- pause(state) 暂停，pause(state, false) 恢复。save(state) 返回版本化的普通对象，restore(data) 兼容该对象和 JSON 文本。读档时根据发牌编号重新发牌，逐步验证历史操作，重新计算身份、名次和积分。
- Node.js 22 可在本目录执行 node test.mjs。默认三种规则难度各 128 局全自动对局，再模拟 128 局由座位 0 手动操作的对局。无需安装依赖。
- node test-onnx.mjs 验证异步结果取消、模型异常与回退、超长候选拆分、隐藏手牌隔离，无需加载模型。
- node test-models.mjs "path/to/a3-3d" 使用原项目已安装的 onnxruntime-node 和本游戏 models 目录的 1 个模型。追加 --golden "path/to/fixtures" 可为每个模型导出一份本地对照数据，内容为固定模拟牌局的输入和输出。此脚本只用于开发检查。
