# 界面测试

`headless/` 中的 JSON 文件按时间顺序描述按键、滚轮、点击和文件对话框操作。先构建调试程序，然后从项目根目录运行以下命令。

```sh
cargo build --locked
python scripts/headless_e2e.py
python scripts/headless_e2e.py --matrix
```

也可以只运行指定场景，例如 `python scripts/headless_e2e.py rune-markdown sidebar-outline-find sidebar-outline-dismiss`。新增回放必须在 `scripts/headless_e2e.py` 的 `verify` 中断言结果。空事件列表可用于验证初始渲染，例如 `rune-markdown` 还会检查场景参数、中文标题和表格换行。

每条回放使用独立的临时工作区和配置。重命名、新建、插图和另存为只使用临时副本。跨进程测试会再次启动编辑器，确认主题和草稿确实从磁盘读回。截图、界面元素树与日志位于 Cargo 目标目录的 `headless-e2e/`。使用 `--matrix` 可单独复测三档显示缩放。详见[测试方法](../docs/TESTING.md)。

编辑器问题优先运行 `cargo test --locked interaction::document::`，再回放 `page-italic page-source page-return page-select-all page-margin page-tooltip`。常规断言检查仍能交互的元素，纯显示的行号、行底色和提示另查可见绘制节点。保存后重开必须同时检查磁盘字节和输入框内容。
