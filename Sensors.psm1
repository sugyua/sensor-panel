# Sensors.psm1 - módulo único de leitura de sensores do Sensor Panel.
# Junta o que antes estava copiado em SensorPanel.ps1 e MinhaVersao/Painel.ps1.
# Os leitores em C# ficam no Sensors.cs, compilado por Add-Type -Path.
# Fontes: HWiNFO64, MSI Afterburner, RTSS e WMI (plano B).
# Regra de prioridade: MSI Afterburner > HWiNFO64 > WMI.
# Nenhum nome de hardware é fixo aqui: os nomes vêm do próprio PC.
# Nenhum erro some em silêncio: toda falha vira uma frase simples em
# SensorStatus / Warnings, para mostrar na tela e no log.

$script:StaticHardware = $null
$script:PreviousNetworkSample = $null
$script:SessionNetworkState = $null
$script:SessionNetworkTotals = $null

# Os leitores em C# (HWiNFO, Afterburner, RTSS) vivem no arquivo
# Sensors.cs e sao compilados a partir dele. Mesmos comportamentos
# de antes; o arquivo separado so deixa o codigo mais facil de ler
# e de testar. Se o arquivo sumir, o modulo avisa em vez de falhar
# em silencio.
$csPath = Join-Path $PSScriptRoot 'Sensors.cs'
if (-not (Test-Path -LiteralPath $csPath)) {
    throw New-Object InvalidOperationException('Falta o arquivo Sensors.cs na mesma pasta do Sensors.psm1.')
}
try {
    Add-Type -Path $csPath -ErrorAction Stop
} catch {
    throw New-Object InvalidOperationException('Nao consegui compilar o Sensors.cs: ' + $_.Exception.Message)
}

# -- Configuração -----------------------------------------------
function Get-PanelConfig {
    param([string]$Path)
    $defaults = [ordered]@{
        Monitor              = [ordered]@{ Largura = 1280; Altura = 400; PreferirSecundario = $true; Nome = '' }
        IntervaloMs          = 1000
        IntervaloAdaptavel   = $true
        IntervaloSemJogoMs   = 2000
        HistoricoFpsSegundos = 30
        Tema                 = 'Escuro'
        LetrasGrandes        = $false
        ServidorWeb          = [ordered]@{ Ativo = $false; Porta = 8080; EscutarRede = $false }
        Temperatura          = [ordered]@{ Aviso = 70; Critico = 85 }
        Cores                = [ordered]@{
            Fundo = '#0B0B10'; Cartao = '#17171F'; Borda = '#2E2E3E'
            Texto = '#E9EFF6'; Fraco = '#778696'
            Ok = '#68DE9D'; Aviso = '#FFB552'; Critico = '#FF6660'
            Cpu = '#28D0DC'; Gpu = '#68DE9D'; Ram = '#FFB552'; Fps = '#FF6660'
        }
    }
    $aviso = ''
    if ($Path -and (Test-Path -LiteralPath $Path)) {
        try {
            $json = Get-Content -LiteralPath $Path -Raw -Encoding UTF8 | ConvertFrom-Json -ErrorAction Stop
            if ($null -ne $json.Monitor) {
                if ($json.Monitor.Largura -gt 0) { $defaults.Monitor.Largura = [int]$json.Monitor.Largura }
                if ($json.Monitor.Altura -gt 0) { $defaults.Monitor.Altura = [int]$json.Monitor.Altura }
                if ($null -ne $json.Monitor.PreferirSecundario) { $defaults.Monitor.PreferirSecundario = [bool]$json.Monitor.PreferirSecundario }
                if ($json.Monitor.Nome -is [string]) { $defaults.Monitor.Nome = [string]$json.Monitor.Nome }
            }
            if ($json.IntervaloMs -ge 500 -and $json.IntervaloMs -le 5000) { $defaults.IntervaloMs = [int]$json.IntervaloMs }
            if ($null -ne $json.IntervaloAdaptavel) { $defaults.IntervaloAdaptavel = [bool]$json.IntervaloAdaptavel }
            if ($json.IntervaloSemJogoMs -ge 1000 -and $json.IntervaloSemJogoMs -le 10000) { $defaults.IntervaloSemJogoMs = [int]$json.IntervaloSemJogoMs }
            if ($json.Tema -is [string] -and @('Escuro', 'Claro', 'Daltonico') -contains $json.Tema) { $defaults.Tema = [string]$json.Tema }
            if ($null -ne $json.LetrasGrandes) { $defaults.LetrasGrandes = [bool]$json.LetrasGrandes }
            if ($null -ne $json.ServidorWeb) {
                if ($null -ne $json.ServidorWeb.Ativo) { $defaults.ServidorWeb.Ativo = [bool]$json.ServidorWeb.Ativo }
                if ($json.ServidorWeb.Porta -ge 1024 -and $json.ServidorWeb.Porta -le 65535) { $defaults.ServidorWeb.Porta = [int]$json.ServidorWeb.Porta }
                if ($null -ne $json.ServidorWeb.EscutarRede) { $defaults.ServidorWeb.EscutarRede = [bool]$json.ServidorWeb.EscutarRede }
            }
            if ($json.HistoricoFpsSegundos -ge 10 -and $json.HistoricoFpsSegundos -le 120) { $defaults.HistoricoFpsSegundos = [int]$json.HistoricoFpsSegundos }
            if ($null -ne $json.Temperatura) {
                if ($json.Temperatura.Aviso -ge 40 -and $json.Temperatura.Aviso -le 95) { $defaults.Temperatura.Aviso = [int]$json.Temperatura.Aviso }
                if ($json.Temperatura.Critico -gt $defaults.Temperatura.Aviso -and $json.Temperatura.Critico -le 110) { $defaults.Temperatura.Critico = [int]$json.Temperatura.Critico }
            }
            if ($null -ne $json.Cores) {
                foreach ($key in @($defaults.Cores.Keys)) {
                    if ($json.Cores.$key -match '^#[0-9A-Fa-f]{6}$') { $defaults.Cores.$key = [string]$json.Cores.$key }
                }
            }
        } catch {
            $aviso = 'Não consegui ler o config.json, usando os valores padrão. Erro: ' + $_.Exception.Message
        }
    } else {
        $aviso = 'Arquivo config.json não encontrado, usando os valores padrão.'
    }
    return [pscustomobject]@{ Config = $defaults; Aviso = $aviso }
}

# -- Salvar configuração ----------------------------------------
# Grava o config.json com os valores atuais (usado pela janela de
# configurações). Não inventa chaves novas: só salva o que existe.
function Save-PanelConfig {
    param([string]$Path, $Config)
    try {
        $json = $Config | ConvertTo-Json -Depth 5 -ErrorAction Stop
        [System.IO.File]::WriteAllText($Path, $json, (New-Object System.Text.UTF8Encoding($false)))
        return $true
    } catch {
        throw New-Object InvalidOperationException('Não consegui salvar o config.json: ' + $_.Exception.Message)
    }
}

# -- Nome curto de hardware ---------------------------------------
# Tira o sufixo "6-Core Processor" e o "Radeon" do nome, para
# o nome caber no cartão. Ex: "Ryzen 5 ... 6-Core Processor"
# vira "Ryzen 5 ..." e "Radeon RX ... XT" vira "RX ... XT".
function Get-ShortHardwareName {
    param([string]$Name)
    if ([string]::IsNullOrWhiteSpace($Name)) { return $Name }
    $n = $Name
    $n = $n -replace '\(R\)', '' -replace '\(TM\)', '' -replace '\(tm\)', ''
    $n = $n -replace '\s+\d+-Core Processor', '' -replace '\s+Processor$', ''
    $n = $n -replace ' with Radeon Graphics', '' -replace ' with .* Graphics', ''
    $n = $n -replace 'AMD Radeon ', 'AMD '
    $n = $n -replace '\s+', ' '
    return $n.Trim()
}

# -- Formato de clock (item 8) ------------------------------------
# Abaixo de 1000 MHz mostra em MHz ("160 MHz"), e não "0,16 GHz".
function Format-Clock {
    param($MHz)
    if ($null -eq $MHz -or $MHz -le 0) { return '--' }
    if ([double]$MHz -lt 1000) { return ('{0:N0} MHz' -f [double]$MHz) }
    return ('{0:N2} GHz' -f ([double]$MHz / 1000))
}

# -- Escala automática dos mini-gráficos (item 1) -----------------
# Usa o mínimo e o máximo do próprio histórico, com margem de 2
# para cada lado. Se o histórico variar pouco, abre a escala para
# pelo menos 10 unidades, para a linha não virar um traço reto.
function Get-SparklineRange {
    param([array]$Values, [double]$MinFloor = 0, [double]$MaxCeiling = 110)
    $valid = @($Values | Where-Object { $null -ne $_ })
    if ($valid.Count -eq 0) { return [pscustomobject]@{ Min = $MinFloor; Max = ($MinFloor + 10) } }
    $lo = ($valid | Measure-Object -Minimum).Minimum - 2
    $hi = ($valid | Measure-Object -Maximum).Maximum + 2
    if (($hi - $lo) -lt 10) {
        $mid = ($lo + $hi) / 2
        $lo = $mid - 5; $hi = $mid + 5
    }
    if ($lo -lt $MinFloor) { $lo = $MinFloor }
    if ($hi -gt $MaxCeiling) { $hi = $MaxCeiling }
    if (($hi - $lo) -lt 2) { $hi = $lo + 2 }
    return [pscustomobject]@{ Min = [double]$lo; Max = [double]$hi }
}

