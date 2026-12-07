# Sensor Panel para Windows — 0.3.0

Painel de sensores para Windows em PowerShell. Mostra temperatura, uso e
clock da CPU e da GPU, memória, FPS do jogo, rede e internet — num monitor
secundário (o padrão é 1280 × 400, dá para mudar no `config.json`).

> **Versão 0.3.0 publicada e testada no Windows:** 92 testes
> automáticos passando no PC, painel aberto e confirmado na tela,
> com sensores reais lendo (CPU, disco, ping, rede).

## Como usar

1. Instale o MSI Afterburner e o HWiNFO64 (ou só um dos dois).
   No Afterburner, deixe os sensores ativos na aba Monitoring.
   No HWiNFO, ative o Shared Memory Support.
2. Extraia o ZIP da release e dê duplo clique em `AbrirPainel.vbs`.
   (Ou no PowerShell: `powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Painel.ps1`.)
3. Feche com **Esc**. Botão direito abre o menu (configurações, modo
   compacto, copiar resumo, ajuda). Atalhos: **P** pausa, **C** copia,
   **M** modo compacto.

Não precisa de administrador nem de instalador. Não há EXE — é só script,
para qualquer um poder ler o que ele faz.

## O que mostra

- CPU e GPU: temperatura, carga, clock, ventoinha e potência.
- Ponto quente (hotspot) da GPU, temperatura por núcleo da CPU (detalhes ao clicar no cartão).
- Memória RAM e VRAM, disco C: (espaço livre) e temperatura do SSD.
- FPS do jogo, com média e 1% low por jogo, e o nome do jogo na tela.
- Rede (download/upload), total de internet desde que o PC ligou e ping.
- Mini-gráficos dos últimos 60 s, recorde de FPS e recordes de todos os tempos.
- Temas Escuro, Claro e Daltônico, letras grandes e perfil por jogo.
- Servidor web local (desligado por padrão) para ver os números no celular
  da rede de casa: `http://IP-DO-PC:8080`. **Só na rede de casa, sem senha —
  não abra a porta no roteador.**

Erros aparecem em português simples na barra de status (ex.: "Abra o
HWiNFO64 e ative Shared Memory Support") e no `Painel.log`.

## Estado atual / versão

- **0.3.0** (publicada): 20 melhorias sobre a 0.2.0. Arquivos:
  `Painel.ps1`, `Sensors.psm1`, `Sensors.cs`, `config.json`,
  `profiles.json`, `AbrirPainel.vbs`, `Atualizar.bat`, `Testar.ps1`,
  `LICENSE` (MIT), `VERSION`.
- Testes: 92 testes Pester. Para rodar: `.\Testar.ps1`.

## O que mudou recentemente

- **0.3.0:** nome do jogo na tela; detalhes por clique (núcleos, hotspot);
  resumo da sessão salvo; disco e SSD; ping; temas e letras grandes;
  intervalo adaptável; ver no celular; gargalo em linguagem simples
  ("CPU segurando a GPU"); aviso "Subindo rápido"; recordes de todos os
  tempos; modo compacto; copiar resumo; atalhos P/C/M; bateria e GPU
  ativa em notebook; perfil por jogo; leitores C# em `Sensors.cs`;
  ajuda dentro do painel.
- **0.2.0:** painel único unificado (antes eram dois programas),
  `config.json`, nomes de hardware detectados, mini-gráficos,
  configurações na tela, ventoinha e potência, alerta de temperatura,
  iniciar com o Windows e contador de internet desde que o PC ligou.
- **0.1.0 Beta:** primeira publicação (versão original + versão
  personalizada 1280 × 400, separadas).

## Limitações conhecidas

- Antivírus (ex.: Avast) pode apagar os scripts `.ps1`/`.vbs`/`.bat`
  achando que é vírus — se o painel sumir de repente, restaure os
  arquivos na quarentena do antivírus e coloque a pasta do painel
  nas exceções dele.
- Ventoinha, potência, hotspot e temperatura por núcleo dependem dos
  sensores que a placa publica no Afterburner/HWiNFO. Sem sensor,
  mostra "--" sem erro.
- O servidor web não tem senha: só na rede de casa.
