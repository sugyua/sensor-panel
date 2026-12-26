//! Clima da tela de descanso (1.4.0 item 10): Open-Meteo, gratis e
//! sem chave. Coordenadas aproximadas da Penha Circular/Rio de
//! Janeiro (-22.84, -43.28, centro do bairro, nao o endereco dele).
//! Cache de 30 min; sem rede = sem clima (a tela esconde a linha,
//! resto funciona, nenhum numero inventado). A busca so acontece
//! quando a tela de descanso esta visivel (a interface pede).

use crate::{cfg_num, json_escape};

pub const LATITUDE: f64 = -22.84;
pub const LONGITUDE: f64 = -43.28;
pub const URL: &str = "https://api.open-meteo.com/v1/forecast?latitude=-22.84&longitude=-43.28&current=temperature_2m,relative_humidity_2m,apparent_temperature,weather_code&timezone=America%2FSao_Paulo";
/// Validade de uma leitura boa.
pub const CACHE_SECS: u64 = 1800;
/// Depois de uma falha (sem rede/429), espera antes de tentar de
/// novo: nao martela o servico nem trava a tela.
pub const FALHA_CACHE_SECS: u64 = 300;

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

impl Clima {
    pub fn to_json(&self) -> String {
        let opt = |v: Option<f64>| match v {
            Some(x) => format!("{x:.1}"),
            None => "null".to_string(),
        };
        format!(
            "{{\"temperatura_c\":{:.1},\"sensacao_c\":{},\"umidade_percent\":{},\"codigo\":{},\"descricao\":\"{}\",\"local\":\"Penha Circular, Rio de Janeiro\",\"atualizado_unix\":{}}}",
            self.temperatura_c,
            opt(self.sensacao_c),
            opt(self.umidade_percent),
            self.codigo,
            json_escape(descricao(self.codigo)),
            self.atualizado_unix,
        )
    }
}

/// Cache com relogio injetado (unix) para testar sem rede: leitura
/// boa vale 30 min; falha vale 5 min e mantem a ultima leitura boa
/// enquanto ela tiver menos de 30 min (depois some, sem inventar).
#[derive(Debug, Default)]
pub struct ClimaCache {
    valor: Option<Clima>,
    ultima_tentativa_unix: Option<u64>,
    ultima_falha: bool,
}

impl ClimaCache {
    pub fn precisa_buscar(&self, agora_unix: u64) -> bool {
        match self.ultima_tentativa_unix {
            None => true,
            Some(t) => {
                let validade = if self.ultima_falha { FALHA_CACHE_SECS } else { CACHE_SECS };
                agora_unix.saturating_sub(t) >= validade
            }
        }
    }

    pub fn registrar(&mut self, resultado: Option<Clima>, agora_unix: u64) {
        self.ultima_tentativa_unix = Some(agora_unix);
        match resultado {
            Some(clima) => {
                self.valor = Some(clima);
                self.ultima_falha = false;
            }
            None => {
                self.ultima_falha = true;
            }
        }
    }

    /// Leitura para a tela: so devolve se tiver menos de 30 min.
    pub fn atual(&self, agora_unix: u64) -> Option<Clima> {
        self.valor
            .clone()
            .filter(|c| agora_unix.saturating_sub(c.atualizado_unix) < CACHE_SECS)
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
    fn cache_30_min_e_falha_5_min() {
        let mut cache = ClimaCache::default();
        assert!(cache.precisa_buscar(0));
        assert_eq!(cache.atual(0), None); // sem rede ainda: sem clima
        let clima = parse_open_meteo(RESPOSTA, 1000).unwrap();
        cache.registrar(Some(clima), 1000);
        assert!(!cache.precisa_buscar(1000 + CACHE_SECS - 1));
        assert!(cache.precisa_buscar(1000 + CACHE_SECS));
        assert!(cache.atual(1000 + CACHE_SECS - 1).is_some());
        // Leitura velha some em vez de fingir clima atual.
        assert_eq!(cache.atual(1000 + CACHE_SECS), None);
        // Falha: tenta de novo so depois de 5 min.
        cache.registrar(None, 5000);
        assert!(!cache.precisa_buscar(5000 + FALHA_CACHE_SECS - 1));
        assert!(cache.precisa_buscar(5000 + FALHA_CACHE_SECS));
    }
}
