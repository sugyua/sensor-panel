// 1.9.0 (itens 7-9 do roteiro ate 2.0.0): paginas de widgets
// na espera, perfis por jogo e saude dos discos com tendencia.
// Rode com: node tests/lote-1.9.0.test.js
const fs = require("fs");
const path = require("path");

const raiz = path.join(__dirname, "..");
const html = fs.readFileSync(path.join(raiz, "ui-dist", "index.html"), "utf8");
const lib = fs.readFileSync(path.join(raiz, "src", "lib.rs"), "utf8");
const bin = fs.readFileSync(path.join(raiz, "src", "bin", "sensor-panel-ui.rs"), "utf8");
const phone = fs.readFileSync(path.join(raiz, "src", "phone.rs"), "utf8");
const widgets = fs.readFileSync(path.join(raiz, "src", "widgets.rs"), "utf8");
const perfis = fs.readFileSync(path.join(raiz, "src", "perfis.rs"), "utf8");
const discos = fs.readFileSync(path.join(raiz, "src", "discos.rs"), "utf8");
const alerta = fs.readFileSync(path.join(raiz, "src", "alerta.rs"), "utf8");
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
const MJ_LAYOUTS = ["3cartoes", "fps", "fps-gpu", "completo"];
const layoutValido = extrai("layoutValido");
const paginasEspera = extrai("paginasEspera");
const textoPaginaWidget = extrai("textoPaginaWidget");
const chaveJogo = extrai("chaveJogo");
const perfilDoJogo = extrai("perfilDoJogo");
const layoutEfetivo = extrai("layoutEfetivo");
const textoSaudeDisco = extrai("textoSaudeDisco");

// Item 7: rotacao honesta — relogio sempre, pagina sem dado some.
const cfgTudo = {espera_pagina_agenda: true, espera_pagina_canal: true,
                 espera_pagina_musica: true};
const wCompleto = {
  agenda_disponivel: true,
  agenda: [{hora: "14:00", titulo: "Dentista"}],
  canal: {views: 1234567, inscritos: 12345, videos: 321, idade_segundos: 7200},
  musica: {titulo: "Musica X", artista: "Artista Y"},
};
ok(JSON.stringify(paginasEspera(cfgTudo, wCompleto)) ===
   JSON.stringify(["relogio", "agenda", "canal", "musica"]),
   "espera: rotacao completa com dado real nas 4 paginas");
ok(JSON.stringify(paginasEspera(cfgTudo, null)) === JSON.stringify(["relogio"]),
   "espera: sem widgets = so relogio/clima");
ok(JSON.stringify(paginasEspera(cfgTudo,
     {agenda_disponivel: false, agenda: [], canal: null, musica: null})) ===
   JSON.stringify(["relogio"]),
   "espera: pagina sem fonte some da rotacao, nada inventado");
ok(JSON.stringify(paginasEspera(
     {espera_pagina_agenda: false, espera_pagina_canal: false,
      espera_pagina_musica: true}, wCompleto)) ===
   JSON.stringify(["relogio", "musica"]),
   "espera: pagina desligada na config nao entra");
const pagCanal = textoPaginaWidget("canal", wCompleto);
ok(pagCanal.corpo.includes("1,2 mi <span class=\"rede-unidade\">views</span>") &&
   pagCanal.corpo.includes("atualizado há 2 h"),
   "canal: views com idade rotulada: " + pagCanal.corpo);
ok(textoPaginaWidget("musica", wCompleto).corpo.includes("Musica X") &&
   textoPaginaWidget("agenda", wCompleto).corpo.includes("14:00 · Dentista"),
   "musica/agenda: titulo e evento reais");
ok(widgets.includes("agenda.json") &&
   widgets.includes("agenda_de_hoje") && widgets.includes("viewCountText") &&
   widgets.includes("CANAL_CACHE_SECS") && widgets.includes("musica_tocando"),
   "widgets.rs: agenda local, canal publico com cache, musica do player");
ok(bin.includes("get_espera_widgets") && bin.includes("agenda.json") &&
   bin.includes("canal.json") && bin.includes("buscar_canal_se_preciso"),
   "bin: comando de widgets + cache do canal persistido");
ok(html.includes('id="cfg-pagina-segundos"') &&
   html.includes('id="cfg-pagina-agenda"') &&
   html.includes('id="descanso-widget"') &&
   html.includes("aplicarPaginaEspera"),
   "painel: tempo/toggles das paginas + rotacao na espera");
ok(phone.includes("espera_pagina_segundos") && phone.includes("pagina_canal") &&
   phone.includes("Páginas da espera"),
   "celular: tempo e toggles das paginas na lista branca");

