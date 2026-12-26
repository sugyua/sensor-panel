# Protótipo nativo do Sensor Panel (item 8 da 1.1.0)

Interface nativa em Rust (egui/eframe 0.29), janela 1280x400 sem moldura,
4 cartões replicando o visual aprovado do `ui-dist/index.html`
(mesmas cores, Segoe UI do Windows, barras, mini-gráficos, rodapé).
Dados de exemplo realistas animados de leve; relógio real.
**Não é a instalação oficial** — pasta separada nos dois lados:
- local: `~/workspace/rust-pilot-sensor-panel/prototipo-nativo/`
- PC: `C:\Users\sugya\sensor-panel-rust-pilot\prototipo-nativo\`

## Resultado medido (25/12/2026, ~19h18, mesmo método/momento)

Método: `GetProcessMemoryInfo` (WorkingSetSize + PrivateUsage),
3 amostras de 2 em 2 s, mediana. Oficial = árvore inteira
(sensor-panel-ui + 6 msedgewebview2 filhos).

| | Working set | Privada |
|---|---|---|
| Oficial Tauri/WebView2 (7 processos) | 152,1 MB | 251,8 MB |
| Protótipo egui + glow (OpenGL), 1 processo | 186,8 MB | 369,3 MB |

**egui/glow NÃO serve neste PC**: usa mais que o Tauri. Suspeita:
alocação privada do driver OpenGL da AMD (RX 7800 XT) — e o overlay
do RTSS/Afterburner injeta na janela OpenGL (aparece no print,
canto superior esquerdo), o que também é problema para produto.
Exe glow: 3,17 MB. Build limpo das dependências: ~1min23s
(19:12:25→19:13:48 no log, com outro build rodando em paralelo no PC);
rebuild só do crate principal: 52 s.

Tentativa seguinte: mesmo código com renderer **wgpu** (DX12/Vulkan)
— build em andamento quando o SSH do PC parou de aceitar conexão
(servidor fecha na autenticação; PC possivelmente saturado com dois
builds LTO em paralelo). Medição do wgpu pendente de reconexão.

Se wgpu também ficar pesado, os caminhos honestos restantes são:
1. **Slint com renderer software** (sem GPU/OpenGL, sem hook do RTSS);
2. **Win32 direto (GDI/Direct2D via windows-sys)** — desenho manual,
   memória mínima esperada, mais código de layout;
3. Manter Tauri e otimizar o WebView2 (ex.: limitar processos/cache).

## O que falta para empatar com o oficial (além da memória)

- Dados reais: ligar no sensor-core (ADL, Afterburner/HWiNFO, RTSS,
  rede, discos, recordes) — hoje é exemplo animado.
- Configurações (letras 90–150%, tema escuro/claro/daltônico, tarifa,
  ping, avisos/som, celular+QR, iniciar com Windows).
- Bandeja do sistema, instância única, ocultar/restaurar, atalho oficial.
- Modo jogo / tela cheia, responsivo e vertical (hoje layout fixo
  1280x400; escala só pela janela fixa).
- Aviso de crítico (cartão pisca + som), botões de janela no hover
  (hoje só fechar; faltam engrenagem e tela cheia).
- Fontes: usa Segoe UI do Windows em tempo de execução (ok neste PC;
  empacotar/licença se for distribuir).
- RTSS: garantir que o overlay não injeta na janela (perfil de exclusão
  ou renderer software).

## Arquivos

- `src/main.rs` — protótipo inteiro (desenho manual no painter do egui).
- `print_e_mede.py` — abre na sessão 1, print 1280x400, mede os dois, fecha só o protótipo.
- `probe_sessao1.py` — monitores/janelas da sessão 1.
- Print: `../print-prototipo-nativo.png` (versão glow, com overlay RTSS visível).
