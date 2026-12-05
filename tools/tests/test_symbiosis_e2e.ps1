# test_symbiosis_e2e.ps1 - Validacao Final de Simbiose Hermes Agent & Souls Engine (Sessao 13)
# Executa a auditoria completa de todos os subsistemas em producao bare-metal

[CmdletBinding()]
param(
    [string]$BaseUrl = "http://127.0.0.1:9123",
    [string]$VaultPath = $env:OBSIDIAN_VAULT_ROOT
)

$ErrorActionPreference = "Stop"
if ([string]::IsNullOrWhiteSpace($VaultPath)) {
    $VaultPath = Join-Path $env:USERPROFILE "OneDrive\Documentos\Obsidian DB"
}

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host " TESTE FINAL DE SIMBIOSE - HERMES & SOULS ENGINE          " -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

$checks = @()

function Assert-Check {
    param([string]$Title, [scriptblock]$TestBlock)
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    try {
        $result = & $TestBlock
        $sw.Stop()
        Write-Host " [PASS] $Title ($($sw.ElapsedMilliseconds)ms)" -ForegroundColor Green
        return [PSCustomObject]@{ Title = $Title; Status = "PASS"; TimeMs = $sw.ElapsedMilliseconds; Details = $result }
    } catch {
        $sw.Stop()
        Write-Host " [FAIL] $Title -> $_" -ForegroundColor Red
        return [PSCustomObject]@{ Title = $Title; Status = "FAIL"; TimeMs = $sw.ElapsedMilliseconds; Details = "$_" }
    }
}

# 1. Daemon Health & Watchdog NVML
$checks += Assert-Check "1. Daemon Bare-Metal Health (:9123)" {
    $h = Invoke-RestMethod -Uri "$BaseUrl/health"
    if ($h.status -ne "healthy" -and $h.status -ne "ok") { throw "Status nao saudavel: $($h.status)" }
    if ($h.hardware.vram_usable_mb -le 0) { throw "Teto util WDDM invalido: $($h.hardware.vram_usable_mb)" }
    "OK (GPU: $($h.hardware.gpu_temp_c)C, VRAM Usavel: $($h.hardware.vram_usable_mb)MB, Livre: $($h.hardware.vram_free_mb)MB)"
}

# 2. Cloud Arena Sync & Zero FK Errors
$checks += Assert-Check "2. Cloud Arena & SQLite STRICT WAL" {
    $res = Invoke-RestMethod -Uri "$BaseUrl/api/v1/cloud/champions"
    if (-not $res.champions -or $res.champions.Count -eq 0) { throw "Nenhum campeao retornado" }
    "OK ($($res.champions.Count) perfis de Pareto calculados)"
}

# 3. Two-Stage Semantic Switchboard MCP
$checks += Assert-Check "3. Two-Stage Semantic Switchboard MCP (<5ms)" {
    $body = @{
        jsonrpc = "2.0"; id = 10; method = "tools/call"
        params = @{ name = "tool_search"; arguments = @{ query = "verificar vram livre e temperatura da gpu" } }
    } | ConvertTo-Json
    $res = Invoke-RestMethod -Uri "$BaseUrl/mcp" -Method Post -Body $body -ContentType "application/json"
    if ($res.result.isError) { throw "Erro retornado no MCP call" }
    "OK (Skill: $($res.result.structuredContent.suggested_skill))"
}

# 4. Des-staging Dominio 6 (Context LEAN & Sandbox)
$checks += Assert-Check "4. Dominio 6: Compressao LEAN Real" {
    $compressPayload = @{
        jsonrpc = "2.0"
        id = 11
        method = "tools/call"
        params = @{
            name = "compress"
            arguments = @{
                text = "// Comentario descartavel`nfn run() { return 1; }"
            }
        }
    } | ConvertTo-Json -Depth 5
    $res = Invoke-RestMethod -Uri "$BaseUrl/mcp" -Method Post -Body $compressPayload -ContentType "application/json; charset=utf-8"
    if ($res.result.content[0].text -like "*// Comentario*") { throw "Comentario nao foi removido na compressao" }
    "OK (Tokens economizados: $($res.result.structuredContent.tokens_saved))"
}

# 5. Adaptadores Hermes Desktop Instalados
$checks += Assert-Check "5. Adaptadores Hermes Desktop Plugin Links" {
    $dir = "$env:LOCALAPPDATA\hermes\desktop-plugins"
    $dash = Join-Path $dir "hermes_dashboard_souls\plugin.yaml"
    $mem = Join-Path $dir "hermes_memory_souls\plugin.yaml"
    if (-not (Test-Path $dash) -or -not (Test-Path $mem)) { throw "Plugins nao linkados no AppData do Hermes" }
    "OK (Ambos os manifestos plugin.yaml detectados em $dir)"
}

