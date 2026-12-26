# Sensor Panel — 10 itens aprovados pelo Marcio (26/12/2026)

Base: 1.1.5 publicada e instalada (RELATORIO-1.1.5.md). Lotes: A=v1.2.0 (1-3), B=v1.3.0 (4-7), C=v1.4.0 (8-10).
Formato: "N/10 — item — versão — prova" (linha só entra quando verificado).

10/10 — lote C concluído (v1.4.0 instalada no PC, Coroq rodando sem interrupção); lote B foi 7/10 na v1.3.0, lote A 3/10 na v1.2.0
1/10 — frame time real frame a frame + 0,1% low + stutters — v1.2.0 — anel do RTSS confirmado no PC real (buf @924, pos @5020, µs/frame); print real 87 FPS, frame time (último frame) 11,5 ms, 0,1% LOW 15, stutters 28
2/10 — resumo da sessão ao fechar o jogo — v1.2.0 — print simulado 1280x400 conferido + testes Rust/node (mín. 60s, clique/tecla/30s, ultima-sessao.json); fechamento de jogo real ainda não observado (ele não fechou o Coroq)
3/10 — VRAM e RAM no modo jogo — v1.2.0 — print real: VRAM 14,6/16,0 GB · 91% e RAM 18,9/31,9 GB · 59%; simulados 800x480/1024x600/vertical conferidos
4/10 — histórico por jogo — v1.3.0 — historico-jogos.json (20 sessões/jogo, 50 jogos), resumo "hoje vs melhor sessão"/"primeira sessão registrada"; testes Rust/node + print simulado do resumo; arquivo real só nasce ao fechar o jogo (ele não fechou o Coroq)
5/10 — layouts do modo jogo — v1.3.0 — 3 cartões (padrão)/FPS gigante/FPS+GPU/completo nas Configurações, persistentes; prints simulados dos 4 em 1280x400 + completo 800x480/vertical conferidos; print real no padrão dele
6/10 — linha do tempo de eventos — v1.3.0 — marcas de stutter/temp. crítica ≥85°C/ping >100ms com legenda, expiram com a janela; print real com marcas amarelas de stutter nos gráficos GPU/CPU; temp/ping provados em teste+simulado
7/10 — sensores que faltam — v1.3.0 — linha secundária clocks/ventoinhas: print real GPU 2,13 GHz · 1.562 RPM (38%) e CPU 4,65 GHz · ventoinha -- (sem fonte); disco E: é SSD SATA, NVMe tentado sem admin não resolve, opção de silenciar só esse aviso nas Configurações (desligada por padrão)
8/10 — proteção da telinha — v1.4.0 — noturno 23h-7h leve 25% com pausa no modo jogo (print real 02:32 jogando sem escurecer), parado 5 min/50% com idle GetLastInputInfo sem admin + carga baixa, pixel shift até 2 px/min; tudo desligável; testes Rust/node + print simulado noturno (intensidade forçada p/ visibilidade)
9/10 — controle pelo celular — v1.4.0 — lista branca (modo jogo/layout/tema/resumo+histórico/verificar atualização), 401 sem sessão e 400 fora da lista provados em teste Rust e no servidor real local, senha/tópico nunca nas respostas; servidor NÃO ligado no PC dele (ele liga se quiser); divergência antiga do phone.rs era só tarifa de teste, incorporada
10/10 — tela de descanso — v1.4.0 — relógio grande + consumo/custo do dia + clima Penha Circular via Open-Meteo (coords. aproximadas, cache 30 min, offline some o clima), entra após 10 min parado fora de jogo, nunca sobre o modo jogo; prints simulados com/sem clima conferidos; busca real do clima ainda não feita (429 da VM, sem retry) — acontece no PC dele no primeiro descanso
