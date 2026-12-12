<p align="center">
  <img src="assets/app-icon/figcraft-128.png" width="84" alt="FigCraft">
</p>
<h1 align="center">FigCraft 个人版</h1>
<p align="center">从第一张画板到一份可编辑的多页 PDF</p>
<p align="center">
  <a href="https://github.com/cybershenyi/figcraft/releases/download/v0.20.1/FigCraft-macOS-arm64.zip"><b>下载 macOS · Apple 芯片</b></a>
  &nbsp; · &nbsp;
  <a href="https://github.com/cybershenyi/figcraft/releases/download/v0.20.1/FigCraft-Windows-x64.zip"><b>下载 Windows · x64</b></a>
  &nbsp; · &nbsp;
  <a href="https://github.com/cybershenyi/figcraft/releases/tag/v0.20.1">发行说明</a>
</p>

这是基于 [FigCraft](https://github.com/storytold/figcraft) 的独立个人分支，专门为中文排版、批量改稿和多画板交付做了调整。首个正式版 **0.20.1** 由本仓库独立维护和发布。

<p align="center"><img src="docs/images/art-form-series.png" width="100%" alt="用 FigCraft 绘制的三张设计展海报，分别以潮汐、回声和轨道为主题"></p>
<p align="center"><sub>FORM / 27 · 三张海报由文字、圆形和线条组成。<a href="examples/Form.figcraft">下载可编辑示例</a>，试着换一组标题和日期。</sub></p>

## 在同一组海报上试试

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/shot-personal-match.png" width="100%" alt="选中不同画板上使用相同字体的图层">
      <h3>一次选中同类图层</h3>
      选一个标题，打开「编辑 → 选择所有相同 → 字体」。还可以按属性、填充、描边、效果、文本属性、实例或变体匹配。用查找跳转时，画布会尽量保留周围的内容。
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/shot-personal-fill.png" width="100%" alt="将三行新日期分别填入三张海报">
      <h3>把表格的一列贴进设计稿</h3>
      选中三个日期，右键打开「插件 → 怀念手动填充的苦日子」。粘贴一列数据，核对从上到下、同排从左到右的顺序，再点「填充」。整批修改可以一次撤销。
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/shot-personal-transform.png" width="100%" alt="在变形面板预览水平和垂直斜切">
      <h3>给标题一点倾斜</h3>
      在「对象 → 变形」中调节水平和垂直角度，斜切后仍能改字。自由变形、透视和网格变形适用于单个图层或组，应用后生成位图，默认保留原件。
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/shot-personal-export.png" width="100%" alt="选择三张画板并从导出区域合并为 PDF">
      <h3>按交付顺序合成一份 PDF</h3>
      框选画板，在右侧「导出」里调整页序，点「合并导出 PDF」。一页一个画板，保留可编辑文字。常规纯色居中描边可使用 PDF 原生指令，需要更小的文件时可勾选有损照片压缩。
    </td>
  </tr>
</table>

## 常用操作

| 想做什么 | 操作 |
| --- | --- |
| 做一个随文案伸缩的按钮 | 选中文字，或文字与紧邻其下的背景矩形，按 **Shift + A** |
| 切换中英文或放大界面 | 点右上角语言按钮或缩放百分比。界面大小与画布倍率独立 |
| 找到同名同类型的图层 | macOS 按 **⌥⌘A**，Windows 按 **Ctrl + Alt + A** |
| 连续导出 SVG | 设置一次文字轮廓、简化描边等选项，切换画板后继续沿用 |
| 用本地 AI 协助编辑 | 查看 [MCP 接入说明](docs/mcp.md)。自动化访问仍受指定目录限制 |

## 安装与使用

- **macOS**　解压后将应用拖到「应用程序」。此包面向 Apple 芯片，使用本地签名，未经 Apple 公证。
- **Windows**　解压整个文件夹，运行 `figcraft.exe`。这是 x64 便携版，未进行商业代码签名。
- **导出文字**　缺失字体或特效无法保留真实文字时，合并导出会提示检查相关图层。编辑器中新增字形可能需要安装完整原字体。
- **版本更新**　个人版请从[本仓库的 Releases](https://github.com/cybershenyi/figcraft/releases) 获取。建议先备份重要设计文件。

## 从源码构建

使用稳定版 Rust 和对应平台的原生编译工具。在源码仓库旁检出 [craft-fonts](https://github.com/storytold/craft-fonts/tree/24784f1552471dad877558495d2f3acfc50430c5)，即可使用与发行包一致的字体输入。

```sh
cargo build --locked --release -p figcraft -p figcraft-cli
```

[上游项目介绍](README.upstream.md) · [开发文档](docs/architecture.md) · [贡献者](docs/contributors.md) · [素材与字体来源](ATTRIBUTION.md)

感谢 FigCraft 原作者及社区。源代码采用 [MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE) 双许可。品牌、字体及第三方素材遵循各自许可，详见 [NOTICE](NOTICE)。
