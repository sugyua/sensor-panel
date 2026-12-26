// 1.5.4: total estimado do PC na tomada (pedido do Marcio:
// "bota do pc inteiro"). Formula no Rust, config editavel,
// rotulo honesto e marcador da virada no consumo.json.
// Rode com: node tests/energia-total.test.js
const fs = require("fs");
const path = require("path");

const raiz = path.join(__dirname, "..");
const html = fs.readFileSync(path.join(raiz, "ui-dist", "index.html"), "utf8");
const libRs = fs.readFileSync(path.join(raiz, "src", "lib.rs"), "utf8");
const energiaRs = fs.readFileSync(path.join(raiz, "src", "energia.rs"), "utf8");
const collectorRs = fs.readFileSync(path.join(raiz, "src", "collector.rs"), "utf8");
const binRs = fs.readFileSync(
  path.join(raiz, "src", "bin", "sensor-panel-ui.rs"), "utf8");

let falhas = 0;
function ok(cond, nome) {
  console.log((cond ? "ok   " : "FALHOU ") + nome);
  if (!cond) falhas++;
}

// Formula: (CPU+GPU+restante[+monitores]) / eficiencia.
ok(libRs.includes("pub fn power_pc_total"), "formula power_pc_total no nucleo");
ok(libRs.includes("restante_pc_w: 45.0"), "padrao restante 45 W");
ok(libRs.includes("eficiencia_fonte_percent: 87.0"), "padrao eficiencia 87%");
ok(libRs.includes("incluir_monitores: false"), "monitores fora por padrao");
ok(libRs.includes("config_antiga_ganha_padroes_do_total_do_pc"),
   "teste de migracao de config antiga");
ok(libRs.includes("372.4138"), "exemplo 75+204+45 / 0,87 = 372,4 W no teste");

// Numero principal em todo lugar.
ok(html.includes("Consumo total estimado"), "cartao: total estimado");
ok(html.includes("Custo (total estimado)"), "custo do total estimado");
ok(html.includes("s.power_pc_w"), "tela usa power_pc_w");
ok(html.includes("total est. "), "modo jogo mostra total est.");
ok(html.includes("Consumo médio (total est.)"), "resumo da sessao rotulado");
ok(html.includes("total estimado do PC)"), "descanso rotulado");
ok(collectorRs.includes("power_pc_w"), "coletor calcula o total do PC");
ok(binRs.includes("snapshot.power_pc_w"), "conta de luz integra o total do PC");

// Config editavel + decomposicao visivel.
for (const id of ["cfg-restante-pc", "cfg-eficiencia-fonte",
                  "cfg-incluir-monitores", "cfg-monitores-w"]) {
  ok(html.includes('id="' + id + '"'), "config " + id);
}
ok(html.includes("energia-formula"), "decomposicao nas Configuracoes");
ok(html.includes("restante_pc_w: 45"), "padrao na tela");

// Virada de regua registrada, passado nao reescrito.
ok(energiaRs.includes("formula_pc_desde_unix"), "marcador no consumo.json");
ok(html.includes("passado não reescrito"), "nota da virada na tela");

if (falhas) { console.error(falhas + " teste(s) falharam"); process.exit(1); }
console.log("todos os testes do total do PC passaram");