# -- Estatísticas de FPS (item 4) ---------------------------------
# Média e 1% low (aproximado: o menor 1% das amostras, ou seja, o
# valor do percentil 1). Sem amostras, tudo fica nulo.
function Get-FpsStats {
    param([array]$Values)
    $valid = @($Values | Where-Object { $null -ne $_ -and $_ -gt 0 })
    if ($valid.Count -eq 0) {
        return [pscustomobject]@{ Count = 0; Average = $null; OnePercentLow = $null; Max = $null }
    }
    $sorted = @($valid | Sort-Object)
    $index = [math]::Floor(0.01 * ($sorted.Count - 1))
    return [pscustomobject]@{
        Count         = $valid.Count
        Average       = [int][math]::Round(($valid | Measure-Object -Average).Average)
        OnePercentLow = [int]$sorted[$index]
        Max           = [int]$sorted[-1]
    }
}

# -- Contador de internet da sessão (item 11) ---------------------
# Os contadores do Windows (BytesReceived/BytesSent) já zeram quando
# o PC liga, então o total desde que ligou é a soma deles - sem
# baseline na abertura do painel e sem salvar nada em arquivo.
# Se um adaptador reiniciar e o contador cair, a queda é compensada
# com um deslocamento, para o total nunca voltar para trás.
function Convert-BytesToGigabytes {
    param([double]$Bytes)
    if ($Bytes -lt 0) { $Bytes = 0 }
    return [math]::Round($Bytes / 1GB, 2)
}

function Update-SessionNetworkTotals {
    param([hashtable]$Current, [hashtable]$State)
    if ($null -eq $State) {
        $State = @{ Seen = @{}; OffsetReceived = @{}; OffsetSent = @{} }
    }
    if ($null -eq $Current) { $Current = @{} }
    $dropped = @()
    $totalReceived = 0.0
    $totalSent = 0.0
    foreach ($id in @($Current.Keys)) {
        $r = [double]$Current[$id].Received
        $s = [double]$Current[$id].Sent
        if ($r -lt 0) { $r = 0 }
        if ($s -lt 0) { $s = 0 }
        if (-not $State.Seen.ContainsKey($id)) {
            $State.Seen[$id] = @{ Received = $r; Sent = $s }
            $State.OffsetReceived[$id] = 0.0
            $State.OffsetSent[$id] = 0.0
        } else {
            $prev = $State.Seen[$id]
            if ($r -lt $prev.Received) {
                # O contador zerou e já andou de novo: o total é o que
                # já tinha sido usado antes do zero + o que andou depois.
                $State.OffsetReceived[$id] += $prev.Received
                $dropped += 'download'
            }
            if ($s -lt $prev.Sent) {
                $State.OffsetSent[$id] += $prev.Sent
                $dropped += 'upload'
            }
            $State.Seen[$id] = @{ Received = $r; Sent = $s }
        }
        $totalReceived += $State.OffsetReceived[$id] + $r
        $totalSent += $State.OffsetSent[$id] + $s
    }
    # Adaptador que sumiu (desconectou): o que ele já usou continua
    # contando, usando o último valor visto dele.
    foreach ($id in @($State.Seen.Keys)) {
        if ($Current.ContainsKey($id)) { continue }
        $totalReceived += $State.OffsetReceived[$id] + [double]$State.Seen[$id].Received
        $totalSent += $State.OffsetSent[$id] + [double]$State.Seen[$id].Sent
    }
    $total = $totalReceived + $totalSent
    return [pscustomobject]@{
        DownloadBytes = $totalReceived
        UploadBytes   = $totalSent
        TotalBytes    = $total
        DownloadGB    = Convert-BytesToGigabytes $totalReceived
        UploadGB      = Convert-BytesToGigabytes $totalSent
        TotalGB       = Convert-BytesToGigabytes $total
        Dropped       = $dropped
        State         = $State
    }
}

# -- Iniciar com o Windows (item 9) -------------------------------
# Usa a pasta Inicializar do Windows (atalho .lnk), e não o registro.
function Get-StartupFolder {
    return [Environment]::GetFolderPath([Environment+SpecialFolder]::Startup)
}

function Get-StartupShortcutPath {
    param([string]$StartupFolder)
    if ([string]::IsNullOrWhiteSpace($StartupFolder)) { $StartupFolder = Get-StartupFolder }
    return Join-Path $StartupFolder 'Painel de Sensores.lnk'
}

function Test-StartupEnabled {
    param([string]$StartupFolder)
    try { return Test-Path -LiteralPath (Get-StartupShortcutPath -StartupFolder $StartupFolder) } catch {
        return $false
    }
}

function Set-StartupEnabled {
    param([bool]$Enabled, [string]$TargetVbsPath, [string]$StartupFolder)
    $link = Get-StartupShortcutPath -StartupFolder $StartupFolder
    if (-not $Enabled) {
        if (Test-Path -LiteralPath $link) { Remove-Item -LiteralPath $link -Force }
        return $true
    }
    try {
        $shell = New-Object -ComObject WScript.Shell
        $shortcut = $shell.CreateShortcut($link)
        $shortcut.TargetPath = Join-Path $env:SystemRoot 'System32\wscript.exe'
        $shortcut.Arguments = '"' + $TargetVbsPath + '"'
        $shortcut.WorkingDirectory = Split-Path $TargetVbsPath -Parent
        $shortcut.Description = 'Painel de Sensores - abre junto com o Windows'
        $shortcut.Save()
        return $true
    } catch {
        throw New-Object InvalidOperationException('Não consegui criar o atalho de inicialização: ' + $_.Exception.Message)
    }
}

function Get-TemperatureState {
    param($Temp, [int]$Aviso = 70, [int]$Critico = 85)
    if ($null -eq $Temp) { return 'SemDados' }
    if ($Temp -ge $Critico) { return 'Critico' }
    if ($Temp -ge $Aviso) { return 'Aviso' }
    return 'Ok'
}

# -- Hardware fixo: lido UMA vez e guardado em cache -----------
# Nome da CPU/GPU, RAM total e se há tela virtual não mudam enquanto
# o painel está aberto, então não faz sentido perguntar a cada segundo.
function Get-StaticHardware {
    if ($null -ne $script:StaticHardware) { return $script:StaticHardware }
    $errors = @()
    $cpuName = 'Processador'
    $gpuName = 'Placa de vídeo'
    $ramTotalGB = $null
    $hasVirtualDisplay = $false
    $gpuList = @()
    try {
        $cpu = Get-CimInstance Win32_Processor -ErrorAction Stop | Select-Object -First 1
        if ($cpu -and $cpu.Name) { $cpuName = $cpu.Name.Trim() }
    } catch {
        $errors += 'Não consegui descobrir o nome do processador: ' + $_.Exception.Message
    }
    try {
        $os = Get-CimInstance Win32_OperatingSystem -ErrorAction Stop
        if ($os -and $os.TotalVisibleMemorySize -gt 0) {
            $ramTotalGB = [math]::Round($os.TotalVisibleMemorySize / 1MB, 1)
        }
    } catch {
        $errors += 'Não consegui descobrir a memória total: ' + $_.Exception.Message
    }
    try {
        $videos = @(Get-CimInstance Win32_VideoController -ErrorAction Stop)
        $hasVirtualDisplay = @($videos | Where-Object { $_.Name -match 'Parsec|Virtual|Remote Display|Microsoft Basic|Indirect Display' }).Count -gt 0
        $gpu = $videos |
            Where-Object { $_.Name -notmatch 'Parsec|Virtual|Remote Display|Microsoft Basic|Indirect Display' } |
            Sort-Object { if ($_.PNPDeviceID -like 'PCI*') { 0 } else { 1 } } |
            Select-Object -First 1
        if ($gpu -and $gpu.Name) { $gpuName = $gpu.Name.Trim() }
        # Lista de GPUs para o suporte a notebook (item 27): integrada
        # (Intel/UHD/Iris ou "Radeon Graphics" sem modelo) ou dedicada.
        # E so uma pista pelo nome, nao uma certeza do Windows.
        foreach ($v in $videos) {
            if (-not $v.Name) { continue }
            $integrada = $v.Name -match 'Intel|UHD|Iris|Radeon\(TM\) Graphics|Radeon Graphics|Vega [0-9]'
            $gpuList += [pscustomobject]@{ Name = $v.Name.Trim(); Integrada = [bool]$integrada }
        }
    } catch {
        $errors += 'Não consegui descobrir o nome da placa de vídeo: ' + $_.Exception.Message
    }
    $script:StaticHardware = [pscustomobject]@{
        CpuName            = $cpuName
        GpuName            = $gpuName
        GpuList            = $gpuList
        RamTotalGB         = $ramTotalGB
        HasVirtualDisplay  = $hasVirtualDisplay
        Errors             = $errors
    }
    return $script:StaticHardware
}

# -- Escolha do sensor certo (uma regra só, para HWiNFO) -------
# Cada leitura candidata ganha pontos pelo nome. Ganha a de mais
# pontos; em empate, a primeira. O clock da GPU usa o nome, nunca
# o maior valor - o maior valor poderia ser o clock da memória.
function Get-BestScoredValue {
    param([array]$Candidates)
    if (-not $Candidates -or $Candidates.Count -eq 0) { return $null }
    return ($Candidates | Sort-Object Score -Descending | Select-Object -First 1).Value
}

