# 界面测试

`headless/` 中的 JSON 文件按时间顺序描述按键、滚轮、点击和文件对话框操作。先构建调试程序，然后从项目根目录运行以下命令。

```sh
cargo build --locked
python scripts/headless_e2e.py
```

也可以只运行指定场景，例如 `python scripts/headless_e2e.py sidebar-outline-find sidebar-outline-dismiss`。

测试工具复制示例文件到临时工作区。重命名和插图场景只修改临时副本。截图、界面元素树与日志位于 Cargo 目标目录的 `headless-e2e/`。详见[测试方法](../docs/TESTING.md)。
