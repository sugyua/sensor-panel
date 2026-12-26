# Fase 4 — troca definitiva para o Sensor Panel em Rust (checkpoint)

Início: 25/12/2026. Aprovada pelo Marcio ("trocar de vez").
Uma linha por item, só após verificar no PC real.

Progresso: 6/6

- [x] 1. Inventário antes da troca — Desktop: "Sensor Panel.lnk" ->
  powershell Painel.ps1 (antigo) e "Sensor Panel Rust (teste).lnk" ->
  sensor-panel-rust-pilot\sensor-panel-ui.exe. Inicializar:
  "Sensor Panel.lnk" -> antigo. Registro Run: nenhum painel.
  Tarefas ABRIRSENSOR/MUSESENSOR030 desativadas. Processos sessao 1:
  antigo (powershell Painel.ps1) e Rust (piloto) rodando. Config Rust:
  escuro, letras 120%, celular desligado, tarifa 1,2298, flags
  iniciar/atalho false. Pasta sensor-panel-rust ainda nao existe.
- [x] 2. Pasta definitiva C:\Users\sugya\sensor-panel-rust\ com exe
  novo 1.0.0 sem "(teste)" (4.544.512 bytes, sha confere com o build),
  sensor-core, config migrada (escuro/120%/celular desligado, flags
  iniciar/atalho true), recordes e window-state migrados, LEIA-ME com
  volta atras e atalhos antigos copiados para volta-atras\.
- [x] 3. Atalho oficial "Sensor Panel" na Area de Trabalho -> exe Rust
  definitivo, sem argumentos/script, alvo existe; atalho de teste
  removido (copia em volta-atras). So um atalho Sensor na Area de Trabalho.
- [x] 4. Inicializar: "Sensor Panel.lnk" -> exe Rust definitivo; antigo
  fora da inicializacao sem ser apagado (copia em volta-atras). So um
  painel na inicializacao; registro Run sem painel.
- [x] 5. Troca ao vivo: painel antigo e piloto fechados (so processos),
  Rust aberto pelo atalho oficial na sessao dele, tela cheia exata
  1280x400 em 2167,1440, print com dados ao vivo; fechado e reaberto
  pelo atalho uma vez, voltou igual. So o Rust rodando como painel.
  Estado final: escuro, letras 120%, celular desligado. Atalhos
  conferidos de novo apos a reabertura (sobreviveram ao Avast).
- [x] 6. Relatorio RELATORIO-FASE4.md com antes/depois, volta atras,
  pendencias dele e medicoes; print final print-fase4.png.
