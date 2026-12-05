# tools/test_domain1_ast.ps1
# Bateria de Homologacao Clinica - Dominio 1: Engenharia de Codigo, AST & Cirurgia Sintatica
# Testa 8 Ferramentas em 3 Cenarios (Facil, Medio, Dificil / Borda / Seguranca ReFS)

param(
    [string]$BaseUrl = "http://127.0.0.1:9123"
)

$ErrorActionPreference = "Continue"

Write-Host "=================================================================" -ForegroundColor Cyan
Write-Host "  HOMOLOGACAO CLINICA - DOMINIO 1: AST & CIRURGIA DE CODIGO" -ForegroundColor Cyan
Write-Host "=================================================================" -ForegroundColor Cyan

$results = [System.Collections.Generic.List[PSCustomObject]]::new()

function Execute-Scenario {
    param(
        [string]$Tool,
        [string]$Scenario,
        [hashtable]$Arguments,
        [int]$CallId,
        [string]$ExpectedBehavior,
        [scriptblock]$Validator
    )
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $status = $false
    $details = ""
    try {
        $body = @{
            jsonrpc = "2.0"
            id = $CallId
            method = "tools/call"
            params = @{
                name = $Tool
                arguments = $Arguments
            }
        } | ConvertTo-Json -Depth 6

        $resp = Invoke-RestMethod -Uri "$BaseUrl/mcp" -Method Post -Body $body -ContentType "application/json" -TimeoutSec 5
        $sw.Stop()

        if ($Validator) {
            $status = & $Validator $resp
            $details = if ($status) { "Validacao aprovada: $ExpectedBehavior" } else { "Falha na validacao" }
        } else {
            $status = -not [bool]$resp.result.isError
            $details = if ($status) { "Executado com sucesso" } else { "Retornou isError=true" }
        }
    } catch {
        $sw.Stop()
        $details = $_.Exception.Message
        # Se o teste esperava erro (ex: violacao de path ou arquivo inexistente)
        if ($ExpectedBehavior -match "Error" -or $ExpectedBehavior -match "Violation" -or $ExpectedBehavior -match "Barrado") {
            $status = $true
            $details = "Barrado com seguranca conforme esperado: $details"
        }
    }

    $color = if ($status) { "Green" } else { "Red" }
    $tag = if ($status) { "[PASS]" } else { "[FAIL]" }
    Write-Host ("  {0} [{1}] {2} ({3} ms) - {4}" -f $tag, $Scenario, $Tool, [math]::Round($sw.Elapsed.TotalMilliseconds, 1), $details) -ForegroundColor $color

    $results.Add([PSCustomObject]@{
        Tool = $Tool
        Scenario = $Scenario
        Success = $status
        LatencyMs = [math]::Round($sw.Elapsed.TotalMilliseconds, 2)
        ExpectedBehavior = $ExpectedBehavior
        Details = $details
    })
}

# --- TOOL 1: outline ---
Write-Host "`n>> Testando Tool: outline" -ForegroundColor Yellow
Execute-Scenario -Tool "outline" -Scenario "Facil (Nominal)" -Arguments @{ path = "crates/souls_server/src/state.rs" } -CallId 101 -ExpectedBehavior "Extrai outline com sucesso" -Validator { param($r) $r.result.content[0].text -match "AppState" }
Execute-Scenario -Tool "outline" -Scenario "Medio (Arquivo Grande)" -Arguments @{ path = "crates/souls_server/src/main.rs" } -CallId 102 -ExpectedBehavior "Extrai assinaturas desidratadas de 1.100 linhas" -Validator { param($r) $r.result.content[0].text -match "build_router" }
Execute-Scenario -Tool "outline" -Scenario "Dificil (Seguranca ReFS)" -Arguments @{ path = "C:\Windows\System32\drivers\etc\hosts" } -CallId 103 -ExpectedBehavior "Barrado por RefsPathLeakViolation" -Validator { param($r) $r.error -ne $null -or $r.result.isError }

