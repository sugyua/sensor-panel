//! Perfis por jogo (1.9.0 item 8): layout do modo jogo e limites
//! de alerta automaticos por jogo detectado. Guardados em
//! `perfis-jogos.json` ao lado do exe; jogo sem perfil usa o
//! padrao da config (layouts existentes intactos). Criar perfil
//! a partir do jogo atual e 1 clique nas Configuracoes/celular.

use crate::alerta::LimitesAlerta;
use crate::{cfg_num, cfg_str, json_escape};

pub const LAYOUTS: [&str; 4] = ["3cartoes", "fps", "fps-gpu", "completo"];

#[derive(Debug, Clone, PartialEq)]
pub struct PerfilJogo {
    pub jogo: String,
    pub layout: String,
    pub alerta_temp_c: f64,
    pub alerta_vram_percent: f64,
    pub alerta_disco_percent: f64,
}

impl PerfilJogo {
    pub fn normalizar(mut self) -> Option<Self> {
        self.jogo = self.jogo.trim().chars().take(120).collect();
        if self.jogo.is_empty() {
            return None;
        }
        if !LAYOUTS.contains(&self.layout.as_str()) {
            self.layout = "3cartoes".into();
        }
        self.alerta_temp_c = self.alerta_temp_c.clamp(50.0, 110.0);
        self.alerta_vram_percent = self.alerta_vram_percent.clamp(50.0, 100.0);
        self.alerta_disco_percent = self.alerta_disco_percent.clamp(50.0, 100.0);
        Some(self)
    }
    pub fn limites(&self) -> LimitesAlerta {
        LimitesAlerta {
            temp_c: self.alerta_temp_c,
            vram_percent: self.alerta_vram_percent,
            disco_percent: self.alerta_disco_percent,
        }
    }
}

/// Chave de comparacao: sem .exe, minusculas, espacos aparados.
/// "coroq-engine.exe" e "Coroq-Engine" sao o mesmo jogo.
pub fn chave_jogo(nome: &str) -> String {
    let nome = nome.trim();
    let nome = nome
        .strip_suffix(".exe")
        .or_else(|| nome.strip_suffix(".EXE"))
        .unwrap_or(nome);
    nome.trim().to_lowercase()
}

pub fn perfil_para<'a>(perfis: &'a [PerfilJogo], jogo: &str) -> Option<&'a PerfilJogo> {
    let chave = chave_jogo(jogo);
    if chave.is_empty() {
        return None;
    }
    perfis.iter().find(|p| chave_jogo(&p.jogo) == chave)
}

/// Insere ou substitui o perfil do jogo (1 clique "criar do jogo
/// atual" nao duplica). Devolve false se o perfil for invalido.
pub fn upsert(perfis: &mut Vec<PerfilJogo>, perfil: PerfilJogo) -> bool {
    let Some(perfil) = perfil.normalizar() else { return false };
    let chave = chave_jogo(&perfil.jogo);
    if let Some(existente) = perfis.iter_mut().find(|p| chave_jogo(&p.jogo) == chave) {
        *existente = perfil;
    } else {
        perfis.push(perfil);
    }
    perfis.sort_by(|a, b| chave_jogo(&a.jogo).cmp(&chave_jogo(&b.jogo)));
    perfis.truncate(50);
    true
}

pub fn remover(perfis: &mut Vec<PerfilJogo>, jogo: &str) -> bool {
    let chave = chave_jogo(jogo);
    let antes = perfis.len();
    perfis.retain(|p| chave_jogo(&p.jogo) != chave);
    perfis.len() != antes
}

/// Parser tolerante do perfis-jogos.json (lista de objetos).
/// Objeto sem jogo e ignorado; campo ausente cai no padrao.
pub fn parse_perfis(text: &str) -> Vec<PerfilJogo> {
    let mut perfis = Vec::new();
    let mut resto = text;
    while let Some(at) = resto.find('{') {
        let trecho = &resto[at..];
        let fim = trecho.find('}').unwrap_or(trecho.len());
        let objeto = &trecho[..fim];
        if let Some(jogo) = cfg_str(objeto, "jogo") {
            let perfil = PerfilJogo {
                jogo,
                layout: cfg_str(objeto, "layout").unwrap_or_else(|| "3cartoes".into()),
                alerta_temp_c: cfg_num(objeto, "alerta_temp_c").unwrap_or(85.0),
                alerta_vram_percent: cfg_num(objeto, "alerta_vram_percent").unwrap_or(95.0),
                alerta_disco_percent: cfg_num(objeto, "alerta_disco_percent").unwrap_or(92.0),
            };
            upsert(&mut perfis, perfil);
        }
        let avanco = fim.min(trecho.len()).max(1);
        resto = &trecho[avanco..];
        if resto.is_empty() {
            break;
        }
    }
    perfis
}

pub fn perfis_json(perfis: &[PerfilJogo], jogo_atual: Option<&str>) -> String {
    let itens: Vec<String> = perfis
        .iter()
        .map(|p| {
            format!(
                "{{\"jogo\":\"{}\",\"layout\":\"{}\",\"alerta_temp_c\":{},\"alerta_vram_percent\":{},\"alerta_disco_percent\":{}}}",
                json_escape(&p.jogo),
                json_escape(&p.layout),
                p.alerta_temp_c,
                p.alerta_vram_percent,
                p.alerta_disco_percent
            )
        })
        .collect();
    format!(
        "{{\"jogo_atual\":{},\"perfis\":[{}]}}\n",
        jogo_atual
            .map(|j| format!("\"{}\"", json_escape(j)))
            .unwrap_or_else(|| "null".into()),
        itens.join(",")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn perfil(jogo: &str, layout: &str) -> PerfilJogo {
        PerfilJogo {
            jogo: jogo.into(),
            layout: layout.into(),
            alerta_temp_c: 90.0,
            alerta_vram_percent: 97.0,
            alerta_disco_percent: 95.0,
        }
    }

    #[test]
    fn perfil_casa_sem_exe_e_sem_caixa() {
        let mut perfis = Vec::new();
        assert!(upsert(&mut perfis, perfil("coroq-engine.exe", "fps")));
        assert_eq!(perfil_para(&perfis, "Coroq-Engine").unwrap().layout, "fps");
        assert!(perfil_para(&perfis, "outro-jogo").is_none());
        // Upsert nao duplica; layout invalido cai no padrao.
        assert!(upsert(&mut perfis, perfil("COROQ-ENGINE", "inventado")));
        assert_eq!(perfis.len(), 1);
        assert_eq!(perfis[0].layout, "3cartoes");
        assert!(remover(&mut perfis, "coroq-engine.exe"));
        assert!(perfis.is_empty());
    }

    #[test]
    fn parse_e_json_roundtrip() {
        let texto = r#"[{"jogo":"jogo-a.exe","layout":"completo","alerta_temp_c":88,"alerta_vram_percent":96,"alerta_disco_percent":90},{"layout":"fps"}]"#;
        let perfis = parse_perfis(texto);
        assert_eq!(perfis.len(), 1);
        assert_eq!(perfis[0].alerta_temp_c, 88.0);
        let json = perfis_json(&perfis, Some("jogo-a.exe"));
        assert_eq!(parse_perfis(&json), perfis);
        assert!(json.contains("\"jogo_atual\":\"jogo-a.exe\""));
    }
}
