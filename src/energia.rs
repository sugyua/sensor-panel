//! Conta de luz acumulada (item 2 da 1.1.0).
//! Integra a potencia ao longo do tempo e guarda agregados por
//! dia em consumo.json (arquivo leve, ao lado do exe). Ate a
//! 1.5.3 era a soma parcial CPU+GPU; da 1.5.4 em diante e o
//! total estimado do PC na tomada (formula_pc_desde_unix marca
//! a virada; o passado nao e reescrito). Comeca a contar da
//! instalacao: passado nao e inventado. Intervalo grande entre
//! amostras (PC desligado/dormindo, painel fechado) nao conta.

use std::collections::BTreeMap;

/// Teto do intervalo entre amostras que ainda conta como consumo.
/// Acima disso assume-se PC desligado/dormindo e nada e somado.
pub const MAX_GAP_SECS: f64 = 120.0;
/// Dias guardados no arquivo (poda os mais antigos).
pub const MAX_DAYS: usize = 400;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct EnergyLog {
    /// "AAAA-MM-DD" (data local) -> kWh somados naquele dia.
    pub dias: BTreeMap<String, f64>,
    /// Quando a contagem comecou (unix). 0 = ainda nao comecou.
    pub desde_unix: u64,
    pub atualizado_unix: u64,
    /// 1.5.4: quando a regua virou para o total estimado do PC
    /// (unix). 0 = arquivo antigo, ainda sem a virada registrada.
    pub formula_pc_desde_unix: u64,
}

/// Data civil (ano, mes, dia) a partir de dias desde 1970-01-01.
/// Algoritmo de Howard Hinnant, sem dependencia de calendario.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Dias desde 1970-01-01 para uma data civil (inverso do acima).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

pub fn date_key(y: i64, m: u32, d: u32) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

fn parse_date_key(key: &str) -> Option<(i64, u32, u32)> {
    let mut it = key.split('-');
    let y: i64 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    let d: u32 = it.next()?.parse().ok()?;
    if it.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some((y, m, d))
}

impl EnergyLog {
    /// Soma uma amostra: potencia media (W) durante dt segundos,
    /// creditada no dia local informado. Devolve true se contou.
    pub fn add_sample(&mut self, power_w: Option<f64>, dt_secs: f64, hoje: (i64, u32, u32), now_unix: u64) -> bool {
        let power = match power_w {
            Some(p) if p.is_finite() && p >= 0.0 => p,
            _ => return false,
        };
        if !(dt_secs > 0.0) || dt_secs > MAX_GAP_SECS {
            return false;
        }
        if self.desde_unix == 0 {
            self.desde_unix = now_unix;
        }
        let kwh = power / 1000.0 * dt_secs / 3600.0;
        *self.dias.entry(date_key(hoje.0, hoje.1, hoje.2)).or_insert(0.0) += kwh;
        self.atualizado_unix = now_unix;
        // Poda: mantem so os dias mais recentes.
        while self.dias.len() > MAX_DAYS {
            let oldest = self.dias.keys().next().cloned();
            match oldest {
                Some(k) => {
                    self.dias.remove(&k);
                }
                None => break,
            }
        }
        true
    }

    pub fn kwh_no_dia(&self, dia: (i64, u32, u32)) -> f64 {
        self.dias.get(&date_key(dia.0, dia.1, dia.2)).copied().unwrap_or(0.0)
    }

    /// Soma dos ultimos N dias incluindo hoje (semana = 7, mes = 30).
    pub fn kwh_ultimos_dias(&self, hoje: (i64, u32, u32), n: i64) -> f64 {
        let base = days_from_civil(hoje.0, hoje.1, hoje.2);
        (0..n)
            .map(|i| {
                let (y, m, d) = civil_from_days(base - i);
                self.kwh_no_dia((y, m, d))
            })
            .sum()
    }

    pub fn to_json(&self) -> String {
        let dias: Vec<String> = self
            .dias
            .iter()
            .map(|(k, v)| format!("\"{k}\":{v:.6}"))
            .collect();
        format!(
            "{{\"desde_unix\":{},\"atualizado_unix\":{},\"formula_pc_desde_unix\":{},\"dias\":{{{}}}}}\n",
            self.desde_unix,
            self.atualizado_unix,
            self.formula_pc_desde_unix,
            dias.join(",")
        )
    }