function Get-HwinfoValues {
    param($Readings, $Sensors)
    $cpuIdx = -1; $gpuIdx = -1
    for ($i = 0; $i -lt $Sensors.Count; $i++) {
        $n = $Sensors[$i].Name.ToLowerInvariant()
        if ($cpuIdx -eq -1 -and $n -match 'ryzen|processor|cpu') { $cpuIdx = $i }
        if ($gpuIdx -eq -1 -and $n -match 'radeon|geforce|gpu') { $gpuIdx = $i }
    }
    $cpuTemps = @(); $gpuTemps = @(); $cpuClocks = @(); $gpuClocks = @(); $gpuVram = @()
    $cpuFanRpm = @(); $cpuFanPct = @(); $gpuFanRpm = @(); $gpuFanPct = @()
    $cpuPower = @(); $gpuPower = @()
    $gpuHotspot = @(); $gpuMemClocks = @(); $ssdTemps = @()
    $cpuCoreTemps = @(); $cpuCoreLoads = @()
    $out = [ordered]@{
        CpuTemp = $null; CpuLoad = $null; CpuClock = $null
        CpuFanRpm = $null; CpuFanPct = $null; CpuPowerW = $null
        GpuTemp = $null; GpuLoad = $null; GpuClock = $null; GpuVram = $null
        GpuFanRpm = $null; GpuFanPct = $null; GpuPowerW = $null
        GpuHotspot = $null; GpuMemClock = $null; SsdTemp = $null
        CpuCoreTemps = $null; CpuCoreLoads = $null
        RamPercent = $null; Fps = $null
    }
    foreach ($r in $Readings) {
        $lbl = $r.Label.ToLowerInvariant()
        $typ = [int]$r.Type
        $idx = [int]$r.SensorIndex
        $val = [double]$r.Value
        if ($typ -eq 1 -and $val -ge 10 -and $val -lt 115) {
            $sc = 0
            if ($lbl -match 'tdie|tctl') { $sc = 100 }
            elseif ($lbl -match 'cpu package|package temp') { $sc = 90 }
            elseif ($lbl -match 'cpu die|die avg') { $sc = 85 }
            elseif ($lbl -match 'cpu.*temp' -and $lbl -notmatch '#\d|core\s*\d') { $sc = 80 }
            elseif ($lbl -match 'cpu \(t|\(tdie|\(tctl|processor.*temp') { $sc = 75 }
            elseif ($idx -eq $cpuIdx -and $lbl -notmatch 'soc|vrm|board|pch|gpu') { $sc = 60 }
            elseif ($lbl -match '^cpu$') { $sc = 50 }
            elseif ($lbl -match '\bcpu\b' -and $lbl -notmatch 'gpu|ssd|nvme|disk|fan|pch|vrm') { $sc = 35 }
            if ($sc -gt 0) { $cpuTemps += [pscustomobject]@{ Score = $sc; Value = [math]::Round($val) } }
            $sc = 0
            if ($lbl -eq 'gpu temperature' -or $lbl -match '^gpu temp(erature)?$') { $sc = 100 }
            elseif ($lbl -match 'gpu.*edge|edge.*temp') { $sc = 90 }
            elseif ($lbl -match 'gpu.*temp' -and $lbl -notmatch 'hotspot|junction|mem|vram') { $sc = 80 }
            elseif ($lbl -match 'gpu \(t|temperature.*gpu') { $sc = 75 }
            elseif ($idx -eq $gpuIdx -and $lbl -notmatch 'hotspot|junction|mem|vram|cpu') { $sc = 60 }
            elseif ($lbl -match '^gpu$') { $sc = 50 }
            elseif ($lbl -match '\bgpu\b' -and $lbl -notmatch 'hotspot|junction|vram|mem\b|cpu') { $sc = 30 }
            if ($sc -gt 0) { $gpuTemps += [pscustomobject]@{ Score = $sc; Value = [math]::Round($val) } }
            # Ponto quente da GPU (item 14): "hotspot" ou "junction".
            # Antes era filtrado fora junto com "mem/vram"; agora tem
            # campo proprio e cor propria de aviso na tela.
            $sc = 0
            if ($lbl -match 'gpu.*hotspot|hotspot.*gpu|gpu.*junction|junction.*temp') { $sc = 100 }
            elseif ($lbl -match 'hotspot|junction') { $sc = 80 }
            if ($sc -gt 0) { $gpuHotspot += [pscustomobject]@{ Score = $sc; Value = [math]::Round($val) } }
            # Temperatura do SSD/NVMe (item 15): sensor de disco.
            $sc = 0
            if ($lbl -match 'ssd.*temp|nvme.*temp|drive temperature') { $sc = 90 }
            elseif ($lbl -match 'ssd|nvme' -and $lbl -match 'temp') { $sc = 70 }
            if ($sc -gt 0) { $ssdTemps += [pscustomobject]@{ Score = $sc; Value = [math]::Round($val) } }
            # Temperatura por nucleo (item 12): "Core #0", "Core #1"...
            # O rotulo nao traz "temp": o tipo 1 ja diz que e temperatura.
            $coreMatch = [regex]::Match($lbl, 'core #(\d+)')
            if ($coreMatch.Success) {
                $cpuCoreTemps += [pscustomobject]@{ Core = [int]$coreMatch.Groups[1].Value; Temp = [math]::Round($val) }
            }
        }
        if ($typ -eq 7 -and $val -ge 0 -and $val -le 100) {
            if ($null -eq $out.CpuLoad) {
                $ok = ($idx -eq $cpuIdx -and $lbl -notmatch 'core\s*#\d|thread\s*#\d') -or
                      ($lbl -match 'cpu total|total cpu|cpu usage$|cpu utilization$')
                if ($ok) { $out.CpuLoad = [math]::Round($val) }
            }
            if ($null -eq $out.GpuLoad) {
                $ok = ($idx -eq $gpuIdx -and $lbl -notmatch 'memory|decode|encode|video|bus|uvd|vce|vcn') -or
                      ($lbl -match 'gpu core load|gpu usage$|gpu utilization$|^gpu load$')
                if ($ok) { $out.GpuLoad = [math]::Round($val) }
            }
            if ($null -eq $out.RamPercent -and $lbl -match 'physical memory usage|memory usage$|ram usage$') {
                $out.RamPercent = [math]::Round($val)
            }
            # Carga por nucleo (item 12): "Core #0", "Core #1"...
            # O tipo 7 ja diz que e carga; o rotulo so traz o nucleo.
            $coreLoadMatch = [regex]::Match($lbl, 'core #(\d+)')
            if ($coreLoadMatch.Success) {
                $cpuCoreLoads += [pscustomobject]@{ Core = [int]$coreLoadMatch.Groups[1].Value; Load = [math]::Round($val) }
            }
        }
        if ($typ -eq 6 -and $val -gt 50) {
            $sc = 0
            if ($lbl -match 'cpu.*clock$|cpu.*clk$|average.*cpu.*clk') { $sc = 90 }
            elseif ($idx -eq $cpuIdx -and $lbl -notmatch 'bus|ratio|multi|memory|ring|uncore|gpu') { $sc = 60 }
            if ($sc -gt 0) { $cpuClocks += [pscustomobject]@{ Score = $sc; Value = [double]$val } }
            $sc = 0
            if ($lbl -match '^gpu clock$|^gpu core clock$') { $sc = 100 }
            elseif ($lbl -match 'gpu.*core.*clk|gpu core clk$') { $sc = 90 }
            elseif ($lbl -match 'gpu.*clock' -and $lbl -notmatch 'mem|video|display') { $sc = 80 }
            elseif ($lbl -match '^core clock$' -and $idx -eq $gpuIdx) { $sc = 75 }
            elseif ($idx -eq $gpuIdx -and $lbl -notmatch 'mem|video|display|pcie|fan|shader') { $sc = 50 }
            if ($sc -gt 0) { $gpuClocks += [pscustomobject]@{ Score = $sc; Value = [double]$val } }
            # Clock da memoria da GPU (item 12): "GPU Memory Clock".
            $sc = 0
            if ($lbl -match 'gpu.*mem.*clock|memory clock') { $sc = 100 }
            elseif ($lbl -match 'mem.*clock' -and $idx -eq $gpuIdx) { $sc = 80 }
            if ($sc -gt 0) { $gpuMemClocks += [pscustomobject]@{ Score = $sc; Value = [double]$val } }
        }
        if ($val -gt 10 -and $val -lt 50000) {
            $sc = 0
            if ($lbl -match 'd3d memory dedicated|gpu.*mem.*used|gpu memory used|vram used') { $sc = 100 }
            elseif ($lbl -match 'fb memory used|fb.*used') { $sc = 90 }
            elseif ($lbl -match 'gpu.*alloc|vram.*alloc') { $sc = 80 }
            elseif ($idx -eq $gpuIdx -and $lbl -match 'memory used|mem used|allocated') { $sc = 70 }
            elseif ($lbl -match '\bgpu\b.*\bmem\b' -and $lbl -notmatch 'free|total|avail|band') { $sc = 50 }
            if ($sc -gt 0 -and $lbl -notmatch 'free|total|avail|bandwidth|system|shared|cpu|dynamic') {
                $gpuVram += [pscustomobject]@{ Score = $sc; Value = [math]::Round($val) }
            }
        }
        # Ventoinha: tipo 3. O valor costuma ser RPM (ex: 1200);
        # quando a unidade e % (ou o valor e ate 100), e porcentagem.
        if ($typ -eq 3 -and $val -ge 0 -and $val -le 20000) {
            $unit = $r.Unit.ToLowerInvariant()
            $isPct = ($unit -match '%') -or ($unit -eq '' -and $val -le 100 -and $lbl -match '%|percent')
            $sc = 0
            $which = ''
            if ($lbl -match 'cpu fan|fan.*cpu|processor fan') { $sc = 100; $which = 'cpu' }
            elseif ($lbl -match 'gpu fan|fan.*gpu') { $sc = 100; $which = 'gpu' }
            elseif ($idx -eq $cpuIdx -and $lbl -match 'fan') { $sc = 80; $which = 'cpu' }
            elseif ($idx -eq $gpuIdx -and $lbl -match 'fan') { $sc = 80; $which = 'gpu' }
            if ($sc -gt 0) {
                $entry = [pscustomobject]@{ Score = $sc; Value = [math]::Round($val) }
                if ($which -eq 'cpu') {
                    if ($isPct) { $cpuFanPct += $entry } else { $cpuFanRpm += $entry }
                } else {
                    if ($isPct) { $gpuFanPct += $entry } else { $gpuFanRpm += $entry }
                }
            }
        }
        # Potencia: tipo 5, em watts.
        if ($typ -eq 5 -and $val -ge 0 -and $val -le 2000) {
            $sc = 0
            $which = ''
            if ($lbl -match 'cpu package power|package power|processor power|core power|ppt') { $sc = 100; $which = 'cpu' }
            elseif ($lbl -match 'total graphics power|graphics power|gpu.*power|board power') { $sc = 100; $which = 'gpu' }
            elseif ($lbl -match 'cpu.*power') { $sc = 90; $which = 'cpu' }
            elseif ($idx -eq $cpuIdx -and $lbl -match 'power') { $sc = 70; $which = 'cpu' }
            elseif ($idx -eq $gpuIdx -and $lbl -match 'power') { $sc = 70; $which = 'gpu' }
            if ($sc -gt 0) {
                if ($which -eq 'cpu') { $cpuPower += [pscustomobject]@{ Score = $sc; Value = [math]::Round($val) } }
                else { $gpuPower += [pscustomobject]@{ Score = $sc; Value = [math]::Round($val) } }
            }
        }
        if ($null -eq $out.Fps -and $val -gt 0 -and $val -lt 5000 -and
            $lbl -match 'frame rate|framerate|\bfps\b|frames per') {
            $out.Fps = [int][math]::Round($val)
        }
    }
    $out.CpuTemp = Get-BestScoredValue $cpuTemps
    $out.GpuTemp = Get-BestScoredValue $gpuTemps
    $out.CpuClock = Get-BestScoredValue $cpuClocks
    $out.GpuClock = Get-BestScoredValue $gpuClocks
    $out.GpuVram = Get-BestScoredValue $gpuVram
    $out.CpuFanRpm = Get-BestScoredValue $cpuFanRpm
    $out.CpuFanPct = Get-BestScoredValue $cpuFanPct
    $out.GpuFanRpm = Get-BestScoredValue $gpuFanRpm
    $out.GpuFanPct = Get-BestScoredValue $gpuFanPct
    $out.CpuPowerW = Get-BestScoredValue $cpuPower
    $out.GpuPowerW = Get-BestScoredValue $gpuPower
    $out.GpuHotspot = Get-BestScoredValue $gpuHotspot
    $out.GpuMemClock = Get-BestScoredValue $gpuMemClocks
    $out.SsdTemp = Get-BestScoredValue $ssdTemps
    if ($cpuCoreTemps.Count -gt 0) {
        $out.CpuCoreTemps = @($cpuCoreTemps | Sort-Object Core)
    }
    if ($cpuCoreLoads.Count -gt 0) {
        $out.CpuCoreLoads = @($cpuCoreLoads | Sort-Object Core)
    }
    return [pscustomobject]$out
}

