//! Alerta no celular (item 9 da 1.1.0), via ntfy (sem conta, sem
//! custo). Desligado por padrao; ao ligar, o painel gera um topico
//! aleatorio guardado so no config.json do PC (nunca no repo) e a
//! tela mostra o QR para assinar no telefone. O aviso sai pela
//! internet para ntfy.sh — isso fica escrito na tela.
//!
//! Alertas (1.8.0): temperatura critica, VRAM no talo e disco
//! enchendo, com limites editaveis no painel e no celular
//! (padroes 85 C / 95% / 92%). Anti-spam: cada alerta dispara
//! UMA vez por episodio e so rearma depois que a condicao
//! normaliza (com histerese) — nada de repetir a cada minuto.

use crate::{percent_used, Snapshot};
use std::collections::HashMap;

pub const TEMP_CRITICA_C: f64 = 85.0;
pub const DISCO_CRITICO_PERCENT: f64 = 92.0;
pub const VRAM_CRITICA_PERCENT: f64 = 95.0;

/// Limites editaveis (1.8.0), vindos da config. Normalizar usa
/// histerese: temperatura 5 C abaixo do limite, percentuais
/// 5 pontos (VRAM) / 2 pontos (disco) abaixo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimitesAlerta {
    pub temp_c: f64,
    pub vram_percent: f64,
    pub disco_percent: f64,
}