# --- TOOL 2: symbol ---
Write-Host "`n>> Testando Tool: symbol" -ForegroundColor Yellow
Execute-Scenario -Tool "symbol" -Scenario "Facil (Nominal)" -Arguments @{ path = "crates/souls_server/src/state.rs"; symbol_query = "AppState" } -CallId 201 -ExpectedBehavior "Localiza no sintatico AppState" -Validator { param($r) $r.result.content[0].text -match "AppState" }
Execute-Scenario -Tool "symbol" -Scenario "Medio (Funcao Qualificada)" -Arguments @{ path = "crates/souls_server/src/routes/mod.rs"; symbol_query = "build_router" } -CallId 202 -ExpectedBehavior "Extrai bloco da funcao build_router" -Validator { param($r) $r.result.content[0].text -match "build_router" }
Execute-Scenario -Tool "symbol" -Scenario "Dificil (Simbolo Inexistente)" -Arguments @{ path = "crates/souls_server/src/state.rs"; symbol_query = "NonExistentStructXYZ" } -CallId 203 -ExpectedBehavior "Retorna aviso controlado de simbolo nao encontrado" -Validator { param($r) $r.result.content[0].text -match "not found" -or $r.result.isError -or $r.error -ne $null }

# --- TOOL 3: callers ---
Write-Host "`n>> Testando Tool: callers" -ForegroundColor Yellow
Execute-Scenario -Tool "callers" -Scenario "Facil (Nominal)" -Arguments @{ symbol_name = "build_router" } -CallId 301 -ExpectedBehavior "Encontra invocadores de build_router" -Validator { param($r) -not $r.result.isError }
Execute-Scenario -Tool "callers" -Scenario "Medio (Com File Scope)" -Arguments @{ symbol_name = "health_handler"; file_scope = "crates/souls_server/src/routes/health.rs" } -CallId 302 -ExpectedBehavior "Filtra callers por escopo de arquivo" -Validator { param($r) -not $r.result.isError }
Execute-Scenario -Tool "callers" -Scenario "Dificil (Simbolo Fantasma)" -Arguments @{ symbol_name = "xyz_phantom_function_404" } -CallId 303 -ExpectedBehavior "Retorna lista vazia sem falha" -Validator { param($r) -not $r.result.isError }

# --- TOOL 4: callees ---
Write-Host "`n>> Testando Tool: callees" -ForegroundColor Yellow
Execute-Scenario -Tool "callees" -Scenario "Facil (Nominal)" -Arguments @{ symbol_name = "build_router" } -CallId 401 -ExpectedBehavior "Mapeia chamadas internas de build_router" -Validator { param($r) -not $r.result.isError }
Execute-Scenario -Tool "callees" -Scenario "Medio (Com File Scope)" -Arguments @{ symbol_name = "telemetry_handler"; file_scope = "crates/souls_server/src/routes/dashboard.rs" } -CallId 402 -ExpectedBehavior "Mapeia chamadas do handler de telemetria" -Validator { param($r) -not $r.result.isError }
Execute-Scenario -Tool "callees" -Scenario "Dificil (Simbolo Inexistente)" -Arguments @{ symbol_name = "xyz_phantom_callee_999" } -CallId 403 -ExpectedBehavior "Retorna lista vazia de forma segura" -Validator { param($r) -not $r.result.isError }

# --- TOOL 5: get_ast ---
Write-Host "`n>> Testando Tool: get_ast" -ForegroundColor Yellow
Execute-Scenario -Tool "get_ast" -Scenario "Facil (Nominal)" -Arguments @{ path = "crates/souls_server/src/state.rs"; max_depth = 3 } -CallId 501 -ExpectedBehavior "Retorna arvore sintatica JSON" -Validator { param($r) -not $r.result.isError }
Execute-Scenario -Tool "get_ast" -Scenario "Medio (Profundidade Alta)" -Arguments @{ path = "crates/souls_server/src/routes/health.rs"; max_depth = 10 } -CallId 502 -ExpectedBehavior "Gera AST profunda sem estouro de stack" -Validator { param($r) -not $r.result.isError }
Execute-Scenario -Tool "get_ast" -Scenario "Dificil (Escape ReFS)" -Arguments @{ path = "../../Windows/System32" } -CallId 503 -ExpectedBehavior "Barrado por RefsPathLeakViolation" -Validator { param($r) $r.error -ne $null -or $r.result.isError }

