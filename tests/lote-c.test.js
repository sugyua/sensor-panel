// 1.4.0 (lote C, itens 8-10): protecao da telinha, controle pelo
// celular em lista branca e tela de descanso com clima.
// Rode com: node tests/lote-c.test.js
const fs = require("fs");
const path = require("path");

const raiz = path.join(__dirname, "..");
const html = fs.readFileSync(path.join(raiz, "ui-dist", "index.html"), "utf8");
const lib = fs.readFileSync(path.join(raiz, "src", "lib.rs"), "utf8");
const win = fs.readFileSync(path.join(raiz, "src", "win.rs"), "utf8");
const phone = fs.readFileSync(path.join(raiz, "src", "phone.rs"), "utf8");
const clima = fs.readFileSync(path.join(raiz, "src", "clima.rs"), "utf8");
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
// textoClima usa o formatador da tela.
const PIXEL_SHIFT_POSICOES = [[0,0],[2,0],[2,2],[0,2],[-2,2],[-2,0],[-2,-2],[0,-2]];
const num = (v, dec = 0) => v == null ? "--" :
  v.toLocaleString("pt-BR", {minimumFractionDigits: dec, maximumFractionDigits: dec});
const dentroDoHorarioNoturno = extrai("dentroDoHorarioNoturno");
const intensidadeEscurecimento = extrai("intensidadeEscurecimento");
const pixelShiftPosicao = extrai("pixelShiftPosicao");
const descansoDeveMostrar = extrai("descansoDeveMostrar");
const textoClima = extrai("textoClima");

const cfgPadrao = {
  protecao_noturna: true, noturno_inicio_hora: 23, noturno_fim_hora: 7,
  noturno_intensidade_percent: 25, escurecer_parado: true,
  escurecer_parado_minutos: 5, escurecer_parado_intensidade_percent: 50,
  pixel_shift: true, descanso: true, descanso_minutos: 5,
};

// Item 8: horario noturno com virada de meia-noite.
ok(dentroDoHorarioNoturno(23, 23, 7) && dentroDoHorarioNoturno(2, 23, 7) &&
   dentroDoHorarioNoturno(6, 23, 7) && !dentroDoHorarioNoturno(7, 23, 7) &&
   !dentroDoHorarioNoturno(22, 23, 7),
   "noturno 23h-7h atravessa a meia-noite");
ok(dentroDoHorarioNoturno(14, 13, 18) && !dentroDoHorarioNoturno(18, 13, 18) &&
   !dentroDoHorarioNoturno(10, 10, 10),
   "janela comum e inicio=fim (vazia)");
// Noturno leve fora de jogo; pausa no modo jogo e nas Configuracoes.
ok(intensidadeEscurecimento(cfgPadrao, 2, false, 0, false, false) === 25,
   "madrugada fora de jogo: escurece leve (25%)");
ok(intensidadeEscurecimento(cfgPadrao, 2, true, 9999, true, false) === 0,
   "jogando de madrugada: nao escurece nada");
ok(intensidadeEscurecimento(cfgPadrao, 2, false, 9999, true, true) === 0,
   "Configuracoes abertas: nao escurece");
ok(intensidadeEscurecimento(cfgPadrao, 15, false, 0, true, false) === 0,
   "tarde com interacao recente: sem escurecimento");
// Parado: idle de verdade + carga baixa + sem jogo. Desde a
// 1.6.0 o escurecer-parado so entra com o descanso desligado
// (com ele ligado, aos 5 min quem entra e o relogio).
const cfgSemDescanso = Object.assign({}, cfgPadrao, {descanso: false});
ok(intensidadeEscurecimento(cfgSemDescanso, 15, false, 300, true, false) === 50,
   "5 min parado com carga baixa (sem descanso): escurece 50%");
ok(intensidadeEscurecimento(cfgSemDescanso, 15, false, 299, true, false) === 0,
   "antes dos 5 min: nao escurece");
ok(intensidadeEscurecimento(cfgSemDescanso, 15, false, 3600, false, false) === 0,
   "carga alta (trabalhando): nao escurece mesmo sem input");
ok(intensidadeEscurecimento(cfgSemDescanso, 15, false, null, true, false) === 0,
   "sem fonte de idle: nao escurece no chute");
ok(intensidadeEscurecimento(cfgSemDescanso, 2, false, 3600, true, false) === 50,
   "noturno + parado: vale o maior (50%)");
ok(intensidadeEscurecimento(cfgPadrao, 15, false, 3600, true, false) === 0,
   "descanso ligado: parado nao briga com o relogio");
const cfgDesligado = Object.assign({}, cfgPadrao,
  {protecao_noturna: false, escurecer_parado: false});
ok(intensidadeEscurecimento(cfgPadrao, 15, false, 3600, true, false, true) === 0,
   "descanso aberto: parado nao escurece por cima (noturno leve continua)");
ok(intensidadeEscurecimento(cfgPadrao, 2, false, 3600, true, false, true) === 25,
   "descanso de madrugada: so o noturno leve (25%)");
ok(intensidadeEscurecimento(cfgDesligado, 2, false, 3600, true, false) === 0,
   "tudo desligavel nas Configuracoes");
// Pixel shift: poucos px, ciclo lento, volta ao centro.
const posicoes = [0, 60, 120, 180, 240, 300, 360, 420].map(s => pixelShiftPosicao(s));
ok(posicoes.every(([x, y]) => Math.abs(x) <= 2 && Math.abs(y) <= 2),
   "pixel shift no maximo 2 px (nao corta nas bordas)");
