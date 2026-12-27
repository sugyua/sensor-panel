// Regressao de performance (1.1.2): tick de 1s so atualiza o que
// mudou. Antes, mesmo com o PC parado, cada tick reescrevia ~28
// textos + 10 HTML, realocava os canvas dos graficos e relia
// layout/cor de todos eles; no modo jogo desenhava tambem os 3
// graficos dos cartoes escondidos.
// Rode com: node tests/performance.test.js
const fs = require("fs");
const path = require("path");
const html = fs.readFileSync(
  path.join(__dirname, "..", "ui-dist", "index.html"), "utf8");
const script = html.match(/<script>([\s\S]*?)<\/script>/)[1];

let stats;
function resetStats() {
  stats = { textWrites: 0, htmlWrites: 0, classOps: 0, styleWrites: 0,
            canvasRealloc: 0, canvasDrawOps: 0, rectReads: 0, computedStyle: 0,
            querySelector: 0 };
}
resetStats();

function makeCtx() {
  return new Proxy({}, { get(t, p) {
    if (p in t) return t[p];
    return (...a) => { stats.canvasDrawOps++; };
  }, set(t, p, v) { t[p] = v; return true; } });
}
const FakeProto = {};
Object.defineProperty(FakeProto, "textContent", {
  get() { return this._text; },
  set(v) { stats.textWrites++; this._text = String(v); } });
Object.defineProperty(FakeProto, "innerHTML", {
  get() { return this._html; },
  set(v) { stats.htmlWrites++; this._html = String(v); } });
function makeEl(id) {
  const el = Object.assign(Object.create(FakeProto), {
    id, _text: "", _html: "", value: "", checked: false, disabled: false,
    dataset: {}, tagName: "DIV",
    style: new Proxy({ setProperty() {} }, { set(t, p, v) { stats.styleWrites++; t[p] = v; return true; },
                           get(t, p) { return t[p]; } }),
    classList: {
      _s: new Set(),
      add(...c) { stats.classOps++; c.forEach(x => this._s.add(x)); },
      remove(...c) { stats.classOps++; c.forEach(x => this._s.delete(x)); },
      toggle(c, force) { stats.classOps++; force ? this._s.add(c) : this._s.delete(c); return !!force; },
      contains(c) { return this._s.has(c); },
    },
    children: {},
    querySelector(sel) { stats.querySelector++;
      return this.children[sel] || (this.children[sel] = makeEl(id + sel)); },
    getBoundingClientRect() { stats.rectReads++; return { width: 281, height: 17 }; },
    getContext() { return makeCtx(); },
    closest() { return makeEl("section"); },
    addEventListener() {},
    setAttribute() {},
  });
  let w = 300, h = 150;
  Object.defineProperty(el, "width", { get() { return w; },
    set(v) { stats.canvasRealloc++; w = v; } });
  Object.defineProperty(el, "height", { get() { return h; },
    set(v) { stats.canvasRealloc++; h = v; } });
  return el;
}
const els = {};
const body = makeEl("body");
global.document = {
  getElementById(id) { return els[id] || (els[id] = makeEl(id)); },
  addEventListener() {},
  body,
  documentElement: makeEl("html"),
  activeElement: { tagName: "BODY" },
};
global.window = {
  __TAURI__: { core: { invoke: async () => "{}" }, event: { listen() {} } },
  devicePixelRatio: 1,
  addEventListener() {},
};
global.getComputedStyle = () => { stats.computedStyle++;
  return { getPropertyValue: () => "#4ade80" }; };
const intervals = [];
global.setInterval = (fn, ms) => { intervals.push(ms); return intervals.length; };
global.clearInterval = () => {};
global.setTimeout = () => 0;

// Expõe render/hist/clockTick do script avaliado.
const vm = require("vm");
const sandbox = { document: global.document, window: global.window,
  getComputedStyle: global.getComputedStyle, setInterval: global.setInterval,
  clearInterval: global.clearInterval, setTimeout: global.setTimeout, console };
sandbox.globalThis = sandbox;
vm.createContext(sandbox);
vm.runInContext(script + "\n;this.__api = { render, hist, clockTick };", sandbox);
const renderFn = sandbox.__api.render, histObj = sandbox.__api.hist;
// Histórico cheio (5 min) = estado real depois de 5 min aberto.
for (const k of ["gpu", "cpu", "ram"])
  for (let i = 0; i < 300; i++) histObj[k].push(20 + 10 * Math.sin(i / 9));

