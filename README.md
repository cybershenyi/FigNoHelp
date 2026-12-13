# Fig不求人 · FigNoHelp

这是我做的「不求人系列」（NoHelp）里的设计工具。我从 [FigCraft](https://github.com/storytold/figcraft) 0.20.0 拉了个分支，按自己的习惯改了改。0.20.1 是我做的第一个正式版。

起因很简单。我平时做完一组画板，想导出一份文字还能编辑的 PDF，得先把画板一张张导成 SVG，再用别的工具合并。来回折腾了不少次，干脆把这一步做到软件里了。现在选中画板，排好顺序，就能直接导出一份多页 PDF。图片多的话，还可以勾选压缩，文件能小一些。

现在 Mac 上也能直接把 PDF 拖进画布了。导入后每页一个画板，能识别的文字可以接着改。遇到字体替换或图形显示问题，可以点导入报告里的提示，跳到画板上检查。左上角的按钮能随时隐藏黄色标记。

顺手也改了几个自己常用的地方。

- 调了一下滚轮缩放，滚快了也不容易突然放大一截。查找下一个结果时，还能看到旁边几行字。
- 界面换成了系统字体，右上角可以切换语言、调整界面大小。Mac 上的菜单也挪到了屏幕顶部。
- 可以一口气选中字体、填充或描边相同的图层。选中文字按 **Shift + A**，就能做个跟着文字长短变宽变窄的按钮。
- 加了斜切，文字斜着排也能继续改字。
- 从 WPS 复制一列，选中几个文本图层，右键就能一行填一个。

主要是自己用，碰到不顺手的地方，有空就改改，日常使用替代 Figma 应该没啥问题了（另外也想每个月省💲20😁）。欢迎提出意见，一块讨论。

## 下载

[Mac 0.20.2（Apple 芯片）](https://github.com/cybershenyi/FigNoHelp/releases/download/v0.20.2/FigNoHelp-macOS-arm64.zip) · [Windows 0.20.1（x64）](https://github.com/cybershenyi/FigNoHelp/releases/download/v0.20.1/FigCraft-Windows-x64.zip)

Mac 解压后打开 FigNoHelp.app，中文系统显示「Fig不求人」。这个版本用了本地签名，还没有经过 Apple 公证。Windows 版暂时还是原来的 FigCraft，完整解压后运行 figcraft.exe，未签名。

感谢 FigCraft 原作者和贡献者。

[原项目介绍](README.upstream.md) · [MCP 接入](docs/mcp.md) · [素材和字体来源](ATTRIBUTION.md) · [MIT](LICENSE-MIT) / [Apache-2.0](LICENSE-APACHE) · [NOTICE](NOTICE)