ok(new Set(posicoes.map(p => p.join(","))).size === 8 &&
   pixelShiftPosicao(480).join(",") === "0,0" &&
   pixelShiftPosicao(30).join(",") === "0,0",
   "pixel shift: 8 posicoes, troca a cada minuto, volta ao centro");
ok(win.includes("GetLastInputInfo") && lib.includes("idle_segundos"),
   "idle honesto via GetLastInputInfo sem admin, no snapshot");
ok(html.includes('id="escurecimento"') && html.includes('id="cfg-noturno"') &&
   html.includes('id="cfg-parado"') && html.includes('id="cfg-pixel-shift"'),
   "overlay + opcoes de protecao nas Configuracoes");

// Item 9: lista branca do celular (detalhe provado nos testes Rust).
ok(phone.includes("parse_acao") && phone.includes("AcaoCelular") &&
   phone.includes('"/api/acao"') && phone.includes('"/api/controle"') &&
   phone.includes('"/api/resumo"'),
   "rotas de controle/resumo/acao no servidor do celular");
ok(phone.includes("acao nao permitida") && phone.includes("401"),
   "fora da lista branca recusa; sem sessao recusa");
const corpoControle = (bin.split("fn controle_estado_json")[1] || "").split("\nfn ")[0];
ok(bin.includes("controle_estado_json") &&
   !corpoControle.includes("celular_senha") &&
   !corpoControle.includes("alerta_topico"),
   "estado do controle montado campo a campo, sem senha/topico");
ok(html.includes("CFG_RELER_CHAVES") && html.includes("5000"),
   "tela percebe tema/layout/modo trocados pelo celular (releitura 5s)");

// Item 10: descanso so fora de jogo, apos idle, nunca por cima.
ok(descansoDeveMostrar(cfgPadrao, false, 300, false, false),
   "5 min parado fora de jogo: descanso entra (1.6.0)");
ok(!descansoDeveMostrar(cfgPadrao, true, 3600, false, false),
   "jogando: descanso nunca entra");
ok(!descansoDeveMostrar(cfgPadrao, false, 299, false, false) &&
   !descansoDeveMostrar(cfgPadrao, false, null, false, false),
   "antes do tempo ou sem fonte de idle: nao entra");
ok(!descansoDeveMostrar(cfgPadrao, false, 3600, true, false) &&
   !descansoDeveMostrar(cfgPadrao, false, 3600, false, true),
   "Configuracoes/resumo abertos: descanso nao cobre");
ok(!descansoDeveMostrar(Object.assign({}, cfgPadrao, {descanso: false}),
     false, 3600, false, false),
   "descanso desligavel nas Configuracoes");
// Clima honesto: sem rede = sem linha; com dados, texto completo.
ok(textoClima(null) === "" && textoClima({}) === "",
   "sem clima (offline): linha some, sem inventar");
const climaTexto = textoClima({temperatura_c: 27.4, descricao: "parcialmente nublado",
  sensacao_c: 31.2, umidade_percent: 78});
ok(climaTexto.includes("27°C") && climaTexto.includes("parcialmente nublado") &&
   climaTexto.includes("sensação 31°C") && climaTexto.includes("Penha Circular"),
   "clima com temperatura/descricao/sensacao/umidade/local: " + climaTexto);
ok(clima.includes("api.open-meteo.com") && clima.includes("CACHE_SECS: u64 = 900") &&
   clima.includes("-22.84") && clima.includes("-43.28"),
   "Open-Meteo sem chave, Penha Circular aproximada, cache 15 min");
ok(html.includes('id="descanso"') && html.includes('id="descanso-relogio"') &&
   html.includes('id="descanso-clima"') && html.includes('id="descanso-consumo"') &&
   html.includes('id="cfg-descanso"'),
   "tela de descanso com relogio/clima/consumo + opcao nas Configuracoes");
ok(bin.includes("get_clima") && bin.includes("ClimaCache"),
   "comando de clima com cache no Rust (busca em segundo plano)");
// 1.6.3: clima ao abrir + persistido + repede rapido sem linha.
ok(bin.includes("buscar_clima_se_preciso") && bin.includes("clima.json") &&
   bin.includes("com_salvo") && clima.includes("parse_salvo") &&
   clima.includes("tentar_iniciar_busca") && clima.includes("TETO_SECS"),
   "clima: busca ao abrir, persiste em clima.json, uma busca por vez");
ok(html.includes("_intervaloBuscaClima") && html.includes("idade_segundos"),
   "tela repede clima em 5s sem linha e rotula idade da leitura");
const climaVelho = textoClima({temperatura_c: 29, descricao: "céu limpo",
  idade_segundos: 2700});
ok(climaVelho.startsWith("Penha Circular · 29°C · céu limpo") &&
   climaVelho.includes("atualizado há 45 min"),
   "clima velho rotulado com idade: " + climaVelho);

// Versao 1.4.0 na tela e padroes documentados na config.
ok(html.includes("Sensor Panel 1.6.3") && !html.includes("Sensor Panel 1.6.2"),
   "versao 1.6.3 na tela");
// 1.6.2: relogio do descanso gigante com segundos.
ok(html.includes('id="descanso-segundos"') &&
   html.includes("atualizarRelogioDescanso") &&
   html.includes("getSeconds()") &&
   html.includes("min(52vh, 23vw)"),
   "descanso: relogio dominante (clamp vh/vw) com segundos");
ok(lib.includes("noturno_inicio_hora: 23") && lib.includes("descanso_minutos: 5"),
   "padroes no nucleo (23h-7h leve, descanso 5 min desde a 1.6.0)");

if (falhas) { console.error(falhas + " teste(s) falharam"); process.exit(1); }
console.log("todos os testes do lote C passaram");
