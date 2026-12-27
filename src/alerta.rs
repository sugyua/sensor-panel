//! Alerta no celular (item 9 da 1.1.0), via ntfy (sem conta, sem
//! custo). Desligado por padrao; ao ligar, o painel gera um topico
//! aleatorio guardado so no config.json do PC (nunca no repo) e a
//! tela mostra o QR para assinar no telefone. O aviso sai pela
//! internet para ntfy.sh — isso fica escrito na tela.
//!
//! Alertas: temperatura critica (>= 85 C, mesmo limite do cartao
//! que pisca) e disco quase cheio (>= 92% usado). Anti-spam: cada
//! alerta dispara uma vez por episodio e so repete apos o cooldown
//! se a condicao continuar; normalizou, o episodio zera.

use crate::{percent_used, Snapshot};
use std::collections::HashMap;

pub const TEMP_CRITICA_C: f64 = 85.0;
pub const TEMP_NORMALIZA_C: f64 = 80.0;
pub const DISCO_CRITICO_PERCENT: f64 = 92.0;
pub const DISCO_NORMALIZA_PERCENT: f64 = 90.0;
pub const COOLDOWN_SECS: u64 = 30 * 60;

#[derive(Debug, Clone, PartialEq)]
pub struct Alerta {
    pub chave: String, // identidade do episodio (anti-spam)
    pub titulo: String,
    pub mensagem: String,
}

#[derive(Debug, Default)]
pub struct AlertState {
    /// chave -> unix do ultimo envio neste episodio.
    enviados: HashMap<String, u64>,
}

impl AlertState {
    /// Avalia o snapshot e devolve os alertas que devem ser
    /// enviados agora (ja com anti-spam aplicado). `ligado` falso
    /// ou topico vazio = nenhum alerta, e o estado nao acumula.
    pub fn avaliar(&mut self, s: &Snapshot, ligado: bool, now_unix: u64) -> Vec<Alerta> {
        if !ligado {
            self.enviados.clear();
            return Vec::new();
        }
        let mut candidatos: Vec<(Alerta, bool)> = Vec::new(); // (alerta, normalizou)
        if let Some(t) = s.cpu_temperature_c {
            candidatos.push((
                Alerta {
                    chave: "temp-cpu".into(),
                    titulo: "Sensor Panel: CPU quente".into(),
                    mensagem: format!("Temperatura da CPU em {t:.0}°C (crítico a partir de 85°C)."),
                },
                t < TEMP_NORMALIZA_C,
            ));
            // So vira candidato de envio se estiver critica; abaixo
            // disso o par serve apenas para normalizar o episodio.
            if t < TEMP_CRITICA_C {
                candidatos.last_mut().unwrap().0.mensagem.clear();
            }
        }
        if let Some(g) = &s.gpu {
            if let Some(t) = g.temperature_c {
                let mut a = Alerta {
                    chave: "temp-gpu".into(),
                    titulo: "Sensor Panel: GPU quente".into(),
                    mensagem: format!("Temperatura da GPU em {t:.0}°C (crítico a partir de 85°C)."),
                };
                if t < TEMP_CRITICA_C {
                    a.mensagem.clear();
                }
                candidatos.push((a, t < TEMP_NORMALIZA_C));
            }
        }
        for d in &s.disks {
            let usado = percent_used(d.total_bytes.saturating_sub(d.free_bytes), d.total_bytes);
            let livre_gb = d.free_bytes as f64 / 1_073_741_824.0;
            let mut a = Alerta {
                chave: format!("disco-{}", d.mount),
                titulo: "Sensor Panel: disco quase cheio".into(),
                mensagem: format!(
                    "Disco {} com {usado:.0}% usado ({livre_gb:.1} GB livres).",
                    d.mount.trim_end_matches('\\')
                ),
            };
            if usado < DISCO_CRITICO_PERCENT {
                a.mensagem.clear();
            }
            candidatos.push((a, usado < DISCO_NORMALIZA_PERCENT));
        }

        let mut enviar = Vec::new();
        for (alerta, normalizou) in candidatos {
            if normalizou {
                self.enviados.remove(&alerta.chave);
                continue;
            }
            if alerta.mensagem.is_empty() {
                continue; // zona morta entre normalizar e critico
            }
            match self.enviados.get(&alerta.chave) {
                Some(&ultimo) if now_unix.saturating_sub(ultimo) < COOLDOWN_SECS => {}
                _ => {
                    self.enviados.insert(alerta.chave.clone(), now_unix);
                    enviar.push(alerta);
                }
            }
        }
        enviar
    }
}

