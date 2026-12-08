[CmdletBinding()]
param(
    [switch]$Fast,
    [switch]$Clippy,
    [switch]$NoFrontend
)

$ErrorActionPreference = "Stop"
$Root = Resolve-Path (Join-Path $PSScriptRoot "..")

function Invoke-QuietStep {
    param(
        [string]$Label,
        [scriptblock]$Action
    )
    $prevPref = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $output = & $Action 2>&1
    $code = $LASTEXITCODE
    $ErrorActionPreference = $prevPref
    if ($code -ne 0) {
        Write-Host "FAIL [$Label]" -ForegroundColor Red
        $output | Select-Object -Last 40 | ForEach-Object { Write-Host $_ }
        exit $code
    }
}

$py = if (Get-Command python -ErrorAction SilentlyContinue) { "python" } else { "python3" }

Invoke-QuietStep "harness" { & $py "$Root\.agents\skills\harness-audit\scripts\check-harness.py" --strict }
Invoke-QuietStep "codebase-map" { & $py "$Root\scripts\gen-codebase-map.py" --check }
Invoke-QuietStep "cargo-check" { cargo check --workspace --locked --manifest-path "$Root\Cargo.toml" }

if (-not $Fast) {
    Invoke-QuietStep "cargo-test" { cargo test --workspace --locked --manifest-path "$Root\Cargo.toml" }
}

if ($Clippy) {
    Invoke-QuietStep "cargo-clippy" { cargo clippy --workspace --locked --manifest-path "$Root\Cargo.toml" }
}

if (-not $NoFrontend) {
    Invoke-QuietStep "frontend-check" {
        Push-Location (Join-Path $Root "apps\desktop")
        try { npm run check:ai } finally { Pop-Location }
    }
}

Write-Output "OK (0 errors)"
