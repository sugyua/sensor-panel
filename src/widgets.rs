//! Paginas de widgets da tela de espera (1.9.0 item 7): agenda do
//! dia, views do canal Histórias da Madrugada e musica tocando.
//! Fontes honestas, sem login novo e sem numero inventado:
//! - Agenda: arquivo local opcional `agenda.json` ao lado do exe
//!   (lista de {"hora":"14:00","titulo":"...","data":"2026-12-27"}).
//!   Sem arquivo = pagina desligada por padrao e a tela diz o que
//!   falta; evento nenhum e inventado.
//! - Canal: pagina publica do YouTube (sem chave/login), cache de
//!   6 h persistido em `canal.json`, idade rotulada na tela. Falha
//!   de rede/parse = mantem a ultima leitura com a idade, ou some.
//! - Musica: titulo da janela do player (Spotify e afins) via
//!   processo, sem admin. Sem player tocando = pagina some.

use crate::{cfg_num, cfg_str, json_escape};

// ---------------------------------------------------------------- agenda
#[derive(Debug, Clone, PartialEq)]
pub struct EventoAgenda {
    pub hora: String,
    pub titulo: String,
    pub data: Option<String>,
}

/// Parser tolerante do agenda.json: objetos com "hora" e "titulo"
/// (data opcional "AAAA-MM-DD"; sem data = todo dia). Objeto sem
/// titulo e ignorado; hora invalida vira "" (ordena por ultimo).
pub fn parse_agenda(text: &str) -> Vec<EventoAgenda> {
    let mut eventos = Vec::new();
    let mut resto = text;
    while let Some(at) = resto.find('{') {
        let trecho = &resto[at..];
        let fim = trecho.find('}').unwrap_or(trecho.len());
        let objeto = &trecho[..fim];
        if let Some(titulo) = cfg_str(objeto, "titulo") {
            let titulo = titulo.trim().to_string();
            if !titulo.is_empty() {
                let hora = cfg_str(objeto, "hora").unwrap_or_default();
                let hora = if hora_valida(&hora) { hora } else { String::new() };
                eventos.push(EventoAgenda {
                    hora,
                    titulo: titulo.chars().take(120).collect(),
                    data: cfg_str(objeto, "data").filter(|d| d.len() == 10),
                });
            }
        }
        resto = &trecho[fim.min(trecho.len()).max(1)..];
        if resto.is_empty() {
            break;
        }
    }
    eventos
}

fn hora_valida(h: &str) -> bool {
    let b = h.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && h[..2].parse::<u32>().map(|v| v < 24).unwrap_or(false)
        && h[3..].parse::<u32>().map(|v| v < 60).unwrap_or(false)
}

/// Eventos de hoje (data igual ou sem data), ordenados por hora,
/// no maximo 5 para caber na telinha.
pub fn agenda_de_hoje(eventos: &[EventoAgenda], hoje: &str) -> Vec<EventoAgenda> {
    let mut hoje_eventos: Vec<EventoAgenda> = eventos
        .iter()
        .filter(|e| e.data.as_deref().map(|d| d == hoje).unwrap_or(true))
        .cloned()
        .collect();
    hoje_eventos.sort_by(|a, b| {
        let chave = |e: &EventoAgenda| {
            if e.hora.is_empty() { "99:99".to_string() } else { e.hora.clone() }
        };
        chave(a).cmp(&chave(b))
    });
    hoje_eventos.truncate(5);
    hoje_eventos
}

// ----------------------------------------------------------------- canal
pub const CANAL_HANDLE: &str = "@HistoriasDaMadrugadaTerror";
pub const CANAL_URL: &str =
    "https://www.youtube.com/@HistoriasDaMadrugadaTerror/about";
/// Views mudam devagar: 6 h entre buscas nao martela nada.
pub const CANAL_CACHE_SECS: u64 = 6 * 3600;
pub const CANAL_FALHA_SECS: u64 = 1800;
/// Leitura mais velha que isso some em vez de fingir atual.
pub const CANAL_TETO_SECS: u64 = 7 * 24 * 3600;

