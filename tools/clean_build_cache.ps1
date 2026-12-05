# tools/clean_build_cache.ps1 - Faxina segura de artefatos debug em Z:\souls_engine (preserva release e sccache)

[CmdletBinding()]
param(
    [string]$SourceDir = "Z:\souls_engine"
)

$ErrorActionPreference = "Stop"

function Get-DriveFreeGb {
    param([string]$DriveLetter = "Z")
    $drv = Get-PSDrive -Name $DriveLetter -ErrorAction SilentlyContinue
    if ($null -eq $drv) { return $null }
    return [math]::Round($drv.Free / 1GB, 2)
}

$freeBefore = Get-DriveFreeGb -DriveLetter "Z"
Write-Host "=== Limpeza Segura de Build Cache (Souls Engine) ===" -ForegroundColor Cyan
if ($null -ne $freeBefore) {
    Write-Host "Espaco livre em Z:\ (antes): $freeBefore GB" -ForegroundColor Yellow
}

$debugTargets = @(
    (Join-Path $SourceDir "target\x86_64-pc-windows-msvc\debug"),
    (Join-Path $SourceDir "target\debug")
)

foreach ($dir in $debugTargets) {
    if (Test-Path $dir) {
        Write-Host "  -> Removendo $dir ..." -ForegroundColor Gray
        Remove-Item -Path $dir -Recurse -Force -ErrorAction SilentlyContinue
        Write-Host "  OK: removido $dir" -ForegroundColor Green
    } else {
        Write-Host "  (skip) $dir nao existe." -ForegroundColor DarkGray
    }
}

$sccacheDir = Join-Path $SourceDir ".souls_data\sccache"
if (Test-Path $sccacheDir) {
    $scBytes = (Get-ChildItem -Path $sccacheDir -Recurse -File -ErrorAction SilentlyContinue | Measure-Object -Property Length -Sum).Sum
    $scGb = [math]::Round(($scBytes / 1GB), 2)
    Write-Host "Tamanho atual de .souls_data\sccache (preservado): $scGb GB" -ForegroundColor Cyan
}

$freeAfter = Get-DriveFreeGb -DriveLetter "Z"
if ($null -ne $freeAfter) {
    Write-Host "Espaco livre em Z:\ (depois): $freeAfter GB" -ForegroundColor Green
}
