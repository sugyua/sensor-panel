# Publicar a versão 0.3.0 — checklist

> **0.3.0 publicada no GitHub em 2026-12-07** (92 testes passando no
> PC, painel aberto e confirmado na tela). Passos abaixo foram os
> seguidos na publicação; manter como referência para a próxima versão.

## O que está pronto

- Código da 0.3.0 na pasta `nova-versao/` (só local, nada no GitHub).
- `VERSION` com `0.3.0`.
- ZIP + SHA256 gerados em `sensor-panel-nova-versao.zip` (na pasta
  `sensor-panel-analise/`), com os arquivos da lista abaixo.
- Workflows `.github/workflows/ci.yml` e `release.yml` preparados.
- Notas da versão no fim deste arquivo e no `README-NOVA-VERSAO.md`.

## Arquivos da release (o ZIP tem só estes, sem EXE)

- `Painel.ps1`
- `Sensors.psm1`
- `Sensors.cs`
- `config.json`
- `profiles.json`
- `AbrirPainel.vbs`
- `Atualizar.bat`
- `Testar.ps1`
- `README-NOVA-VERSAO.md`
- `LICENSE`
- `VERSION`
- `PUBLICAR.md`

## Checklist de publicação

1. Rode os testes no Windows, na pasta `nova-versao/`:
   ```powershell
   powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Testar.ps1
   ```
   Tem que dar `Tudo certo.` e todos os testes passando.
2. Teste o painel no PC do Marcio (roteiro em
   `README-NOVA-VERSAO.md`, seção "Como testar a 0.3.0 no Windows").
3. Copie a pasta `nova-versao/` por cima dos arquivos do repositório
   `sugyua/sensor-panel` (não apague a pasta `.github/`).
4. Confira o que mudou antes de enviar:
   ```powershell
   git status
   git diff --stat
   ```
5. Envie para o GitHub:
   ```powershell
   git add .
   git commit -m "Sensor Panel 0.3.0"
   git push
   ```
6. Crie a tag da versão e envie:
   ```powershell
   git tag v0.3.0
   git push origin v0.3.0
   ```
7. A tag dispara o workflow `release.yml`: ele roda os testes, gera
   o ZIP `sensor-panel-0.3.0-windows.zip` e o SHA256 e publica a
   release no GitHub com esses dois arquivos.
8. Confira na página de releases do repositório se o ZIP e o
   `.sha256` estão lá, e baixe o ZIP para testar a instalação limpa
   (extrair e abrir pelo `AbrirPainel.vbs`).

## Se a release automática falhar

- Veja o log em Actions > Release no GitHub.
- O mais comum é o `Testar.ps1` reprovar: corrija, suba outro
  commit e crie a tag de novo (apague a tag antiga com
  `git tag -d v0.3.0` e `git push origin :refs/tags/v0.3.0`).
- Dá para gerar o ZIP na mão no Windows, na pasta `nova-versao/`:
  ```powershell
  $version = (Get-Content VERSION -Raw).Trim()
  $zip = "sensor-panel-$version-windows.zip"
  $files = @(
    'Painel.ps1', 'Sensors.psm1', 'Sensors.cs', 'config.json',
    'profiles.json', 'AbrirPainel.vbs', 'Atualizar.bat', 'Testar.ps1',
    'README-NOVA-VERSAO.md', 'LICENSE', 'VERSION', 'PUBLICAR.md'
  )
  Compress-Archive -Path $files -DestinationPath $zip
  (Get-FileHash $zip -Algorithm SHA256).Hash + "  $zip" | Out-File -FilePath "$zip.sha256" -Encoding ascii
  ```

## Notas da versão 0.3.0

- Nome do jogo na tela (RTSS, com fallback pelo processo com mais
  GPU) e média/1% low por jogo na sessão.
- Clique no cartão da CPU ou da GPU abre os detalhes (por núcleo,
  hotspot, clock da memória, ventoinha e potência).
- Resumo da sessão salvo em `sessoes.json` e menu "Ver último resumo".
- Ponto quente da GPU (hotspot) com cor própria de aviso.
- Disco C: (espaço livre) e temperatura do SSD/NVMe no cartão de
  Memória.
- Ping (gateway e 8.8.8.8) no cartão Desempenho.
- Temas Escuro, Claro e Daltônico e opção "Letras grandes" nas
  configurações, aplicados sem reabrir.
- Intervalo adaptável (1 s com jogo, 2 s sem jogo e estável) e uso
  do próprio painel na barra de status.
- Servidor web local (desligado por padrão) para ver os números no
  celular/navegador da rede de casa.
- Gargalo em linguagem simples ("CPU segurando a GPU",
  "GPU no limite", "Memória cheia").
- Aviso "Subindo rápido" antes de chegar no crítico.
- Recordes de todos os tempos em `recordes.json`, com
  "Novo recorde!" na tela.
- Modo compacto (só temperaturas + FPS) no menu e na tecla M.
- "Copiar resumo" no menu e na tecla C.
- Atalhos: P pausa/retoma, C copia, M compacto, ESC fecha.
- Bateria e GPU ativa (integrada/dedicada) em notebooks; no desktop
  ficam escondidas.
- Perfil por jogo em `profiles.json` (limites e intervalo próprios,
  aplicados sozinhos).
- Leitores em C# (HWiNFO/Afterburner/RTSS) extraídos para
  `Sensors.cs`, compilado pelo `Add-Type`; o painel continua em
  PowerShell (a reescrita completa em WPF é um projeto à parte).
- Ajuda dentro do painel: "Ajuda: o que significa cada número".