#[derive(Debug, Clone, PartialEq)]
pub struct CanalInfo {
    pub views: u64,
    pub inscritos: Option<u64>,
    pub videos: Option<u64>,
    pub atualizado_unix: u64,
}

/// Numero de um "...CountText" da pagina publica, nos formatos
/// reais: direto ("viewCountText":"2.358 visualizações", conferido
/// na pagina do canal em 27/12/2026), simpleText ou runs/text.
/// So digitos do primeiro numero; sem bloco = None (nada chutado).
fn numero_do_bloco(html: &str, chave: &str) -> Option<u64> {
    let at = html.find(&format!("\"{chave}\""))?;
    let trecho = &html[at..(at + 300).min(html.len())];
    // Formato direto: a chave ja vem seguida de :\"valor\".
    let direto = format!("\"{chave}\":\"");
    let bruto = if trecho.starts_with(&direto) {
        let valor = &trecho[direto.len()..];
        let fim = valor.find('"').unwrap_or(valor.len());
        &valor[..fim]
    } else {
        let texto_at = trecho
            .find("\"simpleText\":\"")
            .or_else(|| trecho.find("\"text\":\""))?;
        let resto = &trecho[texto_at..];
        let abre = resto.find("\":\"")? + 3;
        let valor = &resto[abre..];
        let fim = valor.find('"').unwrap_or(valor.len());
        &valor[..fim]
    };
    // "1.234.567 visualizações" / "12 mil inscritos" (abreviado nao
    // vira numero exato: so aceita digitos e separadores).
    let mut tokens = bruto.split_whitespace();
    let primeiro = tokens.next()?;
    // Abreviado ("1,2 mi", "12 mil") nao e numero exato: recusa.
    if matches!(tokens.next(), Some("mil" | "mi" | "bi")) || primeiro.contains(',') {
        return None;
    }
    if primeiro.chars().any(|c| !(c.is_ascii_digit() || c == '.')) {
        return None;
    }
    primeiro.replace('.', "").parse::<u64>().ok()
}

pub fn parse_canal_html(html: &str, agora_unix: u64) -> Option<CanalInfo> {
    let views = numero_do_bloco(html, "viewCountText")?;
    Some(CanalInfo {
        views,
        inscritos: numero_do_bloco(html, "subscriberCountText"),
        videos: numero_do_bloco(html, "videoCountText"),
        atualizado_unix: agora_unix,
    })
}

pub fn buscar_canal(agora_unix: u64) -> Result<CanalInfo, String> {
    let html = crate::atualizacao::http_get_text_com_timeout(CANAL_URL, 15)?;
    parse_canal_html(&html, agora_unix)
        .ok_or_else(|| "pagina publica do canal sem views reconheciveis".to_string())
}

#[derive(Debug, Default)]
pub struct CanalCache {
    valor: Option<CanalInfo>,
    ultima_tentativa_unix: u64,
    ultima_falha_unix: u64,
    /// Uma busca por vez (thread de fundo + comando da tela).
    pub buscando: bool,
}

impl CanalCache {
    pub fn com_salvo(salvo: Option<CanalInfo>) -> Self {
        CanalCache { valor: salvo, ..Default::default() }
    }
    pub fn precisa_buscar(&self, agora: u64) -> bool {
        if self.buscando {
            return false;
        }
        if self.ultima_falha_unix > 0 && agora.saturating_sub(self.ultima_falha_unix) < CANAL_FALHA_SECS {
            return false;
        }
        match &self.valor {
            None => agora.saturating_sub(self.ultima_tentativa_unix) >= 60,
            Some(v) => agora.saturating_sub(v.atualizado_unix) >= CANAL_CACHE_SECS,
        }
    }
    pub fn registrar(&mut self, resultado: Result<CanalInfo, String>, agora: u64) -> bool {
        self.buscando = false;
        self.ultima_tentativa_unix = agora;
        match resultado {
            Ok(info) => {
                self.valor = Some(info);
                self.ultima_falha_unix = 0;
                true
            }
            Err(_) => {
                self.ultima_falha_unix = agora;
                false
            }
        }
    }
    pub fn atual(&self, agora: u64) -> Option<&CanalInfo> {
        self.valor
            .as_ref()
            .filter(|v| agora.saturating_sub(v.atualizado_unix) <= CANAL_TETO_SECS)
    }
    pub fn salvo_json(&self) -> Option<String> {
        self.valor.as_ref().map(|v| {
            format!(
                "{{\"views\":{},\"inscritos\":{},\"videos\":{},\"atualizado_unix\":{}}}\n",
                v.views,
                v.inscritos.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
                v.videos.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
                v.atualizado_unix
            )
        })
    }
}

