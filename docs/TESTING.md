# 测试方法

## 依赖和 Rust 测试

升级 Rune 前后先从仓库根目录运行版本检查。使用 Python 3.11 以上，命令名按本机环境选择 `python` 或 `python3`。如何选择目标提交、刷新锁文件、处理失败见[升级流程与排障](RUNE_UPGRADE.md)。

```sh
python scripts/check_rune.py
python -B -m unittest discover -s tests -p test_rune_check.py
cargo check --locked --all-targets
cargo check --locked --all-targets --all-features
cargo test --locked
cargo test --locked -- rune_ mermaid_export
cargo test --locked interaction::
cargo test --locked interaction::document::
cargo test --locked sidebar_
cargo test --locked help_menu_uses_project_links_and_local_guides
```

`tests/test_rune_check.py` 在临时副本中注入平台依赖别名、过期补丁、传递依赖和离线锁定不一致，确认四种错误都会被拒绝。`src/app/startup_tests.rs` 使用 Rune 运行时派发点击、键盘、输入法和滚轮事件。`src/app/tests.rs` 主要覆盖文档、持久化、工作区和编辑操作。解析与导出模块也有独立测试。测试用临时配置目录和文档，不需要载入个人资料。

## 截图和交互回归

```sh
cargo build --locked
python scripts/headless_e2e.py
python scripts/headless_e2e.py --matrix
```

运行工具需要 Python 3 和可供 Rune 使用的图形后端。Linux 与 macOS 也可用 `./scripts/headless-e2e.sh`。必须先构建调试程序，单独运行 `cargo test` 不会更新回放程序。默认 release 构建忽略开发参数。不要使用 Python 的 `-O`，它会关闭断言。

```sh
python scripts/headless_e2e.py rune-markdown profile-night-draft blank-menu-escape
python scripts/headless_e2e.py page-italic page-source page-return page-select-all page-margin page-tooltip
python scripts/headless_e2e.py menu-hover-forward menu-hover-reverse menu-submenu-blur blank-menu-blur
python scripts/headless_e2e.py theme-github-default theme-night-file profile-night-existing profile-night-draft
python scripts/headless_e2e.py tree-nested-reveal tree-nested-create compact-replace compact-export
python scripts/headless_e2e.py sidebar-files-find sidebar-files-dismiss sidebar-outline-find sidebar-outline-dismiss
```

工具在 Cargo 目标目录中的 `headless-e2e` 写入 PNG、元素树和日志。每个脚本单独复制示例文件并创建临时配置目录。使用 `--rune-scene restored` 的场景从该目录加载偏好和草稿。带 `-restart` 的产物来自第二次启动。文件对话框由回放脚本提供返回值，原生系统窗口单独验证。

`rune-markdown` 在临时指南中写入中文、单/双波浪线、紧跟正文的表格与 `<BR />`。它使用 `--rune-scene=guide`，并在 `--` 后追加易混淆的参数。结果必须包含正确标题、独立段落和已换行的单元格。回放工具直接读取调试程序生成的树，同时验证视口、缩放和 PNG 文件。

普通场景使用 2115 × 1225 的逻辑视口，`compact-` 场景在 860 × 560、125% 缩放下运行。上述视口可用 `HEADLESS_WIDTH`、`HEADLESS_HEIGHT`、`HEADLESS_SCALE` 调整。`page-` 默认固定在 610 × 1030、125% 的窄视口，便于左右对照。用 `HEADLESS_AT` 可指定截图时间。固定坐标脚本依赖对应的基准视口。脚本结束后检查焦点、可交互的控件、颜色或写盘内容。新脚本需要在 `verify` 中提供结果断言，否则运行失败。

`--matrix` 使用固定的 1040 × 790 逻辑视口，在 125%、150%、200% 缩放下分别回放 `SCALE_CASES` 中的 38 个场景，覆盖菜单切换、失焦、选区、主题恢复、嵌套目录、查找替换、Markdown 排版与空行编辑。每档的 PNG、元素树和日志分别保存在 `headless-e2e/scale-1.25`、`scale-1.5` 和 `scale-2`。

## 编辑器复测

用 Python 表达式 `"\n" * 4 + "asdasdd" + "\n" * 10 + "asd" + "\n" * 4 + "asd" + "\n" * 8` 生成 27 行原文。回放工具会在临时目录生成这个样例，不需要编辑个人文档。

1. 在两段之间点击空白行，连续回车，上移后输入带首尾空格的中文。按 Esc，保存并重新打开。核对原文件的换行数量、空格和正文，不能只数渲染出的段落。
2. 在第 19 行的第二个 `asd` 末尾按 Ctrl+I，检查光标收拢到 `*asd*` 末尾，前一处同名文字不变。按 Enter 再输入，确认没有覆盖原词。显式反向拖选后，按快捷键应保留用户的选区。
3. 在普通段落按 Ctrl+A 覆盖全文，再撤销。只想测试当前行时用 Home、Shift+End 选择，避免把全文快捷键当成段落选择。
4. 打开侧栏再切换到源码，确认侧栏收起，首行、当前行、第 10、20 行和末行有行号。按 Ctrl+I 或 Ctrl+B，原文、光标、脏标记和历史保持不变。按 Ctrl+A 可以全选。退出后核对侧栏原页签、选区和继续输入的位置。
5. 复测标题与段落间的多行空白、窄窗口的长行折行、CRLF、文档末尾滚动。点击正文左右边距退出编辑，回到正文另一段时应按实际点击位置插入。悬停底部的侧栏与源码按钮核对提示，切出窗口后提示消失。

## 桌面验证

使用独立资料目录，打开项目内的示例文件。以下 PowerShell 示例在当前终端中指定临时配置。

```powershell
$env:TYPORA_RUNE_HOME = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())
cargo run --release --locked -- fixtures/welcome.md
```

1. 在“文件”列表顶部上滚，查找框应获得焦点。输入“写作”，查看高亮，再下滚一次。查找和高亮都应消失。
2. 点击“大纲”，在标题行上滚，输入“代码”。只应留下“代码示例”。向下滚动后应恢复全部标题，仍选中“大纲”。
3. 无标题文档也能打开大纲查找。长列表应先滚回顶部，继续上滚才进入查找。检查菜单和弹窗没有把滚轮传到侧栏。
4. 检查空白页收起查找后能继续输入。再用 `Ctrl+H` 打开替换，确认它不受侧栏上滚或下滚影响。
5. 在“帮助”查看快速入门和版本。在系统窗口、任务栏与关于框中核对图标。
6. 用真实打开和另存为对话框测试保存，关闭并重开文档。只关闭本次测试启动的窗口。

## 发布前

核对 `cargo test --locked`、界面测试、打包脚本、版本标识、可执行文件与校验值。检查待发布目录中是否包含本地路径、个人资料、历史验证输出和凭据。已验证的版本与范围见[验证记录](EVIDENCE.md)。
