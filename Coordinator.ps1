# PowerShell 7. Run from any directory, using the same arguments as coord.exe.
$ErrorActionPreference = 'Stop'
$oldLean = $env:COORD_LEAN
try {
    if (-not $env:COORD_LEAN) {
        $runtime = Get-Command lean.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
        $bundled = Join-Path $PSScriptRoot 'lean-4.19.0-windows\bin\lean.exe'
        $setting = Join-Path $PSScriptRoot 'lean.local'
        if (Test-Path -LiteralPath $bundled -PathType Leaf) { $env:COORD_LEAN = $bundled }
        elseif ($runtime) { $env:COORD_LEAN = $runtime.Source }
        elseif (Test-Path -LiteralPath $setting -PathType Leaf) { $env:COORD_LEAN = (Get-Content -LiteralPath $setting -Raw).Trim() }
        else { throw 'Set COORD_LEAN to the absolute path of Lean 4.19.0.' }
    }
    $binary = Join-Path $PSScriptRoot 'coord.exe'
    if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) {
        $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PSScriptRoot 'target' }
        $binary = Join-Path $target 'release\coord.exe'
    }
    if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) { throw 'Build with cargo build --locked --release first.' }
    & $binary @args
    $result = $LASTEXITCODE
}
finally { $env:COORD_LEAN = $oldLean }
exit $result
