//! Saude dos discos (1.9.0 item 9): espaco livre por disco com
//! tendencia de enchimento a partir de registros diarios proprios
//! (`discos-historico.json` ao lado do exe, comeca a registrar na
//! 1.9.0). Tendencia so com dias suficientes (>= 3 registros em
//! >= 2 dias de intervalo); antes disso a tela diz "coletando
//! dados" — projecao nenhuma e inventada. Aviso quando a projecao
//! enche dentro do limite editavel (dias), integrado aos alertas
//! do item 6 sem ligar nada sozinho.

use crate::alerta::Alerta;
use crate::{cfg_num, cfg_str, json_escape, percent_used, DiskInfo};

const GIB: f64 = 1_073_741_824.0;
/// Minimo para projetar: 3 registros diarios cobrindo 2+ dias.
pub const MIN_REGISTROS: usize = 3;
pub const MIN_INTERVALO_DIAS: f64 = 2.0;
/// Consumo abaixo disso e ruido, nao tendencia de enchimento.
pub const MIN_GB_DIA: f64 = 0.05;

#[derive(Debug, Clone, PartialEq)]
pub struct RegistroDisco {
    pub mount: String,
    /// Data local "AAAA-MM-DD" do registro (1 por dia por disco;
    /// o do dia e atualizado com a leitura mais recente).
    pub data: String,
    pub livre_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SaudeDisco {
    pub mount: String,
    pub livre_gib: f64,
    pub total_gib: f64,
    pub usado_percent: f64,
    pub registros: usize,
    /// GB consumidos por dia (positivo = enchendo), quando ha
    /// dados suficientes. None = coletando dados.
    pub gb_por_dia: Option<f64>,
    /// Dias ate encher no ritmo atual. None = sem tendencia de
    /// enchimento ou ainda coletando.
    pub dias_para_encher: Option<f64>,
}

fn dias_desde_epoch(data: &str) -> Option<i64> {
    // Civil -> dias (algoritmo de Howard Hinnant), sem crate.
    let mut partes = data.split('-');
    let ano: i64 = partes.next()?.parse().ok()?;
    let mes: i64 = partes.next()?.parse().ok()?;
    let dia: i64 = partes.next()?.parse().ok()?;
    if !(1..=12).contains(&mes) || !(1..=31).contains(&dia) {
        return None;
    }
    let y = if mes <= 2 { ano - 1 } else { ano };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (mes + 9) % 12;
    let doy = (153 * mp + 2) / 5 + dia - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// Registra a leitura de hoje (substitui a do mesmo dia/disco) e
/// poda registros com mais de 90 dias. Devolve true se mudou.
pub fn registrar(
    registros: &mut Vec<RegistroDisco>,
    discos: &[DiskInfo],
    hoje: &str,
) -> bool {
    let Some(hoje_dias) = dias_desde_epoch(hoje) else { return false };
    let mut mudou = false;
    for d in discos {
        if d.total_bytes == 0 {
            continue;
        }
        let novo = RegistroDisco {
            mount: d.mount.clone(),
            data: hoje.to_string(),
            livre_bytes: d.free_bytes,
            total_bytes: d.total_bytes,
        };
        if let Some(existente) = registros
            .iter_mut()
            .find(|r| r.mount == novo.mount && r.data == novo.data)
        {
            if existente.livre_bytes != novo.livre_bytes
                || existente.total_bytes != novo.total_bytes
            {
                *existente = novo;
                mudou = true;
            }
        } else {
            registros.push(novo);
            mudou = true;
        }
    }
    let antes = registros.len();
    registros.retain(|r| {
        dias_desde_epoch(&r.data)
            .map(|d| hoje_dias - d <= 90)
            .unwrap_or(false)
    });
    if registros.len() != antes {
        mudou = true;
    }
    registros.sort_by(|a, b| a.mount.cmp(&b.mount).then(a.data.cmp(&b.data)));
    mudou
}

/// Tendencia por regressao linear simples do espaco livre x dia.
/// Devolve (gb_por_dia consumidos, dias_para_encher).
pub fn tendencia(registros: &[RegistroDisco], mount: &str) -> Option<(f64, Option<f64>)> {
    let mut pontos: Vec<(f64, f64)> = registros
        .iter()
        .filter(|r| r.mount == mount)
        .filter_map(|r| {
            dias_desde_epoch(&r.data)
                .map(|d| (d as f64, r.livre_bytes as f64 / GIB))
        })
        .collect();
    if pontos.len() < MIN_REGISTROS {
        return None;
    }
    pontos.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let intervalo = pontos.last().unwrap().0 - pontos.first().unwrap().0;
    if intervalo < MIN_INTERVALO_DIAS {
        return None;
    }
    let n = pontos.len() as f64;
    let media_x = pontos.iter().map(|p| p.0).sum::<f64>() / n;
    let media_y = pontos.iter().map(|p| p.1).sum::<f64>() / n;
    let numerador: f64 = pontos.iter().map(|p| (p.0 - media_x) * (p.1 - media_y)).sum();
    let denominador: f64 = pontos.iter().map(|p| (p.0 - media_x).powi(2)).sum();
    if denominador <= 0.0 {
        return None;
    }
    let inclinacao = numerador / denominador; // GiB livres por dia
    let gb_por_dia = -inclinacao;
    let livre_atual = pontos.last().unwrap().1;
    let dias = if gb_por_dia >= MIN_GB_DIA {
        Some(livre_atual / gb_por_dia)
    } else {
        None
    };
    Some((gb_por_dia, dias))
}

pub fn saude(registros: &[RegistroDisco], discos: &[DiskInfo]) -> Vec<SaudeDisco> {
    discos
        .iter()
        .filter(|d| d.total_bytes > 0)
        .map(|d| {
            let (gb_por_dia, dias) = match tendencia(registros, &d.mount) {
                Some((gb, dias)) => (Some(gb), dias),
                None => (None, None),
            };
            SaudeDisco {
                mount: d.mount.clone(),
                livre_gib: d.free_bytes as f64 / GIB,
                total_gib: d.total_bytes as f64 / GIB,
                usado_percent: percent_used(
                    d.total_bytes.saturating_sub(d.free_bytes),
                    d.total_bytes,
                ),
                registros: registros.iter().filter(|r| r.mount == d.mount).count(),
                gb_por_dia,
                dias_para_encher: dias,
            }
        })
        .collect()
}

/// Alertas de tendencia (item 9 integrando o item 6): disco que
/// enche dentro do limite de dias. Par (alerta, normalizou) no
/// mesmo formato do AlertState (anti-spam com rearme).
pub fn alertas_tendencia(
    saude_discos: &[SaudeDisco],
    aviso_dias: u32,
) -> Vec<(Alerta, bool)> {
    saude_discos
        .iter()
        .filter_map(|d| {
            let dias = d.dias_para_encher?;
            let limite = aviso_dias as f64;
            let mut alerta = Alerta {
                chave: format!("disco-tendencia-{}", d.mount),
                titulo: "Sensor Panel: disco enchendo".into(),
                mensagem: format!(
                    "Disco {} enche em ~{:.0} dias no ritmo atual ({:.1} GB/dia, {:.1} GB livres; aviso a partir de {} dias).",
                    d.mount.trim_end_matches('\\'),
                    dias,
                    d.gb_por_dia.unwrap_or(0.0),
                    d.livre_gib,
                    aviso_dias
                ),
            };
            if dias > limite {
                alerta.mensagem.clear();
            }
            // Rearma quando a projecao folga 25% alem do limite.
            Some((alerta, dias > limite * 1.25))
        })
        .collect()
}

pub fn parse_registros(text: &str) -> Vec<RegistroDisco> {
    let mut registros = Vec::new();
    let mut resto = text;
    while let Some(at) = resto.find('{') {
        let trecho = &resto[at..];
        let fim = trecho.find('}').unwrap_or(trecho.len());
        let objeto = &trecho[..fim];
        if let (Some(mount), Some(data)) =
            (cfg_str(objeto, "mount"), cfg_str(objeto, "data"))
        {
            if dias_desde_epoch(&data).is_some() {
                registros.push(RegistroDisco {
                    mount,
                    data,
                    livre_bytes: cfg_num(objeto, "livre_bytes").unwrap_or(0.0) as u64,
                    total_bytes: cfg_num(objeto, "total_bytes").unwrap_or(0.0) as u64,
                });
            }
        }
        let avanco = fim.min(trecho.len()).max(1);
        resto = &trecho[avanco..];
        if resto.is_empty() {
            break;
        }
    }
    registros
}

pub fn registros_json(registros: &[RegistroDisco]) -> String {
    let itens: Vec<String> = registros
        .iter()
        .map(|r| {
            format!(
                "{{\"mount\":\"{}\",\"data\":\"{}\",\"livre_bytes\":{},\"total_bytes\":{}}}",
                json_escape(&r.mount),
                json_escape(&r.data),
                r.livre_bytes,
                r.total_bytes
            )
        })
        .collect();
    format!("{{\"registros\":[{}]}}\n", itens.join(","))
}

pub fn saude_json(saude_discos: &[SaudeDisco], aviso_dias: u32) -> String {
    let opt = |v: Option<f64>| {
        v.map(|n| format!("{n:.2}")).unwrap_or_else(|| "null".into())
    };
    let itens: Vec<String> = saude_discos
        .iter()
        .map(|d| {
            format!(
                "{{\"mount\":\"{}\",\"livre_gib\":{:.1},\"total_gib\":{:.1},\"usado_percent\":{:.1},\"registros\":{},\"gb_por_dia\":{},\"dias_para_encher\":{}}}",
                json_escape(&d.mount),
                d.livre_gib,
                d.total_gib,
                d.usado_percent,
                d.registros,
                opt(d.gb_por_dia),
                opt(d.dias_para_encher)
            )
        })
        .collect();
    format!(
        "{{\"aviso_dias\":{},\"discos\":[{}]}}\n",
        aviso_dias,
        itens.join(",")
    )
}

/// Temperaturas gravadas pela tarefa agendada elevada
/// (`temperaturas-discos.json` ao lado do exe, 2.1.1): disco SATA
/// como o E: (WD Blue) nao responde ao descritor de temperatura
/// nem ao SMART sem admin, e o painel roda sem elevacao. A tarefa
/// (helper `temperaturas-discos.cmd`, /rl highest, sem UAC por
/// execucao) le o contador de confiabilidade do Windows e grava
/// `{"gerado_em":<unix>,"discos":{"<PhysicalDriveN>":<celsius>}}`.
/// Devolve pares (numero do disco fisico, celsius plausivel).
pub fn parse_temperaturas(text: &str) -> Vec<(u32, f64)> {
    let Some(inicio) = text.find("\"discos\"") else {
        return Vec::new();
    };
    let resto = &text[inicio..];
    let mut pares = Vec::new();
    let bytes = resto.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            // Chave numerica entre aspas seguida de ':' e do valor.
            let fim_chave = resto[i + 1..].find('"').map(|p| i + 1 + p);
            if let Some(fim) = fim_chave {
                if let Ok(n) = resto[i + 1..fim].parse::<u32>() {
                    let depois = resto[fim + 1..].trim_start();
                    if let Some(valor) = depois.strip_prefix(':') {
                        let valor = valor.trim_start();
                        let fim_valor = valor
                            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                            .unwrap_or(valor.len());
                        if let Ok(t) = valor[..fim_valor].parse::<f64>() {
                            if (1.0..=100.0).contains(&t) {
                                pares.push((n, t));
                            }
                        }
                    }
                }
                i = fim + 1;
                continue;
            }
        }
        i += 1;
    }
    pares
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disco(mount: &str, livre_gib: f64) -> DiskInfo {
        DiskInfo {
            mount: mount.into(),
            total_bytes: (500.0 * GIB) as u64,
            free_bytes: (livre_gib * GIB) as u64,
            temperature_c: None,
            physical_disk: None,
            model: None,
        }
    }

