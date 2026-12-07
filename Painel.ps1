# Painel.ps1 - painel novo e unificado do Sensor Panel (Fase 0 + Fase 1).
# Substitui SensorPanel.ps1 e MinhaVersao/Painel.ps1.
# Lê os sensores do módulo Sensors.psm1 e as preferências do config.json.
# Não precisa de administrador. Não tem nome de hardware fixo: os nomes
# mostrados são os detectados no próprio PC.
# Testado só na sintaxe (Linux): a tela precisa de teste manual no Windows.
# Versão 0.3.0: nome do jogo, detalhes por clique, resumo da sessão,
# hotspot, disco/SSD, ping, temas e letras grandes, intervalo adaptável,
# servidor web local, gargalo, aviso de subida rápida, recordes,
# modo compacto, copiar resumo, atalhos, bateria, perfil por jogo,
# leitores C# em Sensors.cs e ajuda dentro do painel.

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

$logPath = Join-Path $PSScriptRoot 'Painel.log'
function Write-PanelLog {
    param([string]$Message)
    try {
        Add-Content -LiteralPath $logPath -Value ('{0}  {1}' -f (Get-Date -Format 'yyyy-MM-dd HH:mm:ss'), $Message) -Encoding UTF8
    } catch {
        # Se nem o log grava, não há mais o que fazer: segue sem log.
    }
}

