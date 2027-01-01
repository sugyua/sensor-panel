// 2.0.1 (correcoes da QA completa pedida pelo Marcio):
// titulo/legenda do cartao Desempenho cortados na telinha e
// "Acordar" pelo celular sem acordar a espera do timer.
// Rode com: node tests/lote-2.0.1.test.js
const fs = require("fs");
const path = require("path");

const raiz = path.join(__dirname, "..");
const html = fs.readFileSync(path.join(raiz, "ui-dist", "index.html"), "utf8");
const lib = fs.readFileSync(path.join(raiz, "src", "lib.rs"), "utf8");
const bin = fs.readFileSync(path.join(raiz, "src", "bin", "sensor-panel-ui.rs"), "utf8");
const ci = fs.readFileSync(path.join(raiz, ".github", "workflows", "ci.yml"), "utf8");
const release = fs.readFileSync(path.join(raiz, ".github", "workflows", "release.yml"), "utf8");

let falhas = 0;
function ok(cond, nome) {
  console.log((cond ? "ok   " : "FALHOU ") + nome);
  if (!cond) falhas++;
}

ok(html.includes("section.card > h2, .recordes, .legenda-eventos { flex: none; }"),
   "titulo/recordes/legenda nao encolhem no cartao");
ok(html.includes(".disk { margin-top: .16rem; }"),
   "discos mais compactos na telinha (cabe sem cortar)");
ok(html.includes("Consumo total (est.)") && html.includes("Custo/h (est.)"),
   "rotulos da Memoria sem truncar");
ok(lib.includes("acordado_ate_unix") && lib.includes("agora_unix + 60"),
   "acordar suprime a espera por timer por 60 s");
ok(bin.includes("acordado_ate_unix") && bin.includes("acordar(agora_unix())"),
   "binario expoe a supressao e acorda com relogio");
ok(html.includes("e.acordado_ate_unix") && html.includes("_descansoSuprimidoAte"),
   "tela respeita o acordar do celular/atalho");
const versao = fs.readFileSync(path.join(raiz, "VERSION"), "utf8").trim();
ok(/^\d+\.\d+\.\d+$/.test(versao), "VERSION no formato x.y.z: " + versao);
ok(html.includes("Sensor Panel " + versao), "rodape mostra a versao do VERSION");
ok(ci.includes("node tests/lote-2.0.1.test.js"), "CI roda a suite 2.0.1");
ok(release.includes("node tests/lote-2.0.1.test.js"), "Release roda a suite 2.0.1");
ok(!ci.includes("upload-artifact") && !release.includes("upload-artifact"),
   "Actions continua com 0 artefatos");

if (falhas) { console.error(falhas + " falha(s)"); process.exit(1); }
console.log("lote 2.0.1: tudo ok");
