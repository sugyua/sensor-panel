// Checagem de atualizacao de hora em hora (1.1.5): ao abrir e
// depois a cada 3600s, respeitando atualizacao_automatica
// desligada. Sem retry apertado em falha de rede: o loop dorme
// o intervalo inteiro entre uma checagem e outra.
// Rode com: node tests/checagem-horaria.test.js
const fs = require("fs");
const path = require("path");
const raiz = path.join(__dirname, "..");
const atualizacao = fs.readFileSync(
  path.join(raiz, "src", "atualizacao.rs"), "utf8");
const ui = fs.readFileSync(
  path.join(raiz, "src", "bin", "sensor-panel-ui.rs"), "utf8");

let falhas = 0;
function ok(cond, nome) {
  console.log((cond ? "ok   " : "FALHOU ") + nome);
  if (!cond) falhas++;
}

// A constante existe e vale 1 hora (3600s), nao 1 dia.
const m = atualizacao.match(
  /pub const INTERVALO_CHECAGEM_SEGUNDOS: u64 = (\d+);/);
ok(!!m, "constante INTERVALO_CHECAGEM_SEGUNDOS existe");
ok(m && Number(m[1]) === 3600,
   "intervalo e 3600s (1 hora), nao 86400s (1 dia)");

// O loop de checagem usa a constante e nao sobrou o sleep diario.
ok(ui.includes("atualizacao::INTERVALO_CHECAGEM_SEGUNDOS"),
   "loop de checagem dorme o intervalo da constante");
ok(!ui.includes("24 * 3600") && !ui.includes("86400"),
   "nenhum sleep de 24h restante na interface");

// Checagem ao abrir mantida: o loop checa antes do primeiro sleep.
const loop = ui.slice(ui.indexOf("let update = update.clone();"));
ok(loop.indexOf("checar_atualizacao(update.clone())") <
   loop.indexOf("INTERVALO_CHECAGEM_SEGUNDOS"),
   "checa ao abrir, antes de dormir a primeira hora");

// Config desligada continua nao checando: a chamada fica atras
// do if da config.
ok(/if config\.lock\(\)\.unwrap\(\)\.atualizacao_automatica \{\s*checar_atualizacao/.test(ui),
   "atualizacao_automatica desligada nao checa");

// Sem retry apertado: um unico sleep por ciclo, do intervalo
// inteiro (falha de rede so espera a proxima hora).
const sleeps = loop.slice(0, loop.indexOf("let state = AppState"))
  .match(/thread::sleep/g) || [];
ok(sleeps.length === 1, "um sleep por ciclo, sem loop de retry");

if (falhas) { console.log(falhas + " falha(s)"); process.exit(1); }
console.log("checagem-horaria: tudo ok");
