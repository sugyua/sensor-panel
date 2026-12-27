// 1.6.0: atividade de verdade (mouse/teclado + DualSense/Xbox)
// e descanso apos 5 min sem nenhuma atividade.
// Rode com: node tests/atividade.test.js
const fs = require("fs");
const path = require("path");

const raiz = path.join(__dirname, "..");
const html = fs.readFileSync(path.join(raiz, "ui-dist", "index.html"), "utf8");
const lib = fs.readFileSync(path.join(raiz, "src", "lib.rs"), "utf8");
const win = fs.readFileSync(path.join(raiz, "src", "win.rs"), "utf8");
const atividade = fs.readFileSync(path.join(raiz, "src", "atividade.rs"), "utf8");
const bin = fs.readFileSync(path.join(raiz, "src", "bin", "sensor-panel-ui.rs"), "utf8");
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
const dentroDoHorarioNoturno = extrai("dentroDoHorarioNoturno");
const intensidadeEscurecimento = extrai("intensidadeEscurecimento");
const descansoDeveMostrar = extrai("descansoDeveMostrar");
const textoAtividade = extrai("textoAtividade");

const cfg = {
  protecao_noturna: true, noturno_inicio_hora: 23, noturno_fim_hora: 7,
  noturno_intensidade_percent: 25, escurecer_parado: true,
  escurecer_parado_minutos: 5, escurecer_parado_intensidade_percent: 50,
  pixel_shift: true, descanso: true, descanso_minutos: 5,
};

// Descanso aos 5 min de idle unificado, nunca em jogo.
ok(descansoDeveMostrar(cfg, false, 300, false, false),
   "5 min sem atividade: descanso (relogio) entra");
ok(!descansoDeveMostrar(cfg, false, 299, false, false),
   "antes dos 5 min: nao entra");
ok(!descansoDeveMostrar(cfg, true, 3600, false, false),
   "jogando (cutscene longa): descanso nunca entra");
ok(!descansoDeveMostrar(cfg, false, null, false, false),
   "sem fonte de idle: nao entra no chute");
// Controle em uso = idle unificado baixo mesmo com mouse parado:
// quem garante isso e o Rust (idle_unificado, teste cargo); aqui
// o descanso recebe o idle ja unificado.
ok(!descansoDeveMostrar(cfg, false, 2, false, false),
   "controle usado ha 2s: descanso nao entra");

// Escurecer-parado nao briga com o descanso: com descanso
// ligado, quem entra aos 5 min e o relogio; desligado, escurece.
ok(intensidadeEscurecimento(cfg, 15, false, 3600, true, false, false) === 0,
   "descanso ligado: parado nao escurece por cima");
ok(intensidadeEscurecimento(Object.assign({}, cfg, {descanso: false}),
     15, false, 300, true, false, false) === 50,
   "descanso desligado: parado escurece 50% aos 5 min");
ok(intensidadeEscurecimento(cfg, 2, false, 3600, true, false, true) === 25,
   "descanso de madrugada: so o noturno leve");

// Diagnostico das Configuracoes: fonte + controle, sem expor
// qual tecla/botao foi apertado.
const diag = textoAtividade({
  idle_segundos: 2, fonte_ultima: "controle",
  controle_conectado: true, controle_nome: "DualSense (PS5)",
});
ok(diag.includes("há 2s (controle)") && diag.includes("DualSense (PS5)"),
   "diagnostico: ultima atividade + controle conectado: " + diag);
const diag2 = textoAtividade({
  idle_segundos: 42, fonte_ultima: "mouse-teclado",
  controle_conectado: false, controle_nome: null,
});
ok(diag2.includes("há 42s (mouse/teclado)") &&
   diag2.includes("Nenhum controle detectado"),
   "diagnostico sem controle: " + diag2);
ok(html.includes('id="atividade-diagnostico"') &&
   html.includes('invoke("atividade_status")'),
   "diagnostico nas Configuracoes + acordar rapido do descanso");

// Rust: fontes de atividade e privacidade.
ok(win.includes("GetLastInputInfo"),
   "mouse/teclado do sistema inteiro via GetLastInputInfo");
ok(win.includes("abrir_dualsense") && win.includes("0x054C") &&
   win.includes("0x0CE6") && win.includes("drenar_dualsense"),
   "DualSense via HID cru (VID/PID, sem admin/driver novo)");
ok(win.includes("XInputGetState") && win.includes("xinput_ativo"),
   "Xbox via XInput de quebra");
ok(atividade.includes("dualsense_ativo") &&
   atividade.includes("DUALSENSE_ZONA_MORTA") &&
   atividade.includes("idle_unificado"),
   "zona morta contra drift + idle unificado no nucleo");
ok(bin.includes("atividade_status") && bin.includes("iniciar_monitor_controle"),
   "comando de atividade + thread do controle na interface");
// Migracao do padrao 10 -> 5 com marcador (detalhe no cargo test).
ok(lib.includes("descanso_minutos: 5") &&
   lib.includes("descanso_padrao_5min"),
   "padrao do descanso 5 min + marcador de migracao");
// Versao e CI.
ok(html.includes("Sensor Panel 1.6.1") && !html.includes("Sensor Panel 1.6.0"),
   "versao 1.6.1 na tela");
ok(ci.includes("tests/atividade.test.js") &&
   release.includes("tests/atividade.test.js"),
   "teste de atividade no CI e na release");

if (falhas) { console.error(falhas + " teste(s) falharam"); process.exit(1); }
console.log("todos os testes de atividade passaram");
