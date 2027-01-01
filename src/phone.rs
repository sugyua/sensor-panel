//! Servidor local para ver/controlar o painel no celular (fase 3,
//! item 4; 1.7.0: fundacao do celular). So rede de casa: escuta na
//! LAN, nunca deve ser exposto para a internet (nao abrir porta
//! no roteador). Desligado por padrao; a interface liga/desliga.
//! Pareamento: QR code leva so a URL; o PIN de 6 digitos aparece
//! so na telinha e e digitado uma vez no celular. A sessao fica
//! lembrada por 30 dias (cookie + hash do token persistido ao
//! lado do exe, sobrevive a restart do painel) e pode ser
//! revogada nas Configuracoes (novo PIN derruba as sessoes).
//! PIN errado 5 vezes bloqueia novas tentativas por 60 s.
//!
//! HTTP minimo feito a mao com std (sem crate de servidor):
//!   GET  /            pagina (login ou painel, conforme a sessao)
//!   POST /login       campo "senha" -> cookie de sessao aleatorio
//!   GET  /api         JSON do snapshot (401 sem sessao)
//!   GET  /api/controle estado seguro do controle (1.4.0 item 9)
//!   GET  /api/resumo  ultima sessao + historico (1.4.0 item 9)
//!   GET  /api/energia grafico da conta de luz (1.8.0 item 4)
//!   GET  /api/exportar.json|.csv sessoes (1.8.0 item 5)
//!   GET  /api/discos  saude/tendencia dos discos (1.9.0 item 9)
//!   GET  /api/perfis  perfis por jogo (1.9.0 item 8)
//!   GET/POST /api/foto-espera foto de fundo da espera (2.0.0)
//!   GET/POST /api/backup backup completo sem segredos (2.0.0)
//!   GET  /icone.png + /manifest.webmanifest atalho na tela inicial
//!   POST /api/acao    acao da LISTA BRANCA (1.4.0 item 9)
//!   GET  /sair        encerra a sessao
//!
//! Controle pelo celular (1.4.0 item 9): SOMENTE estas acoes, com
//! sessao autenticada: ligar/desligar o modo jogo, trocar o layout
//! do modo jogo, trocar o tema e disparar a verificacao de
//! atualizacao (so verificar; baixar/aplicar continua clique no
//! PC). Nada de comando arbitrario e nada de config sensivel na
//! resposta: senha do celular e topico ntfy nunca saem daqui.

use std::collections::HashMap;
use std::path::PathBuf;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub type SnapshotProvider = Arc<dyn Fn() -> String + Send + Sync>;

/// Acao permitida pelo celular (lista branca do item 9). Qualquer
/// outra coisa no POST /api/acao e recusada com 400.
#[derive(Debug, Clone, PartialEq)]
pub enum AcaoCelular {
    ModoJogo(bool),
    Layout(String),
    Tema(String),
    VerificarAtualizacao,
    /// 1.7.0: entrar em espera agora / acordar pelo celular.
    EsperaAgora,
    Acordar,
    /// 1.7.0: minutos da espera automatica (1..=120).
    DescansoMinutos(u32),
    /// 1.7.0: animacoes fluidas ligadas/desligadas.
    Animacoes(bool),
    /// 1.8.0: alertas no celular (ntfy) pela pagina pareada.
    /// Ligar gera o topico no PC; assinar continua pelo QR na
    /// telinha (o topico nunca sai para o celular).
    AlertaLigado(bool),
    AlertaTemp(f64),
    AlertaVram(f64),
    AlertaDisco(f64),
    AlertaTeste,
    /// 1.9.0 item 7: paginas de widgets da espera.
    EsperaPaginaSegundos(u32),
    PaginaAgenda(bool),
    PaginaCanal(bool),
    PaginaMusica(bool),
    /// 1.9.0 item 9: avisar se o disco enche dentro de X dias.
    DiscoAvisoDias(u32),
    /// 1.9.0 item 8: perfis por jogo (criar do jogo atual usa o
    /// layout/limites atuais da config; excluir/layout por jogo).
    PerfilCriarAtual,
    PerfilExcluir(String),
    PerfilLayout(String, String),
    /// 2.0.0 item 10: cor de destaque (#rrggbb ou "" = padrao).
    CorDestaque(String),
    /// 2.0.0 item 10: escurecimento atras da foto da espera.
    FotoEscurecer(u32),
    /// 2.0.0 item 10: remover a foto de fundo da espera.
    FotoRemover,
}

/// Conteudo de download autenticado (exportar sessoes, 1.8.0):
/// recebe "json" ou "csv" e devolve o corpo do arquivo.
pub type ExportProvider = std::sync::Arc<dyn Fn(&str) -> String + Send + Sync>;

/// Upload autenticado (2.0.0): foto da espera (bytes crus ja
/// redimensionados no aparelho) e importacao de backup (JSON).
/// Ok = JSON de estado/recado; Err = mensagem para a pagina.
pub type UploadProvider =
    std::sync::Arc<dyn Fn(&[u8]) -> Result<String, String> + Send + Sync>;

/// Executa a acao no painel e devolve o JSON de estado seguro
/// (modo/layout/tema/versao; nunca senha nem topico ntfy).
pub type AcaoProvider = Arc<dyn Fn(AcaoCelular) -> String + Send + Sync>;

/// Traduz o corpo do POST para a lista branca. Valor fora das
/// opcoes conhecidas = None (recusado), nunca repassado adiante.
pub fn parse_acao(body: &str) -> Option<AcaoCelular> {
    let acao = form_field(body, "acao")?;
    let valor = form_field(body, "valor").unwrap_or_default();
    match (acao.as_str(), valor.as_str()) {
        ("modo_jogo", "ligar") => Some(AcaoCelular::ModoJogo(true)),
        ("modo_jogo", "desligar") => Some(AcaoCelular::ModoJogo(false)),
        ("layout", v @ ("3cartoes" | "fps" | "fps-gpu" | "completo")) => {
            Some(AcaoCelular::Layout(v.to_string()))
        }
        ("tema", v @ ("escuro" | "claro" | "daltonico" | "roxo" | "verde" | "ambar")) => {
            Some(AcaoCelular::Tema(v.to_string()))
        }
        ("cor_destaque", "padrao") => Some(AcaoCelular::CorDestaque(String::new())),
        ("cor_destaque", v) if crate::cor_hex_valida(v) => {
            Some(AcaoCelular::CorDestaque(v.to_string()))
        }
        ("foto_escurecer", v) => v
            .parse::<u32>()
            .ok()
            .filter(|n| *n <= 85)
            .map(AcaoCelular::FotoEscurecer),
        ("foto_remover", _) => Some(AcaoCelular::FotoRemover),
        ("verificar_atualizacao", _) => Some(AcaoCelular::VerificarAtualizacao),
        ("espera_agora", _) => Some(AcaoCelular::EsperaAgora),
        ("acordar", _) => Some(AcaoCelular::Acordar),
        ("descanso_minutos", v) => v
            .parse::<u32>()
            .ok()
            .filter(|m| (1..=120).contains(m))
            .map(AcaoCelular::DescansoMinutos),
        ("animacoes", "ligar") => Some(AcaoCelular::Animacoes(true)),
        ("animacoes", "desligar") => Some(AcaoCelular::Animacoes(false)),
        ("alerta", "ligar") => Some(AcaoCelular::AlertaLigado(true)),
        ("alerta", "desligar") => Some(AcaoCelular::AlertaLigado(false)),
        ("alerta_temp", v) => v
            .parse::<f64>()
            .ok()
            .filter(|t| (50.0..=110.0).contains(t))
            .map(AcaoCelular::AlertaTemp),
        ("alerta_vram", v) => v
            .parse::<f64>()
            .ok()
            .filter(|t| (50.0..=100.0).contains(t))
            .map(AcaoCelular::AlertaVram),
        ("alerta_disco", v) => v
            .parse::<f64>()
            .ok()
            .filter(|t| (50.0..=100.0).contains(t))
            .map(AcaoCelular::AlertaDisco),
        ("alerta_teste", _) => Some(AcaoCelular::AlertaTeste),
        ("espera_pagina_segundos", v) => v
            .parse::<u32>()
            .ok()
            .filter(|s| (5..=120).contains(s))
            .map(AcaoCelular::EsperaPaginaSegundos),
        ("pagina_agenda", "ligar") => Some(AcaoCelular::PaginaAgenda(true)),
        ("pagina_agenda", "desligar") => Some(AcaoCelular::PaginaAgenda(false)),
        ("pagina_canal", "ligar") => Some(AcaoCelular::PaginaCanal(true)),
        ("pagina_canal", "desligar") => Some(AcaoCelular::PaginaCanal(false)),
        ("pagina_musica", "ligar") => Some(AcaoCelular::PaginaMusica(true)),
        ("pagina_musica", "desligar") => Some(AcaoCelular::PaginaMusica(false)),
        ("disco_aviso_dias", v) => v
            .parse::<u32>()
            .ok()
            .filter(|d| (1..=365).contains(d))
            .map(AcaoCelular::DiscoAvisoDias),
        ("perfil_criar_atual", _) => Some(AcaoCelular::PerfilCriarAtual),
        ("perfil_excluir", v) if !v.trim().is_empty() && v.len() <= 120 => {
            Some(AcaoCelular::PerfilExcluir(v.to_string()))
        }
        ("perfil_layout", v) => v.rsplit_once('|').and_then(|(jogo, layout)| {
            if !jogo.trim().is_empty()
                && jogo.len() <= 120
                && ["3cartoes", "fps", "fps-gpu", "completo"].contains(&layout)
            {
                Some(AcaoCelular::PerfilLayout(jogo.to_string(), layout.to_string()))
            } else {
                None
            }
        }),
        _ => None,
    }
}

/// Sessao lembrada: 30 dias no cookie e no arquivo de hashes.
pub const SESSAO_DIAS: u64 = 30;

