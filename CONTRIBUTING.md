# 参与 Typora Rune

欢迎提交能复现问题的最小 Markdown 样例。描述操作步骤、期望结果和实际结果，注明系统、程序版本、主题及显示缩放。请先从样例和截图中移除私人内容。

## 开发与提交

维护分支为 `main`。开始工作前核对远端，提交前运行 `cargo test --locked` 并检查 `git diff --check` 和 `git diff --cached --check`。提交信息采用 Conventional Commits，例如 `fix(sidebar): 收起查找后恢复大纲`。每个提交只处理一件事，保留其他贡献者的改动。

功能通过验收后及时提交对应源码、回归测试和说明。清理已用完的临时文件，保留的本机产物应由精确的忽略规则覆盖。用 `git status --short --branch --untracked-files=all` 确认只剩明确标出的未完工作。维护者按[交付流程](docs/CI_CD.md)推送并跟进构建和发布。

- 修改交互时先补回归测试，覆盖触发条件、退出路径、输入焦点和不应触发的场景。
- 用 `TYPORA_RUNE_HOME` 指向临时目录进行桌面测试。保留正在编辑的窗口和真实偏好。
- 新增界面截图使用项目内示例。请勿提交真实工作区、应用数据目录、访问凭据、个人邮箱、内部日志或第三方专有资源。
- 公开提交宜使用代码托管平台提供的隐私邮箱。不要提交 `target/`、`dist/`、`exports/` 或临时测试资料。

## 升级 Rune

仓库规则位于根目录 `AGENTS.md`。在 Codex 中调用 `$rune-upgrade`，或打开 `.agents/skills/rune-upgrade/SKILL.md`。按[升级流程与排障](docs/RUNE_UPGRADE.md)记录基线、迁移与验证，直接修订已经失效的说明。用 Python 3.11 以上运行 `python scripts/check_rune.py` 核对固定提交和构建标识。提交后运行 `python scripts/check_delivery.py`，双端推送和发版后分别加 `--published` 或 `--tag <标签>`。

## 发布检查

1. 同步 `Cargo.toml`、`Cargo.lock`、`src/main.rs` 中的包版本、构建号和窗口标题。把当前版本写在 [CHANGELOG.md](CHANGELOG.md) 首节，在[验证记录](docs/EVIDENCE.md)首节注明本次使用的 Rune 完整提交号。
2. 更新[行为记录](parity/ledger.json)，按照[测试说明](docs/TESTING.md)运行单元测试、桌面场景和发布程序检查。
3. 检查发布内容、第三方声明、提交身份和下载文件。不要把本地调试程序作为发布包上传。
4. 核对两个平台的 `main` 和发布标签，逐个检查下载文件的 SHA-256。
