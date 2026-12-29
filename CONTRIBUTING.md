# 参与 LitePet

欢迎在 [Issues](https://github.com/hejuntt1014/LitePet/issues) 用中文或英文分享复现步骤、主题创意和使用体验。

## 报告问题

请附上 LitePet 版本、Windows 版本、触发问题的操作和预期结果。显示问题请补充屏幕缩放比例与多屏布局。模型问题请给出服务商、模型 ID 和脱敏的错误信息。

不要上传密钥、凭据截图、真实聊天记录或 `.litebackup` 备份。截图前请检查桌面文件名和窗口标题。

## 本地开发

在 Windows x64 安装 Rustup、Visual Studio C++ Build Tools 和 Windows SDK。请先退出托盘中正在运行的实例，以免调试命令打开已有窗口。开发前建议备份自己的宠物。

```powershell
cargo run --locked -- --home
cargo run --locked -- --wallpaper
cargo build --locked --release --bin litepet
```

| 路径 | 用途 |
| --- | --- |
| [src/house](src/house) | 主窗口、设置与创建页 |
| [crates/litepet-core](crates/litepet-core) | 养成、行为、图集和模型回复 |
| [src/household](src/household) | 小伙伴的心愿与照料 |
| [src/wallpaper](src/wallpaper) 和 [ui](ui) | 壁纸、天气、桌面收纳 |
| [assets/games](assets/games) | 离线小游戏 |

请让每个 PR 聚焦一个问题。界面改动请附一张截图或短视频，注明涉及的主题、窗口大小和缩放比例。请在说明里写出实际检查过的内容和已知限制。

提交图片、模型、音效和字体时，请附来源和许可。项目的 [MIT 许可](LICENSE) 和 [独立素材条款](NOTICE.md) 分别适用。
