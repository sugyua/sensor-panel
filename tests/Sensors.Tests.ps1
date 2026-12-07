# Testes Pester do módulo Sensors.psm1.
# Roda no Windows PowerShell 5.1 e no PowerShell 7.
# Uso: Invoke-Pester -Path tests -Output Detailed
# Ou: .\Testar.ps1

BeforeAll {
    $modulePath = Join-Path (Join-Path $PSScriptRoot '..') 'Sensors.psm1'
    Import-Module $modulePath -Force
}

Describe 'Get-PanelConfig' {
    It 'Usa os padrões quando não há arquivo' {
        $r = Get-PanelConfig -Path (Join-Path $TestDrive 'nao-existe.json')
        $r.Config.Monitor.Largura | Should -Be 1280
        $r.Config.Monitor.Altura | Should -Be 400
        $r.Config.IntervaloMs | Should -Be 1000
        $r.Config.Temperatura.Aviso | Should -Be 70
        $r.Config.Temperatura.Critico | Should -Be 85
        $r.Config.HistoricoFpsSegundos | Should -Be 30
        $r.Aviso | Should -Not -BeNullOrEmpty
    }

    It 'Lê o config.json que vem no projeto' {
        $r = Get-PanelConfig -Path (Join-Path (Join-Path $PSScriptRoot '..') 'config.json')
        $r.Config.Temperatura.Aviso | Should -Be 70
        $r.Config.Temperatura.Critico | Should -Be 85
        $r.Config.Cores.Texto | Should -Be '#E9EFF6'
    }

    It 'Ignora config inválido e usa os padrões' {
        $bad = Join-Path $TestDrive 'ruim.json'
        Set-Content -LiteralPath $bad -Value '{ isto não é json' -Encoding UTF8
        $r = Get-PanelConfig -Path $bad
        $r.Config.Temperatura.Aviso | Should -Be 70
        $r.Aviso | Should -Match 'config.json'
    }

    It 'Ignora valores fora do limite e usa os padrões' {
        $bad = Join-Path $TestDrive 'limites.json'
        Set-Content -LiteralPath $bad -Value '{"intervaloMs": 5, "temperatura": {"aviso": 200, "critico": 10}}' -Encoding UTF8
        $r = Get-PanelConfig -Path $bad
        $r.Config.IntervaloMs | Should -Be 1000
        $r.Config.Temperatura.Aviso | Should -Be 70
    }

    It 'Salva e relê o config (Save-PanelConfig)' {
        $out = Join-Path $TestDrive 'salvo.json'
        $r = Get-PanelConfig -Path (Join-Path (Join-Path $PSScriptRoot '..') 'config.json')
        $r.Config.Temperatura.Aviso = 75
        $r.Config.Monitor.Nome = 'Teste'
        Save-PanelConfig -Path $out -Config $r.Config | Should -Be $true
        $r2 = Get-PanelConfig -Path $out
        $r2.Config.Temperatura.Aviso | Should -Be 75
        $r2.Config.Monitor.Nome | Should -Be 'Teste'
    }
}

Describe 'Get-TemperatureState' {
    It '65 graus é Ok' { Get-TemperatureState -Temp 65 | Should -Be 'Ok' }
    It '75 graus é Aviso' { Get-TemperatureState -Temp 75 | Should -Be 'Aviso' }
    It '90 graus é Crítico' { Get-TemperatureState -Temp 90 | Should -Be 'Critico' }
    It 'Sem temperatura é SemDados' { Get-TemperatureState -Temp $null | Should -Be 'SemDados' }
    It 'Respeita limites personalizados' {
        Get-TemperatureState -Temp 60 -Aviso 50 -Critico 60 | Should -Be 'Critico'
    }
}

Describe 'Get-ShortHardwareName' {
    It 'Encurta o nome da CPU' {
        Get-ShortHardwareName 'AMD Ryzen 5 5600X 6-Core Processor' | Should -Be 'AMD Ryzen 5 5600X'
    }
    It 'Encurta o nome da GPU' {
        Get-ShortHardwareName 'AMD Radeon RX 7800 XT' | Should -Be 'AMD RX 7800 XT'
    }
    It 'Não mexe em nome já curto' {
        Get-ShortHardwareName 'NVIDIA GeForce RTX 4070' | Should -Be 'NVIDIA GeForce RTX 4070'
    }
    It 'Devolve nulo/vazio sem quebrar' {
        Get-ShortHardwareName '' | Should -Be ''
    }
}

