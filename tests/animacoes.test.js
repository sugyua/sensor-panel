// 1.5.0: animacoes fluidas — replay do lote de frames, envelope
// min/max por pixel, escala com histerese, pausa sem visibilidade.
// Rode com: node tests/animacoes.test.js
const fs = require("fs");
const path = require("path");
const vm = require("vm");

const html = fs.readFileSync(
  path.join(__dirname, "..", "ui-dist", "index.html"), "utf8");
const libRs = fs.readFileSync(
  path.join(__dirname, "..", "src", "lib.rs"), "utf8");

let falhas = 0;
function ok(cond, nome) {
  console.log((cond ? "ok   " : "FALHOU ") + nome);
  if (!cond) falhas++;
}
function extrai(nome) {
  const m = html.match(new RegExp("function " + nome + "\\([^)]*\\) \\{[\\s\\S]*?\\n\\}"));
  if (!m) { console.error("FALHOU: " + nome + " nao encontrada"); process.exit(1); }
  return eval("(" + m[0].replace("function " + nome, "function") + ")");
}
const medianaValores = extrai("medianaValores");
const novosFramesDoLote = extrai("novosFramesDoLote");
const envelopeTempo = extrai("envelopeTempo");
const tetoDesejado = extrai("tetoDesejado");
// escalaFrametime usa tetoDesejado/FT_TETOS do escopo: injeta.
const FT_TETOS = [20, 25, 33.3, 50, 66.7, 100, 133.3, 200];
const escalaFrametime = extrai("escalaFrametime");
const animacaoDeveRodar = extrai("animacaoDeveRodar");
const fracaoRolagem = extrai("fracaoRolagem");
const precisaReserva = extrai("precisaReserva");

// Mediana (rotulo que nao pisca).
ok(medianaValores([11, 12, 60]) === 12, "mediana ignora o pico isolado");
ok(medianaValores([10, 20]) === 15, "mediana par = media dos meios");
ok(medianaValores([]) === null && medianaValores([null]) === null,
   "sem frames = null (sem inventar)");

// Frames novos do lote pelo contador total da sessao.
ok(JSON.stringify(novosFramesDoLote([1, 2, 3, 4], 104, 102)) === "[3,4]",
   "lote: so os frames novos entram no replay");
ok(novosFramesDoLote([1, 2], 100, 100).length === 0, "lote repetido: nada novo");
ok(novosFramesDoLote([1, 2], 200, 100) === null,
   "lote maior que a janela: recomeca (null)");
ok(novosFramesDoLote([1, 2], 10, null) === null, "primeira leitura: recomeca");

// Envelope min/max por coluna: pico nao some na decimacao.
const frames900 = Array(900).fill(11.1);
frames900[450] = 60;
const env = envelopeTempo(frames900, 10000, 380);
const maiorCol = Math.max(...env.filter(Boolean).map(c => c.max));
ok(maiorCol === 60, "pico de 60ms preservado no envelope (" + maiorCol + ")");
ok(env.filter(Boolean).filter(c => c.min <= 11.1).length > 300,
   "colunas normais tem minimo do frame normal");
ok(env.filter(Boolean).every(c => c.min <= c.max), "envelope sempre min <= max");
const fim = envelopeTempo([11, 11, 11, 33], 10000, 100);
ok(fim[99] && fim[99].max === 33, "frame mais novo na borda direita");
ok(envelopeTempo([], 10000, 10).every(c => c === null), "sem frames: envelope vazio");
// Marca de stutter alinhada com o pico: idade da marca (soma dos
// frames depois dele) e coluna do envelope apontam o mesmo x.
{
  const idade = frames900.slice(451).reduce((a, b) => a + b, 0);
  const fracMarca = 1 - idade / 10000;
  const colPico = env.findIndex(c => c && c.max === 60);
  ok(Math.abs(fracMarca - colPico / 379) < 0.01,
     "marca de stutter sobre o pico (frac " + fracMarca.toFixed(3) +
     " vs coluna " + (colPico / 379).toFixed(3) + ")");
}

// Escala com histerese: sobe na hora, desce devagar, nao danca.
ok(tetoDesejado(11) === 20 && tetoDesejado(30) === 50, "degraus da escala");
ok(escalaFrametime(20, 40, 0) === 50, "estourou: teto sobe na hora");
ok(escalaFrametime(50, 11, 0) === 50, "calmo ha pouco: teto nao desce");
ok(escalaFrametime(50, 11, 4.9) === 50, "antes de 5s calmo: teto fica");
ok(escalaFrametime(50, 11, 5) === 33.3, "apos 5s calmo: desce um degrau");
ok(escalaFrametime(20, 11, 99) === 20, "teto minimo nao desce mais");

// Pausa do motor: bandeja/descanso/escurecido/reduzido/desligado.
const base = {ligada: true, rafDisponivel: true, movimentoReduzido: false,
              visivel: true, descanso: false, escurecimento: 0};
ok(animacaoDeveRodar(base) === true, "visivel e ligada: anima");
ok(animacaoDeveRodar({...base, visivel: false}) === false, "bandeja/oculto: pausa");
ok(animacaoDeveRodar({...base, descanso: true}) === false, "descanso: pausa");
ok(animacaoDeveRodar({...base, escurecimento: 50}) === false, "escurecido forte: pausa");
ok(animacaoDeveRodar({...base, escurecimento: 25}) === true, "noturno leve: continua");
ok(animacaoDeveRodar({...base, ligada: false}) === false, "config desligada: nao anima");
ok(animacaoDeveRodar({...base, movimentoReduzido: true}) === true,
   "1.5.3: config do painel manda mais que o movimento reduzido");
