# Sensor Panel

Painel de sensores para Windows feito para uma telinha secundária
(ex.: aqueles monitores ultrawide pequenos de **1280×400** de mesa).
Abre em **tela cheia sem moldura** nesse monitor, atualiza a cada
1 segundo e mostra, em quatro colunas:

- **GPU** — temperatura, carga, VRAM, hotspot, ventoinha, potência e clocks
- **CPU** — temperatura, carga, potência e núcleos
- **Memória** — uso, consumo somado CPU+GPU em W, custo em R$/h e a
  conta de luz acumulada (hoje/semana/mês)
- **Desempenho** — relógio, FPS (média, 1% low e 0,1% low), rede, ping, discos e recordes

![Sensor Panel em tela cheia na telinha 1280×400](docs/sensor-panel.png)

Escrito em **Rust** (núcleo de sensores + interface Tauri), num exe
único, sem PowerShell e sem instalador.

## Novidades da 2.1.0 — as 3 redes na página do canal

- A página do canal na tela de espera agora mostra as **3 redes
  do Histórias da Madrugada lado a lado**: YouTube (views,
  inscritos, vídeos), Instagram (seguidores e posts) e TikTok
  (seguidores, curtidas, vídeos) — só números públicos reais,
  das páginas públicas sem login, cache de 6 h por rede com a
  idade rotulada. Views totais não são públicas no Instagram/
  TikTok, então lá o número principal é seguidores, rotulado
  pelo nome certo. Rede que bloquear a leitura pública sem
  login (o Instagram hoje redireciona para a tela de login)
  some da página sem inventar número; as outras continuam.
- O `canal.json` antigo (só YouTube) continua sendo lido e
  vira a leitura do YouTube no formato novo.

## Novidades da 2.0.1 — correções da QA completa

- Cartão **Desempenho** na telinha: o título e a legenda de
  stutter/temp/ping eram cortados (cartão mais alto que o
  espaço). Discos mais compactos e título/recordes/legenda
  nunca encolhem.
- **Acordar pelo celular/atalho** agora também acorda a
  espera que entrou pelo timer de 5 min (supressão de 60 s,
  igual ao clique na telinha). Antes, só a espera forçada
  acordava pelo comando.
- Rótulos da Memória encurtados para não truncar
  ("Consumo total (est.)", "Custo/h (est.)").

## Novidades da 2.0.0 — personalização e central do celular (roteiro 10/10)

O roteiro até a 2.0.0 está completo: os 10 itens entregues.

- **Temas e cor de destaque**: temas prontos novos (Roxo, Verde
  e Âmbar, além de Escuro, Claro e Daltônico) e cor de destaque
  editável nas Configurações e no celular — o texto do botão
  troca sozinho entre branco e preto para continuar legível.
  Sem escolher nada, o visual de sempre não muda.
- **Foto de fundo na espera**: envie da galeria pelo celular
  pareado ou escolha o arquivo nas Configurações. A foto é
  cortada para a telinha (1280x400), fica só neste PC
  (`espera-foto.img`) e ganha um véu escuro editável atrás do
  relógio para a leitura não sofrer. Remover é 1 clique.
- **Backup completo**: exportar configurações, recordes,
  histórico, consumo, perfis e a foto num arquivo só — nas
  Configurações (pasta `exportacoes`) ou por download no
  celular. PIN, sessões do celular e tópico de alerta ficam
  fora. Importar pede confirmação, guarda cópia do estado
  atual antes (`backup-antes-importar-...`) e mantém o
  pareamento do celular.
- **Central do celular**: a página pareada virou uma central
  em seções (Agora, Espera, Personalizar, Energia, Jogos,
  Discos e Alertas), com tudo dos lotes anteriores acessível
  e atalho na tela inicial com nome e ícone (Safari →
  Compartilhar → Adicionar à Tela de Início). Recarregar não
  pede o PIN de novo; sem sessão, tudo continua 401.

## Novidades da 1.9.1 — correção da página do canal

- A página pública do canal entrega as views no formato direto
  (`"viewCountText":"2.358 visualizações"`), que o parser da
  1.9.0 não reconhecia — a página do canal nunca apareceria na
  espera. Parser corrigido e testado com o formato real.

## Novidades da 1.9.0 — widgets na espera, perfis por jogo, discos

