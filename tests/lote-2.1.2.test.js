// 2.1.2: pagina das 3 redes sem sobreposicao na telinha
// 1280x400 (foto do Marcio em 01/01/2027: "19 seguidores"
// colidia com "50 seguidores" e o TikTok cortava na direita).
// Numero separado da unidade menor, coluna contida e numero
// principal abreviado com honestidade acima de 99.999.
// Rode com: node tests/lote-2.1.2.test.js
const fs = require("fs");
const path = require("path");

const raiz = path.join(__dirname, "..");
const le = (p) => fs.readFileSync(path.join(raiz, p), "utf8");
const html = le("ui-dist/index.html");
const ci = le(".github/workflows/ci.yml");
const release = le(".github/workflows/release.yml");
const versao = le("VERSION").trim();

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
const num = (v, dec = 0) => v == null ? "--" :
  v.toLocaleString("pt-BR", {minimumFractionDigits: dec, maximumFractionDigits: dec});
const textoPaginaWidget = extrai("textoPaginaWidget");

// Numeros reais atuais: numero e unidade separados.
const w = {canal: {
  youtube: {views: 2464, inscritos: 27, videos: 44, idade_segundos: 10800},
  instagram: {seguidores: 19, posts: 43, idade_segundos: 21600},
  tiktok: {seguidores: 50, curtidas: 343, posts: 43, idade_segundos: 21600},
}};
const pag = textoPaginaWidget("canal", w);
ok(pag.corpo.includes("2.464 <span class=\"rede-unidade\">views</span>") &&
   pag.corpo.includes("19 <span class=\"rede-unidade\">seguidores</span>") &&
   pag.corpo.includes("50 <span class=\"rede-unidade\">seguidores</span>"),
   "numero principal separado da unidade menor");

// Numeros grandes: abreviacao honesta, sem quebrar a coluna.
const wGrande = {canal: {
  youtube: {views: 1234567, inscritos: 12345, videos: 321, idade_segundos: 60},
  instagram: {seguidores: 123456, posts: 789, idade_segundos: 60},
  tiktok: {seguidores: 99999, curtidas: 1234567, posts: 1000, idade_segundos: 60},
}};
const pagG = textoPaginaWidget("canal", wGrande);
ok(pagG.corpo.includes("1,2 mi <span class=\"rede-unidade\">views</span>"),
   "1.234.567 views vira 1,2 mi");
ok(pagG.corpo.includes("123 mil <span class=\"rede-unidade\">seguidores</span>"),
   "123.456 seguidores vira 123 mil");
ok(pagG.corpo.includes("99.999 <span class=\"rede-unidade\">seguidores</span>"),
   "99.999 continua exato");

// CSS: coluna contida e fonte pela largura da coluna.
ok(html.includes("#descanso-widget-corpo .rede { flex: 1 1 0; min-width: 0;\n    overflow: hidden; }"),
   "coluna contida (overflow escondido)");
ok(html.includes("min(14vh, 4.4vw)") && html.includes(".rede-unidade"),
   "fonte do numero acompanha a coluna, unidade menor");
ok(!html.includes("min(17vh, 7.5vw)"),
   "fonte gigante da 2.1.0 saiu");

ok(versao === "2.1.2", "VERSION 2.1.2");
ok(html.includes("Sensor Panel 2.1.2"), "rodape mostra 2.1.2");
ok(ci.includes("node tests/lote-2.1.2.test.js"), "CI roda a suite 2.1.2");
ok(release.includes("node tests/lote-2.1.2.test.js"), "Release roda a suite 2.1.2");

if (falhas) { console.error(falhas + " falha(s)"); process.exit(1); }
console.log("lote 2.1.2: tudo ok");
