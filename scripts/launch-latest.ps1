# Launch the newest locally packaged Typora Rune build without touching legacy dist folders.
$ErrorActionPreference = "Stop"
$projectRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..")).Path
$distRoot = Join-Path $projectRoot "dist"

$candidates = @(Get-ChildItem -LiteralPath $distRoot -Directory -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -match '^typora-rune-v(\d+)-windows-x64$' } |
    ForEach-Object {
        $exe = Join-Path $_.FullName "typora-rune.exe"
        $number = 0
        if ($_.Name -match '^typora-rune-v(\d+)-windows-x64$' -and [int]::TryParse($Matches[1], [ref]$number) -and (Test-Path -LiteralPath $exe)) {
            [pscustomobject]@{ Version = $number; Exe = $exe; Dir = $_.FullName }
        }
    } |
    Sort-Object Version -Descending)

if ($candidates.Count -eq 0) {
    throw "No versioned package found under $distRoot. Run scripts\package.ps1 first."
}

$latest = $candidates[0]
Write-Host ("Starting Typora Rune v{0} from {1}" -f $latest.Version, $latest.Dir)
Start-Process -FilePath $latest.Exe -WorkingDirectory $latest.Dir
