# Testar.ps1 - roda os testes do Sensor Panel sem abrir a tela.
# 1) Parser do PowerShell em Painel.ps1, Sensors.psm1 e Testar.ps1.
# 2) Teste de fumaça (BOM, paleta, arquivos, catch vazio, nome fixo).
# 3) Testes Pester em tests/, se o Pester estiver instalado.
#    Se não estiver: avisa e pula os testes Pester (o resto roda).
# 4) PSScriptAnalyzer, se estiver instalado (só avisa, não reprova).
# Uso: powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Testar.ps1

$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot
if (-not $root) { $root = Split-Path -Parent $MyInvocation.MyCommand.Path }
$falhas = 0

function Test-Parser {
    param([string]$Path)
    $errs = $null; $toks = $null
    [System.Management.Automation.Language.Parser]::ParseFile($Path, [ref]$toks, [ref]$errs) | Out-Null
    if ($errs.Count -eq 0) {
        Write-Host ("OK  Parser: {0}" -f (Split-Path $Path -Leaf)) -ForegroundColor Green
    } else {
        $script:falhas++
        Write-Host ("FALHOU  Parser: {0}" -f $Path) -ForegroundColor Red
        $errs | ForEach-Object { Write-Host ("  " + $_.Message) -ForegroundColor Red }
    }
}

function Test-Fumaca {
    $painel = Join-Path $root 'Painel.ps1'
    $modulo = Join-Path $root 'Sensors.psm1'
    $csharp = Join-Path $root 'Sensors.cs'
    $ok = $true
    foreach ($arquivo in @($painel, $modulo, $csharp)) {
        $bytes = [System.IO.File]::ReadAllBytes($arquivo)
        if (-not ($bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF)) {
            $ok = $false; $script:falhas++
            Write-Host ("FALHOU  Sem BOM UTF-8: {0}" -f $arquivo) -ForegroundColor Red
        }
    }
    $texto = Get-Content -LiteralPath $painel -Raw -Encoding UTF8
    if ($texto -match '\$palette\.Text\b') {
        $ok = $false; $script:falhas++
        Write-Host 'FALHOU  Painel usa $palette.Text (a chave certa é $palette.Texto)' -ForegroundColor Red
    }
    $definidas = @('Fundo', 'Cartao', 'Borda', 'Texto', 'Fraco', 'Ok', 'Aviso', 'Critico', 'Cpu', 'Gpu', 'Ram', 'Fps')
    $usadas = [regex]::Matches($texto, '\$palette\.([A-Za-z]+)') | ForEach-Object { $_.Groups[1].Value } | Select-Object -Unique
    foreach ($chave in $usadas) {
        if ($definidas -notcontains $chave) {
            $ok = $false; $script:falhas++
            Write-Host ("FALHOU  Chave de paleta que não existe: {0}" -f $chave) -ForegroundColor Red
        }
    }
    foreach ($arquivo in @($painel, $modulo)) {
        $conteudo = Get-Content -LiteralPath $arquivo -Raw -Encoding UTF8
        if ($conteudo -match 'catch\s*\{\s*\}') {
            $ok = $false; $script:falhas++
            Write-Host ("FALHOU  catch vazio em: {0}" -f $arquivo) -ForegroundColor Red
        }
        if ($conteudo -match '5600X|7800') {
            $ok = $false; $script:falhas++
            Write-Host ("FALHOU  Nome de hardware fixo em: {0}" -f $arquivo) -ForegroundColor Red
        }
    }
    foreach ($obrigatorio in @('Painel.ps1', 'Sensors.psm1', 'Sensors.cs', 'config.json', 'AbrirPainel.vbs', 'PUBLICAR.md', 'profiles.json')) {
        if (-not (Test-Path (Join-Path $root $obrigatorio))) {
            $ok = $false; $script:falhas++
            Write-Host ("FALHOU  Falta o arquivo: {0}" -f $obrigatorio) -ForegroundColor Red
        }
    }
    if ((Get-ChildItem $root -Recurse -Filter '*.exe').Count -gt 0) {
        $ok = $false; $script:falhas++
        Write-Host 'FALHOU  Há arquivo .exe no projeto (não pode haver).' -ForegroundColor Red
    }
    if ($ok) { Write-Host 'OK  Fumaça: BOM, paleta, arquivos e catch vazio' -ForegroundColor Green }
}

