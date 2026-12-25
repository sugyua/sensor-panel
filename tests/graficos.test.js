// Regressao do bug dos mini-graficos (1.1.1): a curva virava uma
// linha reta porque o canvas tinha ~9px (a altura da faixa incluia
// o rotulo) e a escala reservava 8px fixos de margem, sobrando
// ~1px para a variacao de 0-100%.
// Rode com: node tests/graficos.test.js
const fs = require("fs");
const path = require("path");

const html = fs.readFileSync(
  path.join(__dirname, "..", "ui-dist", "index.html"), "utf8");

// Extrai a funcao sparkY real da pagina e avalia.
const m = html.match(/function sparkY\(v, hgt\) \{[\s\S]*?\n\}/);
if (!m) { console.error("FALHOU: sparkY nao encontrada no index.html"); process.exit(1); }
const sparkY = eval("(" + m[0].replace("function sparkY", "function") + ")");

let falhas = 0;
function ok(cond, nome) {
  console.log((cond ? "ok   " : "FALHOU ") + nome);
  if (!cond) falhas++;
}

// Alturas reais do canvas: telinha 1280x400 (~17px), vertical
// (~15px) e modo jogo (~23px). A amplitude 0-100% precisa ser
// visivel (pelo menos 70% da altura), nao ~1px como no bug.
for (const h of [15, 17, 23, 30]) {
  const amp = sparkY(0, h) - sparkY(100, h);
  ok(amp >= h * 0.7, `amplitude em canvas de ${h}px: ${amp.toFixed(1)}px (>= ${(h * 0.7).toFixed(1)})`);
  ok(sparkY(100, h) >= 0 && sparkY(0, h) <= h, `curva dentro do canvas de ${h}px`);
  ok(sparkY(80, h) < sparkY(20, h), `80% acima de 20% em canvas de ${h}px`);
}
// Valores fora da faixa nao escapam do grafico.
ok(sparkY(150, 17) === sparkY(100, 17), "acima de 100% trava no topo");
ok(sparkY(-10, 17) === sparkY(0, 17), "abaixo de 0% trava embaixo");
// O canvas precisa ter altura propria no CSS (nao herdar a faixa
// com o rotulo, que foi a causa do bug).
ok(/\.spark-wrap canvas \{[^}]*height:/.test(html),
   "CSS da altura propria ao canvas do grafico");
ok(!/\.spark-wrap \{[^}]*height:/.test(html),
   "faixa do grafico sem altura fixa incluindo o rotulo");

if (falhas) { console.error(falhas + " teste(s) falharam"); process.exit(1); }
console.log("todos os testes de grafico passaram");
