# Fase 1 — núcleo completo em Rust (checkpoint)

Início: 25/12/2026. Painel 0.5.0 intocado (conferido rodando no fim, sessão 1).
Uma linha por item, só após verificar no PC real.

Progresso: 6/6 (item 4 parcial: 1 disco sem temperatura sem admin)

- [x] 1. GPU uso % + VRAM usada/total — ADL PMLog (uso 24–32%) + contador do
  Windows (VRAM usada bateu exata: 1.875.816.448 bytes; total 15,98 GiB via ADL)
- [x] 2. GPU temperatura/hotspot/ventoinha/potência/clocks — 43/51/58 °C,
  1.370 RPM/33%, 77 W (sensor board power), 1.510/2.425 MHz; confere com o
  Afterburner no mesmo momento (43/51/58 °C, 78 W, 1.369 RPM)
- [x] 3. CPU temperatura/potência — sessão do usuário com Afterburner aberto:
  56,5 °C e 66,3 W (outra leitura: 56,1 °C/70,7 W). Via SSH (sessão 0) sai
  null honesto, porque a memória do Afterburner não é Global; HWiNFO fechado
  no teste, caminho implementado mas não verificado com ele aberto
- [x] 4. Temperatura dos discos sem admin — parcial: NVMe C:/D: 40 °C,
  HDD F: 35–36 °C, SSD H: 33 °C via IOCTL (bate com o contador de
  confiabilidade do Windows); SSD E: (WD SATA) null — driver recusou o
  IOCTL (erros 1 e 1117); SMART exigiria admin, não pedido
- [x] 5. Rede throughput up/down — Ethernet escolhida entre 6 interfaces;
  taxa conferida contra Get-NetAdapterStatistics na mesma janela
- [x] 6. JSON v2 + testes 11/11 + comparação lado a lado + medições +
  RELATORIO-FASE1.md (exe 285.696 bytes; --watch 20,0 MB RAM; --once ~1,85 s)
