// 1.2.0 (lote A, itens 1-3): frame time frame a frame + 0,1% low
// + stutters, resumo da sessao ao fechar o jogo e barras de
// VRAM/RAM no modo jogo.
// Rode com: node tests/sessao-jogo.test.js
const fs = require("fs");
const path = require("path");

const raiz = path.join(__dirname, "..");
const html = fs.readFileSync(path.join(raiz, "ui-dist", "index.html"), "utf8");
const lib = fs.readFileSync(path.join(raiz, "src", "lib.rs"), "utf8");
const sessao = fs.readFileSync(path.join(raiz, "src", "sessao.rs"), "utf8");
const collector = fs.readFileSync(path.join(raiz, "src", "collector.rs"), "utf8");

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
const formatarDuracao = extrai("formatarDuracao");
const resumoDeveMostrar = extrai("resumoDeveMostrar");
const barraMemoria = extrai("barraMemoria");

// Duracao do resumo/sessao.
ok(formatarDuracao(45) === "45s", "45s");
ok(formatarDuracao(12 * 60) === "12min", "12min");
ok(formatarDuracao(3600 + 5 * 60) === "1h 05min", "1h 05min");
ok(formatarDuracao(null) === "--", "sem duracao = --");

// Resumo: so novo, uma vez, nunca com outro jogo rodando.
const r = {nova: true, fim_unix: 123};
ok(resumoDeveMostrar(r, 0, false) === true, "resumo novo mostra");
ok(resumoDeveMostrar(r, 123, false) === false, "mesma sessao nao mostra de novo");
ok(resumoDeveMostrar({nova: false, fim_unix: 124}, 0, false) === false,
   "resumo vindo do arquivo nao reabre ao reiniciar o painel");
ok(resumoDeveMostrar(r, 0, true) === false, "nao mostra por cima de jogo rodando");
ok(resumoDeveMostrar(null, 0, false) === false, "sem resumo nao mostra");

// Barra de memoria: % e GB; sem fonte = null (barra "--").
const b = barraMemoria(8 * 1073741824, 16 * 1073741824);
ok(b && b.pct === 50 && b.label === "8,0 / 16,0 GB · 50%", "VRAM/RAM 8/16 GB = 50%: " + (b && b.label));
ok(barraMemoria(null, 16) === null && barraMemoria(8, null) === null &&
   barraMemoria(8, 0) === null, "sem fonte = null, sem inventar");
ok(barraMemoria(20 * 1073741824, 16 * 1073741824).pct === 100, "acima do total trava em 100%");

// Item 1: anel do RTSS no nucleo, com offsets conferidos no PC
// real e validacao (posicao/plausibilidade/versao) antes de usar.
ok(lib.includes("RTSS_ANEL_OFFSET: usize = 924") &&
   lib.includes("RTSS_ANEL_POS_OFFSET: usize = 5020"),
   "offsets do anel conferidos no RTSS real (924/5020)");
ok(/plausiveis >= 30/.test(lib) && /versao >= 0x0002_0005/.test(lib),
   "anel so vale com versao e tempos plausiveis");
ok(collector.includes("anel_pos_anterior") && collector.includes("registrar_frames"),
   "coletor le so os frames novos do anel a cada segundo");
ok(html.includes("frame_time_fonte") && html.includes("rtss-anel") &&
   html.includes("frame time (último frame)") &&
   html.includes("frame time médio/s"),
   "UI rotula frame real x media do segundo (nunca confunde)");
ok(html.includes("0,1% LOW") && html.includes("zero_one_percent_low"),
   "0,1% low no modo jogo");
ok(html.includes("stutters ") && html.includes("stutters_sessao"),
   "contador de stutters no modo jogo");
ok(sessao.includes("STUTTER_FATOR_MEDIANA: f64 = 2.0") &&
   sessao.includes("STUTTER_MINIMO_MS: f64 = 25.0"),
   "criterio de stutter documentado no codigo (2x mediana e >25ms)");

// Item 2: resumo ao fechar, dispensavel, timeout, sessao minima.
ok(html.includes('id="resumo-sessao"') && html.includes("Resumo da sessão"),
   "tela de resumo existe");
for (const id of ["rs-tempo", "rs-fps", "rs-low1", "rs-low01", "rs-gpu", "rs-cpu", "rs-w", "rs-custo"]) {
  ok(html.includes('id="' + id + '"'), "resumo tem " + id);
}
ok(/const RESUMO_TIMEOUT_MS = 30000;/.test(html) &&
   html.includes("setTimeout(fecharResumo, RESUMO_TIMEOUT_MS)"),
   "resumo fecha sozinho em 30s");
ok(html.includes('$("resumo-sessao").addEventListener("click", fecharResumo)') &&
   /resumo-sessao"\)\.classList\.contains\("aberto"\)\) \{\s*fecharResumo\(\);/.test(html),
   "resumo fecha com clique e com tecla");
ok(sessao.includes("SESSAO_MINIMA_SEGUNDOS: f64 = 60.0"),
   "sessao minima de 60s para mostrar resumo");
ok(collector.includes("sem_jogo_seguidos >= 5") && collector.includes("encerrar_sessao"),
   "sessao fecha apos 5 leituras sem jogo fresco");
ok(html.includes("ultima_sessao") && sessao.includes("pub struct ResumoSessao"),
   "ultima sessao estruturada para reuso (historico/celular)");

// Item 3: barras nos cartoes GPU/CPU do modo jogo.
ok(html.includes('id="mj-vram-bar"') && html.includes('id="mj-ram-bar"'),
   "barras VRAM e RAM no modo jogo");
ok(html.includes('setBar("mj-vram-bar"') && html.includes('setBar("mj-ram-bar"'),
   "barras alimentadas a cada leitura");
ok(/\.mj-mem \{[^}]*align-self: stretch;/.test(html),
   "barra na largura do cartao, sem poluir o numero gigante");

// Versao atual na tela (1.3.0 desde o lote B).
ok(html.includes("Sensor Panel 1.3.0") && !html.includes("Sensor Panel 1.2.0"),
   "versao 1.3.0 na tela");

if (falhas) { console.error(falhas + " teste(s) falharam"); process.exit(1); }
console.log("todos os testes da sessao de jogo passaram");
