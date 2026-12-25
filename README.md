# 桌面水晶球 Desktop Snowglobe

把圣诞水晶球放到真实的桌面上。它铺在图标下面，**用鼠标就能抓着晃**：雪会飞，水会荡，旁边的萝卜卜还会挥着荧光棒跳过去敲一下。

![预览](docs/preview.webp)

## 下载

到[发布页](../../releases/latest)下载，免费使用。

| 系统 | 文件 | 第一次打开 |
|---|---|---|
| Windows 10 / 11 | `DesktopSnowglobe-Windows.zip`，解压后双击 | 程序没有买签名证书，出现蓝色提示时点「更多信息 → 仍要运行」 |
| macOS 12 以上（**还没在真 Mac 上试过**） | `DesktopSnowglobe-macOS.zip`，解压后拖进「应用程序」 | 到「系统设置 → 隐私与安全性」点「仍要打开」 |

程序没有窗口，图标在任务栏右下角（Mac 在屏幕顶部的菜单栏），右键或点一下可以：

- **位置**：默认自动，停在桌面空着的地方。Windows 上会看图标摆在哪里，图标多了少了、换了屏幕，几秒后自己慢慢挪过去；Mac 不让程序看图标的位置，就按图标在右边来摆。也可以固定在左、中、右
- **声音**：默认关着
- **可以拖动**：关掉就只看不玩
- **开机自动打开**
- **换掉萝卜卜**
- **退出**：原来的壁纸马上回来

程序不联网，也不收集任何东西。

## 我的电脑带得动吗

不需要好显卡。它会自己量显卡和处理器有多快，电脑慢就自动降低清晰度、减少雪花，先保证流畅。

| | 实测 |
|---|---|
| 显卡 | 在一块很弱的核显（AMD Radeon 2 核，锐龙 9000 系处理器自带）上，晃动时约 40 帧，没人碰时每秒 15 到 20 帧 |
| 内存 | 约 0.5 GB |
| 显存 | 约 0.3 到 0.4 GB，核显从内存里借 |
| 硬盘 | 约 17 MB |

桌面被窗口完全盖住时，画面自动停下来，不占显卡和处理器。笔记本用电池时会多费一些电，可以随时退出。

## 换掉萝卜卜

唯一可以改的就是它。萝卜卜和手边的荧光棒是一体的，换的时候一起换掉。

菜单里点「换掉萝卜卜」，会打开一个文件夹，放一张图片进去，马上就换成它，一样会跳、会去碰水晶球。

- 最好是透明背景的 PNG，站着的、完整的形象，高 500 到 1000 像素
- 想让它也拿着东西，就把东西一起画在图片里
- 普通照片也可以，会变成一张小卡片
- 把图片拿走，萝卜卜就回来

请只用你自己有权使用的图片。

## 源代码

这里公开的是程序的代码，外加一个很简单的示例水晶球。圣诞水晶球的模型、贴图、动作和音乐是我们原创的，**不在这个仓库里**，只在发布页的成品里。

它是怎么做到的：

- **Windows**：窗口放进桌面自己的图层里，夹在壁纸和图标之间，24H2 以后的新桌面结构和以前的都支持。图标上面还有一层几乎看不见的圆形窗口专门接鼠标，所以抓球时不会拉出系统的选择框。单击和双击会同时传给下面的图标。
- **macOS**：一个桌面层级的窗口显示画面，一个透明窗口接鼠标，只有鼠标在圆形区域里时才起作用。
- 画面用系统自带的浏览器内核显示（WebView2 / WKWebView），所以程序很小。

想看示例跑起来，装好 [Rust](https://rustup.rs) 后运行 `cargo run --release`。

已知的限制：只铺在主显示器上；Mac 上盖在球上的图标点不到，请把位置调开；Windows 需要系统自带的 WebView2（Windows 11 都有，Windows 10 一般也有）。遇到问题请到 [Issues](../../issues) 告诉我们。

## 许可

版权所有，保留所有权利。**可以免费用、可以看代码、可以换掉萝卜卜；其他部分不可以改，也不可以再发布。** 完整内容见 [LICENSE](LICENSE) 和 [ART-LICENSE.md](ART-LICENSE.md)。用到的开源组件见 [THIRD-PARTY.md](THIRD-PARTY.md)。

---

## In English

A Christmas snow globe on your real desktop, under the icons, that **you can grab and shake**. For Windows 10/11 and macOS 12+ (the Mac version has **not been tried on a real Mac yet**; reports are welcome). Get it from the [releases](../../releases/latest). Everything is in its tray / menu bar icon: position, sound, open at login, quit. By itself it stands in the free part of the desktop and moves when your icons or your screen change (on a Mac the places of the icons are not known, so it leaves the right side free). It never goes online and stops drawing while a window covers the desktop.

It does not need a strong graphics card: it measures your computer and lowers the detail by itself. On a very weak integrated GPU (AMD Radeon, 2 cores) it runs at about 40 pictures a second while you shake it. It takes about 0.5 GB of memory and 0.3 to 0.4 GB of graphics memory.

**Change Luobobu**, the carrot beside the globe: choose it in the menu and drop a picture into the folder that opens, best a PNG with a clear background. Luobobu and the glow stick belong together, so the picture replaces both. Take it away and they come back.

The source is public to read, not open source in the usual sense: use it for free, read it, change Luobobu, and leave the rest as it is. The models, textures, movements and music of the Christmas globe are our own work and are not in this repository. See [LICENSE](LICENSE).