/// URL de assinatura do topico (o QR da tela leva para ca; ele
/// assina no app ntfy do telefone). Topico e segredo: so no PC dele.
pub fn url_assinatura(topico: &str) -> String {
    format!("https://ntfy.sh/{topico}")
}

/// Envia um alerta para o topico. Devolve erro legivel se falhar.
pub fn enviar(topico: &str, alerta: &Alerta) -> Result<(), String> {
    if topico.trim().is_empty() {
        return Err("topico de alerta vazio".into());
    }
    crate::atualizacao::http_post_text(
        &url_assinatura(topico.trim()),
        &alerta.mensagem,
        &[
            ("Title", &alerta.titulo),
            ("Priority", "high"),
            ("Tags", "warning"),
        ],
    )
}

/// Topico aleatorio legivel: "sensor-panel-" + 16 hex. Gerado no PC
/// dele ao ligar o recurso; quem tem o topico recebe os alertas,
/// por isso ele nao vai para o repo nem para print.
pub fn gerar_topico() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut x = (nanos as u64) ^ ((std::process::id() as u64) << 21) ^ 0x9e37_79b9_7f4a_7c15;
    let mut hex = String::new();
    for _ in 0..4 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        hex.push_str(&format!("{:04x}", (x >> 16) & 0xffff));
    }
    format!("sensor-panel-{hex}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DiskInfo, FpsInfo, GpuInfo};

    fn snapshot(cpu_t: Option<f64>, gpu_t: Option<f64>, disco_usado_percent: f64) -> Snapshot {
        let total = 1_000_000_000_000u64;
        let free = (total as f64 * (1.0 - disco_usado_percent / 100.0)) as u64;
        Snapshot {
            cpu_name: "CPU".into(),
            cpu_percent: 10.0,
            cpu_cores: 12,
            cpu_temperature_c: cpu_t,
            cpu_power_w: None,
            cpu_clock_mhz: None,
            cpu_fan_rpm: None,
            cpu_sensor_source: None,
            ram_total_bytes: 1,
            ram_used_bytes: 0,
            uptime_seconds: 1,
            gpu: Some(GpuInfo { temperature_c: gpu_t, ..Default::default() }),
            network: None,
            power_total_w: None,
            power_pc_w: None,
            ping_ms: None,
            fps: FpsInfo::default(),
            ultima_sessao: None,
            idle_segundos: None,
            atividade: Default::default(),
            disks: vec![DiskInfo {
                mount: "C:\\".into(),
                total_bytes: total,
                free_bytes: free,
                temperature_c: None,
                physical_disk: None,
                model: None,
            }],
            notes: vec![],
        }
    }

    #[test]
    fn desligado_nao_alerta() {
        let mut st = AlertState::default();
        assert!(st.avaliar(&snapshot(Some(95.0), Some(95.0), 99.0), false, 1000).is_empty());
    }

    #[test]
    fn critico_alerta_uma_vez_por_episodio() {
        let mut st = AlertState::default();
        let quente = snapshot(Some(90.0), Some(60.0), 50.0);
        let a = st.avaliar(&quente, true, 1000);
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].chave, "temp-cpu");
        // Continua quente: anti-spam segura dentro do cooldown.
        assert!(st.avaliar(&quente, true, 1000 + 60).is_empty());
        // Cooldown passou e continua critico: lembra de novo.
        assert_eq!(st.avaliar(&quente, true, 1000 + COOLDOWN_SECS).len(), 1);
        // Normalizou (< 80): episodio zera; esquentar de novo alerta.
        assert!(st.avaliar(&snapshot(Some(70.0), Some(60.0), 50.0), true, 5000).is_empty());
        assert_eq!(st.avaliar(&quente, true, 5100).len(), 1);
    }

    #[test]
    fn zona_morta_nao_alerta_nem_zera() {
        let mut st = AlertState::default();
        // 82 C: nem critico nem normalizado.
        assert!(st.avaliar(&snapshot(Some(82.0), None, 50.0), true, 1000).is_empty());
    }

    #[test]
    fn disco_quase_cheio_alerta() {
        let mut st = AlertState::default();
        let a = st.avaliar(&snapshot(Some(50.0), Some(50.0), 95.0), true, 1000);
        assert_eq!(a.len(), 1);
        assert!(a[0].mensagem.contains("95%"));
        assert!(st.avaliar(&snapshot(Some(50.0), Some(50.0), 95.0), true, 1100).is_empty());
    }

    #[test]
    fn topico_gerado_tem_formato() {
        let t = gerar_topico();
        assert!(t.starts_with("sensor-panel-"));
        assert_eq!(t.len(), "sensor-panel-".len() + 16);
        assert!(t["sensor-panel-".len()..].chars().all(|c| c.is_ascii_hexdigit()));
    }
}
