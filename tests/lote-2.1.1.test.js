// 2.1.1: temperatura do disco E: (WD Blue SATA) via tarefa
// agendada elevada + temperaturas-discos.json; o painel sem
// elevacao le o arquivo fresco como fallback do IOCTL.
// Rode com: node tests/lote-2.1.1.test.js
const fs = require("fs");
const path = require("path");

const raiz = path.join(__dirname, "..");
const le = (p) => fs.readFileSync(path.join(raiz, p), "utf8");
const html = le("ui-dist/index.html");
const collector = le("src/collector.rs");
const discos = le("src/discos.rs");
const helper = le("temperaturas-discos.py");
const ci = le(".github/workflows/ci.yml");
const release = le(".github/workflows/release.yml");
const versao = le("VERSION").trim();

let falhas = 0;
function ok(cond, nome) {
  console.log((cond ? "ok   " : "FALHOU ") + nome);
  if (!cond) falhas++;
}

ok(versao === "2.1.2", "VERSION 2.1.2");
ok(html.includes("Sensor Panel 2.1.2"), "rodape mostra 2.1.2");
ok(collector.includes("temperatura_do_arquivo") &&
   collector.includes("temperaturas-discos.json"),
   "coletor tem fallback do arquivo de temperaturas");
ok(collector.includes("Duration::from_secs(300)"),
   "arquivo velho (>5 min) e ignorado");
ok(discos.includes("parse_temperaturas"), "parser do JSON de temperaturas");
ok(helper.includes("Get-StorageReliabilityCounter") &&
   helper.includes("temperaturas-discos.json"),
   "helper le o contador de confiabilidade e grava o JSON");
ok(release.includes("Copy-Item temperaturas-discos.py"),
   "zip da release leva o helper");
ok(ci.includes("node tests/lote-2.1.1.test.js"), "CI roda a suite 2.1.1");
ok(release.includes("node tests/lote-2.1.1.test.js"), "Release roda a suite 2.1.1");

if (falhas) { console.error(falhas + " falha(s)"); process.exit(1); }
console.log("lote 2.1.1: tudo ok");
