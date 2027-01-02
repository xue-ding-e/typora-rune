param(
    [ValidateSet("release", "debug")]
    [string]$Profile = "release",
    [switch]$SkipBuild,
    [switch]$NoZip
)

$ErrorActionPreference = "Stop"
$projectRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
Set-Location -LiteralPath $projectRoot
$targetRoot = if ($env:CARGO_TARGET_DIR) { [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR) } else { Join-Path $projectRoot "target" }
$exeName = "typora-rune.exe"

if (-not $SkipBuild) {
    Write-Host "Building Typora Rune ($Profile)..."
    $originalFlags = $env:CARGO_ENCODED_RUSTFLAGS
    try {
        $options = @("build", "--locked")
        if ($Profile -eq "release") {
            $options += "--release"
            # Encoded flags allow spaces and non-ASCII characters in paths.
            $flags = @()
            if ($originalFlags) { $flags += $originalFlags.Split([char]31) }
            elseif ($env:RUSTFLAGS) { $flags += $env:RUSTFLAGS.Trim() -split '\s+' }
            foreach ($base in @($env:USERPROFILE, $env:CARGO_HOME, $env:RUSTUP_HOME, $projectRoot, $targetRoot)) {
                if ($base) { $flags += "--remap-path-prefix=$base=/build" }
            }
            $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
        }
        cargo @options
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
    } finally {
        $env:CARGO_ENCODED_RUSTFLAGS = $originalFlags
    }
}

$exePath = Join-Path $targetRoot (Join-Path $Profile $exeName)
if (-not (Test-Path -LiteralPath $exePath)) {
    throw "Built executable not found: $exePath"
}