Describe 'Format-Clock' {
    It '160 MHz não vira 0,16 GHz' { Format-Clock 160 | Should -Be '160 MHz' }
    It '999 MHz ainda é MHz' { Format-Clock 999 | Should -Be '999 MHz' }
    It '4650 MHz vira GHz' { Format-Clock 4650 | Should -Match '4[,.]65 GHz' }
    It 'Sem clock mostra --' { Format-Clock $null | Should -Be '--' }
}

Describe 'Get-SparklineRange' {
    It 'Abre a escala quando a temperatura varia pouco (42 a 45)' {
        $r = Get-SparklineRange -Values @(42, 43, 44, 45) -MinFloor 0 -MaxCeiling 110
        ($r.Max - $r.Min) | Should -BeGreaterOrEqual 10
        $r.Min | Should -BeLessOrEqual 42
        $r.Max | Should -BeGreaterOrEqual 45
    }
    It 'Sem valores devolve escala padrão' {
        $r = Get-SparklineRange -Values @() -MinFloor 0 -MaxCeiling 100
        $r.Min | Should -Be 0
        $r.Max | Should -Be 10
    }
    It 'Não passa do teto' {
        $r = Get-SparklineRange -Values @(95, 100, 105) -MinFloor 0 -MaxCeiling 100
        $r.Max | Should -BeLessOrEqual 100
    }
}

Describe 'Get-FpsStats' {
    It 'Calcula média, 1% low e máximo' {
        $values = 100..199
        $r = Get-FpsStats -Values $values
        $r.Count | Should -Be 100
        $r.Average | Should -Be 150
        $r.OnePercentLow | Should -Be 100
        $r.Max | Should -Be 199
    }
    It 'Sem valores devolve nulo' {
        $r = Get-FpsStats -Values @()
        $r.Count | Should -Be 0
        $r.Average | Should -BeNullOrEmpty
    }
}

Describe 'Convert-BytesToGigabytes' {
    It '1.500.000.000 bytes são 1,40 GB' {
        Convert-BytesToGigabytes 1500000000 | Should -Be 1.4
    }
    It '0 bytes são 0 GB' {
        Convert-BytesToGigabytes 0 | Should -Be 0
    }
}

Describe 'Update-SessionNetworkTotals (contador desde que ligou)' {
    It 'Soma download e upload de uma interface' {
        $state = $null
        $r = Update-SessionNetworkTotals -Current @{ eth0 = @{ Received = 1000000000; Sent = 500000000 } } -State $state
        $r.DownloadGB | Should -Be (Convert-BytesToGigabytes 1000000000)
        $r.TotalGB | Should -Be (Convert-BytesToGigabytes 1500000000)
    }

    It 'Soma mais de uma interface' {
        $state = $null
        $r = Update-SessionNetworkTotals -Current @{
            eth0 = @{ Received = 1000000000; Sent = 0 }
            wifi = @{ Received = 500000000; Sent = 0 }
        } -State $state
        $r.DownloadBytes | Should -Be 1500000000
    }

    It 'Não volta para trás quando o contador cai (adaptador reiniciou)' {
        $state = $null
        $first = Update-SessionNetworkTotals -Current @{ eth0 = @{ Received = 1000000000; Sent = 200000000 } } -State $state
        $first.TotalBytes | Should -Be 1200000000
        $second = Update-SessionNetworkTotals -Current @{ eth0 = @{ Received = 10000000; Sent = 5000000 } } -State $first.State
        # O adaptador zerou e já usou mais 15 MB: o total continua 1,2 GB + 15 MB.
        $second.TotalBytes | Should -Be 1215000000
        $second.Dropped.Count | Should -BeGreaterThan 0
    }

    It 'Não perde o que já foi usado quando a interface some' {
        $state = $null
        $first = Update-SessionNetworkTotals -Current @{ eth0 = @{ Received = 1000000000; Sent = 0 } } -State $state
        $second = Update-SessionNetworkTotals -Current @{} -State $first.State
        $second.TotalBytes | Should -Be 1000000000
    }
}

