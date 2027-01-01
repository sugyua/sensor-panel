@echo off
rem Sensor Panel 2.1.1: grava a temperatura dos discos fisicos em
rem temperaturas-discos.json (ao lado deste arquivo) para o painel
rem ler sem elevacao. Disco SATA como o E: (WD Blue) so entrega
rem temperatura com admin; quem roda elevado e a tarefa agendada
rem "SensorPanelTemperaturas" (/rl highest, a cada minuto, sem UAC
rem por execucao). Criar a tarefa uma vez, como administrador:
rem   schtasks /create /tn SensorPanelTemperaturas /tr "C:\Users\Sugya\sensor-panel-rust\temperaturas-discos.cmd" /sc minute /mo 1 /rl highest /f
set "DEST=%~dp0temperaturas-discos.json"
powershell -NoProfile -Command "$d=@{}; Get-PhysicalDisk | ForEach-Object { $c = $_ | Get-StorageReliabilityCounter -ErrorAction SilentlyContinue; if ($c -and $c.Temperature) { $d[[string]$_.DeviceId] = [int]$c.Temperature } }; $j = @{ gerado_em = [int][double]::Parse((Get-Date -UFormat %%s)); discos = $d } | ConvertTo-Json -Compress; Set-Content -Path $env:DEST -Value $j -Encoding UTF8"