impl Default for LimitesAlerta {
    fn default() -> Self {
        LimitesAlerta {
            temp_c: TEMP_CRITICA_C,
            vram_percent: VRAM_CRITICA_PERCENT,
            disco_percent: DISCO_CRITICO_PERCENT,
        }
    }
}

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
    /// = nenhum alerta, e o estado nao acumula. Uma vez por
    /// episodio: so rearma depois de normalizar.
    pub fn avaliar(
        &mut self,
        s: &Snapshot,
        ligado: bool,
        limites: LimitesAlerta,
    ) -> Vec<Alerta> {
        if !ligado {
            self.enviados.clear();
            return Vec::new();
        }
        // (alerta, normalizou); mensagem vazia = fora da zona
        // critica (o par serve so para normalizar o episodio).
        let mut candidatos: Vec<(Alerta, bool)> = Vec::new();
        let mut temp = |chave: &str, nome: &str, t: f64| {
            let mut a = Alerta {
                chave: chave.into(),
                titulo: format!("Sensor Panel: {nome} quente"),
                mensagem: format!(
                    "Temperatura da {nome} em {t:.0}°C (crítico a partir de {:.0}°C).",
                    limites.temp_c
                ),
            };
            if t < limites.temp_c {
                a.mensagem.clear();
            }
            candidatos.push((a, t < limites.temp_c - 5.0));
        };
        if let Some(t) = s.cpu_temperature_c {
            temp("temp-cpu", "CPU", t);
        }
        if let Some(g) = &s.gpu {
            if let Some(t) = g.temperature_c {
                temp("temp-gpu", "GPU", t);
            }
            if let (Some(usado), Some(total)) = (g.vram_used_bytes, g.vram_total_bytes) {
                if total > 0 {
                    let pct = percent_used(usado, total);
                    let mut a = Alerta {
                        chave: "vram".into(),
                        titulo: "Sensor Panel: VRAM no talo".into(),
                        mensagem: format!(
                            "VRAM em {pct:.0}% ({:.1} de {:.1} GB; alerta a partir de {:.0}%).",
                            usado as f64 / 1_073_741_824.0,
                            total as f64 / 1_073_741_824.0,
                            limites.vram_percent
                        ),
                    };
                    if pct < limites.vram_percent {
                        a.mensagem.clear();
                    }
                    candidatos.push((a, pct < limites.vram_percent - 5.0));
                }
            }
        }
        for d in &s.disks {
            let usado = percent_used(d.total_bytes.saturating_sub(d.free_bytes), d.total_bytes);
            let livre_gb = d.free_bytes as f64 / 1_073_741_824.0;
            let mut a = Alerta {
                chave: format!("disco-{}", d.mount),
                titulo: "Sensor Panel: disco quase cheio".into(),
                mensagem: format!(
                    "Disco {} com {usado:.0}% usado ({livre_gb:.1} GB livres; alerta a partir de {:.0}%).",
                    d.mount.trim_end_matches('\\'),
                    limites.disco_percent
                ),
            };
            if usado < limites.disco_percent {
                a.mensagem.clear();
            }
            candidatos.push((a, usado < limites.disco_percent - 2.0));
        }

        self.filtrar(candidatos)
    }

    /// Alertas extras ja montados (1.9.0: tendencia de disco),
    /// mesmo anti-spam/rearme dos demais. Desligado = nada, sem
    /// acumular estado.
    pub fn avaliar_extras(
        &mut self,
        candidatos: Vec<(Alerta, bool)>,
        ligado: bool,
    ) -> Vec<Alerta> {
        if !ligado {
            return Vec::new();
        }
        self.filtrar(candidatos)
    }

    fn filtrar(&mut self, candidatos: Vec<(Alerta, bool)>) -> Vec<Alerta> {
        let mut enviar = Vec::new();
        for (alerta, normalizou) in candidatos {
            if normalizou {
                self.enviados.remove(&alerta.chave);
                continue;
            }
            if alerta.mensagem.is_empty() {
                continue; // zona morta entre normalizar e critico
            }
            if !self.enviados.contains_key(&alerta.chave) {
                self.enviados.insert(alerta.chave.clone(), 1);
                enviar.push(alerta);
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
        assert!(st.avaliar(&snapshot(Some(95.0), Some(95.0), 99.0), false, LimitesAlerta::default()).is_empty());
    }

    #[test]
    fn critico_alerta_uma_vez_por_episodio() {
        let mut st = AlertState::default();
        let quente = snapshot(Some(90.0), Some(60.0), 50.0);
        let a = st.avaliar(&quente, true, LimitesAlerta::default());
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].chave, "temp-cpu");
        // Continua quente: uma vez por episodio, sem repetir.
        assert!(st.avaliar(&quente, true, LimitesAlerta::default()).is_empty());
        assert!(st.avaliar(&quente, true, LimitesAlerta::default()).is_empty());
        // Normalizou (< 80): episodio rearma; esquentar de novo alerta.
        assert!(st.avaliar(&snapshot(Some(70.0), Some(60.0), 50.0), true, LimitesAlerta::default()).is_empty());
        assert_eq!(st.avaliar(&quente, true, LimitesAlerta::default()).len(), 1);
    }

    #[test]
    fn zona_morta_nao_alerta_nem_zera() {
        let mut st = AlertState::default();
        // 82 C: nem critico nem normalizado.
        assert!(st.avaliar(&snapshot(Some(82.0), None, 50.0), true, LimitesAlerta::default()).is_empty());
    }

    #[test]
    fn disco_quase_cheio_alerta() {
        let mut st = AlertState::default();
        let a = st.avaliar(&snapshot(Some(50.0), Some(50.0), 95.0), true, LimitesAlerta::default());
        assert_eq!(a.len(), 1);
        assert!(a[0].mensagem.contains("95%"));
        assert!(st.avaliar(&snapshot(Some(50.0), Some(50.0), 95.0), true, LimitesAlerta::default()).is_empty());
    }

    #[test]
    fn vram_no_talo_e_limites_editaveis() {
        let mut st = AlertState::default();
        let mut snap = snapshot(Some(50.0), Some(50.0), 50.0);
        snap.gpu.as_mut().unwrap().vram_total_bytes = Some(16_000_000_000);
        snap.gpu.as_mut().unwrap().vram_used_bytes = Some(15_600_000_000); // 97,5%
        let a = st.avaliar(&snap, true, LimitesAlerta::default());
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].chave, "vram");
        assert!(a[0].mensagem.contains("98%") || a[0].mensagem.contains("97%"), "{}", a[0].mensagem);
        // Limite mais alto que o uso: nao alerta (limite manda).
        let mut st2 = AlertState::default();
        let lim = LimitesAlerta { temp_c: 100.0, vram_percent: 99.0, disco_percent: 99.0 };
        assert!(st2.avaliar(&snap, true, lim).is_empty());
        // Sem VRAM medida: nada inventado.
        let mut st3 = AlertState::default();
        assert!(st3.avaliar(&snapshot(Some(50.0), Some(50.0), 50.0), true, LimitesAlerta::default()).is_empty());
    }

    #[test]
    fn topico_gerado_tem_formato() {
        let t = gerar_topico();
        assert!(t.starts_with("sensor-panel-"));
        assert_eq!(t.len(), "sensor-panel-".len() + 16);
        assert!(t["sensor-panel-".len()..].chars().all(|c| c.is_ascii_hexdigit()));
    }
}
