# 构建与下载

可从 [GitHub Releases](https://github.com/xue-ding-e/typora-rune/releases) 或 [CNB Releases](https://cnb.cool/xue-ding-e/typora-rune/-/releases) 下载版本。请从同一发布页获取程序与校验文件。

| 附件 | 用途 |
| --- | --- |
| `Typora-Rune-<版本>-Windows-x64.exe` | Windows 64 位独立程序 |
| `Typora-Rune-<版本>-Linux-x64` | Linux 64 位独立程序，下载后授予执行权限 |
| `Typora-Rune-<版本>-Notices.md` | 随版本提供的第三方声明 |
| `SHA256SUMS` | 上述文件的 SHA-256 |

Windows 在下载目录运行 `Get-FileHash .\Typora-Rune-*-Windows-x64.exe -Algorithm SHA256`，与 `SHA256SUMS` 中相应的文件行核对。Linux 在只放有本次下载文件的目录执行以下命令。

```sh
sha256sum -c --ignore-missing SHA256SUMS
chmod +x ./Typora-Rune-*-Linux-x64
./Typora-Rune-*-Linux-x64 --version
```

## v65 构建说明

v65 的 Windows 程序由 Windows 原生 MSVC 工具链构建，Linux 程序使用 Rust 1.99.1 和 Debian Bookworm 容器构建。两个平台都使用仓库中的锁文件。独立发行版使用 `v65` 标签，后续由 CNB 生成的标签还会带有构建编号。

## 本地开发

- Windows 使用仓库锁定的 MSVC 工具链和 Windows SDK。`cargo build --locked` 生成调试程序。`.\scripts\package.ps1` 生成版本目录、便携 ZIP 与 SHA-256，发布构建会将开发机路径映射为通用路径。`-SkipBuild` 只适用于已经完成相同处理的程序。
- Linux 可用 Rust 1.99.1 和 Vulkan、Wayland、XKB 开发环境。由于仓库默认指定 Windows 工具链，使用 `cargo +1.99.1 test --locked` 和 `cargo +1.99.1 build --release --locked` 显式选用本机工具链。
- macOS 使用本机 Rust 工具链和 Xcode 命令行工具。可在项目根目录运行 `RUSTUP_TOOLCHAIN=1.99.1 bash scripts/package-macos.sh`。该脚本生成本地签名的应用包，未提供公证版本。

## 发布流程

[CNB 配置](../.cnb.yml)只在推送 `main` 时打包。准备阶段先用 Python 3.11 运行 `scripts/check_rune.py`，检查框架提交、特性、声明、开发配置和应用版本。随后准备 Linux 工具链和 Windows GNU 交叉编译工具链，再并行执行测试、Linux 构建和 Windows 构建。每个任务使用独立的 Cargo 输出目录。依赖迁移步骤见[升级流程与排障](RUNE_UPGRADE.md)。

[打包脚本](../scripts/package-ci.sh)会在 Linux 上核对版本和 HTML 导出，并检查 Windows 程序的 PE 架构、GUI 子系统和运行库依赖。所有任务成功后，流水线从 [CHANGELOG.md](../CHANGELOG.md) 提取本次更新，创建带构建编号的独立标签并上传附件。

发布到 GitHub 时使用相同的 `main` 提交、标签和下载文件。同步完成后核对两个仓库的提交号、标签目标与各附件 SHA-256。现有发布流程不需要把个人访问令牌提交到项目中。
