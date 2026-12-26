# Fase 2 — interface Tauri (checkpoint)

Início: 25/12/2026. Painel 0.5.0 intocado (rodando atrás, na telinha).
Uma linha por item, só após verificar no PC real.

Correções do Marcio ao vivo, aplicadas e verificadas:
- 16:49 "o painel em rust não esta no monitor certo" → passou a abrir
  na telinha 1280x400 em (2167,1440), a do painel atual (monitores
  conferidos: ultrawide 3440x1440 em (0,0), 2560x1080 em (-2560,196),
  telinha 1280x400 em (2167,1440)). Como o painel atual é topmost,
  o Rust na telinha também fica por cima, senão abre atrás dele.
- 17:06 "ele ainda aparece em modo janela e não em tela cheia" →
  fullscreen de verdade na telinha (sem barra de título/bordas,
  retângulo exato 2167,1440 1280x400), Esc/F11 alterna, botões no
  canto ao passar o mouse, estado lembrado entre aberturas.

- 17:16 "diminua o tamanho dos graficos do painel" → mini-gráficos
  com altura fixa pequena (~metade ou menos), barras mais finas,
  espaço devolvido aos números/textos.

Progresso: 5/5

- [x] 1. App Tauri compilando no PC só com cargo (frontend estático
  embutido, sem bundler; WebView2 já presente), exe único de
  4.408.832 bytes, núcleo embutido em thread dedicada, sem PowerShell
  e sem servidor local. Avast não bloqueou nas aberturas testadas.
- [x] 2. Layout fiel: GPU 1ª, CPU 2ª, Memória 3ª, Desempenho 4ª
  (relógio grande, rede, discos), barras de uso/VRAM com %, letras
  grandes, tema escuro, alerta vermelho no crítico, mini-gráfico de
  60s por cartão, sem faixa de frametime. Conferido em print na
  telinha cheia e em janela normal 1280x400, sem corte nem sobra.
- [x] 3. Dados ao vivo ~1x/s do núcleo, null = "--" (SSD E:,
  CPU sem fonte), divergência da GPU na tela com os dois valores
  rotulados (ex.: 27% ADL × 10% Afterburner no print final).
- [x] 4. Abre pelo atalho "Sensor Panel Rust (teste)" direto pro exe,
  em tela cheia na telinha, lembra monitor/posição/fullscreen
  (fechar e reabrir pelo atalho conferido; Esc sai, F11 volta).
  Print final: print-fase2.png (telinha cheia).
- [x] 5. Medições no mesmo momento: árvore do app 157 MB de RAM
  (36,9 MB processo principal + 120,1 MB WebView2) × 379,6 MB do
  painel atual; CPU do processo principal 0,12s em 10s. Valores da
  tela conferidos contra o núcleo/Afterburner. Testes do núcleo 11/11.
  Relatório RELATORIO-FASE2.md com go/no-go da fase 3.