    /// Parser tolerante do nosso proprio arquivo: varre pares
    /// "AAAA-MM-DD": numero. Lixo = log vazio, nunca quebra.
    pub fn parse(text: &str) -> EnergyLog {
        let mut log = EnergyLog::default();
        log.desde_unix = scan_u64(text, "desde_unix");
        log.atualizado_unix = scan_u64(text, "atualizado_unix");
        log.formula_pc_desde_unix = scan_u64(text, "formula_pc_desde_unix");
        let bytes = text.as_bytes();
        let mut i = 0;
        while i + 12 < bytes.len() {
            if bytes[i] == b'"' {
                if let Some(key) = text.get(i + 1..i + 11) {
                    if parse_date_key(key).is_some() && text.as_bytes().get(i + 11) == Some(&b'"') {
                        let rest = text[i + 12..].trim_start_matches([':', ' ', '\t']);
                        let end = rest
                            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
                            .unwrap_or(rest.len());
                        if let Ok(v) = rest[..end].parse::<f64>() {
                            if v.is_finite() && v >= 0.0 {
                                log.dias.insert(key.to_string(), v);
                            }
                        }
                    }
                }
            }
            i += 1;
        }
        log
    }

    /// Serie dos ultimos 7 dias (mais antigo primeiro). Dia sem
    /// registro = None: a tela mostra a barra vazia/ausente, nunca
    /// um zero inventado como se tivesse medido.
    pub fn ultimos_7_dias(&self, hoje: (i64, u32, u32)) -> Vec<(String, Option<f64>)> {
        let base = days_from_civil(hoje.0, hoje.1, hoje.2);
        (0..7)
            .rev()
            .map(|atras| {
                let (y, m, d) = civil_from_days(base - atras);
                let chave = date_key(y, m, d);
                let valor = self.dias.get(&chave).copied();
                (chave, valor)
            })
            .collect()
    }

    /// Dias do mes calendario atual ate hoje, com o total do mes
    /// e a media por dia COM registro (dia sem dado nao entra na
    /// media nem vira zero medido).
    pub fn mes_calendario(
        &self,
        hoje: (i64, u32, u32),
    ) -> (Vec<(String, Option<f64>)>, f64, Option<f64>, usize) {
        let mut dias = Vec::new();
        let mut total = 0.0;
        let mut com_dado = 0usize;
        for d in 1..=hoje.2 {
            let chave = date_key(hoje.0, hoje.1, d);
            let valor = self.dias.get(&chave).copied();
            if let Some(v) = valor {
                total += v;
                com_dado += 1;
            }
            dias.push((chave, valor));
        }
        let media = if com_dado > 0 {
            Some(total / com_dado as f64)
        } else {
            None
        };
        (dias, total, media, com_dado)
    }

    fn serie_json(serie: &[(String, Option<f64>)]) -> String {
        let itens: Vec<String> = serie
            .iter()
            .map(|(data, valor)| {
                let v = valor
                    .map(|x| format!("{x:.6}"))
                    .unwrap_or_else(|| "null".into());
                format!("{{\"data\":\"{data}\",\"kwh\":{v}}}")
            })
            .collect();
        format!("[{}]", itens.join(","))
    }

    /// Resumo para a tela/celular: hoje/semana/mes (janelas de
    /// sempre) + grafico 1.8.0 (ultimos 7 dias e mes calendario,
    /// dia sem registro = null). O R$ quem calcula e a tela, com
    /// a tarifa da config.
    pub fn summary_json(&self, hoje: (i64, u32, u32)) -> String {
        let (dias_mes, total_mes, media_mes, dias_com_dado) = self.mes_calendario(hoje);
        let media = media_mes
            .map(|x| format!("{x:.6}"))
            .unwrap_or_else(|| "null".into());
        format!(
            "{{\"hoje_kwh\":{:.6},\"semana_kwh\":{:.6},\"mes_kwh\":{:.6},\"desde_unix\":{},\"formula_pc_desde_unix\":{},\"ultimos_7_dias\":{},\"dias_mes\":{},\"mes_calendario_kwh\":{:.6},\"mes_media_dia_kwh\":{},\"mes_dias_com_dado\":{}}}",
            self.kwh_no_dia(hoje),
            self.kwh_ultimos_dias(hoje, 7),
            self.kwh_ultimos_dias(hoje, 30),
            self.desde_unix,
            self.formula_pc_desde_unix,
            Self::serie_json(&self.ultimos_7_dias(hoje)),
            Self::serie_json(&dias_mes),
            total_mes,
            media,
            dias_com_dado
        )
    }
}