Write-Host '=== Sensor Panel - testes ===' -ForegroundColor Cyan
Test-Parser (Join-Path $root 'Painel.ps1')
Test-Parser (Join-Path $root 'Sensors.psm1')
Test-Parser (Join-Path $root 'Testar.ps1')
Test-Fumaca

$pester = Get-Module -ListAvailable Pester
$testsPath = Join-Path $root 'tests'
if ($pester -and (Test-Path $testsPath)) {
    Write-Host '--- Pester ---' -ForegroundColor Cyan
    try {
        Import-Module Pester -ErrorAction Stop
        # Pester 4 (Windows PowerShell 5.1) nao tem o parametro -Output;
        # Pester 5+ tem. Sem isso o teste falhava no PC, mas passava no Linux.
        $versaoPester = (Get-Module Pester).Version.Major
        if ($versaoPester -ge 5) {
            $resultado = Invoke-Pester -Path (Join-Path $root 'tests') -Output Detailed -PassThru -ErrorAction Stop
        } else {
            $resultado = Invoke-Pester -Path (Join-Path $root 'tests') -PassThru -ErrorAction Stop
        }
        if ($resultado.FailedCount -gt 0) { $falhas += $resultado.FailedCount }
    } catch {
        $falhas++
        Write-Host ('FALHOU  Pester: ' + $_.Exception.Message) -ForegroundColor Red
    }
} elseif ($pester) {
    Write-Host 'AVISO  Pasta tests não encontrada: testes Pester pulados.' -ForegroundColor Yellow
} else {
    Write-Host 'AVISO  Pester não instalado: testes Pester pulados. Para instalar: Install-Module Pester -Force -Scope CurrentUser' -ForegroundColor Yellow
}

$analyzer = Get-Module -ListAvailable PSScriptAnalyzer
if ($analyzer) {
    Write-Host '--- PSScriptAnalyzer ---' -ForegroundColor Cyan
    try {
        Import-Module PSScriptAnalyzer -ErrorAction Stop
        $regras = Join-Path $root 'PSScriptAnalyzerSettings.psd1'
        $achados = @()
        if (Test-Path $regras) {
            $achados = Invoke-ScriptAnalyzer -Path (Join-Path $root 'Painel.ps1') -Settings $regras -ErrorAction Stop
            $achados += Invoke-ScriptAnalyzer -Path (Join-Path $root 'Sensors.psm1') -Settings $regras -ErrorAction Stop
        } else {
            $achados = Invoke-ScriptAnalyzer -Path $root -Recurse -ErrorAction Stop
        }
        if ($achados.Count -eq 0) {
            Write-Host 'OK  PSScriptAnalyzer: nada a corrigir' -ForegroundColor Green
        } else {
            Write-Host ("AVISO  PSScriptAnalyzer: {0} achado(s) (só aviso, não reprova)" -f $achados.Count) -ForegroundColor Yellow
            $achados | ForEach-Object { Write-Host ("  {0}: {1} (linha {2})" -f $_.ScriptName, $_.Message, $_.Line) }
        }
    } catch {
        Write-Host ('AVISO  PSScriptAnalyzer falhou: ' + $_.Exception.Message) -ForegroundColor Yellow
    }
} else {
    Write-Host 'AVISO  PSScriptAnalyzer não instalado: análise estática pulada.' -ForegroundColor Yellow
}

Write-Host '=== Resultado ===' -ForegroundColor Cyan
if ($falhas -eq 0) {
    Write-Host 'Tudo certo.' -ForegroundColor Green
    exit 0
} else {
    Write-Host ("{0} falha(s). Corrija antes de usar o painel." -f $falhas) -ForegroundColor Red
    exit 1
}
