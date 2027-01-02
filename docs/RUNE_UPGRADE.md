# Rune 升级流程与排障

项目依赖 [anomalyco/rune](https://github.com/anomalyco/rune) 原生 UI 框架。应用的 `0.x.0` / `vx` 是 Typora Rune 自己的版本。上游多个提交可能都声明 `rune 0.0.1`，用完整 Git SHA 区分。当前提交见[验证记录](EVIDENCE.md)首节和仓库根 `.rune-pin.json`。

从源码仓库根目录执行。Codex 读取 `AGENTS.md` 后，按 `.agents/skills/rune-upgrade/SKILL.md`（`$rune-upgrade`）操作。便携包只提供说明和程序，升级依赖需使用完整源码。

## 选定提交

1. 先按[测试方法](TESTING.md)记录旧版本结果。工作区有修改时，保存当前文件副本、未跟踪文件清单和差异，记录原有失败。不要用远端版本覆盖本地工作。为对照回放保留旧调试程序和 `headless-e2e/` 输出。
2. 核对用户目标与[上游发布页](https://github.com/anomalyco/rune/releases)。未指定目标且上游仍按开发提交发布时，用下面的 PowerShell 示例解析一次默认分支。若上游已经改用正式版本，先核对支持策略、迁移说明和标签实际指向的提交。不要把移动的分支名或缩写写入清单。

```powershell
$url = 'https://github.com/anomalyco/rune'
$old = (Get-Content -Raw .rune-pin.json | ConvertFrom-Json).rev
$refs = git ls-remote --symref $url HEAD 'refs/tags/*'
if ($LASTEXITCODE) { throw '无法读取 Rune 远端' }
$refs
$rev = ($refs | Where-Object { $_ -match '^[0-9a-f]{40}\s+HEAD$' }) -split '\s+' | Select-Object -First 1
if ($rev -notmatch '^[0-9a-f]{40}$') { throw '未取得完整提交号' }
```

3. 在独立检出里核对新旧差异。已有包含两端提交的上游仓库可复用。以下示例使用新目录，后续命令在项目根执行。若任一原生命令失败，先处理错误再继续。

```powershell
$up = Join-Path ([IO.Path]::GetTempPath()) ("rune-" + [guid]::NewGuid())
git clone --filter=blob:none --no-checkout $url $up
git -C $up checkout --detach $rev
$actual = git -C $up rev-parse HEAD
if ($LASTEXITCODE -or $actual -ne $rev) { throw "上游检出与目标不符，实际为 $actual" }
git -C $up log --oneline "$old..$rev"
git -C $up diff --stat $old $rev
git -C $up diff $old $rev -- Cargo.toml rust-toolchain.toml 'crates/*/Cargo.toml' '*LICENSE*' '*NOTICES*' '*OFL*'
```

阅读上游 `CHANGELOG.md`、`changelog/` 和相关源码与测试。特别检查 `rune-kit-core/src/markdown/` 的默认方言、`rune-markdown` 的独立解析选项、`rune-mermaid` 的失败处理、`rune-host` / `rune-devtools` 的参数与生命周期，以及窗口、菜单、文本输入、滚动和平台条件编译。运行时默认值变化常常没有编译错误。

## 同步并检查

推荐用目标源码构建 `rune-cli`，放入项目的构建目录，不改变系统已安装的 CLI。以下命令使用 Windows 路径，Unix 将可执行文件名改为 `rune`，使用本机 Rust 工具链。CLI 的上游工作区有自己的锁文件及额外依赖，首次构建可能需要联网。

```powershell
cargo metadata --offline --no-deps --format-version 1 | Out-Null
if ($LASTEXITCODE) { throw '先修复应用工作区发现问题' }
$cliDir = Join-Path (Get-Location) 'target/rune-cli'
$cli = Join-Path $cliDir 'debug/rune.exe'
$manifest = Join-Path $up 'Cargo.toml'
cargo build --manifest-path $manifest -p rune-cli --locked --target-dir $cliDir
if ($LASTEXITCODE) { throw '目标版本的 Rune CLI 构建失败' }
& $cli pins sync --rev $rev --rune-manifest $manifest --dry-run
if ($LASTEXITCODE) { throw '同步预演失败' }
```

核对预演只修改预期的依赖、补丁和锁定信息。正式同步时使用 `--no-lock`，先调整版本与源码声明，再由当前应用的 Cargo 更新锁。

```powershell
& $cli pins sync --rev $rev --rune-manifest $manifest --no-lock
if ($LASTEXITCODE) { throw '同步失败，检查工作区差异' }
```

- 同步 `THIRD_PARTY_NOTICES.md` 首段链接，比较锁文件和上游许可证、字体及资源声明。若交付新构建，同步 `Cargo.toml` 应用版本、`src/main.rs` 中的 `BUILD_LABEL` 和 `WINDOW_TITLE`、`CHANGELOG.md` 首节与 `parity/ledger.json`。Windows 文件资源和关于框从 Cargo 读取包版本，CI 和打包脚本从源码读取构建号。
- 若目标 CLI 无法运行，检查其源码中的 `pins` 逻辑。手动同步同源普通和开发依赖、目标根清单要求的补丁与 `.rune-pin.json`。逐项比对功能开关。不要手改 Cargo 缓存或在仓库留下本机 `path` 依赖。不要执行无包名的 `cargo update`。

```powershell
cargo check --all-targets
git diff -- Cargo.toml Cargo.lock .rune-pin.json rune.toml THIRD_PARTY_NOTICES.md
& $cli pins check --rune-manifest $manifest
& $cli pins check
& $cli doctor
cargo fetch --locked
cargo check --locked --all-targets
cargo check --locked --all-targets --all-features
```

`pins check` 不带上游路径时优先读取本地固定信息。带上游路径再核对一次才能发现同时过期的补丁清单。两个提交可能要求相同补丁，因此这两项检查都不能替代前面的 HEAD 比较。锁文件同时检查来源查询串和 `#` 后实际解析值，不能只按包名前缀筛选。发现不相关更新时与本轮开始时保存的锁文件比较，确认原因后再继续。

## 复现、修复和验收

- 对照旧程序和新依赖下尚未适配的程序，先写失败用例，记录**哪个断言为什么失败**。确认输入、焦点、场景和源文件符合前提，再改代码。修复一个入口后，核对所有消费同一数据的入口。
- 执行[完整测试](TESTING.md)，并检查 `git diff --check`。回放从 `CARGO_TARGET_DIR/debug` 读程序，默认路径为 `target/debug`。比较有效节点的键、文字、矩形、焦点、选区、颜色和写盘结果。排除临时目录长度、文档变化和动画后的差异，再判断是否修改坐标。
- 按[构建与下载](CI_CD.md)检查实际交付平台。Windows 用 `./scripts/package.ps1` 生成带路径映射的正式程序，核对 `--version`、PE 资源、便携包解压和 SHA-256。用 `--export-html`、`--export-pdf` 对欢迎文档、图表及兼容性样例分别传 `light` 和 `night`。检查中文、图片、公式、图表、背景和未绘制语句。文档里的 Markdown 相对链接也要在包内检查。
- 记录实测范围后运行 `python scripts/check_rune.py --expect $rev`。此脚本只读本地文件，需 Python 3.11 以上。CNB 在构建前也会运行它。最后检索旧 SHA、参数、构建号、路径和场景数。逐条替换过时操作，历史版本保留原始证据。同步修订技能和全局规则中已经变化的步骤。
- 需要回退时对照基线只撤回本轮引入的依赖、锁、适配和说明变更，保留并发编辑。恢复原组合后重跑失败用例与锁定测试。记录具体阻塞、可用提交和复测条件。不得将未验证版本标成可发布。

### 保留一份可重复的 Windows 对照

在旧版本执行 `cargo build --locked` 后，可将程序复制到独立目录再做回放。下面的代码在退出时恢复原目标目录，后续新版本仍使用原构建路径。调试场景读取当前仓库的示例，若本轮还会修改示例或回放脚本，先保存原件和旧回放结果。

```powershell
$original = $env:CARGO_TARGET_DIR
$target = if ($original) { $original } else { 'target' }
$baseline = Join-Path $target ("rune-before-" + [guid]::NewGuid())
$debug = New-Item -ItemType Directory -Path (Join-Path $baseline 'debug')
Copy-Item -LiteralPath (Join-Path $target 'debug/typora-rune.exe') -Destination $debug.FullName
try {
    $env:CARGO_TARGET_DIR = $debug.Parent.FullName
    python scripts/headless_e2e.py
    if ($LASTEXITCODE) { throw '常规回放失败，记录升级前故障' }
    python scripts/headless_e2e.py --matrix
    if ($LASTEXITCODE) { throw '缩放回放失败，记录升级前故障' }
} finally {
    $env:CARGO_TARGET_DIR = $original
}
```

## v68 编辑兼容性 · 2027-01-02

框架仍为 [a100aaa3ecca](https://github.com/anomalyco/rune/commit/a100aaa3eccaf52a2f2d80e982a08c2139c0252d)。先用 v67 实际工作区和原调试程序复测，再调整应用。对照本机 Typora 1.2.4 的可见行为与编辑器事件分发。仅记录交互事实，应用独立实现，不分发第三方脚本或分析产物。用[测试方法](TESTING.md#编辑器复测)中的 27 行文档复核。

| 复现和症状 | 定位与处理 | 回归入口 |
| --- | --- | --- |
| 预览时多行空白消失，在空行点击、连续按回车没有可见结果 | Markdown 块列表不含空白行，文档已经有换行时仅增加块边距不能恢复行位置。连续正文按原文编辑，结构块之间按真实分隔符定位空行，保留 CRLF 和首尾空格 | `page-return`、`live_blank_rows_keep_their_hit_coordinates_after_escape_save_and_reopen` |
| 光标不能跨段，上移再下移落在行首 | 单个输入框只处理自己的视觉行。先查 `Tx::input_at_visual_edge`，只在边缘交接，经过空行时记住原列，按字素而非字节移动 | `arrow_navigation_retains_the_preferred_column_across_blank_rows` |
| 拖选同名段落后输入丢失，编辑前段并插入新段后点错位置 | 按文字搜索或复用旧段序号均会误判。用实际命中路径、选区两端和反向标记定位。指针释放后再交接，提交旧编辑时换算目标字节位置。左右页边点击保留输入并退出 | `dragging_a_rendered_word_then_typing_edits_that_occurrence_only`、`switching_paragraphs_places_caret_at_pointer_even_after_a_pending_split`、`page-margin` |
| Ctrl+A 只选择了当前段，跨段复制后空白减少 | 全选前合并仍在输入的内容。普通正文复制按原文移除解析到的强调符号。直接拼接渲染块或从行内富文本重新生成纯文字都会丢掉部分空格。原先用 Ctrl+A 测单段加粗的回放改用 Home 和 Shift+End，维持原断言 | `page-select-all`、`select_all_copy_and_multi_line_emphasis_preserve_authored_spacing` |
| Ctrl+I 后词被真正选中，Enter 覆盖了词。两旁已有斜体时可能误配前后的星号 | 无显式选择时只临时选词，切换标记后还原插入点。跨行用解析事件定位标记，跳过代码和语法前缀。空文档先挂载输入框再设置后续输入样式 | `page-italic`、`page_emphasis_does_not_pair_stars_across_paragraphs`、`empty_document_can_arm_italic_then_type_without_losing_focus` |
| 源码模式仍显示侧栏，Ctrl+I 修改了原文，返回后续写失焦 | 侧栏的持久化开关与显示条件分开。格式键在输入事件和全局分发前消费，保留全选和普通编辑。行号、底色及原文共用同一滚动容器，依据相同字体和实际折行测量。对照不可交互的装饰节点时单独检查绘制信息 | `page-source`、`page-tooltip`、`source_long_document_reveals_caret_and_keeps_gutter_in_sync` |
| 上滑进入文件或大纲查找后，退出会丢失正文光标或连续输入状态，未命名文档还显示“文件列表为空” | 文件查找、大纲查找、正文 Ctrl+F 共用 `begin_sidebar_find` 的挂起逻辑。它保存块编辑和连续写作状态，提交活动块后把侧栏输入框设为唯一焦点。退出统一调用 `resume_live_selection`，恢复块编辑或 `writing-editor`。空文件列表的提示再按查找状态分流，不把正文查找显示成文件夹状态 | `sidebar_find_restores_an_active_block_editor_after_outline_filter`、`sidebar_find_restores_the_continuous_writer_after_file_filter`、`untitled_file_find_does_not_show_the_file_list_empty_message`、`sidebar-outline-find`、`sidebar-files-find` |
| 打开侧栏文件查找后，多空行正文变成一行，原来的 `asdasdd / asd / *asd*` 间距消失 | `find_bar_open` 原本强制普通编辑器切到 Markdown 预览，Rune Markdown 会按软换行折叠空白。侧栏查找继续使用 `writing-editor`，只把搜索框切成焦点所有者 | `sidebar_file_find_keeps_the_line_preserving_writer_mounted`，使用原始 27 行样例核对截图和元素树 |
| 新年后图片目录测试失败 | 原期望固定为运行当年的 2026。目录写盘改用稳定占位符，UTC 年界前后各一秒另作固定断言，不依赖执行日期 | `image_folder_date_placeholders_follow_utc_year_rollover` |

对应的 Rust 场景在 `src/app/startup_tests/interaction/document.rs`。复杂表格、嵌套列表和部分内联对象无法唯一反查原文时仍保留复制或原文编辑路径。大版本迁移和只修应用的任务都要更新实际受影响的说明与验证记录。

## v67 升级记录 · 2026-12-27

工作区基线为 v66，最初远端应用提交仍是 v65。Rune 从 [5829e585e00e](https://github.com/anomalyco/rune/commit/5829e585e00e5fc57e385350ac45af458e11abe5) 更新到 [a100aaa3ecca](https://github.com/anomalyco/rune/commit/a100aaa3eccaf52a2f2d80e982a08c2139c0252d)，为本轮开始时 `dev` 的 HEAD。区间含 1,117 个提交。Rust 1.99.1 满足目标要求。5 处直接声明对应 4 个包，`rune` 另有开发依赖。65 个锁定包来自同一上游，包括 `procwatch` 和新增的 `rune-rand`。本轮无额外上游补丁，注册表依赖版本未变，上游许可证及声明文件无差异。

| 触发与现象 | 原因和处理 | 可复现检查 |
| --- | --- | --- |
| `~原文~ 与 ~~删除~~` 预览正确，单击却不能进入富文本，原有清除格式逻辑还会删掉单波浪线 | [上游删除线改动](https://github.com/anomalyco/rune/commit/627b19d26af1c252b0a7b9fe06e485e1993a46b3) 只在 Kit 中启用双波浪线限制。`Options::all()` 未包含 `STRIKETHROUGH_DOUBLE_TILDE`。集中设置解析选项，摘要与清除格式也使用行内解析器 | `rune_single_tildes_survive_preview_rich_edit_find_and_export`。查找必须先打开查找栏，否则查询固定返回空结果 |
| 正文下一行直接写 `列名 \| 值` 和分隔行，预览有表格，编辑只得到一个段落 | 原有分块、表格命令及导出缺少 Kit 已启用的 `TABLES_INTERRUPT_PARAGRAPH`。同步表格识别，编辑仍用 `NO_TABLE_CELL_PADDING` 保留真实单元格范围 | `rune_table_after_prose_uses_the_same_block_for_edit_and_export` |
| `甲<BR />乙` 在表格里连在一起，部分拼写在 HTML 中被转义 | 新版 `html_breaks` 需显式打开。预览和查找共用方言，导出只接受不带属性的换行标签。保留代码里的字面量和源字节偏移。应用已转换脚注与提示框，未开启第二份转换 | `rune_inline_breaks_keep_visible_text_and_source_offsets_in_tables`，覆盖五种写法及中文替换 |
| `flowchart LR` 下面写一条有效连线再写无效语句，导出仍有 SVG 但缺少内容 | 只检查 `render_svg_bare` 的返回值看不到部分失败。使用 `skipped_statements`，对图注内容转义并报告代码块内行号。整图失败回退为源码 | `mermaid_export_discloses_skipped_lines_as_escaped_text`，同时验证有效图和不支持的整图 |
| 示例流程图右边框被裁掉，v66 和升级后都能复现 | 缩放值写成 0.97 后最右路径达到 649.33，超出宽 648 的 SVG 画布。只调整 CSS 无法恢复图内已被裁切的路径。导出改用 `min_scale(1.0)`，页面按容器宽度缩放整图 | `mermaid_export_keeps_the_last_flowchart_node_inside_the_viewbox`，检查[图表示例](../fixtures/diagrams-and-math.md)导出 PDF 的“保存文档”节点 |
| `--rune-scene=guide` 生成有效 PNG 却显示 0 词 | 应用曾手工找独立的 `--scene` 参数。改用 `rune::tooling::Args::parse().scene`，版本参数也遵守 `--`。调试回放用带前缀的选项，检查内容和树 | `python scripts/headless_e2e.py rune-markdown`，还覆盖 `--` 后的伪场景与版本参数 |
| 开发配置仍引用已移除的视图文件 | 使用 `src/ui/**/*.rs` 和 `src/theme.rs`。在同一提交构建 CLI 后运行 `doctor`。缺少可选的 `dx` 时开发循环会监听并重启，不能据此宣称已验证在线热替换 | `python scripts/check_rune.py` 检查路径命中，`cargo check --locked --all-targets --all-features` 检查编译 |
| 在 Windows 专用依赖中通过别名锁旧版本，或留下不再需要的框架补丁 | 首版脚本只查顶层依赖和必需补丁，两项反向测试都漏报。现按包名与来源遍历平台、开发和构建配置，同时反查多余补丁 | `python -B -m unittest discover -s tests -p test_rune_check.py`。还覆盖同源不同名包的实际提交与离线锁定漂移 |

### 本轮环境问题

- Windows 终端重定向中文时可能采用 GBK，Python 辅助检查用 `python -X utf8`。PDF 提取器可能将“文”“乙”“行”提取为兼容部首并插入空格。仅在核对提取文本时使用 NFKC 和空白归一化，另查实际页面与 HTML，不能改写用户原文。
- Windows 程序使用 GUI 子系统。直接从 PowerShell 启动再立刻读树文件，可能早于进程退出而报告文件不存在。回放用 Python 的 `subprocess.run(..., check=True, timeout=120)` 等待，单查 `--version` 时可像打包脚本一样接 `| Out-String`。不要复用旧输出判断成功。
- 本机 Docker 拉取 Debian 软件源时 HTTP 返回 500。临时容器切换到同一官方源的 HTTPS 后安装成功，保留签名校验。用内存挂载目录复测时，直接 `docker cp` 到挂载点后看不到文件，改为复制 tar 到容器的 `/tmp` 并在容器内解包。重新同步源码后确认实际重编应用，避免复用预热时的旧二进制。
- 在含其他 `Cargo.toml` 的目录下嵌套演练副本，Cargo 可能拒绝解析工作区，而 CLI 会退回扫描清单并报告成功。正式同步前单独验证 `cargo metadata`。演练副本放在工作区之外，必要时仅在独立副本添加空的 `[workspace]`。
- PDF 预览曾出现图注的列表符号与文字分离、图表标题单独留在页尾。修正图注对齐、长行折行及打印分页后重新检查明暗主题 PDF。Linux 容器回放若提示缺少 `XDG_RUNTIME_DIR`，为当前测试用户提供权限为 0700 的临时目录。
- 本轮验证结果见[验证记录](EVIDENCE.md)。后续发现新问题时写明受影响版本、环境、最小输入、错误证据、失败尝试、根因、修复位置、验证命令及边界。已失效的通用步骤在上方直接修订。
