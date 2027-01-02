# 架构说明

## 总览

Typora Rune 编译成一个原生可执行文件，主要模块如下。

```text
main.rs                 Rune AppSpec、窗口生命周期和启动入口
app.rs                  State、文档工作流与应用协调
app/                    块编辑、格式化、持久化、未保存确认与测试
commands.rs             全局快捷键和命令分发
domain/
  document.rs           文档、工作区命中、视图和退出类型
  formatting.rs         FormatAction 和富文本范围类型
  history.rs            撤销快照
  preferences.rs        偏好模型
markdown/blocks.rs      Markdown 块解析和富文本标记转换
services/               文件、工作区、图片和导出服务入口
export/                 HTML、PDF 和语法高亮模块
ui/                     页面壳、菜单、编辑器、侧栏、弹窗和设置
platform/macos.rs       macOS 原生菜单、标题栏和状态栏配置
theme.rs                应用主题与排版常量
fixtures/               帮助文档、测试及无头调试场景的示例文件
```

Rune 是外部依赖。普通依赖、测试依赖和上游工作区包使用同一 Git 提交，清单、锁文件与 `.rune-pin.json` 一起维护。应用通过公开 API 使用窗口、`El`、`TextEdit`、`Markdown`、`ImageCache`、`Tx` 和 `App` 钩子。升级时按[升级流程与排障](RUNE_UPGRADE.md)核对。

## 启动与窗口生命周期

1. `main()` 先处理 `--version` / `--export-html` / `--export-pdf`；普通启动进入 Rune。
2. 应用从一张未命名空白页启动，根据 prefs.ini 恢复真实文件夹和选中文档。草稿按路径匹配，保留自己的存储 ID。直接打开文件时替换空白占位页，保留恢复的草稿。
3. `ui::view` 根据当前状态和窗口上下文生成 Rune 组件树。
4. `commands::on_key` 处理全局快捷键，编辑控件内的文字输入仍走 Rune `TextEdit`。
5. 当前窗口关闭：已使用 `on_close_request` / `on_quit_request` 拦截脏文档退出；确认层复用保存、不保存、取消路径。
6. `TYPORA_RUNE_HOME` 可覆盖应用数据目录（测试/隔离运行）；`cfg(test)` 且未设置环境变量时 `app_data_dir()` 返回 `None`，单元测试不写真实用户配置。

## 文档模型与编辑模式

- `Doc { id, title, path: Option<PathBuf>, text: rune::TextEdit, dirty }`：文档的规范文本仍是原始 Markdown 字符串。
- `ViewMode::Live` 由 `app/live_edit.rs` 和 `ui/editor.rs` 选择编辑表面。连续写作、多空行正文和跨段选区使用文档 `TextEdit`，以原文 UTF-8 字节定位。行内强调的显示范围由解析器给出，编辑时展开当前标记，退出后隐藏。
- 结构化文档使用 Rune `Markdown`。单击通过排版结果定位光标，拖选在释放指针时将选区两端和方向交给编辑器。可无损往返的段落使用 `block_visual`，其他块使用 `block_edit` 原文。切换段落时先按源码偏移重新定位，前一次编辑可能已改变块数。
- 空白行没有语法树节点。保留结构块间真实的空行位置，点击间隙时挂载空段落，上下键仅在 Rune 判断光标位于视觉行边界后交接。正文两侧独立接收点击并保留编辑结果，不把页边留白映射到最近的字。
- `Ctrl+Enter` 提交块，`Esc` 或点击页边退出编辑。隐式选词仅用于格式计算，完成后恢复插入光标。普通模式的 `Ctrl+A` 与菜单全选共用文档级入口。
- `ui/editor/source.rs` 直接编辑 `doc.text`，按字体、装饰和折行宽度计算逻辑行与视觉行位置。行号、当前行底色和文字在同一滚动容器中。源码模式不持久化侧栏折叠，格式快捷键在输入框和全局分发前拦截。
- `apply_format` 识别已有标记和当前词，格式命令保留原有 Live / Source 模式。完整的跨块富文本编辑仍待验证。

## 模式解析

`markdown_blocks(text)` 扫描顶层块（fence/heading/rule/quote/table/list/paragraph），返回字节区间；`block_kind`、`outline()`、滚动 spy、源码偏移定位共用它。

- ATX `#` 与 Setext `===`/`---` 均进入大纲；fence 内标题被排除。
- `extensions::parsed_headings` 提供大纲、目录和锚点标题。`plain_outline_title` 为文件摘要和清除格式提取行内文字。
- 整篇与分块预览、查找和选区映射共用 `State::markdown_dialect`。显式的行内 `<br>` 触发换行，普通软换行仍由用户偏好决定。脚注与提示框沿用应用的源位置转换和跳转逻辑。
- 源码范围、富文本、表格和导出使用 `src/markdown/mod.rs` 中的选项，显式启用双波浪线删除线和紧跟段落的表格。表格编辑只接收真实单元格，HTML 保留短行的补空列。

## 撤销/重做

- `HistorySnapshot` 保存活动文档文本、选区和块编辑状态；`undo_stack` / `redo_stack` 上限 200，`undo_observed` 记录最近已知状态。
- 文本输入变化通过 `record_history_change`；程序化编辑在修改前 `push_undo_checkpoint`，修改后 `observe_history`。
- `push_undo_checkpoint` 以“当前快照是否已是撤销栈顶”去重，使“Undo 后执行新命令”仍可再次 Undo。
- `settle_format_history` 在格式命令无变化时回滚冗余检查点。
- 限制：历史是应用级快照，不是 Rune TextEdit 原生撤销栈的完全替代；选区/输入法组合边界仍可能不一致，需在重做编辑模型时一并统一。

