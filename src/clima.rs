//! Clima da tela de descanso (1.4.0 item 10): Open-Meteo, gratis e
//! sem chave. Coordenadas aproximadas da Penha Circular/Rio de
//! Janeiro (-22.84, -43.28, centro do bairro, nao o endereco dele).
//! Cache de 15 min; sem rede = sem clima (a tela esconde a linha,
//! resto funciona, nenhum numero inventado).
//! 1.6.3: a busca comeca ao abrir o painel (segundo plano) e
//! renova a cada 15 min, para o cache ja existir quando a espera
//! entrar; a ultima leitura boa persiste em clima.json ao lado do
//! exe (sobrevive a restart; velha demais some, ver TETO_SECS).
//! Antes a busca so disparava ao entrar no descanso e a tela so
//! repedia 60 s depois: o print segundos apos entrar saia sem a
//! linha do clima mesmo com rede boa (diagnostico 27/12 02:35).

use crate::{cfg_num, json_escape};

pub const LATITUDE: f64 = -22.84;
pub const LONGITUDE: f64 = -43.28;
pub const URL: &str = "https://api.open-meteo.com/v1/forecast?latitude=-22.84&longitude=-43.28&current=temperature_2m,relative_humidity_2m,apparent_temperature,weather_code&timezone=America%2FSao_Paulo";
/// Validade de uma leitura boa.
pub const CACHE_SECS: u64 = 900;
/// Depois de uma falha (sem rede/429), espera crescente antes de
/// tentar de novo: ~5 min, depois 10, teto 15. Nao martela
/// o servico nem trava a tela.
pub const FALHA_BASE_SECS: u64 = 300;
pub const FALHA_TETO_SECS: u64 = 900;
/// Leitura persistida mais velha que isso nao e mostrada (some em
/// vez de fingir clima atual). Entre CACHE_SECS e o teto, a tela
/// mostra com a idade ("atualizado ha X min").
pub const TETO_SECS: u64 = 3 * 3600;

#[derive(Debug, Clone, PartialEq)]
pub struct Clima {
    pub temperatura_c: f64,
    pub sensacao_c: Option<f64>,
    pub umidade_percent: Option<f64>,
    /// Codigo WMO do Open-Meteo (0 = ceu limpo, 61 = chuva fraca...).
    pub codigo: i64,
    pub atualizado_unix: u64,
}

/// Descricao curta em portugues do codigo WMO. Codigo desconhecido
/// vira texto generico, nunca uma condicao chutada.
pub fn descricao(codigo: i64) -> &'static str {
    match codigo {
        0 => "céu limpo",
        1 => "quase limpo",
        2 => "parcialmente nublado",
        3 => "nublado",
        45 | 48 => "neblina",
        51 | 53 | 55 => "garoa",
        56 | 57 => "garoa gelada",
        61 => "chuva fraca",
        63 => "chuva",
        65 => "chuva forte",
        66 | 67 => "chuva gelada",
        71 | 73 | 75 | 77 => "neve",
        80 => "pancadas fracas",
        81 => "pancadas de chuva",
        82 => "pancadas fortes",
        85 | 86 => "pancadas de neve",
        95 => "trovoada",
        96 | 99 => "trovoada com granizo",
        _ => "clima atual",
    }
}

/// Parser minimo da resposta do Open-Meteo. Le so dentro do objeto
/// "current" (antes dele vem "current_units" com as mesmas chaves
/// em texto, que nao sao valores). Fora da faixa plausivel = None.
pub fn parse_open_meteo(text: &str, agora_unix: u64) -> Option<Clima> {
    let at = text.find("\"current\"")?;
    let rest = &text[at..];
    let abre = rest.find('{')?;
    let atual = &rest[abre..];
    let temperatura_c = cfg_num(atual, "temperature_2m")?;
    if !(-20.0..=60.0).contains(&temperatura_c) {
        return None;
    }
    let codigo = cfg_num(atual, "weather_code")? as i64;
    if !(0..=99).contains(&codigo) {
        return None;
    }
    Some(Clima {
        temperatura_c,
        sensacao_c: cfg_num(atual, "apparent_temperature")
            .filter(|v| (-20.0..=60.0).contains(v)),
        umidade_percent: cfg_num(atual, "relative_humidity_2m")
            .filter(|v| (0.0..=100.0).contains(v)),
        codigo,
        atualizado_unix: agora_unix,
    })
}

/// Le o clima.json persistido (mesmo formato do to_json). Fora da
/// faixa plausivel ou sem carimbo = None, igual ao parser da API.
pub fn parse_salvo(text: &str) -> Option<Clima> {
    let temperatura_c = cfg_num(text, "temperatura_c")?;
    if !(-20.0..=60.0).contains(&temperatura_c) {
        return None;
    }
    let codigo = cfg_num(text, "codigo")? as i64;
    if !(0..=99).contains(&codigo) {
        return None;
    }
    let atualizado_unix = cfg_num(text, "atualizado_unix")? as u64;
    if atualizado_unix == 0 {
        return None;
    }
    Some(Clima {
        temperatura_c,
        sensacao_c: cfg_num(text, "sensacao_c")
            .filter(|v| (-20.0..=60.0).contains(v)),
        umidade_percent: cfg_num(text, "umidade_percent")
            .filter(|v| (0.0..=100.0).contains(v)),
        codigo,
        atualizado_unix,
    })
}

