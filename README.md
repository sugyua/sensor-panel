# Sensor Panel

Painel de sensores para Windows feito para uma telinha secundária de
**1280×400** (aqueles monitores ultrawide pequenos de mesa). Abre em
**tela cheia sem moldura** nesse monitor, atualiza a cada 1 segundo e
mostra, em quatro colunas:

- **GPU** — temperatura, carga, VRAM, hotspot, ventoinha, potência e clocks
- **CPU** — temperatura, carga, potência e núcleos
- **Memória** — uso, consumo somado CPU+GPU em W e custo estimado em R$/h
- **Desempenho** — relógio, FPS (média e 1% low), rede, ping, discos e recordes

![Sensor Panel em tela cheia na telinha 1280×400](docs/sensor-panel.png)

Escrito em **Rust** (núcleo de sensores + interface Tauri), num exe
único, sem PowerShell e sem instalador.

## Como usar

Baixe o zip da [release mais recente](../../releases/latest), extraia
numa pasta qualquer e abra `sensor-panel-ui.exe`.

- Ele procura um monitor 1280×400 e abre em tela cheia nele; sem essa
  telinha, abre em janela comum.
- **Esc** ou **F11** alterna tela cheia/janela.
- Ele **não aparece na barra de tarefas**: fica com ícone na bandeja
  do sistema (perto do relógio, possivelmente nos ícones ocultos).
  Clique no ícone mostra/oculta o painel; o menu do ícone tem
  **Configurações** e **Sair**. Fechar a janela (✕) só oculta para
  a bandeja.
- **Tecla C** (ou a engrenagem no canto, ao passar o mouse) abre as
  configurações: tamanho das letras (90–150%), tema
  escuro/claro/daltônico, tarifa de energia, avisos de temperatura
  crítica, ping e a visualização pelo celular.
- **Celular:** nas configurações dá para ligar um servidor só da rede
  de casa, com senha, e abrir pelo QR code da tela (o QR leva só o
  endereço, nunca a senha). Desligado por padrão; na primeira vez o
  Firewall do Windows pede permissão — permita só em redes privadas e
  não abra a porta no roteador.
- Configurações e recordes ficam em arquivos JSON ao lado do exe
  (`config.json`, `recordes-rust.json`, `window-state.json`).

## Requisitos e fontes dos sensores

- Windows 10/11 com WebView2 (já vem no Windows 11).
- **GPU AMD:** temperatura, hotspot, ventoinha, potência e clocks são
  lidos direto do driver (ADL), sem programa extra.
- **Temperatura/potência da CPU:** vêm do MSI Afterburner ou do
  HWiNFO, quando abertos. Sem eles, aparece `--` (nunca número
  inventado).
- **FPS:** vem do RTSS (acompanha o MSI Afterburner), com o jogo aberto.
- **Discos:** temperatura via IOCTL sem pedir administrador; alguns
  SSDs SATA recusam a leitura sem admin e mostram `--`.

### Por que a carga da GPU mostra dois números?

O painel mostra a carga pelo driver AMD (ADL) e pelo MSI Afterburner
lado a lado, rotulados. Eles medem de formas diferentes (janelas e
definições distintas), então os percentuais divergem mesmo com
temperatura, potência e ventoinha batendo exatamente. Em vez de
esconder a divergência, a tela explica.

## Compilar

Precisa do Rust (stable) no Windows:

```powershell
# interface (o painel)
cargo build --release --features ui --bin sensor-panel-ui

# só o núcleo de sensores (CLI JSON)
cargo build --release

# testes
cargo test
cargo test --features ui --bin sensor-panel-ui
```

O núcleo também roda sozinho no terminal:
`sensor-core.exe --once` imprime uma leitura em JSON e sai;
`--watch` imprime uma por segundo.

## Estrutura

- `src/` — núcleo de sensores, interface e servidor do celular
- `ui-dist/index.html` — a tela (HTML/CSS/JS estático, sem bundler)
- `legacy/` — a versão anterior em PowerShell (0.5.0), preservada

## História

Este painel nasceu em PowerShell/WPF e foi migrado para Rust em
dezembro de 2026, em fases: núcleo de sensores, interface, extras
(FPS, custo em R$/h, QR/celular, configurações) e troca definitiva.
Motivos: exe único sem scripts (antivírus implicava com os `.ps1`),
GPU lida direto do driver e FPS que a versão antiga não enxergava
mais. A versão PowerShell continua em `legacy/` e nas releases antigas.

## Licença

MIT — veja [LICENSE](LICENSE).
