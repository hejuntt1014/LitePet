# 茂名 A3 地主

游戏入口为 `index.html`，清单为 `game.json`。LitePet 在独立的沙箱中载入页面，注入 `bridge.js` 和 `a3-bridge.js`。页面资源、牌局规则、角色音效和本地模型均随应用提供。运行游戏无需 Node.js 或网络。

## 目录

- `web/src/` 包含 React 页面、原版牌桌舞台、扑克牌图集、角色、字体和台词。
- `web/core/` 包含界面使用的牌局类型与规则。
- `engine/` 提供规则策略、模型输入处理与存档校验。
- `models/` 是由 LitePet 原生宿主加载的 ONNX 文件。
- `cpu-test.mjs` 供浏览器集成测试使用。正式宿主通过本机推理桥处理请求。

## 构建

使用 Node.js 22.18 或更高版本，在本目录执行下列命令。依赖版本记录在 `web/package.json` 和 `web/package-lock.json`。脚本默认使用 `web/node_modules`。如果已有配套依赖，在脚本名后传入包含 `node_modules` 的项目路径即可，例如 `node web/build.mjs "<项目路径>"`。

```sh
node web/check.mjs
node web/build.mjs --candidate
node web/test.mjs --candidate
node web/build.mjs
```

`--candidate` 生成 `qa/candidate.html`，正式构建写入 `index.html` 和 `web/THIRD_PARTY.md`。重新编译 LitePet 可将该页面嵌入桌面应用。构建脚本会拒绝未列出的音频、外部脚本和运行时网络接口。

## 离线验收

测试使用本机 Chromium。可用 `CHROMIUM_PATH` 指定可执行文件。浏览器不使用个人资料，所有牌局使用测试种子或独立的临时存档。截图保存在 `qa/react/`。

```sh
node web/test.mjs
node web/test-audio.mjs
node web/test-playback.mjs
node web/test-cpu.mjs
```

- 操作测试覆盖选角、电脑打法、拖选、理牌、出牌、暂停、存档、托管、结算及回放。
- 音频测试检查嵌入媒体和所有台词切片，通过浏览器离线上下文解码。
- 播放测试用鼠标点击设置、选牌和报牌，检查音效、人声与最终输出的非零电平，并验证隐藏、静音和音频上下文关闭后的恢复。测试只测浏览器音频信号，不读取系统设备或更改系统音量。
- CPU 测试使用正式 A3 消息桥，由测试父页面调用本地 ONNX Runtime。可用 `--engine=rl` 限定打法。
- 可用 `node web/build.mjs --qa` 生成单独的 `qa/react.html`。它导出测试用状态接口。传入带有 `e2e/scenes.js` 的配套 A3 工程目录执行 `node web/compare.mjs "<项目路径>"`，可检查三种窗口尺寸下的五张牌局面。正式包不导出该接口。

## 许可

运行时依赖及资源说明见 `web/THIRD_PARTY.md`，构建和测试工具见 `TOOL-LICENSES.md`。A3 项目代码、角色美术、录音和模型的权利归各自权利人所有。