impl Clima {
    pub fn idade_segundos(&self, agora_unix: u64) -> u64 {
        agora_unix.saturating_sub(self.atualizado_unix)
    }

    pub fn to_json(&self) -> String {
        self.to_json_em(self.atualizado_unix)
    }

    /// JSON para a tela, com a idade da leitura (a tela mostra
    /// "atualizado ha X min" quando passa da validade do cache).
    pub fn to_json_em(&self, agora_unix: u64) -> String {
        let opt = |v: Option<f64>| match v {
            Some(x) => format!("{x:.1}"),
            None => "null".to_string(),
        };
        format!(
            "{{\"temperatura_c\":{:.1},\"sensacao_c\":{},\"umidade_percent\":{},\"codigo\":{},\"descricao\":\"{}\",\"local\":\"Penha Circular, Rio de Janeiro\",\"atualizado_unix\":{},\"idade_segundos\":{}}}",
            self.temperatura_c,
            opt(self.sensacao_c),
            opt(self.umidade_percent),
            self.codigo,
            json_escape(descricao(self.codigo)),
            self.atualizado_unix,
            self.idade_segundos(agora_unix),
        )
    }
}

/// Cache com relogio injetado (unix) para testar sem rede: leitura
/// boa vale 15 min (o "current" do Open-Meteo muda nessa escala);
/// falha espera ~5 min, depois 10, teto 15, e mantem a ultima
/// leitura boa enquanto ela tiver menos de TETO_SECS (depois some,
/// sem inventar). Uma busca por vez: tentar_iniciar_busca reserva
/// o lugar ate o registrar.
#[derive(Debug, Default)]
pub struct ClimaCache {
    valor: Option<Clima>,
    ultima_tentativa_unix: Option<u64>,
    falhas_seguidas: u32,
    buscando: bool,
}

impl ClimaCache {
    /// Semente do clima.json persistido: a tela ja tem o que
    /// mostrar (com idade) e a renovacao dispara na hora se a
    /// leitura estiver velha.
    pub fn com_salvo(salvo: Option<Clima>) -> Self {
        ClimaCache { valor: salvo, ..Default::default() }
    }

    fn espera_apos_falha(&self) -> u64 {
        let dobras = self.falhas_seguidas.saturating_sub(1).min(10);
        (FALHA_BASE_SECS << dobras).min(FALHA_TETO_SECS)
    }

    pub fn precisa_buscar(&self, agora_unix: u64) -> bool {
        if self.buscando {
            return false;
        }
        match self.ultima_tentativa_unix {
            // Nunca tentou nesta sessao: busca ja, salvo se a
            // leitura persistida ainda estiver dentro da validade.
            None => match &self.valor {
                Some(c) => c.idade_segundos(agora_unix) >= CACHE_SECS,
                None => true,
            },
            Some(t) => {
                let validade = if self.falhas_seguidas > 0 {
                    self.espera_apos_falha()
                } else {
                    CACHE_SECS
                };
                agora_unix.saturating_sub(t) >= validade
            }
        }
    }

    /// Reserva a busca (uma por vez). True = pode buscar agora.
    pub fn tentar_iniciar_busca(&mut self, agora_unix: u64) -> bool {
        if !self.precisa_buscar(agora_unix) {
            return false;
        }
        self.buscando = true;
        true
    }

    pub fn registrar(&mut self, resultado: Option<Clima>, agora_unix: u64) {
        self.buscando = false;
        self.ultima_tentativa_unix = Some(agora_unix);
        match resultado {
            Some(clima) => {
                self.valor = Some(clima);
                self.falhas_seguidas = 0;
            }
            None => {
                self.falhas_seguidas = self.falhas_seguidas.saturating_add(1);
            }
        }
    }

    /// Leitura para a tela: devolve ate TETO_SECS de idade (a tela
    /// rotula a idade quando passa de CACHE_SECS); depois some.
    pub fn atual(&self, agora_unix: u64) -> Option<Clima> {
        self.valor
            .clone()
            .filter(|c| c.idade_segundos(agora_unix) < TETO_SECS)
    }
}

