// 1.1.4: grafico de frame time + textos maiores + temperaturas
// centralizadas no modo jogo.
// Rode com: node tests/modo-jogo.test.js
const fs = require("fs");
const path = require("path");

const html = fs.readFileSync(
  path.join(__dirname, "..", "ui-dist", "index.html"), "utf8");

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
const frametimeMs = extrai("frametimeMs");
const frametimeTeto = extrai("frametimeTeto");
const sparkYEscala = extrai("sparkYEscala");

// Frame time derivado honesto: 1000/FPS, sem FPS = null.
ok(Math.abs(frametimeMs(88) - 11.3636) < 0.001, "88 FPS = 11,36 ms");
ok(frametimeMs(50) === 20, "50 FPS = 20 ms");
ok(frametimeMs(null) === null && frametimeMs(0) === null &&
   frametimeMs(undefined) === null, "sem FPS = null (sem inventar)");

// Teto adaptativo 20..50 ms.
ok(frametimeTeto([]) === 20, "sem dados: teto 20 ms (nao quebra)");
ok(frametimeTeto([11, 12, 11.4]) === 20, "curva normal: teto minimo 20 ms");
ok(Math.abs(frametimeTeto([11, 30]) - 36) < 0.001, "pico de 30 ms: teto 36 ms");
ok(frametimeTeto([11, 500]) === 50, "pico gigante: teto trava em 50 ms");
const velho = Array(70).fill(11); velho[0] = 49;
ok(frametimeTeto(velho) === 20, "pico fora do ultimo minuto nao estoura a escala");

// Curva dentro do canvas, pico acima do normal, trava no topo.
const h = 120, teto = frametimeTeto([11, 30]);
ok(sparkYEscala(30, h, teto) < sparkYEscala(11, h, teto), "pico desenhado acima do normal");
ok(sparkYEscala(500, h, teto) >= 0, "acima do teto trava no topo");
ok(sparkYEscala(0, h, teto) <= h, "zero embaixo, dentro do canvas");

// Estrutura: rotulo + canvas no cartao FPS, alimentado no modo jogo.
ok(html.includes('id="mj-ft-spark"') && html.includes('id="mj-ft"'),
   "cartao FPS tem rotulo e grafico de frame time");
ok(/drawSpark\("mj-ft-spark", hist\.ft, frametimeTeto\(hist\.ft\)\)/.test(html),
   "grafico desenhado com teto adaptativo");
ok(/hist\.ft\.length = 0/.test(html), "historico zera ao trocar de jogo");

// Centralizacao igual ao FPS nos 3 cartoes; grafico largura total.
ok(/#modo-jogo section \{ align-items: center; text-align: center;/.test(html),
   "cartoes GPU/CPU/FPS centralizados");
ok(/\.mj-spark \{[^}]*align-self: stretch;/.test(html),
   "graficos na largura total do cartao");

// Textos maiores que a 1.1.3 (4.1rem/0.95rem na telinha).
const mjNum = html.match(/@media \(max-height: 540px\) \{\s*\.mj-num \{ font-size: ([\d.]+)rem/);
ok(mjNum && parseFloat(mjNum[1]) >= 4.6,
   "numero gigante maior na telinha: " + (mjNum && mjNum[1]) + "rem");
const mjSub = html.match(/\.mj-sub \{ font-size: ([\d.]+)rem; margin-top: \.35rem/);
ok(mjSub && parseFloat(mjSub[1]) >= 1.1,
   "textos secundarios maiores: " + (mjSub && mjSub[1]) + "rem");

if (falhas) { console.error(falhas + " teste(s) falharam"); process.exit(1); }
console.log("todos os testes do modo jogo passaram");
