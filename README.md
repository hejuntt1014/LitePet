<div align="center">

<img src="docs/media/litepet.gif" width="100%" alt="LitePet · 冬夜主题，撑伞的小可酱和落雪">

**桌面宠物　·　动态壁纸　·　桌面收纳**

[![下载 Windows x64](https://img.shields.io/badge/Windows_x64-下载_LitePet-6554C0?style=for-the-badge&logo=github&logoColor=white)](https://github.com/hejuntt1014/LitePet/releases/latest/download/LitePet-windows-x64.zip)
[![版本](https://img.shields.io/github/v/release/hejuntt1014/LitePet?style=for-the-badge&label=Release&color=287893)](https://github.com/hejuntt1014/LitePet/releases/latest)
[![MIT](https://img.shields.io/badge/Core-MIT-397761?style=for-the-badge)](LICENSE)

[English](README.en.md)　·　[使用手册](docs/guide.md)　·　[壁纸演示视频](https://github.com/hejuntt1014/LitePet/releases/latest/download/LitePet-Wallpaper.mp4)　·　[反馈问题](https://github.com/hejuntt1014/LitePet/issues)

</div>

LitePet 把桌宠、动态壁纸和图标收纳放在了同一个 Windows 应用里。你可以只开壁纸，也可以让小可酱坐在开往云海的电车旁。

写代码时，小可酱会趴在窗口边敲键盘。休息时，你可以喂她吃点东西，或者跟她下一局五子棋。她有自己的作息、记忆和日记，还会许愿领养小动物。

**不用装 Hermes，不用启动网关，也不用先填 API 密钥。** 想聊天、画新宠物或教她新花样时，再接入你喜欢的模型。

<table>
<tr>
<td align="center" width="25%"><img src="docs/media/typing.gif" width="145" alt="小可酱敲键盘"><br>一起敲键盘</td>
<td align="center" width="25%"><img src="docs/media/eat.gif" width="145" alt="小可酱吃零食"><br>吃口零食</td>
<td align="center" width="25%"><img src="docs/media/stretch.gif" width="145" alt="小可酱伸懒腰"><br>伸个懒腰</td>
<td align="center" width="25%"><img src="docs/media/dance.gif" width="145" alt="小可酱跳舞"><br>跳一支舞</td>
</tr>
</table>

## 第一次见面

1. [下载 Windows x64 压缩包](https://github.com/hejuntt1014/LitePet/releases/latest/download/LitePet-windows-x64.zip)，解压后运行 **LitePet.exe**。
2. 打开 **桌面宠物 → 陪伴 → 在本机显示宠物**。小可酱已经住在这里，第一次启动默认隐藏，方便和其他桌宠一起使用。
3. 在她头上来回移动鼠标，试试摸头。按住拖动可以换位置，按住 `Ctrl` 滚动滚轮可以调大小。右键打开菜单。

> 首次启动时，动态壁纸会跟随外观主题，在主屏幕播放。只想养宠物？点 **桌面壁纸 → 关闭壁纸**。关闭主窗口会收进托盘，选择 **退出 LitePet** 即可恢复原桌面。

适用于 Windows 10 / 11 x64。动态壁纸和桌面收纳默认使用 WebView2，在「桌面壁纸 → 播放 → 渲染方式」可选 wgpu（实验性）。默认渲染和游戏气泡需要 [WebView2 运行时](https://developer.microsoft.com/microsoft-edge/webview2/)。主窗口使用 Rust + GPUI，桌宠使用 Win32。

## 动态壁纸 · 让电车开过桌面

<div align="center">
<img src="docs/media/sea-train.gif" width="100%" alt="海上电车经过风车和灯塔，海面倒映着车厢">
</div>

[16 套壁纸](docs/screenshots/wallpapers.jpg)随程序提供。海上电车和夜航有四季场景，能跟着本地时间从清晨开到夜晚。想看一场夏天的雪，也可以自己选季节和天气。

[浏览全部场景](docs/screenshots/wallpapers.jpg) · [天气小工具](docs/screenshots/weather.png) · [星夜电车](docs/screenshots/star.png) · [多屏与节能](docs/themes.md)

## 桌面组件

[![冬夜主题的原生桌面、收纳格子和组件](docs/screenshots/desktop-winter.png)](docs/themes.md#桌面组件)

打开 **桌面壁纸 → 组件**，可以按需放上天气、时钟、日历、专注、系统状态、音乐、便笺和宠物状态。在预览里拖动位置，独立调整大小与不透明度。想保留 Windows 背景，开启「关闭壁纸时保留组件和收纳」后关闭动态壁纸即可。[使用说明](docs/themes.md#桌面组件)

## 桌面收纳 · 把常用的东西放在手边

<div align="center">
<img src="docs/media/desktop.gif" width="100%" alt="在春樱壁纸上拖动应用格子，拉宽边角让图标重新排列，悬停展开新建菜单">
</div>

打开 **桌面壁纸 → 桌面收纳 → 收纳主屏图标**。把常用应用放一组，手边的文件放另一组。拖标题移动，拉边角改变大小，点标题旁的箭头收起来。可以选水滴玻璃、磨砂或纯色，单独调整每组图标的外观。

- **找文件**　按 `Ctrl + F` [搜索桌面](docs/screenshots/desktop-search.png)，也可以按格子筛选。
- **分组**　[右键桌面](docs/screenshots/desktop-menu.png)新建格子。把图标放进格子只改变布局，拖进真实文件夹则会移动文件。
- **收起**　关闭桌面收纳即可恢复系统图标，再开启时沿用上次的布局。

[收纳设置](docs/screenshots/grid-settings.png) · [深海主题效果](docs/screenshots/groups-night.png) · [操作手册](docs/themes.md#桌面收纳)

## 她的小屋

[![冬夜主题下的宠物小屋，包含状态、动作库、生活和大脑设置](docs/screenshots/winter.png)](docs/screenshots/winter.png)

**每只宠物都有自己的生活。** 给她取名字，定下口头禅，再给她换一套衣服。换装后，好感、记忆和小伙伴都还在。点开「生活」可以看看她许了什么愿，和她一起照顾新来的小动物。

| [从一句话或一张参考图开始](docs/screenshots/studio.png) | [一起养一只小伙伴](docs/screenshots/household.png) |
| :---: | :---: |
| ![创建宠物，选择像素、毛绒、黏土等画风](docs/screenshots/studio.png) | ![小伙伴的心愿和照料页面](docs/screenshots/household.png) |

内置小可酱有 **24 组动作、139 帧透明动画**。你也可以导入透明立绘、动作图集或 `.litepet` 文件。想把宠物送给朋友，导出分享包就好。`.litebackup` 是包含私人记录的个人备份，请留给自己。[查看文件格式](docs/format.md)

## 来玩一局

| [五子棋](docs/screenshots/gomoku.png) | [茂名 A3 地主](docs/a3.md) |
| :---: | :---: |
| ![宠物旁边的五子棋气泡](docs/screenshots/gomoku.png) | ![A3 地主四人牌桌](docs/screenshots/a3-table.png) |

五子棋、井字棋和 A3 地主都能离线玩。A3 有[六位角色](docs/screenshots/a3.png)，三位电脑牌友可以分别选打法。老江湖用本地 ONNX 模型出牌，小跟班、愣头青和透视眼用规则策略。

## 什么时候需要 AI？

| 想做的事 | 需要什么 |
| --- | --- |
| 养成、专注计时、提醒、小游戏、模拟天气、桌面收纳 | 离线可用 |
| 对话、读文件、用自然语言教习惯、创作小游戏 | 对话模型 |
| 生成新形象、换装、绘制新动作 | 生图模型 |
| 查询城市或显示实况天气 | 联网，无需 AI 密钥 |

在 **设置 → 模型服务** 分别配置对话和生图。可以混用 OpenAI、阿里云百炼和兼容接口，也可以接本机的兼容服务。[模型配置与用量](docs/guide.md#给宠物一个大脑)

> 试着对她说「我连续工作 50 分钟后，伸个懒腰，提醒我喝水。」保存为习惯后，计时和动作由本机执行。

存档位于 `%LOCALAPPDATA%\LitePet`。界面中填写的密钥由 Windows 凭据管理器保存。聊天、分析文件和绘图会把相关内容交给你选的服务，可能产生费用。自动截图、主动汇报和自主绘图默认关闭。[隐私和用量](docs/guide.md#隐私和用量)

## 从源码运行

在 Windows x64 上安装 Git、Rustup、Visual Studio C++ Build Tools 和 Windows SDK。仓库通过 `rust-toolchain.toml` 指定 Rust 版本，已经包含游戏前端和运行素材。

```powershell
git clone https://github.com/hejuntt1014/LitePet.git
cd LitePet
cargo build --locked --release --bin litepet
.\target\release\litepet.exe
```

[核心库](crates/litepet-core)负责养成、行为和图像处理。[小屋](src/house)是 GPUI 主窗口。[场景库](crates/litepet-scenery)负责原生电车场景。[桌面引擎](crates/litepet-desktop)负责 GPU 合成、玻璃折射和组件布局。[Windows 桌面层](src/wallpaper)处理显示器、输入和文件交互。

[参与开发](CONTRIBUTING.md) · [资源占用实测](docs/resources.md) · [提交建议](https://github.com/hejuntt1014/LitePet/issues/new)

## 许可与致谢

LitePet 源自 [Hermes Desktop Lite](https://github.com/hejuntt1014/hermes-desktop-lite)。感谢 GPUI、GPUI Component、Wry、Real-ESRGAN 和 ONNX Runtime 等项目。

LitePet 自有应用代码采用 [MIT 许可](LICENSE)。茂名 A3 地主、内置模型、字体和美术素材有独立的授权范围，再分发前请阅读 [NOTICE](NOTICE.md) 和 [A3 说明](assets/games/a3/engine/NOTICE.md)。
