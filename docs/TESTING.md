# 测试方法

## Rust 测试

```sh
cargo test --locked
cargo test --locked sidebar_
cargo test --locked help_menu_uses_project_links_and_local_guides
```

`src/app/startup_tests.rs` 使用 Rune 运行时派发点击、键盘、输入法和滚轮事件。`src/app/tests.rs` 主要覆盖文档、持久化、工作区和编辑操作。解析与导出模块也有独立测试。测试用临时配置目录和文档，不需要载入个人资料。

## 截图和交互回归

```sh
cargo build --locked
python scripts/headless_e2e.py
```

运行工具需要 Python 3 和可供 Rune 使用的图形后端。Linux 与 macOS 也可用 `./scripts/headless-e2e.sh`。调试构建支持事件文件，正式构建忽略这些参数。

```sh
python scripts/headless_e2e.py sidebar-files-find sidebar-files-dismiss sidebar-outline-find sidebar-outline-dismiss
```

工具在 Cargo 目标目录中的 `headless-e2e` 写入 PNG、元素树和日志。每次测试使用临时副本执行文件对话框、插图和重命名。默认视口为 2115 × 1225，默认采集时间在最后一个事件之后。可通过 `HEADLESS_WIDTH`、`HEADLESS_HEIGHT` 和 `HEADLESS_AT` 调整。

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