/// Busca real (curl do Windows, igual a atualizacao/alerta).
/// Erro de rede/HTTP vira None: a tela de descanso segue sem clima.
pub fn buscar_agora(agora_unix: u64) -> Option<Clima> {
    let texto = crate::atualizacao::http_get_text_com_timeout(URL, 10).ok()?;
    parse_open_meteo(&texto, agora_unix)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Formato real da API (current_units antes de current, com as
    // mesmas chaves em texto: o parser nao pode ler dali).
    const RESPOSTA: &str = r#"{"latitude":-22.84,"longitude":-43.28,"timezone":"America/Sao_Paulo","current_units":{"time":"iso8601","temperature_2m":"°C","relative_humidity_2m":"%","apparent_temperature":"°C","weather_code":"wmo code"},"current":{"time":"2026-12-26T02:00","interval":900,"temperature_2m":27.4,"relative_humidity_2m":78,"apparent_temperature":31.2,"weather_code":2}}"#;

    #[test]
    fn parse_resposta_open_meteo() {
        let c = parse_open_meteo(RESPOSTA, 1000).unwrap();
        assert_eq!(c.temperatura_c, 27.4);
        assert_eq!(c.umidade_percent, Some(78.0));
        assert_eq!(c.sensacao_c, Some(31.2));
        assert_eq!(c.codigo, 2);
        let j = c.to_json();
        assert!(j.contains("\"descricao\":\"parcialmente nublado\""), "{j}");
        assert!(j.contains("Penha Circular"), "{j}");
    }

    #[test]
    fn parse_lixo_e_fora_da_faixa() {
        assert_eq!(parse_open_meteo("nada a ver", 0), None);
        assert_eq!(parse_open_meteo("{\"error\":true,\"reason\":\"x\"}", 0), None);
        let quente = RESPOSTA.replace("27.4", "999");
        assert_eq!(parse_open_meteo(&quente, 0), None);
    }

    #[test]
    fn descricoes_wmo() {
        assert_eq!(descricao(0), "céu limpo");
        assert_eq!(descricao(61), "chuva fraca");
        assert_eq!(descricao(95), "trovoada");
        assert_eq!(descricao(42), "clima atual"); // desconhecido nao chuta
    }

    #[test]
    fn cache_15_min_e_falha_crescente() {
        assert_eq!(CACHE_SECS, 900);
        let mut cache = ClimaCache::default();
        assert!(cache.precisa_buscar(0));
        assert_eq!(cache.atual(0), None); // sem rede ainda: sem clima
        let clima = parse_open_meteo(RESPOSTA, 1000).unwrap();
        cache.registrar(Some(clima), 1000);
        assert!(!cache.precisa_buscar(1000 + CACHE_SECS - 1));
        assert!(cache.precisa_buscar(1000 + CACHE_SECS));
        assert!(cache.atual(1000 + CACHE_SECS - 1).is_some());
        // Passou da validade: ainda mostra, com idade no JSON...
        let velho = cache.atual(1000 + CACHE_SECS).unwrap();
        assert!(velho.to_json_em(1000 + CACHE_SECS)
            .contains(&format!("\"idade_segundos\":{}", CACHE_SECS)));
        // ...mas no teto some em vez de fingir clima atual.
        assert_eq!(cache.atual(1000 + TETO_SECS), None);
        // Falha: ~5 min, depois 10, teto 15.
        cache.registrar(None, 5000);
        assert!(!cache.precisa_buscar(5000 + FALHA_BASE_SECS - 1));
        assert!(cache.precisa_buscar(5000 + FALHA_BASE_SECS));
        cache.registrar(None, 6000);
        assert!(!cache.precisa_buscar(6000 + 599));
        assert!(cache.precisa_buscar(6000 + 600));
        for i in 0..6 {
            cache.registrar(None, 10000 + i * 1000);
        }
        assert!(!cache.precisa_buscar(15000 + FALHA_TETO_SECS - 1));
        assert!(cache.precisa_buscar(15000 + FALHA_TETO_SECS));
        // Sucesso zera o backoff.
        let clima = parse_open_meteo(RESPOSTA, 30000).unwrap();
        cache.registrar(Some(clima), 30000);
        cache.registrar(None, 31000);
        assert!(cache.precisa_buscar(31000 + FALHA_BASE_SECS));
    }

    #[test]
    fn uma_busca_por_vez() {
        let mut cache = ClimaCache::default();
        assert!(cache.tentar_iniciar_busca(0));
        assert!(!cache.tentar_iniciar_busca(0)); // ja buscando
        assert!(!cache.precisa_buscar(99999));
        cache.registrar(None, 10);
        assert!(!cache.tentar_iniciar_busca(10)); // backoff
        assert!(cache.tentar_iniciar_busca(10 + FALHA_BASE_SECS));
    }

    #[test]
    fn persistido_roundtrip_e_semente() {
        let clima = parse_open_meteo(RESPOSTA, 1000).unwrap();
        let salvo = parse_salvo(&clima.to_json()).unwrap();
        assert_eq!(salvo, clima);
        assert_eq!(parse_salvo("lixo"), None);
        assert_eq!(parse_salvo("{\"temperatura_c\":999,\"codigo\":0,\"atualizado_unix\":5}"), None);
        // Semente fresca: nao busca; semente velha: busca ja, mas
        // a tela mostra a leitura com idade enquanto renova.
        let fresca = ClimaCache::com_salvo(Some(clima.clone()));
        assert!(!fresca.precisa_buscar(1000 + CACHE_SECS - 1));
        assert!(fresca.precisa_buscar(1000 + CACHE_SECS));
        let velha = ClimaCache::com_salvo(Some(clima));
        assert!(velha.precisa_buscar(1000 + CACHE_SECS));
        assert!(velha.atual(1000 + CACHE_SECS).is_some());
    }
}