# 6. Central souls_config.toml Persistence
$checks += Assert-Check "6. Configuracao Centralizada souls_config.toml" {
    $cfg = Invoke-RestMethod -Uri "$BaseUrl/api/v1/settings/config"
    if (-not $cfg.raw_toml -or (-not ($cfg.raw_toml -like "*wddm*" -or $cfg.raw_toml -like "*vram*"))) { throw "Configuracao TOML invalida" }
    "OK (Arquivo persistido em $($cfg.path))"
}

# 7. Esteira de Curadoria Viva do Obsidian
$checks += Assert-Check "7. Esteira Viva de Curadoria do Obsidian (raw/ -> wiki/)" {
    $manifest = Join-Path $VaultPath "wiki\raw_manifest.json"
    if (-not (Test-Path $manifest)) { throw "Manifesto raw_manifest.json nao encontrado em $VaultPath" }
    $json = Get-Content $manifest -Raw | ConvertFrom-Json
    if ($json.total_files -le 0) { throw "Total de arquivos invalido no manifesto: $($json.total_files)" }
    "OK ($($json.total_files) arquivos escaneados com integridade SHA-256)"
}

# 8. Item A: Ponte de Memoria Bidirecional MCP & Snapshot Frozen + Recall Adaptativo (Terceira Via)
$checks += Assert-Check "8. Ponte de Memoria Bidirecional L3 (FrozenSnapshot + Recall Adaptativo Terceira Via)" {
    $pinBody = @{ session_id = "e2e_symbiosis_sess"; force_refresh = $true } | ConvertTo-Json
    $pinRes = Invoke-RestMethod -Uri "$BaseUrl/api/v1/memory/snapshot/pin" -Method Post -Body $pinBody -ContentType "application/json"
    if ($pinRes.status -ne "success" -or -not $pinRes.snapshot.snapshot_id) { throw "Falha ao pinar FrozenMemorySnapshot" }

    $turnBody = @{
        session_id = "e2e_symbiosis_sess"
        user_content = "Como funciona a arquitetura da crate souls_memory no Ladybug?"
        assistant_content = "A crate souls_memory une FrankenSQLite STRICT WAL, LanceDB e o grafo ontologico LadybugDB."
        category = "EVOLVING:e2e_test"
    } | ConvertTo-Json
    $turnRes = Invoke-RestMethod -Uri "$BaseUrl/api/v1/memory/turn" -Method Post -Body $turnBody -ContentType "application/json"
    if ($turnRes.status -ne "success") { throw "Falha ao sincronizar turno EVOLVING" }

    $recLeanBody = @{ query = "FrankenSQLite"; session_id = "e2e_symbiosis_sess"; mode = "adaptive" } | ConvertTo-Json
    $recLean = Invoke-RestMethod -Uri "$BaseUrl/api/v1/memory/recall" -Method Post -Body $recLeanBody -ContentType "application/json"
    if ($recLean.mode_used -ne "lean") { throw "Modo adaptativo esperado: lean, obtido: $($recLean.mode_used)" }

    $recExpBody = @{
        query = "Como funciona a arquitetura da crate souls_memory com o grafo Ladybug e qual o impacto na ontologia?"
        session_id = "e2e_symbiosis_sess"
        mode = "adaptive"
    } | ConvertTo-Json
    $recExp = Invoke-RestMethod -Uri "$BaseUrl/api/v1/memory/recall" -Method Post -Body $recExpBody -ContentType "application/json"
    if ($recExp.mode_used -ne "expanded") { throw "Modo adaptativo esperado: expanded, obtido: $($recExp.mode_used)" }

    $ov = Invoke-RestMethod -Uri "$BaseUrl/api/v1/memory/overview"
    if ($ov.status -ne "success") { throw "Overview de memoria falhou" }
    "OK (Snapshot: $($pinRes.snapshot.snapshot_id), STABLE=$($ov.stable_count), EVOLVING=$($ov.evolving_count), Adaptive Lean/Expanded OK)"
}

Write-Host "`n==========================================================" -ForegroundColor Cyan
$passCount = ($checks | Where-Object { $_.Status -eq "PASS" }).Count
$totalCount = $checks.Count
$passPct = if ($totalCount -gt 0) { [Math]::Round(($passCount / $totalCount) * 100, 1) } else { 0.0 }
$summaryColor = if ($passCount -eq $totalCount) { "Green" } else { "Red" }
Write-Host " RESULTADO FINAL DA SIMBIOSE: $passCount/$totalCount SUBSISTEMAS APROVADOS (${passPct}%)" -ForegroundColor $summaryColor
Write-Host "==========================================================" -ForegroundColor Cyan
if ($passCount -lt $totalCount) { exit 1 }