// Item 8: perfis por jogo (layout + limites), padrao sem perfil.
const listaPerfis = [{jogo: "coroq-engine.exe", layout: "fps",
                      alerta_temp_c: 90, alerta_vram_percent: 97,
                      alerta_disco_percent: 95}];
ok(chaveJogo("Coroq-Engine.EXE") === "coroq-engine" &&
   perfilDoJogo(listaPerfis, "coroq-engine") != null &&
   perfilDoJogo(listaPerfis, "outro.exe") === null,
   "perfil: casa sem .exe e sem caixa; outro jogo sem perfil");
ok(layoutEfetivo({modo_jogo_layout: "completo"}, listaPerfis, "coroq-engine.exe") === "fps" &&
   layoutEfetivo({modo_jogo_layout: "completo"}, listaPerfis, "outro.exe") === "completo" &&
   layoutEfetivo({modo_jogo_layout: "completo"}, [], null) === "completo",
   "layout efetivo: perfil manda; sem perfil vale o padrao");
ok(perfis.includes("upsert") && perfis.includes("chave_jogo") &&
   perfis.includes("50"),
   "perfis.rs: upsert sem duplicar, teto de perfis");
ok(bin.includes("perfis-jogos.json") && bin.includes("perfil_criar_atual") &&
   bin.includes("criar_perfil_do_jogo_atual") &&
   bin.includes("perfis::perfil_para"),
   "bin: criar em 1 clique + limites do perfil no coletor");
ok(html.includes('id="btn-perfil-criar"') && html.includes('id="perfis-lista"') &&
   html.includes("layoutEfetivo(cfg, _perfis"),
   "painel: secao de perfis editavel + layout automatico");
ok(phone.includes("/api/perfis") && phone.includes("perfil_criar_atual") &&
   phone.includes("perfil_layout") && phone.includes("Perfis por jogo"),
   "celular: perfis autenticados (criar/layout/excluir)");

// Item 9: saude dos discos, tendencia so com dias suficientes.
const coletando = textoSaudeDisco({mount: "C:\\", livre_gib: 100, total_gib: 500,
                                   usado_percent: 80, registros: 1,
                                   gb_por_dia: null, dias_para_encher: null});
ok(coletando.texto.includes("coletando dados") &&
   coletando.texto.includes("100 GB livres"),
   "disco: sem dias suficientes = coletando dados: " + coletando.texto);
const enchendo = textoSaudeDisco({mount: "D:\\", livre_gib: 20, total_gib: 500,
                                  usado_percent: 96, registros: 5,
                                  gb_por_dia: 2, dias_para_encher: 10});
ok(enchendo.texto.includes("enche em ~10 dias"),
   "disco: tendencia projeta dias: " + enchendo.texto);
ok(discos.includes("MIN_REGISTROS") && discos.includes("alertas_tendencia") &&
   discos.includes("discos-historico.json"),
   "discos.rs: tendencia com minimo de dias + alerta integrado");
ok(bin.includes("discos-historico.json") && bin.includes("avaliar_extras") &&
   bin.includes("get_discos"),
   "bin: registro diario + aviso sem ligar alerta sozinho");
ok(alerta.includes("avaliar_extras"),
   "alerta: anti-spam reaproveitado para a tendencia");
ok(html.includes('id="discos-lista"') && html.includes('id="cfg-disco-aviso-dias"'),
   "painel: saude dos discos + limite editavel");
ok(phone.includes("/api/discos") && phone.includes("disco_aviso_dias") &&
   phone.includes("Saúde dos discos"),
   "celular: saude dos discos autenticada + limite");

// Config nova com padroes honestos (agenda desligada).
ok(lib.includes("espera_pagina_agenda: false") &&
   lib.includes("espera_pagina_segundos: 15") &&
   lib.includes("disco_aviso_dias: 30"),
   "config: agenda desligada por padrao, 15s/pagina, aviso 30 dias");

// Versao e workflows.
const versao = fs.readFileSync(path.join(raiz, "VERSION"), "utf8").trim();
ok(versao === "2.1.2" && html.includes("Sensor Panel 2.1.2"),
   "versao atual no VERSION e na tela");
ok(ci.includes("lote-1.9.0.test.js") && release.includes("lote-1.9.0.test.js"),
   "CI e release rodam o teste do lote 1.9.0");
ok(!ci.includes("upload-artifact") && !release.includes("upload-artifact"),
   "Actions continua com 0 artefatos");

if (falhas) { console.error(falhas + " falha(s)"); process.exit(1); }
console.log("lote 1.9.0: tudo ok");