- **Páginas de widgets na espera**: a tela de descanso gira entre
  relógio/clima (principal, sempre), agenda do dia, views do
  canal Histórias da Madrugada e música tocando — tempo por
  página e páginas ligadas/desligadas nas Configurações e no
  celular. Fontes honestas: página sem dado real some da rotação.
  Agenda só com `agenda.json` local ao lado do painel (desligada
  por padrão, sem login novo); canal pela página pública com
  cache de 6 h e idade rotulada; música pelo título do player
  aberto (Spotify/VLC/etc.), só tocando. Atividade acorda igual
  e o jogo continua tendo prioridade.
- **Perfis por jogo**: layout do modo jogo e limites de alerta
  automáticos por jogo detectado, editáveis nas Configurações e
  no celular; jogo sem perfil usa o padrão. Criar perfil a
  partir do jogo atual em 1 clique (copia layout/limites atuais).
- **Saúde dos discos**: espaço livre por disco com tendência de
  enchimento dos registros diários próprios
  (`discos-historico.json`, começa a registrar na 1.9.0).
  Tendência só com 3+ dias — antes, "coletando dados". Aviso
  quando a projeção enche dentro do limite editável (padrão
  30 dias), pelos alertas do celular se já estiverem ligados.
  Visível nas Configurações e na página do celular.

## Novidades da 1.8.0 — conta de luz em gráfico, comparativo, alertas

- **Gráfico da conta de luz**: barrinhas dos últimos 7 dias nas
  Configurações e na página do celular, com total do mês do
  calendário e média por dia (só dos dias com registro). Dia sem
  registro aparece como barra vazia com `--` — nunca zero
  inventado.
- **Comparativo de sessões**: o resumo ao fechar o jogo e a
  página do celular mostram "hoje vs sua média" do mesmo jogo
  (FPS médio, 1% low, GPU máx e custo), com o número de sessões
  da média; com menos de 2 sessões anteriores, diz que falta
  sessão em vez de fingir média. **Exportar sessões** em JSON ou
  CSV: botões nas Configurações (pasta `exportacoes/`) e download
  autenticado na página do celular.
- **Alertas no celular completos**: temperatura crítica, VRAM no
  talo e disco enchendo, via ntfy, com **limites editáveis** nas
  Configurações e na página pareada (padrões 85 °C / 95% / 92%),
  botão "Enviar teste" nos dois lugares e anti-spam: uma vez por
  episódio, só rearma depois que a condição normaliza. Desligado
  por padrão; assinar continua pelo QR na telinha (o tópico nunca
  sai para o celular). Salvar configurações não derruba mais o
  servidor do celular se nada dele mudou — o pareamento segue.

## Novidades da 1.7.0 — espera agora, celular com QR+PIN, clima completo

- **Entrar em espera agora**: botão nas Configurações, atalho
  global de teclado (**Ctrl+Alt+D**, configurável) e pelo
  celular. A espera forçada não é acordada pelo timer — só por
  atividade (mouse/teclado/controle), pelo comando de acordar
  ou pelo atalho de novo. Com jogo aberto, o comando é recusado
  com aviso claro (o jogo continua tendo prioridade).
- **Celular de verdade**: ligue "Controle pelo celular" nas
  Configurações e aparece um **QR code na telinha** + um **PIN
  de 6 dígitos** só nela. Aponte a câmera do iPhone (mesmo
  Wi-Fi), abra a página, digite o PIN uma vez — o celular fica
  lembrado por 30 dias — e adicione à Tela de Início pelo
  Safari. Da página: sensores ao vivo, espera agora/acordar,
  minutos da espera, animações, layout do modo jogo, tema e
  verificar atualização. Só rede local, lista branca de
  comandos, 401 sem PIN/sessão, 5 PINs errados bloqueiam por
  1 min, e "Gerar novo PIN" desconecta os celulares pareados.
  Servidor desligado por padrão; se o Windows perguntar do
  Firewall, permita só em redes privadas.
- **Clima completo na espera**: além do atual, mínima/máxima de
  hoje, chance de chuva do dia e as próximas 3 horas, na mesma
  busca de 15 em 15 min.
- **Animação adaptativa**: jogando com a GPU saturada (≥95%),
  os gráficos descem de 20 para 10 e 5 desenhos/s para o painel
  não roubar FPS do jogo, e voltam a 20 fora do jogo. A taxa
  atual aparece nas Configurações.

## Novidades da 1.6.3 — clima de verdade na espera