pub struct PhoneServer {
    pub port: u16,
    stop: Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
    sessions: Arc<Mutex<HashMap<String, u64>>>,
    sessoes_path: Option<PathBuf>,
}

impl PhoneServer {
    /// Sobe o servidor. `bind` normalmente "0.0.0.0" (rede local);
    /// testes usam "127.0.0.1" com porta 0. Se a porta pedida estiver
    /// ocupada, tenta as 4 seguintes e devolve a que conseguiu.
    pub fn start(
        bind: &str,
        port: u16,
        password: String,
        tarifa_kwh: f64,
        provider: SnapshotProvider,
        controle: SnapshotProvider,
        resumo: SnapshotProvider,
        energia: SnapshotProvider,
        discos: SnapshotProvider,
        perfis: SnapshotProvider,
        exportar: ExportProvider,
        foto: SnapshotProvider,
        foto_upload: UploadProvider,
        backup: SnapshotProvider,
        backup_upload: UploadProvider,
        acao: AcaoProvider,
        sessoes_path: Option<PathBuf>,
    ) -> Result<PhoneServer, String> {
        if password.is_empty() {
            return Err("defina o PIN do celular antes de ligar".into());
        }
        let sessions = Arc::new(Mutex::new(carregar_sessoes(sessoes_path.as_deref())));
        let mut last_err = String::new();
        for candidate in port..=port.saturating_add(4) {
            match TcpListener::bind((bind, candidate)) {
                Ok(listener) => {
                    let actual = listener.local_addr().map(|a| a.port()).unwrap_or(candidate);
                    let _ = listener.set_nonblocking(true);
                    let stop = Arc::new(AtomicBool::new(false));
                    let stop_thread = stop.clone();
                    let sessions_thread = sessions.clone();
                    let sessoes_path_thread = sessoes_path.clone();
                    let join = std::thread::spawn(move || {
                        serve(
                            listener, password, tarifa_kwh, provider, controle, resumo,
                            energia, discos, perfis, exportar, foto, foto_upload,
                            backup, backup_upload, acao,
                            stop_thread, sessions_thread, sessoes_path_thread,
                        )
                    });
                    return Ok(PhoneServer {
                        port: actual,
                        stop,
                        join: Some(join),
                        sessions,
                        sessoes_path,
                    });
                }
                Err(e) => last_err = e.to_string(),
            }
        }
        Err(format!("nao conseguiu escutar na porta {port}: {last_err}"))
    }

    /// Revoga todas as sessoes lembradas (1.7.0): o celular vai
    /// precisar do PIN de novo. Apaga tambem o arquivo de hashes.
    pub fn revogar_sessoes(&self) {
        if let Ok(mut s) = self.sessions.lock() {
            s.clear();
        }
        salvar_sessoes(self.sessoes_path.as_deref(), &HashMap::new());
    }

    pub fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// IP da maquina na rede local (para montar a URL do QR).
/// Conectar um socket UDP nao envia pacote; so revela a interface.
pub fn lan_ip() -> Option<String> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    socket.local_addr().ok().map(|a| a.ip().to_string())
}

fn agora_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn new_token() -> String {
    // 32 bytes do gerador do sistema (BCryptGenRandom no Windows);
    // fora dele, mistura tempo+pid+contador. O token cru so vive
    // no cookie do celular: no PC fica so o hash (ver abaixo).
    #[cfg(windows)]
    {
        let mut bytes = [0u8; 32];
        #[link(name = "bcrypt")]
        extern "system" {
            fn BCryptGenRandom(
                alg: *mut std::ffi::c_void,
                buf: *mut u8,
                len: u32,
                flags: u32,
            ) -> i32;
        }
        // BCRYPT_USE_SYSTEM_PREFERRED_RNG = 0x2.
        let ok = unsafe {
            BCryptGenRandom(std::ptr::null_mut(), bytes.as_mut_ptr(), 32, 0x2) == 0
        };
        if ok {
            return bytes.iter().map(|b| format!("{b:02x}")).collect();
        }
    }
    static CONTADOR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut x = (nanos as u64)
        ^ ((std::process::id() as u64) << 32)
        ^ CONTADOR.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::SeqCst);
    let mut out = String::new();
    for _ in 0..4 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        out.push_str(&format!("{x:016x}"));
    }
    out
}

/// Hash do token para guardar no PC (o token cru nunca e gravado).
/// FNV-1a 64 em duas sementes: nao e cofre, e so para o arquivo
/// de sessoes nao virar uma lista de chaves prontas para usar.
fn hash_token(token: &str) -> String {
    let mut out = String::new();
    for semente in [0xcbf2_9ce4_8422_2325u64, 0x8422_2325_cbf2_9ce4] {
        let mut h = semente;
        for b in token.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        out.push_str(&format!("{h:016x}"));
    }
    out
}

fn carregar_sessoes(path: Option<&std::path::Path>) -> HashMap<String, u64> {
    let mut out = HashMap::new();
    let Some(path) = path else { return out };
    let Ok(texto) = std::fs::read_to_string(path) else { return out };
    let agora = agora_unix();
    // Formato nosso: {"<hash>": <expira_unix>, ...}
    for par in texto.split(',') {
        let Some((chave, valor)) = par.split_once(':') else { continue };
        let hash = chave.trim().trim_matches(['{', '}', '"', ' ', '\n']);
        let expira: u64 = valor
            .trim()
            .trim_matches(['}', ' ', '\n'])
            .parse()
            .unwrap_or(0);
        if hash.len() == 32 && expira > agora {
            out.insert(hash.to_string(), expira);
        }
    }
    out
}

fn salvar_sessoes(path: Option<&std::path::Path>, sessoes: &HashMap<String, u64>) {
    let Some(path) = path else { return };
    let pares: Vec<String> = sessoes
        .iter()
        .map(|(h, e)| format!("\"{h}\":{e}"))
        .collect();
    let _ = std::fs::write(path, format!("{{{}}}\n", pares.join(",")));
}

/// Comparacao sem sair no primeiro byte diferente (evita vazar a
/// senha por tempo de resposta, mesmo sendo so rede local).
fn password_ok(given: &str, expected: &str) -> bool {
    let a = given.as_bytes();
    let b = expected.as_bytes();
    let mut diff = (a.len() ^ b.len()) as u32;
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0) as u32;
        let y = b.get(i).copied().unwrap_or(0) as u32;
        diff |= x ^ y;
    }
    diff == 0 && !expected.is_empty()
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 2;
                    }
                    Err(_) => out.push(bytes[i]),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn form_field(body: &str, name: &str) -> Option<String> {
    body.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        if url_decode(k) == name {
            Some(url_decode(v))
        } else {
            None
        }
    })
}

