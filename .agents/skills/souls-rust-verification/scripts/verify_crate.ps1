<#
.SYNOPSIS
    Portable crate verification runner for the Souls Engine workspace (PS 5.1 / PS 7+).
.DESCRIPTION
    Resolves the repository root dynamically by walking ancestors until Cargo.toml
    with [workspace] is found. Runs fail-fast verification with CARGO_INCREMENTAL=0:
    cargo check -> cargo test -> cargo clippy (-D warnings).
.PARAMETER Crate
    Name of the workspace crate to verify (required unless -Help is passed).
.PARAMETER Serial
    Force --test-threads=1 for cargo test (automatically enabled for souls_server).
.PARAMETER WithOptionalTools
    Also run optional installed tools (cargo-nextest, cargo-llvm-cov, cargo-mutants list).
.PARAMETER Help
    Show usage information and exit with code 0.
#>
param(
    [Parameter(Mandatory = $false)]
    [string]$Crate = "",

    [Parameter(Mandatory = $false)]
    [switch]$Serial,

    [Parameter(Mandatory = $false)]
    [switch]$WithOptionalTools,

    [Parameter(Mandatory = $false)]
    [switch]$Help
)

$ErrorActionPreference = "Stop"

function Show-Usage {
    Write-Output "Usage: verify_crate.ps1 -Crate <crate_name> [-Serial] [-WithOptionalTools] [-Help]"
    Write-Output ""
    Write-Output "Runs fail-fast Rust verification with CARGO_INCREMENTAL=0:"
    Write-Output "  1. cargo check -p <crate>  (fix the 1st compiler error first)"
    Write-Output "  2. cargo test -p <crate>   (--test-threads=1 if -Serial or souls_server)"
    Write-Output "  3. cargo clippy -p <crate> --all-targets -- -D warnings"
    Write-Output ""
    Write-Output "Options:"
    Write-Output "  -Crate <name>        Target crate name in workspace"
    Write-Output "  -Serial              Run tests with --test-threads=1"
    Write-Output "  -WithOptionalTools   Probe/run optional nextest/llvm-cov if installed"
    Write-Output "  -Help, --help, -h    Show this help message and exit 0"
}

if ($Help -or $Crate -eq "-h" -or $Crate -eq "--help" -or $Crate -eq "-Help") {
    Show-Usage
    exit 0
}

foreach ($extraArg in $args) {
    if ($extraArg -eq "-h" -or $extraArg -eq "--help" -or $extraArg -eq "-Help") {
        Show-Usage
        exit 0
    }
}

if ([string]::IsNullOrWhiteSpace($Crate)) {
    Write-Error "Missing -Crate parameter. Run with -Help for usage."
    exit 2
}

function Find-WorkspaceRoot {
    param([string]$StartDir)
    $dir = [System.IO.DirectoryInfo]::new($StartDir)
    while ($null -ne $dir) {
        $cargoToml = Join-Path $dir.FullName "Cargo.toml"
        if (Test-Path -LiteralPath $cargoToml) {
            $raw = [System.IO.File]::ReadAllText($cargoToml)
            if ($raw -match "\[workspace\]") {
                return $dir.FullName
            }
        }
        $dir = $dir.Parent
    }
    return $null
}

$root = Find-WorkspaceRoot -StartDir (Get-Location).Path
if ($null -eq $root) {
    $root = Find-WorkspaceRoot -StartDir $PSScriptRoot
}
if ($null -eq $root) {
    Write-Error "Could not locate workspace root (Cargo.toml with [workspace])."
    exit 2
}

$env:CARGO_INCREMENTAL = "0"
Push-Location -LiteralPath $root
try {
    Write-Output "[verify_crate] Workspace root: $root"
    Write-Output "[verify_crate] Crate: $Crate"

    Write-Output "[1/3] cargo check -p $Crate"
    & cargo check -p $Crate
    $rc = $LASTEXITCODE
    if ($rc -ne 0) {
        Write-Output "[FAIL-FAST] cargo check failed (exit $rc). Fix ONLY the 1st root compiler error first, then re-run."
        exit $rc
    }

    $useSerial = $Serial.IsPresent -or ($Crate -eq "souls_server")
    Write-Output ("[2/3] cargo test -p $Crate" + $(if ($useSerial) { " -- --test-threads=1" } else { "" }))
    if ($useSerial) {
        & cargo test -p $Crate -- --test-threads=1
    } else {
        & cargo test -p $Crate
    }
    $rc = $LASTEXITCODE
    if ($rc -ne 0) {
        Write-Output "[FAIL] cargo test failed (exit $rc)."
        exit $rc
    }

    Write-Output "[3/3] cargo clippy -p $Crate --all-targets -- -D warnings"
    & cargo clippy -p $Crate --all-targets -- -D warnings
    $rc = $LASTEXITCODE
    if ($rc -ne 0) {
        Write-Output "[FAIL] cargo clippy failed (exit $rc)."
        exit $rc
    }

    if ($WithOptionalTools.IsPresent) {
        Write-Output "[optional] Probing optional verification tools..."
        $cargoList = (& cargo --list 2>$null) -join "`n"
        if ($cargoList -match "(?m)^\s+nextest\b") {
            Write-Output "  OK: cargo-nextest detected"
        } else {
            Write-Output "  MISS: cargo-nextest (opt-in: cargo install cargo-nextest --locked)"
        }
        if ($cargoList -match "(?m)^\s+llvm-cov\b") {
            Write-Output "  OK: cargo-llvm-cov detected"
        } else {
            Write-Output "  MISS: cargo-llvm-cov (opt-in: cargo install cargo-llvm-cov --locked)"
        }
        if ($cargoList -match "(?m)^\s+mutants\b") {
            Write-Output "  OK: cargo-mutants detected"
        } else {
            Write-Output "  MISS: cargo-mutants (opt-in: cargo install cargo-mutants --locked)"
        }
    }

    Write-Output "[OK] All required verification checks passed for $Crate."
    exit 0
}
finally {
    Pop-Location
}