fn scan_u64(text: &str, key: &str) -> u64 {
    let pat = format!("\"{key}\"");
    let Some(at) = text.find(&pat) else { return 0 };
    let rest = text[at + pat.len()..].trim_start_matches([':', ' ', '\t']);
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    rest[..end].parse().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datas_ida_e_volta() {
        for (y, m, d) in [(1970, 1, 1), (2026, 12, 25), (2024, 2, 29), (2000, 3, 1), (1999, 9, 29)] {
            assert_eq!(civil_from_days(days_from_civil(y, m, d)), (y, m, d));
        }
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
    }

    #[test]
    fn soma_amostras_e_ignora_buraco() {
        let mut log = EnergyLog::default();
        // 200 W por 1h em amostras de 60s = 0,2 kWh.
        for i in 0..60 {
            assert!(log.add_sample(Some(200.0), 60.0, (2026, 12, 25), 1000 + i * 60));
        }
        assert!((log.kwh_no_dia((2026, 12, 25)) - 0.2).abs() < 1e-9);
        assert_eq!(log.desde_unix, 1000);
        // Buraco de 1h (PC desligado) nao inventa consumo.
        assert!(!log.add_sample(Some(200.0), 3600.0, (2026, 12, 25), 9999));
        // Sem fonte de potencia nao conta.
        assert!(!log.add_sample(None, 60.0, (2026, 12, 25), 9999));
        assert!((log.kwh_no_dia((2026, 12, 25)) - 0.2).abs() < 1e-9);
    }

    #[test]
    fn semana_e_mes_somam_janelas() {
        let mut log = EnergyLog::default();
        // 1 kWh hoje, 2 kWh ha 3 dias, 4 kWh ha 10 dias, 8 kWh ha 40 dias.
        let hoje = (2026, 12, 25);
        let base = days_from_civil(hoje.0, hoje.1, hoje.2);
        for (atras, kwh) in [(0, 1.0), (3, 2.0), (10, 4.0), (40, 8.0)] {
            let (y, m, d) = civil_from_days(base - atras);
            log.dias.insert(date_key(y, m, d), kwh);
        }
        assert_eq!(log.kwh_no_dia(hoje), 1.0);
        assert_eq!(log.kwh_ultimos_dias(hoje, 7), 3.0);
        assert_eq!(log.kwh_ultimos_dias(hoje, 30), 7.0);
    }

    #[test]
    fn arquivo_ida_e_volta_e_lixo() {
        let mut log = EnergyLog::default();
        log.add_sample(Some(150.0), 60.0, (2026, 12, 25), 12345);
        let back = EnergyLog::parse(&log.to_json());
        assert_eq!(back.desde_unix, 12345);
        assert!((back.kwh_no_dia((2026, 12, 25)) - log.kwh_no_dia((2026, 12, 25))).abs() < 1e-6);
        assert_eq!(EnergyLog::parse("nada a ver"), EnergyLog::default());
        assert_eq!(EnergyLog::parse(""), EnergyLog::default());
    }

    #[test]
    fn grafico_7_dias_e_mes_sem_inventar_dia() {
        let mut log = EnergyLog::default();
        log.dias.insert("2026-12-01".into(), 2.0);
        log.dias.insert("2026-12-25".into(), 1.0);
        log.dias.insert("2026-12-27".into(), 3.0);
        let serie = log.ultimos_7_dias((2026, 12, 27));
        assert_eq!(serie.len(), 7);
        assert_eq!(serie[0], ("2026-12-21".into(), None));
        assert_eq!(serie[4], ("2026-12-25".into(), Some(1.0)));
        assert_eq!(serie[6], ("2026-12-27".into(), Some(3.0)));
        let (dias_mes, total, media, com_dado) = log.mes_calendario((2026, 12, 27));
        assert_eq!(dias_mes.len(), 27);
        assert_eq!(total, 6.0);
        assert_eq!(com_dado, 3);
        assert_eq!(media, Some(2.0)); // media dos dias com registro
        let j = log.summary_json((2026, 12, 27));
        assert!(j.contains("\"ultimos_7_dias\""), "{j}");
        assert!(j.contains("{\"data\":\"2026-12-21\",\"kwh\":null}"), "{j}");
        assert!(j.contains("\"mes_calendario_kwh\":6.000000"), "{j}");
        assert!(j.contains("\"mes_media_dia_kwh\":2.000000"), "{j}");
        // Mes sem nenhum registro: media null, nao zero inventado.
        let (_, total0, media0, com0) = EnergyLog::default().mes_calendario((2026, 12, 27));
        assert_eq!((total0, media0, com0), (0.0, None, 0));
    }
}
