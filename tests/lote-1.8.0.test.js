// 1.8.0 (itens 4-6 do roteiro ate 2.0.0): grafico da conta de
// luz, comparativo de sessoes (hoje vs media) + exportar
// JSON/CSV, alertas ntfy com limites editaveis e VRAM.
// Rode com: node tests/lote-1.8.0.test.js
const fs = require("fs");
const path = require("path");

const raiz = path.join(__dirname, "..");
const html = fs.readFileSync(path.join(raiz, "ui-dist", "index.html"), "utf8");
const lib = fs.readFileSync(path.join(raiz, "src", "lib.rs"), "utf8");
const bin = fs.readFileSync(path.join(raiz, "src", "bin", "sensor-panel-ui.rs"), "utf8");
const phone = fs.readFileSync(path.join(raiz, "src", "phone.rs"), "utf8");
const energia = fs.readFileSync(path.join(raiz, "src", "energia.rs"), "utf8");
const sessao = fs.readFileSync(path.join(raiz, "src", "sessao.rs"), "utf8");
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
const textoComparacaoHistorico = extrai("textoComparacaoHistorico");

// Item 4: grafico da conta de luz no painel e no celular, dia
// sem registro = null (barra vazia), mes do calendario + media.
ok(energia.includes("ultimos_7_dias") && energia.includes("mes_calendario") &&
   energia.includes("mes_media_dia_kwh") &&
   energia.includes('unwrap_or_else(|| "null"'),
   "energia: serie 7 dias + mes, dia sem registro = null");
ok(html.includes('id="energia-barras"') && html.includes("ultimos_7_dias") &&
   html.includes("barra vazia") && html.includes("mes_calendario_kwh"),
   "painel: barrinhas 7 dias + mes do calendario nas Configuracoes");
ok(phone.includes("/api/energia") && phone.includes("energia-barras") &&
   phone.includes("Dia sem barra = sem registro"),
   "celular: grafico da conta de luz autenticado");

// Item 5: comparativo hoje vs media (2+ anteriores) + exportar.
ok(sessao.includes("hist_media_fps_medio") && sessao.includes("anteriores.len() < 2") &&
   sessao.includes("to_csv") && sessao.includes("comparativo_para"),
   "sessao: media so com 2+ anteriores, CSV de exportacao");
const comMedia = textoComparacaoHistorico({
  hist_primeira_sessao: false, hist_sessoes_anteriores: 3,
  fps_medio: 60, one_percent_low: 45, gpu_temp_max_c: 68, custo_rs: 1.5,
  hist_media_fps_medio: 55, hist_media_one_percent_low: 40,
  hist_media_gpu_temp_max_c: 70, hist_media_custo_rs: 1.2,
  hist_melhor_fps_medio: 65, hist_melhor_one_percent_low: 50,
});
ok(comMedia.includes("Hoje vs sua média") && comMedia.includes("3 sessões anteriores") &&
   comMedia.includes("FPS médio 60 vs 55") && comMedia.includes("R$"),
   "resumo: " + comMedia);
ok(textoComparacaoHistorico({hist_primeira_sessao: true}).includes("Primeira sessão"),
   "primeira sessao nao compara com nada");
ok(html.includes('id="btn-exportar-json"') && html.includes('id="btn-exportar-csv"') &&
   html.includes('invoke("exportar_historico"') && bin.includes("exportar_historico,"),
   "painel: botoes exportar JSON/CSV ligados ao comando");
ok(phone.includes("/api/exportar.json") && phone.includes("/api/exportar.csv") &&
   phone.includes("Exportar sessões (JSON)"),
   "celular: download autenticado das sessoes");

// Item 6: alertas temp/VRAM/disco, limites editaveis no painel
// e no celular, anti-spam com rearme, teste, nada ligado sozinho.
ok(alerta.includes("LimitesAlerta") && alerta.includes("VRAM no talo") &&
   alerta.includes("enviados.remove") && alerta.includes("normalizou"),
   "alerta: limites + VRAM + anti-spam com rearme");
ok(lib.includes("alerta_temp_c") && lib.includes("alerta_vram_percent") &&
   lib.includes("alerta_disco_percent") && lib.includes("alerta_celular_ligado: false"),
   "config: limites com padrao, alerta desligado por padrao");
ok(html.includes('id="cfg-alerta-temp"') && html.includes('id="cfg-alerta-vram"') &&
   html.includes('id="cfg-alerta-disco"') && html.includes('id="btn-alerta-teste"') &&
   html.includes('id="alerta-qr-area"'),
   "painel: limites editaveis + QR de assinatura + enviar teste");
for (const acao of ["AlertaLigado", "AlertaTemp", "AlertaVram", "AlertaDisco", "AlertaTeste"]) {
  ok(phone.includes(acao) && bin.includes("AcaoCelular::" + acao),
     "celular: acao de alerta na lista branca: " + acao);
}
ok(phone.includes("btn-alerta") && phone.includes("sel-alerta-temp") &&
   phone.includes("btn-alerta-teste"),
   "pagina do celular: ligar/limites/teste dos alertas");
const controleJson = bin.slice(bin.indexOf("fn controle_estado_json"),
  bin.indexOf("fn resumo_celular_json"));
ok(!controleJson.includes("alerta_topico") && controleJson.includes("alerta_status"),
   "estado do celular: limites/status vao, topico nunca");
// Salvar config nao derruba o servidor do celular sem mudanca dele.
ok(bin.includes("celular_mudou") && bin.includes("derrubar o pareamento"),
   "save_config: servidor do celular so reinicia se algo dele mudou");

ok(html.includes("Sensor Panel 2.1.0") &&
   !html.includes("Sensor Panel 1.8.0"), "versao atual na tela");
ok(ci.includes("lote-1.8.0.test.js") && release.includes("lote-1.8.0.test.js"),
   "teste do lote no CI e no release");

if (falhas) { console.error(falhas + " falha(s)"); process.exit(1); }
console.log("lote 1.8.0: tudo ok");
