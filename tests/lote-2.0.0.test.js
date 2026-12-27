// 2.0.0 (item 10 de 10 + central completa no celular):
// personalizacao de verdade (temas novos, cor de destaque,
// foto de fundo na espera, backup completo sem segredos) e
// pagina pareada em secoes com atalho na tela inicial.
// Rode com: node tests/lote-2.0.0.test.js
const fs = require("fs");
const path = require("path");

const raiz = path.join(__dirname, "..");
const html = fs.readFileSync(path.join(raiz, "ui-dist", "index.html"), "utf8");
const lib = fs.readFileSync(path.join(raiz, "src", "lib.rs"), "utf8");
const bin = fs.readFileSync(path.join(raiz, "src", "bin", "sensor-panel-ui.rs"), "utf8");
const phone = fs.readFileSync(path.join(raiz, "src", "phone.rs"), "utf8");
const pers = fs.readFileSync(path.join(raiz, "src", "personalizacao.rs"), "utf8");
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
const textoSobreCor = extrai("textoSobreCor");

// Cor de destaque: texto do botao sempre legivel.
ok(textoSobreCor("#2563eb") === "#fff", "azul padrao: texto branco");
ok(textoSobreCor("#fde68a") === "#11151f", "amarelo claro: texto escuro");
ok(textoSobreCor("#000000") === "#fff", "preto: texto branco");
ok(textoSobreCor("banana") === "#fff", "cor invalida: branco (sem quebrar)");

// Temas prontos novos na tela, no celular e na config.
for (const tema of ["escuro", "claro", "daltonico", "roxo", "verde", "ambar"]) {
  ok(lib.includes('"' + tema + '"'), "tema " + tema + " aceito na config");
  ok(html.includes('value="' + tema + '"'), "tema " + tema + " nas Configuracoes");
  ok(phone.includes("value='" + tema + "'"), "tema " + tema + " no celular");
}
for (const tema of ["roxo", "verde", "ambar"]) {
  ok(html.includes('html[data-tema="' + tema + '"] body'),
     "CSS do tema " + tema + " com fundo/texto proprios");
}
ok(html.includes("--destaque: #2563eb"),
   "cor de destaque padrao = azul de sempre (visual atual intacto)");
ok(lib.includes("cor_destaque") && lib.includes("espera_foto_escurecer_percent"),
   "config guarda cor de destaque e escurecimento da foto");
ok(phone.includes("CorDestaque") && phone.includes("FotoEscurecer") &&
   phone.includes("FotoRemover"),
   "lista branca do celular: cor, escurecer e remover foto");

// Foto de fundo na espera.
ok(html.includes('id="descanso-foto"') && html.includes('id="descanso-veu"'),
   "espera tem foto + veu atras do relogio");
ok(html.includes("object-fit: cover"), "foto cobre a telinha sem deformar");
ok(html.includes('id="cfg-foto-arquivo"') && html.includes('accept="image/*"'),
   "escolher foto local nas Configuracoes");
ok(html.includes("createImageBitmap") && html.includes("1280") &&
   html.includes("salvar_foto_espera"),
   "tela corta para 1280x400 e salva pelo comando Rust");
ok(phone.includes("createImageBitmap") && phone.includes("/api/foto-espera"),
   "celular envia da galeria cortando para a telinha");
ok(pers.includes("FOTO_MAX_BYTES") && pers.includes("validar_foto") &&
   pers.includes("espera-foto.img"),
   "Rust valida tipo/tamanho/dimensao e guarda so no PC");
ok(bin.includes("get_foto_espera") && bin.includes("remover_foto_espera"),
   "comandos de foto registrados no binario");

// Backup completo sem segredos.
ok(pers.includes("config_sem_segredos") && pers.includes("celular_senha") &&
   pers.includes("alerta_topico") && pers.includes("backup-antes-importar"),
   "backup fora PIN/topico e copia do estado atual antes de importar");
ok(pers.includes("ARQUIVOS_BACKUP") && pers.includes("perfis-jogos.json") &&
   pers.includes("consumo.json") && pers.includes("historico-jogos.json") &&
   pers.includes("recordes-rust.json"),
   "backup leva config+recordes+historico+consumo+perfis num arquivo so");
ok(html.includes('id="btn-backup-exportar"') &&
   html.includes('id="cfg-backup-arquivo"') && html.includes("confirm("),
   "Configuracoes: exportar e importar com confirmacao");
ok(phone.includes("/api/backup.json") && phone.includes("/api/backup"),
   "celular: baixar e importar backup autenticado");
ok(bin.includes("RecarregarDados"),
   "coletor rele os dados apos importar (nao sobrescreve o restaurado)");

// Central do celular em secoes + atalho.
for (const secao of ["Agora", "Espera", "Personalizar", "Energia",
                     "Jogos", "Discos", "Alertas"]) {
  ok(phone.includes(secao), "secao " + secao + " na central do celular");
}
ok(phone.includes("apple-touch-icon") && phone.includes("/manifest.webmanifest") &&
   phone.includes("apple-mobile-web-app-capable"),
   "atalho na tela inicial com nome e icone");
ok(phone.includes("Adicionar à Tela de Início"),
   "pagina ensina a criar o atalho");
ok(phone.includes("401"), "401 sem sessao mantido nas rotas novas");

// Versao e workflows.
const versao = fs.readFileSync(path.join(raiz, "VERSION"), "utf8").trim();
ok(/^2\.0\.\d+$/.test(versao), "VERSION 2.0.x");
ok(/Sensor Panel 2\.0\.\d+/.test(html), "rodape mostra 2.0.x");
ok(ci.includes("node tests/lote-2.0.0.test.js"), "CI roda a suite 2.0.0");
ok(release.includes("node tests/lote-2.0.0.test.js"), "Release roda a suite 2.0.0");
ok(!ci.includes("upload-artifact") && !release.includes("upload-artifact"),
   "Actions continua com 0 artefatos");

if (falhas) { console.error(falhas + " falha(s)"); process.exit(1); }
console.log("lote 2.0.0: tudo ok");