ok(fracaoRolagem(1500, 1000) === 0.5 && fracaoRolagem(3000, 1000) === 1 &&
   fracaoRolagem(500, null) === 0, "fracao de rolagem limitada a 0..1");

// Replay de verdade: alimenta lotes de 1s (60 frames de 16,7ms) e
// avanca o relogio em passos de 16,7ms, como o rAF faria. A borda
// direita revelada tem que andar continuo, sem pulo na chegada
// do lote, e a janela tem que encher ate ~10s.
const trecho = html.match(/\/\/ ---- Motor de animacao[\s\S]*?(?=\nconst num =)/)[0];
const sandbox = {
  console,
  FT_JANELA_MS: 10000, FT_ATRASO_MS: 1000,
  cfg: {animacoes_fluidas: true, modo_jogo_layout: "3cartoes"},
  document: {hidden: false, body: {classList: {contains: () => true}}},
  window: {},
  hist: {ft: [], gpu: [], cpu: [], ram: []},
  eventos: [],
  drawSpark() {}, marcasEventos: () => [], indicesStutter: () => [],
  layoutValido: v => v, num: v => String(v),
  $: () => ({textContent: ""}),
  requestAnimationFrame: () => 1, cancelAnimationFrame() {},
  _descansoAberto: false, _dimAtual: -1,
  medianaValores, novosFramesDoLote, envelopeTempo, escalaFrametime,
  animacaoDeveRodar, fracaoRolagem,
};
sandbox.globalThis = sandbox;
vm.createContext(sandbox);
vm.runInContext(trecho +
  "\n;this.__api = {ftReplay, alimentarReplay, framesParaGrafico, resetReplay};",
  sandbox);
const {ftReplay, alimentarReplay, framesParaGrafico, resetReplay} = sandbox.__api;

resetReplay("jogo.exe");
let total = 0;
const lote = () => {
  total += 60;
  const janela = Array.from({length: Math.min(total, 1500)}, () => 1000 / 60);
  alimentarReplay({frame_times_ms: janela, frames_total: total});
};
lote(); // primeira leitura: janela de 1s, atraso de 1s
let reveladoAnterior = 0, maiorPulo = 0, passos = 0;
for (let segundo = 0; segundo < 12; segundo++) {
  for (let passo = 0; passo < 60; passo++) {
    // mesmo avanco do animLoop
    if (ftReplay.atrasoMs > 0) {
      const taxa = ftReplay.atrasoMs > 1200 ? 1.5 : 1;
      ftReplay.atrasoMs = Math.max(0, ftReplay.atrasoMs - (1000 / 60) * taxa);
    }
    const revelados = framesParaGrafico();
    const duracao = revelados.reduce((a, b) => a + b, 0);
    if (passos > 0 && duracao > 9900) {
      // janela cheia: duracao fica ~10s, sem pulo
      maiorPulo = Math.max(maiorPulo, Math.abs(duracao - reveladoAnterior));
    }
    reveladoAnterior = duracao;
    passos++;
  }
  lote(); // chega o lote do segundo seguinte
}
const janelaFinal = framesParaGrafico();
const duracaoFinal = janelaFinal.reduce((a, b) => a + b, 0);
ok(duracaoFinal > 9500 && duracaoFinal <= 10100,
   "janela do grafico ~10s (" + Math.round(duracaoFinal) + "ms, " +
   janelaFinal.length + " frames)");
ok(maiorPulo < 40, "rolagem sem pulo na chegada do lote (maior salto " +
   maiorPulo.toFixed(1) + "ms de janela)");
ok(ftReplay.atrasoMs >= 0 && ftReplay.atrasoMs <= 2100,
   "atraso do replay sob controle (" + Math.round(ftReplay.atrasoMs) + "ms)");

// Estrutura: config, motor, referencias, rotulo honesto, versao.
ok(html.includes('id="cfg-animacoes"'), "checkbox Animações fluidas nas Configurações");
ok(html.includes("animacoes_fluidas: true"), "padrao ligado na tela");
ok(/animacoes_fluidas: true/.test(libRs), "padrao ligado no nucleo");
ok(html.includes("requestAnimationFrame"), "motor via requestAnimationFrame");
// 1.5.1: rAF sem disparar (jogo em tela cheia) liga a reserva.
ok(precisaReserva(null, 1000) === true, "rAF nunca disparou: reserva liga");
ok(precisaReserva(1000, 1100) === false, "rAF fresco: sem reserva");
ok(precisaReserva(1000, 1200) === true, "rAF parado >150ms: reserva liga");
ok(html.includes("anim.reserva = setInterval"), "timer de reserva no motor");
ok(html.includes("ftReplay.atrasoMs > 2500"), "teto no atraso do replay");
ok(html.includes("prefers-reduced-motion"), "respeita movimento reduzido");
ok(html.includes("referencias: [16.7, 33.3]"), "referencias 16,7/33,3ms no grafico");
ok(html.includes("frame time (mediana)"), "rotulo honesto da mediana");
ok(html.includes("estadoMotorTexto"), "estado do motor no rodape");
ok(html.includes("anim.erros++"), "erro de desenho nao mata o motor");
ok(/Sensor Panel \d+\.\d+\.\d+/.test(html), "versao atual na tela");

if (falhas) { console.error(falhas + " teste(s) falharam"); process.exit(1); }
console.log("todos os testes de animacoes passaram");