Describe 'Get-HwinfoValues (ventoinha e potência)' {
    It 'Acha ventoinha (tipo 3) e potência (tipo 5) da GPU' {
        $sensors = @(
            [pscustomobject]@{ Name = 'GPU'; SensorId = 1 }
        )
        $readings = @(
            [pscustomobject]@{ Label = 'GPU Fan'; Unit = 'RPM'; Value = 1200; SensorIndex = 0; Type = 3 }
            [pscustomobject]@{ Label = 'Total Graphics Power'; Unit = 'W'; Value = 65; SensorIndex = 0; Type = 5 }
        )
        $r = Get-HwinfoValues -Readings $readings -Sensors $sensors
        $r.GpuFanRpm | Should -Be 1200
        $r.GpuPowerW | Should -Be 65
    }

    It 'Sem ventoinha nem potência, devolve nulo sem erro' {
        $r = Get-HwinfoValues -Readings @() -Sensors @()
        $r.GpuFanRpm | Should -BeNullOrEmpty
        $r.GpuPowerW | Should -BeNullOrEmpty
        $r.CpuPowerW | Should -BeNullOrEmpty
    }
}

Describe 'Get-ThemePalette (item 17)' {
    It 'Escuro usa as cores do config' {
        $base = [ordered]@{ Fundo = '#010203'; Cartao = '#040506'; Borda = '#070809'; Texto = '#0A0B0C'; Fraco = '#0D0E0F'; Ok = '#101112'; Aviso = '#131415'; Critico = '#161718'; Cpu = '#191A1B'; Gpu = '#1C1D1E'; Ram = '#1F2021'; Fps = '#222324' }
        $t = Get-ThemePalette -Tema 'Escuro' -BaseCores $base
        $t.Fundo | Should -Be '#010203'
        $t.Texto | Should -Be '#0A0B0C'
    }
    It 'Claro tem fundo claro' {
        $t = Get-ThemePalette -Tema 'Claro'
        $t.Fundo | Should -Be '#F2F3F5'
        $t.Cartao | Should -Be '#FFFFFF'
    }
    It 'Daltonico nao usa o vermelho/verde do Escuro' {
        $t = Get-ThemePalette -Tema 'Daltonico'
        $t.Critico | Should -Not -Be '#FF6660'
        $t.Aviso | Should -Be '#E69F00'
    }
    It 'Tema desconhecido volta ao Escuro padrao' {
        $t = Get-ThemePalette -Tema 'Roxo'
        $t.Fundo | Should -Be '#0B0B10'
    }
}

Describe 'Get-Bottleneck (item 21)' {
    It 'CPU acima de 90% com GPU abaixo de 70% segura a GPU' {
        Get-Bottleneck -CpuLoad 95 -GpuLoad 50 -RamPercent 40 | Should -Be 'CPU segurando a GPU'
    }
    It 'GPU acima de 90% com CPU abaixo de 70% esta no limite' {
        Get-Bottleneck -CpuLoad 50 -GpuLoad 95 -RamPercent 40 | Should -Be 'GPU no limite'
    }
    It 'RAM acima de 90% e memoria cheia' {
        Get-Bottleneck -CpuLoad 50 -GpuLoad 50 -RamPercent 95 | Should -Be 'Memória cheia'
    }
    It 'Sem gargalo claro devolve vazio' {
        Get-Bottleneck -CpuLoad 50 -GpuLoad 50 -RamPercent 40 | Should -Be ''
    }
    It 'Sem dados devolve vazio sem erro' {
        Get-Bottleneck -CpuLoad $null -GpuLoad $null -RamPercent $null | Should -Be ''
    }
}

Describe 'Get-TemperatureTrend (item 22)' {
    It 'Subiu mais de 2 graus em 10 s perto do aviso' {
        $now = Get-Date
        $samples = @(
            [pscustomobject]@{ Time = $now.AddSeconds(-9); Value = 65 }
            [pscustomobject]@{ Time = $now.AddSeconds(-5); Value = 66 }
            [pscustomobject]@{ Time = $now; Value = 68 }
        )
        Get-TemperatureTrend -Samples $samples -Aviso 70 | Should -Be $true
    }
    It 'Subiu pouco nao avisa' {
        $now = Get-Date
        $samples = @(
            [pscustomobject]@{ Time = $now.AddSeconds(-9); Value = 65 }
            [pscustomobject]@{ Time = $now; Value = 66 }
        )
        Get-TemperatureTrend -Samples $samples -Aviso 70 | Should -Be $false
    }
    It 'Longe do aviso nao avisa mesmo subindo' {
        $now = Get-Date
        $samples = @(
            [pscustomobject]@{ Time = $now.AddSeconds(-9); Value = 40 }
            [pscustomobject]@{ Time = $now; Value = 44 }
        )
        Get-TemperatureTrend -Samples $samples -Aviso 70 | Should -Be $false
    }
    It 'Uma amostra so nao avisa' {
        $now = Get-Date
        $samples = @([pscustomobject]@{ Time = $now; Value = 69 })
        Get-TemperatureTrend -Samples $samples -Aviso 70 | Should -Be $false
    }
}

