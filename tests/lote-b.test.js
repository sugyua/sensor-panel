// 1.3.0 (lote B, itens 4-7): historico por jogo, layouts do modo
// jogo, linha do tempo de eventos e clocks/ventoinhas + disco E:.
// Rode com: node tests/lote-b.test.js
const fs = require("fs");
const path = require("path");

const raiz = path.join(__dirname, "..");
const html = fs.readFileSync(path.join(raiz, "ui-dist", "index.html"), "utf8");
const lib = fs.readFileSync(path.join(raiz, "src", "lib.rs"), "utf8");
const sessao = fs.readFileSync(path.join(raiz, "src", "sessao.rs"), "utf8");
const collector = fs.readFileSync(path.join(raiz, "src", "collector.rs"), "utf8");
const win = fs.readFileSync(path.join(raiz, "src", "win.rs"), "utf8");
const bin = fs.readFileSync(path.join(raiz, "src", "bin", "sensor-panel-ui.rs"), "utf8");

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
// Constantes usadas pelas funcoes extraidas.
const TEMP_CRITICA_C = 85, PING_ALTO_MS = 100;
const MJ_LAYOUTS = ["3cartoes", "fps", "fps-gpu", "completo"];
const layoutValido = extrai("layoutValido");
const textoComparacaoHistorico = extrai("textoComparacaoHistorico");
const linhaSecundariaGpu = extrai("linhaSecundariaGpu");
const linhaSecundariaCpu = extrai("linhaSecundariaCpu");
const indicesStutter = extrai("indicesStutter");
const novosEventos = extrai("novosEventos");
const marcasEventos = extrai("marcasEventos");
const marcasFrameTime = extrai("marcasFrameTime");
const filtrarNotas = extrai("filtrarNotas");

// Item 4: comparacao honesta no resumo.
ok(textoComparacaoHistorico({hist_primeira_sessao: true}) ===
   "Primeira sessão registrada deste jogo.", "primeira sessao nao compara com nada");
const comp = textoComparacaoHistorico({
  hist_primeira_sessao: false, hist_sessoes_anteriores: 3,
  fps_medio: 98, hist_melhor_fps_medio: 95,
  one_percent_low: 32, hist_melhor_one_percent_low: 40});
ok(comp.includes("FPS médio 98 vs 95") && comp.includes("1% low 32 vs 40") &&
   comp.includes("3 sessões anteriores") && comp.includes("novo melhor FPS médio"),
   "hoje vs melhor sessao: " + comp);
ok(textoComparacaoHistorico({fps_medio: 98}) === "" &&
   textoComparacaoHistorico(null) === "",
   "resumo antigo sem historico: linha escondida, sem inventar");
ok(sessao.includes("HISTORICO_MAX_SESSOES_POR_JOGO: usize = 20") &&
   sessao.includes("HISTORICO_MAX_JOGOS: usize = 50"),
   "limite do historico documentado (20/jogo, 50 jogos)");
ok(bin.includes("historico-jogos.json") && collector.includes("historico.registrar"),
   "historico alimentado pelo resumo e gravado ao lado do exe");
ok(html.includes('id="rs-historico"'), "resumo tem a linha do historico");

// Item 5: layouts persistentes.
ok(layoutValido("completo") === "completo" && layoutValido("fps") === "fps" &&
   layoutValido("banana") === "3cartoes" && layoutValido(undefined) === "3cartoes",
   "layout invalido cai no padrao 3 cartoes");
for (const v of MJ_LAYOUTS) {
  ok(html.includes('value="' + v + '"'), "config tem layout " + v);
}
ok(html.includes('id="cfg-mj-layout"') && html.includes("modo_jogo_layout") &&
   lib.includes("modo_jogo_layout"),
   "layout nas Configuracoes e persistente na config");
ok(html.includes('body[data-mj-layout="fps"]') &&
   html.includes('body[data-mj-layout="fps-gpu"]') &&
   html.includes('body[data-mj-layout="completo"]') &&
   html.includes('id="mj-card-mem"'),
   "CSS dos 4 layouts + cartao Memoria do completo");
ok(/@media \(max-width: 760px\)[\s\S]*data-mj-layout="completo"/.test(html),
   "layout completo tratado na telinha vertical");

// Item 6: eventos por borda, marcas que expiram, legenda.
const est = {jogo: null, stutters: null, tempCritica: false, pingAlto: false};
ok(novosEventos(est, {jogo: "jogo.exe", stutters: 0, gpuTemp: 60, cpuTemp: 55, ping: 9}).length === 0,
   "leitura normal nao marca evento");
ok(novosEventos(est, {jogo: "jogo.exe", stutters: 2, gpuTemp: 86, cpuTemp: 55, ping: 150})
     .join(",") === "stutter,temp,ping",
   "stutter + temp critica (>=85) + ping alto (>100) marcam");
ok(novosEventos(est, {jogo: "jogo.exe", stutters: 2, gpuTemp: 90, cpuTemp: 55, ping: 200}).length === 0,
   "continuar critico/alto nao marca de novo (borda)");
