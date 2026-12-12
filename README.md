# Fig不求人 · FigNoHelp

这是我做的「不求人系列」（NoHelp）里的设计工具。我从 [FigCraft](https://github.com/storytold/figcraft) 0.20.0 拉了个分支，按自己的习惯改了改。0.20.1 是我做的第一个正式版。

起因很简单。我平时做完一组画板，想导出一份文字还能编辑的 PDF，得先把画板一张张导成 SVG，再用别的工具合并。来回折腾了不少次，干脆把这一步做到软件里了。现在选中画板，排好顺序，就能直接导出一份多页 PDF。图片多的话，还可以勾选压缩，文件能小一些。

顺手也改了几个自己常用的地方。

- 调了一下滚轮缩放，滚快了也不容易突然放大一截。查找下一个结果时，还能看到旁边几行字。
- 界面换成了系统字体，右上角可以切换语言、调整界面大小。Mac 上的菜单也挪到了屏幕顶部。
- 可以一口气选中字体、填充或描边相同的图层。选中文字按 **Shift + A**，就能做个跟着文字长短变宽变窄的按钮。
- 加了斜切，文字斜着排也能继续改字。
- 从 WPS 复制一列，选中几个文本图层，右键就能一行填一个。

主要是自己用，碰到不顺手的地方，有空就改改，日常使用替代 Figma 应该没啥问题了（另外也想每个月省💲20😁）。欢迎提出意见，一块讨论。

## 下载 0.20.1

[Mac（Apple 芯片）](https://github.com/cybershenyi/figcraft/releases/download/v0.20.1/FigCraft-macOS-arm64.zip) · [Windows（x64）](https://github.com/cybershenyi/figcraft/releases/download/v0.20.1/FigCraft-Windows-x64.zip)

0.20.1 发布时还叫 FigCraft，下载后看到旧名字是正常的。Mac 解压后打开 FigCraft.app。Windows 请完整解压，再运行 figcraft.exe。Mac 版用了本地签名，未经 Apple 公证，Windows 版未签名。

感谢 FigCraft 原作者和贡献者。

[原项目介绍](README.upstream.md) · [MCP 接入](docs/mcp.md) · [素材和字体来源](ATTRIBUTION.md) · [MIT](LICENSE-MIT) / [Apache-2.0](LICENSE-APACHE) · [NOTICE](NOTICE)
