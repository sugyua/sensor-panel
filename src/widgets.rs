//! Paginas de widgets da tela de espera (1.9.0 item 7): agenda do
//! dia, views do canal Histórias da Madrugada e musica tocando.
//! Fontes honestas, sem login novo e sem numero inventado:
//! - Agenda: arquivo local opcional `agenda.json` ao lado do exe
//!   (lista de {"hora":"14:00","titulo":"...","data":"2026-12-27"}).
//!   Sem arquivo = pagina desligada por padrao e a tela diz o que
//!   falta; evento nenhum e inventado.
//! - Canal: paginas publicas das 3 redes do Histórias da
//!   Madrugada (YouTube, Instagram, TikTok), sem chave/login,
//!   cache de 6 h por rede persistido em `canal.json`, idade
//!   rotulada na tela. Falha de rede/parse = mantem a ultima
//!   leitura daquela rede com a idade, ou so ela some. Views
//!   totais nao sao publicas no Instagram/TikTok: la vao
//!   seguidores (e curtidas/videos/posts onde a pagina mostra),
//!   rotulados pelo nome certo, nunca como "views".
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
pub const INSTAGRAM_HANDLE: &str = "@historiasdamadrugadaterror";
pub const INSTAGRAM_URL: &str =
    "https://www.instagram.com/historiasdamadrugadaterror/";
pub const TIKTOK_HANDLE: &str = "@historias.madrugada";
pub const TIKTOK_URL: &str = "https://www.tiktok.com/@historias.madrugada";
/// Numeros das redes mudam devagar: 6 h entre buscas nao martela nada.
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

/// Instagram/TikTok: o que a pagina publica mostra de verdade.
/// Sem campo = a pagina nao mostrou (nada chutado).
#[derive(Debug, Clone, PartialEq)]
pub struct RedeInfo {
    pub seguidores: u64,
    pub curtidas: Option<u64>,
    pub posts: Option<u64>,
    pub atualizado_unix: u64,
}

/// As 3 redes juntas para a tela; rede sem leitura valida = None
/// e so ela some da pagina.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RedesInfo {
    pub youtube: Option<CanalInfo>,
    pub instagram: Option<RedeInfo>,
    pub tiktok: Option<RedeInfo>,
}

impl RedesInfo {
    pub fn alguma(&self) -> bool {
        self.youtube.is_some() || self.instagram.is_some() || self.tiktok.is_some()
    }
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
    numero_exato(bruto)
}

