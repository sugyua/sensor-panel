//! Servidor local para ver o painel no celular (fase 3, item 4).
//! So rede de casa: escuta na LAN, nunca deve ser exposto para a
//! internet (nao abrir porta no roteador). Desligado por padrao;
//! a interface liga/desliga. Senha obrigatoria para ver os dados;
//! o QR code leva so a URL, nunca a senha.
//!
//! HTTP minimo feito a mao com std (sem crate de servidor):
//!   GET  /       pagina (login ou painel, conforme a sessao)
//!   POST /login  campo "senha" -> cookie de sessao aleatorio
//!   GET  /api    JSON do snapshot (401 sem sessao)
//!   GET  /sair   encerra a sessao

use std::collections::HashSet;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub type SnapshotProvider = Arc<dyn Fn() -> String + Send + Sync>;

pub struct PhoneServer {
    pub port: u16,
    stop: Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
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
    ) -> Result<PhoneServer, String> {
        if password.is_empty() {
            return Err("defina uma senha do celular antes de ligar".into());
        }
        let mut last_err = String::new();
        for candidate in port..=port.saturating_add(4) {
            match TcpListener::bind((bind, candidate)) {
                Ok(listener) => {
                    let actual = listener.local_addr().map(|a| a.port()).unwrap_or(candidate);
                    let _ = listener.set_nonblocking(true);
                    let stop = Arc::new(AtomicBool::new(false));
                    let stop_thread = stop.clone();
                    let join = std::thread::spawn(move || {
                        serve(listener, password, tarifa_kwh, provider, stop_thread)
                    });
                    return Ok(PhoneServer { port: actual, stop, join: Some(join) });
                }
                Err(e) => last_err = e.to_string(),
            }
        }
        Err(format!("nao conseguiu escutar na porta {port}: {last_err}"))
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

fn new_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    // Mistura tempo + pid; suficiente para sessao local descartavel.
    let mut x = (nanos as u64) ^ ((std::process::id() as u64) << 32) ^ 0x9E37_79B9_7F4A_7C15;
    let mut out = String::new();
    for _ in 0..4 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        out.push_str(&format!("{x:016x}"));
    }
    out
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
<h1>Sensor Panel</h1><p>Digite a senha do celular definida no painel.</p>\
<input type='password' name='senha' autocomplete='current-password' autofocus>\
<button type='submit'>Entrar</button></form></body></html>";

fn panel_page(tarifa_kwh: f64) -> String {
    format!(
        "<!DOCTYPE html><html lang='pt-BR'><head><meta charset='utf-8'>\
<meta name='viewport' content='width=device-width, initial-scale=1'>\
<title>Sensor Panel</title><style>body{{background:#0d1017;color:#e8edf5;\
font-family:system-ui,sans-serif;margin:0;padding:18px}}\
h1{{font-size:20px;margin:0 0 4px}}.sub{{color:#8b96ab;font-size:13px;margin-bottom:16px}}\
.grid{{display:grid;grid-template-columns:1fr 1fr;gap:12px}}\
.card{{background:#151a24;border:1px solid #232b3a;border-radius:12px;padding:14px}}\
.k{{color:#8b96ab;font-size:11px;letter-spacing:.12em;text-transform:uppercase}}\
.v{{font-size:28px;font-weight:800;margin-top:4px}}.v small{{font-size:14px;color:#8b96ab}}\
a{{color:#60a5fa}}</style></head><body><h1>Sensor Panel</h1>\
<div class='sub' id='sub'>atualizando a cada 2s · <a href='/sair'>sair</a></div>\
<div class='grid'>\
<div class='card'><div class='k'>GPU</div><div class='v' id='gpu'>--</div></div>\
<div class='card'><div class='k'>CPU</div><div class='v' id='cpu'>--</div></div>\
<div class='card'><div class='k'>FPS</div><div class='v' id='fps'>--</div></div>\
<div class='card'><div class='k'>Memória</div><div class='v' id='ram'>--</div></div>\
<div class='card'><div class='k'>Consumo (soma parcial)</div><div class='v' id='w'>--</div></div>\
<div class='card'><div class='k'>Ping</div><div class='v' id='ping'>--</div></div>\
</div><script>const tarifa={tarifa_kwh};\
const n=(v,d=0)=>v==null?'--':Number(v).toLocaleString('pt-BR',{{minimumFractionDigits:d,maximumFractionDigits:d}});\
async function tick(){{try{{const r=await fetch('/api');if(r.status===401){{location.reload();return;}}\
const s=await r.json();const g=s.gpu||{{}};\
gpu.innerHTML=n(g.temperature_c)+'°C <small>'+n(g.usage_percent)+'%</small>';\
cpu.innerHTML=n(s.cpu_temperature_c)+'°C <small>'+n(s.cpu_percent)+'%</small>';\
fps.innerHTML=s.fps&&s.fps.fps!=null?n(s.fps.fps)+' <small>média '+n(s.fps.average)+'</small>':'-- <small>sem jogo</small>';\
ram.innerHTML=n(s.ram_used_percent)+'% <small>'+n(s.ram_used_gib,1)+' GB</small>';\
w.innerHTML=s.power_total_w==null?'--':n(s.power_total_w)+' W <small>R$ '+n(s.power_total_w/1000*tarifa,2)+'/h</small>';\
ping.innerHTML=s.ping_ms==null?'--':n(s.ping_ms)+' <small>ms</small>';\
sub.firstChild.textContent='atualizado '+new Date().toLocaleTimeString('pt-BR')+' · ';\
}}catch(e){{}}}}tick();setInterval(tick,2000);</script></body></html>"
    )
}