function snapshot(mudou) {
  const d = mudou ? 1 : 0;
  return {
    gpu: { name: "AMD Radeon RX 7800 XT", temperature_c: 52 + d, usage_percent: 31 + d,
      vram_used_bytes: 5.2e9, vram_total_bytes: 16e9, hotspot_c: 61, memory_temperature_c: 58,
      fan_rpm: 900, fan_percent: 30, power_w: 85 + d, gfx_clock_mhz: 2100, memory_clock_mhz: 2438,
      usage_percent_afterburner: 33 },
    cpu_name: "AMD Ryzen 5 5600X 6-Core Processor", cpu_temperature_c: 55 + d,
    cpu_percent: 22 + d, cpu_power_w: 48, cpu_cores: 12, cpu_sensor_source: "msi-afterburner",
    ram_used_percent: 41, ram_used_gib: 13.1, ram_total_gib: 31.9,
    power_total_w: 133 + d, power_pc_w: 205 + d, ping_ms: 9, uptime_seconds: 90061,
    fps: { fps: 111 + d, average: 99, one_percent_low: 45, game_name: "coroq-engine.exe", rtss_running: true },
    network: { down_bytes_per_sec: 1250000, up_bytes_per_sec: 120000, interface: "Ethernet" },
    disks: ["C", "D", "E", "F", "H"].map((L, i) => ({
      mount: L + ":\\", free_bytes: (100 + i * 120) * 1073741824,
      total_bytes: 500 * 1073741824, used_percent: 40 + i, temperature_c: 35 + i })),
    recordes: { maior_temp_gpu_c: 78, maior_temp_cpu_c: 82, maior_fps: 240 },
    energia: { hoje_kwh: 1.234, semana_kwh: 8.5, mes_kwh: 30.25, desde_unix: 1766000000 },
    notes: [],
  };
}


let falhas = 0;
function ok(cond, nome) {
  console.log((cond ? "ok   " : "FALHOU ") + nome);
  if (!cond) falhas++;
}
const s = snapshot(false);
renderFn(s);                       // primeira pintura: tudo novo
resetStats();
renderFn(snapshot(false));         // PC parado: nada mudou
ok(stats.textWrites === 0, "tick sem mudanca: 0 escritas de texto (" + stats.textWrites + ")");
ok(stats.htmlWrites === 0, "tick sem mudanca: 0 escritas de HTML (" + stats.htmlWrites + ")");
ok(stats.canvasRealloc === 0, "tick sem mudanca: canvas nao realoca (" + stats.canvasRealloc + ")");
ok(stats.rectReads === 0 && stats.computedStyle === 0,
   "tick sem mudanca: sem reler layout/cor (" + stats.rectReads + "/" + stats.computedStyle + ")");
ok(stats.querySelector === 0 && stats.classOps === 0 && stats.styleWrites === 0,
   "tick sem mudanca: sem querySelector/classe/estilo");
resetStats();
renderFn(snapshot(true));          // poucos valores mudaram
// 1.3.0: linhas secundarias (clocks/ventoinhas) e cartao Memoria
// sao textos novos legitimos quando o valor muda; o limite sobe
// de 28 para 32, mas tick parado continua com 0 escritas (acima).
ok(stats.textWrites > 0 && stats.textWrites < 32,
   "tick com mudanca: so o que mudou escreve (" + stats.textWrites + " textos)");
renderFn(snapshot(true));          // entra no modo jogo (3 leituras)
resetStats();
renderFn(snapshot(true));          // modo jogo estavel, nada mudou
ok(stats.textWrites === 0 && stats.htmlWrites === 0,
   "modo jogo sem mudanca: 0 escritas");
// 2 graficos visiveis no modo jogo, nao 5: ops de desenho bem
// abaixo dos ~1595 de antes (historico senoidal sempre muda).
ok(stats.canvasDrawOps < 900,
   "modo jogo: so os 2 graficos visiveis desenham (" + stats.canvasDrawOps + " ops)");
resetStats();
for (let i = 0; i < 4; i++) sandbox.__api.clockTick();
ok(stats.textWrites <= 2, "relogio: no maximo 1 escrita/s (" + stats.textWrites + " em 4 chamadas)");
// 1.6.0: existe UM intervalo de 250ms, o de atividade, que so
// pede leitura com o descanso ou as Configuracoes abertos (fora
// disso retorna na hora). O relogio continua 1x/s.
ok(intervals.filter(ms => ms === 250).length === 1,
   "so o intervalo de atividade acorda 4x/s, e so com descanso/config abertos (intervalos: " + intervals.join(",") + ")");
if (falhas) { console.error(falhas + " teste(s) falharam"); process.exit(1); }
console.log("todos os testes de performance passaram");
