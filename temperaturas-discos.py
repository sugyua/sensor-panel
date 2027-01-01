#!/usr/bin/env python3
"""Sensor Panel 2.1.1: grava temperaturas-discos.json ao lado
deste arquivo para o painel ler sem elevacao.

Disco SATA como o E: (WD Blue) so entrega temperatura com admin;
quem roda elevado e a tarefa agendada "SensorPanelTemperaturas"
(/rl highest, a cada minuto, sem UAC por execucao). Criar uma vez,
como administrador:

  schtasks /create /tn SensorPanelTemperaturas /tr "\\"C:\\Program Files\\Python311\\pythonw.exe\\" \\"C:\\Users\\Sugya\\sensor-panel-rust\\temperaturas-discos.py\\"" /sc minute /mo 1 /rl highest /f

(Helper em Python, nao .cmd: o Avast colocou o .cmd em quarentena
e removeu a tarefa em 01/01/2027.)
"""
import json
import subprocess
import time
from pathlib import Path

PS = (
    "Get-PhysicalDisk | ForEach-Object { "
    "$c = $_ | Get-StorageReliabilityCounter -ErrorAction SilentlyContinue; "
    "if ($c -and $c.Temperature) { \"$($_.DeviceId) $($c.Temperature)\" } }"
)


def main() -> None:
    r = subprocess.run(
        ["powershell", "-NoProfile", "-Command", PS],
        capture_output=True, text=True, timeout=50,
        creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
    )
    discos = {}
    for linha in r.stdout.splitlines():
        partes = linha.split()
        if len(partes) == 2 and partes[0].isdigit():
            try:
                discos[partes[0]] = int(float(partes[1]))
            except ValueError:
                pass
    if not discos:
        return  # sem leitura: nao apaga a ultima boa; o painel ignora arquivo velho
    destino = Path(__file__).resolve().parent / "temperaturas-discos.json"
    tmp = destino.with_suffix(".json.tmp")
    tmp.write_text(
        json.dumps({"gerado_em": int(time.time()), "discos": discos}),
        encoding="utf-8",
    )
    tmp.replace(destino)


if __name__ == "__main__":
    main()
