// Botao de atualizacao na tela principal (1.1.3): aparece SO com
// versao nova disponivel (grande, no rodape, clicavel, chamando o
// mesmo update_apply das Configuracoes). Sem atualizacao,
// verificando ou com erro de checagem: ausente (display none).
// Baixando: visivel e desabilitado com o progresso. Erro ao
// aplicar: botao volta para tentar de novo + erro visivel ao lado.
// Rode com: node tests/botao-atualizacao.test.js
const fs = require("fs");
const path = require("path");
const html = fs.readFileSync(
  path.join(__dirname, "..", "ui-dist", "index.html"), "utf8");
const script = html.match(/<script>([\s\S]*?)<\/script>/)[1];

let falhas = 0;
function ok(cond, nome) {
  console.log((cond ? "ok   " : "FALHOU ") + nome);
  if (!cond) falhas++;
}

// CSS/HTML: botao nasce escondido, no rodape (tela principal),
// fora das Configuracoes; o texto antigo do rodape sumiu.
ok(/#btn-update-main \{[^}]*display: none/.test(html),
   "CSS: botao nasce display none (sem ocupar espaco)");
const rodape = html.match(/<footer[^>]*>[\s\S]*?<\/footer>/)[0]; // 1.4.0: footer com id (pixel shift)
ok(rodape.includes('id="btn-update-main"'), "botao fica no rodape da tela principal");
ok(!html.includes('id="update-aviso"'), "texto antigo do rodape foi substituido");
ok(html.includes('id="btn-update-apply"'), "botao das Configuracoes continua existindo");

// DOM falso minimo, no padrao do performance.test.js, mas
// guardando os handlers de clique e as chamadas ao invoke.
const FakeProto = {};
Object.defineProperty(FakeProto, "textContent", {
  get() { return this._text; }, set(v) { this._text = String(v); } });
Object.defineProperty(FakeProto, "innerHTML", {
  get() { return this._html; }, set(v) { this._html = String(v); } });
function makeEl(id) {
  const el = Object.assign(Object.create(FakeProto), {
    id, _text: "", _html: "", value: "", checked: false, disabled: false,
    title: "", dataset: {}, tagName: "DIV", handlers: {},
    style: { setProperty() {} },
    classList: { _s: new Set(),
      add(...c) { c.forEach(x => this._s.add(x)); },
      remove(...c) { c.forEach(x => this._s.delete(x)); },
      toggle(c, f) { f ? this._s.add(c) : this._s.delete(c); return !!f; },
      contains(c) { return this._s.has(c); } },
    children: {},
    querySelector(sel) { return this.children[sel] || (this.children[sel] = makeEl(id + sel)); },
    getBoundingClientRect() { return { width: 281, height: 17 }; },
    getContext() { return new Proxy({}, { get: (t, p) => t[p] || (() => {}),
                                           set(t, p, v) { t[p] = v; return true; } }); },
    closest() { return makeEl("section"); },
    addEventListener(ev, fn) { this.handlers[ev] = fn; },
    setAttribute() {},
  });
  let w = 300, h = 150;
  Object.defineProperty(el, "width", { get: () => w, set(v) { w = v; } });
  Object.defineProperty(el, "height", { get: () => h, set(v) { h = v; } });
  return el;
}
const els = {};
const chamadas = [];
let respostaApply = "{}";
const documentFake = {
  getElementById(id) { return els[id] || (els[id] = makeEl(id)); },
  addEventListener() {},
  body: makeEl("body"),
  documentElement: makeEl("html"),
  activeElement: { tagName: "BODY" },
};
const windowFake = {
  __TAURI__: { core: { invoke: async (cmd) => {
      chamadas.push(cmd);
      return cmd === "update_apply" ? respostaApply : "{}";
    } }, event: { listen() {} } },
  devicePixelRatio: 1,
  addEventListener() {},
};
const vm = require("vm");
const sandbox = { document: documentFake, window: windowFake,
  getComputedStyle: () => ({ getPropertyValue: () => "#4ade80" }),
  setInterval: () => 1, clearInterval() {}, setTimeout: () => 0, console };
