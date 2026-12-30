<div align="center">

<img src="docs/media/litepet.gif" width="100%" alt="LitePet — Xiaoke under an umbrella in the Winter Night wallpaper">

**Desktop pets · Live wallpapers · Desktop organizer**

[Download for Windows x64](https://github.com/hejuntt1014/LitePet/releases/latest/download/LitePet-windows-x64.zip) · [Release notes](https://github.com/hejuntt1014/LitePet/releases/latest) · [中文](README.md) · [Issues](https://github.com/hejuntt1014/LitePet/issues)

</div>

LitePet is a standalone Windows companion built with Rust and GPUI. Xiaoke can keep you company while you type, remind you to take a break and even adopt a little pet of her own. The built-in activities, animated backgrounds and desktop organizer work offline. You can use them without Hermes, a gateway or an API key.

<div align="center">
<img src="docs/media/typing.gif" width="21%" alt="Typing">
<img src="docs/media/eat.gif" width="21%" alt="Eating a snack">
<img src="docs/media/stretch.gif" width="21%" alt="Stretching">
<img src="docs/media/dance.gif" width="21%" alt="Dancing">
</div>

## First launch

1. [Download the ZIP](https://github.com/hejuntt1014/LitePet/releases/latest/download/LitePet-windows-x64.zip), extract it and run **LitePet.exe** on Windows 10 or 11 x64. Wallpapers and the desktop organizer default to WebView2. To opt in to experimental wgpu rendering, open **桌面壁纸 → 播放 → 渲染方式**. The default renderer and games use the [WebView2 runtime](https://developer.microsoft.com/microsoft-edge/webview2/).
2. The interface is in Chinese. Choose **桌面宠物 → 陪伴 → 在本机显示宠物** to show Xiaoke. Drag to move her, hold **Ctrl** and scroll to resize, or move the pointer over her head to pet her.
3. The wallpaper starts on the primary monitor and follows your theme. Select **桌面壁纸 → 关闭壁纸** to turn it off. Closing the main window sends LitePet to the system tray. Choose **退出 LitePet** to exit and restore your usual desktop.

## Live wallpapers

![Sea Train passing a lighthouse](docs/media/sea-train.gif)

Choose from [16 local scenes](docs/screenshots/wallpapers.jpg). The Sea Train scenes have seasonal scenery and shifting light. Simulate rain, snow, lightning and fog offline, or enable live weather for a city. [Watch the wallpaper reel](https://github.com/hejuntt1014/LitePet/releases/latest/download/LitePet-Wallpaper.mp4).

## Desktop widgets

In **桌面壁纸 → 组件**, select weather, clock, calendar, focus, system status, music, notes or pet status. Drag each widget in the preview to position it. Use the sliders for size and opacity. Enable **关闭壁纸时保留组件和收纳** to keep widgets and groups visible over a local copy of your Windows background when the live wallpaper is off.

## Desktop organizer

![Move and resize a group, then hover to open a submenu](docs/media/desktop.gif)

Enable **桌面壁纸 → 桌面收纳 → 收纳主屏图标**. Drag a title to move a group and its edges to resize it. Press **Ctrl + F** to search. Grouping changes the layout only. Dropping a file onto a real folder moves it on disk. Turn the organizer off to restore the system icons.

## Create a companion

[![Pet controls in the Winter Night theme](docs/screenshots/winter.png)](docs/screenshots/studio.png)

Xiaoke comes with 24 actions and 139 animation frames. Bring in a transparent portrait or a sprite sheet, or generate a character from a description. Each pet has its own memories, wardrobe and companions. Play Gomoku, tic-tac-toe or the four-player [A3 card game](docs/a3.md) offline.

**Settings → Model services (设置 → 模型服务)** lets you choose separate chat and image providers. LitePet supports OpenAI, Alibaba Cloud Model Studio and compatible APIs. Requests may incur charges. The selected provider receives the content needed for the request. Automatic screen capture and autonomous image generation are off by default.

Local data lives in `%LOCALAPPDATA%\LitePet`. Keys entered in the UI use Windows Credential Manager. Share a `.litepet` file with friends. Keep `.litebackup` archives private because they contain unencrypted personal records.

## Build

Install Rustup, Visual Studio C++ Build Tools and the Windows SDK on Windows x64. The repository pins Rust and includes the game frontend and model files.

```powershell
git clone https://github.com/hejuntt1014/LitePet.git
cd LitePet
cargo build --release --locked --bin litepet
.\target\release\litepet.exe
```

LitePet grew out of [Hermes Desktop Lite](https://github.com/hejuntt1014/hermes-desktop-lite). LitePet application code is [MIT licensed](LICENSE). The A3 game is separately copyrighted. Models, artwork, fonts and other third-party components have their own terms. See [NOTICE](NOTICE.md) before redistribution.