ok(novosEventos(est, {jogo: "jogo.exe", stutters: 2, gpuTemp: 60, cpuTemp: 55, ping: 9}).length === 0 &&
   novosEventos(est, {jogo: "jogo.exe", stutters: 2, gpuTemp: 60, cpuTemp: 55, ping: 120})
     .join(",") === "ping",
   "normalizou e subiu de novo: marca de novo");
ok(novosEventos(est, {jogo: "outro.exe", stutters: 0, gpuTemp: 60, cpuTemp: 55, ping: 9}).length === 0,
   "trocar de jogo nao vira stutter falso");
const agora = 1000000;
const marcas = marcasEventos(
  [{t: agora - 60000, tipo: "ping"}, {t: agora - 400000, tipo: "temp"}], agora, 300);
ok(marcas.length === 1 && marcas[0].tipo === "ping" &&
   Math.abs(marcas[0].frac - (299 - 60) / 299) < 0.001,
   "marca de 5 min na posicao certa; velha expira com a janela");
const frames = Array(180).fill(10); frames[150] = 40;
ok(indicesStutter(frames).join(",") === "150",
   "stutter no frame exato (40ms > 2x mediana e > 25ms)");
ok(indicesStutter(Array(180).fill(10)).length === 0, "sem travada, sem marca");
const mft = marcasFrameTime([{t: agora - 500, tipo: "ping"}], agora, frames);
ok(mft.some(m => m.tipo === "stutter") && mft.some(m => m.tipo === "ping"),
   "grafico de frame time marca stutter e ping na janela");
ok(html.includes("mj-legenda") && html.includes("legenda-eventos") &&
   html.includes("temp. crítica ≥85°C") && html.includes("ping &gt;100 ms"),
   "legenda curta nos dois modos");
ok(/const PING_ALTO_MS = 100;/.test(html) && /const TEMP_CRITICA_C = 85;/.test(html),
   "limiares documentados no codigo (ping >100ms, temp >=85C)");

// Item 7: clocks/ventoinhas com "--" honesto + disco E:.
ok(linhaSecundariaGpu({gfx_clock_mhz: 2420, fan_rpm: 1450, fan_percent: 38})
     .includes("2,42 GHz") &&
   linhaSecundariaGpu({gfx_clock_mhz: 2420, fan_rpm: 1450, fan_percent: 38})
     .includes("1.450 RPM (38%)"),
   "GPU: clock e ventoinha na linha secundaria");
ok(linhaSecundariaGpu(null) === "clock -- · ventoinha --" &&
   linhaSecundariaGpu({}) === "clock -- · ventoinha --",
   "GPU sem fonte = --, sem inventar");
ok(linhaSecundariaCpu({cpu_clock_mhz: 4650, cpu_fan_rpm: 1200}).includes("4,65 GHz") &&
   linhaSecundariaCpu({cpu_clock_mhz: null, cpu_fan_rpm: null}) === "clock -- · ventoinha --",
   "CPU: clock/ventoinha ou -- honesto");
ok(collector.includes('"cpu clock"') && lib.includes("cpu_clock_mhz") &&
   lib.includes("cpu_fan_rpm"),
   "clock/ventoinha da CPU no snapshot (Afterburner/HWiNFO)");
ok(html.includes('id="mj-gpu-sec"') && html.includes('id="mj-cpu-sec"'),
   "linha secundaria nos cartoes GPU e CPU do modo jogo");
ok(win.includes("nvme_health_temperature_c") && lib.includes("parse_nvme_health_temperature_c"),
   "tentativa do log de saude NVMe sem admin para o disco");
const notaE = "disk temperature_c null em: E:\\ (PhysicalDrive3) (driver nao respondeu ao IOCTL sem admin)";
ok(filtrarNotas([notaE], false)[0].includes("disco E:"),
   "sem silenciar, aviso do E: aparece");
ok(filtrarNotas([notaE], true).length === 0,
   "silenciado, aviso conhecido do E: some do rodape");
const notaEC = "disk temperature_c null em: C:\\ (PhysicalDrive1), E:\\ (PhysicalDrive3) (driver nao respondeu ao IOCTL sem admin)";
const filtrada = filtrarNotas([notaEC, "outro aviso qualquer"], true);
ok(filtrada[0].includes("disco C:") && !filtrada[0].includes("E:") &&
   filtrada[1] === "outro aviso qualquer",
   "silenciar o E: nao esconde outros discos nem outros avisos");
ok(html.includes('id="cfg-silenciar-disco-e"') &&
   lib.includes("silenciar_aviso_temp_disco_e"),
   "opcao de silenciar nas Configuracoes, persistente");

// Versao 1.3.0 na tela.
ok(html.includes("Sensor Panel 1.3.0") && !html.includes("Sensor Panel 1.2.0"),
   "versao 1.3.0 na tela");

if (falhas) { console.error(falhas + " teste(s) falharam"); process.exit(1); }
console.log("todos os testes do lote B passaram");