pub fn parse_canal_salvo(text: &str) -> Option<CanalInfo> {
    Some(CanalInfo {
        views: cfg_num(text, "views")? as u64,
        inscritos: cfg_num(text, "inscritos").map(|v| v as u64),
        videos: cfg_num(text, "videos").map(|v| v as u64),
        atualizado_unix: cfg_num(text, "atualizado_unix")? as u64,
    })
}

// ---------------------------------------------------------------- musica
#[derive(Debug, Clone, PartialEq)]
pub struct Musica {
    pub titulo: String,
    pub artista: Option<String>,
    pub fonte: String,
}

/// Titulo de janela de player: "Artista - Musica" (Spotify tocando).
/// Titulo generico/pausado ("Spotify", "Spotify Premium") = None.
pub fn parse_titulo_musica(fonte: &str, titulo_janela: &str) -> Option<Musica> {
    let titulo = titulo_janela.trim();
    if titulo.is_empty()
        || ["spotify", "spotify premium", "spotify free"]
            .contains(&titulo.to_lowercase().as_str())
    {
        return None;
    }
    if let Some((artista, musica)) = titulo.split_once(" - ") {
        let (artista, musica) = (artista.trim(), musica.trim());
        if !artista.is_empty() && !musica.is_empty() {
            return Some(Musica {
                titulo: musica.chars().take(120).collect(),
                artista: Some(artista.chars().take(80).collect()),
                fonte: fonte.to_string(),
            });
        }
    }
    // Player sem separador: mostra o titulo como esta (honesto).
    Some(Musica {
        titulo: titulo.chars().take(120).collect(),
        artista: None,
        fonte: fonte.to_string(),
    })
}