Describe 'Get-PingAverage (item 16)' {
    It 'Usa o menor e a media' {
        $r = Get-PingAverage -Values @(12, 30)
        $r.Min | Should -Be 12
        $r.Average | Should -Be 21
    }
    It 'Sem valores devolve nulo' {
        Get-PingAverage -Values @() | Should -BeNullOrEmpty
    }
    It 'Ignora nulo' {
        $r = Get-PingAverage -Values @($null, 20)
        $r.Min | Should -Be 20
    }
}

Describe 'Get-TopGpuProcessFromSamples (item 11, fallback)' {
    It 'Acha o processo com mais uso de GPU' {
        $samples = @(
            [pscustomobject]@{ InstanceName = 'pid_1111_luid_0x0_phys_0_eng_0_engtype_3D'; CookedValue = 10 }
            [pscustomobject]@{ InstanceName = 'pid_2222_luid_0x0_phys_0_eng_0_engtype_3D'; CookedValue = 55 }
            [pscustomobject]@{ InstanceName = 'pid_2222_luid_0x0_phys_0_eng_1_engtype_3D'; CookedValue = 10 }
            [pscustomobject]@{ InstanceName = 'pid_1111_luid_0x0_phys_0_eng_1_engtype_3D'; CookedValue = 5 }
        )
        Get-TopGpuProcessFromSamples -Samples $samples | Should -Be 2222
    }
    It 'Sem amostras devolve nulo' {
        Get-TopGpuProcessFromSamples -Samples @() | Should -BeNullOrEmpty
    }
    It 'Tudo zerado devolve nulo' {
        $samples = @([pscustomobject]@{ InstanceName = 'pid_1111_luid_0x0_phys_0_eng_0_engtype_3D'; CookedValue = 0 })
        Get-TopGpuProcessFromSamples -Samples $samples | Should -BeNullOrEmpty
    }
}

Describe 'Get-ProcessCpuPercent (item 18)' {
    It '1 segundo de CPU em 10 s com 4 nucleos sao 2,5%' {
        $t0 = Get-Date
        Get-ProcessCpuPercent -PrevCpuSeconds 0 -PrevTime $t0 -CpuSeconds 1 -Time $t0.AddSeconds(10) -Cores 4 | Should -Be 2.5
    }
    It 'Tempo zerado devolve nulo' {
        $t0 = Get-Date
        Get-ProcessCpuPercent -PrevCpuSeconds 0 -PrevTime $t0 -CpuSeconds 1 -Time $t0 -Cores 4 | Should -BeNullOrEmpty
    }
}

Describe 'Get-SummaryText (item 25)' {
    It 'Monta o texto curto com temps, FPS, uso e GB' {
        $stats = [pscustomobject]@{
            CpuTemp = 60; CpuLoad = 58; GpuTemp = 51; GpuLoad = 56
            Fps = 146; RamUsedGB = 12.3; RamTotalGB = 32; GpuVram = 4608
        }
        $net = [pscustomobject]@{ SessionTotalGB = 2.35 }
        $text = Get-SummaryText -Stats $stats -Network $net -GameName 'PummelParty.exe' -PingMs 12 -FpsMedia 136 -FpsLow 99
        $text | Should -Match 'PummelParty.exe'
        $text | Should -Match '60°C'
        $text | Should -Match '146'
        $text | Should -Match '136'
        $text | Should -Match '99'
        $text | Should -Match '2[,.]35 GB'
        $text | Should -Match '12 ms'
    }
    It 'Sem jogo nao tem linha de FPS' {
        $stats = [pscustomobject]@{ CpuTemp = 45; CpuLoad = 10; GpuTemp = 40; GpuLoad = 5; Fps = $null; RamUsedGB = 8; RamTotalGB = 32; GpuVram = $null }
        $text = Get-SummaryText -Stats $stats -Network $null
        $text | Should -Not -Match 'FPS'
        $text | Should -Match '45°C'
    }
}