/// "1.234.567 visualizações" vira 1234567; abreviado ("1,2 mi",
/// "12 mil", "1.2M") nao e numero exato: recusa em vez de inventar.
fn numero_exato(bruto: &str) -> Option<u64> {
    let mut tokens = bruto.split_whitespace();
    let primeiro = tokens.next()?;
    if matches!(tokens.next(), Some("mil" | "mi" | "bi")) {
        return None;
    }
    if primeiro.contains(',') {
        // Virgula de milhar ("12,345") e exata; decimal de
        // abreviado ("1,2") nao e.
        let grupos: Vec<&str> = primeiro.split(',').collect();
        let milhar = grupos[0].len() <= 3
            && grupos[1..].iter().all(|g| g.len() == 3)
            && grupos.iter().all(|g| g.chars().all(|c| c.is_ascii_digit()));
        if !milhar {
            return None;
        }
        return primeiro.replace(',', "").parse::<u64>().ok();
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

/// TikTok: a pagina publica traz o JSON de hidratacao com
/// "webapp.user-detail" -> userInfo.stats (conferido em
/// 01/01/2027: followerCount/heartCount/videoCount inteiros).
/// Ancora no uniqueId da conta para nao pegar estatistica de
/// outro perfil sugerido na mesma pagina.
pub fn parse_tiktok_html(html: &str, agora_unix: u64) -> Option<RedeInfo> {
    let conta = html.find("\"uniqueId\":\"historias.madrugada\"")?;
    let resto = &html[conta..(conta + 20000).min(html.len())];
    let stats_at = resto.find("\"stats\":{")?;
    let stats = &resto[stats_at..(stats_at + 400).min(resto.len())];
    let inteiro = |chave: &str| -> Option<u64> {
        let at = stats.find(&format!("\"{chave}\":"))? + chave.len() + 3;
        let valor = &stats[at..];
        let fim = valor
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(valor.len());
        if fim == 0 {
            return None;
        }
        valor[..fim].parse::<u64>().ok()
    };
    Some(RedeInfo {
        seguidores: inteiro("followerCount")?,
        curtidas: inteiro("heartCount"),
        posts: inteiro("videoCount"),
        atualizado_unix: agora_unix,
    })
}

pub fn buscar_tiktok(agora_unix: u64) -> Result<RedeInfo, String> {
    let html = crate::atualizacao::http_get_text_com_timeout(TIKTOK_URL, 15)?;
    parse_tiktok_html(&html, agora_unix)
        .ok_or_else(|| "pagina publica do TikTok sem estatisticas reconheciveis".to_string())
}

/// Instagram: sem login a pagina do perfil normalmente redireciona
/// para a tela de login (conferido em 01/01/2027) e ai nao ha
/// numero nenhum para ler: a rede some, sem forcar e sem
/// credencial. Se a pagina publica vier com o resumo no
/// og:description ("1.234 seguidores, 56 seguindo, 78
/// publicações - ..." / "1,234 Followers, ... Posts"), le dai.
pub fn parse_instagram_html(html: &str, agora_unix: u64) -> Option<RedeInfo> {
    let at = html.find("og:description")?;
    let trecho = &html[at..(at + 600).min(html.len())];
    let abre = trecho.find("content=\"")? + 9;
    let resto = &trecho[abre..];
    let fim = resto.find('"').unwrap_or(resto.len());
    let descricao = &resto[..fim];
    // "1.234 seguidores, 56 seguindo, 78 publicações" (pt) ou
    // "12,345 Followers, 56 Following, 78 Posts" (en). Ancora no
    // rotulo e volta ate o numero, para a virgula de milhar nao
    // quebrar a leitura.
    let numero_antes = |rotulos: &[&str]| -> Option<u64> {
        for rotulo in rotulos {
            if let Some(at) = descricao.find(rotulo) {
                let antes = descricao[..at].trim_end();
                let inicio = antes
                    .rfind(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
                    .map(|i| i + antes[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1))
                    .unwrap_or(0);
                if let Some(n) = numero_exato(&antes[inicio..]) {
                    return Some(n);
                }
            }
        }
        None
    };
    Some(RedeInfo {
        seguidores: numero_antes(&["seguidores", "Followers", "followers"])?,
        curtidas: None,
        posts: numero_antes(&["publicações", "publicacoes", "Posts", "posts"]),
        atualizado_unix: agora_unix,
    })
}

pub fn buscar_instagram(agora_unix: u64) -> Result<RedeInfo, String> {
    let html = crate::atualizacao::http_get_text_com_timeout(INSTAGRAM_URL, 15)?;
    parse_instagram_html(&html, agora_unix).ok_or_else(|| {
        "pagina publica do Instagram sem numeros (provavel tela de login)".to_string()
    })
}

/// Cache de uma fonte das redes: 6 h entre buscas, falha espera
/// 30 min, leitura velha demais some. Uma busca por vez.
#[derive(Debug)]
pub struct FonteCache<T> {
    valor: Option<T>,
    ultima_tentativa_unix: u64,
    ultima_falha_unix: u64,
    /// Uma busca por vez (thread de fundo + comando da tela).
    pub buscando: bool,
    atualizado_de: fn(&T) -> u64,
}

impl<T: Clone> FonteCache<T> {
    pub fn com_salvo(salvo: Option<T>, atualizado_de: fn(&T) -> u64) -> Self {
        FonteCache {
            valor: salvo,
            ultima_tentativa_unix: 0,
            ultima_falha_unix: 0,
            buscando: false,
            atualizado_de,
        }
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
            Some(v) => agora.saturating_sub((self.atualizado_de)(v)) >= CANAL_CACHE_SECS,
        }
    }
    pub fn registrar(&mut self, resultado: Result<T, String>, agora: u64) -> bool {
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
    pub fn atual(&self, agora: u64) -> Option<&T> {
        self.valor
            .as_ref()
            .filter(|v| agora.saturating_sub((self.atualizado_de)(v)) <= CANAL_TETO_SECS)
    }
    pub fn valor_salvo(&self) -> Option<&T> {
        self.valor.as_ref()
    }
}

pub type CanalCache = FonteCache<CanalInfo>;
pub type RedeCache = FonteCache<RedeInfo>;

pub fn canal_cache(salvo: Option<CanalInfo>) -> CanalCache {
    FonteCache::com_salvo(salvo, |c| c.atualizado_unix)
}

pub fn rede_cache(salvo: Option<RedeInfo>) -> RedeCache {
    FonteCache::com_salvo(salvo, |r| r.atualizado_unix)
}

fn canal_json_salvo(v: &CanalInfo) -> String {
    format!(
        "{{\"views\":{},\"inscritos\":{},\"videos\":{},\"atualizado_unix\":{}}}",
        v.views,
        v.inscritos.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
        v.videos.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
        v.atualizado_unix
    )
}

fn rede_json_salvo(v: &RedeInfo) -> String {
    format!(
        "{{\"seguidores\":{},\"curtidas\":{},\"posts\":{},\"atualizado_unix\":{}}}",
        v.seguidores,
        v.curtidas.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
        v.posts.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
        v.atualizado_unix
    )
}

/// canal.json das 3 redes (2.1.0). Rede sem leitura = null.
pub fn redes_salvo_json(redes: &RedesInfo) -> String {
    format!(
        "{{\"youtube\":{},\"instagram\":{},\"tiktok\":{}}}\n",
        redes.youtube.as_ref().map(canal_json_salvo).unwrap_or_else(|| "null".into()),
        redes.instagram.as_ref().map(rede_json_salvo).unwrap_or_else(|| "null".into()),
        redes.tiktok.as_ref().map(rede_json_salvo).unwrap_or_else(|| "null".into())
    )
}

/// Trecho de uma secao do canal.json novo ({"youtube":{...},...}).
fn secao_salva<'a>(text: &'a str, chave: &str) -> Option<&'a str> {
    let at = text.find(&format!("\"{chave}\":{{"))? + chave.len() + 3;
    let resto = &text[at..];
    let fim = resto.find('}').unwrap_or(resto.len());
    Some(&resto[..fim])
}

pub fn parse_canal_salvo(text: &str) -> Option<CanalInfo> {
    Some(CanalInfo {
        views: cfg_num(text, "views")? as u64,
        inscritos: cfg_num(text, "inscritos").map(|v| v as u64),
        videos: cfg_num(text, "videos").map(|v| v as u64),
        atualizado_unix: cfg_num(text, "atualizado_unix")? as u64,
    })
}

fn parse_rede_salva(text: &str) -> Option<RedeInfo> {
    Some(RedeInfo {
        seguidores: cfg_num(text, "seguidores")? as u64,
        curtidas: cfg_num(text, "curtidas").map(|v| v as u64),
        posts: cfg_num(text, "posts").map(|v| v as u64),
        atualizado_unix: cfg_num(text, "atualizado_unix")? as u64,
    })
}

/// Le o canal.json novo e tambem o antigo (so YouTube, formato
/// plano da 1.9.0-2.0.1): a leitura antiga vira a do YouTube e
/// nada se perde na atualizacao.
pub fn parse_redes_salvo(text: &str) -> RedesInfo {
    if text.contains("\"youtube\"") || text.contains("\"instagram\"") || text.contains("\"tiktok\"") {
        RedesInfo {
            youtube: secao_salva(text, "youtube").and_then(parse_canal_salvo),
            instagram: secao_salva(text, "instagram").and_then(parse_rede_salva),
            tiktok: secao_salva(text, "tiktok").and_then(parse_rede_salva),
        }
    } else {
        RedesInfo { youtube: parse_canal_salvo(text), ..Default::default() }
    }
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
    canal: Option<&RedesInfo>,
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
    // Canal = as 3 redes (2.1.0); rede sem leitura valida = null
    // e so ela some da tela. Nenhuma rede = canal null inteiro.
    let youtube_json = |c: &CanalInfo| {
        format!(
            "{{\"views\":{},\"inscritos\":{},\"videos\":{},\"idade_segundos\":{}}}",
            c.views,
            c.inscritos.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
            c.videos.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
            agora_unix.saturating_sub(c.atualizado_unix)
        )
    };
    let rede_json = |r: &RedeInfo| {
        format!(
            "{{\"seguidores\":{},\"curtidas\":{},\"posts\":{},\"idade_segundos\":{}}}",
            r.seguidores,
            r.curtidas.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
            r.posts.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
            agora_unix.saturating_sub(r.atualizado_unix)
        )
    };
    let canal_json = match canal {
        Some(r) if r.alguma() => format!(
            "{{\"youtube\":{},\"instagram\":{},\"tiktok\":{}}}",
            r.youtube.as_ref().map(youtube_json).unwrap_or_else(|| "null".into()),
            r.instagram.as_ref().map(rede_json).unwrap_or_else(|| "null".into()),
            r.tiktok.as_ref().map(rede_json).unwrap_or_else(|| "null".into())
        ),
        _ => "null".to_string(),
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
        // Formato en da mesma pagina (conferido em 01/01/2027):
        // virgula de milhar tambem e numero exato.
        let en = r#"{"subscriberCountText":"27 subscribers","videoCountText":"44 videos","viewCountText":"2,464 views"}"#;
        let info = parse_canal_html(en, 0).unwrap();
        assert_eq!(info.views, 2464);
        assert_eq!(info.inscritos, Some(27));
    }

    #[test]
    fn canal_cache_idade_e_teto() {
        let mut cache = canal_cache(None);
        assert!(cache.precisa_buscar(10_000));
        assert!(cache.registrar(
            Ok(CanalInfo { views: 10, inscritos: None, videos: None, atualizado_unix: 10_000 }),
            10_000
        ));
        assert!(!cache.precisa_buscar(10_100));
        assert!(cache.atual(10_100).is_some());
        assert!(cache.atual(10_000 + CANAL_TETO_SECS + 1).is_none());
        // Falha mantem a ultima leitura e espera o backoff.
        let mut rede = rede_cache(Some(RedeInfo {
            seguidores: 50, curtidas: Some(343), posts: Some(43), atualizado_unix: 10_000,
        }));
        assert!(!rede.registrar(Err("sem rede".into()), 10_000 + CANAL_CACHE_SECS));
        assert_eq!(rede.atual(10_000 + CANAL_CACHE_SECS).unwrap().seguidores, 50);
        assert!(!rede.precisa_buscar(10_000 + CANAL_CACHE_SECS + 60));
    }

    #[test]
    fn tiktok_parse_da_pagina_publica() {
        // Formato real conferido em 01/01/2027 (trecho do JSON de
        // hidratacao, com outro perfil antes para provar a ancora).
        let html = r#"{"uniqueId":"outro.perfil","stats":{"followerCount":999999,"heartCount":1,"videoCount":1}},{"webapp.user-detail":{"userInfo":{"user":{"uniqueId":"historias.madrugada","nickname":"Histórias da Madrugada"},"stats":{"followerCount":50,"followingCount":13,"heart":343,"heartCount":343,"videoCount":43,"diggCount":0},"statsV2":{"followerCount":"50"}}}}"#;
        let info = parse_tiktok_html(html, 3000).unwrap();
        assert_eq!(info.seguidores, 50);
        assert_eq!(info.curtidas, Some(343));
        assert_eq!(info.posts, Some(43));
        assert_eq!(parse_tiktok_html("<html>login</html>", 0), None);
    }

    #[test]
    fn instagram_parse_og_description_e_login() {
        // Resumo publico no og:description (pt e en).
        let pt = r#"<meta property="og:description" content="1.234 seguidores, 56 seguindo, 78 publicações - Veja fotos e vídeos do Instagram de Histórias da Madrugada (@historiasdamadrugadaterror)">"#;
        let info = parse_instagram_html(pt, 4000).unwrap();
        assert_eq!(info.seguidores, 1234);
        assert_eq!(info.posts, Some(78));
        assert_eq!(info.curtidas, None);
        let en = r#"<meta property="og:description" content="12,345 Followers, 56 Following, 78 Posts - See Instagram photos">"#;
        let info = parse_instagram_html(en, 0).unwrap();
        assert_eq!(info.seguidores, 12345);
        assert_eq!(info.posts, Some(78));
        // Abreviado ("1,2 mi de seguidores") nao vira numero exato.
        let abreviado = r#"<meta property="og:description" content="1,2 mi seguidores, 56 seguindo, 78 publicações">"#;
        assert_eq!(parse_instagram_html(abreviado, 0), None);
        // Tela de login (o que a pagina publica devolve hoje sem
        // login): nenhum numero, a rede some.
        let login = r#"<html><title>Login • Instagram</title><meta property="og:description" content="Welcome back to Instagram. Sign in to check out what your friends are up to."></html>"#;
        assert_eq!(parse_instagram_html(login, 0), None);
    }

    #[test]
    fn redes_salvo_novo_e_antigo() {
        let redes = RedesInfo {
            youtube: Some(CanalInfo { views: 2456, inscritos: Some(27), videos: Some(44), atualizado_unix: 100 }),
            instagram: None,
            tiktok: Some(RedeInfo { seguidores: 50, curtidas: Some(343), posts: Some(43), atualizado_unix: 200 }),
        };
        let salvo = redes_salvo_json(&redes);
        assert_eq!(parse_redes_salvo(&salvo), redes);
        // canal.json antigo (1.9.0-2.0.1, so YouTube) continua lendo.
        let antigo = "{\"views\":2456,\"inscritos\":27,\"videos\":44,\"atualizado_unix\":100}\n";
        let lido = parse_redes_salvo(antigo);
        assert_eq!(lido.youtube.unwrap().views, 2456);
        assert!(lido.instagram.is_none() && lido.tiktok.is_none());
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
