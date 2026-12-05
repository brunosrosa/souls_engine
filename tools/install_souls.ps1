# tools/install_souls.ps1 - Script Mestre de Instalacao, Setup e Simbiose do Souls Engine (v0.9.5)
# Governanca: Linhas Vermelhas 1 e 4 do AGENTS.md, ADR-003, ADR-005, ADR-036

[CmdletBinding()]
param(
    [string]$InstallDir = "$env:LOCALAPPDATA\SoulsEngine",
    [string]$SourceDir  = "Z:\souls_engine",
    [string]$VhdxPath   = "C:\dev_projects\Souls_FORGE.vhdx",
    [string]$ModelsDir  = "$env:USERPROFILE\llm_local_models",
    [switch]$SkipBuild,
    [switch]$CleanDebugCache
)

$ErrorActionPreference = "Stop"
$Utf8NoBom = [System.Text.UTF8Encoding]::new($false)

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host " INSTALADOR MESTRE & SETUP SIMBIOTICO - SOULS ENGINE       " -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "Origem do Workspace:   $SourceDir" -ForegroundColor Yellow
Write-Host "Destino de Instalacao: $InstallDir" -ForegroundColor Yellow
Write-Host "Diretorio de Modelos:  $ModelsDir" -ForegroundColor Yellow

# Assegura a pasta de modelos universais
if (-not (Test-Path $ModelsDir)) {
    New-Item -ItemType Directory -Path $ModelsDir -Force | Out-Null
}

# ============================================================================
# ETAPA 1: VERIFICACAO E MONTAGEM DO DEV DRIVE REFS (Z:)
# ============================================================================
Write-Host "`n[1/5] Verificando Dev Drive ReFS..." -ForegroundColor Cyan