## 偏好与数据目录

- 默认 Windows `%APPDATA%\TyporaRune\prefs.ini`；可用 `TYPORA_RUNE_HOME` 覆盖。
- 草稿：`drafts/<doc-id>.md` + `.meta`（title/path/timestamp）；启动恢复 dirty 文档；`Ctrl+W` 保存/丢弃时清理对应草稿。
- `StoredPrefs` 纯文本 `key=value`，未知/损坏值回退默认。主要键：主题、侧栏、活动文档、窗口 placement、workspace、图片策略/占位符/转义、编辑器字号/行距、导出纸张/边距/目录/自动创建、最近文件/目录/导出。
- `apply_prefs` 恢复最近列表时清理不存在的文件/目录。

## 图片链路

- `image_sources(text)` 提取本地 Markdown 图片源；`load_doc_images` 用 `ImageCache` 解码并注册到 `State.images`（键为 Markdown 原始 src）。
- `resolved_image_folder`：YAML `typora-copy-images-to` 优先于全局模式；展开占位符；相对路径基于文档目录规范化；不存在时自动建目录或弹“创建目录并继续”。
- `insert_image_path_inner`：复制、同名唯一化、相对路径（有 `typora-root-url` 时相对根目录）、`<…>` 转义、图片句柄就绪后插入 Markdown。
- 剪贴板 PNG → 临时 `image-<timestamp>.png` → 同一插入链路；拖入/粘贴图片文件同理。
- 加载与导出使用 `doc_image_root_dir` 解析本地 `typora-root-url`；`http(s)`/`data:` 根不视为本地目录。
- 风险：全部插入仍以字符串替换改写 `doc.text`；与 Ctrl+I 一样，未来应纳入统一编辑事务。

## 工作区与文件操作

- `open_folder` 借助 `services/workspace.rs` 一次扫描目录与 Markdown 文件。跳过隐藏、构建和依赖目录，最多深入 8 层，收集 300 篇不超过 4 MiB 的文档。文件树按完整相对路径记录折叠状态，空目录与同名子目录可独立操作。平铺列表显示文档摘要。
- 文件操作通过 `std::fs`；`context_*` 与 `active_*` 共享真实复制/重命名/删除/移动逻辑；`open_new_window` 启独立进程。
- `app/confirmation.rs` 统一处理关闭、退出和工作区切换。最后一篇确认前保留待丢弃文档的草稿，取消不会执行待处理操作。对话框保留进入前的段落编辑状态。
- `app/interaction.rs` 负责菜单失焦、弹窗取消、输入焦点恢复和结果列表导航。临时菜单在窗口失焦时收起。保存和退出确认使用独立的模态焦点范围。

## 侧栏与查找

文件和大纲分别使用独立的滚动区域。侧栏处理滚轮事件，未触发查找的滚动交给 Rune 继续处理，并保留后续滚轮事件的接收权。这样连续滚动到顶部后可以在下一次上滚打开查找。

大纲通过标题文本过滤条目，保留原始标题索引和文档位置。正文查找使用独立的查询和匹配状态。向下滚动关闭查找时消耗当前事件，避免下方列表跳动。

## 查找替换、快速打开和最近记录

- 实时预览按可见文字查找并映射回源码，源码模式直接查找原文。替换会记录历史。`F3` 和 `Shift+F3` 循环前进或后退。
- `quick_open_results` 按标题前缀、标题子串、路径子串、标题子序列、路径子序列稳定排序。路径子序列只在查询含路径分隔符时生效，避免从多个无关目录各取一个字母拼成“匹配”。
- 最近文件、目录、导出分别持久化；`normalized_path_key` 处理 Windows `\\?\` 与大小写；恢复/打开时清理失效项。

## 导出

- `export::markdown_to_html` 独立于 Rune 的 HTML 生成器（语义块/内联、主题 CSS、base64 图片）；`markdown_to_html_fragment` 供“复制为 HTML 代码”。
- `highlight_code` 是轻量词法器，支持 Rust/JS/TS/Python/JSON/Bash/PowerShell/CSS；未知语言完全转义；不是完整语法高亮器。
- `print_html_to_pdf` 找 Edge/Chrome，无头 `--print-to-pdf`；PDF 样式由 `@page{size;margin}` 控制，GUI 导出按偏好替换纸张/边距；CLI 静态导出固定 A4/默认边距。
- 可解析的公式生成 MathML，Mermaid 图表以嵌入式 SVG 输出。渲染成功后仍检查 `skipped_statements`，按图内行号在图注中列出经过 HTML 转义的遗漏语句。无法转换的内容保留源码。
- `print_preview` 生成临时 PDF 后用系统默认查看器打开；不是原生打印对话框。

## UI 与主题

- `ui/` 纯函数式构造组件，事件闭包直接改 `State`/调用 `Tx`。注意 `.on_press` 必须放在行容器的链内、命中区域需要 `.hit()`；模态遮罩/card 不应吞掉子控件事件。
- `theme.rs` 以主题 ID 作为唯一依据，默认 GitHub。Night 和深墨分别使用 `night` 和 `ink`，避免深色模式覆盖具体主题。v65 的配色可在“旧版配色”中选择。
- `export/style.rs` 从同一调色板生成 HTML 颜色变量。导出 PDF 时也把页面边距设为所选主题的背景色。
- 帮助菜单共享项目地址常量，离线指南在编译时嵌入程序。原生窗口、关于界面和打包图标以 `assets/logo/app.svg` 为设计源。

## 测试与调试

桌面运行时测试会向组件派发滚轮、点击和输入法事件。调试程序可以回放 `tests/headless/` 中的脚本并输出 PNG 和元素树。复现步骤见[测试方法](TESTING.md)。
