# Fase 3 — extras do Sensor Panel em Rust (checkpoint)

Início: 25/12/2026. Aprovada pelo Marcio ("Pode seguir com a fase 3").
Painel 0.5.0 intocado; troca definitiva é fase 4, fora desta fase.
Uma linha por item, só após verificar no PC real.

Progresso: 8/8 (itens 1 e 4 com pendência registrada do Marcio)

- [x] 1. FPS/médio/1% low + nome do jogo via RTSS — caminho de leitura
  provado no PC: mapa local da sessão, assinatura real "SSTR"
  (o Sensors.cs do painel atual usa Global\ + outra assinatura e hoje
  também não enxerga o RTSS). Tela mostra "-- FPS · sem jogo" honesto
  com RTSS aberto e nenhum app capturando frames. PENDENTE dele:
  conferir com um jogo aberto (não abri jogo pesado por conta própria).
- [x] 2. Consumo CPU+GPU em W + R$/h — print: 129-153 W, R$ 0,16-0,19/h
  com tarifa 1,2298, rotulado soma parcial, tarifa editável na config.
- [x] 3. Mini-gráficos de 5 minutos — 300 amostras de 1s, rótulo
  "últimos 5 min", altura pequena mantida (print conferido).
- [x] 4. QR/celular — servidor local com senha provado no PC: login,
  /api 401 sem sessão, 401 senha errada, 200 + JSON schema 3 com sessão;
  desligado por padrão, QR só com a URL. PENDENTE dele: o Firewall do
  Windows pediu permissão ao ligar (print conferido); não cliquei em
  Permitir — ele permite só redes privadas quando for usar.
- [x] 5. Configurações na tela com persistência — overlay pela tecla C/
  engrenagem (print), salvar grava config.json e relê; fechar/reabrir
  com tema claro + letras 135% aplicados provou a leitura na abertura;
  estado final restaurado (escuro, 120%, celular desligado).
- [x] 6. Avisos de crítico + ping + recordes — ping 2-4 ms na tela
  (ICMP, cache 5s); recordes-rust.json gravando (GPU 45 °C, CPU 61 °C),
  sem tocar nos do painel atual; cartão pisca + som opcional a partir
  de 85 °C (som não disparado no teste).
- [x] 7. Inicialização/atalho oficial só preparados — campos na config
  e caixas desligadas/travadas na tela, com a explicação da fase 4.
  Nada ativado, atalho/inicialização do 0.5.0 intocados.
- [x] 8. Integração — testes 19/19 (núcleo) + 3/3 (interface), print
  final print-fase3.png em tela cheia na telinha, medições e
  RELATORIO-FASE3.md com go/no-go para a fase 4.