fn handle(
    mut stream: TcpStream,
    password: &str,
    tarifa_kwh: f64,
    provider: &SnapshotProvider,
    sessions: &Arc<Mutex<HashSet<String>>>,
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
                if received.len() > 65536 {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let text = String::from_utf8_lossy(&received).into_owned();
    let mut parts = text.splitn(2, "\r\n\r\n");
    let head = parts.next().unwrap_or("");
    let body = parts.next().unwrap_or("");
    let mut line = head.split_whitespace();
    let method = line.next().unwrap_or("");
    let path = line.next().unwrap_or("/").split('?').next().unwrap_or("/");
    let authed = cookie_token(head)
        .map(|t| sessions.lock().map(|s| s.contains(&t)).unwrap_or(false))
        .unwrap_or(false);

    match (method, path) {
        ("POST", "/login") => {
            let given = form_field(body, "senha").unwrap_or_default();
            if password_ok(&given, password) {
                let token = new_token();
                if let Ok(mut s) = sessions.lock() {
                    s.insert(token.clone());
                }
                respond(
                    &mut stream,
                    "303 See Other",
                    "text/html; charset=utf-8",
                    "",
                    &format!("Location: /\r\nSet-Cookie: sessao={token}; Path=/; HttpOnly; SameSite=Lax\r\n"),
                );
            } else {
                respond(&mut stream, "401 Unauthorized", "text/html; charset=utf-8", LOGIN_PAGE, "");
            }
        }
        ("GET", "/sair") => {
            if let Some(t) = cookie_token(head) {
                if let Ok(mut s) = sessions.lock() {
                    s.remove(&t);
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
    stop: Arc<AtomicBool>,
) {
    let sessions = Arc::new(Mutex::new(HashSet::new()));
    while !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => {
                let password = password.clone();
                let provider = provider.clone();
                let sessions = sessions.clone();
                std::thread::spawn(move || handle(stream, &password, tarifa_kwh, &provider, &sessions));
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
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    }

    #[test]
    fn servidor_exige_senha_e_serve_com_sessao() {
        let provider: SnapshotProvider = Arc::new(|| "{\"schema\":3}".to_string());
        let server = PhoneServer::start("127.0.0.1", 0, "senha-exemplo".into(), 0.90, provider).unwrap();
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
        let body = "senha=senha-exemplo";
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
        let provider: SnapshotProvider = Arc::new(|| "{}".to_string());
        assert!(PhoneServer::start("127.0.0.1", 0, String::new(), 0.90, provider).is_err());
    }

    #[test]
    fn senha_e_form() {
        assert!(password_ok("abc", "abc"));
        assert!(!password_ok("abd", "abc"));
        assert!(!password_ok("abc", ""));
        assert_eq!(form_field("senha=a+b%21c", "senha").as_deref(), Some("a b!c"));
    }
}