# -- Leitura completa (um tick) ---------------------------------
# Ordem: HWiNFO primeiro, MSI Afterburner por cima (prioridade),
# RTSS para o FPS, WMI só para o que faltar. Dados fixos vêm do
# cache; por tick só há 1 consulta ao sistema (RAM usada) mais as
# leituras de memória compartilhada, que são rápidas.
function Get-SensorStats {
    $static = Get-StaticHardware
    $warnings = @($static.Errors)
    $stats = [ordered]@{
        CpuName    = $static.CpuName
        CpuTemp    = $null; CpuLoad = $null; CpuClock = $null
        CpuFanRpm  = $null; CpuFanPct = $null; CpuPowerW = $null
        GpuName    = $static.GpuName
        GpuTemp    = $null; GpuLoad = $null; GpuClock = $null; GpuVram = $null
        GpuFanRpm  = $null; GpuFanPct = $null; GpuPowerW = $null
        GpuHotspot = $null; GpuMemClock = $null; SsdTemp = $null
        CpuCoreTemps = $null; CpuCoreLoads = $null
        DiskFreeGB = $null; DiskTotalGB = $null; DiskUsedPct = $null
        BatteryPresent = $false; BatteryPercent = $null; BatteryCharging = $false; BatteryText = ''
        PingMs     = $null; GameName = ''
        GpuList    = $static.GpuList
        RamUsedGB  = $null; RamTotalGB = $static.RamTotalGB; RamPercent = $null
        Fps        = $null; Frametime = $null
        Source     = 'WMI'; SensorStatus = ''
    }

    # RAM usada muda sempre: é a única consulta ao sistema por tick.
    try {
        $os = Get-CimInstance Win32_OperatingSystem -ErrorAction Stop
        if ($os -and $os.TotalVisibleMemorySize -gt 0) {
            $total = [double]$os.TotalVisibleMemorySize
            $used = $total - [double]$os.FreePhysicalMemory
            $stats.RamTotalGB = [math]::Round($total / 1MB, 1)
            $stats.RamUsedGB = [math]::Round($used / 1MB, 1)
            $stats.RamPercent = [math]::Round(($used / $total) * 100)
        }
    } catch {
        $warnings += 'Não consegui ler a memória RAM agora: ' + $_.Exception.Message
    }

    # HWiNFO
    $hwinfoOk = $false
    $hwinfoHint = ''
    if ([HwinfoReader]::IsRunning()) {
        try {
            $sensors = $null
            $readings = [HwinfoReader]::Read([ref]$sensors)
            $hw = Get-HwinfoValues -Readings $readings -Sensors $sensors
            foreach ($key in @('CpuTemp', 'CpuLoad', 'CpuClock', 'CpuFanRpm', 'CpuFanPct', 'CpuPowerW', 'GpuTemp', 'GpuLoad', 'GpuClock', 'GpuVram', 'GpuFanRpm', 'GpuFanPct', 'GpuPowerW', 'GpuHotspot', 'GpuMemClock', 'SsdTemp', 'CpuCoreTemps', 'CpuCoreLoads', 'RamPercent', 'Fps')) {
                if ($null -ne $hw.$key) { $stats.$key = $hw.$key }
            }
            $hwinfoOk = $true
            $stats.Source = 'HWiNFO64'
        } catch {
            $warnings += $_.Exception.Message
        }
    } else {
        try {
            # SilentlyContinue: não achar o processo não é erro,
            # só quer dizer que o HWiNFO não está aberto.
            $running = @(Get-Process -Name HWiNFO64, HWiNFO -ErrorAction SilentlyContinue).Count -gt 0
            if ($running) {
                $hwinfoHint = 'HWiNFO aberto sem sensores: abra Sensors e ative Shared Memory Support.'
            } else {
                $hwinfoHint = 'Abra o HWiNFO64 e ative Shared Memory Support para ler as temperaturas.'
            }
        } catch {
            $warnings += 'Não consegui verificar se o HWiNFO está aberto: ' + $_.Exception.Message
        }
    }

    # MSI Afterburner - prioridade máxima, passa por cima do HWiNFO.
    $afterburnerHint = ''
    if ([AfterburnerReader]::IsAvailable()) {
        try {
            $abGpus = $null
            $abReadings = [AfterburnerReader]::Read([ref]$abGpus)
            $abGpuIndex = -1
            for ($i = 0; $i -lt $abGpus.Count; $i++) {
                if ($abGpus[$i].Name -eq $static.GpuName) { $abGpuIndex = $i; break }
            }
            if ($abGpuIndex -lt 0 -and $abGpus.Count -gt 0) { $abGpuIndex = 0 }
            $globalReadings = @($abReadings | Where-Object { $_.GpuIndex -eq [uint32]::MaxValue })
            $gpuReadings = @($abReadings | Where-Object { $_.GpuIndex -eq $abGpuIndex })
            $pick = {
                param($List, [uint32]$SourceId)
                $List | Where-Object SourceId -eq $SourceId | Select-Object -First 1
            }
            $cpuTempReading = & $pick $globalReadings 0x80
            $cpuLoadReading = & $pick $globalReadings 0x90
            $cpuClockReading = & $pick $globalReadings 0xA0
            $gpuTempReading = & $pick $gpuReadings 0x00
            $gpuLoadReading = & $pick $gpuReadings 0x30
            $gpuMemoryReading = & $pick $gpuReadings 0x31
            $gpuClockReading = & $pick $gpuReadings 0x20
            $gpuMemClockReading = & $pick $gpuReadings 0x21
            $gpuFanPctReading = & $pick $gpuReadings 0x10
            $gpuFanRpmReading = & $pick $gpuReadings 0x11
            $gpuPowerReading = & $pick $gpuReadings 0x60
            $ramReading = & $pick $abReadings 0x91
            $fpsReading = & $pick $globalReadings 0x50
            $frametimeReading = $abReadings |
                Where-Object { $_.SourceId -eq 0x51 -and $_.Value -gt 0 -and $_.Value -lt 10000 } |
                Sort-Object { if ($_.GpuIndex -eq [uint32]::MaxValue) { 0 } else { 1 } } |
                Select-Object -First 1
            if ($cpuTempReading -and $cpuTempReading.Value -ge 0 -and $cpuTempReading.Value -lt 150) {
                $stats.CpuTemp = [math]::Round($cpuTempReading.Value)
            }
            if ($cpuLoadReading -and $cpuLoadReading.Value -ge 0 -and $cpuLoadReading.Value -le 100) {
                $stats.CpuLoad = [math]::Round($cpuLoadReading.Value)
            }
            if ($cpuClockReading -and $cpuClockReading.Value -gt 0) {
                $stats.CpuClock = [double]$cpuClockReading.Value
            }
            # Ventoinha/potencia da CPU pelo Afterburner: nao ha
            # SourceId proprio documentado para elas, entao o
            # fallback e pelo nome do sensor ("fan", "power").
            $cpuFanName = $globalReadings | Where-Object { $_.Name -match 'fan' } | Select-Object -First 1
            $cpuPowerName = $globalReadings | Where-Object { $_.Name -match 'power' } | Select-Object -First 1
            if ($cpuFanName -and $cpuFanName.Value -ge 0 -and $cpuFanName.Value -le 20000) {
                if ($cpuFanName.Value -le 100 -and ($cpuFanName.Unit -match '%' -or $cpuFanName.Name -match 'speed')) {
                    $stats.CpuFanPct = [math]::Round($cpuFanName.Value)
                } else {
                    $stats.CpuFanRpm = [math]::Round($cpuFanName.Value)
                }
            }
            if ($cpuPowerName -and $cpuPowerName.Value -ge 0 -and $cpuPowerName.Value -le 2000) {
                $stats.CpuPowerW = [math]::Round($cpuPowerName.Value)
            }
            if ($abGpuIndex -ge 0) {
                if ($abGpus[$abGpuIndex].Name) { $stats.GpuName = $abGpus[$abGpuIndex].Name }
                if ($gpuTempReading -and $gpuTempReading.Value -ge 0 -and $gpuTempReading.Value -lt 150) {
                    $stats.GpuTemp = [math]::Round($gpuTempReading.Value)
                }
                if ($gpuLoadReading -and $gpuLoadReading.Value -ge 0 -and $gpuLoadReading.Value -le 100) {
                    $stats.GpuLoad = [math]::Round($gpuLoadReading.Value)
                }
                if ($gpuClockReading -and $gpuClockReading.Value -gt 0) {
                    $stats.GpuClock = [double]$gpuClockReading.Value
                }
                if ($gpuMemClockReading -and $gpuMemClockReading.Value -gt 0) {
                    $stats.GpuMemClock = [double]$gpuMemClockReading.Value
                }
                if ($gpuMemoryReading -and $gpuMemoryReading.Value -ge 0) {
                    $stats.GpuVram = [math]::Round($gpuMemoryReading.Value)
                }
                if ($gpuFanPctReading -and $gpuFanPctReading.Value -ge 0 -and $gpuFanPctReading.Value -le 100) {
                    $stats.GpuFanPct = [math]::Round($gpuFanPctReading.Value)
                }
                if ($gpuFanRpmReading -and $gpuFanRpmReading.Value -ge 0 -and $gpuFanRpmReading.Value -le 20000) {
                    $stats.GpuFanRpm = [math]::Round($gpuFanRpmReading.Value)
                }
                if ($gpuPowerReading -and $gpuPowerReading.Value -ge 0 -and $gpuPowerReading.Value -le 2000) {
                    $stats.GpuPowerW = [math]::Round($gpuPowerReading.Value)
                }
                if ($null -eq $stats.GpuFanPct -and $null -eq $stats.GpuFanRpm) {
                    $fanByName = $gpuReadings | Where-Object { $_.Name -match 'fan' } | Select-Object -First 1
                    if ($fanByName -and $fanByName.Value -ge 0 -and $fanByName.Value -le 20000) {
                        if ($fanByName.Value -le 100) { $stats.GpuFanPct = [math]::Round($fanByName.Value) }
                        else { $stats.GpuFanRpm = [math]::Round($fanByName.Value) }
                    }
                }
                if ($null -eq $stats.GpuPowerW) {
                    $powerByName = $gpuReadings | Where-Object { $_.Name -match 'power' } | Select-Object -First 1
                    if ($powerByName -and $powerByName.Value -ge 0 -and $powerByName.Value -le 2000) {
                        $stats.GpuPowerW = [math]::Round($powerByName.Value)
                    }
                }
            }
            if ($ramReading -and $ramReading.Value -ge 0 -and $ramReading.Unit -match 'MB') {
                $stats.RamUsedGB = [math]::Round($ramReading.Value / 1024, 1)
                if ($stats.RamTotalGB -gt 0) {
                    $stats.RamPercent = [math]::Round(($stats.RamUsedGB / $stats.RamTotalGB) * 100)
                }
            }
            if ($fpsReading -and $fpsReading.Value -gt 0 -and $fpsReading.Value -lt 5000) {
                $stats.Fps = [math]::Round($fpsReading.Value)
            }
            if ($frametimeReading -and $frametimeReading.Value -gt 0 -and $frametimeReading.Value -lt 10000) {
                $stats.Frametime = [math]::Round($frametimeReading.Value, 1)
            } elseif ($fpsReading -and $fpsReading.Value -gt 0 -and $fpsReading.Value -lt 5000) {
                $stats.Frametime = [math]::Round(1000 / $fpsReading.Value, 1)
            }
            $stats.Source = if ($hwinfoOk) { 'MSI Afterburner + HWiNFO' } else { 'MSI Afterburner' }
        } catch {
            $warnings += $_.Exception.Message
        }
    } else {
        $afterburnerHint = 'Abra o MSI Afterburner e ative os sensores na aba Monitoring.'
    }

    # RTSS - só para o FPS, se ainda não tiver.
    if ($null -eq $stats.Fps) {
        try {
            $fps = [RtssReader]::GetFPS()
            if ($fps -ge 0) {
                $stats.Fps = $fps
                $stats.Frametime = [math]::Round(1000.0 / $fps, 1)
            }
        } catch {
            $warnings += 'Não consegui ler o FPS do RTSS: ' + $_.Exception.Message
        }
    }

    # Nome do jogo (item 11): o RTSS diz qual app esta capturando.
    # Se ele nao disser, o plano B e o processo com mais uso de GPU.
    # O nome vem sem caminho (so o executavel, ex: PummelParty.exe).
    try {
        $rtssName = [RtssReader]::GetAppName()
        if ($rtssName) {
            $stats.GameName = [System.IO.Path]::GetFileName($rtssName)
        } elseif ($null -ne $stats.Fps -and $stats.Fps -gt 0) {
            $fallbackName = Get-TopGpuProcessName
            if ($fallbackName) { $stats.GameName = $fallbackName }
        }
    } catch {
        $warnings += 'Não consegui descobrir o nome do jogo: ' + $_.Exception.Message
    }

    # Disco do sistema (item 15), bateria (item 27) e ping (item 16).
    # Leitura rapida ou em cache; se nao houver, fica nulo e a tela
    # mostra "--" sem erro.
    try {
        $disk = Get-DiskStats -Drive 'C'
        $stats.DiskFreeGB = $disk.FreeGB
        $stats.DiskTotalGB = $disk.TotalGB
        $stats.DiskUsedPct = $disk.UsedPercent
    } catch {
        $warnings += 'Não consegui ler o disco: ' + $_.Exception.Message
    }
    try {
        $battery = Get-BatteryInfo
        $stats.BatteryPresent = [bool]$battery.HasBattery
        $stats.BatteryPercent = $battery.Percent
        $stats.BatteryCharging = [bool]$battery.Charging
        $stats.BatteryText = [string]$battery.StatusText
    } catch {
        $warnings += 'Não consegui ler a bateria: ' + $_.Exception.Message
    }
    try {
        $ping = Get-PingStats
        $stats.PingMs = $ping.PingMs
    } catch {
        $warnings += 'Não consegui medir o ping: ' + $_.Exception.Message
    }

    # WMI - só para o que ainda faltar.
    if ($null -eq $stats.CpuLoad -or $null -eq $stats.CpuClock) {
        try {
            $cpu = Get-CimInstance Win32_Processor -ErrorAction Stop | Select-Object -First 1
            if ($cpu) {
                if ($null -eq $stats.CpuLoad) { $stats.CpuLoad = [math]::Round($cpu.LoadPercentage) }
                if ($null -eq $stats.CpuClock -and $cpu.CurrentClockSpeed) { $stats.CpuClock = [double]$cpu.CurrentClockSpeed }
            }
        } catch {
            $warnings += 'Não consegui ler a carga do processador: ' + $_.Exception.Message
        }
    }
    if ($null -eq $stats.CpuTemp) {
        try {
            $zones = @(Get-CimInstance -Namespace root/wmi -ClassName MSAcpi_ThermalZoneTemperature -ErrorAction Stop)
            $max = ($zones | Where-Object { $_.CurrentTemperature -ge 2932 -and $_.CurrentTemperature -le 3832 } |
                Measure-Object -Property CurrentTemperature -Maximum).Maximum
            if ($null -ne $max) { $stats.CpuTemp = [math]::Round(($max / 10) - 273.15) }
        } catch {
            $warnings += 'Não consegui ler a temperatura do processador: ' + $_.Exception.Message
        }
    }
    if ($null -eq $stats.GpuLoad -and -not $static.HasVirtualDisplay) {
        try {
            $counter = Get-Counter '\GPU Engine(*engtype_3D*)\Utilization Percentage' -ErrorAction Stop
            $stats.GpuLoad = [math]::Round([math]::Min(100,
                ($counter.CounterSamples | Measure-Object -Property CookedValue -Sum).Sum))
        } catch {
            $warnings += 'Não consegui ler a carga da placa de vídeo: ' + $_.Exception.Message
        }
    }

    # Mensagem final: explica o que falta e o que fazer.
    if ($null -eq $stats.CpuTemp -and $null -eq $stats.GpuTemp) {
        if ($hwinfoHint) { $stats.SensorStatus = $hwinfoHint }
        elseif ($afterburnerHint) { $stats.SensorStatus = $afterburnerHint }
        else { $stats.SensorStatus = 'Sem fonte de sensores: abra o HWiNFO ou o MSI Afterburner.' }
    } elseif ($warnings.Count -gt 0) {
        $stats.SensorStatus = $warnings[0]
    }
    $stats.Warnings = $warnings
    return [pscustomobject]$stats
}