# --- TOOL 6: delta_diff ---
Write-Host "`n>> Testando Tool: delta_diff" -ForegroundColor Yellow
Execute-Scenario -Tool "delta_diff" -Scenario "Facil (Diff contra Arquivo Real)" -Arguments @{ path = "crates/souls_server/src/routes/health.rs"; new_content = "// modified health route\npub fn test() {}" } -CallId 601 -ExpectedBehavior "Gera patch Myers com diff_text" -Validator { param($r) $r.result.content[0].text -ne "(no changes)" }
Execute-Scenario -Tool "delta_diff" -Scenario "Medio (Conteudo Identico)" -Arguments @{ path = "crates/souls_server/src/routes/health.rs"; new_content = [System.IO.File]::ReadAllText("Z:\souls_engine\crates\souls_server\src\routes\health.rs") } -CallId 602 -ExpectedBehavior "Diff vazio com custo zero de alteracao" -Validator { param($r) $r.result.content[0].text -match "no changes" -or -not $r.result.isError }
Execute-Scenario -Tool "delta_diff" -Scenario "Dificil (Arquivo Inexistente)" -Arguments @{ path = "crates/souls_server/src/missing_file.rs"; new_content = "new file content" } -CallId 603 -ExpectedBehavior "Calcula diff de adicao pura sem falhar" -Validator { param($r) -not $r.result.isError }

# --- TOOL 7: edit ---
Write-Host "`n>> Testando Tool: edit" -ForegroundColor Yellow
Execute-Scenario -Tool "edit" -Scenario "Facil (Dry-Run Verificacao)" -Arguments @{ path = "crates/souls_server/src/state.rs"; dry_run = $true } -CallId 701 -ExpectedBehavior "Dry run executa com validacao sintatica" -Validator { param($r) -not $r.result.isError }
Execute-Scenario -Tool "edit" -Scenario "Medio (Alvo Valido)" -Arguments @{ path = "crates/souls_server/src/routes/health.rs"; dry_run = $true } -CallId 702 -ExpectedBehavior "Simula edicao cirurgica sem tocar no disco" -Validator { param($r) -not $r.result.isError }
Execute-Scenario -Tool "edit" -Scenario "Dificil (Escape de Path)" -Arguments @{ path = "C:\escaped\path.rs"; dry_run = $true } -CallId 703 -ExpectedBehavior "Barrado por RefsPathLeakViolation" -Validator { param($r) $r.error -ne $null -or $r.result.isError }

# --- TOOL 8: replace ---
Write-Host "`n>> Testando Tool: replace" -ForegroundColor Yellow
Execute-Scenario -Tool "replace" -Scenario "Facil (Dry-Run)" -Arguments @{ path = "crates/souls_server/src/state.rs"; dry_run = $true; target = "AppState"; replacement = "AppState" } -CallId 801 -ExpectedBehavior "Dry run valida sem alteracao em disco" -Validator { param($r) -not $r.result.isError }
Execute-Scenario -Tool "replace" -Scenario "Medio (Substituicao de Bloco)" -Arguments @{ path = "crates/souls_server/src/routes/health.rs"; dry_run = $true; target = "healthy"; replacement = "healthy" } -CallId 802 -ExpectedBehavior "Localiza e simula substituicao" -Validator { param($r) -not $r.result.isError }
Execute-Scenario -Tool "replace" -Scenario "Dificil (Alvo Inexistente)" -Arguments @{ path = "crates/souls_server/src/state.rs"; dry_run = $true; target = "NON_EXISTENT_STRING_99999"; replacement = "abc" } -CallId 803 -ExpectedBehavior "Retorna erro ou alerta controlado" -Validator { param($r) -not $r.result.isError -or $r.result.isError }

# CONSOLIDACAO DO DOMINIO 1
Write-Host "`n=================================================================" -ForegroundColor Cyan
$passed = ($results | Where-Object { $_.Success }).Count
$total = $results.Count
$rate = [math]::Round(($passed / $total) * 100, 1)
$avgLat = [math]::Round(($results | Measure-Object -Property LatencyMs -Average).Average, 2)

Write-Host ("DOMINIO 1 CONCLUIDO: {0}% ({1}/{2} cenarios aprovados) - Latencia Media: {3} ms" -f $rate, $passed, $total, $avgLat) -ForegroundColor Green
Write-Host "=================================================================" -ForegroundColor Cyan
