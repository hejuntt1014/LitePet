# 动态壁纸离线回归测试

从 LitePet 仓库根目录运行。

```sh
node scripts/wallpaper-test/check.cjs
node scripts/wallpaper-test/check.cjs --gallery --perf
node scripts/wallpaper-test/organizer.cjs
```

脚本从自身路径向上定位仓库。此目录可整体放在仓库内的其他位置，命令中的脚本路径随之调整。

## 本地依赖

- Node.js 18 或更新版本。
- 已安装 Playwright 1.45 或更新版本及与之匹配的 Chromium。可使用 `playwright`、`playwright-core` 或 `@playwright/test`。如果它们不在项目的模块查找路径内，可通过 `NODE_PATH` 指定本机已有的模块目录。使用单独安装的 Chromium 时，设置 `WALL_TEST_CHROMIUM` 为可执行文件路径。
- 已安装本仓库指定的 Rust 工具链，且本地 Cargo 缓存包含 `chrono`、`serde_json`、`base64` 及其依赖。测试仅执行 `cargo run --offline` 编译一个导出素材的控制台程序。

脚本不安装依赖。Chromium 使用无界面离线环境，拒绝 HTTP 请求，禁用 Service Worker。所有数据均来自仓库。测试不启动 LitePet 原生窗口，不挂接 Explorer，不操作系统壁纸，也不调用模型服务。

## 覆盖范围

1. 直接调用 `src/themes.rs`、`src/train.rs` 和 `src/wallpaper/document.rs` 导出内置素材、独立壁纸页和桌面整理页。
2. 对全部主题检查真实画布像素变化、暂停、恢复及静态显示。验证快速换图、损坏图片回退、暂停加载、竖屏重排、资源释放和 125% 缩放下的鼠标视差。使用浏览器虚拟时钟对比有无指针时的同一动画帧。
3. 主窗口和壁纸预览使用 [GPUI 离屏测试](../../docs/testing.md#主窗口与壁纸)。
4. `--perf` 使用 1920×1080 的视口和两倍缩放，分别测量高清、标准和节能模式的实际画布尺寸及帧率，并检查自定义上限。测量值受浏览器和机器负载影响。帧率上限是约束，测试不承诺固定吞吐量。
5. `organizer.cjs` 通过 25 个测试文件验证滚动、格子、搜索、拖动、选择、重命名、工作区缩放和桌面消息。
6. 用 100%、125% 和 175% 三种比例渲染纹理测试图，分别比较格子两侧和中央的像素，检查水滴折射、折叠和滤镜释放。以纯色背景检查两侧边缘是否有白线，在边角悬停时核对光标和画面像素。另测八方向缩放、精确尺寸、自由移动、吸附、单格外观、散放图标和重启。

## 像素对照

在参考版本和待测版本分别运行 `check.cjs`。将参考版本在 `target/qa/wall-rendered` 导出的 `wallpaper.html` 和 `scenes.json` 放到待测仓库的 `target/qa/reference` 目录中。两次导出应使用同一天的素材，参考页面须来自可信源码。在待测版本的根目录运行

```powershell
node scripts/wallpaper-test/compare.cjs ./target/qa/reference
```

测试固定时间、随机序列和指针位置，对照画布尺寸、绘制次数和合成后的屏幕像素。它覆盖 16 个主题、四组视口与缩放比例，交替使用三种画质。三条电车线路还分别测试晴、多云、雨、雷雨、雪、雾。任一画面的像素有差异时测试失败，详情见 `target/qa/wall-rendered/comparison.json`。

## 结果

- `target/qa/wall-rendered/report.json` 包含运行状态、首帧耗时与可选性能结果。首帧统计从向已载入的离线页面传递主题起，到绘制首帧并完成像素取样为止。
- 加 `--gallery` 后，同一目录会生成各主题的 JPEG 截图、`sheet.jpg` 总览和三张 480 × 270 像素的 `desktop-*.jpg` 壁纸缩略图。
- `--reuse` 复用前次导出的页面与素材，适用于只改测试脚本时重复运行。修改主题素材、渲染器或预览文档后，应移除此选项重新导出。

原生 WorkerW 层级、桌面遮挡检测、会话锁定和显示器切换需要另行验证。此套测试只模拟它们发出的页面信号。