if ($Profile -eq "release") {
    # Also protect -SkipBuild when the executable was built outside this script.
    $binary = [Text.Encoding]::UTF8.GetString([IO.File]::ReadAllBytes($exePath))
    foreach ($privatePath in @($env:USERPROFILE, $projectRoot)) {
        if ($privatePath -and $binary.IndexOf($privatePath, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
            throw "Executable contains a local path. Run package.ps1 without -SkipBuild."
        }
    }
    $binary = $null
}
$mainSource = Get-Content -LiteralPath (Join-Path $projectRoot "src\main.rs") -Raw -Encoding UTF8
if ($mainSource -notmatch 'BUILD_LABEL:\s*&str\s*=\s*"(v\d+)"') {
    throw "Could not read BUILD_LABEL from src\main.rs"
}
$buildLabel = $Matches[1]
$reportedVersion = (& $exePath --version | Out-String).Trim()
if ($reportedVersion -ne "Typora Rune $buildLabel") {
    throw "Version mismatch. Run package.ps1 without -SkipBuild."
}
$distRoot = Join-Path $projectRoot "dist"
$distDir = Join-Path $distRoot ("typora-rune-{0}-windows-x64" -f $buildLabel)
$zipPath = Join-Path $distRoot ("typora-rune-{0}-windows-x64-portable.zip" -f $buildLabel)
$hashPath = $zipPath + ".sha256"

# Only ever remove our own computed dist folder inside the project.
if (-not $distDir.StartsWith($projectRoot, [System.StringComparison]::OrdinalIgnoreCase)) {
    throw "Refusing to touch a dist path outside the project: $distDir"
}
# Never delete a package a user is currently running from.
$runningFromDist = @(Get-Process -Name "typora-rune" -ErrorAction SilentlyContinue | Where-Object {
    $_.Path -and $_.Path.StartsWith($distDir, [System.StringComparison]::OrdinalIgnoreCase)
})
if ($runningFromDist.Count -gt 0) {
    $pids = ($runningFromDist | ForEach-Object { $_.Id }) -join ", "
    throw "Typora Rune is running from $distDir (PID $pids). Close it before packaging; nothing was removed."
}
if (Test-Path -LiteralPath $distDir) {
    Remove-Item -LiteralPath $distDir -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $distDir | Out-Null

Copy-Item -LiteralPath $exePath -Destination (Join-Path $distDir "typora-rune.exe")
Copy-Item -LiteralPath (Join-Path $projectRoot "fixtures") -Destination (Join-Path $distDir "fixtures") -Recurse
Copy-Item -LiteralPath (Join-Path $projectRoot "README.md") -Destination (Join-Path $distDir "README.md")
Copy-Item -LiteralPath "CHANGELOG.md","THIRD_PARTY_NOTICES.md","CONTRIBUTING.md","Cargo.lock","rust-toolchain.toml" -Destination $distDir
Copy-Item -LiteralPath "assets/unicode/UNICODE-LICENSE.txt" -Destination $distDir
Copy-Item -LiteralPath (Join-Path $projectRoot "docs") -Destination (Join-Path $distDir "docs") -Recurse
New-Item -ItemType Directory -Path (Join-Path $distDir "parity") | Out-Null
Copy-Item -LiteralPath "parity/README.md","parity/ledger.json" -Destination (Join-Path $distDir "parity")

# CI files stay in the repository. Keep their documentation links usable
# when reading the portable package outside a checkout.
$sourceBase = "https://github.com/xue-ding-e/typora-rune/blob/main/"
$docPath = Join-Path $distDir "docs/CI_CD.md"
$doc = [IO.File]::ReadAllText($docPath)
foreach ($ref in @(".cnb.yml", "scripts/package-ci.sh")) {
    $doc = $doc.Replace("](../$ref)", "]($sourceBase$ref)")
}
[IO.File]::WriteAllText($docPath, $doc, [Text.UTF8Encoding]::new($false))

$guide = @"
Typora Rune — Windows x64 便携版（$Profile 构建）
================================================

启动
----
双击 typora-rune.exe。首次启动为一张空白页，可以直接输入。
新配置默认使用 GitHub。深色界面可在“主题”中选择 Night。旧版配色仍可在“主题 → 旧版配色”中选择。
打开菜单后，左右移动鼠标即可切换分组。按 Esc 逐层收起菜单，或切到其他程序一次收起。
应用为纯 Rune 原生 GPU 界面，不需要安装 Node、Electron 或浏览器。

内置示例
--------
fixtures\              欢迎页、Markdown 语法指南、快捷键、公式/图表/图片文档
fixtures\workspace-demo\ 可在应用内用 Ctrl+Shift+O 打开的真实工作区示例

常用操作
--------
单击正文或空行          定位光标，按上下键跨行，Esc 或点击两侧留白退出并保留输入
Ctrl+/                 切换源码，暂时收起侧栏，显示行号和当前行
Ctrl+A                 全选文档，源码模式同样可用
Ctrl+F / Ctrl+H        查找 / 查找替换
Ctrl+P                 快速打开，按 ↑ 或 ↓ 选择结果，按 Enter 打开
Ctrl+Shift+F           搜索工作区
Ctrl+Shift+2 / 3       切换文档列表和文件树，文件树中选中文件后可按 F2 重命名
Ctrl+S / Ctrl+Shift+S  保存 / 另存为
Ctrl+O / Ctrl+Shift+O  打开文件 / 打开文件夹工作区
Ctrl+Shift+T           重新打开最近关闭的文件
Ctrl+Shift+L           显示 / 隐藏侧边栏
普通模式               Ctrl+1..6 设置标题级别，Ctrl+B/I/U/K 加粗、斜体、下划线、链接
普通模式的 Ctrl+I      不选中文字可直接切换当前词的斜体。源码模式请手动输入星号。
Ctrl+Shift+E / P       导出 HTML / PDF

导出 PDF 需要本机已安装 Microsoft Edge 或 Google Chrome（无头打印引擎）；
可用环境变量 TYPORA_RUNE_BROWSER 指定浏览器可执行文件。

数据位置
--------
偏好设置与未保存草稿保存在 %APPDATA%\TyporaRune：
  prefs.ini   主题、侧边栏宽度、活动标签、工作区、窗口位置/尺寸
  drafts\     未保存草稿；下次启动自动恢复
设置环境变量 TYPORA_RUNE_HOME 可使用隔离的数据目录。

命令行导出
----------
typora-rune.exe --export-html fixtures\welcome.md out.html [night|light]
typora-rune.exe --export-pdf  fixtures\welcome.md out.pdf  [night|light]

说明
----
项目主页 https://github.com/xue-ding-e/typora-rune
操作说明见帮助菜单中的快速入门。
"@
Set-Content -LiteralPath (Join-Path $distDir "使用说明.txt") -Value $guide -Encoding UTF8

$exeInfo = Get-Item -LiteralPath (Join-Path $distDir "typora-rune.exe")
Write-Host ("Portable directory: {0}" -f $distDir)
Write-Host ("Executable size   : {0:N1} MB" -f ($exeInfo.Length / 1MB))

if (-not $NoZip) {
    if (Test-Path -LiteralPath $zipPath) {
        Remove-Item -LiteralPath $zipPath -Force
    }
    Compress-Archive -Path $distDir -DestinationPath $zipPath -CompressionLevel Optimal
    $zipInfo = Get-Item -LiteralPath $zipPath
    $hash = (Get-FileHash -LiteralPath $zipPath -Algorithm SHA256).Hash.ToLowerInvariant()
    Write-Host ("Portable zip      : {0} ({1:N1} MB)" -f $zipPath, ($zipInfo.Length / 1MB))
    Write-Host ("SHA-256           : {0}" -f $hash)
    Set-Content -LiteralPath $hashPath -Value "$hash  $([IO.Path]::GetFileName($zipPath))" -Encoding ASCII
}