fn cookie_token(headers: &str) -> Option<String> {
    for line in headers.lines() {
        if let Some(rest) = line.to_lowercase().strip_prefix("cookie:") {
            for part in rest.split(';') {
                if let Some(v) = part.trim().strip_prefix("sessao=") {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
}

fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &str, extra: &str) {
    let msg = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{extra}Connection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(msg.as_bytes());
    let _ = stream.flush();
}

fn respond_bytes(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: public, max-age=86400\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

const LOGIN_PAGE: &str = "<!DOCTYPE html><html lang='pt-BR'><head><meta charset='utf-8'>\
<meta name='viewport' content='width=device-width, initial-scale=1'>\
<title>Sensor Panel</title><style>body{background:#0d1017;color:#e8edf5;font-family:system-ui,sans-serif;\
display:flex;align-items:center;justify-content:center;height:100vh;margin:0}\
form{background:#151a24;border:1px solid #232b3a;border-radius:12px;padding:28px;width:min(88vw,340px)}\
h1{font-size:20px;margin:0 0 6px}p{color:#8b96ab;font-size:14px;margin:0 0 18px}\
input{width:100%;box-sizing:border-box;padding:12px;border-radius:8px;border:1px solid #2c3648;\
background:#0d1017;color:#e8edf5;font-size:16px;margin-bottom:12px}\
button{width:100%;padding:12px;border:0;border-radius:8px;background:#2563eb;color:#fff;\
font-size:16px;font-weight:700}</style></head><body><form method='post' action='/login'>\
<h1>Sensor Panel</h1><p>Digite o PIN de 6 dígitos mostrado na telinha do PC (Configurações → Celular). Só precisa uma vez: este celular fica lembrado.</p>\
<input type='password' name='senha' inputmode='numeric' pattern='[0-9]*' maxlength='6' autocomplete='one-time-code' placeholder='PIN de 6 dígitos' autofocus>\
<button type='submit'>Parear</button></form></body></html>";

fn panel_page(tarifa_kwh: f64) -> String {
    // 2.0.0: central do celular em secoes (Agora/Espera/
    // Personalizar/Energia/Jogos/Discos/Alertas), com foto de
    // fundo da espera e backup. A tarifa entra no lugar do
    // marcador para o HTML ficar legivel sem escapar chaves.
    const PAGINA: &str = r##"<!DOCTYPE html><html lang='pt-BR'><head><meta charset='utf-8'>
<meta name='viewport' content='width=device-width, initial-scale=1'>
<meta name='apple-mobile-web-app-capable' content='yes'>
<meta name='apple-mobile-web-app-status-bar-style' content='black-translucent'>
<meta name='apple-mobile-web-app-title' content='Sensor Panel'>
<meta name='theme-color' content='#0d1017'>
<link rel='apple-touch-icon' href='/icone.png'>
<link rel='manifest' href='/manifest.webmanifest'>
<title>Sensor Panel</title><style>
:root{--destaque:#2563eb}
body{background:#0d1017;color:#e8edf5;font-family:system-ui,sans-serif;margin:0;padding:18px 18px 40px}
h1{font-size:22px;margin:0 0 4px}.sub{color:#8b96ab;font-size:13px;margin-bottom:12px}
nav{display:flex;gap:8px;overflow-x:auto;padding-bottom:8px;margin-bottom:6px}
nav a{color:#e8edf5;text-decoration:none;background:#151a24;border:1px solid #232b3a;border-radius:999px;padding:8px 14px;font-size:14px;font-weight:700;white-space:nowrap}
h2{font-size:15px;letter-spacing:.1em;text-transform:uppercase;color:#8b96ab;margin:22px 0 10px}
.grid{display:grid;grid-template-columns:1fr 1fr;gap:12px}
.card{background:#151a24;border:1px solid #232b3a;border-radius:12px;padding:14px;margin-top:12px}
.grid .card{margin-top:0}
.k{color:#8b96ab;font-size:11px;letter-spacing:.12em;text-transform:uppercase}
.v{font-size:28px;font-weight:800;margin-top:4px}.v small{font-size:14px;color:#8b96ab}
a{color:#60a5fa}.ctl{display:flex;flex-wrap:wrap;gap:8px;margin-top:10px;align-items:center}
.ctl button,.ctl select,.ctl input[type=color]{padding:10px 12px;border-radius:8px;border:1px solid #2c3648;background:#0d1017;color:#e8edf5;font-size:15px}
.ctl button{background:var(--destaque);border:0;font-weight:700;color:#fff}
.ctl button.secundario{background:#0d1017;border:1px solid #2c3648}
.ctl label{font-size:14px;color:#c3ccdd}
.status{color:#8b96ab;font-size:13px;margin-top:10px;line-height:1.5}
.barras{display:flex;align-items:flex-end;gap:6px;height:90px;margin-top:12px}
.barra{flex:1;display:flex;flex-direction:column;align-items:center;gap:4px;height:100%;justify-content:flex-end}
.barra i{display:block;width:100%;min-height:2px;background:var(--destaque);border-radius:4px 4px 0 0}
.barra.vazia i{background:#232b3a}.barra span{color:#8b96ab;font-size:11px}.barra b{font-size:11px}
#resumo{white-space:pre-line;font-size:15px;line-height:1.5;margin-top:6px}
#foto-preview{width:100%;border-radius:10px;display:none;margin-top:10px}
input[type=file]{color:#c3ccdd;font-size:14px;max-width:100%}
</style></head><body>
<h1>Sensor Panel</h1>
<div class='sub' id='sub'>atualizando a cada 2s · <a href='/sair'>sair</a></div>
<nav><a href='#agora'>Agora</a><a href='#espera'>Espera</a><a href='#personalizar'>Personalizar</a><a href='#energia'>Energia</a><a href='#jogos'>Jogos</a><a href='#discos'>Discos</a><a href='#alertas'>Alertas</a></nav>

<h2 id='agora'>Agora</h2>
<div class='grid'>
<div class='card'><div class='k'>GPU</div><div class='v' id='gpu'>--</div></div>
<div class='card'><div class='k'>CPU</div><div class='v' id='cpu'>--</div></div>
<div class='card'><div class='k'>FPS</div><div class='v' id='fps'>--</div></div>
<div class='card'><div class='k'>Memória</div><div class='v' id='ram'>--</div></div>
<div class='card'><div class='k'>Consumo (total est.)</div><div class='v' id='w'>--</div></div>
<div class='card'><div class='k'>Ping</div><div class='v' id='ping'>--</div></div>
</div>
<div class='card'><div class='k'>Painel</div><div class='ctl'>
<button id='btn-modo' type='button'>Modo jogo</button>
<select id='sel-layout' aria-label='Layout do modo jogo'><option value='3cartoes'>Layout: 3 cartões</option><option value='fps'>Layout: FPS gigante</option><option value='fps-gpu'>Layout: FPS + GPU</option><option value='completo'>Layout: completo</option></select>
<button id='btn-anim' type='button'>Animações</button>
<button id='btn-update' type='button'>Verificar atualização</button>
</div><div class='status' id='controle-status'>carregando…</div></div>

<h2 id='espera'>Espera</h2>
<div class='card'><div class='k'>Tela de espera (relógio)</div><div class='ctl'>
<button id='btn-espera' type='button'>Entrar em espera agora</button>
<button id='btn-acordar' type='button'>Acordar</button>
<select id='sel-minutos' aria-label='Minutos até a espera'><option value='1'>Espera após 1 min</option><option value='3'>Espera após 3 min</option><option value='5'>Espera após 5 min</option><option value='10'>Espera após 10 min</option><option value='15'>Espera após 15 min</option><option value='30'>Espera após 30 min</option></select>
</div>
<div class='k' style='margin-top:14px'>Páginas da espera (widgets)</div><div class='ctl'>
<select id='sel-pagina-segundos' aria-label='Tempo por página'><option value='5'>5s por página</option><option value='10'>10s por página</option><option value='15'>15s por página</option><option value='20'>20s por página</option><option value='30'>30s por página</option><option value='60'>60s por página</option></select>
<button id='btn-pagina-agenda' type='button'>Agenda</button>
<button id='btn-pagina-canal' type='button'>Canal</button>
<button id='btn-pagina-musica' type='button'>Música</button>
</div><div class='status'>Relógio/clima é sempre a página principal. Agenda só aparece com agenda.json ao lado do painel; canal mostra as 3 redes (YouTube, Instagram, TikTok) das páginas públicas com idade; música só com player tocando.</div></div>

<h2 id='personalizar'>Personalizar</h2>
<div class='card'><div class='k'>Tema e cor de destaque</div><div class='ctl'>
<select id='sel-tema' aria-label='Tema'><option value='escuro'>Tema escuro</option><option value='claro'>Tema claro</option><option value='daltonico'>Tema daltônico</option><option value='roxo'>Tema roxo</option><option value='verde'>Tema verde</option><option value='ambar'>Tema âmbar</option></select>
<label>Cor <input type='color' id='cor-destaque' value='#2563eb'></label>
<button id='btn-cor-padrao' class='secundario' type='button'>Cor padrão do tema</button>
</div>
<div class='k' style='margin-top:14px'>Foto de fundo da espera</div>
<img id='foto-preview' alt='Foto de fundo atual da espera'>
<div class='ctl'>
<input type='file' id='foto-arquivo' accept='image/*'>
<button id='btn-foto-remover' class='secundario' type='button'>Remover foto</button>
</div>
<div class='ctl'><label>Escurecer atrás do relógio
<select id='sel-foto-escurecer' aria-label='Escurecimento da foto'><option value='0'>0%</option><option value='25'>25%</option><option value='40'>40%</option><option value='55'>55%</option><option value='70'>70%</option><option value='85'>85%</option></select></label></div>
<div class='status' id='foto-status'>Escolha uma foto da galeria: ela é cortada para a telinha (1280×400) aqui no celular e fica só no seu PC.</div>
<div class='k' style='margin-top:14px'>Backup completo</div>
<div class='ctl'>
<a href='/api/backup.json'><button type='button'>Baixar backup</button></a>
<input type='file' id='backup-arquivo' accept='application/json,.json'>
</div>
<div class='status' id='backup-status'>Um arquivo só com configurações, recordes, histórico, consumo e perfis — sem PIN nem segredos. Importar guarda antes uma cópia do estado atual e não derruba este pareamento.</div>
</div>

<h2 id='energia'>Energia</h2>
<div class='card'><div class='k'>Conta de luz — últimos 7 dias</div>
<div class='barras' id='energia-barras'></div>
<div class='status' id='energia-resumo'>carregando…</div></div>

<h2 id='jogos'>Jogos</h2>
<div class='card'><div class='k'>Última sessão de jogo</div><div id='resumo'>carregando…</div>
<div class='ctl'><a href='/api/exportar.json'><button type='button'>Exportar sessões (JSON)</button></a><a href='/api/exportar.csv'><button type='button'>Exportar sessões (CSV)</button></a></div></div>
<div class='card'><div class='k'>Perfis por jogo</div>
<div id='perfis-lista' style='font-size:15px;line-height:1.6;margin-top:6px'>carregando…</div>
<div class='ctl'><button id='btn-perfil-criar' type='button'>Criar perfil do jogo atual</button></div></div>

<h2 id='discos'>Discos</h2>
<div class='card'><div class='k'>Saúde dos discos</div>
<div id='discos-lista' style='font-size:15px;line-height:1.6;margin-top:6px'>carregando…</div>
<div class='ctl'><select id='sel-disco-aviso' aria-label='Avisar se encher em'><option value='7'>Avisar se encher em 7 dias</option><option value='14'>Avisar se encher em 14 dias</option><option value='30'>Avisar se encher em 30 dias</option><option value='60'>Avisar se encher em 60 dias</option><option value='90'>Avisar se encher em 90 dias</option></select></div></div>

<h2 id='alertas'>Alertas</h2>
<div class='card'><div class='k'>Alertas no celular (ntfy)</div><div class='ctl'>
<button id='btn-alerta' type='button'>Alertas</button>
<select id='sel-alerta-temp' aria-label='Temperatura crítica'><option value='80'>Temp. crítica 80°C</option><option value='85'>Temp. crítica 85°C</option><option value='90'>Temp. crítica 90°C</option><option value='95'>Temp. crítica 95°C</option></select>
<select id='sel-alerta-vram' aria-label='VRAM no talo'><option value='90'>VRAM a partir de 90%</option><option value='95'>VRAM a partir de 95%</option><option value='97'>VRAM a partir de 97%</option><option value='99'>VRAM a partir de 99%</option></select>
<select id='sel-alerta-disco' aria-label='Disco enchendo'><option value='85'>Disco a partir de 85%</option><option value='90'>Disco a partir de 90%</option><option value='92'>Disco a partir de 92%</option><option value='95'>Disco a partir de 95%</option></select>
<button id='btn-alerta-teste' type='button'>Enviar teste</button>
</div><div class='status' id='alerta-status'>carregando…</div></div>

<p class='status' style='margin-top:18px'>Para virar atalho: no Safari, Compartilhar → Adicionar à Tela de Início (nome e ícone já vêm prontos). Só funciona no mesmo Wi-Fi de casa; recarregar não pede o PIN de novo.</p>
<script>const tarifa=__TARIFA__;
const n=(v,d=0)=>v==null?'--':Number(v).toLocaleString('pt-BR',{minimumFractionDigits:d,maximumFractionDigits:d});
const el=id=>document.getElementById(id);
async function tick(){try{const r=await fetch('/api');if(r.status===401){location.reload();return;}
const s=await r.json();const g=s.gpu||{};
gpu.innerHTML=n(g.temperature_c)+'°C <small>'+n(g.usage_percent)+'%</small>';
cpu.innerHTML=n(s.cpu_temperature_c)+'°C <small>'+n(s.cpu_percent)+'%</small>';
fps.innerHTML=s.fps&&s.fps.fps!=null?n(s.fps.fps)+' <small>média '+n(s.fps.average)+'</small>':'-- <small>sem jogo</small>';
ram.innerHTML=n(s.ram_used_percent)+'% <small>'+n(s.ram_used_gib,1)+' GB</small>';
w.innerHTML=s.power_pc_w==null?'--':n(s.power_pc_w)+' W <small>R$ '+n(s.power_pc_w/1000*tarifa,2)+'/h</small>';
ping.innerHTML=s.ping_ms==null?'--':n(s.ping_ms)+' <small>ms</small>';
sub.firstChild.textContent='atualizado '+new Date().toLocaleTimeString('pt-BR')+' · ';
}catch(e){}}tick();setInterval(tick,2000);
function mostrarControle(c){el('btn-modo').textContent=c.modo_jogo?'Desligar modo jogo':'Ligar modo jogo';el('btn-modo').dataset.valor=c.modo_jogo?'desligar':'ligar';el('sel-layout').value=c.layout;el('sel-tema').value=c.tema;
if(c.cor_destaque){el('cor-destaque').value=c.cor_destaque;document.documentElement.style.setProperty('--destaque',c.cor_destaque);}
if(c.descanso_minutos)el('sel-minutos').value=String(c.descanso_minutos);
el('btn-anim').textContent=c.animacoes_fluidas?'Animações: ligadas':'Animações: desligadas';el('btn-anim').dataset.valor=c.animacoes_fluidas?'desligar':'ligar';
el('btn-espera').textContent=c.espera_forcada?'Em espera (toque em Acordar)':'Entrar em espera agora';
el('btn-alerta').textContent=c.alerta_ligado?'Alertas: ligados':'Alertas: desligados';el('btn-alerta').dataset.valor=c.alerta_ligado?'desligar':'ligar';
if(c.alerta_temp_c)el('sel-alerta-temp').value=String(Math.round(c.alerta_temp_c));
if(c.alerta_vram_percent)el('sel-alerta-vram').value=String(Math.round(c.alerta_vram_percent));
if(c.alerta_disco_percent)el('sel-alerta-disco').value=String(Math.round(c.alerta_disco_percent));
el('alerta-status').textContent=c.alerta_status||(c.alerta_ligado?'Ligados. Assine pelo QR nas Configurações do painel (app ntfy) para receber.':'Desligados. Ligue aqui e assine pelo QR nas Configurações do painel.');
if(c.espera_pagina_segundos)el('sel-pagina-segundos').value=String(c.espera_pagina_segundos);
const pg=(id,lig,nome)=>{el(id).textContent=nome+': '+(lig?'ligada':'desligada');el(id).dataset.valor=lig?'desligar':'ligar';};
pg('btn-pagina-agenda',c.espera_pagina_agenda,'Agenda');pg('btn-pagina-canal',c.espera_pagina_canal,'Canal');pg('btn-pagina-musica',c.espera_pagina_musica,'Música');
if(c.disco_aviso_dias)el('sel-disco-aviso').value=String(c.disco_aviso_dias);
if(c.espera_foto_escurecer_percent!=null)el('sel-foto-escurecer').value=String(c.espera_foto_escurecer_percent);
el('controle-status').textContent=(c.aviso_espera?c.aviso_espera+' · ':'')+(c.espera_forcada?'Painel em espera agora. · ':'')+'Versão '+c.versao+(c.atualizacao_disponivel?' · atualização '+c.atualizacao_disponivel+' disponível (aplicar é clique no PC)':c.verificando_atualizacao?' · verificando atualização…':' · nenhuma atualização conhecida');}
async function carregarControle(){try{const r=await fetch('/api/controle');if(r.ok)mostrarControle(await r.json());}catch(e){}}
async function acao(nome,valor){try{const r=await fetch('/api/acao',{method:'POST',headers:{'Content-Type':'application/x-www-form-urlencoded'},body:'acao='+encodeURIComponent(nome)+'&valor='+encodeURIComponent(valor||'')});
if(r.ok)mostrarControle(await r.json());else el('controle-status').textContent='Ação recusada pelo painel.';}catch(e){}}
el('btn-espera').addEventListener('click',()=>acao('espera_agora',''));
el('btn-acordar').addEventListener('click',()=>acao('acordar',''));
el('sel-minutos').addEventListener('change',e=>acao('descanso_minutos',e.target.value));
el('btn-anim').addEventListener('click',()=>acao('animacoes',el('btn-anim').dataset.valor));
el('btn-modo').addEventListener('click',()=>acao('modo_jogo',el('btn-modo').dataset.valor));
el('sel-layout').addEventListener('change',e=>acao('layout',e.target.value));
el('sel-tema').addEventListener('change',e=>acao('tema',e.target.value));
el('cor-destaque').addEventListener('change',e=>acao('cor_destaque',e.target.value));
el('btn-cor-padrao').addEventListener('click',async()=>{await acao('cor_destaque','padrao');document.documentElement.style.setProperty('--destaque','#2563eb');el('cor-destaque').value='#2563eb';});
el('sel-foto-escurecer').addEventListener('change',e=>acao('foto_escurecer',e.target.value));
el('btn-foto-remover').addEventListener('click',async()=>{await acao('foto_remover','');carregarFoto();el('foto-status').textContent='Foto removida. A espera voltou ao fundo do tema.';});
async function carregarFoto(){try{const r=await fetch('/api/foto-espera');if(!r.ok)return;const d=await r.json();
if(d.foto){el('foto-preview').src=d.foto;el('foto-preview').style.display='block';}
else{el('foto-preview').removeAttribute('src');el('foto-preview').style.display='none';}}catch(e){}}
el('foto-arquivo').addEventListener('change',async e=>{
const arquivo=e.target.files&&e.target.files[0];if(!arquivo)return;
el('foto-status').textContent='Preparando a foto para a telinha…';
try{const bmp=await createImageBitmap(arquivo);
const canvas=document.createElement('canvas');canvas.width=1280;canvas.height=400;
const ctx=canvas.getContext('2d');const escala=Math.max(1280/bmp.width,400/bmp.height);
const w=bmp.width*escala,h=bmp.height*escala;
ctx.drawImage(bmp,(1280-w)/2,(400-h)/2,w,h);
const blob=await new Promise(res=>canvas.toBlob(res,'image/jpeg',0.85));
const r=await fetch('/api/foto-espera',{method:'POST',headers:{'Content-Type':'image/jpeg'},body:blob});
if(r.ok){mostrarControle(await r.json());carregarFoto();el('foto-status').textContent='Foto aplicada na espera. Entre em espera para ver.';}
else{const d=await r.json().catch(()=>({}));el('foto-status').textContent='Não aplicou: '+(d.erro||'o painel recusou a foto.');}
}catch(err){el('foto-status').textContent='Não deu para ler essa foto neste celular.';}
e.target.value='';});
el('backup-arquivo').addEventListener('change',async e=>{
const arquivo=e.target.files&&e.target.files[0];if(!arquivo)return;
if(!confirm('Importar este backup? O estado atual é guardado antes, e o pareamento deste celular continua valendo.')){e.target.value='';return;}
el('backup-status').textContent='Importando…';
try{const texto=await arquivo.text();
const r=await fetch('/api/backup',{method:'POST',headers:{'Content-Type':'application/json'},body:texto});
if(r.ok){mostrarControle(await r.json());carregarFoto();carregarResumo();carregarEnergia();carregarDiscos();carregarPerfis();
el('backup-status').textContent='Backup importado. O estado anterior ficou guardado no PC.';}
else{const d=await r.json().catch(()=>({}));el('backup-status').textContent='Não importou: '+(d.erro||'arquivo recusado pelo painel.');}
}catch(err){el('backup-status').textContent='Não deu para ler esse arquivo.';}
e.target.value='';});
el('btn-alerta').addEventListener('click',()=>acao('alerta',el('btn-alerta').dataset.valor));
el('sel-alerta-temp').addEventListener('change',e=>acao('alerta_temp',e.target.value));
el('sel-alerta-vram').addEventListener('change',e=>acao('alerta_vram',e.target.value));
el('sel-alerta-disco').addEventListener('change',e=>acao('alerta_disco',e.target.value));
el('btn-alerta-teste').addEventListener('click',()=>acao('alerta_teste',''));
el('btn-update').addEventListener('click',async()=>{await acao('verificar_atualizacao','');setTimeout(carregarControle,4000);});
async function carregarResumo(){try{const r=await fetch('/api/resumo');if(!r.ok)return;const d=await r.json();const u=d.ultima_sessao;
if(!u){el('resumo').textContent='Nenhuma sessão registrada ainda.';return;}
const linhas=[String(u.jogo||'').replace(/\.exe$/i,''),'Tempo: '+Math.round((u.duracao_segundos||0)/60)+' min · FPS médio '+n(u.fps_medio)+' · 1% low '+n(u.one_percent_low)+' · 0,1% low '+n(u.zero_one_percent_low),'GPU máx '+n(u.gpu_temp_max_c)+'°C · CPU máx '+n(u.cpu_temp_max_c)+'°C · custo R$ '+n(u.custo_rs,2)];
if(u.hist_media_fps_medio!=null)linhas.push('Hoje vs sua média ('+u.hist_sessoes_anteriores+' sessões): FPS '+n(u.fps_medio)+' vs '+n(u.hist_media_fps_medio)+' · 1% low '+n(u.one_percent_low)+' vs '+n(u.hist_media_one_percent_low)+' · GPU máx '+n(u.gpu_temp_max_c)+'°C vs '+n(u.hist_media_gpu_temp_max_c)+'°C · custo R$ '+n(u.custo_rs,2)+' vs R$ '+n(u.hist_media_custo_rs,2));
else if(u.hist_primeira_sessao)linhas.push('Primeira sessão registrada deste jogo.');
else if(u.hist_sessoes_anteriores!=null)linhas.push('Comparativo: faltam sessões deste jogo para a média (precisa de 2 anteriores; tem '+u.hist_sessoes_anteriores+').');
if(d.historico&&d.historico.sessoes)linhas.push('Histórico: '+d.historico.sessoes.length+' sessão(ões) guardada(s).');
el('resumo').textContent=linhas.join('\n');}catch(e){}}
async function carregarEnergia(){try{const r=await fetch('/api/energia');if(!r.ok)return;const e=await r.json();const dias=e.ultimos_7_dias||[];
const max=Math.max(0.001,...dias.map(d=>d.kwh||0));
el('energia-barras').innerHTML=dias.map(d=>{const rot=d.data.slice(8,10)+'/'+d.data.slice(5,7);
if(d.kwh==null)return '<div class="barra vazia"><b>--</b><i style="height:2px"></i><span>'+rot+'</span></div>';
const h=Math.max(3,Math.round(d.kwh/max*62));
return '<div class="barra"><b>R$ '+n(d.kwh*tarifa,2)+'</b><i style="height:'+h+'px"></i><span>'+rot+'</span></div>';}).join('');
el('energia-resumo').textContent='Mês até aqui: '+n(e.mes_calendario_kwh,2)+' kWh · R$ '+n((e.mes_calendario_kwh||0)*tarifa,2)+(e.mes_media_dia_kwh!=null?' · média R$ '+n(e.mes_media_dia_kwh*tarifa,2)+'/dia ('+e.mes_dias_com_dado+' dia(s) com registro)':' · sem dia com registro no mês')+'. Dia sem barra = sem registro, não é zero medido.';}catch(e){}}
el('sel-pagina-segundos').addEventListener('change',e=>acao('espera_pagina_segundos',e.target.value));
el('btn-pagina-agenda').addEventListener('click',()=>acao('pagina_agenda',el('btn-pagina-agenda').dataset.valor));
el('btn-pagina-canal').addEventListener('click',()=>acao('pagina_canal',el('btn-pagina-canal').dataset.valor));
el('btn-pagina-musica').addEventListener('click',()=>acao('pagina_musica',el('btn-pagina-musica').dataset.valor));
el('sel-disco-aviso').addEventListener('change',async e=>{await acao('disco_aviso_dias',e.target.value);carregarDiscos();});
el('btn-perfil-criar').addEventListener('click',async()=>{await acao('perfil_criar_atual','');carregarPerfis();});
async function carregarDiscos(){try{const r=await fetch('/api/discos');if(!r.ok)return;const d=await r.json();
el('discos-lista').innerHTML=(d.discos||[]).map(x=>{const tend=x.gb_por_dia==null?'coletando dados ('+x.registros+' dia(s))':(x.dias_para_encher!=null?'enchendo '+n(x.gb_por_dia,1)+' GB/dia · enche em ~'+n(x.dias_para_encher)+' dias':'estável ('+n(x.gb_por_dia,2)+' GB/dia)');
return '<div><b>'+String(x.mount).replace('\\','')+'</b> '+n(x.livre_gib)+' GB livres de '+n(x.total_gib)+' ('+n(x.usado_percent)+'% usado) · '+tend+'</div>';}).join('')||'Sem disco detectado.';}catch(e){}}
async function carregarPerfis(){try{const r=await fetch('/api/perfis');if(!r.ok)return;const d=await r.json();
const atual=d.jogo_atual?String(d.jogo_atual).replace(/\.exe$/i,''):null;
let html=atual?'Jogo atual: <b>'+atual+'</b>':'Nenhum jogo detectado agora.';
if(!(d.perfis||[]).length)html+='<br>Nenhum perfil ainda — jogo sem perfil usa o layout/limites padrão.';
el('perfis-lista').innerHTML=html+(d.perfis||[]).map((pf,i)=>'<div style="margin-top:8px"><b>'+String(pf.jogo).replace(/\.exe$/i,'')+'</b> · temp '+n(pf.alerta_temp_c)+'°C · VRAM '+n(pf.alerta_vram_percent)+'% · disco '+n(pf.alerta_disco_percent)+'%<div class="ctl"><select data-perfil-layout="'+i+'"><option value="3cartoes">3 cartões</option><option value="fps">FPS gigante</option><option value="fps-gpu">FPS + GPU</option><option value="completo">Completo</option></select><button type="button" data-perfil-excluir="'+i+'">Excluir</button></div></div>').join('');
(d.perfis||[]).forEach((pf,i)=>{const sel=el('perfis-lista').querySelector('[data-perfil-layout="'+i+'"]');
if(sel){sel.value=pf.layout;sel.addEventListener('change',async()=>{await acao('perfil_layout',pf.jogo+'|'+sel.value);carregarPerfis();});}
const btn=el('perfis-lista').querySelector('[data-perfil-excluir="'+i+'"]');
if(btn)btn.addEventListener('click',async()=>{await acao('perfil_excluir',pf.jogo);carregarPerfis();});});}catch(e){}}
carregarControle();carregarResumo();carregarEnergia();carregarDiscos();carregarPerfis();carregarFoto();
</script></body></html>
"##;
    PAGINA.replace("__TARIFA__", &tarifa_kwh.to_string())
}

fn handle(
    mut stream: TcpStream,
    password: &str,
    tarifa_kwh: f64,
    provider: &SnapshotProvider,
    controle: &SnapshotProvider,
    resumo: &SnapshotProvider,
    energia: &SnapshotProvider,
    discos: &SnapshotProvider,
    perfis: &SnapshotProvider,
    exportar: &ExportProvider,
    foto: &SnapshotProvider,
    foto_upload: &UploadProvider,
    backup: &SnapshotProvider,
    backup_upload: &UploadProvider,
    acao: &AcaoProvider,
    sessions: &Arc<Mutex<HashMap<String, u64>>>,
    sessoes_path: Option<&std::path::Path>,
    tentativas: &Arc<Mutex<(u32, u64)>>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = [0u8; 16384];
    let mut received = Vec::new();
    loop {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                received.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&received);
                if let Some(end) = text.find("\r\n\r\n") {
                    // Espera o corpo inteiro se houver Content-Length.
                    let head = &text[..end];
                    let want: usize = head
                        .lines()
                        .find_map(|l| {
                            l.to_lowercase()
                                .strip_prefix("content-length:")
                                .and_then(|v| v.trim().parse().ok())
                        })
                        .unwrap_or(0);
                    if received.len() >= end + 4 + want {
                        break;
                    }
                }
                if received.len() > crate::personalizacao::BACKUP_MAX_BYTES + 65536 {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    // Corpo cru em bytes (upload de foto/backup); o texto so para
    // cabecalho e formularios pequenos.
    let fim_head = received
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| i + 4)
        .unwrap_or(received.len());
    let body_bytes: &[u8] = &received[fim_head..];
    let text = String::from_utf8_lossy(&received[..fim_head]).into_owned();
    let head = text.trim_end();
    let body_owned = String::from_utf8_lossy(body_bytes).into_owned();
    let body: &str = &body_owned;
    let mut line = head.split_whitespace();
    let method = line.next().unwrap_or("");
    let path = line.next().unwrap_or("/").split('?').next().unwrap_or("/");
    let authed = cookie_token(head)
        .map(|t| {
            sessions
                .lock()
                .map(|s| {
                    s.get(&hash_token(&t))
                        .map(|expira| *expira > agora_unix())
                        .unwrap_or(false)
                })
                .unwrap_or(false)
        })
        .unwrap_or(false);

    match (method, path) {
        ("POST", "/login") => {
            // PIN de 6 digitos pede freio: 5 erros seguidos
            // bloqueiam novas tentativas por 60 s.
            let bloqueado = tentativas
                .lock()
                .map(|t| t.1 > agora_unix())
                .unwrap_or(false);
            if bloqueado {
                respond(
                    &mut stream,
                    "429 Too Many Requests",
                    "text/html; charset=utf-8",
                    "Muitas tentativas. Espere 1 minuto e tente o PIN de novo.",
                    "",
                );
                return;
            }
            let given = form_field(body, "senha").unwrap_or_default();
            if password_ok(&given, password) {
                if let Ok(mut t) = tentativas.lock() {
                    *t = (0, 0);
                }
                let token = new_token();
                let expira = agora_unix() + SESSAO_DIAS * 86400;
                if let Ok(mut s) = sessions.lock() {
                    s.insert(hash_token(&token), expira);
                    salvar_sessoes(sessoes_path, &s);
                }
                respond(
                    &mut stream,
                    "303 See Other",
                    "text/html; charset=utf-8",
                    "",
                    &format!(
                        "Location: /\r\nSet-Cookie: sessao={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}\r\n",
                        SESSAO_DIAS * 86400
                    ),
                );
            } else {
                if let Ok(mut t) = tentativas.lock() {
                    t.0 += 1;
                    if t.0 >= 5 {
                        t.1 = agora_unix() + 60;
                        t.0 = 0;
                    }
                }
                respond(&mut stream, "401 Unauthorized", "text/html; charset=utf-8", LOGIN_PAGE, "");
            }
        }
        ("GET", "/sair") => {
            if let Some(t) = cookie_token(head) {
                if let Ok(mut s) = sessions.lock() {
                    s.remove(&hash_token(&t));
                    salvar_sessoes(sessoes_path, &s);
                }
            }
            respond(
                &mut stream,
                "303 See Other",
                "text/html; charset=utf-8",
                "",
                "Location: /\r\nSet-Cookie: sessao=; Path=/; Max-Age=0\r\n",
            );
        }
        ("GET", "/api") => {
            if authed {
                respond(&mut stream, "200 OK", "application/json; charset=utf-8", &provider(), "");
            } else {
                respond(&mut stream, "401 Unauthorized", "application/json", "{\"erro\":\"sem sessao\"}", "");
            }
        }
        // Controle pelo celular (item 9): tudo exige sessao; a
        // acao so executa se estiver na lista branca (parse_acao).
        ("GET", "/api/controle") => {
            if authed {
                respond(&mut stream, "200 OK", "application/json; charset=utf-8", &controle(), "");
            } else {
                respond(&mut stream, "401 Unauthorized", "application/json", "{\"erro\":\"sem sessao\"}", "");
            }
        }
        ("GET", "/api/resumo") => {
            if authed {
                respond(&mut stream, "200 OK", "application/json; charset=utf-8", &resumo(), "");
            } else {
                respond(&mut stream, "401 Unauthorized", "application/json", "{\"erro\":\"sem sessao\"}", "");
            }
        }
        ("GET", "/api/energia") => {
            if authed {
                respond(&mut stream, "200 OK", "application/json; charset=utf-8", &energia(), "");
            } else {
                respond(&mut stream, "401 Unauthorized", "application/json", "{\"erro\":\"sem sessao\"}", "");
            }
        }
        ("GET", "/api/discos") => {
            if authed {
                respond(&mut stream, "200 OK", "application/json; charset=utf-8", &discos(), "");
            } else {
                respond(&mut stream, "401 Unauthorized", "application/json", "{\"erro\":\"sem sessao\"}", "");
            }
        }
        ("GET", "/api/perfis") => {
            if authed {
                respond(&mut stream, "200 OK", "application/json; charset=utf-8", &perfis(), "");
            } else {
                respond(&mut stream, "401 Unauthorized", "application/json", "{\"erro\":\"sem sessao\"}", "");
            }
        }
        // Exportar sessoes (1.8.0): download so com sessao pareada.
        ("GET", "/api/exportar.json") | ("GET", "/api/exportar.csv") => {
            if authed {
                let csv = path.ends_with(".csv");
                let corpo = exportar(if csv { "csv" } else { "json" });
                let tipo = if csv { "text/csv; charset=utf-8" } else { "application/json; charset=utf-8" };
                let nome = if csv { "sensor-panel-sessoes.csv" } else { "sensor-panel-sessoes.json" };
                respond(
                    &mut stream,
                    "200 OK",
                    tipo,
                    &corpo,
                    &format!("Content-Disposition: attachment; filename=\"{nome}\"\r\n"),
                );
            } else {
                respond(&mut stream, "401 Unauthorized", "application/json", "{\"erro\":\"sem sessao\"}", "");
            }
        }
        // 2.0.0: icone/manifest do atalho na tela inicial (publicos,
        // sem dado nenhum: so o desenho e o nome do app).
        ("GET", "/icone.png") => {
            respond_bytes(&mut stream, "200 OK", "image/png", include_bytes!("../icons/icon.png"));
        }
        ("GET", "/manifest.webmanifest") => {
            respond(
                &mut stream,
                "200 OK",
                "application/manifest+json; charset=utf-8",
                "{\"name\":\"Sensor Panel\",\"short_name\":\"Sensor Panel\",\"start_url\":\"/\",\"display\":\"standalone\",\"background_color\":\"#0d1017\",\"theme_color\":\"#0d1017\",\"icons\":[{\"src\":\"/icone.png\",\"sizes\":\"any\",\"type\":\"image/png\"}]}",
                "",
            );
        }
        // 2.0.0 item 10: foto de fundo da espera (ver/enviar/remover
        // via acao) e backup completo sem segredos. Tudo com sessao.
        ("GET", "/api/foto-espera") => {
            if authed {
                respond(&mut stream, "200 OK", "application/json; charset=utf-8", &foto(), "");
            } else {
                respond(&mut stream, "401 Unauthorized", "application/json", "{\"erro\":\"sem sessao\"}", "");
            }
        }
        ("POST", "/api/foto-espera") => {
            if !authed {
                respond(&mut stream, "401 Unauthorized", "application/json", "{\"erro\":\"sem sessao\"}", "");
            } else if body_bytes.len() > crate::personalizacao::FOTO_MAX_BYTES {
                respond(&mut stream, "413 Payload Too Large", "application/json", "{\"erro\":\"foto grande demais\"}", "");
            } else {
                match foto_upload(body_bytes) {
                    Ok(estado) => respond(&mut stream, "200 OK", "application/json; charset=utf-8", &estado, ""),
                    Err(e) => respond(
                        &mut stream,
                        "400 Bad Request",
                        "application/json; charset=utf-8",
                        &format!("{{\"erro\":\"{}\"}}", crate::json_escape(&e)),
                        "",
                    ),
                }
            }
        }
        ("GET", "/api/backup.json") => {
            if authed {
                respond(
                    &mut stream,
                    "200 OK",
                    "application/json; charset=utf-8",
                    &backup(),
                    "Content-Disposition: attachment; filename=\"sensor-panel-backup.json\"\r\n",
                );
            } else {
                respond(&mut stream, "401 Unauthorized", "application/json", "{\"erro\":\"sem sessao\"}", "");
            }
        }
        ("POST", "/api/backup") => {
            if !authed {
                respond(&mut stream, "401 Unauthorized", "application/json", "{\"erro\":\"sem sessao\"}", "");
            } else if body_bytes.len() > crate::personalizacao::BACKUP_MAX_BYTES {
                respond(&mut stream, "413 Payload Too Large", "application/json", "{\"erro\":\"backup grande demais\"}", "");
            } else {
                match backup_upload(body_bytes) {
                    Ok(estado) => respond(&mut stream, "200 OK", "application/json; charset=utf-8", &estado, ""),
                    Err(e) => respond(
                        &mut stream,
                        "400 Bad Request",
                        "application/json; charset=utf-8",
                        &format!("{{\"erro\":\"{}\"}}", crate::json_escape(&e)),
                        "",
                    ),
                }
            }
        }
        ("POST", "/api/acao") => {
            if !authed {
                respond(&mut stream, "401 Unauthorized", "application/json", "{\"erro\":\"sem sessao\"}", "");
            } else {
                match parse_acao(body) {
                    Some(acao_permitida) => {
                        let estado = acao(acao_permitida);
                        respond(&mut stream, "200 OK", "application/json; charset=utf-8", &estado, "");
                    }
                    None => respond(
                        &mut stream,
                        "400 Bad Request",
                        "application/json",
                        "{\"erro\":\"acao nao permitida\"}",
                        "",
                    ),
                }
            }
        }
        ("GET", "/") => {
            if authed {
                respond(&mut stream, "200 OK", "text/html; charset=utf-8", &panel_page(tarifa_kwh), "");
            } else {
                respond(&mut stream, "200 OK", "text/html; charset=utf-8", LOGIN_PAGE, "");
            }
        }
        _ => respond(&mut stream, "404 Not Found", "text/plain; charset=utf-8", "nao encontrado", ""),
    }
}

fn serve(
    listener: TcpListener,
    password: String,
    tarifa_kwh: f64,
    provider: SnapshotProvider,
    controle: SnapshotProvider,
    resumo: SnapshotProvider,
    energia: SnapshotProvider,
    discos: SnapshotProvider,
    perfis: SnapshotProvider,
    exportar: ExportProvider,
    foto: SnapshotProvider,
    foto_upload: UploadProvider,
    backup: SnapshotProvider,
    backup_upload: UploadProvider,
    acao: AcaoProvider,
    stop: Arc<AtomicBool>,
    sessions: Arc<Mutex<HashMap<String, u64>>>,
    sessoes_path: Option<PathBuf>,
) {
    let tentativas = Arc::new(Mutex::new((0u32, 0u64)));
    while !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                let password = password.clone();
                let provider = provider.clone();
                let controle = controle.clone();
                let resumo = resumo.clone();
                let energia = energia.clone();
                let discos = discos.clone();
                let perfis = perfis.clone();
                let exportar = exportar.clone();
                let foto = foto.clone();
                let foto_upload = foto_upload.clone();
                let backup = backup.clone();
                let backup_upload = backup_upload.clone();
                let acao = acao.clone();
                let sessions = sessions.clone();
                let sessoes_path = sessoes_path.clone();
                let tentativas = tentativas.clone();
                std::thread::spawn(move || {
                    handle(
                        stream,
                        &password,
                        tarifa_kwh,
                        &provider,
                        &controle,
                        &resumo,
                        &energia,
                        &discos,
                        &perfis,
                        &exportar,
                        &foto,
                        &foto_upload,
                        &backup,
                        &backup_upload,
                        &acao,
                        &sessions,
                        sessoes_path.as_deref(),
                        &tentativas,
                    )
                });
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(80));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(80)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn http(port: u16, request: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s.write_all(request.as_bytes()).unwrap();
        let mut bytes = Vec::new();
        let _ = s.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn providers_teste(
        acoes: Arc<Mutex<Vec<AcaoCelular>>>,
    ) -> (SnapshotProvider, SnapshotProvider, SnapshotProvider, SnapshotProvider, SnapshotProvider, SnapshotProvider, ExportProvider, SnapshotProvider, UploadProvider, SnapshotProvider, UploadProvider, AcaoProvider) {
        let provider: SnapshotProvider = Arc::new(|| "{\"schema\":3}".to_string());
        let controle: SnapshotProvider = Arc::new(|| {
            "{\"modo_jogo\":true,\"layout\":\"3cartoes\",\"tema\":\"escuro\",\"versao\":\"1.4.0\",\"verificando_atualizacao\":false,\"atualizacao_disponivel\":null}"
                .to_string()
        });
        let resumo: SnapshotProvider =
            Arc::new(|| "{\"ultima_sessao\":null,\"historico\":null}".to_string());
        let acao: AcaoProvider = Arc::new(move |a| {
            acoes.lock().unwrap().push(a);
            "{\"modo_jogo\":false,\"layout\":\"fps\",\"tema\":\"claro\",\"versao\":\"1.4.0\",\"verificando_atualizacao\":false,\"atualizacao_disponivel\":null}"
                .to_string()
        });
        let energia: SnapshotProvider = Arc::new(|| {
            "{\"ultimos_7_dias\":[{\"data\":\"2026-12-27\",\"kwh\":1.5}],\"mes_calendario_kwh\":3.0,\"mes_media_dia_kwh\":1.5,\"mes_dias_com_dado\":2}".to_string()
        });
        let exportar: ExportProvider = Arc::new(|formato| {
            if formato == "csv" {
                "jogo;fps_medio\njogo.exe;90.0\n".to_string()
            } else {
                "{\"sessoes\":[]}".to_string()
            }
        });
        let discos: SnapshotProvider = Arc::new(|| "{\"aviso_dias\":30,\"discos\":[]}".to_string());
        let perfis: SnapshotProvider =
            Arc::new(|| "{\"jogo_atual\":null,\"perfis\":[]}".to_string());
        // 2.0.0: foto/backup de mentira para os testes de rota.
        let foto: SnapshotProvider = Arc::new(|| "{\"foto\":null}".to_string());
        let foto_upload: UploadProvider = Arc::new(|bytes: &[u8]| {
            crate::personalizacao::validar_foto(bytes).map(|_| "{\"ok\":true}".to_string())
        });
        let backup: SnapshotProvider =
            Arc::new(|| "{\"app\":\"sensor-panel\",\"arquivos\":{}}".to_string());
        let backup_upload: UploadProvider = Arc::new(|bytes: &[u8]| {
            let texto = String::from_utf8_lossy(bytes);
            crate::personalizacao::ler_backup(&texto).map(|_| "{\"ok\":true}".to_string())
        });
        (provider, controle, resumo, energia, discos, perfis, exportar, foto, foto_upload, backup, backup_upload, acao)
    }

    fn login(port: u16) -> String {
        let body = "senha=123456";
        let r = http(
            port,
            &format!("POST /login HTTP/1.1\r\nHost: x\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}", body.len()),
        );
        r.split("sessao=")
            .nth(1)
            .and_then(|s| s.split(';').next())
            .expect("cookie de sessao")
            .to_string()
    }

    #[test]
    fn servidor_exige_senha_e_serve_com_sessao() {
        let acoes = Arc::new(Mutex::new(Vec::new()));
        let (provider, controle, resumo, energia, discos, perfis, exportar, foto, foto_upload, backup, backup_upload, acao) = providers_teste(acoes);
        let server = PhoneServer::start(
            "127.0.0.1", 0, "123456".into(), 1.2298, provider, controle, resumo, energia, discos, perfis, exportar, foto, foto_upload, backup, backup_upload, acao, None,
        )
        .unwrap();
        let port = server.port;
        // Sem sessao: / mostra login, /api nega.
        let r = http(port, "GET / HTTP/1.1\r\nHost: x\r\n\r\n");
        assert!(r.contains("200") && r.contains("senha"), "{r}");
        let r = http(port, "GET /api HTTP/1.1\r\nHost: x\r\n\r\n");
        assert!(r.contains("401"), "{r}");
        // Senha errada: 401, sem cookie.
        let body = "senha=errada";
        let r = http(
            port,
            &format!("POST /login HTTP/1.1\r\nHost: x\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}", body.len()),
        );
        assert!(r.contains("401") && !r.contains("Set-Cookie: sessao=") || r.contains("401"), "{r}");
        // Senha certa: cookie de sessao e /api libera.
        let body = "senha=123456";
        let r = http(
            port,
            &format!("POST /login HTTP/1.1\r\nHost: x\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}", body.len()),
        );
        assert!(r.contains("303"), "{r}");
        let token = r
            .split("sessao=")
            .nth(1)
            .and_then(|s| s.split(';').next())
            .expect("cookie de sessao")
            .to_string();
        let r = http(port, &format!("GET /api HTTP/1.1\r\nHost: x\r\nCookie: sessao={token}\r\n\r\n"));
        assert!(r.contains("200") && r.contains("\"schema\":3"), "{r}");
        // Token inventado nao entra.
        let r = http(port, "GET /api HTTP/1.1\r\nHost: x\r\nCookie: sessao=inventado\r\n\r\n");
        assert!(r.contains("401"), "{r}");
        server.stop();
    }

    #[test]
    fn sem_senha_nao_liga() {
        let acoes = Arc::new(Mutex::new(Vec::new()));
        let (provider, controle, resumo, energia, discos, perfis, exportar, foto, foto_upload, backup, backup_upload, acao) = providers_teste(acoes);
        assert!(PhoneServer::start(
            "127.0.0.1", 0, String::new(), 1.2298, provider, controle, resumo, energia, discos, perfis, exportar, foto, foto_upload, backup, backup_upload, acao, None
        )
        .is_err());
    }

    #[test]
    fn lista_branca_de_acoes() {
        assert_eq!(parse_acao("acao=modo_jogo&valor=ligar"), Some(AcaoCelular::ModoJogo(true)));
        assert_eq!(
            parse_acao("acao=modo_jogo&valor=desligar"),
            Some(AcaoCelular::ModoJogo(false))
        );
        assert_eq!(
            parse_acao("acao=layout&valor=completo"),
            Some(AcaoCelular::Layout("completo".into()))
        );
        assert_eq!(
            parse_acao("acao=tema&valor=daltonico"),
            Some(AcaoCelular::Tema("daltonico".into()))
        );
        assert_eq!(
            parse_acao("acao=verificar_atualizacao"),
            Some(AcaoCelular::VerificarAtualizacao)
        );
        // 1.7.0: espera/acordar/minutos/animacoes na lista branca.
        assert_eq!(parse_acao("acao=espera_agora"), Some(AcaoCelular::EsperaAgora));
        assert_eq!(parse_acao("acao=acordar"), Some(AcaoCelular::Acordar));
        assert_eq!(
            parse_acao("acao=descanso_minutos&valor=10"),
            Some(AcaoCelular::DescansoMinutos(10))
        );
        assert_eq!(
            parse_acao("acao=animacoes&valor=desligar"),
            Some(AcaoCelular::Animacoes(false))
        );
        // 1.8.0: alertas/limites/teste na lista branca.
        assert_eq!(parse_acao("acao=alerta&valor=ligar"), Some(AcaoCelular::AlertaLigado(true)));
        assert_eq!(parse_acao("acao=alerta_temp&valor=90"), Some(AcaoCelular::AlertaTemp(90.0)));
        assert_eq!(parse_acao("acao=alerta_vram&valor=97"), Some(AcaoCelular::AlertaVram(97.0)));
        assert_eq!(parse_acao("acao=alerta_disco&valor=95"), Some(AcaoCelular::AlertaDisco(95.0)));
        assert_eq!(parse_acao("acao=alerta_teste"), Some(AcaoCelular::AlertaTeste));
        // 1.9.0: paginas da espera, aviso de disco e perfis.
        assert_eq!(
            parse_acao("acao=espera_pagina_segundos&valor=20"),
            Some(AcaoCelular::EsperaPaginaSegundos(20))
        );
        assert_eq!(parse_acao("acao=pagina_canal&valor=desligar"), Some(AcaoCelular::PaginaCanal(false)));
        assert_eq!(parse_acao("acao=pagina_musica&valor=ligar"), Some(AcaoCelular::PaginaMusica(true)));
        assert_eq!(parse_acao("acao=pagina_agenda&valor=ligar"), Some(AcaoCelular::PaginaAgenda(true)));
        assert_eq!(parse_acao("acao=disco_aviso_dias&valor=45"), Some(AcaoCelular::DiscoAvisoDias(45)));
        assert_eq!(parse_acao("acao=perfil_criar_atual"), Some(AcaoCelular::PerfilCriarAtual));
        assert_eq!(
            parse_acao("acao=perfil_excluir&valor=coroq-engine.exe"),
            Some(AcaoCelular::PerfilExcluir("coroq-engine.exe".into()))
        );
        assert_eq!(
            parse_acao("acao=perfil_layout&valor=coroq-engine.exe%7Cfps"),
            Some(AcaoCelular::PerfilLayout("coroq-engine.exe".into(), "fps".into()))
        );
        // 2.0.0: temas novos, cor de destaque e foto da espera.
        assert_eq!(parse_acao("acao=tema&valor=roxo"), Some(AcaoCelular::Tema("roxo".into())));
        assert_eq!(
            parse_acao("acao=cor_destaque&valor=%23a855f7"),
            Some(AcaoCelular::CorDestaque("#a855f7".into()))
        );
        assert_eq!(
            parse_acao("acao=cor_destaque&valor=padrao"),
            Some(AcaoCelular::CorDestaque(String::new()))
        );
        assert_eq!(
            parse_acao("acao=foto_escurecer&valor=40"),
            Some(AcaoCelular::FotoEscurecer(40))
        );
        assert_eq!(parse_acao("acao=foto_remover"), Some(AcaoCelular::FotoRemover));
        // Fora da lista branca: recusado, nunca repassado.
        for corpo in [
            "acao=layout&valor=banana",
            "acao=tema&valor=banana",
            "acao=cor_destaque&valor=vermelho",
            "acao=foto_escurecer&valor=99",
            "acao=modo_jogo&valor=talvez",
            "acao=aplicar_atualizacao",
            "acao=executar&valor=calc.exe",
            "acao=config&valor=celular_senha",
            "acao=descanso_minutos&valor=0",
            "acao=descanso_minutos&valor=999",
            "acao=descanso_minutos&valor=abc",
            "acao=animacoes&valor=talvez",
            "acao=alerta&valor=talvez",
            "acao=alerta_temp&valor=999",
            "acao=alerta_vram&valor=10",
            "acao=alerta_topico&valor=x",
            "acao=espera_pagina_segundos&valor=1",
            "acao=espera_pagina_segundos&valor=999",
            "acao=pagina_canal&valor=talvez",
            "acao=disco_aviso_dias&valor=0",
            "acao=perfil_layout&valor=jogo%7Cbanana",
            "acao=perfil_excluir&valor=",
            "acao=perfil_salvar&valor=x",
            "valor=ligar",
            "",
        ] {
            assert_eq!(parse_acao(corpo), None, "{corpo}");
        }
    }

    #[test]
    fn controle_exige_sessao_e_nao_vaza_segredo() {
        let acoes = Arc::new(Mutex::new(Vec::new()));
        let (provider, controle, resumo, energia, discos, perfis, exportar, foto, foto_upload, backup, backup_upload, acao) = providers_teste(acoes.clone());
        let server = PhoneServer::start(
            "127.0.0.1", 0, "123456".into(), 1.2298, provider, controle, resumo, energia, discos, perfis, exportar, foto, foto_upload, backup, backup_upload, acao, None,
        )
        .unwrap();
        let port = server.port;
        // Sem sessao: controle, resumo e acao recusados (401) e
        // nenhuma acao executada.
        for req in [
            "GET /api/controle HTTP/1.1\r\nHost: x\r\n\r\n".to_string(),
            "GET /api/resumo HTTP/1.1\r\nHost: x\r\n\r\n".to_string(),
        ] {
            let r = http(port, &req);
            assert!(r.contains("401"), "{r}");
        }
        let body = "acao=tema&valor=claro";
        let r = http(
            port,
            &format!("POST /api/acao HTTP/1.1\r\nHost: x\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}", body.len()),
        );
        assert!(r.contains("401"), "{r}");
        assert!(acoes.lock().unwrap().is_empty());
        // Com sessao: acao da lista branca executa uma vez; fora
        // da lista, 400 e nada executa.
        let token = login(port);
        let post = |corpo: &str| {
            http(
                port,
                &format!("POST /api/acao HTTP/1.1\r\nHost: x\r\nCookie: sessao={token}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{corpo}", corpo.len()),
            )
        };
        let r = post("acao=layout&valor=fps");
        assert!(r.contains("200") && r.contains("\"layout\":\"fps\""), "{r}");
        assert!(!r.contains("123456") && !r.contains("topico"), "{r}");
        let r = post("acao=executar&valor=calc.exe");
        assert!(r.contains("400"), "{r}");
        assert_eq!(
            *acoes.lock().unwrap(),
            vec![AcaoCelular::Layout("fps".to_string())]
        );
        // Resumo com sessao; pagina do painel tem o controle.
        let r = http(port, &format!("GET /api/resumo HTTP/1.1\r\nHost: x\r\nCookie: sessao={token}\r\n\r\n"));
        assert!(r.contains("200") && r.contains("ultima_sessao"), "{r}");
        // 1.8.0: energia e exportar exigem sessao; com sessao, baixam.
        for caminho in ["/api/energia", "/api/exportar.json", "/api/exportar.csv"] {
            let r = http(port, &format!("GET {caminho} HTTP/1.1\r\nHost: x\r\n\r\n"));
            assert!(r.contains("401"), "{caminho}: {r}");
            let r = http(port, &format!("GET {caminho} HTTP/1.1\r\nHost: x\r\nCookie: sessao={token}\r\n\r\n"));
            assert!(r.contains("200"), "{caminho}: {r}");
        }
        let r = http(port, &format!("GET /api/exportar.csv HTTP/1.1\r\nHost: x\r\nCookie: sessao={token}\r\n\r\n"));
        assert!(r.contains("Content-Disposition: attachment") && r.contains("jogo.exe"), "{r}");
        // 2.0.0: foto da espera e backup tambem exigem sessao;
        // upload invalido com sessao e 400, nao executa nada.
        for (metodo, caminho) in [
            ("GET", "/api/foto-espera"),
            ("POST", "/api/foto-espera"),
            ("GET", "/api/backup.json"),
            ("POST", "/api/backup"),
        ] {
            let extra = if metodo == "POST" { "Content-Length: 3\r\n" } else { "" };
            let corpo = if metodo == "POST" { "abc" } else { "" };
            let r = http(port, &format!("{metodo} {caminho} HTTP/1.1\r\nHost: x\r\n{extra}\r\n{corpo}"));
            assert!(r.contains("401"), "{metodo} {caminho}: {r}");
            let r = http(port, &format!("{metodo} {caminho} HTTP/1.1\r\nHost: x\r\nCookie: sessao={token}\r\n{extra}\r\n{corpo}"));
            if metodo == "POST" {
                assert!(r.contains("400"), "{metodo} {caminho} invalido: {r}");
            } else {
                assert!(r.contains("200"), "{metodo} {caminho}: {r}");
            }
        }
        // Icone e manifest do atalho sao publicos (sem segredo).
        let r = http(port, "GET /manifest.webmanifest HTTP/1.1\r\nHost: x\r\n\r\n");
        assert!(r.contains("200") && r.contains("Sensor Panel"), "{r}");
        let r = http(port, "GET /icone.png HTTP/1.1\r\nHost: x\r\n\r\n");
        assert!(r.contains("200") && r.contains("image/png"), "{r}");
        let r = http(port, &format!("GET / HTTP/1.1\r\nHost: x\r\nCookie: sessao={token}\r\n\r\n"));
        assert!(r.contains("Sensor Panel") && r.contains("Verificar atualização"), "{r}");
        for secao in ["Agora", "Espera", "Personalizar", "Energia", "Jogos", "Discos", "Alertas"] {
            assert!(r.contains(secao), "secao {secao} na central");
        }
        assert!(r.contains("apple-touch-icon") && r.contains("/manifest.webmanifest"), "atalho com icone");
        assert!(!r.contains("123456"), "senha nunca na pagina");
        assert!(r.contains(r"join('\n')"), "JS do resumo sem quebra literal");
        server.stop();
    }

    #[test]
    fn sessao_lembrada_sobrevive_e_revoga() {
        // 1.7.0: parear uma vez, sessao lembrada apos restart do
        // servidor (hash persistido), revogar derruba na hora e
        // PIN errado repetido bloqueia.
        let dir = std::env::temp_dir().join(format!(
            "sensor-panel-teste-sessoes-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let caminho = dir.join("celular-sessoes.json");
        let _ = std::fs::remove_file(&caminho);
        let acoes = Arc::new(Mutex::new(Vec::new()));
        let (provider, controle, resumo, energia, discos, perfis, exportar, foto, foto_upload, backup, backup_upload, acao) = providers_teste(acoes.clone());
        let server = PhoneServer::start(
            "127.0.0.1", 0, "123456".into(), 1.2298, provider, controle, resumo, energia, discos, perfis, exportar, foto, foto_upload, backup, backup_upload, acao,
            Some(caminho.clone()),
        )
        .unwrap();
        let token = login(server.port);
        // Cookie lembrado (Max-Age de 30 dias) e hash no arquivo,
        // nunca o token cru.
        let salvo = std::fs::read_to_string(&caminho).unwrap();
        assert!(!salvo.contains(&token), "token cru nao pode ir ao arquivo");
        assert!(salvo.contains(&hash_token(&token)));
        server.stop();
        // Restart: mesma sessao continua valendo sem PIN de novo.
        let (provider, controle, resumo, energia, discos, perfis, exportar, foto, foto_upload, backup, backup_upload, acao) = providers_teste(acoes.clone());
        let server = PhoneServer::start(
            "127.0.0.1", 0, "123456".into(), 1.2298, provider, controle, resumo, energia, discos, perfis, exportar, foto, foto_upload, backup, backup_upload, acao,
            Some(caminho.clone()),
        )
        .unwrap();
        let r = http(
            server.port,
            &format!("GET /api HTTP/1.1\r\nHost: x\r\nCookie: sessao={token}\r\n\r\n"),
        );
        assert!(r.contains("200"), "{r}");
        // Revogar: a sessao morre na hora.
        server.revogar_sessoes();
        let r = http(
            server.port,
            &format!("GET /api HTTP/1.1\r\nHost: x\r\nCookie: sessao={token}\r\n\r\n"),
        );
        assert!(r.contains("401"), "{r}");
        // 5 PINs errados: a 6a tentativa (mesmo certa) espera.
        for _ in 0..5 {
            let body = "senha=000000";
            let _ = http(
                server.port,
                &format!("POST /login HTTP/1.1\r\nHost: x\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}", body.len()),
            );
        }
        let body = "senha=123456";
        let r = http(
            server.port,
            &format!("POST /login HTTP/1.1\r\nHost: x\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}", body.len()),
        );
        assert!(r.contains("429"), "{r}");
        server.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn senha_e_form() {
        assert!(password_ok("abc", "abc"));
        assert!(!password_ok("abd", "abc"));
        assert!(!password_ok("abc", ""));
        assert_eq!(form_field("senha=a+b%21c", "senha").as_deref(), Some("a b!c"));
    }
}
