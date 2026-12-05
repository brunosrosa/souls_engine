# tools/build_souls_release.ps1 - Compilacao Otimizada de Producao para Windows x86_64 (LLD + sccache)
$ErrorActionPreference = "Stop"

Write-Host "=== Compilando Souls Engine em Modo Release (--release) com sccache & rust-lld ===" -ForegroundColor Cyan

$env:CARGO_INCREMENTAL = "0"

$sccacheCmd = Get-Command "sccache" -ErrorAction SilentlyContinue
$sccacheFallback = Join-Path $env:USERPROFILE ".cargo\bin\sccache.exe"
$sccacheExe = if ($sccacheCmd) { $sccacheCmd.Source } elseif (Test-Path $sccacheFallback) { $sccacheFallback } else { $null }
$env:SCCACHE_DIR = "Z:\souls_engine\.souls_data\sccache"
$env:SCCACHE_CACHE_SIZE = "15G"
$env:SCCACHE_IDLE_TIMEOUT = "0"
if ($sccacheExe) {
    $env:RUSTC_WRAPPER = $sccacheExe
}

if (-not (Test-Path $env:SCCACHE_DIR)) {
    New-Item -ItemType Directory -Path $env:SCCACHE_DIR -Force | Out-Null
}

function Copy-FileWithRetry {
    param(
        [Parameter(Mandatory = $true)][string]$Source,
        [Parameter(Mandatory = $true)][string]$Destination,
        [int]$MaxAttempts = 10,
        [int]$DelayMs = 500
    )
    if ([System.IO.Path]::GetFullPath($Source) -ieq [System.IO.Path]::GetFullPath($Destination)) {
        return
    }
    for ($attempt = 1; $attempt -le $MaxAttempts; $attempt++) {
        try {
            Copy-Item -Path $Source -Destination $Destination -Force
            return
        } catch {
            if ($attempt -eq $MaxAttempts) {
                throw "Falha ao copiar '$Source' -> '$Destination' apos $MaxAttempts tentativas: $($_.Exception.Message)"
            }
            Start-Sleep -Milliseconds $DelayMs
        }
    }
}

# Reinicia o daemon sccache com o ambiente explicito no Dev Drive ReFS (evita fallback em C:\AppData\Local\Mozilla\sccache)
$prevEap = $ErrorActionPreference
$ErrorActionPreference = "Continue"
if ($sccacheExe) {
    & $sccacheExe --stop-server 2>$null | Out-Null
    & $sccacheExe --start-server | Out-Null
}

# Compilacao Release via toolchain estavel MSVC com rust-lld e sccache
rustup run stable cargo build --release -p souls_server -p souls_llm_local_arena
$buildExit = $LASTEXITCODE
$ErrorActionPreference = $prevEap