    #[test]
    fn tendencia_so_com_dias_suficientes() {
        let mut registros = Vec::new();
        registrar(&mut registros, &[disco("C:\\", 100.0)], "2026-12-25");
        registrar(&mut registros, &[disco("C:\\", 98.0)], "2026-12-26");
        // 2 registros: coletando dados, sem projecao.
        assert_eq!(tendencia(&registros, "C:\\"), None);
        registrar(&mut registros, &[disco("C:\\", 96.0)], "2026-12-27");
        let (gb_dia, dias) = tendencia(&registros, "C:\\").unwrap();
        assert!((gb_dia - 2.0).abs() < 0.01, "{gb_dia}");
        assert!((dias.unwrap() - 48.0).abs() < 0.5);
        // Mesmo dia atualiza, nao duplica.
        registrar(&mut registros, &[disco("C:\\", 95.0)], "2026-12-27");
        assert_eq!(registros.len(), 3);
    }

    #[test]
    fn disco_estavel_nao_projeta_enchimento() {
        let mut registros = Vec::new();
        for (data, livre) in [("2026-12-25", 100.0), ("2026-12-26", 100.0), ("2026-12-27", 100.0)] {
            registrar(&mut registros, &[disco("D:\\", livre)], data);
        }
        let (_, dias) = tendencia(&registros, "D:\\").unwrap();
        assert_eq!(dias, None);
    }

