# Typora Rune

Typora Rune 是一款用 Rust 和 [Rune](https://github.com/anomalyco/rune) 构建的原生桌面 Markdown 编辑器。在同一窗口里管理本地文件、按标题浏览长文，或切换到源码精修排版。日常写作可以离线完成。

**[下载最新版本](https://github.com/xue-ding-e/typora-rune/releases/latest)**　·　[CNB 下载](https://cnb.cool/xue-ding-e/typora-rune/-/releases)　·　[快速入门](fixtures/quick-start.md)　·　[更新记录](CHANGELOG.md)　·　[反馈问题](https://github.com/xue-ding-e/typora-rune/issues)

![Typora Rune v65 的深墨主题，左侧是章节大纲，右侧是带插画和任务清单的游记](docs/images/editor-v65.png)

## 开始写作

**Windows x64** 下载文件名以 `Windows-x64.exe` 结尾的程序，双击打开。**Linux x64** 下载以 `Linux-x64` 结尾的程序，赋予执行权限后运行。校验方式见[发布说明](docs/CI_CD.md)。

第一次启动会打开空白文档。直接输入文字，按 `Ctrl+S` 保存，或按 `Ctrl+Shift+O` 打开一个已有的 Markdown 文件夹。想试试上图中的游记，可以打开仓库中的[示例工作区](fixtures/workspace-demo)。

| 要做的事 | 操作 |
| --- | --- |
| 在当前文档查找 | 在“文件”列表顶部向上滚动，或按 `Ctrl+F` |
| 只筛选标题 | 点击“大纲”，在列表顶部向上滚动，输入标题中的文字 |
| 退出侧栏查找 | 向下滚动一次，或按 `Esc` |
| 搜索整个工作区 | `Ctrl+Shift+F` |
| 在实时预览和源码之间切换 | `Ctrl+/` |
| 重新打开刚关闭的文档 | `Ctrl+Shift+T` |

长列表会先滚到顶部。再向上滚动才打开查找。退出大纲查找后，所有标题都会重新显示，正文查找词保持不变。

## 编辑和导出

- **编辑**　支持行内样式、标题、列表、任务、表格、代码块、链接、图片、公式和 Mermaid 图表。点击段落即可编辑，复杂语法可以直接修改源码。
- **文档**　支持文件树、最近访问、草稿恢复、查找替换、正则匹配和未保存确认。草稿存放在本机，重要修改请及时保存到原文件。
- **阅读**　提供深墨、素白、暖纸、青苇和浅蓝五套主题，可调整正文字体、字号和行距。
- **导出**　HTML 支持嵌入本地图片、MathML 和 SVG 图表。导出 PDF 需要本机安装 Edge 或 Chrome。Word 和 EPUB 导出需要带内嵌数据的 [Pandoc](https://pandoc.org/installing.html)。

## 从源码运行

Windows 开发环境需要 Rustup、MSVC C++ 生成工具和 Windows SDK。工具链和依赖版本见 [rust-toolchain.toml](rust-toolchain.toml) 与 [Cargo.lock](Cargo.lock)。

```powershell
git clone https://github.com/xue-ding-e/typora-rune.git
Set-Location typora-rune
cargo test --locked
cargo run --release --locked
```

本地生成带示例文档的 Windows 便携包可运行 `.\scripts\package.ps1`。脚本会把带版本号的目录、ZIP 和校验文件写到 `dist`。在 Linux 上构建及 macOS 本地打包见[构建与下载](docs/CI_CD.md)。

## 文档与项目说明

[快捷键](fixtures/shortcuts.md) · [架构](docs/ARCHITECTURE.md) · [验证记录](docs/EVIDENCE.md) · [测试方法](docs/TESTING.md) · [已知限制](docs/HANDOVER.md) · [路线图](docs/ROADMAP.md) · [贡献指南](CONTRIBUTING.md)

Typora Rune 是独立开发的社区项目，与其他同名或近似名称的软件没有官方隶属或授权关系。项目尚未指定开源许可证。第三方组件与数据的声明见[第三方声明](THIRD_PARTY_NOTICES.md)。