$sourceDrive = Split-Path -Path $SourceDir -Qualifier
if ($sourceDrive -and -not (Test-Path "$sourceDrive\")) {
    if (Test-Path $VhdxPath) {
        Write-Host "  -> Unidade $sourceDrive nao montada. Montando VHDX: $VhdxPath..." -ForegroundColor Yellow
        Mount-DiskImage -ImagePath $VhdxPath -NoDriveLetter:$false -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 1500
    }
}

if (-not (Test-Path $SourceDir)) {
    Write-Error "ERRO CRITICO: Nao foi possivel acessar o workspace em '$SourceDir'."
    exit 1
}
Write-Host "  [OK] Workspace acessivel em $SourceDir." -ForegroundColor Green

# Assegura a estrutura de dados persistentes no ReFS
$soulsDataDir = Join-Path $SourceDir ".souls_data"
$configDir = Join-Path $soulsDataDir "config"
$logsDir = Join-Path $soulsDataDir "logs"
$sccacheDir = Join-Path $soulsDataDir "sccache"

foreach ($dir in @($soulsDataDir, $configDir, $logsDir, $sccacheDir)) {
    if (-not (Test-Path $dir)) {
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
    }
}
Write-Host "  [OK] Estrutura de persistencia em $soulsDataDir verificada." -ForegroundColor Green

# ============================================================================
# ETAPA 2: COMPILACAO RELEASE DOS BINARIOS NATIVOS
# ============================================================================
Write-Host "`n[2/5] Verificando binarios de producao (Release)..." -ForegroundColor Cyan

$env:SCCACHE_DIR = $sccacheDir
$env:SCCACHE_CACHE_SIZE = "15G"
$env:SCCACHE_IDLE_TIMEOUT = "0"
$sccacheCmd = Get-Command "sccache" -ErrorAction SilentlyContinue
$sccacheFallback = Join-Path $env:USERPROFILE ".cargo\bin\sccache.exe"
$sccacheExe = if ($sccacheCmd) { $sccacheCmd.Source } elseif (Test-Path $sccacheFallback) { $sccacheFallback } else { $null }
if ($sccacheExe) {
    $env:RUSTC_WRAPPER = $sccacheExe
}

$candidates = @(
    (Join-Path $SourceDir "target\x86_64-pc-windows-msvc\release\souls_server.exe"),
    (Join-Path $SourceDir "target\release\souls_server.exe")
)
$arenaCandidates = @(
    (Join-Path $SourceDir "target\x86_64-pc-windows-msvc\release\souls_arena.exe"),
    (Join-Path $SourceDir "target\release\souls_arena.exe")
)

if (-not $SkipBuild) {
    Write-Host "  -> Compilando binarios nativos release com MSVC (cargo build --release -p souls_server -p souls_llm_local_arena)..." -ForegroundColor Yellow
    Push-Location $SourceDir
    try {
        if ($sccacheExe) {
            & $sccacheExe --stop-server 2>$null | Out-Null
            & $sccacheExe --start-server | Out-Null
        }
        cargo build --release -p souls_server -p souls_llm_local_arena
        if ($LASTEXITCODE -ne 0) {
            Write-Error "Falha na compilacao release de souls_server / souls_llm_local_arena."
            exit 1
        }
    } finally {
        Pop-Location
    }
}

$serverExeSource = $candidates | Where-Object { Test-Path $_ } | Sort-Object { (Get-Item $_).LastWriteTime } -Descending | Select-Object -First 1
$arenaExeSource = $arenaCandidates | Where-Object { Test-Path $_ } | Sort-Object { (Get-Item $_).LastWriteTime } -Descending | Select-Object -First 1

if (-not $serverExeSource -or -not (Test-Path $serverExeSource)) {
    Write-Error "Binario release souls_server.exe nao encontrado."
    exit 1
}
Write-Host "  [OK] Binario fonte validado: $serverExeSource" -ForegroundColor Green
if ($arenaExeSource -and (Test-Path $arenaExeSource)) {
    Write-Host "  [OK] Binario Arena validado: $arenaExeSource" -ForegroundColor Green
}

# ============================================================================
# ETAPA 3: INSTALACAO EM %LOCALAPPDATA%\SoulsEngine
# ============================================================================
Write-Host "`n[3/5] Instalando arquivos em $InstallDir..." -ForegroundColor Cyan

if (-not (Test-Path $InstallDir)) {
    New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
}

# Encerra qualquer daemon ativo antes de atualizar arquivos
$running = Get-Process -Name "souls_server", "souls_engine" -ErrorAction SilentlyContinue
if ($running) {
    Write-Host "  -> Encerrando daemon ativo antes de atualizar binarios..." -ForegroundColor Yellow
    Stop-Process -Name "souls_server", "souls_engine" -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 1200
}

# 1. Copia binarios com identidade dupla + CLI souls_arena.exe
$installedServerExe = Join-Path $InstallDir "souls_server.exe"
$installedEngineExe = Join-Path $InstallDir "souls_engine.exe"
$installedArenaExe  = Join-Path $InstallDir "souls_arena.exe"

Copy-Item -Path $serverExeSource -Destination $installedServerExe -Force
Copy-Item -Path $serverExeSource -Destination $installedEngineExe -Force
if ($arenaExeSource -and (Test-Path $arenaExeSource)) {
    Copy-Item -Path $arenaExeSource -Destination $installedArenaExe -Force
    Write-Host "  [OK] Copiados binarios nativos: souls_server.exe, souls_engine.exe e souls_arena.exe." -ForegroundColor Green
} else {
    Write-Host "  [OK] Copiados binarios nativos: souls_server.exe e souls_engine.exe." -ForegroundColor Green
}

# 1b. Copia ativos estaticos do Motor de Antropofagia (4 sidecars SAST + regras Semgrep/Opengrep)
$anthroInstallDir = Join-Path $InstallDir "anthropophagy"
$anthroBinDest = Join-Path $anthroInstallDir "bin"
$anthroSemgrepDest = Join-Path $anthroInstallDir "semgrep"
foreach ($d in @($anthroInstallDir, $anthroBinDest, $anthroSemgrepDest)) {
    if (-not (Test-Path $d)) {
        New-Item -ItemType Directory -Path $d -Force | Out-Null
    }
}
$anthroSrcRoot = Join-Path $SourceDir "crates\souls_anthropophagy"
foreach ($sastBin in @(
    "opengrep-x86_64-pc-windows-msvc.exe",
    "biome-x86_64-pc-windows-msvc.exe",
    "ruff-x86_64-pc-windows-msvc.exe",
    "oxlint-x86_64-pc-windows-msvc.exe"
)) {
    $srcBin = Join-Path (Join-Path $anthroSrcRoot "bin") $sastBin
    if (Test-Path $srcBin) {
        Copy-Item -Path $srcBin -Destination (Join-Path $anthroBinDest $sastBin) -Force
    }
}
$srcSemgrep = Join-Path $anthroSrcRoot "semgrep"
if (Test-Path $srcSemgrep) {
    Copy-Item -Path "$srcSemgrep\*" -Destination $anthroSemgrepDest -Recurse -Force
}
Write-Host "  [OK] Sidecars SAST e regras de Antropofagia instalados em $anthroInstallDir." -ForegroundColor Green

# 2. Copia pasta de branding e icones
$assetsBrandingDir = Join-Path $InstallDir "assets\branding"
if (-not (Test-Path $assetsBrandingDir)) {
    New-Item -ItemType Directory -Path $assetsBrandingDir -Force | Out-Null
}
$srcBranding = Join-Path $SourceDir "assets\branding"
if (Test-Path $srcBranding) {
    Copy-Item -Path "$srcBranding\*" -Destination $assetsBrandingDir -Recurse -Force
    Write-Host "  [OK] Icones e branding instalados em $assetsBrandingDir." -ForegroundColor Green
}

# 3. Copia scripts de controle operacional
$installedLauncher = Join-Path $InstallDir "souls_launcher.ps1"
$installedStartBat = Join-Path $InstallDir "start_souls.bat"
$installedStopBat  = Join-Path $InstallDir "stop_souls.bat"

Copy-Item -Path (Join-Path $SourceDir "tools\souls_launcher.ps1") -Destination $installedLauncher -Force

$startBatContent = @"
@echo off
setlocal
title Souls Engine
set "LAUNCHER=%~dp0souls_launcher.ps1"
where pwsh >nul 2>&1
if %errorlevel%==0 (
    pwsh -NoProfile -ExecutionPolicy Bypass -File "%LAUNCHER%"
) else (
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%LAUNCHER%"
)
"@
[System.IO.File]::WriteAllText($installedStartBat, $startBatContent.Replace("`r`n", "`n"), [System.Text.Encoding]::ASCII)

$stopBatContent = @"
@echo off
echo Encerrando daemon Souls Engine...
taskkill /F /T /IM souls_server.exe >nul 2>&1
taskkill /F /T /IM souls_engine.exe >nul 2>&1
echo Concluido.
"@
[System.IO.File]::WriteAllText($installedStopBat, $stopBatContent.Replace("`r`n", "`n"), [System.Text.Encoding]::ASCII)
Write-Host "  [OK] Scripts operacionais (start_souls.bat, stop_souls.bat) configurados." -ForegroundColor Green

# 4. Configuracao global centralizada souls_config.toml (preservando config existente com backup)
$globalConfigPath = Join-Path $configDir "souls_config.toml"
if (Test-Path $globalConfigPath) {
    $cfgTs = (Get-Date).ToString("yyyyMMdd_HHmmss")
    $cfgBak = "$globalConfigPath.bak_$cfgTs"
    Copy-Item -Path $globalConfigPath -Destination $cfgBak -Force
    Write-Host "  [OK] Backup preventivo de souls_config.toml salvo em $cfgBak (configuracao existente preservada)." -ForegroundColor Green
} else {
    $formattedSourceDir = $SourceDir.Replace('\', '/')
    $formattedDataDir = $soulsDataDir.Replace('\', '/')
    $formattedModelsDir = $ModelsDir.Replace('\', '/')
    $tomlContent = @"
# souls_config.toml - Configuracao Global Canonica do Souls Engine

[workspace]
root = "$formattedSourceDir"

[storage]
data_dir = "$formattedDataDir"
database_path = "$formattedDataDir/db/souls_memory.db"
lancedb_path = "$formattedDataDir/vectors/souls_vectors.lance"

[models]
models_dir = "$formattedModelsDir"

[server]
host = "127.0.0.1"
port = 9123
streamable_http = true

[hardware]
wddm_reserve_mb = 850
"@
    [System.IO.File]::WriteAllText($globalConfigPath, $tomlContent.Replace("`r`n", "`n") + "`n", $Utf8NoBom)
    Write-Host "  [OK] Criado arquivo inicial souls_config.toml em $globalConfigPath." -ForegroundColor Green
}

# ============================================================================
# ETAPA 4: CRIACAO DE ATALHOS NO MENU INICIAR E AREA DE TRABALHO
# ============================================================================
Write-Host "`n[4/5] Criando atalhos no Windows (Menu Iniciar e Desktop)..." -ForegroundColor Cyan

$wshShell = New-Object -ComObject WScript.Shell
$iconPath = Join-Path $assetsBrandingDir "souls_icon_cyan.ico"
$pwshCmd = Get-Command "pwsh.exe" -ErrorAction SilentlyContinue
$psExe = if ($pwshCmd) { $pwshCmd.Source } else { "powershell.exe" }

# Atalho no Menu Iniciar
$startMenuDir = [Environment]::GetFolderPath('Programs')
$startShortcutPath = Join-Path $startMenuDir "Souls Engine.lnk"
$shortcut = $wshShell.CreateShortcut($startShortcutPath)
$shortcut.TargetPath = $psExe
$shortcut.Arguments = "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$installedLauncher`""
$shortcut.WorkingDirectory = $InstallDir
if (Test-Path $iconPath) {
    $shortcut.IconLocation = $iconPath
}
$shortcut.Description = "Souls Engine Bare-Metal Daemon"
$shortcut.WindowStyle = 7 # Minimized
$shortcut.Save()
Write-Host "  [OK] Atalho criado no Menu Iniciar: $startShortcutPath" -ForegroundColor Green

# Atalho na Area de Trabalho (Desktop)
$desktopDir = [Environment]::GetFolderPath('Desktop')
$desktopShortcutPath = Join-Path $desktopDir "Souls Engine.lnk"
$deskShortcut = $wshShell.CreateShortcut($desktopShortcutPath)
$deskShortcut.TargetPath = $psExe
$deskShortcut.Arguments = "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$installedLauncher`""
$deskShortcut.WorkingDirectory = $InstallDir
if (Test-Path $iconPath) {
    $deskShortcut.IconLocation = $iconPath
}
$deskShortcut.Description = "Souls Engine Bare-Metal Daemon"
$deskShortcut.WindowStyle = 7
$deskShortcut.Save()
Write-Host "  [OK] Atalho criado no Desktop: $desktopShortcutPath" -ForegroundColor Green

# ============================================================================
# ETAPA 5: INTEGRACAO SIMBIOTICA COM HERMES AGENT & PLUGINS
# ============================================================================
Write-Host "`n[5/5] Integrando com o Hermes Agent..." -ForegroundColor Cyan

$hermesConfigDir = "$env:LOCALAPPDATA\hermes"
$hermesConfigFile = Join-Path $hermesConfigDir "config.yaml"

if (Test-Path $hermesConfigFile) {
    $timestamp = (Get-Date).ToString("yyyyMMdd_HHmmss")
    $bakFile = "$hermesConfigFile.bak_$timestamp"
    Copy-Item -Path $hermesConfigFile -Destination $bakFile -Force
    Write-Host "  [OK] Backup do config.yaml criado em: $bakFile" -ForegroundColor Green

    $rawYaml = [System.IO.File]::ReadAllText($hermesConfigFile, $Utf8NoBom).Replace("`r`n", "`n")

    # Merge seguro na chave mcp_servers inspecionando apenas seu bloco filho (AGENTS.md Sec 8.1)
    $yamlLines = $rawYaml -split "`r?`n"
    $insideMcpServers = $false
    $hasSoulsUnderMcpServers = $false
    $mcpHeaderIdx = -1
    for ($i = 0; $i -lt $yamlLines.Count; $i++) {
        $ln = $yamlLines[$i]
        if ($ln -match "^mcp_servers:\s*(\{\s*\})?\s*(?:#.*)?$") {
            $insideMcpServers = $true
            $mcpHeaderIdx = $i
            continue
        }
        if ($insideMcpServers) {
            if ($ln -match "^\S") {
                $insideMcpServers = $false
            } elseif ($ln -match "^[ \t]+souls_engine\s*:") {
                $hasSoulsUnderMcpServers = $true
                break
            }
        }
    }

    if (-not $hasSoulsUnderMcpServers) {
        $childLines = @(
            "  souls_engine:",
            "    url: `"http://127.0.0.1:9123/mcp`"",
            "    transport: `"http`""
        )
        $outLines = [System.Collections.Generic.List[string]]::new()
        if ($mcpHeaderIdx -ge 0) {
            for ($i = 0; $i -lt $yamlLines.Count; $i++) {
                if ($i -eq $mcpHeaderIdx) {
                    $outLines.Add("mcp_servers:")
                    foreach ($cl in $childLines) { $outLines.Add($cl) }
                } else {
                    $outLines.Add($yamlLines[$i])
                }
            }
        } else {
            $outLines.Add("mcp_servers:")
            foreach ($cl in $childLines) { $outLines.Add($cl) }
            $outLines.Add("")
            foreach ($ln in $yamlLines) { $outLines.Add($ln) }
        }
        $newYaml = ($outLines -join "`n").TrimEnd("`n") + "`n"
        [System.IO.File]::WriteAllText($hermesConfigFile, $newYaml, $Utf8NoBom)
        Write-Host "  [OK] Conexao MCP do Souls Engine mesclada com seguranca em mcp_servers do config.yaml." -ForegroundColor Green
    } else {
        Write-Host "  [OK] souls_engine ja configurado em mcp_servers do config.yaml do Hermes." -ForegroundColor Green
    }

    if (Get-Command "hermes" -ErrorAction SilentlyContinue) {
        Write-Host "  -> Validando com 'hermes config check'..." -ForegroundColor Gray
        $checkOutput = hermes config check 2>&1
        if ($LASTEXITCODE -eq 0) {
            Write-Host "  [OK] Hermes config check aprovado com sucesso!" -ForegroundColor Green
        } else {
            Write-Warning "Aviso no hermes config check: $checkOutput"
        }
    }
} else {
    Write-Host "  (i) config.yaml do Hermes nao localizado em $hermesConfigDir. Pulando injecao direta." -ForegroundColor Gray
}

# Linkagem de plugins desktop
$hermesPluginsDir = "$env:LOCALAPPDATA\hermes\desktop-plugins"
if (-not (Test-Path $hermesPluginsDir)) {
    New-Item -ItemType Directory -Path $hermesPluginsDir -Force | Out-Null
}

$adaptersRoot = Join-Path $SourceDir "adapters"
$plugins = @("hermes_dashboard_souls", "hermes_memory_souls")

function Remove-PathSafely {
    param([string]$TargetPath)
    if (-not (Test-Path -LiteralPath $TargetPath)) { return }
    $item = Get-Item -LiteralPath $TargetPath -Force
    if ($item.Attributes -band [System.IO.FileAttributes]::ReparsePoint) {
        [System.IO.Directory]::Delete($TargetPath)
    } else {
        Remove-Item -LiteralPath $TargetPath -Recurse -Force
    }
}

foreach ($p in $plugins) {
    $src = Join-Path $adaptersRoot $p
    $dst = Join-Path $hermesPluginsDir $p
    if (Test-Path $src) {
        Remove-PathSafely -TargetPath $dst
        try {
            New-Item -ItemType Junction -Path $dst -Target $src -Force | Out-Null
            Write-Host "  [OK] Plugin $p conectado via Junction em $dst." -ForegroundColor Green
        } catch {
            Copy-Item -Path $src -Destination $dst -Recurse -Force
            Write-Host "  [OK] Plugin $p copiado para $dst." -ForegroundColor Green
        }
    }
}

# Sincronia segura rastreada por hash das skills canonicas via tools/sync_skills.ps1
$workspaceSkillsDir = Join-Path $SourceDir ".agents\skills"
$hermesSkillsDir = "$env:LOCALAPPDATA\hermes\skills\souls-engine"
$syncSkillsScript = Join-Path $SourceDir "tools\sync_skills.ps1"
if ((Test-Path $syncSkillsScript) -and (Test-Path $workspaceSkillsDir)) {
    & $syncSkillsScript -SourceBase $workspaceSkillsDir -DestBase $hermesSkillsDir
}

# Provisionamento opcional automatico do modelo Whisper CPU PT-BR (0 MB VRAM)
$whisperTargetDir = Join-Path $soulsDataDir "models\audio\faster-whisper-base"
$whisperModelBin = Join-Path $whisperTargetDir "model.bin"
if (-not (Test-Path $whisperModelBin)) {
    $hermesPyCandidates = Get-ChildItem "$env:LOCALAPPDATA\hermes\installs\*\environments\*\venv\Scripts\python.exe" -ErrorAction SilentlyContinue
    if ($hermesPyCandidates) {
        $hermesPy = $hermesPyCandidates[0].FullName
        New-Item -ItemType Directory -Path $whisperTargetDir -Force | Out-Null
        Write-Host "  -> Baixando pesos locais Whisper Base PT-BR (0 MB VRAM) em $whisperTargetDir..." -ForegroundColor Cyan
        try {
            & $hermesPy -c "import sys; from huggingface_hub import snapshot_download; snapshot_download(repo_id='Systran/faster-whisper-base', local_dir=sys.argv[1])" $whisperTargetDir
            if ($LASTEXITCODE -eq 0 -and (Test-Path $whisperModelBin)) {
                Write-Host "  [OK] Modelo Whisper Base (CPU int8) pronto em $whisperTargetDir." -ForegroundColor Green
            } else {
                Write-Warning "Download automatico do Whisper nao concluido agora (voce pode clicar em 'Baixar & Ativar Voz Local' depois no Dashboard)."
            }
        } catch {
            Write-Warning "Aviso ao baixar Whisper Base: $_ (pode ativar depois via Cockpit)."
        }
    }
}

if ($CleanDebugCache) {
    $cleanScript = Join-Path $SourceDir "tools\clean_build_cache.ps1"
    if (Test-Path $cleanScript) {
        Write-Host "`n[Faxina] Limpando cache de build debug em $SourceDir..." -ForegroundColor Cyan
        & $cleanScript -SourceDir $SourceDir
    }
}

Write-Host "`n==========================================================" -ForegroundColor Green
Write-Host " INSTALACAO CONCLUIDA COM SUCESSO!                        " -ForegroundColor Green
Write-Host "==========================================================" -ForegroundColor Green
Write-Host "Executavel Principal: $installedEngineExe" -ForegroundColor Cyan
Write-Host "Para Iniciar: De 2 cliques no atalho 'Souls Engine' no Desktop ou Menu Iniciar." -ForegroundColor Yellow
Write-Host "Dashboard REST: http://127.0.0.1:9123/dashboard" -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Green
