# Teste de fumaça da tela (Painel.ps1) — sem abrir janela nenhuma.
# Confere o que já quebrou o painel duas vezes no PC do Marcio:
# sintaxe, chaves de cor que não existem e arquivo sem BOM.
# Uso: Invoke-Pester -Path tests -Output Detailed  /  .\Testar.ps1

BeforeAll {
    $root = Split-Path $PSScriptRoot -Parent
    $painel = Join-Path $root 'Painel.ps1'
    $modulo = Join-Path $root 'Sensors.psm1'
    $csharp = Join-Path $root 'Sensors.cs'
}

Describe 'Arquivos obrigatórios' {
    It 'Painel.ps1 existe' { Test-Path $painel | Should -Be $true }
    It 'Sensors.psm1 existe' { Test-Path $modulo | Should -Be $true }
    It 'Sensors.cs existe' { Test-Path $csharp | Should -Be $true }
    It 'config.json existe' { Test-Path (Join-Path $root 'config.json') | Should -Be $true }
    It 'AbrirPainel.vbs existe' { Test-Path (Join-Path $root 'AbrirPainel.vbs') | Should -Be $true }
    It 'PUBLICAR.md existe' { Test-Path (Join-Path $root 'PUBLICAR.md') | Should -Be $true }
    It 'profiles.json existe' { Test-Path (Join-Path $root 'profiles.json') | Should -Be $true }
    It 'VERSION é 0.3.0' {
        (Get-Content (Join-Path $root 'VERSION') -Raw).Trim() | Should -Be '0.3.0'
    }
    It 'Não há EXE no projeto' {
        (Get-ChildItem $root -Recurse -Filter '*.exe').Count | Should -Be 0
    }
}

Describe 'Sintaxe do PowerShell' {
    It 'Painel.ps1 não tem erro de sintaxe' {
        $errs = $null; $toks = $null
        [System.Management.Automation.Language.Parser]::ParseFile($painel, [ref]$toks, [ref]$errs) | Out-Null
        $errs.Count | Should -Be 0
    }
    It 'Sensors.psm1 não tem erro de sintaxe' {
        $errs = $null; $toks = $null
        [System.Management.Automation.Language.Parser]::ParseFile($modulo, [ref]$toks, [ref]$errs) | Out-Null
        $errs.Count | Should -Be 0
    }
}

Describe 'BOM UTF-8 (o bug dos acentos)' {
    It 'Painel.ps1 começa com BOM UTF-8' {
        $bytes = [System.IO.File]::ReadAllBytes($painel)
        ($bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF) | Should -Be $true
    }
    It 'Sensors.psm1 começa com BOM UTF-8' {
        $bytes = [System.IO.File]::ReadAllBytes($modulo)
        ($bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF) | Should -Be $true
    }
    It 'Sensors.cs começa com BOM UTF-8' {
        $bytes = [System.IO.File]::ReadAllBytes($csharp)
        ($bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF) | Should -Be $true
    }
    It 'Testar.ps1 começa com BOM UTF-8' {
        $bytes = [System.IO.File]::ReadAllBytes((Join-Path $root 'Testar.ps1'))
        ($bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF) | Should -Be $true
    }
}

Describe 'Paleta de cores' {
    It 'Nunca usa $palette.Text (a chave certa é $palette.Texto)' {
        $texto = Get-Content -LiteralPath $painel -Raw -Encoding UTF8
        $texto | Should -Not -Match '\$palette\.Text\b'
    }
    It 'Toda chave $palette.* usada existe na paleta' {
        $texto = Get-Content -LiteralPath $painel -Raw -Encoding UTF8
        $definidas = @('Fundo', 'Cartao', 'Borda', 'Texto', 'Fraco', 'Ok', 'Aviso', 'Critico', 'Cpu', 'Gpu', 'Ram', 'Fps')
        $usadas = [regex]::Matches($texto, '\$palette\.([A-Za-z]+)') | ForEach-Object { $_.Groups[1].Value } | Select-Object -Unique
        foreach ($chave in $usadas) {
            $definidas | Should -Contain $chave
        }
    }
    It 'Não há catch {} vazio' {
        $texto = Get-Content -LiteralPath $painel -Raw -Encoding UTF8
        $texto | Should -Not -Match 'catch\s*\{\s*\}'
        $textoModulo = Get-Content -LiteralPath $modulo -Raw -Encoding UTF8
        $textoModulo | Should -Not -Match 'catch\s*\{\s*\}'
    }
    It 'Não há nome de hardware fixo no Painel' {
        $texto = Get-Content -LiteralPath $painel -Raw -Encoding UTF8
        $texto | Should -Not -Match '5600X|7800'
    }
    It 'Não há nome de hardware fixo no módulo' {
        $texto = Get-Content -LiteralPath $modulo -Raw -Encoding UTF8
        $texto | Should -Not -Match '5600X|7800'
    }
    It 'O módulo compila o Sensors.cs, não tem C# embutido' {
        $texto = Get-Content -LiteralPath $modulo -Raw -Encoding UTF8
        $texto | Should -Match 'Add-Type -Path'
        $texto | Should -Not -Match 'Add-Type -TypeDefinition'
    }
}