/// Musica tocando agora, pelo titulo da janela dos players
/// conhecidos (sem admin, sem login). Windows: uma consulta curta
/// ao PowerShell do sistema (nenhum .ps1 criado). Fora do Windows
/// ou sem player = None e a pagina some.
pub fn musica_tocando() -> Option<Musica> {
    #[cfg(windows)]
    {
        let script = "Get-Process Spotify,vlc,foobar2000,MusicBee,AIMP,wmplayer -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle } | Select-Object -First 1 | ForEach-Object { $_.ProcessName + '|' + $_.MainWindowTitle }";
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", script])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let linha = String::from_utf8_lossy(&out.stdout);
        let (fonte, titulo) = linha.trim().split_once('|')?;
        let fonte = match fonte.trim().to_lowercase().as_str() {
            "spotify" => "Spotify",
            "vlc" => "VLC",
            "foobar2000" => "foobar2000",
            "musicbee" => "MusicBee",
            "aimp" => "AIMP",
            _ => "Player",
        };
        parse_titulo_musica(fonte, titulo)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

// ------------------------------------------------------------------ JSON
pub fn widgets_json(
    agenda_disponivel: bool,
    eventos: &[EventoAgenda],
    canal: Option<&CanalInfo>,
    agora_unix: u64,
    musica: Option<&Musica>,
) -> String {
    let eventos_json: Vec<String> = eventos
        .iter()
        .map(|e| {
            format!(
                "{{\"hora\":\"{}\",\"titulo\":\"{}\"}}",
                json_escape(&e.hora),
                json_escape(&e.titulo)
            )
        })
        .collect();
    let canal_json = match canal {
        Some(c) => format!(
            "{{\"views\":{},\"inscritos\":{},\"videos\":{},\"idade_segundos\":{}}}",
            c.views,
            c.inscritos.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
            c.videos.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
            agora_unix.saturating_sub(c.atualizado_unix)
        ),
        None => "null".to_string(),
    };
    let musica_json = match musica {
        Some(m) => format!(
            "{{\"titulo\":\"{}\",\"artista\":{},\"fonte\":\"{}\"}}",
            json_escape(&m.titulo),
            m.artista
                .as_ref()
                .map(|a| format!("\"{}\"", json_escape(a)))
                .unwrap_or_else(|| "null".into()),
            json_escape(&m.fonte)
        ),
        None => "null".to_string(),
    };
    format!(
        "{{\"agenda_disponivel\":{},\"agenda\":[{}],\"canal\":{},\"musica\":{}}}",
        agenda_disponivel,
        eventos_json.join(","),
        canal_json,
        musica_json
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agenda_parse_e_hoje() {
        let texto = r#"[
          {"hora":"19:00","titulo":"Gravar short"},
          {"hora":"08:00","titulo":"Publicar historia","data":"2026-12-27"},
          {"hora":"10:00","titulo":"Outro dia","data":"2026-12-28"},
          {"titulo":"Sem hora"},
          {"hora":"99:99","titulo":"Hora invalida"}
        ]"#;
        let eventos = parse_agenda(texto);
        assert_eq!(eventos.len(), 5);
        let hoje = agenda_de_hoje(&eventos, "2026-12-27");
        assert_eq!(hoje.len(), 4);
        assert_eq!(hoje[0].titulo, "Publicar historia");
        assert_eq!(hoje[1].titulo, "Gravar short");
        assert!(hoje[2].hora.is_empty());
    }

    #[test]
    fn canal_parse_views_da_pagina_publica() {
        let html = r#"{"viewCountText":{"simpleText":"1.234.567 visualizações"},"subscriberCountText":{"simpleText":"12.345 inscritos"},"videoCountText":{"runs":[{"text":"321"}]}}"#;
        let info = parse_canal_html(html, 1000).unwrap();
        assert_eq!(info.views, 1_234_567);
        assert_eq!(info.inscritos, Some(12_345));
        assert_eq!(info.videos, Some(321));
        // Abreviado nao vira numero exato inventado.
        let abreviado = r#"{"viewCountText":{"simpleText":"1,2 mi de visualizações"}}"#;
        assert_eq!(parse_canal_html(abreviado, 0), None);
        assert_eq!(parse_canal_html("<html>sem dados</html>", 0), None);
        // Formato real da pagina /about (conferido em 27/12/2026):
        // valor direto na chave, sem simpleText.
        let real = r#"{"subscriberCountText":"25 inscritos","videoCountText":"33 vídeos","viewCountText":"2.358 visualizações"}"#;
        let info = parse_canal_html(real, 2000).unwrap();
        assert_eq!(info.views, 2358);
        assert_eq!(info.inscritos, Some(25));
        assert_eq!(info.videos, Some(33));
    }

    #[test]
    fn canal_cache_idade_e_teto() {
        let mut cache = CanalCache::default();
        assert!(cache.precisa_buscar(10_000));
        assert!(cache.registrar(
            Ok(CanalInfo { views: 10, inscritos: None, videos: None, atualizado_unix: 10_000 }),
            10_000
        ));
        assert!(!cache.precisa_buscar(10_100));
        assert!(cache.atual(10_100).is_some());
        assert!(cache.atual(10_000 + CANAL_TETO_SECS + 1).is_none());
        let salvo = cache.salvo_json().unwrap();
        assert_eq!(parse_canal_salvo(&salvo).unwrap().views, 10);
    }

    #[test]
    fn musica_titulo_spotify() {
        let m = parse_titulo_musica("Spotify", "Artista X - Musica Y").unwrap();
        assert_eq!(m.titulo, "Musica Y");
        assert_eq!(m.artista.as_deref(), Some("Artista X"));
        assert_eq!(parse_titulo_musica("Spotify", "Spotify Premium"), None);
        assert_eq!(parse_titulo_musica("Spotify", ""), None);
    }
}