try {
    Import-Module (Join-Path $PSScriptRoot 'Sensors.psm1') -Force

    # -- Configuração ------------------------------------------
    $configPath = Join-Path $PSScriptRoot 'config.json'
    $modulePath = Join-Path $PSScriptRoot 'Sensors.psm1'
    $vbsPath = Join-Path $PSScriptRoot 'AbrirPainel.vbs'
    $configResult = Get-PanelConfig -Path $configPath
    $cfg = $configResult.Config
    if ($configResult.Aviso) { Write-PanelLog $configResult.Aviso }
    $warnTemp = [int]$cfg.Temperatura.Aviso
    $critTemp = [int]$cfg.Temperatura.Critico
    $fpsSeconds = [int]$cfg.HistoricoFpsSegundos
    $degC = [char]176 + 'C'

    function Convert-HexColor {
        param([string]$Hex)
        $h = $Hex.TrimStart('#')
        return [System.Drawing.Color]::FromArgb(
            [Convert]::ToInt32($h.Substring(0, 2), 16),
            [Convert]::ToInt32($h.Substring(2, 2), 16),
            [Convert]::ToInt32($h.Substring(4, 2), 16))
    }
    # Tema (item 17): Escuro usa as cores do config.json; Claro e
    # Daltonico usam paletas fixas do modulo (Get-ThemePalette).
    $script:currentTema = [string]$cfg.Tema
    $script:fontScale = if ($cfg.LetrasGrandes) { 1.2 } else { 1.0 }
    $script:fontRegistry = @()
    $themeColors = Get-ThemePalette -Tema $script:currentTema -BaseCores $cfg.Cores
    $palette = @{
        Fundo   = Convert-HexColor $themeColors.Fundo
        Cartao  = Convert-HexColor $themeColors.Cartao
        Borda   = Convert-HexColor $themeColors.Borda
        Texto   = Convert-HexColor $themeColors.Texto
        Fraco   = Convert-HexColor $themeColors.Fraco
        Ok      = Convert-HexColor $themeColors.Ok
        Aviso   = Convert-HexColor $themeColors.Aviso
        Critico = Convert-HexColor $themeColors.Critico
        Cpu     = Convert-HexColor $themeColors.Cpu
        Gpu     = Convert-HexColor $themeColors.Gpu
        Ram     = Convert-HexColor $themeColors.Ram
        Fps     = Convert-HexColor $themeColors.Fps
    }
    # Aplica tema e tamanho de fonte nos controles ja criados, sem
    # precisar fechar e abrir o painel. Chamada pela janela de
    # configuracoes e uma vez no inicio (para o caso de o tema salvo
    # nao ser o Escuro). Cada controle e conferido antes de mexer,
    # para nao quebrar se a janela ainda nao existir.
    function Apply-Theme {
        param($ThemeColors)
        foreach ($key in @($ThemeColors.Keys)) {
            $palette.$key = Convert-HexColor $ThemeColors.$key
        }
        $isLight = ($script:currentTema -eq 'Claro')
        $trackColor = if ($isLight) { [System.Drawing.Color]::FromArgb(220, 225, 230) } else { [System.Drawing.Color]::FromArgb(31, 37, 47) }
        $sparkBg = if ($isLight) { [System.Drawing.Color]::FromArgb(232, 236, 240) } else { [System.Drawing.Color]::FromArgb(19, 19, 27) }
        if ($null -ne $form) { $form.BackColor = $palette.Fundo }
        foreach ($card in @($cpuCard, $gpuCard, $ramCard, $perfCard)) {
            if ($null -ne $card) { $card.BackColor = $palette.Cartao }
        }
        if ($null -ne $cpuCard) { $cpuCard.Tag.Strip.BackColor = $palette.Cpu }
        if ($null -ne $gpuCard) { $gpuCard.Tag.Strip.BackColor = $palette.Gpu }
        if ($null -ne $ramCard) { $ramCard.Tag.Strip.BackColor = $palette.Ram }
        if ($null -ne $perfCard) { $perfCard.Tag.Strip.BackColor = $palette.Fps }
        $textLabels = @($cpuTitle, $gpuTitle, $ramTitle, $perfTitle, $cpuLoad, $gpuLoad, $ramPct,
            $cpuClock, $gpuClock, $gpuVram, $ramUsed, $sessionValue, $frametime, $pingLabel)
        foreach ($l in $textLabels) { if ($null -ne $l) { $l.ForeColor = $palette.Texto } }
        $faintLabels = @($cpuTempCap, $cpuLoadCap, $cpuMinMax, $cpuExtra, $cpuSparkTempCap, $cpuSparkLoadCap,
            $gpuTempCap, $gpuLoadCap, $gpuMinMax, $gpuExtra, $gpuSparkTempCap, $gpuSparkLoadCap,
            $ramCap, $ramCap2, $ramSparkCap, $fpsCap, $fpsStats, $downCap, $upCap, $sessionCap,
            $sessionDetail, $hintLabel, $sysLabel)
        foreach ($l in $faintLabels) { if ($null -ne $l) { $l.ForeColor = $palette.Fraco } }
        if ($null -ne $cpuTemp) { $cpuTemp.ForeColor = $palette.Cpu }
        if ($null -ne $gpuTemp) { $gpuTemp.ForeColor = $palette.Gpu }
        if ($null -ne $gpuHotspot) { $gpuHotspot.ForeColor = $palette.Aviso }
        if ($null -ne $fpsValue) { $fpsValue.ForeColor = $palette.Fps }
        if ($null -ne $downValue) { $downValue.ForeColor = $palette.Cpu }
        if ($null -ne $upValue) { $upValue.ForeColor = $palette.Gpu }
        $bars = @(
            @{ Bar = $cpuBar; Color = $palette.Cpu }, @{ Bar = $gpuBar; Color = $palette.Gpu },
            @{ Bar = $ramBar; Color = $palette.Ram })
        foreach ($b in $bars) {
            if ($null -ne $b.Bar) {
                $b.Bar.Fill.BackColor = $b.Color
                $b.Bar.Track.BackColor = $trackColor
            }
        }
        $sparks = @(
            @{ Panel = $cpuSparkTemp; Line = $palette.Cpu }, @{ Panel = $cpuSparkLoad; Line = $palette.Texto },
            @{ Panel = $gpuSparkTemp; Line = $palette.Gpu }, @{ Panel = $gpuSparkLoad; Line = $palette.Texto },
            @{ Panel = $ramSpark; Line = $palette.Ram })
        foreach ($s in $sparks) {
            if ($null -ne $s.Panel) {
                $s.Panel.BackColor = $sparkBg
                $s.Panel.Tag.Muted = $palette.Fraco
                $s.Panel.Tag.TextColor = $palette.Texto
                $s.Panel.Tag.LineColor = $s.Line
                $s.Panel.Invalidate()
            }
        }
        if ($null -ne $chart) { $chart.BackColor = $palette.Cartao; $chart.Invalidate() }
        if ($null -ne $statusLabel) { $statusLabel.ForeColor = $palette.Fraco }
    }
    function Set-FontScale {
        param([double]$Factor)
        $script:fontScale = $Factor
        foreach ($entry in $script:fontRegistry) {
            if ($null -eq $entry.Label) { continue }
            $size = [int][math]::Round($entry.Size * $Factor)
            if ($size -lt 7) { $size = 7 }
            $style = if ($entry.Bold) { [System.Drawing.FontStyle]::Bold } else { [System.Drawing.FontStyle]::Regular }
            $entry.Label.Font = New-Object System.Drawing.Font('Segoe UI', $size, $style)
        }
    }
    function Get-StateColor {
        param([string]$State)
        switch ($State) {
            'Critico' { return $palette.Critico }
            'Aviso'   { return $palette.Aviso }
            'Ok'      { return $palette.Ok }
            default   { return $palette.Fraco }
        }
    }
    # -- Escolha do monitor ------------------------------------
    # 1º: o monitor salvo no config (pelo nome do Windows).
    # 2º: secundário com o tamanho do config. 3º: maior secundário
    # que houver (e avisa). 4º: principal (e avisa). Nunca fecha
    # em silêncio por causa do monitor.
    function Get-TargetScreen {
        param($Screens, [int]$WantW, [int]$WantH, [string]$WantName)
        $note = ''
        $target = $null
        if ($WantName) {
            $target = @($Screens | Where-Object { $_.DeviceName -eq $WantName }) | Select-Object -First 1
        }
        if ($null -eq $target) {
            $exact = @($Screens | Where-Object {
                -not $_.Primary -and $_.Bounds.Width -eq $WantW -and $_.Bounds.Height -eq $WantH
            })
            if ($exact.Count -ge 1) {
                $target = $exact[0]
                if ($exact.Count -gt 1) { $note = 'Mais de um monitor secundário com esse tamanho: usando o primeiro.' }
            }
        }
        if ($null -eq $target) {
            $secondaries = @($Screens | Where-Object { -not $_.Primary })
            if ($secondaries.Count -gt 0) {
                $target = $secondaries | Sort-Object { $_.Bounds.Width * $_.Bounds.Height } -Descending | Select-Object -First 1
                $note = 'Não achei monitor secundário de {0}x{1}. Usando o monitor de {2}x{3}.' -f $WantW, $WantH, $target.Bounds.Width, $target.Bounds.Height
            } else {
                $target = $Screens | Where-Object { $_.Primary } | Select-Object -First 1
                $note = 'Não há monitor secundário. Usando o monitor principal.'
            }
        }
        return [pscustomobject]@{ Screen = $target; Note = $note }
    }
    $screens = [System.Windows.Forms.Screen]::AllScreens
    $chosen = Get-TargetScreen -Screens $screens -WantW ([int]$cfg.Monitor.Largura) -WantH ([int]$cfg.Monitor.Altura) -WantName ([string]$cfg.Monitor.Nome)
    $targetScreen = $chosen.Screen
    $monitorNote = $chosen.Note
    if ($monitorNote) { Write-PanelLog $monitorNote }
    Write-PanelLog ('Monitor escolhido: {0}x{1} em ({2},{3}).' -f $targetScreen.Bounds.Width, $targetScreen.Bounds.Height, $targetScreen.Bounds.X, $targetScreen.Bounds.Y)

    # -- Leitura em segundo plano (item 2) ----------------------
    # A leitura roda num runspace separado e deixa o último resultado
    # numa tabela sincronizada. O timer da tela só lê essa tabela:
    # se a fonte travar, a tela continua respondendo e mostra
    # "atualizando..." em vez de congelar. Funciona no PowerShell 5.1.
    $sync = [hashtable]::Synchronized(@{
        Stats = $null; Network = $null; Error = ''; Updated = [datetime]::MinValue; Running = $true
        WebRunning = $false; WebError = ''; WebListener = $null
    })
    $script:readerPowerShell = $null
    $script:readerRunspace = $null
    $script:readerHandle = $null
    function Start-BackgroundReading {
        param([string]$ModulePath, [int]$IntervalMs)
        Stop-BackgroundReading
        $sync.Running = $true
        $script:readerRunspace = [runspacefactory]::CreateRunspace()
        $script:readerRunspace.Open()
        $script:readerPowerShell = [powershell]::Create()
        $script:readerPowerShell.Runspace = $script:readerRunspace
        $readerScript = @'
param($ModulePath, $IntervalMs, $Sync)
Import-Module $ModulePath -Force
while ($Sync.Running) {
    try {
        $s = Get-SensorStats
        $n = Get-NetworkRates
        $Sync.Stats = $s
        $Sync.Network = $n
        $Sync.Error = ''
        $Sync.Updated = Get-Date
    } catch {
        $Sync.Error = $_.Exception.Message
    }
    Start-Sleep -Milliseconds $IntervalMs
}
'@
        [void]$script:readerPowerShell.AddScript($readerScript).AddParameter('ModulePath', $ModulePath).AddParameter('IntervalMs', $IntervalMs).AddParameter('Sync', $sync)
        $script:readerHandle = $script:readerPowerShell.BeginInvoke()
    }
    function Stop-BackgroundReading {
        try { $sync.Running = $false } catch { Write-PanelLog ('Erro ao parar a leitura: ' + $_.Exception.Message) }
        try {
            if ($null -ne $script:readerPowerShell) { $script:readerPowerShell.Stop(); $script:readerPowerShell.Dispose(); $script:readerPowerShell = $null }
        } catch { Write-PanelLog ('Erro ao parar a leitura: ' + $_.Exception.Message) }
        try {
            if ($null -ne $script:readerRunspace) { $script:readerRunspace.Close(); $script:readerRunspace.Dispose(); $script:readerRunspace = $null }
        } catch { Write-PanelLog ('Erro ao fechar a leitura: ' + $_.Exception.Message) }
    }

    # -- Históricos e recordes da sessão -----------------------
    $script:fpsHistory = New-Object 'System.Collections.Generic.List[object]'
    $script:cpuTempHistory = New-Object 'System.Collections.Generic.List[double]'
    $script:cpuLoadHistory = New-Object 'System.Collections.Generic.List[double]'
    $script:gpuTempHistory = New-Object 'System.Collections.Generic.List[double]'
    $script:gpuLoadHistory = New-Object 'System.Collections.Generic.List[double]'
    $script:ramHistory = New-Object 'System.Collections.Generic.List[double]'
    $script:minCpuTemp = $null; $script:maxCpuTemp = $null
    $script:minGpuTemp = $null; $script:maxGpuTemp = $null
    $script:maxFps = $null
    $script:cpuAlertActive = $false
    $script:gpuAlertActive = $false
    $script:blinkOn = $false
    function Add-History {
        param($List, $Value, [int]$Max = 120)
        if ($null -eq $Value) { return }
        $List.Add([double]$Value)
        while ($List.Count -gt $Max) { $List.RemoveAt(0) }
    }
    function Update-MinMax {
        param($Value, [ref]$Min, [ref]$Max)
        if ($null -eq $Value) { return }
        if ($null -eq $Min.Value -or $Value -lt $Min.Value) { $Min.Value = $Value }
        if ($null -eq $Max.Value -or $Value -gt $Max.Value) { $Max.Value = $Value }
    }

    # -- Estado da sessao (0.3.0) --------------------------------
    $script:sessionStart = Get-Date
    $script:sessionSaved = $false
    $script:sessionPath = Join-Path $PSScriptRoot 'sessoes.json'
    $script:recordsPath = Join-Path $PSScriptRoot 'recordes.json'
    $script:profilesPath = Join-Path $PSScriptRoot 'profiles.json'
    $script:profiles = Load-GameProfiles -Path $script:profilesPath
    $script:baseWarnTemp = $warnTemp
    $script:baseCritTemp = $critTemp
    $script:baseInterval = [int]$cfg.IntervaloMs
    $script:activeProfileName = $null
    $script:currentGame = ''
    $script:gameFps = @{}
    $script:tempTrendSamples = New-Object 'System.Collections.Generic.List[object]'
    $script:trendWarnedCpu = $false
    $script:trendWarnedGpu = $false
    $script:recordFlash = ''
    $script:recordFlashUntil = [datetime]::MinValue
    $script:paused = $false
    $script:compactMode = $false
    $script:tempCheck = @{ Time = [datetime]::MinValue; CpuTemp = $null; GpuTemp = $null }
    $script:lastProcCpuSeconds = $null
    $script:lastProcSampleTime = [datetime]::MinValue
    $script:selfUsageText = ''

    # -- Janela ------------------------------------------------
    $form = New-Object System.Windows.Forms.Form
    $form.Text = 'Painel de Sensores'
    $form.FormBorderStyle = [System.Windows.Forms.FormBorderStyle]::None
    $form.StartPosition = [System.Windows.Forms.FormStartPosition]::Manual
    $form.Location = $targetScreen.Bounds.Location
    $form.Size = $targetScreen.Bounds.Size
    $form.BackColor = $palette.Fundo
    $form.TopMost = $true
    $form.ShowInTaskbar = $false
    $form.KeyPreview = $true
    $form.AutoScaleMode = [System.Windows.Forms.AutoScaleMode]::Dpi

    # Grade principal: 4 cartões em cima, gráfico de FPS no meio,
    # barra de status embaixo. As colunas são % da largura, então
    # a tela se adapta a outra largura sem quebrar.
    $main = New-Object System.Windows.Forms.TableLayoutPanel
    $main.Dock = [System.Windows.Forms.DockStyle]::Fill
    $main.ColumnCount = 4
    $main.RowCount = 3
    $main.Padding = New-Object System.Windows.Forms.Padding(4)
    foreach ($i in 0..3) {
        $main.ColumnStyles.Add((New-Object System.Windows.Forms.ColumnStyle([System.Windows.Forms.SizeType]::Percent, 25)))
    }
    $main.RowStyles.Add((New-Object System.Windows.Forms.RowStyle([System.Windows.Forms.SizeType]::Percent, 72)))
    $main.RowStyles.Add((New-Object System.Windows.Forms.RowStyle([System.Windows.Forms.SizeType]::Percent, 21)))
    $main.RowStyles.Add((New-Object System.Windows.Forms.RowStyle([System.Windows.Forms.SizeType]::Absolute, 24)))
    $form.Controls.Add($main)

    # -- Layout proporcional dentro dos cartões ----------------
    # Cada controle tem posição/tamanho em fração do cartão (0 a 1).
    # Quando o cartão muda de tamanho, tudo se reposiciona.
    function Register-Relative {
        param($Parent, $Control, [double]$X, [double]$Y, [double]$W, [double]$H)
        if ($null -eq $Parent.Tag) { $Parent.Tag = @{ Layout = @() } }
        if ($null -eq $Parent.Tag.Layout) { $Parent.Tag.Layout = @() }
        $Parent.Tag.Layout += @{ Control = $Control; X = $X; Y = $Y; W = $W; H = $H }
    }
    # Texto de ventoinha e potência: RPM quando houver, % se for o
    # caso, e "--" quando a fonte não tiver esse sensor.
    function Format-FanPower {
        param($FanRpm, $FanPct, $PowerW)
        $fan = '--'
        if ($null -ne $FanRpm) { $fan = ('{0:N0} RPM' -f [double]$FanRpm) }
        elseif ($null -ne $FanPct) { $fan = ('{0}% ventoinha' -f [int]$FanPct) }
        $power = '-- W'
        if ($null -ne $PowerW) { $power = ('{0} W' -f [int]$PowerW) }
        return ('VENT {0} | {1}' -f $fan, $power)
    }
    function Apply-Relative {
        param($Parent)
        if ($null -eq $Parent.Tag -or $null -eq $Parent.Tag.Layout) { return }
        foreach ($item in $Parent.Tag.Layout) {
            $c = $item.Control
            $c.Location = New-Object System.Drawing.Point(
                [int]($Parent.ClientSize.Width * $item.X), [int]($Parent.ClientSize.Height * $item.Y))
            $c.Size = New-Object System.Drawing.Size(
                [int]($Parent.ClientSize.Width * $item.W), [int]($Parent.ClientSize.Height * $item.H))
        }
    }
    function New-CardLabel {
        param($Parent, [string]$Text, [int]$Size, $Color, [switch]$Bold)
        if ($null -eq $Color) { $Color = $palette.Texto }
        $l = New-Object System.Windows.Forms.Label
        $l.Text = $Text
        $l.ForeColor = $Color
        $l.BackColor = [System.Drawing.Color]::Transparent
        $scaled = [int][math]::Round($Size * $script:fontScale)
        if ($scaled -lt 7) { $scaled = 7 }
        $l.Font = New-Object System.Drawing.Font('Segoe UI', $scaled,
            $(if ($Bold) { [System.Drawing.FontStyle]::Bold } else { [System.Drawing.FontStyle]::Regular }))
        $l.AutoEllipsis = $true
        $Parent.Controls.Add($l)
        # Registro para o "Letras grandes" (item 17): guarda o tamanho
        # base para refazer a fonte quando a opcao muda, sem reabrir.
        $script:fontRegistry += @{ Label = $l; Size = $Size; Bold = [bool]$Bold }
        return $l
    }
    function New-Card {
        param([System.Drawing.Color]$Accent)
        $card = New-Object System.Windows.Forms.Panel
        $card.Dock = [System.Windows.Forms.DockStyle]::Fill
        $card.Margin = New-Object System.Windows.Forms.Padding(4)
        $card.BackColor = $palette.Cartao
        $card.BorderStyle = [System.Windows.Forms.BorderStyle]::FixedSingle
        $strip = New-Object System.Windows.Forms.Panel
        $strip.Dock = [System.Windows.Forms.DockStyle]::Left
        $strip.Width = 4
        $strip.BackColor = $Accent
        $card.Controls.Add($strip)
        $card.Tag = @{ Layout = @(); Strip = $strip; Accent = $Accent }
        $card.Add_Resize({ Apply-Relative $this })
        return $card
    }
    # Barra grossa (12 px) com o % escrito dentro, legível de longe.
    function New-Bar {
        param($Parent, [System.Drawing.Color]$Color)
        $track = New-Object System.Windows.Forms.Panel
        $track.BackColor = [System.Drawing.Color]::FromArgb(31, 37, 47)
        $Parent.Controls.Add($track)
        $fill = New-Object System.Windows.Forms.Panel
        $fill.Size = New-Object System.Drawing.Size(0, 12)
        $fill.BackColor = $Color
        $track.Controls.Add($fill)
        # % num selo escuro no meio da barra: legivel tanto sobre o
        # preenchimento claro quanto sobre o fundo escuro. Sem isso,
        # o "4" do 49% some sobre a barra laranja.
        $pct = New-Object System.Windows.Forms.Label
        $pct.AutoSize = $false
        $pct.Size = New-Object System.Drawing.Size(48, 12)
        $pct.TextAlign = [System.Drawing.ContentAlignment]::MiddleCenter
        $pct.Font = New-Object System.Drawing.Font('Segoe UI', 9, [System.Drawing.FontStyle]::Bold)
        $pct.ForeColor = [System.Drawing.Color]::White
        $pct.BackColor = [System.Drawing.Color]::FromArgb(11, 11, 16)
        $track.Controls.Add($pct)
        $script:fontRegistry += @{ Label = $pct; Size = 9; Bold = $true }
        $pct.BringToFront()
        return @{ Track = $track; Fill = $fill; Label = $pct }
    }
    function Set-Bar {
        param($Bar, $Value)
        # Centraliza o selo do % a cada atualizacao: a largura da
        # barra muda quando a janela/monitor muda de tamanho.
        $Bar.Label.Location = New-Object System.Drawing.Point(
            [int](($Bar.Track.Width - $Bar.Label.Width) / 2), 0)
        $Bar.Label.BringToFront()
        if ($null -eq $Value) {
            $Bar.Fill.Width = 0
            $Bar.Label.Text = '--%'
            return
        }
        $v = [math]::Max(0, [math]::Min(100, [double]$Value))
        $Bar.Fill.Width = [int]($Bar.Track.Width * $v / 100)
        $Bar.Label.Text = ('{0}%' -f [int]$v)
    }
    # Mini-gráfico (sparkline): linha do histórico, sem eixos.
    # Escala automática: usa o mínimo e o máximo do próprio histórico
    # (Get-SparklineRange), para uma variação de 42 para 45 graus
    # aparecer, e não virar uma linha reta no fundo. O valor atual
    # aparece na ponta, com um ponto. Com menos de 2 amostras, mostra
    # "coletando dados...".
    function New-Sparkline {
        param($Parent, [System.Collections.Generic.List[double]]$History, [System.Drawing.Color]$Color, [double]$MaxCeiling = 110, [string]$ValueFormat = '{0}')
        $p = New-Object System.Windows.Forms.Panel
        $p.BackColor = [System.Drawing.Color]::FromArgb(19, 19, 27)
        $p.Tag = @{ History = $History; MaxCeiling = $MaxCeiling; ValueFormat = $ValueFormat; LineColor = $Color; Muted = $palette.Fraco; TextColor = $palette.Texto }
        $p.Add_Paint({
            param($sender, $e)
            $g = $e.Graphics
            $tag = $sender.Tag
            $font = $null; $brush = $null; $pen = $null; $gridPen = $null; $dotBrush = $null; $textBrush = $null
            try {
                $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
                $g.Clear($sender.BackColor)
                $font = New-Object System.Drawing.Font('Segoe UI', 7)
                $brush = New-Object System.Drawing.SolidBrush($tag.Muted)
                $gridPen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(39, 47, 59))
                $g.DrawLine($gridPen, 0, $sender.Height - 1, $sender.Width, $sender.Height - 1)
                $hist = $tag.History
                if ($null -eq $hist -or $hist.Count -lt 2) {
                    $g.DrawString('coletando dados...', $font, $brush, 4, 4)
                    return
                }
                $range = Get-SparklineRange -Values $hist -MinFloor 0 -MaxCeiling $tag.MaxCeiling
                $pen = New-Object System.Drawing.Pen($tag.LineColor, 1.5)
                $n = $hist.Count
                $pts = New-Object 'System.Drawing.PointF[]' $n
                for ($i = 0; $i -lt $n; $i++) {
                    $x = [float]($i * ($sender.Width - 1) / ($n - 1))
                    $frac = [math]::Max(0, [math]::Min(1, ($hist[$i] - $range.Min) / ($range.Max - $range.Min)))
                    $y = [float]($sender.Height - 2 - $frac * ($sender.Height - 4))
                    $pts[$i] = New-Object System.Drawing.PointF($x, $y)
                }
                $g.DrawLines($pen, $pts)
                $last = $pts[$n - 1]
                $dotBrush = New-Object System.Drawing.SolidBrush($tag.LineColor)
                $g.FillEllipse($dotBrush, $last.X - 3, $last.Y - 3, 6, 6)
                $textBrush = New-Object System.Drawing.SolidBrush($tag.TextColor)
                $valueText = $tag.ValueFormat -f $hist[$n - 1]
                $tw = $g.MeasureString($valueText, $font).Width
                $g.DrawString($valueText, $font, $textBrush, [math]::Max(0, $sender.Width - $tw - 4), 2)
            } catch {
                Write-PanelLog ('Erro ao desenhar mini-gráfico: ' + $_.Exception.Message)
            } finally {
                if ($null -ne $font) { $font.Dispose() }
                if ($null -ne $brush) { $brush.Dispose() }
                if ($null -ne $pen) { $pen.Dispose() }
                if ($null -ne $gridPen) { $gridPen.Dispose() }
                if ($null -ne $dotBrush) { $dotBrush.Dispose() }
                if ($null -ne $textBrush) { $textBrush.Dispose() }
            }
        })
        $Parent.Controls.Add($p)
        return $p
    }

    # -- Cartões -----------------------------------------------
    $cpuCard = New-Card $palette.Cpu
    $gpuCard = New-Card $palette.Gpu
    $ramCard = New-Card $palette.Ram
    $perfCard = New-Card $palette.Fps
    $main.Controls.Add($cpuCard, 0, 0)
    $main.Controls.Add($gpuCard, 1, 0)
    $main.Controls.Add($ramCard, 2, 0)
    $main.Controls.Add($perfCard, 3, 0)

    # CPU
    $cpuTitle = New-CardLabel $cpuCard 'Processador' 13 $palette.Texto -Bold
    Register-Relative $cpuCard $cpuTitle 0.07 0.03 0.88 0.10
    $cpuTemp = New-CardLabel $cpuCard 'N/D' 30 $palette.Cpu -Bold
    Register-Relative $cpuCard $cpuTemp 0.07 0.15 0.44 0.22
    $cpuLoad = New-CardLabel $cpuCard '--%' 30 $palette.Texto -Bold
    Register-Relative $cpuCard $cpuLoad 0.55 0.15 0.40 0.22
    $cpuTempCap = New-CardLabel $cpuCard 'TEMPERATURA' 8 $palette.Fraco
    Register-Relative $cpuCard $cpuTempCap 0.07 0.37 0.44 0.07
    $cpuLoadCap = New-CardLabel $cpuCard 'CARGA' 8 $palette.Fraco
    Register-Relative $cpuCard $cpuLoadCap 0.55 0.37 0.40 0.07
    $cpuBar = New-Bar $cpuCard $palette.Cpu
    Register-Relative $cpuCard $cpuBar.Track 0.07 0.46 0.88 0.05
    $cpuClock = New-CardLabel $cpuCard 'CLOCK  --' 11 $palette.Texto
    Register-Relative $cpuCard $cpuClock 0.07 0.53 0.44 0.08
    $cpuMinMax = New-CardLabel $cpuCard 'MÍN --° | MÁX --°' 9 $palette.Fraco
    Register-Relative $cpuCard $cpuMinMax 0.55 0.54 0.40 0.07
    $cpuExtra = New-CardLabel $cpuCard 'VENT -- | -- W' 9 $palette.Fraco
    Register-Relative $cpuCard $cpuExtra 0.07 0.61 0.88 0.06
    $cpuSparkTempCap = New-CardLabel $cpuCard 'TEMP | 60 S' 7 $palette.Fraco
    Register-Relative $cpuCard $cpuSparkTempCap 0.07 0.67 0.42 0.06
    $cpuSparkLoadCap = New-CardLabel $cpuCard 'CARGA | 60 S' 7 $palette.Fraco
    Register-Relative $cpuCard $cpuSparkLoadCap 0.52 0.67 0.42 0.06
    $cpuSparkTemp = New-Sparkline $cpuCard $script:cpuTempHistory $palette.Cpu 110 ('{0}' + $degC)
    Register-Relative $cpuCard $cpuSparkTemp 0.07 0.73 0.42 0.21
    $cpuSparkLoad = New-Sparkline $cpuCard $script:cpuLoadHistory $palette.Texto 100 '{0}%'
    Register-Relative $cpuCard $cpuSparkLoad 0.52 0.73 0.42 0.21

    # GPU
    $gpuTitle = New-CardLabel $gpuCard 'Placa de vídeo' 13 $palette.Texto -Bold
    Register-Relative $gpuCard $gpuTitle 0.07 0.03 0.88 0.10
    $gpuTemp = New-CardLabel $gpuCard 'N/D' 30 $palette.Gpu -Bold
    Register-Relative $gpuCard $gpuTemp 0.07 0.15 0.44 0.22
    $gpuLoad = New-CardLabel $gpuCard '--%' 30 $palette.Texto -Bold
    Register-Relative $gpuCard $gpuLoad 0.55 0.15 0.40 0.22
    $gpuTempCap = New-CardLabel $gpuCard 'TEMPERATURA' 8 $palette.Fraco
    Register-Relative $gpuCard $gpuTempCap 0.07 0.37 0.44 0.07
    $gpuLoadCap = New-CardLabel $gpuCard 'CARGA' 8 $palette.Fraco
    Register-Relative $gpuCard $gpuLoadCap 0.55 0.37 0.40 0.07
    $gpuBar = New-Bar $gpuCard $palette.Gpu
    Register-Relative $gpuCard $gpuBar.Track 0.07 0.46 0.88 0.05
    $gpuClock = New-CardLabel $gpuCard 'CLOCK  --' 11 $palette.Texto
    Register-Relative $gpuCard $gpuClock 0.07 0.53 0.44 0.08
    $gpuVram = New-CardLabel $gpuCard 'VRAM  --' 11 $palette.Texto
    Register-Relative $gpuCard $gpuVram 0.55 0.53 0.40 0.08
    $gpuMinMax = New-CardLabel $gpuCard 'MÍN --° | MÁX --°' 9 $palette.Fraco
    Register-Relative $gpuCard $gpuMinMax 0.07 0.66 0.88 0.06
    $gpuHotspot = New-CardLabel $gpuCard 'HOTSPOT --' 9 $palette.Aviso
    Register-Relative $gpuCard $gpuHotspot 0.07 0.60 0.88 0.06
    $gpuExtra = New-CardLabel $gpuCard 'VENT -- | -- W' 9 $palette.Fraco
    Register-Relative $gpuCard $gpuExtra 0.07 0.71 0.88 0.06
    $gpuSparkTempCap = New-CardLabel $gpuCard 'TEMP | 60 S' 7 $palette.Fraco
    Register-Relative $gpuCard $gpuSparkTempCap 0.07 0.76 0.42 0.05
    $gpuSparkLoadCap = New-CardLabel $gpuCard 'CARGA | 60 S' 7 $palette.Fraco
    Register-Relative $gpuCard $gpuSparkLoadCap 0.52 0.76 0.42 0.05
    $gpuSparkTemp = New-Sparkline $gpuCard $script:gpuTempHistory $palette.Gpu 110 ('{0}' + $degC)
    Register-Relative $gpuCard $gpuSparkTemp 0.07 0.81 0.42 0.14
    $gpuSparkLoad = New-Sparkline $gpuCard $script:gpuLoadHistory $palette.Texto 100 '{0}%'
    Register-Relative $gpuCard $gpuSparkLoad 0.52 0.81 0.42 0.14

    # Memória
    $ramTitle = New-CardLabel $ramCard 'MEMÓRIA' 13 $palette.Texto -Bold
    Register-Relative $ramCard $ramTitle 0.07 0.03 0.88 0.10
    $ramPct = New-CardLabel $ramCard '--%' 40 $palette.Ram -Bold
    Register-Relative $ramCard $ramPct 0.07 0.14 0.88 0.24
    $ramCap = New-CardLabel $ramCard 'EM USO' 8 $palette.Fraco
    Register-Relative $ramCard $ramCap 0.07 0.38 0.88 0.07
    $ramBar = New-Bar $ramCard $palette.Ram
    Register-Relative $ramCard $ramBar.Track 0.07 0.46 0.88 0.05
    $ramUsed = New-CardLabel $ramCard '-- / -- GB' 14 $palette.Texto -Bold
    Register-Relative $ramCard $ramUsed 0.07 0.54 0.88 0.10
    $ramCap2 = New-CardLabel $ramCard 'MEMÓRIA FÍSICA' 8 $palette.Fraco
    Register-Relative $ramCard $ramCap2 0.07 0.64 0.88 0.06
    $ramSparkCap = New-CardLabel $ramCard 'USO | 60 S' 7 $palette.Fraco
    Register-Relative $ramCard $ramSparkCap 0.07 0.71 0.88 0.06
    $ramSpark = New-Sparkline $ramCard $script:ramHistory $palette.Ram 100 '{0}%'
    Register-Relative $ramCard $ramSpark 0.07 0.77 0.88 0.11
    # Disco (item 15): uma linha no cartao de Memoria, para nao
    # quebrar o 1280x400. Mostra espaco livre do C: e, quando houver
    # sensor, a temperatura do SSD/NVMe.
    $diskLabel = New-CardLabel $ramCard 'DISCO C: -- GB livres' 9 $palette.Fraco
    Register-Relative $ramCard $diskLabel 0.07 0.89 0.88 0.08

    # Desempenho
    $perfTitle = New-CardLabel $perfCard 'DESEMPENHO' 13 $palette.Texto -Bold
    Register-Relative $perfCard $perfTitle 0.07 0.03 0.88 0.10
    $fpsValue = New-CardLabel $perfCard 'SEM JOGO' 20 $palette.Fps -Bold
    Register-Relative $perfCard $fpsValue 0.07 0.12 0.60 0.24
    $frametime = New-CardLabel $perfCard '-- ms' 14 $palette.Texto -Bold
    Register-Relative $perfCard $frametime 0.65 0.19 0.32 0.12
    $fpsCap = New-CardLabel $perfCard 'QUADROS POR SEGUNDO' 8 $palette.Fraco
    Register-Relative $perfCard $fpsCap 0.07 0.37 0.88 0.06
    $fpsStats = New-CardLabel $perfCard 'RECORDE DA SESSÃO: -- FPS' 9 $palette.Fraco
    Register-Relative $perfCard $fpsStats 0.07 0.43 0.88 0.06
    $downCap = New-CardLabel $perfCard 'DOWNLOAD' 8 $palette.Fraco
    Register-Relative $perfCard $downCap 0.07 0.51 0.88 0.06
    $downValue = New-CardLabel $perfCard '-- Mb/s' 13 $palette.Cpu -Bold
    Register-Relative $perfCard $downValue 0.07 0.56 0.88 0.08
    $upCap = New-CardLabel $perfCard 'UPLOAD' 8 $palette.Fraco
    Register-Relative $perfCard $upCap 0.07 0.64 0.88 0.06
    $upValue = New-CardLabel $perfCard '-- Mb/s' 13 $palette.Gpu -Bold
    Register-Relative $perfCard $upValue 0.07 0.69 0.88 0.08
    $sessionCap = New-CardLabel $perfCard 'USADO DESDE QUE LIGOU' 8 $palette.Fraco
    Register-Relative $perfCard $sessionCap 0.07 0.75 0.88 0.05
    $sessionValue = New-CardLabel $perfCard '-- GB' 12 $palette.Texto -Bold
    Register-Relative $perfCard $sessionValue 0.07 0.79 0.88 0.07
    $sessionDetail = New-CardLabel $perfCard '' 8 $palette.Fraco
    Register-Relative $perfCard $sessionDetail 0.07 0.86 0.88 0.05
    # Ping (item 16): medido a cada 5 s em segundo plano.
    $pingLabel = New-CardLabel $perfCard 'PING -- ms' 10 $palette.Texto -Bold
    Register-Relative $perfCard $pingLabel 0.07 0.91 0.88 0.07

    foreach ($card in @($cpuCard, $gpuCard, $ramCard, $perfCard)) { Apply-Relative $card }

    # -- Gráfico de FPS (últimos 30 s) -------------------------
    $chart = New-Object System.Windows.Forms.Panel
    $chart.Dock = [System.Windows.Forms.DockStyle]::Fill
    $chart.Margin = New-Object System.Windows.Forms.Padding(4)
    $chart.BackColor = $palette.Cartao
    $chart.BorderStyle = [System.Windows.Forms.BorderStyle]::FixedSingle
    $main.Controls.Add($chart, 0, 1)
    $main.SetColumnSpan($chart, 4)
    $chart.Add_Paint({
        param($sender, $e)
        $g = $e.Graphics
        $font = $null; $mutedBrush = $null; $gridPen = $null; $fpsPen = $null
        try {
            $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
            $g.Clear($sender.BackColor)
            $font = New-Object System.Drawing.Font('Segoe UI', 7)
            $mutedBrush = New-Object System.Drawing.SolidBrush($palette.Fraco)
            $gridPen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(39, 47, 59))
            $fpsPen = New-Object System.Drawing.Pen($palette.Fps, 2)
            $valid = @($script:fpsHistory | Where-Object { $null -ne $_.Value })
            $left = 56; $right = $sender.Width - 12; $top = 12; $bottom = $sender.Height - 20
            $g.DrawString('FPS', $font, $mutedBrush, 8, 6)
            $g.DrawLine($gridPen, $left, $bottom, $right, $bottom)
            $g.DrawLine($gridPen, $left, ($top + $bottom) / 2, $right, ($top + $bottom) / 2)
            $g.DrawLine($gridPen, $left, $top, $right, $top)
            if ($valid.Count -eq 0) {
                $g.DrawString('Sem jogo no momento - o gráfico aparece quando um jogo estiver aberto.', $font, $mutedBrush, $left, ($top + $bottom) / 2)
            } else {
                $maxFps = [math]::Max(60, ($valid | Measure-Object -Property Value -Maximum).Maximum)
                $scaleMax = [math]::Max(60, [math]::Ceiling(($maxFps * 1.1) / 30) * 30)
                foreach ($tick in @(
                    @{ Value = [string]$scaleMax; Y = $top - 2 },
                    @{ Value = [string][int]($scaleMax / 2); Y = (($top + $bottom) / 2) - 4 },
                    @{ Value = '0'; Y = $bottom - 4 }
                )) {
                    $w = $g.MeasureString($tick.Value, $font).Width
                    $g.DrawString($tick.Value, $font, $mutedBrush, $left - 6 - $w, $tick.Y)
                }
                $now = Get-Date
                for ($i = 1; $i -lt $script:fpsHistory.Count; $i++) {
                    $prev = $script:fpsHistory[$i - 1]; $cur = $script:fpsHistory[$i]
                    if ($null -eq $prev.Value -or $null -eq $cur.Value) { continue }
                    $x1 = $left + (($prev.Time - $now.AddSeconds(-$fpsSeconds)).TotalSeconds / $fpsSeconds) * ($right - $left)
                    $x2 = $left + (($cur.Time - $now.AddSeconds(-$fpsSeconds)).TotalSeconds / $fpsSeconds) * ($right - $left)
                    $y1 = $bottom - ([math]::Min($scaleMax, $prev.Value) / $scaleMax * ($bottom - $top))
                    $y2 = $bottom - ([math]::Min($scaleMax, $cur.Value) / $scaleMax * ($bottom - $top))
                    $g.DrawLine($fpsPen, [single]$x1, [single]$y1, [single]$x2, [single]$y2)
                }
            }
            $g.DrawString(('{0} s' -f $fpsSeconds), $font, $mutedBrush, $left, $sender.Height - 14)
            $nowLabel = 'agora'
            $nw = $g.MeasureString($nowLabel, $font).Width
            $g.DrawString($nowLabel, $font, $mutedBrush, $right - $nw, $sender.Height - 14)
        } catch {
            Write-PanelLog ('Erro ao desenhar o gráfico de FPS: ' + $_.Exception.Message)
        } finally {
            if ($null -ne $font) { $font.Dispose() }
            if ($null -ne $mutedBrush) { $mutedBrush.Dispose() }
            if ($null -ne $gridPen) { $gridPen.Dispose() }
            if ($null -ne $fpsPen) { $fpsPen.Dispose() }
        }
    })

    # -- Barra de status ---------------------------------------
    $statusPanel = New-Object System.Windows.Forms.Panel
    $statusPanel.Dock = [System.Windows.Forms.DockStyle]::Fill
    $statusPanel.Margin = New-Object System.Windows.Forms.Padding(4, 0, 4, 0)
    $main.Controls.Add($statusPanel, 0, 2)
    $main.SetColumnSpan($statusPanel, 4)
    $statusLabel = New-Object System.Windows.Forms.Label
    $statusLabel.Dock = [System.Windows.Forms.DockStyle]::Fill
    $statusLabel.Font = New-Object System.Drawing.Font('Segoe UI', 9)
    $statusLabel.ForeColor = $palette.Fraco
    $statusLabel.Text = 'Iniciando...'
    $statusPanel.Controls.Add($statusLabel)
    $script:fontRegistry += @{ Label = $statusLabel; Size = 9; Bold = $false }
    # Bateria e GPU ativa (item 27): so aparece quando existe.
    # No desktop sem bateria, fica vazio e escondido.
    $sysLabel = New-Object System.Windows.Forms.Label
    $sysLabel.Dock = [System.Windows.Forms.DockStyle]::Right
    $sysLabel.AutoSize = $true
    $sysLabel.Font = New-Object System.Drawing.Font('Segoe UI', 9)
    $sysLabel.ForeColor = $palette.Fraco
    $sysLabel.Text = ''
    $statusPanel.Controls.Add($sysLabel)
    $script:fontRegistry += @{ Label = $sysLabel; Size = 9; Bold = $false }
    $hintLabel = New-Object System.Windows.Forms.Label
    $hintLabel.Dock = [System.Windows.Forms.DockStyle]::Right
    $hintLabel.AutoSize = $true
    $hintLabel.Font = New-Object System.Drawing.Font('Segoe UI', 9)
    $hintLabel.ForeColor = $palette.Fraco
    $hintLabel.Text = 'P pausa  |  C copia  |  M compacto  |  ESC fecha'
    $statusPanel.Controls.Add($hintLabel)
    $script:fontRegistry += @{ Label = $hintLabel; Size = 9; Bold = $false }

    # -- Fechar, bandeja e "sempre por cima" -------------------
    # -- Resumo da sessao e recordes (itens 13 e 23) ------------
    # Grava uma vez so ao fechar (a trava $script:sessionSaved
    # evita gravar duas vezes, pois o fechar passa por aqui e pelo
    # evento FormClosed). O jogo da sessao e o mais jogado (o que
    # tem mais amostras de FPS); sem jogo, fica vazio.
    function Save-SessionData {
        if ($script:sessionSaved) { return }
        $script:sessionSaved = $true
        try { Stop-LocalWebServer } catch { Write-PanelLog ('Erro ao parar o servidor web: ' + $_.Exception.Message) }
        $durationMin = [int][math]::Round(((Get-Date) - $script:sessionStart).TotalMinutes)
        $mostPlayed = ''
        $mostCount = 0
        $allFps = @()
        foreach ($entry in $script:gameFps.GetEnumerator()) {
            $allFps += @($entry.Value)
            if ($entry.Value.Count -gt $mostCount) { $mostCount = $entry.Value.Count; $mostPlayed = $entry.Key }
        }
        $fpsMedio = $null
        if ($allFps.Count -gt 0) {
            $fpsMedio = [int][math]::Round(($allFps | Measure-Object -Average).Average)
        }
        $gb = $null
        if ($null -ne $sync.Network -and $null -ne $sync.Network.SessionTotalGB) {
            $gb = [double]$sync.Network.SessionTotalGB
        }
        try {
            $summary = [pscustomobject]@{
                Data = (Get-Date -Format 'yyyy-MM-dd HH:mm')
                DuracaoMinutos = $durationMin
                Jogo = $mostPlayed
                PicoCpuTemp = $script:maxCpuTemp
                PicoGpuTemp = $script:maxGpuTemp
                FpsMedio = $fpsMedio
                GbUsados = $gb
            }
            Save-SessionSummary -Path $script:sessionPath -Summary $summary | Out-Null
            Write-PanelLog 'Resumo da sessão salvo.'
        } catch {
            Write-PanelLog ('Não consegui salvar o resumo da sessão: ' + $_.Exception.Message)
        }
        try {
            Update-AllTimeRecords -Path $script:recordsPath -CpuTemp $script:maxCpuTemp -GpuTemp $script:maxGpuTemp -Fps $script:maxFps -CpuLoad $null -GpuLoad $null | Out-Null
        } catch {
            Write-PanelLog ('Não consegui atualizar os recordes: ' + $_.Exception.Message)
        }
    }
    $timer = New-Object System.Windows.Forms.Timer
    $timer.Interval = [int]$cfg.IntervaloMs
    $notifyIcon = $null
    function Close-App {
        Save-SessionData
        Stop-BackgroundReading
        try { $timer.Stop() } catch { Write-PanelLog ('Erro ao parar o timer: ' + $_.Exception.Message) }
        if ($null -ne $notifyIcon) {
            try { $notifyIcon.Visible = $false; $notifyIcon.Dispose() } catch { Write-PanelLog ('Erro ao remover o ícone da bandeja: ' + $_.Exception.Message) }
        }
        $form.Close()
    }
    $ctxMenu = New-Object System.Windows.Forms.ContextMenuStrip
    $mnuTopMost = $ctxMenu.Items.Add('Sempre por cima')
    $mnuTopMost.CheckOnClick = $true
    $mnuTopMost.Checked = $true
    $mnuTopMost.add_Click({
        $form.TopMost = $mnuTopMost.Checked
        Write-PanelLog ('Sempre por cima: ' + $(if ($mnuTopMost.Checked) { 'ligado' } else { 'desligado' }))
    })
    $mnuSettings = $ctxMenu.Items.Add('Configurações...')
    $mnuSettings.add_Click({ Show-SettingsForm })
    $mnuStartup = $ctxMenu.Items.Add('Iniciar com o Windows')
    $mnuStartup.CheckOnClick = $true
    try { $mnuStartup.Checked = Test-StartupEnabled -StartupFolder (Get-StartupFolder) } catch {
        Write-PanelLog ('Não consegui verificar o início com o Windows: ' + $_.Exception.Message)
        $mnuStartup.Checked = $false
    }
    $mnuStartup.add_Click({
        try {
            Set-StartupEnabled -Enabled $mnuStartup.Checked -TargetVbsPath $vbsPath -StartupFolder (Get-StartupFolder)
            Write-PanelLog ('Iniciar com o Windows: ' + $(if ($mnuStartup.Checked) { 'ligado' } else { 'desligado' }))
            $statusLabel.Text = 'Iniciar com o Windows: ' + $(if ($mnuStartup.Checked) { 'ligado' } else { 'desligado' })
        } catch {
            $mnuStartup.Checked = -not $mnuStartup.Checked
            [System.Windows.Forms.MessageBox]::Show($_.Exception.Message, 'Painel de Sensores', 'OK', 'Error') | Out-Null
            Write-PanelLog ('Erro no início com o Windows: ' + $_.Exception.Message)
        }
    })
    [void]$ctxMenu.Items.Add('-')
    $mnuCompact = $ctxMenu.Items.Add('Modo compacto')
    $mnuCompact.CheckOnClick = $true
    $mnuCompact.add_Click({ Toggle-CompactMode -Enable $mnuCompact.Checked })
    $mnuCopy = $ctxMenu.Items.Add('Copiar resumo')
    $mnuCopy.add_Click({ Copy-Summary })
    $mnuLastSession = $ctxMenu.Items.Add('Ver último resumo')
    $mnuLastSession.add_Click({ Show-LastSessionForm })
    $mnuHelp = $ctxMenu.Items.Add('Ajuda: o que significa cada número')
    $mnuHelp.add_Click({ Show-HelpForm })
    [void]$ctxMenu.Items.Add('-')
    $mnuClose = $ctxMenu.Items.Add('Fechar')
    $mnuClose.add_Click({ Close-App })
    $form.ContextMenuStrip = $ctxMenu

    # -- Janela de configurações (item 5 + 17 + 18 + 19) --------
    # Monitor, limites de temperatura, intervalo, "sempre por cima",
    # início com o Windows, tema, letras grandes, intervalo adaptável
    # e servidor web local. Salva no config.json e aplica na hora,
    # sem precisar fechar e abrir o painel.
    function Show-SettingsForm {
        $dlg = New-Object System.Windows.Forms.Form
        $dlg.Text = 'Configurações do Painel'
        $dlg.Size = New-Object System.Drawing.Size(430, 600)
        $dlg.FormBorderStyle = [System.Windows.Forms.FormBorderStyle]::FixedDialog
        $dlg.StartPosition = [System.Windows.Forms.FormStartPosition]::CenterParent
        $dlg.MaximizeBox = $false
        $dlg.MinimizeBox = $false
        $dlg.BackColor = $palette.Fundo
        $dlg.ForeColor = $palette.Texto
        $dlg.Font = New-Object System.Drawing.Font('Segoe UI', 10)
        $y = 16
        function Add-Label($Text, $Top) {
            $l = New-Object System.Windows.Forms.Label
            $l.Text = $Text
            $l.Location = New-Object System.Drawing.Point(16, $Top)
            $l.AutoSize = $true
            $l.ForeColor = $palette.Texto
            $dlg.Controls.Add($l)
            return $l
        }
        Add-Label 'Monitor' $y | Out-Null
        $cmbMonitor = New-Object System.Windows.Forms.ComboBox
        $cmbMonitor.DropDownStyle = [System.Windows.Forms.ComboBoxStyle]::DropDownList
        $cmbMonitor.Location = New-Object System.Drawing.Point(16, ($y + 22))
        $cmbMonitor.Size = New-Object System.Drawing.Size(380, 24)
        $dlgScreens = [System.Windows.Forms.Screen]::AllScreens
        $selectedIndex = 0
        for ($i = 0; $i -lt $dlgScreens.Count; $i++) {
            $s = $dlgScreens[$i]
            $kind = if ($s.Primary) { 'Principal' } else { 'Secundário' }
            [void]$cmbMonitor.Items.Add(('{0} - {1}x{2} em ({3},{4}) - {5}' -f $kind, $s.Bounds.Width, $s.Bounds.Height, $s.Bounds.X, $s.Bounds.Y, $s.DeviceName))
            if ($s.DeviceName -eq $targetScreen.DeviceName) { $selectedIndex = $i }
        }
        $cmbMonitor.SelectedIndex = $selectedIndex
        $dlg.Controls.Add($cmbMonitor)
        $y = 84
        Add-Label 'Aviso de temperatura (°C)' $y | Out-Null
        $numAviso = New-Object System.Windows.Forms.NumericUpDown
        $numAviso.Minimum = 40; $numAviso.Maximum = 95; $numAviso.Value = $script:baseWarnTemp
        $numAviso.Location = New-Object System.Drawing.Point(16, ($y + 22))
        $numAviso.Size = New-Object System.Drawing.Size(120, 24)
        $dlg.Controls.Add($numAviso)
        Add-Label 'Crítico (°C)' 140 | Out-Null
        $numCritico = New-Object System.Windows.Forms.NumericUpDown
        $numCritico.Minimum = 41; $numCritico.Maximum = 110; $numCritico.Value = $script:baseCritTemp
        $numCritico.Location = New-Object System.Drawing.Point(16, 162)
        $numCritico.Size = New-Object System.Drawing.Size(120, 24)
        $dlg.Controls.Add($numCritico)
        Add-Label 'Atualizar a cada (ms, 500 a 5000)' 196 | Out-Null
        $numIntervalo = New-Object System.Windows.Forms.NumericUpDown
        $numIntervalo.Minimum = 500; $numIntervalo.Maximum = 5000; $numIntervalo.Increment = 100
        $numIntervalo.Value = $script:baseInterval
        $numIntervalo.Location = New-Object System.Drawing.Point(16, 218)
        $numIntervalo.Size = New-Object System.Drawing.Size(120, 24)
        $dlg.Controls.Add($numIntervalo)
        $chkAdaptivo = New-Object System.Windows.Forms.CheckBox
        $chkAdaptivo.Text = 'Intervalo adaptável (2 s sem jogo e com tudo estável)'
        $chkAdaptivo.Checked = [bool]$cfg.IntervaloAdaptavel
        $chkAdaptivo.Location = New-Object System.Drawing.Point(16, 250)
        $chkAdaptivo.AutoSize = $true
        $chkAdaptivo.ForeColor = $palette.Texto
        $dlg.Controls.Add($chkAdaptivo)
        Add-Label 'Tema' 282 | Out-Null
        $cmbTema = New-Object System.Windows.Forms.ComboBox
        $cmbTema.DropDownStyle = [System.Windows.Forms.ComboBoxStyle]::DropDownList
        $cmbTema.Location = New-Object System.Drawing.Point(16, 304)
        $cmbTema.Size = New-Object System.Drawing.Size(200, 24)
        [void]$cmbTema.Items.Add('Escuro')
        [void]$cmbTema.Items.Add('Claro')
        [void]$cmbTema.Items.Add('Daltonico')
        $cmbTema.SelectedItem = $script:currentTema
        $dlg.Controls.Add($cmbTema)
        $chkFontes = New-Object System.Windows.Forms.CheckBox
        $chkFontes.Text = 'Letras grandes (+20%)'
        $chkFontes.Checked = ($script:fontScale -gt 1)
        $chkFontes.Location = New-Object System.Drawing.Point(16, 338)
        $chkFontes.AutoSize = $true
        $chkFontes.ForeColor = $palette.Texto
        $dlg.Controls.Add($chkFontes)
        $chkWeb = New-Object System.Windows.Forms.CheckBox
        $chkWeb.Text = 'Ver no celular/navegador (servidor local, sem senha)'
        $chkWeb.Checked = [bool]$cfg.ServidorWeb.Ativo
        $chkWeb.Location = New-Object System.Drawing.Point(16, 366)
        $chkWeb.AutoSize = $true
        $chkWeb.ForeColor = $palette.Texto
        $dlg.Controls.Add($chkWeb)
        Add-Label 'Porta do servidor web' 394 | Out-Null
        $numPorta = New-Object System.Windows.Forms.NumericUpDown
        $numPorta.Minimum = 1024; $numPorta.Maximum = 65535; $numPorta.Value = [int]$cfg.ServidorWeb.Porta
        $numPorta.Location = New-Object System.Drawing.Point(16, 416)
        $numPorta.Size = New-Object System.Drawing.Size(120, 24)
        $dlg.Controls.Add($numPorta)
        $chkTopMost = New-Object System.Windows.Forms.CheckBox
        $chkTopMost.Text = 'Sempre por cima'
        $chkTopMost.Checked = $form.TopMost
        $chkTopMost.Location = New-Object System.Drawing.Point(16, 452)
        $chkTopMost.AutoSize = $true
        $chkTopMost.ForeColor = $palette.Texto
        $dlg.Controls.Add($chkTopMost)
        $chkStartup = New-Object System.Windows.Forms.CheckBox
        $chkStartup.Text = 'Iniciar com o Windows'
        try { $chkStartup.Checked = Test-StartupEnabled -StartupFolder (Get-StartupFolder) } catch { $chkStartup.Checked = $false }
        $chkStartup.Location = New-Object System.Drawing.Point(16, 480)
        $chkStartup.AutoSize = $true
        $chkStartup.ForeColor = $palette.Texto
        $dlg.Controls.Add($chkStartup)
        $btnOk = New-Object System.Windows.Forms.Button
        $btnOk.Text = 'Salvar'
        $btnOk.DialogResult = [System.Windows.Forms.DialogResult]::OK
        $btnOk.Location = New-Object System.Drawing.Point(220, 522)
        $btnOk.Size = New-Object System.Drawing.Size(90, 28)
        $dlg.Controls.Add($btnOk)
        $btnCancel = New-Object System.Windows.Forms.Button
        $btnCancel.Text = 'Cancelar'
        $btnCancel.DialogResult = [System.Windows.Forms.DialogResult]::Cancel
        $btnCancel.Location = New-Object System.Drawing.Point(318, 522)
        $btnCancel.Size = New-Object System.Drawing.Size(90, 28)
        $dlg.Controls.Add($btnCancel)
        $dlg.AcceptButton = $btnOk
        $dlg.CancelButton = $btnCancel
        if ($dlg.ShowDialog($form) -ne [System.Windows.Forms.DialogResult]::OK) { $dlg.Dispose(); return }
        if ($numCritico.Value -le $numAviso.Value) {
            [System.Windows.Forms.MessageBox]::Show('O limite crítico tem que ser maior que o de aviso.', 'Painel de Sensores', 'OK', 'Warning') | Out-Null
            $dlg.Dispose(); return
        }
        try {
            $chosenScreen = $dlgScreens[$cmbMonitor.SelectedIndex]
            $cfg.Monitor.Largura = [int]$chosenScreen.Bounds.Width
            $cfg.Monitor.Altura = [int]$chosenScreen.Bounds.Height
            $cfg.Monitor.Nome = [string]$chosenScreen.DeviceName
            $cfg.Temperatura.Aviso = [int]$numAviso.Value
            $cfg.Temperatura.Critico = [int]$numCritico.Value
            $cfg.IntervaloMs = [int]$numIntervalo.Value
            $cfg.IntervaloAdaptavel = [bool]$chkAdaptivo.Checked
            $cfg.Tema = [string]$cmbTema.SelectedItem
            $cfg.LetrasGrandes = [bool]$chkFontes.Checked
            $cfg.ServidorWeb.Ativo = [bool]$chkWeb.Checked
            $cfg.ServidorWeb.Porta = [int]$numPorta.Value
            Save-PanelConfig -Path $configPath -Config $cfg
            $script:baseWarnTemp = [int]$cfg.Temperatura.Aviso
            $script:baseCritTemp = [int]$cfg.Temperatura.Critico
            $script:baseInterval = [int]$cfg.IntervaloMs
            # Se um perfil de jogo estiver ativo, ele continua
            # valendo; senao, valem os limites novos do config.
            if ($script:activeProfileName) {
                $prof = Get-GameProfile -Profiles $script:profiles -GameName $script:activeProfileName
                if ($prof) {
                    $script:warnTemp = [int]$prof.Aviso
                    $script:critTemp = [int]$prof.Critico
                    $timer.Interval = [int]$prof.IntervaloMs
                } else {
                    $script:activeProfileName = $null
                    $script:warnTemp = $script:baseWarnTemp
                    $script:critTemp = $script:baseCritTemp
                    $timer.Interval = $script:baseInterval
                }
            } else {
                $script:warnTemp = $script:baseWarnTemp
                $script:critTemp = $script:baseCritTemp
                $timer.Interval = $script:baseInterval
            }
            $form.TopMost = $chkTopMost.Checked
            $mnuTopMost.Checked = $chkTopMost.Checked
            Set-StartupEnabled -Enabled $chkStartup.Checked -TargetVbsPath $vbsPath -StartupFolder (Get-StartupFolder)
            $mnuStartup.Checked = $chkStartup.Checked
            $newChoice = Get-TargetScreen -Screens ([System.Windows.Forms.Screen]::AllScreens) -WantW ([int]$cfg.Monitor.Largura) -WantH ([int]$cfg.Monitor.Altura) -WantName ([string]$cfg.Monitor.Nome)
            $script:targetScreen = $newChoice.Screen
            $script:monitorNote = $newChoice.Note
            $form.Bounds = $targetScreen.Bounds
            # Tema e letras grandes aplicados na hora, sem reabrir.
            $script:currentTema = [string]$cfg.Tema
            Apply-Theme (Get-ThemePalette -Tema $script:currentTema -BaseCores $cfg.Cores)
            Set-FontScale $(if ($cfg.LetrasGrandes) { 1.2 } else { 1.0 })
            # Servidor web: liga/desliga conforme a caixa marcada.
            if ($cfg.ServidorWeb.Ativo) {
                Start-LocalWebServer -Port ([int]$cfg.ServidorWeb.Porta) -ListenOnLan ([bool]$cfg.ServidorWeb.EscutarRede)
            } else {
                Stop-LocalWebServer
            }
            Stop-BackgroundReading
            Start-BackgroundReading -ModulePath $modulePath -IntervalMs $timer.Interval
            Write-PanelLog 'Configurações salvas e aplicadas.'
            $statusLabel.Text = 'Configurações salvas.'
        } catch {
            [System.Windows.Forms.MessageBox]::Show($_.Exception.Message, 'Painel de Sensores', 'OK', 'Error') | Out-Null
            Write-PanelLog ('Erro ao salvar as configurações: ' + $_.Exception.Message)
        } finally {
            $dlg.Dispose()
        }
    }

    # -- Janela simples de texto (detalhes, ajuda, resumo) --------
    function Show-TextForm {
        param([string]$Title, [string]$Text, [int]$Width = 380, [int]$Height = 320)
        $dlg = New-Object System.Windows.Forms.Form
        $dlg.Text = $Title
        $dlg.Size = New-Object System.Drawing.Size($Width, $Height)
        $dlg.FormBorderStyle = [System.Windows.Forms.FormBorderStyle]::FixedDialog
        $dlg.StartPosition = [System.Windows.Forms.FormStartPosition]::CenterParent
        $dlg.MaximizeBox = $false
        $dlg.MinimizeBox = $false
        $dlg.BackColor = $palette.Fundo
        $dlg.ForeColor = $palette.Texto
        $box = New-Object System.Windows.Forms.TextBox
        $box.Multiline = $true
        $box.ReadOnly = $true
        $box.ScrollBars = [System.Windows.Forms.ScrollBars]::Vertical
        $box.Dock = [System.Windows.Forms.DockStyle]::Fill
        $box.BackColor = $palette.Cartao
        $box.ForeColor = $palette.Texto
        $box.Font = New-Object System.Drawing.Font('Segoe UI', 10)
        $box.Text = $Text
        $dlg.Controls.Add($box)
        $btn = New-Object System.Windows.Forms.Button
        $btn.Text = 'Fechar'
        $btn.DialogResult = [System.Windows.Forms.DialogResult]::OK
        $btn.Dock = [System.Windows.Forms.DockStyle]::Bottom
        $btn.Height = 32
        $dlg.Controls.Add($btn)
        $dlg.AcceptButton = $btn
        $dlg.ShowDialog($form) | Out-Null
        $dlg.Dispose()
    }

    # -- Detalhes por clique (item 12) ---------------------------
    # Clicar no cartao da CPU mostra temperatura/carga por nucleo
    # (quando o HWiNFO tiver); clicar na GPU mostra hotspot, clock
    # da memoria, ventoinha e potencia. Sem dados, mostra "--" com
    # explicacao, sem erro.
    function Register-CardClick {
        param($Card, [scriptblock]$Action)
        $Card.Add_Click($Action)
        foreach ($child in $Card.Controls) {
            $child.Add_Click($Action)
            foreach ($grand in $child.Controls) {
                $grand.Add_Click($Action)
            }
        }
    }
    function Show-DetailsForm {
        param([string]$Kind)
        $stats = $sync.Stats
        if ($null -eq $stats) {
            Show-TextForm 'Detalhes' 'Ainda carregando os sensores. Tente de novo em 1 segundo.'
            return
        }
        if ($Kind -eq 'CPU') {
            $lines = @()
            $lines += 'CPU: ' + (Get-ShortHardwareName $stats.CpuName)
            $lines += 'Temperatura: ' + $(if ($null -ne $stats.CpuTemp) { "$($stats.CpuTemp)$degC" } else { '--' })
            $lines += 'Carga: ' + $(if ($null -ne $stats.CpuLoad) { "$($stats.CpuLoad)%" } else { '--' })
            $lines += 'Clock: ' + (Format-Clock $stats.CpuClock)
            $lines += 'Ventoinha/potência: ' + (Format-FanPower $stats.CpuFanRpm $stats.CpuFanPct $stats.CpuPowerW)
            $lines += ''
            $lines += 'Por núcleo:'
            if ($null -ne $stats.CpuCoreTemps -and $stats.CpuCoreTemps.Count -gt 0) {
                $loads = @{}
                if ($null -ne $stats.CpuCoreLoads) {
                    foreach ($cl in $stats.CpuCoreLoads) { $loads[[int]$cl.Core] = [int]$cl.Load }
                }
                foreach ($core in $stats.CpuCoreTemps) {
                    $loadText = if ($loads.ContainsKey([int]$core.Core)) { " | $($loads[[int]$core.Core])%" } else { '' }
                    $lines += ('  Núcleo {0}: {1}{2}{3}' -f $core.Core, $core.Temp, $degC, $loadText)
                }
            } else {
                $lines += '  -- (o HWiNFO não informou a temperatura por núcleo.)'
                $lines += '  Para ver, abra o HWiNFO e confira se há sensores "Core #0", "Core #1"...'
            }
            Show-TextForm 'Detalhes da CPU' ($lines -join "`r`n")
        } else {
            $lines = @()
            $lines += 'GPU: ' + (Get-ShortHardwareName $stats.GpuName)
            $lines += 'Temperatura: ' + $(if ($null -ne $stats.GpuTemp) { "$($stats.GpuTemp)$degC" } else { '--' })
            $lines += 'Ponto quente (hotspot): ' + $(if ($null -ne $stats.GpuHotspot) { "$($stats.GpuHotspot)$degC" } else { '-- (o HWiNFO não tem o sensor "GPU Hotspot" nesta placa.)' })
            $lines += 'Carga: ' + $(if ($null -ne $stats.GpuLoad) { "$($stats.GpuLoad)%" } else { '--' })
            $lines += 'Clock: ' + (Format-Clock $stats.GpuClock) + '  |  Memória: ' + (Format-Clock $stats.GpuMemClock)
            $lines += 'VRAM: ' + $(if ($null -ne $stats.GpuVram) { '{0:N2} GB' -f ($stats.GpuVram / 1024) } else { '--' })
            $lines += 'Ventoinha/potência: ' + (Format-FanPower $stats.GpuFanRpm $stats.GpuFanPct $stats.GpuPowerW)
            Show-TextForm 'Detalhes da GPU' ($lines -join "`r`n")
        }
    }

    # -- Ajuda dentro do painel (item 30) ------------------------
    function Show-HelpForm {
        $text = @'
O que significa cada número

Temperatura (°C): o quanto o chip está quente. Verde até o aviso (70°C), âmbar até o crítico (85°C), vermelho acima. Dá para mudar os limites nas configurações.

Carga (%): o quanto o chip está trabalhando. 100% é tudo que ele consegue.

Clock (GHz ou MHz): a velocidade do chip naquele momento. Abaixo de 1000 MHz aparece em MHz (ex: 160 MHz).

Ventoinha (RPM ou %): a velocidade do cooler. Potência (W): quanta energia o chip está puxando.

VRAM: memória da placa de vídeo em uso. RAM: memória do PC em uso.

FPS: quadros por segundo do jogo. Média: a média da sessão. 1% low: o pior 1% dos quadros — se ele é muito menor que a média, o jogo engasga.

Frametime (ms): o tempo de cada quadro. 16 ms = 60 FPS; 7 ms = 140 FPS.

Download/Upload (Mb/s): a velocidade da internet agora. "Usado desde que ligou" (GB): tudo que o PC baixou e enviou desde que ligou.

Ping (ms): o tempo de ida e volta da internet. Menos de 20 ms é ótimo para jogar; acima de 100 ms o jogo atrasa.

Hotspot: o ponto mais quente dentro da GPU. Ele é sempre maior que a temperatura normal — 10 a 15°C a mais é normal.

Disco C: espaço livre do disco do sistema. SSD: temperatura do SSD/NVMe, quando há sensor.

Gargalo: quando aparece "CPU segurando a GPU", a placa de vídeo está esperando o processador; "GPU no limite" é a placa no máximo; "Memória cheia" é a RAM acabando.

Atalhos: P pausa e volta, C copia o resumo, M liga e desliga o modo compacto, ESC fecha.
'@
        Show-TextForm 'Ajuda: o que significa cada número' $text 460 480
    }

    # -- Ver último resumo (item 13) -----------------------------
    function Show-LastSessionForm {
        $last = Get-LastSessionSummary -Path $script:sessionPath
        if ($null -eq $last) {
            Show-TextForm 'Último resumo' 'Ainda não há resumo salvo. Feche o painel uma vez para gerar o primeiro.'
            return
        }
        $lines = @()
        $lines += 'Última sessão: ' + $last.Data
        $lines += 'Duração: ' + $last.DuracaoMinutos + ' minutos'
        if ($last.Jogo) { $lines += 'Jogo: ' + $last.Jogo }
        if ($null -ne $last.PicoCpuTemp) { $lines += 'Pico de temperatura da CPU: ' + $last.PicoCpuTemp + $degC }
        if ($null -ne $last.PicoGpuTemp) { $lines += 'Pico de temperatura da GPU: ' + $last.PicoGpuTemp + $degC }
        if ($null -ne $last.FpsMedio) { $lines += 'FPS médio: ' + $last.FpsMedio }
        if ($null -ne $last.GbUsados) { $lines += 'Internet usada: ' + ('{0:N2} GB' -f [double]$last.GbUsados) }
        Show-TextForm 'Último resumo' ($lines -join "`r`n")
    }

    # -- Copiar resumo (item 25) ---------------------------------
    function Copy-Summary {
        try {
            $stats = $sync.Stats
            $network = $sync.Network
            $game = $script:currentGame
            $ping = $null
            if ($null -ne $stats) { $ping = $stats.PingMs }
            $fpsMedia = $null; $fpsLow = $null
            if ($game -and $script:gameFps.ContainsKey($game)) {
                $fs = Get-FpsStats -Values @($script:gameFps[$game])
                $fpsMedia = $fs.Average; $fpsLow = $fs.OnePercentLow
            }
            $text = Get-SummaryText -Stats $stats -Network $network -GameName $game -PingMs $ping -FpsMedia $fpsMedia -FpsLow $fpsLow
            [System.Windows.Forms.Clipboard]::SetText($text)
            $statusLabel.Text = 'Resumo copiado para a área de transferência.'
            $statusLabel.ForeColor = $palette.Ok
            Write-PanelLog 'Resumo copiado.'
        } catch {
            $statusLabel.Text = 'Não consegui copiar o resumo: ' + $_.Exception.Message
            $statusLabel.ForeColor = $palette.Critico
            Write-PanelLog ('Erro ao copiar o resumo: ' + $_.Exception.Message)
        }
    }

    # -- Modo compacto (item 24) ---------------------------------
    # Esconde o gráfico, os mini-gráficos e a rede; a janela
    # encolhe para só temperaturas + FPS. O mesmo menu (ou a
    # tecla M) volta ao normal.
    function Toggle-CompactMode {
        param([bool]$Enable)
        $script:compactMode = $Enable
        $mnuCompact.Checked = $Enable
        $chart.Visible = -not $Enable
        foreach ($c in @($cpuSparkTemp, $cpuSparkLoad, $gpuSparkTemp, $gpuSparkLoad, $ramSpark,
            $cpuSparkTempCap, $cpuSparkLoadCap, $gpuSparkTempCap, $gpuSparkLoadCap, $ramSparkCap)) {
            if ($null -ne $c) { $c.Visible = -not $Enable }
        }
        foreach ($c in @($downCap, $downValue, $upCap, $upValue, $sessionCap, $sessionValue, $sessionDetail)) {
            if ($null -ne $c) { $c.Visible = -not $Enable }
        }
        if ($Enable) {
            $main.RowStyles[1].SizeType = [System.Windows.Forms.SizeType]::Absolute
            $main.RowStyles[1].Height = 0
            $main.RowStyles[0].SizeType = [System.Windows.Forms.SizeType]::Percent
            $main.RowStyles[0].Height = 100
            $form.Size = New-Object System.Drawing.Size($targetScreen.Bounds.Width, [int]($targetScreen.Bounds.Height * 0.55))
            $form.Location = $targetScreen.Bounds.Location
        } else {
            $main.RowStyles[1].SizeType = [System.Windows.Forms.SizeType]::Percent
            $main.RowStyles[1].Height = 21
            $main.RowStyles[0].SizeType = [System.Windows.Forms.SizeType]::Percent
            $main.RowStyles[0].Height = 72
            $form.Bounds = $targetScreen.Bounds
        }
        foreach ($card in @($cpuCard, $gpuCard, $ramCard, $perfCard)) { Apply-Relative $card }
        Write-PanelLog ('Modo compacto: ' + $(if ($Enable) { 'ligado' } else { 'desligado' }))
    }

    # -- Pausa (tecla P, item 26) --------------------------------
    function Toggle-Pause {
        if ($script:paused) {
            $script:paused = $false
            Start-BackgroundReading -ModulePath $modulePath -IntervalMs $timer.Interval
            $timer.Start()
            $statusLabel.Text = 'Atualização retomada.'
            $statusLabel.ForeColor = $palette.Fraco
        } else {
            $script:paused = $true
            Stop-BackgroundReading
            $timer.Stop()
            $statusLabel.Text = 'Pausado — pressione P para voltar.'
            $statusLabel.ForeColor = $palette.Aviso
        }
        Write-PanelLog ('Pausa: ' + $(if ($script:paused) { 'pausado' } else { 'retomado' }))
    }

    # -- Servidor web local (item 19) ----------------------------
    # Pagina simples em http://localhost:PORTA que mostra os mesmos
    # numeros do painel e atualiza a cada 2 s. Desligado por padrao.
    # Sem senha e so na rede de casa: nao abra a porta no roteador.
    # Se "escutar na rede" estiver ligado e o Windows nao deixar
    # (precisa de administrador), cai sozinho para localhost.
    $script:webPowerShell = $null
    $script:webRunspace = $null
    $script:webHandle = $null
    $script:webRunning = $false
    function Start-LocalWebServer {
        param([int]$Port = 8080, [bool]$ListenOnLan = $false)
        Stop-LocalWebServer
        $prefix = if ($ListenOnLan) { "http://+:$Port/" } else { "http://localhost:$Port/" }
        $script:webRunspace = [runspacefactory]::CreateRunspace()
        $script:webRunspace.Open()
        $script:webPowerShell = [powershell]::Create()
        $script:webPowerShell.Runspace = $script:webRunspace
        $webScript = @'
param($Prefix, $Sync)
$listener = New-Object System.Net.HttpListener
$listener.Prefixes.Add($Prefix)
$Sync.WebListener = $listener
try {
    $listener.Start()
    $Sync.WebError = ''
} catch {
    try {
        $listener.Prefixes.Clear()
        $listener.Prefixes.Add($Prefix -replace '\+', 'localhost')
        $listener.Start()
        $Sync.WebError = 'Sem permissão para a rede: servindo só neste PC (localhost).'
    } catch {
        $Sync.WebError = $_.Exception.Message
        return
    }
}
while ($Sync.WebRunning) {
    try {
        $ctx = $listener.GetContext()
    } catch {
        break
    }
    try {
        $s = $Sync.Stats; $n = $Sync.Network
        $deg = [char]176 + 'C'
        $game = ''
        if ($null -ne $s -and $s.GameName) { $game = $s.GameName }
        $cpu = '--'; $gpu = '--'; $fps = 'SEM JOGO'; $ram = '--'; $gb = '--'; $ping = '--'
        if ($null -ne $s) {
            if ($null -ne $s.CpuTemp) { $cpu = "$($s.CpuTemp)$deg ($($s.CpuLoad)%)" }
            if ($null -ne $s.GpuTemp) { $gpu = "$($s.GpuTemp)$deg ($($s.GpuLoad)%)" }
            if ($null -ne $s.Fps -and $s.Fps -gt 0) { $fps = "$($s.Fps) FPS" }
            if ($null -ne $s.RamUsedGB) { $ram = "$($s.RamUsedGB) / $($s.RamTotalGB) GB" }
        }
        if ($null -ne $n -and $null -ne $n.SessionTotalGB) { $gb = "$($n.SessionTotalGB) GB" }
        if ($null -ne $s -and $null -ne $s.PingMs) { $ping = "$($s.PingMs) ms" }
        $html = "<!DOCTYPE html><html><head><meta charset='utf-8'><meta http-equiv='refresh' content='2'><title>Painel de Sensores</title><style>body{background:#0B0B10;color:#E9EFF6;font-family:Segoe UI,Arial,sans-serif;padding:20px}h1{font-size:22px}div{font-size:18px;margin:8px 0}.fraco{color:#778696;font-size:14px}</style></head><body><h1>Painel de Sensores</h1><div>Jogo: $game</div><div>CPU: $cpu</div><div>GPU: $gpu</div><div>FPS: $fps</div><div>RAM: $ram</div><div>Internet desde que ligou: $gb</div><div>Ping: $ping</div><p class='fraco'>Atualiza a cada 2 s. Servidor local, sem senha: so funciona na rede de casa.</p></body></html>"
        $bytes = [System.Text.Encoding]::UTF8.GetBytes($html)
        $ctx.Response.ContentType = 'text/html; charset=utf-8'
        $ctx.Response.ContentLength64 = $bytes.Length
        $ctx.Response.OutputStream.Write($bytes, 0, $bytes.Length)
        $ctx.Response.OutputStream.Close()
    } catch {
        try { $ctx.Response.StatusCode = 500; $ctx.Response.Close() } catch {
            $Sync.WebError = $_.Exception.Message
        }
    }
}
try { $listener.Stop() } catch {
    $Sync.WebError = $_.Exception.Message
}
'@
        $sync.WebRunning = $true
        [void]$script:webPowerShell.AddScript($webScript).AddParameter('Prefix', $prefix).AddParameter('Sync', $sync)
        $script:webHandle = $script:webPowerShell.BeginInvoke()
        $script:webRunning = $true
        Write-PanelLog ("Servidor web local ligado em $prefix")
        # Mostra o IP da rede no log, para abrir no celular.
        try {
            $lanIp = @([System.Net.Dns]::GetHostAddresses([System.Net.Dns]::GetHostName()) |
                Where-Object { $_.AddressFamily -eq [System.Net.Sockets.AddressFamily]::InterNetwork -and -not [System.Net.IPAddress]::IsLoopback($_) } |
                Select-Object -First 1 | ForEach-Object { $_.IPAddressToString })
            if ($lanIp) {
                Write-PanelLog ("Servidor web: no celular, abra http://{0}:{1} (mesma Wi-Fi)." -f $lanIp, $Port)
            }
        } catch {
            Write-PanelLog ('Não consegui descobrir o IP da rede: ' + $_.Exception.Message)
        }
    }
    function Stop-LocalWebServer {
        if (-not $script:webRunning) { return }
        $script:webRunning = $false
        try { $sync.WebRunning = $false } catch { Write-PanelLog ('Erro ao parar o servidor web: ' + $_.Exception.Message) }
        try {
            if ($null -ne $sync.WebListener) { $sync.WebListener.Stop(); $sync.WebListener = $null }
        } catch { Write-PanelLog ('Erro ao parar o servidor web: ' + $_.Exception.Message) }
        try {
            if ($null -ne $script:webPowerShell) { $script:webPowerShell.Stop(); $script:webPowerShell.Dispose(); $script:webPowerShell = $null }
        } catch { Write-PanelLog ('Erro ao parar o servidor web: ' + $_.Exception.Message) }
        try {
            if ($null -ne $script:webRunspace) { $script:webRunspace.Close(); $script:webRunspace.Dispose(); $script:webRunspace = $null }
        } catch { Write-PanelLog ('Erro ao fechar o servidor web: ' + $_.Exception.Message) }
    }

    Register-CardClick $cpuCard { Show-DetailsForm 'CPU' }
    Register-CardClick $gpuCard { Show-DetailsForm 'GPU' }
    try {
        $notifyIcon = New-Object System.Windows.Forms.NotifyIcon
        $notifyIcon.Icon = [System.Drawing.Icon]::ExtractAssociatedIcon((Get-Process -Id $PID).Path)
        $notifyIcon.Text = 'Painel de Sensores'
        $notifyIcon.ContextMenuStrip = $ctxMenu
        $notifyIcon.Visible = $true
        $notifyIcon.add_DoubleClick({ $form.Visible = $true; $form.Activate() })
    } catch {
        Write-PanelLog ('Sem ícone na bandeja: ' + $_.Exception.Message)
        $notifyIcon = $null
    }
    $form.KeyPreview = $true
    # Atalhos (item 26): P pausa/retoma, C copia o resumo, M alterna
    # o modo compacto, ESC fecha. Mostrados na dica da barra de status.
    $form.Add_KeyDown({
        switch ($_.KeyCode) {
            ([System.Windows.Forms.Keys]::Escape) { Close-App }
            ([System.Windows.Forms.Keys]::P) { Toggle-Pause }
            ([System.Windows.Forms.Keys]::C) { Copy-Summary }
            ([System.Windows.Forms.Keys]::M) { Toggle-CompactMode -Enable (-not $script:compactMode) }
        }
    })
    $form.Add_DoubleClick({ Close-App })
    $form.Add_FormClosed({
        Stop-BackgroundReading
        try { $timer.Stop(); $timer.Dispose() } catch { Write-PanelLog ('Erro ao fechar: ' + $_.Exception.Message) }
        if ($null -ne $notifyIcon) {
            try { $notifyIcon.Visible = $false; $notifyIcon.Dispose() } catch { Write-PanelLog ('Erro ao remover o ícone da bandeja: ' + $_.Exception.Message) }
        }
    })

    # -- Atualização (1 s) -------------------------------------
    # O timer só lê o último resultado do runspace. Se ainda não
    # houver resultado, mostra "carregando..."; se o resultado
    # estiver velho (mais de 3 s), mostra "atualizando..." e mantém
    # os valores antigos na tela, sem congelar.
    $update = {
        try {
            if ($null -eq $sync.Stats) {
                $statusLabel.Text = 'Carregando sensores...'
                $statusLabel.ForeColor = $palette.Fraco
                return
            }
            $stats = $sync.Stats
            $network = $sync.Network
            $stale = ((Get-Date) - $sync.Updated).TotalSeconds -gt 3

            # -- Jogo e perfil por jogo (itens 11 e 28) ------------
            # O nome vem do RTSS (ou do processo com mais GPU). Quando
            # o jogo muda, procura um perfil em profiles.json e aplica
            # os limites dele; quando o jogo fecha, volta ao normal.
            $gameName = ''
            if ($null -ne $stats.GameName) { $gameName = [string]$stats.GameName }
            if ($gameName -ne $script:currentGame) {
                $script:currentGame = $gameName
                if ($gameName) {
                    if (-not $script:gameFps.ContainsKey($gameName)) {
                        $script:gameFps[$gameName] = New-Object 'System.Collections.Generic.List[double]'
                    }
                    $profile = Get-GameProfile -Profiles $script:profiles -GameName $gameName
                    if ($profile) {
                        $script:activeProfileName = $gameName
                        $script:warnTemp = [int]$profile.Aviso
                        $script:critTemp = [int]$profile.Critico
                        $timer.Interval = [int]$profile.IntervaloMs
                        Write-PanelLog ("Perfil do jogo aplicado: $gameName (aviso $($profile.Aviso)°C, crítico $($profile.Critico)°C).")
                    }
                } elseif ($script:activeProfileName) {
                    $script:activeProfileName = $null
                    $script:warnTemp = $script:baseWarnTemp
                    $script:critTemp = $script:baseCritTemp
                    $timer.Interval = $script:baseInterval
                    Write-PanelLog 'Perfil do jogo revertido: limites normais de volta.'
                }
            }

            if ($cpuTitle.Text -ne $stats.CpuName) { $cpuTitle.Text = Get-ShortHardwareName $stats.CpuName }
            if ($gpuTitle.Text -ne $stats.GpuName) { $gpuTitle.Text = Get-ShortHardwareName $stats.GpuName }
            $perfTitleText = if ($gameName) { 'DESEMPENHO · ' + $gameName } else { 'DESEMPENHO' }
            if ($perfTitle.Text -ne $perfTitleText) { $perfTitle.Text = $perfTitleText }

            $cpuState = Get-TemperatureState -Temp $stats.CpuTemp -Aviso $warnTemp -Critico $critTemp
            $gpuState = Get-TemperatureState -Temp $stats.GpuTemp -Aviso $warnTemp -Critico $critTemp
            $cpuTemp.Text = if ($null -ne $stats.CpuTemp) { "$($stats.CpuTemp)$degC" } else { 'N/D' }
            $cpuTemp.ForeColor = Get-StateColor $cpuState
            $cpuSparkTemp.Tag.LineColor = Get-StateColor $cpuState
            $gpuTemp.Text = if ($null -ne $stats.GpuTemp) { "$($stats.GpuTemp)$degC" } else { 'N/D' }
            $gpuTemp.ForeColor = Get-StateColor $gpuState
            $gpuSparkTemp.Tag.LineColor = Get-StateColor $gpuState

            $cpuLoad.Text = if ($null -ne $stats.CpuLoad) { "$($stats.CpuLoad)%" } else { '--%' }
            $gpuLoad.Text = if ($null -ne $stats.GpuLoad) { "$($stats.GpuLoad)%" } else { '--%' }
            $cpuClock.Text = 'CLOCK  ' + (Format-Clock $stats.CpuClock)
            $gpuClock.Text = 'CLOCK  ' + (Format-Clock $stats.GpuClock)
            $gpuVram.Text = if ($null -ne $stats.GpuVram) { 'VRAM  {0:N2} GB' -f ($stats.GpuVram / 1024) } else { 'VRAM  --' }
            # Ponto quente (item 14): cor de aviso propria; sem sensor,
            # mostra "--" sem erro.
            $gpuHotspot.Text = if ($null -ne $stats.GpuHotspot) { 'HOTSPOT ' + $stats.GpuHotspot + $degC } else { 'HOTSPOT --' }
            $gpuHotspot.ForeColor = if ($null -ne $stats.GpuHotspot -and $stats.GpuHotspot -ge $critTemp) {
                $palette.Critico
            } elseif ($null -ne $stats.GpuHotspot -and $stats.GpuHotspot -ge $warnTemp) {
                $palette.Aviso
            } else {
                $palette.Fraco
            }
            $cpuExtra.Text = Format-FanPower $stats.CpuFanRpm $stats.CpuFanPct $stats.CpuPowerW
            $gpuExtra.Text = Format-FanPower $stats.GpuFanRpm $stats.GpuFanPct $stats.GpuPowerW
            Set-Bar $cpuBar $stats.CpuLoad
            Set-Bar $gpuBar $stats.GpuLoad

            # -- Alertas (item 7) --------------------------------
            # Dispara uma vez quando passa do crítico e só volta a
            # disparar depois de cair abaixo do aviso (histerese).
            # Enquanto estiver em alerta, a faixa do cartão pisca.
            $script:blinkOn = -not $script:blinkOn
            if ($null -ne $stats.CpuTemp -and $stats.CpuTemp -ge $critTemp -and -not $script:cpuAlertActive) {
                $script:cpuAlertActive = $true
                Write-PanelLog ('ALERTA: CPU chegou a {0}°C (limite crítico {1}°C).' -f $stats.CpuTemp, $critTemp)
            } elseif ($null -ne $stats.CpuTemp -and $stats.CpuTemp -lt $warnTemp -and $script:cpuAlertActive) {
                $script:cpuAlertActive = $false
                Write-PanelLog ('CPU voltou ao normal: {0}°C.' -f $stats.CpuTemp)
            }
            if ($null -ne $stats.GpuTemp -and $stats.GpuTemp -ge $critTemp -and -not $script:gpuAlertActive) {
                $script:gpuAlertActive = $true
                Write-PanelLog ('ALERTA: GPU chegou a {0}°C (limite crítico {1}°C).' -f $stats.GpuTemp, $critTemp)
            } elseif ($null -ne $stats.GpuTemp -and $stats.GpuTemp -lt $warnTemp -and $script:gpuAlertActive) {
                $script:gpuAlertActive = $false
                Write-PanelLog ('GPU voltou ao normal: {0}°C.' -f $stats.GpuTemp)
            }
            if ($script:cpuAlertActive) {
                $cpuCard.Tag.Strip.BackColor = if ($script:blinkOn) { $palette.Critico } else { $palette.Cartao }
            } else {
                $cpuCard.Tag.Strip.BackColor = $cpuCard.Tag.Accent
            }
            if ($script:gpuAlertActive) {
                $gpuCard.Tag.Strip.BackColor = if ($script:blinkOn) { $palette.Critico } else { $palette.Cartao }
            } else {
                $gpuCard.Tag.Strip.BackColor = $gpuCard.Tag.Accent
            }

            Update-MinMax $stats.CpuTemp ([ref]$script:minCpuTemp) ([ref]$script:maxCpuTemp)
            Update-MinMax $stats.GpuTemp ([ref]$script:minGpuTemp) ([ref]$script:maxGpuTemp)
            $cpuMinMax.Text = if ($null -ne $script:minCpuTemp) {
                'MÍN {0}° | MÁX {1}°' -f $script:minCpuTemp, $script:maxCpuTemp
            } else { 'MÍN --° | MÁX --°' }
            $gpuMinMax.Text = if ($null -ne $script:minGpuTemp) {
                'MÍN {0}° | MÁX {1}°' -f $script:minGpuTemp, $script:maxGpuTemp
            } else { 'MÍN --° | MÁX --°' }

            $ramPct.Text = if ($null -ne $stats.RamPercent) { "$($stats.RamPercent)%" } else { '--%' }
            $ramUsed.Text = if ($null -ne $stats.RamUsedGB) {
                '{0:N1} / {1:N1} GB' -f $stats.RamUsedGB, $stats.RamTotalGB
            } else { '-- / -- GB' }
            Set-Bar $ramBar $stats.RamPercent
            # Disco (item 15): espaco livre do C: e temperatura do SSD.
            if ($null -ne $stats.DiskFreeGB) {
                $diskText = 'DISCO C: {0:N0} GB livres de {1:N0} GB' -f $stats.DiskFreeGB, $stats.DiskTotalGB
                if ($null -ne $stats.SsdTemp) { $diskText += '  |  SSD ' + $stats.SsdTemp + $degC }
                $diskLabel.Text = $diskText
            } else {
                $diskLabel.Text = 'DISCO C: -- GB livres'
            }

            $hasGame = ($null -ne $stats.Fps -and $stats.Fps -gt 0)
            # FPS por jogo na sessao (item 11): media e 1% low sao do
            # jogo atual, nao misturados com outro jogo.
            if ($hasGame -and $gameName -and $script:gameFps.ContainsKey($gameName)) {
                $gameList = $script:gameFps[$gameName]
                $gameList.Add([double]$stats.Fps)
                while ($gameList.Count -gt 600) { $gameList.RemoveAt(0) }
            }
            $fpsBigSize = [int][math]::Round(44 * $script:fontScale)
            $fpsSmallSize = [int][math]::Round(20 * $script:fontScale)
            if ($hasGame) {
                if ($fpsValue.Text -ne [string]$stats.Fps -or $fpsValue.Font.Size -ne $fpsBigSize) {
                    $fpsValue.Font = New-Object System.Drawing.Font('Segoe UI', $fpsBigSize, [System.Drawing.FontStyle]::Bold)
                }
                $fpsValue.Text = [string]$stats.Fps
            } else {
                if ($fpsValue.Text -ne 'SEM JOGO') {
                    $fpsValue.Font = New-Object System.Drawing.Font('Segoe UI', $fpsSmallSize, [System.Drawing.FontStyle]::Bold)
                    $fpsValue.Text = 'SEM JOGO'
                }
            }
            # Sem casa decimal a partir de 10 ms ("14 ms" em vez de
            # "14.1 ms"): o texto cabia cortado na largura do cartao.
            $frametime.Text = if ($null -ne $stats.Frametime) {
                if ($stats.Frametime -ge 10) { "{0:N0} ms" -f $stats.Frametime }
                else { "{0:N1} ms" -f $stats.Frametime }
            } else { '-- ms' }
            if ($hasGame -and ($null -eq $script:maxFps -or $stats.Fps -gt $script:maxFps)) {
                $script:maxFps = $stats.Fps
            }
            $fpsStats.Text = if ($hasGame) {
                if ($gameName -and $script:gameFps.ContainsKey($gameName)) {
                    $fs = Get-FpsStats -Values @($script:gameFps[$gameName])
                } else {
                    $fpsValues = @($script:fpsHistory | Where-Object { $null -ne $_.Value } | ForEach-Object { $_.Value })
                    $fpsValues += $stats.Fps
                    $fs = Get-FpsStats -Values $fpsValues
                }
                'MÉDIA {0} | 1% LOW {1} | REC {2}' -f $fs.Average, $fs.OnePercentLow, $script:maxFps
            } elseif ($null -ne $script:maxFps) {
                'RECORDE DA SESSÃO: {0} FPS' -f $script:maxFps
            } else {
                'RECORDE DA SESSÃO: -- FPS'
            }
            $downValue.Text = if ($null -ne $network -and $null -ne $network.DownloadMbps) {
                '{0:N2} Mb/s' -f $network.DownloadMbps
            } else { 'N/D' }
            $upValue.Text = if ($null -ne $network -and $null -ne $network.UploadMbps) {
                '{0:N2} Mb/s' -f $network.UploadMbps
            } else { 'N/D' }
            if ($null -ne $network -and $null -ne $network.SessionTotalGB) {
                $sessionValue.Text = ('{0:N2} GB' -f $network.SessionTotalGB)
                $sessionDetail.Text = ('↓ {0:N2} GB | ↑ {1:N2} GB' -f $network.SessionDownloadGB, $network.SessionUploadGB)
            } else {
                $sessionValue.Text = '-- GB'
                $sessionDetail.Text = ''
            }
            # Ping (item 16): "--" sem internet.
            $pingLabel.Text = if ($null -ne $stats.PingMs) { 'PING ' + $stats.PingMs + ' ms' } else { 'PING -- ms' }

            Add-History $script:cpuTempHistory $stats.CpuTemp
            Add-History $script:cpuLoadHistory $stats.CpuLoad
            Add-History $script:gpuTempHistory $stats.GpuTemp
            Add-History $script:gpuLoadHistory $stats.GpuLoad
            Add-History $script:ramHistory $stats.RamPercent
            $now = Get-Date
            $sampleFps = if ($null -ne $stats.Fps -and $stats.Fps -gt 0) { [double]$stats.Fps } else { $null }
            $script:fpsHistory.Add([pscustomobject]@{ Time = $now; Value = $sampleFps })
            $cutoff = $now.AddSeconds(-$fpsSeconds)
            while ($script:fpsHistory.Count -gt 0 -and $script:fpsHistory[0].Time -lt $cutoff) {
                $script:fpsHistory.RemoveAt(0)
            }
            $cpuSparkTemp.Invalidate(); $cpuSparkLoad.Invalidate()
            $gpuSparkTemp.Invalidate(); $gpuSparkLoad.Invalidate()
            $ramSpark.Invalidate(); $chart.Invalidate()

            # -- Tendência, gargalo, recordes (itens 21, 22 e 23) --
            $script:tempTrendSamples.Add([pscustomobject]@{ Time = $now; CpuTemp = $stats.CpuTemp; GpuTemp = $stats.GpuTemp })
            $trendCutoff = $now.AddSeconds(-15)
            while ($script:tempTrendSamples.Count -gt 0 -and $script:tempTrendSamples[0].Time -lt $trendCutoff) {
                $script:tempTrendSamples.RemoveAt(0)
            }
            $cpuTrendSamples = @($script:tempTrendSamples | Where-Object { $null -ne $_.CpuTemp } | ForEach-Object { [pscustomobject]@{ Time = $_.Time; Value = $_.CpuTemp } })
            $gpuTrendSamples = @($script:tempTrendSamples | Where-Object { $null -ne $_.GpuTemp } | ForEach-Object { [pscustomobject]@{ Time = $_.Time; Value = $_.GpuTemp } })
            $cpuRising = Get-TemperatureTrend -Samples $cpuTrendSamples -Aviso $warnTemp
            $gpuRising = Get-TemperatureTrend -Samples $gpuTrendSamples -Aviso $warnTemp
            if ($cpuRising -and -not $script:trendWarnedCpu) {
                $script:trendWarnedCpu = $true
                Write-PanelLog 'CPU subindo rápido.'
            } elseif (-not $cpuRising) {
                $script:trendWarnedCpu = $false
            }
            if ($gpuRising -and -not $script:trendWarnedGpu) {
                $script:trendWarnedGpu = $true
                Write-PanelLog 'GPU subindo rápido.'
            } elseif (-not $gpuRising) {
                $script:trendWarnedGpu = $false
            }
            $bottleneck = Get-Bottleneck -CpuLoad $stats.CpuLoad -GpuLoad $stats.GpuLoad -RamPercent $stats.RamPercent
            $newRecords = @(Update-AllTimeRecords -Path $script:recordsPath -CpuTemp $stats.CpuTemp -GpuTemp $stats.GpuTemp -Fps $stats.Fps -CpuLoad $stats.CpuLoad -GpuLoad $stats.GpuLoad)
            if ($newRecords.Count -gt 0) {
                $script:recordFlash = 'Novo recorde! ' + ($newRecords -join ', ') + '.'
                $script:recordFlashUntil = (Get-Date).AddSeconds(10)
            }

            # -- Intervalo adaptável (item 18) ---------------------
            # Com jogo, 1 s. Sem jogo e com temperaturas estáveis
            # (variando 1°C ou menos em 10 s), 2 s. Configurável e
            # desligável nas configurações. Não vale com perfil de
            # jogo ativo, que tem o intervalo dele.
            if ($cfg.IntervaloAdaptavel -and -not $script:activeProfileName) {
                $wantedInterval = $script:baseInterval
                if (-not $hasGame -and $null -ne $stats.CpuTemp -and $null -ne $script:tempCheck.CpuTemp -and
                    $null -ne $stats.GpuTemp -and $null -ne $script:tempCheck.GpuTemp) {
                    $cpuDelta = [math]::Abs([double]$stats.CpuTemp - [double]$script:tempCheck.CpuTemp)
                    $gpuDelta = [math]::Abs([double]$stats.GpuTemp - [double]$script:tempCheck.GpuTemp)
                    if ($cpuDelta -le 1 -and $gpuDelta -le 1) {
                        $wantedInterval = [int]$cfg.IntervaloSemJogoMs
                    }
                }
                if (((Get-Date) - $script:tempCheck.Time).TotalSeconds -ge 10) {
                    $script:tempCheck = @{ Time = Get-Date; CpuTemp = $stats.CpuTemp; GpuTemp = $stats.GpuTemp }
                }
                if ($timer.Interval -ne $wantedInterval) {
                    $timer.Interval = $wantedInterval
                    Stop-BackgroundReading
                    Start-BackgroundReading -ModulePath $modulePath -IntervalMs $wantedInterval
                }
            }

            # -- Uso do próprio painel (item 18) -------------------
            # CPU% e RAM do processo powershell do painel, na barra
            # de status. No primeiro segundo ainda não há base para
            # a conta, então mostra "--%".
            try {
                $proc = Get-Process -Id $PID -ErrorAction Stop
                $cpuSeconds = [double]$proc.CPU
                $ramMB = [math]::Round($proc.WorkingSet64 / 1MB)
                $procTime = Get-Date
                $selfCpu = $null
                if ($null -ne $script:lastProcCpuSeconds) {
                    $selfCpu = Get-ProcessCpuPercent -PrevCpuSeconds $script:lastProcCpuSeconds -PrevTime $script:lastProcSampleTime -CpuSeconds $cpuSeconds -Time $procTime -Cores ([int]$env:NUMBER_OF_PROCESSORS)
                }
                $script:lastProcCpuSeconds = $cpuSeconds
                $script:lastProcSampleTime = $procTime
                $script:selfUsageText = if ($null -ne $selfCpu) {
                    'Painel: {0}% CPU | {1} MB' -f $selfCpu, $ramMB
                } else {
                    'Painel: --% CPU | {0} MB' -f $ramMB
                }
            } catch {
                $script:selfUsageText = ''
                Write-PanelLog ('Não consegui medir o uso do painel: ' + $_.Exception.Message)
            }

            # -- Bateria e GPU ativa (item 27) ---------------------
            $sysParts = @()
            if ($stats.BatteryPresent -and $null -ne $stats.BatteryPercent) {
                $sysParts += 'Bateria {0}% ({1})' -f $stats.BatteryPercent, $stats.BatteryText
            }
            if ($null -ne $stats.GpuList -and $stats.GpuList.Count -gt 1) {
                $active = @($stats.GpuList | Where-Object { $_.Name -eq $stats.GpuName }) | Select-Object -First 1
                if ($null -eq $active) { $active = $stats.GpuList[0] }
                $kind = if ($active.Integrada) { 'integrada' } else { 'dedicada' }
                $sysParts += 'GPU ativa: ' + (Get-ShortHardwareName $active.Name) + " ($kind)"
            }
            $sysLabel.Text = ($sysParts -join '  |  ')

            $warnings = @()
            if ($stats.SensorStatus) { $warnings += $stats.SensorStatus }
            if ($null -ne $network -and $network.Error) { $warnings += $network.Error }
            if ($null -ne $network -and $network.SessionDropped) { $warnings += 'Um adaptador de rede reiniciou: o contador da sessão foi corrigido.' }
            if ($monitorNote) { $warnings += $monitorNote }
            if ($sync.Error) { $warnings += $sync.Error }
            if ($sync.WebError) { $warnings += 'Servidor web: ' + $sync.WebError }
            if ($script:cpuAlertActive -or $script:gpuAlertActive) {
                $alertParts = @()
                if ($script:cpuAlertActive) { $alertParts += ('CPU a {0}°C' -f $stats.CpuTemp) }
                if ($script:gpuAlertActive) { $alertParts += ('GPU a {0}°C' -f $stats.GpuTemp) }
                $statusLabel.Text = '{0}  |  ALERTA: {1} (limite {2}°C)' -f (Get-Date -Format 'HH:mm:ss'), ($alertParts -join ' e '), $critTemp
                $statusLabel.ForeColor = $palette.Critico
            } elseif ($stale) {
                $statusLabel.Text = (Get-Date -Format 'HH:mm:ss') + '  |  Atualizando... (a leitura está demorando)'
                $statusLabel.ForeColor = $palette.Aviso
            } elseif ($warnings.Count -gt 0) {
                $statusLabel.Text = '{0}  |  {1}' -f (Get-Date -Format 'HH:mm:ss'), ($warnings -join '  |  ')
                $statusLabel.ForeColor = $palette.Aviso
            } else {
                $statusText = '{0}  |  Fonte: {1}  |  Monitor {2}x{3}' -f
                    (Get-Date -Format 'HH:mm:ss'), $stats.Source, $targetScreen.Bounds.Width, $targetScreen.Bounds.Height
                if ($bottleneck) { $statusText += '  |  Gargalo: ' + $bottleneck }
                if ($cpuRising -or $gpuRising) { $statusText += '  |  Subindo rápido' }
                if ($script:selfUsageText) { $statusText += '  |  ' + $script:selfUsageText }
                $statusLabel.Text = $statusText
                $statusLabel.ForeColor = $palette.Fraco
            }
            if ($script:recordFlash -and (Get-Date) -lt $script:recordFlashUntil -and
                -not ($script:cpuAlertActive -or $script:gpuAlertActive)) {
                $statusLabel.Text += '  |  ' + $script:recordFlash
                $statusLabel.ForeColor = $palette.Ok
            }
        } catch {
            $statusLabel.Text = 'Erro na leitura: ' + $_.Exception.Message
            $statusLabel.ForeColor = $palette.Critico
            Write-PanelLog ('Erro na atualização: ' + $_.Exception.Message)
        }
    }

    $timer.Add_Tick($update)
    Start-BackgroundReading -ModulePath $modulePath -IntervalMs $timer.Interval
    # Servidor web local (item 19): só liga se estiver marcado no
    # config.json. Desligado por padrão.
    if ($cfg.ServidorWeb.Ativo) {
        Start-LocalWebServer -Port ([int]$cfg.ServidorWeb.Porta) -ListenOnLan ([bool]$cfg.ServidorWeb.EscutarRede)
    }
    $form.Add_Shown({
        if ($form.Bounds -ne $targetScreen.Bounds) { $form.Bounds = $targetScreen.Bounds }
        & $update
        $timer.Start()
    })
    [System.Windows.Forms.Application]::Run($form)
} catch {
    Write-PanelLog ('Falha ao iniciar o painel: ' + $_.Exception.Message)
    throw
}