Describe 'Save-SessionSummary e Get-LastSessionSummary (item 13)' {
    It 'Salva e le a ultima sessao' {
        $path = Join-Path $TestDrive 'sessoes.json'
        Save-SessionSummary -Path $path -Summary ([pscustomobject]@{ Data = '2026-12-07 01:00'; DuracaoMinutos = 30; Jogo = 'JogoA.exe'; PicoCpuTemp = 60; PicoGpuTemp = 51; FpsMedio = 136; GbUsados = 2.35 }) | Should -Be $true
        Save-SessionSummary -Path $path -Summary ([pscustomobject]@{ Data = '2026-12-07 02:00'; DuracaoMinutos = 10; Jogo = 'JogoB.exe'; PicoCpuTemp = 65; PicoGpuTemp = 55; FpsMedio = 120; GbUsados = 0.5 }) | Should -Be $true
        $last = Get-LastSessionSummary -Path $path
        $last.Jogo | Should -Be 'JogoB.exe'
        $last.FpsMedio | Should -Be 120
    }
    It 'Sem arquivo devolve nulo' {
        Get-LastSessionSummary -Path (Join-Path $TestDrive 'nao-existe.json') | Should -BeNullOrEmpty
    }
}

Describe 'Update-AllTimeRecords (item 23)' {
    It 'Primeira vez tudo e recorde' {
        $path = Join-Path $TestDrive 'recordes.json'
        $beaten = @(Update-AllTimeRecords -Path $path -CpuTemp 60 -GpuTemp 51 -Fps 146 -CpuLoad 58 -GpuLoad 56)
        $beaten.Count | Should -Be 5
        $r = Get-AllTimeRecords -Path $path
        $r.MaiorTempCpu | Should -Be 60
        $r.MaiorFps | Should -Be 146
    }
    It 'Valor menor nao bate recorde' {
        $path = Join-Path $TestDrive 'recordes.json'
        Update-AllTimeRecords -Path $path -CpuTemp 60 -GpuTemp 51 -Fps 146 -CpuLoad 58 -GpuLoad 56 | Out-Null
        $beaten = @(Update-AllTimeRecords -Path $path -CpuTemp 50 -GpuTemp 40 -Fps 100 -CpuLoad 30 -GpuLoad 30)
        $beaten.Count | Should -Be 0
    }
    It 'So o FPS maior bate recorde de FPS' {
        $path = Join-Path $TestDrive 'recordes.json'
        Update-AllTimeRecords -Path $path -CpuTemp 60 -GpuTemp 51 -Fps 146 -CpuLoad 58 -GpuLoad 56 | Out-Null
        $beaten = @(Update-AllTimeRecords -Path $path -CpuTemp 50 -GpuTemp 40 -Fps 200 -CpuLoad 30 -GpuLoad 30)
        $beaten.Count | Should -Be 1
        $beaten[0] | Should -Match 'FPS'
    }
    It 'Sem arquivo devolve recordes vazios' {
        $r = Get-AllTimeRecords -Path (Join-Path $TestDrive 'nao-existe.json')
        $r.MaiorTempCpu | Should -BeNullOrEmpty
        $r.MaiorFps | Should -BeNullOrEmpty
    }
}

Describe 'Load-GameProfiles e Get-GameProfile (item 28)' {
    It 'Acha o perfil pelo nome do jogo, com ou sem .exe' {
        $path = Join-Path $TestDrive 'profiles.json'
        Set-Content -LiteralPath $path -Value '[{"Jogo":"PummelParty.exe","Aviso":65,"Critico":80,"IntervaloMs":500}]' -Encoding UTF8
        $profiles = Load-GameProfiles -Path $path
        $p = Get-GameProfile -Profiles $profiles -GameName 'PummelParty.exe'
        $p.Aviso | Should -Be 65
        $p2 = Get-GameProfile -Profiles $profiles -GameName 'pummelparty'
        $p2.Critico | Should -Be 80
    }
    It 'Sem perfil para o jogo devolve nulo' {
        $profiles = @([pscustomobject]@{ Jogo = 'Outro.exe'; Aviso = 60; Critico = 75; IntervaloMs = 1000 })
        Get-GameProfile -Profiles $profiles -GameName 'PummelParty.exe' | Should -BeNullOrEmpty
    }
    It 'Arquivo invalido devolve lista vazia' {
        $path = Join-Path $TestDrive 'ruim.json'
        Set-Content -LiteralPath $path -Value '{ invalido' -Encoding UTF8
        @(Load-GameProfiles -Path $path).Count | Should -Be 0
    }
}