    #[test]
    fn alerta_tendencia_respeita_limite_e_rearma() {
        let saude = vec![SaudeDisco {
            mount: "C:\\".into(),
            livre_gib: 20.0,
            total_gib: 500.0,
            usado_percent: 96.0,
            registros: 5,
            gb_por_dia: Some(2.0),
            dias_para_encher: Some(10.0),
        }];
        let alertas = alertas_tendencia(&saude, 30);
        assert_eq!(alertas.len(), 1);
        assert!(!alertas[0].0.mensagem.is_empty());
        assert!(!alertas[0].1);
        let alertas = alertas_tendencia(&saude, 5);
        assert!(alertas[0].0.mensagem.is_empty());
        assert!(alertas[0].1); // 10 > 5*1.25: normalizou
    }

    #[test]
    fn temperaturas_do_arquivo_da_tarefa() {
        let json = "{\"gerado_em\":1735689600,\"discos\":{\"0\":44,\"1\":33,\"3\":40}}";
        assert_eq!(
            parse_temperaturas(json),
            vec![(0, 44.0), (1, 33.0), (3, 40.0)]
        );
        // Valor implausivel e lixo nao viram leitura.
        assert_eq!(parse_temperaturas("{\"discos\":{\"0\":0,\"2\":999}}"), vec![]);
        assert_eq!(parse_temperaturas("sem json"), vec![]);
        assert_eq!(parse_temperaturas(""), vec![]);
    }

    #[test]
    fn registros_roundtrip() {
        let mut registros = Vec::new();
        registrar(&mut registros, &[disco("C:\\", 100.0)], "2026-12-27");
        let json = registros_json(&registros);
        assert_eq!(parse_registros(&json), registros);
    }
}