sandbox.globalThis = sandbox;
vm.createContext(sandbox);
vm.runInContext(script + "\n;this.__api = { renderUpdate };", sandbox);
const renderUpdate = sandbox.__api.renderUpdate;
const btnMain = () => els["btn-update-main"];
const btnCfg = () => els["btn-update-apply"];
const erroEl = () => els["update-erro"];
const base = { atual: "1.1.3", verificando: false, disponivel: null,
               erro: null, progresso: null };

(async () => {
  // Sem atualizacao: ausente.
  renderUpdate({ ...base });
  ok(btnMain().style.display === "none", "sem atualizacao: botao ausente");
  ok(erroEl().style.display === "none", "sem atualizacao: sem erro no rodape");
  ok(btnCfg().disabled === true, "sem atualizacao: botao das Configuracoes desabilitado");

  // Verificando (mesmo ja sabendo de uma versao): ausente.
  renderUpdate({ ...base, verificando: true, disponivel: "1.1.4" });
  ok(btnMain().style.display === "none", "verificando: botao ausente");

  // Erro de checagem (sem versao disponivel): ausente.
  renderUpdate({ ...base, erro: "sem internet" });
  ok(btnMain().style.display === "none", "erro de checagem: botao ausente");

  // Com atualizacao: visivel, clicavel, texto com a versao.
  renderUpdate({ ...base, disponivel: "1.1.4" });
  ok(btnMain().style.display === "inline-flex", "com atualizacao: botao visivel");
  ok(btnMain().disabled === false, "com atualizacao: botao clicavel");
  ok(btnMain().textContent === "⬆ Atualizar para 1.1.4",
     "com atualizacao: texto do botao (" + btnMain().textContent + ")");
  ok(btnCfg().disabled === false &&
     btnCfg().textContent === "Atualizar para 1.1.4",
     "com atualizacao: botao das Configuracoes tambem pronto");

  // Clique no botao principal chama update_apply (o mesmo das
  // Configuracoes) e desabilita os dois enquanto aplica.
  respostaApply = JSON.stringify({ ...base, disponivel: "1.1.4",
    progresso: "Baixando a versão 1.1.4…" });
  await btnMain().handlers.click();
  ok(chamadas.filter(c => c === "update_apply").length === 1,
     "clique no botao principal chama update_apply");
  ok(btnMain().disabled === true && btnCfg().disabled === true,
     "baixando: os dois botoes desabilitados");
  ok(btnMain().style.display === "inline-flex" &&
     btnMain().textContent.includes("Baixando"),
     "baixando: botao mostra o progresso (" + btnMain().textContent + ")");

  // Erro ao aplicar: botao volta (tentar de novo) + erro visivel.
  renderUpdate({ ...base, disponivel: "1.1.4",
    erro: "Atualização não aplicada: sha256 nao confere." });
  ok(btnMain().style.display === "inline-flex" && btnMain().disabled === false,
     "erro ao aplicar: botao volta clicavel");
  ok(erroEl().style.display === "inline" &&
     erroEl().textContent.includes("sha256"),
     "erro ao aplicar: erro visivel ao lado do botao");

  // Clique pelo botao das Configuracoes segue funcionando.
  respostaApply = JSON.stringify({ ...base, disponivel: "1.1.4",
    progresso: "Baixando a versão 1.1.4…" });
  await btnCfg().handlers.click();
  ok(chamadas.filter(c => c === "update_apply").length === 2,
     "clique nas Configuracoes tambem chama update_apply");

  // Atualizou (sem disponivel de novo): botao some de vez.
  renderUpdate({ ...base, atual: "1.1.4" });
  ok(btnMain().style.display === "none", "depois de atualizar: botao some");

  if (falhas) { console.error(falhas + " teste(s) falharam"); process.exit(1); }
  console.log("todos os testes do botao de atualizacao passaram");
})();
