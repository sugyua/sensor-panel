// 1.7.0 (itens 1-3 do roteiro ate 2.0.0): espera agora
// (botao/atalho/celular), fundacao do celular (QR + PIN +
// sessao lembrada), clima completo na espera e animacao
// adaptativa com a GPU saturada.
// Rode com: node tests/lote-1.7.0.test.js
const fs = require("fs");
const path = require("path");

const raiz = path.join(__dirname, "..");
const html = fs.readFileSync(path.join(raiz, "ui-dist", "index.html"), "utf8");
const lib = fs.readFileSync(path.join(raiz, "src", "lib.rs"), "utf8");
const bin = fs.readFileSync(path.join(raiz, "src", "bin", "sensor-panel-ui.rs"), "utf8");
const phone = fs.readFileSync(path.join(raiz, "src", "phone.rs"), "utf8");
const clima = fs.readFileSync(path.join(raiz, "src", "clima.rs"), "utf8");
const ci = fs.readFileSync(path.join(raiz, ".github", "workflows", "ci.yml"), "utf8");
const release = fs.readFileSync(path.join(raiz, ".github", "workflows", "release.yml"), "utf8");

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
const num = (v, dec = 0) => v == null ? "--" : v.toLocaleString("pt-BR",
  {minimumFractionDigits: dec, maximumFractionDigits: dec});
const descansoDeveMostrar = extrai("descansoDeveMostrar");
const textoClimaExtra = extrai("textoClimaExtra");
const TAXAS_DESENHO = [20, 10, 5];
const proximaTaxaDesenho = extrai("proximaTaxaDesenho");

const cfg = {descanso: true, descanso_minutos: 5};
// Espera forcada entra na hora, mesmo sem idle e mesmo com o
// descanso automatico desligado; jogo/config/resumo barram.
ok(descansoDeveMostrar(cfg, false, 0, false, false, true),
   "espera forcada entra na hora (idle 0)");
ok(descansoDeveMostrar({descanso: false, descanso_minutos: 5},
     false, 0, false, false, true),
   "espera forcada entra mesmo com automatico desligado");
ok(!descansoDeveMostrar(cfg, true, 0, false, false, true),
   "jogando: espera forcada nao entra por cima");
ok(!descansoDeveMostrar(cfg, false, 0, true, false, true) &&
   !descansoDeveMostrar(cfg, false, 0, false, true, true),
   "config/resumo abertos barram a espera forcada");
ok(!descansoDeveMostrar(cfg, false, 299, false, false, false) &&
   descansoDeveMostrar(cfg, false, 300, false, false, false),
   "automatica continua aos 5 min");
// Acordar da forcada so por queda do idle (atividade), nunca
// pelo timer: a logica vive no intervalo de atividade da tela.
ok(html.includes("_idleMaxForcada") &&
   html.includes("a.idle_segundos < _idleMaxForcada - 2"),
   "forcada acorda pela queda do idle (atividade), nao pelo timer");
ok(html.includes('id="btn-espera-agora"') &&
   html.includes('invoke("espera_agora")') &&
   html.includes('invoke("espera_acordar")') &&
   html.includes('invoke("espera_status"'),
   "botao de espera agora + comandos na tela");
ok(lib.includes("atalho_espera") && lib.includes('"ctrl+alt+d"') &&
   bin.includes("iniciar_atalho_espera") &&
   html.includes('id="cfg-atalho-espera"'),
   "atalho global configuravel (padrao Ctrl+Alt+D)");

// Fundacao do celular: QR + PIN na telinha, sessao lembrada,
// revogavel, lista branca ampliada, 401 sem PIN/sessao.
ok(html.includes('id="qr-pin"') && html.includes('id="btn-novo-pin"') &&
   html.includes("Adicionar à Tela de Início") &&
   html.includes("redes privadas"),
   "Configuracoes: QR + PIN + passo a passo + firewall privado");
ok(bin.includes("gerar_pin") && bin.includes("celular_novo_pin") &&
   bin.includes("revogar_sessoes") && bin.includes("celular-sessoes.json"),
   "PIN de 6 digitos, novo PIN revoga, sessoes persistidas");
