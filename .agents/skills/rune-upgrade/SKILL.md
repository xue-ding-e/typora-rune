---
name: rune-upgrade
description: 升级 Typora Rune 仓库使用的 anomalyco/rune 原生 UI 框架，核对 Git 锁定、工具链和特性，修复 API、解析、渲染、交互、回放与打包回归，并同步失效文档和仓库规则。处理 Rune 版本漂移或升级后的故障时也使用。
---

# 升级 Typora Rune 的 UI 框架

从仓库根目录操作。先读 [AGENTS.md](../../../AGENTS.md)、[升级记录与排障](../../../docs/RUNE_UPGRADE.md)和[测试方法](../../../docs/TESTING.md)。下文的 Python 指 Python 3.11 以上，Unix 可用 `python3`。

## 1. 确定基线和目标

- 执行 `git status --short --branch`、`git diff --stat`、`python scripts/check_rune.py`、`rustc -Vv`、`cargo -V`。读取工作区的 Cargo 清单、锁文件、`.rune-pin.json`、`rune.toml` 和工具链。记录已有异常和修改，保留未跟踪文件。测试前检查磁盘和已运行的程序。
- 在旧锁上运行 `cargo test --locked`、`cargo build --locked`、目标场景，条件允许时跑全量回放与矩阵。把旧日志、树、截图和待改文件副本留在本次专用的 `target/` 子目录。避免新回放覆盖对照。对照基线取自当前工作区，不能用 HEAD 覆盖未提交开发。
- 用户指定了版本就解析该版本。否则用 `git ls-remote --symref https://github.com/anomalyco/rune HEAD 'refs/tags/*'` 和上游发布说明确定目标，记下时间与 40 位 SHA。现行上游按开发提交锁定。验证期间固定该 SHA，遇到新提交先判断是否解决本轮阻塞。
- 在含两个提交的上游检出中检查 `git log --oneline OLD..NEW`、`git diff --stat OLD NEW`、`CHANGELOG.md` 和 `changelog/`。逐项比对受影响的 API、默认值、特性、平台条件、Rust 版本、许可证及应用调用点。上游编译故障先找上游修复，调整目标要记录理由并重跑验证。

## 2. 同步依赖并适配

- 按[升级记录](../../../docs/RUNE_UPGRADE.md)强制比对上游 HEAD 与目标 SHA，确认 `cargo metadata --offline --no-deps --format-version 1` 能发现完整工作区。CLI 的补丁检查无法证明检出版本正确，遇到工作区解析降级也要复查。
- 用目标提交的 CLI 预演并同步。检查普通、开发、平台别名依赖、多余或缺失的补丁、`.rune-pin.json`、`Cargo.lock`、`THIRD_PARTY_NOTICES.md`。只在更新锁时允许 Cargo 解锁，保留无关依赖版本。运行 `cargo check --locked --all-targets` 和 `cargo check --locked --all-targets --all-features`。后者包含热更新，不能代替默认构建。
- 把旧版可复现问题、上游变化和项目适配错误分开。编译错误按目标源码迁移，行为变化先写会失败的最小回归，再修复和复测。保留原有开关、用户数据与 Markdown 源码映射。检查同一逻辑在整篇预览、块编辑、源码、查找替换、导出、脚本及原生菜单中的不同入口。
- 编辑、排版或输入升级时执行 `cargo test --locked interaction::document::` 及[编辑器复测](../../../docs/TESTING.md#编辑器复测)。区分原文字节、可见文字、逻辑行与折行。用多空行、重复词、反向选区、中文、CRLF 和长行核对光标、隐式选词、源码往返和保存重开。行号与高亮是不可交互装饰，单独核对绘制位置。
- 独立交付新版应用时按 [CONTRIBUTING.md](../../../CONTRIBUTING.md) 同步包版本、构建号、窗口标题、更新记录和行为记录。只做故障分析时不擅自换版本或发布。

## 3. 验证与维护

1. 运行 `cargo test --locked`、`cargo build --locked`、`python scripts/headless_e2e.py`、`python scripts/headless_e2e.py --matrix`。检查总数、失败、跳过、焦点、写盘、重启、截图和元素树。按本轮影响加用例。在隔离目录验证 release 的版本、HTML、PDF 和对应平台打包，核对 CI 的 Linux 与 Windows GNU 路径。报告无法验证的部分。
2. 每个问题在升级记录写清版本、触发/复现、症状、定位证据、无效尝试、正确处理、回归位置和剩余限制。同步维护本技能、测试说明、架构、内置指南、README、贡献指南、第三方声明、CI 与证据中受影响的内容。跨次适用的新规则同时写回根 AGENTS.md。旧做法在原处替换，历史事实按对应版本保留。
3. 运行 `python scripts/check_rune.py --expect NEW`（用完整 SHA 替换 NEW）、`python -B -m unittest discover -s tests -p test_rune_check.py` 和 `git diff --check`。搜索旧 SHA、短号、版本、参数、路径和失败命令，逐个判定历史引用或失效引用。检查新增文件也会被 Git 收录、链接在仓库和便携包都可用。技能变更后用可用的 skill-creator 校验器检查，并按新说明做一次独立复核。
4. 按根 AGENTS.md 的收尾规则分类清理、逐项提交、推送并跟进 CI 和发布，核对两端的提交、标签和制品。交付说明列出新旧版本、关键修复、可运行产物、实测结果与限制。不得修改用户全局配置或关闭用户窗口。