# -- Rede (download/upload) -------------------------------------
function Get-NetworkRates {
    $interfaces = @([System.Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces() |
        Where-Object {
            $_.OperationalStatus -eq [System.Net.NetworkInformation.OperationalStatus]::Up -and
            $_.NetworkInterfaceType -ne [System.Net.NetworkInformation.NetworkInterfaceType]::Loopback -and
            $_.NetworkInterfaceType -ne [System.Net.NetworkInformation.NetworkInterfaceType]::Tunnel
        })
    $current = @{}
    $errors = @()
    foreach ($interface in $interfaces) {
        try {
            $st = $interface.GetIPStatistics()
            $current[$interface.Id] = @{ Received = [double]$st.BytesReceived; Sent = [double]$st.BytesSent }
        } catch {
            $errors += "$($interface.Name): $($_.Exception.Message)"
        }
    }
    if ($errors.Count -gt 0) {
        $script:PreviousNetworkSample = $null
        return [pscustomobject]@{ DownloadMbps = $null; UploadMbps = $null; Error = 'Erro ao ler a rede: ' + ($errors -join '; '); SessionDownloadGB = $null; SessionUploadGB = $null; SessionTotalGB = $null; SessionDropped = '' }
    }
    if ($current.Count -eq 0) {
        $script:PreviousNetworkSample = $null
        return [pscustomobject]@{ DownloadMbps = $null; UploadMbps = $null; Error = 'Nenhuma rede ativa no momento.'; SessionDownloadGB = $null; SessionUploadGB = $null; SessionTotalGB = $null; SessionDropped = '' }
    }
    $totals = Update-SessionNetworkTotals -Current $current -State $script:SessionNetworkState
    $script:SessionNetworkState = $totals.State
    $script:SessionNetworkTotals = $totals
    $sampleTime = [DateTime]::UtcNow
    $downloadMbps = $null; $uploadMbps = $null
    if ($null -ne $script:PreviousNetworkSample) {
        $elapsed = ($sampleTime - $script:PreviousNetworkSample.Time).TotalSeconds
        if ($elapsed -gt 0) {
            $receivedBytes = 0.0; $sentBytes = 0.0; $comparable = $false
            foreach ($id in $current.Keys) {
                if (-not $script:PreviousNetworkSample.Counters.ContainsKey($id)) { continue }
                $rd = $current[$id].Received - $script:PreviousNetworkSample.Counters[$id].Received
                $sd = $current[$id].Sent - $script:PreviousNetworkSample.Counters[$id].Sent
                if ($rd -lt 0 -or $sd -lt 0) { continue }
                $receivedBytes += $rd; $sentBytes += $sd; $comparable = $true
            }
            if ($comparable) {
                $downloadMbps = ($receivedBytes * 8) / ($elapsed * 1000000)
                $uploadMbps = ($sentBytes * 8) / ($elapsed * 1000000)
            }
        }
    }
    $script:PreviousNetworkSample = @{ Time = $sampleTime; Counters = $current }
    return [pscustomobject]@{
        DownloadMbps = $downloadMbps; UploadMbps = $uploadMbps; Error = ''
        SessionDownloadGB = $totals.DownloadGB; SessionUploadGB = $totals.UploadGB
        SessionTotalGB = $totals.TotalGB; SessionDropped = ($totals.Dropped -join '; ')
    }
}

# -- Temas (item 17) --------------------------------------------
# Escuro usa as cores do config.json (as que o usuario ja tem).
# Claro e Daltonico tem cores fixas, pensadas para ler de longe:
# o Daltonico usa azul/laranja/verde-azulado (paleta Okabe-Ito),
# que quem tem daltonismo confunde menos que verde/vermelho.
function Get-ThemePalette {
    param([string]$Tema = 'Escuro', $BaseCores = $null)
    if ($Tema -eq 'Claro') {
        return [ordered]@{
            Fundo = '#F2F3F5'; Cartao = '#FFFFFF'; Borda = '#D0D5DD'
            Texto = '#1A1D21'; Fraco = '#5A6572'
            Ok = '#1E7D46'; Aviso = '#B26A00'; Critico = '#C62828'
            Cpu = '#0077A8'; Gpu = '#1E7D46'; Ram = '#B26A00'; Fps = '#C62828'
        }
    }
    if ($Tema -eq 'Daltonico') {
        return [ordered]@{
            Fundo = '#0B0B10'; Cartao = '#17171F'; Borda = '#2E2E3E'
            Texto = '#E9EFF6'; Fraco = '#9AA7B5'
            Ok = '#009E73'; Aviso = '#E69F00'; Critico = '#D55E00'
            Cpu = '#0072B2'; Gpu = '#009E73'; Ram = '#E69F00'; Fps = '#D55E00'
        }
    }
    if ($null -ne $BaseCores) {
        return [ordered]@{
            Fundo = [string]$BaseCores.Fundo; Cartao = [string]$BaseCores.Cartao; Borda = [string]$BaseCores.Borda
            Texto = [string]$BaseCores.Texto; Fraco = [string]$BaseCores.Fraco
            Ok = [string]$BaseCores.Ok; Aviso = [string]$BaseCores.Aviso; Critico = [string]$BaseCores.Critico
            Cpu = [string]$BaseCores.Cpu; Gpu = [string]$BaseCores.Gpu; Ram = [string]$BaseCores.Ram; Fps = [string]$BaseCores.Fps
        }
    }
    return [ordered]@{
        Fundo = '#0B0B10'; Cartao = '#17171F'; Borda = '#2E2E3E'
        Texto = '#E9EFF6'; Fraco = '#778696'
        Ok = '#68DE9D'; Aviso = '#FFB552'; Critico = '#FF6660'
        Cpu = '#28D0DC'; Gpu = '#68DE9D'; Ram = '#FFB552'; Fps = '#FF6660'
    }
}

# -- Gargalo em linguagem simples (item 21) ----------------------
# CPU acima de 90% com GPU abaixo de 70%: a CPU esta segurando a GPU.
# GPU acima de 90% com CPU abaixo de 70%: a GPU esta no limite.
# RAM acima de 90%: memoria cheia. Sem gargalo claro, devolve ''.
function Get-Bottleneck {
    param($CpuLoad, $GpuLoad, $RamPercent)
    if ($null -ne $RamPercent -and $RamPercent -gt 90) { return 'Memória cheia' }
    if ($null -ne $CpuLoad -and $null -ne $GpuLoad) {
        if ($CpuLoad -gt 90 -and $GpuLoad -lt 70) { return 'CPU segurando a GPU' }
        if ($GpuLoad -gt 90 -and $CpuLoad -lt 70) { return 'GPU no limite' }
    }
    return ''
}

# -- Aviso antes de esquentar (item 22) --------------------------
# Samples: lista de @{ Time; Value } (a mais recente por ultimo).
# Devolve $true se a temperatura subiu mais de 2°C nos ultimos 10 s
# e ja esta perto do aviso (a 5°C dele ou acima). Senao, $false.
function Get-TemperatureTrend {
    param([array]$Samples, [int]$Aviso = 70, [int]$MargemAviso = 5)
    if (-not $Samples -or $Samples.Count -lt 2) { return $false }
    $latest = $Samples[$Samples.Count - 1]
    if ($null -eq $latest -or $null -eq $latest.Value) { return $false }
    $windowStart = $latest.Time.AddSeconds(-10)
    $old = $null
    foreach ($s in $Samples) {
        if ($null -ne $s -and $null -ne $s.Value -and $s.Time -ge $windowStart) { $old = $s; break }
    }
    if ($null -eq $old -or $old.Time -eq $latest.Time) { return $false }
    $rise = [double]$latest.Value - [double]$old.Value
    return ($rise -gt 2 -and [double]$latest.Value -ge ($Aviso - $MargemAviso))
}

# -- Ping (item 16) ----------------------------------------------
# Mede a latencia para o gateway da casa e para o 8.8.8.8 e usa o
# menor valor (o gateway costuma ser 1 ms; o 8.8.8.8 mostra a
# internet de verdade). Guarda o resultado por 5 s: o painel mede
# a cada 5 s em segundo plano, nao a cada segundo.
$script:PingCache = @{ Time = [datetime]::MinValue; Result = $null }
function Get-PingAverage {
    param([array]$Values)
    $valid = @($Values | Where-Object { $null -ne $_ -and $_ -ge 0 })
    if ($valid.Count -eq 0) { return $null }
    return [pscustomobject]@{
        Min     = [int]($valid | Measure-Object -Minimum).Minimum
        Average = [int][math]::Round(($valid | Measure-Object -Average).Average)
    }
}
function Measure-PingOnce {
    param([string]$HostName, [int]$TimeoutMs = 800)
    if ([string]::IsNullOrWhiteSpace($HostName)) { return $null }
    try {
        $ping = New-Object System.Net.NetworkInformation.Ping
        try {
            $reply = $ping.Send($HostName, $TimeoutMs)
            if ($reply.Status -eq [System.Net.NetworkInformation.IPStatus]::Success) {
                return [int]$reply.RoundtripTime
            }
            return $null
        } finally {
            $ping.Dispose()
        }
    } catch {
        return $null
    }
}
function Get-DefaultGateway {
    try {
        foreach ($nic in [System.Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces()) {
            if ($nic.OperationalStatus -ne [System.Net.NetworkInformation.OperationalStatus]::Up) { continue }
            $props = $nic.GetIPProperties()
            foreach ($gw in $props.GatewayAddresses) {
                if ($null -ne $gw.Address) { return $gw.Address.ToString() }
            }
        }
        return $null
    } catch {
        return $null
    }
}
function Get-PingStats {
    $now = Get-Date
    if (($now - $script:PingCache.Time).TotalSeconds -lt 5 -and $null -ne $script:PingCache.Result) {
        return $script:PingCache.Result
    }
    $gateway = Get-DefaultGateway
    $gwMs = Measure-PingOnce -HostName $gateway
    $netMs = Measure-PingOnce -HostName '8.8.8.8'
    $avg = Get-PingAverage -Values @($gwMs, $netMs)
    $result = [pscustomobject]@{
        PingMs    = if ($null -ne $avg) { $avg.Min } else { $null }
        GatewayMs = $gwMs
        InternetMs = $netMs
        Error     = if ($null -eq $avg) { 'Sem internet no momento.' } else { '' }
    }
    $script:PingCache = @{ Time = $now; Result = $result }
    return $result
}

# -- Disco e SSD (item 15) ---------------------------------------
# Espaco livre do disco do sistema (C:) e temperatura do SSD/NVMe
# quando o HWiNFO tiver (vem no Get-HwinfoValues, campo SsdTemp).
function Get-DiskStats {
    param([string]$Drive = 'C')
    $drive = $Drive.TrimEnd(':')
    $result = [pscustomobject]@{ Drive = $drive; FreeGB = $null; TotalGB = $null; UsedPercent = $null; Error = '' }
    try {
        $psDrive = Get-PSDrive -Name $drive -ErrorAction Stop
        if ($psDrive -and $psDrive.Free -gt 0) {
            $total = [double]$psDrive.Free + [double]$psDrive.Used
            $result.FreeGB = [math]::Round($psDrive.Free / 1GB, 1)
            $result.TotalGB = [math]::Round($total / 1GB, 1)
            $result.UsedPercent = [math]::Round(([double]$psDrive.Used / $total) * 100)
            return $result
        }
    } catch {
        $result.Error = 'Não consegui ler o disco: ' + $_.Exception.Message
    }
    try {
        $disk = Get-CimInstance Win32_LogicalDisk -Filter ("DeviceID='{0}:'" -f $drive) -ErrorAction Stop
        if ($disk -and $disk.Size -gt 0) {
            $result.FreeGB = [math]::Round($disk.FreeSpace / 1GB, 1)
            $result.TotalGB = [math]::Round($disk.Size / 1GB, 1)
            $result.UsedPercent = [math]::Round((1 - ([double]$disk.FreeSpace / [double]$disk.Size)) * 100)
            $result.Error = ''
            return $result
        }
    } catch {
        if (-not $result.Error) { $result.Error = 'Não consegui ler o disco: ' + $_.Exception.Message }
    }
    return $result
}

# -- Bateria (item 27) -------------------------------------------
# So existe em notebook. No desktop, HasBattery e $false e o painel
# esconde a bateria sem erro. Guarda o valor por 30 s.
$script:BatteryCache = @{ Time = [datetime]::MinValue; Result = $null }
function Get-BatteryInfo {
    $now = Get-Date
    if (($now - $script:BatteryCache.Time).TotalSeconds -lt 30 -and $null -ne $script:BatteryCache.Result) {
        return $script:BatteryCache.Result
    }
    $result = [pscustomobject]@{ HasBattery = $false; Percent = $null; Charging = $false; StatusText = ''; Error = '' }
    try {
        $battery = Get-CimInstance Win32_Battery -ErrorAction Stop | Select-Object -First 1
        if ($battery) {
            $status = [int]$battery.BatteryStatus
            $charging = $status -in @(2, 3, 6, 7, 8, 9)
            $text = 'descarregando'
            if ($status -eq 3) { $text = 'carregada' }
            elseif ($charging) { $text = 'carregando' }
            elseif ($status -eq 2) { $text = 'na tomada' }
            $result = [pscustomobject]@{
                HasBattery = $true
                Percent    = [int]$battery.EstimatedChargeRemaining
                Charging   = $charging
                StatusText = $text
                Error      = ''
            }
        }
    } catch {
        $result.Error = 'Não consegui ler a bateria: ' + $_.Exception.Message
    }
    $script:BatteryCache = @{ Time = $now; Result = $result }
    return $result
}

# -- Processo com mais uso de GPU (item 11, fallback) ------------
# O RTSS ja diz o nome do jogo; quando ele nao diz, este e o plano B:
# soma o uso do motor 3D por processo (contador do Windows) e pega
# o maior. A parte pura (Get-TopGpuProcessFromSamples) e testavel
# sem precisar de jogo aberto nem de contador real.
function Get-TopGpuProcessFromSamples {
    param([array]$Samples)
    $totals = @{}
    foreach ($s in $Samples) {
        if ($null -eq $s -or $null -eq $s.InstanceName) { continue }
        $m = [regex]::Match($s.InstanceName, 'pid_(\d+)')
        if (-not $m.Success) { continue }
        $pid = [int]$m.Groups[1].Value
        $v = [double]$s.CookedValue
        if ($v -lt 0) { $v = 0 }
        if (-not $totals.ContainsKey($pid)) { $totals[$pid] = 0.0 }
        $totals[$pid] += $v
    }
    if ($totals.Count -eq 0) { return $null }
    $best = ($totals.GetEnumerator() | Sort-Object Value -Descending | Select-Object -First 1)
    if ($best.Value -le 0) { return $null }
    return $best.Key
}
function Get-TopGpuProcessName {
    try {
        $counter = Get-Counter '\GPU Engine(*engtype_3D*)\Utilization Percentage' -ErrorAction Stop
        $pid = Get-TopGpuProcessFromSamples -Samples $counter.CounterSamples
        if ($null -eq $pid) { return $null }
        $proc = Get-Process -Id $pid -ErrorAction SilentlyContinue
        if ($null -eq $proc) { return $null }
        return ($proc.ProcessName + '.exe')
    } catch {
        return $null
    }
}

# -- Uso do proprio painel (item 18) -----------------------------
# CPU% do processo do painel entre duas amostras: (segundos de CPU
# gastos / segundos de parede) / nucleos * 100.
function Get-ProcessCpuPercent {
    param([double]$PrevCpuSeconds, [datetime]$PrevTime, [double]$CpuSeconds, [datetime]$Time, [int]$Cores = 1)
    $elapsed = ($Time - $PrevTime).TotalSeconds
    if ($elapsed -le 0 -or $Cores -le 0) { return $null }
    $pct = (($CpuSeconds - $PrevCpuSeconds) / $elapsed / $Cores) * 100
    if ($pct -lt 0) { $pct = 0 }
    if ($pct -gt 100) { $pct = 100 }
    return [math]::Round($pct, 1)
}

# -- Resumo para copiar (item 25) --------------------------------
# Texto curto com os numeros principais, para colar no chat ou
# guardar. Sem jogo, a linha de FPS some.
function Get-SummaryText {
    param($Stats, $Network, [string]$GameName = '', $PingMs = $null, $FpsMedia = $null, $FpsLow = $null)
    $lines = @()
    $lines += 'Painel de Sensores - ' + (Get-Date -Format 'dd/MM/yyyy HH:mm')
    if ($GameName) { $lines += 'Jogo: ' + $GameName }
    $cpu = if ($null -ne $Stats.CpuTemp) { "$($Stats.CpuTemp)°C $($Stats.CpuLoad)%" } else { '--' }
    $gpu = if ($null -ne $Stats.GpuTemp) { "$($Stats.GpuTemp)°C $($Stats.GpuLoad)%" } else { '--' }
    $lines += "CPU $cpu | GPU $gpu"
    if ($null -ne $Stats.Fps -and $Stats.Fps -gt 0) {
        $fpsLine = 'FPS ' + $Stats.Fps
        if ($null -ne $FpsMedia) { $fpsLine += " (média $FpsMedia" }
        if ($null -ne $FpsLow) { $fpsLine += ", 1% low $FpsLow" }
        if ($null -ne $FpsMedia) { $fpsLine += ')' }
        $lines += $fpsLine
    }
    if ($null -ne $Stats.RamUsedGB) {
        $lines += ('RAM {0:N1} / {1:N1} GB' -f $Stats.RamUsedGB, $Stats.RamTotalGB)
    }
    if ($null -ne $Stats.GpuVram) {
        $lines += ('VRAM {0:N2} GB' -f ($Stats.GpuVram / 1024))
    }
    if ($null -ne $Network -and $null -ne $Network.SessionTotalGB) {
        $lines += ('Internet: {0:N2} GB desde que ligou' -f $Network.SessionTotalGB)
    }
    if ($null -ne $PingMs) { $lines += "Ping: $PingMs ms" }
    return ($lines -join "`r`n")
}

# -- Resumo da sessao (item 13) ----------------------------------
# sessoes.json guarda as ultimas 50 sessoes, a mais recente por
# ultimo. O painel grava ao fechar; o menu "Ver ultimo resumo"
# mostra a ultima.
# No Windows PowerShell 5.1, o ConvertFrom-Json devolve uma lista
# JSON como UM objeto (a matriz inteira) e o @(...) nao a desembrulha;
# no PowerShell 7 ela vem item por item. Sem isto, no PC de verdade
# o ultimo resumo vinha com todos os jogos juntos e o arquivo ia
# aninhando listas a cada sessao salva.
function Convert-JsonToList {
    param($Parsed)
    if ($null -eq $Parsed) { return @() }
    if ($Parsed -is [Array]) { return $Parsed }
    return @($Parsed)
}
function Save-SessionSummary {
    param([string]$Path, $Summary)
    try {
        $list = @()
        if (Test-Path -LiteralPath $Path) {
            $existing = Get-Content -LiteralPath $Path -Raw -Encoding UTF8 | ConvertFrom-Json -ErrorAction Stop
            $list = @(Convert-JsonToList -Parsed $existing)
        }
        $list += $Summary
        while ($list.Count -gt 50) { $list = $list[1..($list.Count - 1)] }
        $json = $list | ConvertTo-Json -Depth 5 -ErrorAction Stop
        [System.IO.File]::WriteAllText($Path, $json, (New-Object System.Text.UTF8Encoding($false)))
        return $true
    } catch {
        throw New-Object InvalidOperationException('Não consegui salvar o resumo da sessão: ' + $_.Exception.Message)
    }
}
function Get-LastSessionSummary {
    param([string]$Path)
    try {
        if (-not (Test-Path -LiteralPath $Path)) { return $null }
        $parsed = Get-Content -LiteralPath $Path -Raw -Encoding UTF8 | ConvertFrom-Json -ErrorAction Stop
        $list = @(Convert-JsonToList -Parsed $parsed)
        if ($list.Count -eq 0) { return $null }
        return $list[$list.Count - 1]
    } catch {
        return $null
    }
}

# -- Recordes de todos os tempos (item 23) -----------------------
# recordes.json guarda os maiores valores ja vistos: temperatura da
# CPU/GPU, FPS, carga da CPU/GPU. So grava quando um recorde e
# batido. Devolve a lista dos recordes batidos nesta chamada (nomes
# simples, para mostrar "Novo recorde!" na tela).
$script:RecordsCache = @{ Path = ''; Data = $null }
function Get-AllTimeRecords {
    param([string]$Path)
    $defaults = [pscustomobject]@{
        MaiorTempCpu = $null; MaiorTempGpu = $null; MaiorFps = $null
        MaiorCargaCpu = $null; MaiorCargaGpu = $null; AtualizadoEm = ''
    }
    try {
        if ($Path -and (Test-Path -LiteralPath $Path)) {
            $json = Get-Content -LiteralPath $Path -Raw -Encoding UTF8 | ConvertFrom-Json -ErrorAction Stop
            if ($null -ne $json) {
                foreach ($key in @('MaiorTempCpu', 'MaiorTempGpu', 'MaiorFps', 'MaiorCargaCpu', 'MaiorCargaGpu')) {
                    if ($null -ne $json.$key) { $defaults.$key = $json.$key }
                }
                if ($json.AtualizadoEm) { $defaults.AtualizadoEm = [string]$json.AtualizadoEm }
            }
        }
    } catch {
        # Arquivo estragado: volta aos padroes e o proximo recorde
        # recria o arquivo.
    }
    return $defaults
}
function Update-AllTimeRecords {
    param([string]$Path, $CpuTemp, $GpuTemp, $Fps, $CpuLoad, $GpuLoad)
    if ($script:RecordsCache.Path -ne $Path -or $null -eq $script:RecordsCache.Data) {
        $script:RecordsCache = @{ Path = $Path; Data = (Get-AllTimeRecords -Path $Path) }
    }
    $records = $script:RecordsCache.Data
    $beaten = @()
    $checks = @(
        @{ Field = 'MaiorTempCpu'; Value = $CpuTemp; Label = 'maior temperatura da CPU' }
        @{ Field = 'MaiorTempGpu'; Value = $GpuTemp; Label = 'maior temperatura da GPU' }
        @{ Field = 'MaiorFps'; Value = $Fps; Label = 'melhor FPS' }
        @{ Field = 'MaiorCargaCpu'; Value = $CpuLoad; Label = 'maior carga da CPU' }
        @{ Field = 'MaiorCargaGpu'; Value = $GpuLoad; Label = 'maior carga da GPU' }
    )
    foreach ($check in $checks) {
        $v = $check.Value
        if ($null -eq $v -or $v -le 0) { continue }
        if ($null -eq $records.($check.Field) -or $v -gt $records.($check.Field)) {
            $records.($check.Field) = $v
            $beaten += $check.Label
        }
    }
    if ($beaten.Count -gt 0) {
        $records.AtualizadoEm = (Get-Date -Format 'yyyy-MM-dd HH:mm:ss')
        try {
            $json = $records | ConvertTo-Json -Depth 3 -ErrorAction Stop
            [System.IO.File]::WriteAllText($Path, $json, (New-Object System.Text.UTF8Encoding($false)))
        } catch {
            # Se nao gravar, o recorde continua valendo nesta sessao;
            # na proxima abertura, tenta de novo.
        }
    }
    return $beaten
}

# -- Perfil por jogo (item 28) -----------------------------------
# profiles.json: lista de { Jogo, Aviso, Critico, IntervaloMs }.
# O jogo e comparado sem a extensao .exe e sem diferenciar
# maiusculas de minusculas. Sem perfil para o jogo, devolve $null
# e valem os limites normais do config.json.
function Load-GameProfiles {
    param([string]$Path)
    try {
        if (-not $Path -or -not (Test-Path -LiteralPath $Path)) { return @() }
        $parsed = Get-Content -LiteralPath $Path -Raw -Encoding UTF8 | ConvertFrom-Json -ErrorAction Stop
        $list = @(Convert-JsonToList -Parsed $parsed)
        return @($list | Where-Object { $null -ne $_.Jogo -and $_.Jogo -ne '' })
    } catch {
        return @()
    }
}
function Get-GameProfile {
    param([array]$Profiles, [string]$GameName)
    if (-not $Profiles -or [string]::IsNullOrWhiteSpace($GameName)) { return $null }
    $base = [System.IO.Path]::GetFileNameWithoutExtension($GameName)
    foreach ($p in $Profiles) {
        $pBase = [System.IO.Path]::GetFileNameWithoutExtension([string]$p.Jogo)
        if ($pBase -eq $base) { return $p }
        if ($pBase -and ($base -like $pBase -or $pBase -like $base)) { return $p }
    }
    return $null
}

Export-ModuleMember -Function Get-SensorStats, Get-StaticHardware, Get-NetworkRates, Get-TemperatureState, Get-PanelConfig, Save-PanelConfig, Get-ShortHardwareName, Format-Clock, Get-SparklineRange, Get-FpsStats, Convert-BytesToGigabytes, Update-SessionNetworkTotals, Get-HwinfoValues, Get-StartupFolder, Get-StartupShortcutPath, Test-StartupEnabled, Set-StartupEnabled, Get-ThemePalette, Get-Bottleneck, Get-TemperatureTrend, Get-PingAverage, Measure-PingOnce, Get-DefaultGateway, Get-PingStats, Get-DiskStats, Get-BatteryInfo, Get-TopGpuProcessFromSamples, Get-TopGpuProcessName, Get-ProcessCpuPercent, Get-SummaryText, Save-SessionSummary, Get-LastSessionSummary, Get-AllTimeRecords, Update-AllTimeRecords, Load-GameProfiles, Get-GameProfile