if ($buildExit -eq 0) {
    $candidates = @(
        "Z:\souls_engine\target\x86_64-pc-windows-msvc\release\souls_server.exe",
        "Z:\souls_engine\target\release\souls_server.exe"
    )
    $arenaCandidates = @(
        "Z:\souls_engine\target\x86_64-pc-windows-msvc\release\souls_arena.exe",
        "Z:\souls_engine\target\release\souls_arena.exe"
    )
    $serverExe = $candidates | Where-Object { Test-Path $_ } | Sort-Object { (Get-Item $_).LastWriteTime } -Descending | Select-Object -First 1
    $arenaExe = $arenaCandidates | Where-Object { Test-Path $_ } | Sort-Object { (Get-Item $_).LastWriteTime } -Descending | Select-Object -First 1

    if ($serverExe) {
        $relDir = "Z:\souls_engine\target\release"
        $msvcDir = "Z:\souls_engine\target\x86_64-pc-windows-msvc\release"
        $appDataDir = Join-Path $env:LOCALAPPDATA "SoulsEngine"

        if (-not (Test-Path $relDir)) { New-Item -ItemType Directory -Path $relDir -Force | Out-Null }
        if (-not (Test-Path $appDataDir)) { New-Item -ItemType Directory -Path $appDataDir -Force | Out-Null }

        # Encerra daemon ativo antes de sobrescrever binarios instalados e aguarda liberacao de lock
        $running = Get-Process -Name "souls_server", "souls_engine" -ErrorAction SilentlyContinue
        if ($running) {
            Write-Host "-> Encerrando daemon ativo antes de sincronizar binarios..." -ForegroundColor Yellow
            Stop-Process -Name "souls_server", "souls_engine" -Force -ErrorAction SilentlyContinue
            $deadline = (Get-Date).AddSeconds(15)
            while ((Get-Date) -lt $deadline) {
                if (-not (Get-Process -Name "souls_server", "souls_engine" -ErrorAction SilentlyContinue)) {
                    break
                }
                Start-Sleep -Milliseconds 300
            }
            if (Get-Process -Name "souls_server", "souls_engine" -ErrorAction SilentlyContinue) {
                Write-Host "[ERRO] Timeout aguardando encerramento de souls_server/souls_engine." -ForegroundColor Red
                exit 1
            }
            Start-Sleep -Milliseconds 500
        }

        $engineExe = Join-Path $relDir "souls_engine.exe"
        $relServerExe = Join-Path $relDir "souls_server.exe"
        $msvcEngineExe = Join-Path $msvcDir "souls_engine.exe"
        $installedEngineExe = Join-Path $appDataDir "souls_engine.exe"
        $installedServerExe = Join-Path $appDataDir "souls_server.exe"

        Copy-FileWithRetry -Source $serverExe -Destination $engineExe
        Copy-FileWithRetry -Source $serverExe -Destination $relServerExe
        Copy-FileWithRetry -Source $serverExe -Destination $msvcEngineExe
        Copy-FileWithRetry -Source $serverExe -Destination $installedEngineExe
        Copy-FileWithRetry -Source $serverExe -Destination $installedServerExe

        if ($arenaExe) {
            Copy-FileWithRetry -Source $arenaExe -Destination (Join-Path $relDir "souls_arena.exe")
            Copy-FileWithRetry -Source $arenaExe -Destination (Join-Path $msvcDir "souls_arena.exe")
            Copy-FileWithRetry -Source $arenaExe -Destination (Join-Path $appDataDir "souls_arena.exe")
        }

        # Sincroniza os 4 sidecars SAST e regras Semgrep/Opengrep para %LOCALAPPDATA%\SoulsEngine\anthropophagy\
        $anthroSrc = "Z:\souls_engine\crates\souls_anthropophagy"
        $anthroDest = Join-Path $appDataDir "anthropophagy"
        $anthroBinDest = Join-Path $anthroDest "bin"
        $anthroSemgrepDest = Join-Path $anthroDest "semgrep"
        if (-not (Test-Path $anthroBinDest)) { New-Item -ItemType Directory -Path $anthroBinDest -Force | Out-Null }
        if (-not (Test-Path $anthroSemgrepDest)) { New-Item -ItemType Directory -Path $anthroSemgrepDest -Force | Out-Null }
        foreach ($sastBin in @(
            "opengrep-x86_64-pc-windows-msvc.exe",
            "biome-x86_64-pc-windows-msvc.exe",
            "ruff-x86_64-pc-windows-msvc.exe",
            "oxlint-x86_64-pc-windows-msvc.exe"
        )) {
            $srcSast = Join-Path (Join-Path $anthroSrc "bin") $sastBin
            if (Test-Path $srcSast) {
                Copy-FileWithRetry -Source $srcSast -Destination (Join-Path $anthroBinDest $sastBin)
            }
        }
        $srcSemgrep = Join-Path $anthroSrc "semgrep"
        if (Test-Path $srcSemgrep) {
            Copy-Item -Path "$srcSemgrep\*" -Destination $anthroSemgrepDest -Recurse -Force
        }

        $srcLauncher = "Z:\souls_engine\tools\souls_launcher.ps1"
        if (Test-Path $srcLauncher) {
            Copy-FileWithRetry -Source $srcLauncher -Destination (Join-Path $appDataDir "souls_launcher.ps1")
        }
        $srcStartBat = "Z:\souls_engine\start_souls.bat"
        if (Test-Path $srcStartBat) {
            Copy-FileWithRetry -Source $srcStartBat -Destination (Join-Path $appDataDir "start_souls.bat")
        }
        $srcStopBat = "Z:\souls_engine\stop_souls.bat"
        if (Test-Path $srcStopBat) {
            Copy-FileWithRetry -Source $srcStopBat -Destination (Join-Path $appDataDir "stop_souls.bat")
        }
        $srcBranding = "Z:\souls_engine\assets\branding"
        $destBranding = Join-Path $appDataDir "assets\branding"
        if (Test-Path $srcBranding) {
            if (-not (Test-Path $destBranding)) { New-Item -ItemType Directory -Path $destBranding -Force | Out-Null }
            Copy-Item -Path "$srcBranding\*" -Destination $destBranding -Recurse -Force
        }

        $srcHash = (Get-FileHash -Path $serverExe -Algorithm SHA256).Hash
        $instEngineHash = (Get-FileHash -Path $installedEngineExe -Algorithm SHA256).Hash
        $instServerHash = (Get-FileHash -Path $installedServerExe -Algorithm SHA256).Hash
        if ($srcHash -ne $instEngineHash -or $srcHash -ne $instServerHash) {
            Write-Host "[ERRO] Divergencia SHA-256 nos binarios instalados!" -ForegroundColor Red
            exit 1
        }
        $bytesLen = (Get-Item $installedEngineExe).Length

        Write-Host "[OK] Binarios de Producao sincronizados a partir de: $serverExe" -ForegroundColor Green
        Write-Host "  - $relServerExe" -ForegroundColor Yellow
        Write-Host "  - $engineExe" -ForegroundColor Yellow
        Write-Host "  - $msvcEngineExe" -ForegroundColor Yellow
        Write-Host "[OK] Atualizado e verificado em: $appDataDir ($bytesLen bytes, SHA256 $($srcHash.Substring(0, 16))...)" -ForegroundColor Green

        Write-Host "[OK] Cache incremental de dev/test preservado." -ForegroundColor Green

        if ($sccacheExe) {
            Write-Host "=== Estatisticas do Cache sccache ===" -ForegroundColor Cyan
            $ErrorActionPreference = "Continue"
            & $sccacheExe --show-stats
        }
    } else {
        Write-Host "[ERRO] Nenhum binario souls_server.exe encontrado apos build." -ForegroundColor Red
        exit 1
    }
} else {
    Write-Host "[ERRO] Falha na compilacao de release." -ForegroundColor Red
    exit 1
}