- A linha do clima da tela de descanso agora aparece de verdade:
  a busca começa **ao abrir o painel** e renova a cada **15 min**
  (o dado atual do Open-Meteo muda nessa escala), a última
  leitura boa fica salva em `clima.json` ao lado do exe
  (sobrevive a restart; mais velha que 15 min mostra a idade,
  com mais de 3 h some em vez de fingir atual) e, se a linha
  estiver vazia ao entrar na espera, a tela repede em 5 s em vez
  de 60 s. Falha de rede tenta de novo em ~5 min, sem martelar
  a API. Antes a busca só disparava ao entrar no descanso e o
  print segundos depois saía sem clima.

## Novidades da 1.6.2 — relógio de descanso gigante, com segundos

- A tela de descanso aproveita a telinha de verdade: relógio
  dominante ocupando a maior parte da altura, **com segundos**
  (HH:MM:SS, segundos um pouco menores, números tabulares sem
  pular de largura), e data, clima e consumo/custo também
  maiores. Escala por `clamp` de vh/vw, sem estourar em telinha
  vertical/estreita. Pixel shift, escurecimento noturno e
  acordar por atividade inalterados.

## Novidades da 1.6.1 — diagnóstico de atividade no CLI

- `sensor-core --atividade` imprime o diagnóstico (idle
  unificado, fonte, controle conectado) em JSON.

## Novidades da 1.6.0 — atividade de verdade

