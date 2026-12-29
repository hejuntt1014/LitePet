# 本地验证

## 默认检查

在 Windows x64 的开发目录中运行

```powershell
cargo test --locked --workspace
cargo run --locked -- --smoke
```

第一条命令覆盖养成、存档、图像、模型服务和桌面互动。第二条命令在独立临时存档中打开离屏 GPUI 窗口，浏览各页面和主题，并打开独立的小游戏气泡。可加 `--panel-only` 只查看主窗口。调试构建开启 `qa-capture` 功能后，`--capture` 可将原生界面截图写入 `target/qa/house`。

## 启动与资源占用

在交互式 Windows 桌面上使用 PowerShell 7 运行

```powershell
cargo test --locked --bin litepet app::measurement::launch_and_reopen -- --ignored --exact --nocapture
.\scripts\measure.ps1 -Offline
```

启动测试使用临时存档验证首次打开、已有存档、登录启动和重复启动。它检查首次桌宠不可见、手动打开主窗口、重复登录启动不抢焦点，以及手动再次打开时恢复最小化的原页面。调试版的启动项操作限定在独立目录。

资源测试在主屏同尺寸的离屏窗口中运行 Release 优化的程序。每项都使用新的临时存档和临时文件夹。桌宠和壁纸都在屏幕外绘制，不接管资源管理器或读取实际桌面文件。请保持会话已解锁。

默认采样 `pet`、`wallpaper` 和 `both`。`groups` 加入 25 个示例文件。`house` 只打开主窗口，`closed` 记录收起到托盘后的占用，`panel` 同时播放壁纸和显示主窗口。`native` 和 `native_full` 分别测量和标准模式同分辨率、与显示器物理像素相同的 GPUI 海上电车场景。两者仅用于比较渲染开销，不挂接真实桌面。

每项默认预热 15 秒，采样 60 秒。`-Warmup` 和 `-Seconds` 可调整时长。`-Offline` 要求已缓存构建依赖。`target/measure` 中的 JSON 汇总及分项 CSV 包含进程树、CPU、工作集和提交内存。帧率由画布的实际绘制次数和经过时间计算，含预热。详见[资源占用](resources.md)。

## 联网天气

默认测试通过本机 HTTP 服务模拟城市、IP 定位和预报请求。`cargo test --locked --bin litepet weather::tests::resolve_and_fetch_public_weather -- --ignored --exact` 会单独运行联网测试。它访问 ipwho.is 获取公网 IP 对应的近似位置，并向 Open-Meteo 查询该位置的天气。测试使用内存状态，不打开桌面窗口，不输出地址、城市名和坐标。

## 游戏气泡与音效

默认冒烟检查验证小游戏在同一个气泡组件内显示、收起、展开和续局。在可以播放声音的交互式 Windows 桌面上，还能用下列命令验证实际的 WebView2 播放状态。测试会播放游戏音效和角色提示音。输入只发送到本次测试的游戏窗口，不使用系统键鼠、麦克风或系统录音，也不会修改音量。

```powershell
cargo run --locked -- --smoke --exercise-sound
```

## 主窗口与壁纸

默认的 `--smoke` 只查看壁纸预览。还可以在运行 Windows 资源管理器的交互式桌面执行以下测试。

```powershell
cargo run --locked -- --smoke --exercise-wallpaper
cargo run --locked -- --wallpaper-smoke
cargo run --locked -- --organizer-smoke
```

第一条在屏幕外操作壁纸的应用、暂停、继续和关闭按钮。第二条会在桌面图标后临时播放壁纸，检查显示范围、逐帧更新、暂停恢复和窗口释放。第三条使用临时文件和离屏桌面验证拖动、缩放、文件操作和天气切换。这些选项只在调试版中提供。

在已装有 Playwright 和 Chromium 的开发环境，可以用 `node scripts/wallpaper-test/check.cjs --gallery --perf` 离线检查所有主题的动效、缩放、暂停和互动。此测试不占用系统桌面。详见[渲染测试说明](../scripts/wallpaper-test/README.md)。

运行 `node scripts/wallpaper-test/organizer.cjs` 可模拟图标布局、选中、拖动、键盘、搜索和窄屏操作，不读写系统桌面或剪贴板。A3 的断网对局、特殊牌型、音效解码和本地模型测试见[小游戏验证说明](../assets/games/a3/README.md)。

## 可选的付费测试

`studio::live::live_provider` 默认跳过。仅在愿意承担相应模型费用时手动运行。每个测试任务使用虚构资料。接口凭据从环境中读取，测试不会查询日常宠物存档。

```powershell
$env:LITEPET_LIVE_PROVIDER = 'openai'
$env:LITEPET_LIVE_TEST = 'chat'
cargo test --locked studio::live::live_provider -- --ignored --exact --nocapture
```

服务可选 `openai` 或 `qwen`。任务用英文逗号隔开，按顺序执行。

| 任务 | 调用 |
| --- | --- |
| `chat` | 一次短对话，校验离线习惯 |
| `agent` | 以完整宠物角色进行两轮对话，中间重新打开临时存档 |
| `household` | 一次虚构的领养心愿，校验两种外观提案，不绘图 |
| `game` | 一次离线小游戏生成，校验本机安装和加载，不执行生成的页面 |
| `portrait` | 一次透明立绘 |
| `alpha` | 对已有原图发起一次透明编辑 |
| `idle,right,left,wave,jump,failed,waiting,think,review` | 已有立绘后，每排动作一次 |
| `package` | 用已保存的完整素材执行本机孵化、导出、导入和可见像素校验，不访问模型 |

原始响应与验证后的素材位于 `target/provider-qa` 或 `target/qwen-qa`。已有原图会直接复用。透明编辑保存独立结果。不要把密钥放在命令行、源码、测试夹具或仓库中。

仅当需要检验本机凭据读写时，可运行以下单独测试。它生成一个随机的 localhost 测试地址，写入并清除临时测试项，不连接网络。

```powershell
cargo test --locked provider::tests::windows_credentials_round_trip -- --ignored --exact
```
