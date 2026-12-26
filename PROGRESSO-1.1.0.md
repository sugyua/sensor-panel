# Sensor Panel 1.1.0 — itens 1, 2, 3, 7, 8, 9

Data: 25/12/2026. Contagem final: **5/6 entregues e verificados**;
item 8 prototipado/medida e não substituído pela trava de qualidade.
Relatório completo: RELATORIO-1.1.0.md.

- [x] 1. Atualização automática — checagem ao abrir/1x dia, aviso,
  botão Atualizar, download do GitHub oficial com sha256 conferido,
  backup e volta atrás. Prova real no PC: checagem sem downgrade
  (1.1.0 × release 1.0.1) e download+conferência do zip 1.0.1.
  Troca de exe não exercitada de ponta a ponta (só havia release
  mais velha).
- [x] 2. Conta de luz do mês — consumo.json por dia, hoje/semana/mês
  R$/kWh. Prova real: 0,002679 kWh nos primeiros ~69s e print real
  com hoje/mês na tela.
- [x] 3. Modo jogo — FPS/temperaturas gigantes com jogo (RTSS),
  histerese, tecla G prévia, opção de desligar. Print simulado e
  disparo real no PC; correção aplicada para não entrar com app de
  desktop a 1–2 FPS (só FPS ≥15). Conferência jogando é dele.
- [x] 7. Qualquer telinha — prints simulados 1280×400, 1920×480,
  1024×600, 800×480 e vertical 400×1280 (via iframe, pois o Edge
  headless tem largura mínima de 492px).
- [ ] 8. Menos memória — protótipo egui empatou no visual, mas usou
  MAIS memória (186,8/369,3 MB contra 152,1/251,8 MB do Tauri) e o
  RTSS injeta overlay na janela OpenGL. Interface Tauri mantida;
  wgpu não medido (SSH caiu no build). Protótipo em prototipo-nativo/.
- [x] 9. Alerta no celular — ntfy desligado por padrão, tópico
  aleatório só no PC dele, QR de assinatura, anti-spam. Prova de
  envio do PC com tópico descartável aceita e lida de volta do
  serviço. Assinar o QR no telefone é dele.

Instalação: por cima na pasta oficial, aberta pelo atalho, print real
print-110-real.png, config/recordes com hash idêntico, backup da
1.0.1 guardado. Testes núcleo 31/31, interface 5/5.
GitHub: commit 8b93cf330ba33f55226a51aaeeea6c07d8a18069, CI verde
0 artefatos, release v1.1.0 Latest com zip (2.196.174 bytes) +
sha256, workflow Release verde 0 artefatos, página conferida no ar.