- A tela de descanso (relógio) entra após **5 minutos sem
  nenhuma atividade**: mouse e teclado do sistema inteiro
  (`GetLastInputInfo`) **e controle** — DualSense (PS5, USB e
  Bluetooth, via HID cru sem admin/driver novo) e Xbox (XInput).
  Qualquer botão, gatilho ou analógico fora da zona morta
  (drift não conta) zera o timer; qualquer atividade acorda na
  hora. Jogando, o descanso nunca entra por cima. Só o instante
  da atividade é guardado, nunca qual tecla/botão foi apertado.
  Diagnóstico nas Configurações ("última atividade há Xs
  (fonte)" + controle conectado). Config antiga no padrão de
  10 min migra para 5; valor customizado é preservado.

## Novidades da 1.5.6 — animação ainda mais leve

- Frame time a ~20 desenhos/s, secundários a ~5/s, barras com
  transição curta (custo de compositing medido no PC).

## Novidades da 1.5.5 — animação mais leve

- Frame time a ~30 desenhos/s, secundários a ~10/s (a 60 fps o
  painel custou 56% de um núcleo medido no PC; antes das
  animações, ~15%). Rolagem continua suave.

## Novidades da 1.5.4 — consumo do PC inteiro

- Número principal de consumo/custo = **total estimado do PC na
  tomada**: (CPU + GPU medidos + restante estimado) ÷ eficiência
  da fonte. Ex.: 75 + 204 + 45 = 324 ÷ 0,87 ≈ **372 W**. Sem
  medidor de tomada, é estimativa rotulada; restante (45 W),
  eficiência (87%) e monitores (desligados por padrão; torre na
  tomada) editáveis nas Configurações. Conta de luz, resumo da
  sessão e descanso usam o total; histórico antigo (CPU+GPU) não
  reescrito, virada registrada em `consumo.json`
  (`formula_pc_desde_unix`).

## Novidades da 1.5.3 — animação ligada de verdade

- A configuração do painel manda mais que o `prefers-reduced-motion`
  que o WebView2 reportava (efeitos visuais personalizados do
  Windows): com "Animações fluidas" ligada, os gráficos rolam.

## Novidades da 1.5.2 — estado da animação no rodapé

- O rodapé mostra se os gráficos estão rolando ou por que estão
  pausados; erro de desenho não mata mais o motor de animação.

## Novidades da 1.5.1 — correção da rolagem

- Com jogo em tela cheia o WebView2 pode parar de disparar o
  `requestAnimationFrame` e o gráfico congelava; um timer de
  reserva (~30 fps) assume quando isso acontece e desliga
  sozinho quando o rAF volta.

## Novidades da 1.5.0 — animações fluidas

- **Gráfico de frame time estilo Afterburner**: últimos **10
  segundos** frame a frame rolando contínuo (antes: janela de
  ~2–3 s que pulava a cada segundo). Os frames chegam em lote de
  1 s e são revelados no ritmo real do jogo ao longo do segundo
  seguinte — gráfico ~1 s atrás do tempo real, nenhum frame
  inventado.
- **Envelope mínimo/máximo por coluna de pixel** (pico de stutter
  não some na decimação), referências tracejadas em **16,7 ms**
  (60 FPS) e **33,3 ms** (30 FPS) e escala estável em degraus com
  histerese (sobe na hora, desce devagar).
- Número do frame time = **mediana dos últimos 30 frames** a
  4×/s (não pisca); o gráfico segue com o dado bruto.
- Cargas e mini-gráficos rolam entre amostras de 1 s, marcas de
  evento acompanham, barras com transição suave e fade curto nas
  trocas de tela. **"Animações fluidas"** nas Configurações
  (padrão ligada; desligada volta ao desenho de 1 s), respeitando
  `prefers-reduced-motion`; pausa total na bandeja/descanso/
  escurecido, textos seguem no tick de 1 s.

## Novidades da 1.4.0 — proteção da telinha, celular e descanso

- **Proteção da telinha** (tudo desligável nas Configurações; é uma
  camada escura do app, sem mexer no brilho do monitor):
  escurecimento noturno por horário (padrão 23h–7h, leve, 25%, com
  pausa automática no modo jogo), escurecer com o PC parado
  (padrão 5 min sem jogo, sem teclado/mouse — tempo parado via
  `GetLastInputInfo`, sem admin — e com carga baixa, 50%) e pixel
  shift anti burn-in (até 2 px, ciclo de 1 min, sem cortar bordas).
- **Controle pelo celular** — na página do celular (senha, só rede
  de casa, desligado por padrão, QR sem senha): ligar/desligar o
  modo jogo, trocar layout e tema, ver resumo da última sessão e
  histórico, e disparar a verificação de atualização (só verificar;
  aplicar continua clique no PC). Lista branca fechada: nenhum
  comando arbitrário, e senha/tópico do alerta nunca nas respostas.
- **Tela de descanso** fora de jogo: relógio grande, consumo/custo
  do dia e clima da Penha Circular/Rio via
  [Open-Meteo](https://open-meteo.com/) (grátis, sem chave,
  coordenadas aproximadas do bairro, cache de 15 min, busca ao abrir). Entra após
  10 min parado (ajustável/desligável), nunca por cima do modo
  jogo, sai com jogo ou interação; sem internet, o clima some e o
  resto funciona.

## Novidades da 1.3.0 — histórico, layouts, eventos e sensores

- **Histórico por jogo** — sessões fechadas entram em
  `historico-jogos.json` (nome como vem do RTSS; últimas 20 sessões
  por jogo, no máximo 50 jogos). O resumo ao fechar compara hoje
  com a melhor sessão anterior do mesmo jogo (FPS médio e 1% low);
  primeira vez diz "primeira sessão registrada".
- **Layouts do modo jogo** nas Configurações, salvos: 3 cartões
  (padrão), FPS gigante, FPS + GPU e completo (FPS/GPU/CPU/Memória).
- **Linha do tempo de eventos** — marcas nos gráficos de stutter
  (amarelo), temperatura crítica ≥ 85 °C (vermelho) e ping alto
  > 100 ms (azul), com legenda; expiram com a janela do gráfico.
- **Clocks e ventoinhas** como linha secundária no modo jogo (GPU
  pelo driver AMD; CPU pelo Afterburner/HWiNFO; sem fonte, `--`).
- **Temperatura do disco** também tenta o log de saúde NVMe sem
  admin; o aviso conhecido do disco E: pode ser silenciado nas
  Configurações (só ele).

## Novidades da 1.2.0 — sessão de jogo

- **Frame time real frame a frame** — no modo jogo, o gráfico mostra
  os últimos frames de verdade e o valor é o tempo do último frame,
  lidos do anel de frame times do RTSS (sem admin, sem programa
  novo). Junto vêm o **0,1% low** (piores 0,1% frames da sessão;
  aparece depois de 1000 frames) e o **contador de stutters**
  (stutter = frame > 2× a mediana dos últimos 120 frames e > 25 ms).
  Sem o anel numa leitura, volta para o frame time médio de cada
  segundo, rotulado como média.
- **Resumo da sessão ao fechar o jogo** — tempo, FPS médio, 1% low,
  0,1% low, temperatura máxima GPU/CPU, consumo médio e custo em R$
  da sessão (tarifa das Configurações). Fecha com clique/tecla ou
  sozinho em 30s; sessão com menos de 60s não mostra. A última
  sessão fica em `ultima-sessao.json` ao lado do exe.
- **VRAM e RAM no modo jogo** — barrinhas com % e GB nos cartões da
  GPU e da CPU. Sem fonte, `--`.

## Novidades da 1.1.5

- **Checagem de atualização de hora em hora** — antes era ao abrir e
  1×/dia; agora versão nova publicada com o painel aberto vira botão
  de atualização na tela em até 1 hora, sem precisar reabrir.
  Desligar a checagem automática nas Configurações continua valendo.

## Novidades da 1.1.4

- **Gráfico de frame time no modo jogo** — abaixo do FPS, com o valor
  atual em ms. É o frame time médio de cada segundo (1000 ÷ FPS do
  RTSS), não o tempo de cada frame; escala adaptativa de 20 a 50 ms
  para o pico de stutter aparecer sem achatar a curva.
- **Números e textos maiores, cartões centralizados** — no modo jogo,
  nome, temperatura/FPS e carga ficam no centro dos três cartões,
  com os gráficos na largura total.

## Novidades da 1.1.3

- **Botão de atualização na tela principal** — quando há versão nova,
  aparece um botão grande no rodapé ("⬆ Atualizar para X.Y.Z"); um
  clique baixa e aplica, com sha256 conferido e a versão anterior
  guardada. Sem atualização disponível, o botão não aparece — nada
  ocupando espaço na telinha. O botão das Configurações continua igual.
- **Modo jogo aproveita o espaço** — números maiores e gráficos de
  carga mais altos preenchendo os cartões.

## Novidades da 1.1.0

- **Atualização automática** — checa a release nova no GitHub ao abrir
  e 1x/dia e avisa no rodapé/configurações. Baixar e aplicar é clique
  seu: o zip vem do GitHub oficial do projeto, o **sha256 é conferido**
  antes da troca e a versão anterior fica guardada em
  `atualizacao/backup-<versão>` para voltar atrás.
- **Conta de luz do mês** — acumula o consumo CPU+GPU por dia
  (`consumo.json`) e mostra hoje/semana/mês em R$ e kWh. Começa a
  contar da instalação, só com o painel aberto; é soma parcial
  CPU+GPU, não é a tomada.
- **Modo jogo** — com jogo capturado pelo RTSS, a tela muda sozinha
  para FPS e temperaturas gigantes; fechou o jogo, volta ao normal.
  Dá para desligar nas configurações; a tecla **G** mostra a prévia.
- **Qualquer telinha** — o layout se adapta a outras resoluções
  (1920×480, 1024×600, 800×480) e a telinha em pé (400×1280).
- **Alerta no celular** — temperatura crítica ou disco quase cheio
  avisa no telefone via [ntfy](https://ntfy.sh), sem conta e sem
  custo. Desligado por padrão; ao ligar nas configurações aparece um
  QR para assinar no app ntfy. O aviso sai pela internet para o
  ntfy.sh e o tópico é aleatório, guardado só no seu `config.json`.

## Como usar

Baixe o zip da [release mais recente](../../releases/latest), extraia
numa pasta qualquer e abra `sensor-panel-ui.exe`.

- Ele procura um monitor 1280×400 e abre em tela cheia nele; sem essa
  telinha, abre em janela comum e o layout se adapta ao tamanho.
- **Esc** ou **F11** alterna tela cheia/janela. **Tecla G** mostra a
  prévia do modo jogo.
- Ele **não aparece na barra de tarefas**: fica com ícone na bandeja
  do sistema (perto do relógio, possivelmente nos ícones ocultos).
  Clique no ícone mostra/oculta o painel; o menu do ícone tem
  **Configurações**, **Verificar atualização** e **Sair**. Fechar a
  janela (✕) só oculta para a bandeja.
- **Tecla C** (ou a engrenagem no canto, ao passar o mouse) abre as
  configurações: tamanho das letras (90–150%), tema
  escuro/claro/daltônico, tarifa de energia, avisos de temperatura
  crítica, ping, modo jogo, atualização, conta de luz, alerta no
  celular e a visualização pelo celular.
- **Celular:** nas configurações dá para ligar um servidor só da rede
  de casa, com senha, e abrir pelo QR code da tela (o QR leva só o
  endereço, nunca a senha). Desligado por padrão; na primeira vez o
  Firewall do Windows pede permissão — permita só em redes privadas e
  não abra a porta no roteador. Com ele ligado, o celular também
  controla modo jogo/layout/tema e vê o resumo da última sessão.
- Configurações, recordes, consumo e a última sessão de jogo ficam
  em arquivos JSON ao lado do exe (`config.json`,
  `recordes-rust.json`, `consumo.json`, `ultima-sessao.json`,
  `window-state.json`).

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
`--watch` imprime uma por segundo; `--atualizacao` checa a release
nova no GitHub.

## Estrutura

- `src/` — núcleo de sensores, interface, servidor do celular,
  atualização, conta de luz e alerta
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