Describe 'Get-HwinfoValues (hotspot, SSD, nucleos, clock de memoria)' {
    It 'Acha hotspot, SSD, nucleos e clock de memoria da GPU' {
        $sensors = @(
            [pscustomobject]@{ Name = 'GPU'; SensorId = 1 }
            [pscustomobject]@{ Name = 'CPU'; SensorId = 2 }
        )
        $readings = @(
            [pscustomobject]@{ Label = 'GPU Hotspot Temperature'; Unit = '°C'; Value = 65; SensorIndex = 0; Type = 1 }
            [pscustomobject]@{ Label = 'SSD Temperature'; Unit = '°C'; Value = 41; SensorIndex = 0; Type = 1 }
            [pscustomobject]@{ Label = 'Core #0'; Unit = '°C'; Value = 58; SensorIndex = 1; Type = 1 }
            [pscustomobject]@{ Label = 'Core #1'; Unit = '°C'; Value = 57; SensorIndex = 1; Type = 1 }
            [pscustomobject]@{ Label = 'Core #0'; Unit = '%'; Value = 45; SensorIndex = 1; Type = 7 }
            [pscustomobject]@{ Label = 'GPU Memory Clock'; Unit = 'MHz'; Value = 1750; SensorIndex = 0; Type = 6 }
        )
        $r = Get-HwinfoValues -Readings $readings -Sensors $sensors
        $r.GpuHotspot | Should -Be 65
        $r.SsdTemp | Should -Be 41
        $r.GpuMemClock | Should -Be 1750
        $r.CpuCoreTemps.Count | Should -Be 2
        $r.CpuCoreTemps[0].Temp | Should -Be 58
        $r.CpuCoreLoads[0].Load | Should -Be 45
    }

    It 'Sem hotspot nem SSD, devolve nulo sem erro' {
        $r = Get-HwinfoValues -Readings @() -Sensors @()
        $r.GpuHotspot | Should -BeNullOrEmpty
        $r.SsdTemp | Should -BeNullOrEmpty
        $r.CpuCoreTemps | Should -BeNullOrEmpty
    }
}

Describe 'Get-PanelConfig (chaves novas da 0.3.0)' {
    It 'Le tema, letras grandes e servidor web do config do projeto' {
        $r = Get-PanelConfig -Path (Join-Path (Join-Path $PSScriptRoot '..') 'config.json')
        $r.Config.Tema | Should -Be 'Escuro'
        $r.Config.LetrasGrandes | Should -Be $false
        $r.Config.ServidorWeb.Porta | Should -Be 8080
        $r.Config.ServidorWeb.Ativo | Should -Be $false
        $r.Config.IntervaloAdaptavel | Should -Be $true
        $r.Config.IntervaloSemJogoMs | Should -Be 2000
    }
    It 'Ignora tema invalido' {
        $bad = Join-Path $TestDrive 'tema.json'
        Set-Content -LiteralPath $bad -Value '{"tema": "Roxo"}' -Encoding UTF8
        $r = Get-PanelConfig -Path $bad
        $r.Config.Tema | Should -Be 'Escuro'
    }
}

Describe 'Leituras que dependem do Windows (nao quebram no Linux)' {
    It 'Get-DiskStats devolve objeto sem erro' {
        $r = Get-DiskStats -Drive 'C'
        $r.Drive | Should -Be 'C'
    }
    It 'Get-BatteryInfo devolve objeto sem erro' {
        $r = Get-BatteryInfo
        $r.HasBattery | Should -BeOfType [bool]
    }
    It 'Get-PingStats devolve objeto sem erro' {
        $r = Get-PingStats
        $r.PSObject.Properties.Name | Should -Contain 'PingMs'
    }
    It 'Get-TopGpuProcessName nao quebra: nulo ou um processo .exe' {
        # No Linux nao ha contador e vem nulo; no PC de verdade pode vir
        # um processo usando a GPU (ex.: Wallpaper Engine). Os dois valem.
        $nome = Get-TopGpuProcessName
        if ($null -ne $nome) { $nome | Should -Match '\.exe$' }
    }
}
