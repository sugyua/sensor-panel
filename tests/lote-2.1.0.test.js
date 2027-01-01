// 2.1.0: pagina do canal na espera com as 3 redes do
// Historias da Madrugada (YouTube, Instagram, TikTok), so
// numeros publicos reais, rede bloqueada some sem inventar.
// Rode com: node tests/lote-2.1.0.test.js
const fs = require("fs");
const path = require("path");

const raiz = path.join(__dirname, "..");
const html = fs.readFileSync(path.join(raiz, "ui-dist", "index.html"), "utf8");
const bin = fs.readFileSync(path.join(raiz, "src", "bin", "sensor-panel-ui.rs"), "utf8");
const phone = fs.readFileSync(path.join(raiz, "src", "phone.rs"), "utf8");
const widgets = fs.readFileSync(path.join(raiz, "src", "widgets.rs"), "utf8");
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
const num = (v, dec = 0) => v == null ? "--" :
  v.toLocaleString("pt-BR", {minimumFractionDigits: dec, maximumFractionDigits: dec});
const textoPaginaWidget = extrai("textoPaginaWidget");

// As 3 redes com leitura: 3 colunas, rotulos certos.
const w3 = {canal: {
  youtube: {views: 2456, inscritos: 27, videos: 44, idade_segundos: 10800},
  instagram: {seguidores: 1234, curtidas: null, posts: 78, idade_segundos: 60},
  tiktok: {seguidores: 50, curtidas: 343, posts: 43, idade_segundos: 7200},
}};
const pag = textoPaginaWidget("canal", w3);
ok(pag.titulo === "Histórias da Madrugada", "canal: titulo do canal");
ok(pag.corpo.includes("YouTube") && pag.corpo.includes("2.456 <span class=\"rede-unidade\">views</span>") &&
   pag.corpo.includes("27 inscritos") && pag.corpo.includes("44 vídeos") &&
   pag.corpo.includes("atualizado há 3 h"),
   "youtube: views/inscritos/videos com idade");
ok(pag.corpo.includes("Instagram") && pag.corpo.includes("1.234 <span class=\"rede-unidade\">seguidores</span>") &&
   pag.corpo.includes("78 posts") && !pag.corpo.includes("1.234 <span class=\"rede-unidade\">views</span>"),
   "instagram: seguidores/posts, nunca chamado de views");
ok(pag.corpo.includes("TikTok") && pag.corpo.includes("50 <span class=\"rede-unidade\">seguidores</span>") &&
   pag.corpo.includes("343 curtidas") && pag.corpo.includes("43 vídeos") &&
   pag.corpo.includes("atualizado há 2 h"),
   "tiktok: seguidores/curtidas/videos com idade");
ok((pag.corpo.match(/class="rede"/g) || []).length === 3,
   "canal: 3 colunas lado a lado");

// Instagram bloqueado (null): some so ele, as outras ficam.
const wSemInsta = {canal: {youtube: w3.canal.youtube, instagram: null,
                           tiktok: w3.canal.tiktok}};
const pag2 = textoPaginaWidget("canal", wSemInsta);
ok(!pag2.corpo.includes("Instagram") && pag2.corpo.includes("YouTube") &&
   pag2.corpo.includes("TikTok") &&
   (pag2.corpo.match(/class="rede"/g) || []).length === 2,
   "rede sem leitura some sozinha, sem numero inventado");

// Nenhuma rede: pagina nao existe.
ok(textoPaginaWidget("canal", {canal: null}) === null &&
   textoPaginaWidget("canal", {canal: {youtube: null, instagram: null,
                                       tiktok: null}}) === null,
   "sem rede nenhuma a pagina some");

// Formato antigo (so YouTube) continua legivel.
const pagAntiga = textoPaginaWidget("canal",
  {canal: {views: 2456, inscritos: 27, videos: 44, idade_segundos: 10800}});
ok(pagAntiga.corpo.includes("2.456 <span class=\"rede-unidade\">views</span>") &&
   (pagAntiga.corpo.match(/class="rede"/g) || []).length === 1,
   "formato antigo so-YouTube continua legivel");

// Fontes honestas no Rust: paginas publicas, sem login/credencial.
ok(widgets.includes("instagram.com/historiasdamadrugadaterror") &&
   widgets.includes("tiktok.com/@historias.madrugada") &&
   widgets.includes("parse_tiktok_html") &&
   widgets.includes("parse_instagram_html") &&
   widgets.includes("parse_redes_salvo") &&
   widgets.includes("redes_salvo_json"),
   "widgets.rs: 3 fontes publicas + canal.json novo/antigo");
ok(!widgets.includes("web_profile_info") && !widgets.includes("x-ig-app-id"),
   "sem API com credencial/app-id: so pagina publica");
ok(bin.includes("RedesCaches") && bin.includes("buscar_instagram") &&
   bin.includes("buscar_tiktok") && bin.includes("canal.json"),
   "bin: cache por rede persistido em canal.json");
ok(html.includes("página do canal (3 redes)") &&
   html.includes("as 3 redes do Histórias da Madrugada") &&
   phone.includes("3 redes (YouTube, Instagram, TikTok)"),
   "textos de configuracao falam das 3 redes");
ok(html.includes("#descanso-widget-corpo .redes") &&
   html.includes("#descanso-widget-corpo .rede-numero"),
   "CSS das colunas na telinha");

const versao = fs.readFileSync(path.join(raiz, "VERSION"), "utf8").trim();
ok(versao === "2.1.2", "VERSION 2.1.2");
ok(html.includes("Sensor Panel 2.1.2"), "rodape mostra 2.1.2");
ok(ci.includes("node tests/lote-2.1.0.test.js"), "CI roda a suite 2.1.0");
ok(release.includes("node tests/lote-2.1.0.test.js"), "Release roda a suite 2.1.0");
ok(!ci.includes("upload-artifact") && !release.includes("upload-artifact"),
   "Actions continua com 0 artefatos");

if (falhas) { console.error(falhas + " falha(s)"); process.exit(1); }
console.log("lote 2.1.0: tudo ok");