ok(phone.includes("SESSAO_DIAS") && phone.includes("Max-Age=") &&
   phone.includes("hash_token") && phone.includes("429 Too Many Requests"),
   "sessao lembrada 30 dias, hash no PC, freio de tentativas");
for (const acao of ["EsperaAgora", "Acordar", "DescansoMinutos", "Animacoes"]) {
  ok(phone.includes(acao), "lista branca do celular: " + acao);
}
ok(phone.includes("btn-espera") && phone.includes("btn-acordar") &&
   phone.includes("sel-minutos") && phone.includes("btn-anim") &&
   phone.includes("apple-mobile-web-app-capable"),
   "pagina mobile: espera/acordar/minutos/animacoes + atalho iPhone");
const controleJson = bin.slice(bin.indexOf("fn controle_estado_json"),
  bin.indexOf("fn resumo_celular_json"));
ok(!controleJson.includes("pin") && !phone.includes("qr-pin"),
   "PIN so na telinha (status local), nunca no estado do celular");

// Clima completo: mesma busca, campos novos, linha extra.
ok(clima.includes("temperature_2m_max") &&
   clima.includes("precipitation_probability_max") &&
   clima.includes("forecast_days=2") && clima.includes("proximas"),
   "Open-Meteo: diario + proximas horas na mesma busca de 15 min");
const extra = textoClimaExtra({
  minima_c: 24.1, maxima_c: 33.5, chuva_hoje_percent: 70,
  proximas: [
    {hora: 0, temperatura_c: 27.1, chuva_percent: 30},
    {hora: 1, temperatura_c: 26.8, chuva_percent: 10},
    {hora: 2, temperatura_c: 26.5, chuva_percent: 50},
  ],
});
ok(extra.includes("hoje 24°–34°") && extra.includes("chuva 70%") &&
   extra.includes("00h 27° (30%)") && extra.includes("01h 27°") &&
   !extra.includes("01h 27° (10%)"),
   "linha extra do clima: " + extra);
ok(textoClimaExtra(null) === "" && textoClimaExtra({}) === "",
   "sem previsao: linha extra some, sem inventar");
ok(html.includes('id="descanso-clima-extra"'),
   "linha extra existe na tela de descanso");

// Animacao adaptativa: degraus com histerese.
let e = {taxa: 20, altas: 0, baixas: 0};
const passo = gpuUso => { e = proximaTaxaDesenho({...e, jogando: true, gpuUso}); };
passo(99); passo(99);
ok(e.taxa === 20, "2 leituras saturadas ainda nao reduzem");
passo(99);
ok(e.taxa === 10, "3 leituras >=95%: 20 -> 10 desenhos/s");
passo(100); passo(100); passo(100);
ok(e.taxa === 5, "saturacao continua: 10 -> 5 desenhos/s");
passo(90);
ok(e.taxa === 5 && e.altas === 0 && e.baixas === 0,
   "faixa do meio (85-95) nao mexe na taxa");
for (let i = 0; i < 9; i++) passo(70);
ok(e.taxa === 5, "9 leituras calmas ainda nao sobem (histerese)");
passo(70);
ok(e.taxa === 10, "10 leituras <85%: 5 -> 10 desenhos/s");
e = proximaTaxaDesenho({...e, jogando: false, gpuUso: 99});
ok(e.taxa === 20, "fora do jogo volta a 20 na hora");
ok(html.includes('id="animacao-diagnostico"') &&
   html.includes("1000 / anim.taxa"),
   "indicador da taxa nas Configuracoes + motor usa a taxa");

ok(html.includes("Sensor Panel 1.7.0") &&
   !html.includes("Sensor Panel 1.6.3"), "versao 1.7.0 na tela");
ok(ci.includes("lote-1.7.0.test.js") && release.includes("lote-1.7.0.test.js"),
   "teste do lote no CI e no release");

if (falhas) { console.error(falhas + " falha(s)"); process.exit(1); }
console.log("lote 1.7.0: tudo ok");
