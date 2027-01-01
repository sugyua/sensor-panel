//! Coletor de sensores (fase 1): monta o Snapshot a partir do sistema.
//! Reaproveitado pelo CLI (sensor-core) e pela interface Tauri (fase 2),
//! sem duplicar leitura de sensor.

use crate::win;
use crate::sessao::{HistoricoJogos, ResumoSessao, SessaoAtual};
use crate::{
    find_exact, find_hwinfo, frametime_ms, pick_network_interface, plausible_clock_mhz,
    plausible_fan_rpm, plausible_power, plausible_temp,
    pmlog, pmlog_value, power_pc_total, power_total, rate_per_sec, DiskInfo, FpsInfo, GpuInfo, NetCandidate,
    NetworkInfo, SharedReading, Snapshot, RTSS_ANEL_TAMANHO,
};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use sysinfo::{Disks, Networks, System};

/// Temperatura gravada pela tarefa agendada elevada (2.1.1), se o
/// arquivo ao lado do exe estiver fresco (<= 5 min; a tarefa roda
/// a cada minuto). Arquivo velho/ausente = None, nunca numero
/// inventado nem leitura antiga disfarcada de atual.
fn temperatura_do_arquivo(n: u32) -> Option<f64> {
    let exe = std::env::current_exe().ok()?;
    let caminho = exe.parent()?.join("temperaturas-discos.json");
    let idade = std::fs::metadata(&caminho)
        .and_then(|m| m.modified())
        .ok()?
        .elapsed()
        .ok()?;
    if idade > Duration::from_secs(300) {
        return None;
    }
    let texto = std::fs::read_to_string(&caminho).ok()?;
    crate::discos::parse_temperaturas(&texto)
        .into_iter()
        .find(|(numero, _)| *numero == n)
        .map(|(_, t)| t)
}

fn timing(label: &str, start: Instant) {
    if std::env::var_os("SENSOR_CORE_TIMING").is_some() {
        eprintln!("timing {label}: {} ms", start.elapsed().as_millis());
    }
}

pub struct Collector {
    sys: System,
    disks: Disks,
    networks: Networks,
    adl: Option<win::Adl>,
    adl_error: Option<String>,
    prev_net: HashMap<String, (u64, u64)>,
    prev_net_at: Option<Instant>,
    disk_temp_cache: HashMap<u32, (Instant, Option<f64>)>,
    disk_model_cache: HashMap<u32, Option<String>>,
    /// Letra -> numero do disco fisico nao muda com o painel aberto;
    /// sem cache era um IOCTL por disco a cada segundo (1.1.2).
    disk_number_cache: HashMap<String, Option<u32>>,
    ping_host: String,
    ping_cache: Option<(Instant, Option<u32>)>,
    /// Sessao de jogo atual (1.2.0): frame a frame do anel do RTSS,
    /// stutters, temperaturas maximas, potencia media e o resumo
    /// ao fechar. None = sem jogo capturado agora.
    sessao: Option<SessaoAtual>,
    sessao_inicio: Option<Instant>,
    /// Posicao do anel na leitura anterior (frames novos desde la).
    anel_pos_anterior: Option<usize>,
    /// Leituras seguidas sem jogo fresco (fim de sessao com 5).
    sem_jogo_seguidos: u32,
    ultima_sessao: Option<ResumoSessao>,
    /// Historico de sessoes por jogo (1.3.0 item 4), guardado em
    /// historico-jogos.json pela interface.
    historico: HistoricoJogos,
    /// Tarifa da config para o custo da sessao (R$/kWh).
    tarifa_kwh: f64,
    /// 1.5.4: parametros do total estimado do PC (config).
    restante_pc_w: f64,
    eficiencia_fonte_percent: f64,
    incluir_monitores: bool,
    monitores_w: f64,
    /// 1.6.0: estado do controle (thread em win.rs). None no CLI:
    /// ai o idle e so mouse/teclado, como antes.
    atividade: Option<crate::atividade::AtividadeCompartilhada>,
}

impl Collector {
    pub fn new() -> Collector {
        let (adl, adl_error) = match win::Adl::init() {
            Ok(a) => (Some(a), None),
            Err(e) => (None, Some(e)),
        };
        let mut sys = System::new();
        sys.refresh_cpu_all(); // popula nome/nucleos da CPU uma vez
        Collector {
            sys,
            disks: Disks::new(),
            networks: Networks::new_with_refreshed_list(),
            adl,
            adl_error,
            prev_net: HashMap::new(),
            prev_net_at: None,
            disk_temp_cache: HashMap::new(),
            disk_model_cache: HashMap::new(),
            disk_number_cache: HashMap::new(),
            ping_host: "8.8.8.8".into(),
            ping_cache: None,
            sessao: None,
            sessao_inicio: None,
            anel_pos_anterior: None,
            sem_jogo_seguidos: 0,
            ultima_sessao: None,
            historico: HistoricoJogos::default(),
            tarifa_kwh: crate::Config::default().tarifa_kwh,
            restante_pc_w: crate::Config::default().restante_pc_w,
            eficiencia_fonte_percent: crate::Config::default().eficiencia_fonte_percent,
            incluir_monitores: crate::Config::default().incluir_monitores,
            monitores_w: crate::Config::default().monitores_w,
            atividade: None,
        }
    }

    /// 1.6.0: liga o estado do controle ao snapshot (a interface
    /// cria o estado e a thread de leitura; o CLI nao usa).
    pub fn set_atividade(&mut self, estado: crate::atividade::AtividadeCompartilhada) {
        self.atividade = Some(estado);
    }

    pub fn set_ping_host(&mut self, host: &str) {
        if !host.trim().is_empty() && host != self.ping_host {
            self.ping_host = host.trim().to_string();
            self.ping_cache = None;
        }
    }

    /// Ping com cache de 5s (igual ao painel atual). Tenta o host
    /// configurado e o 1.1.1.1, fica com o menor.
    fn ping(&mut self) -> Option<u32> {
        if let Some((at, v)) = self.ping_cache {
            if at.elapsed() < Duration::from_secs(5) {
                return v;
            }
        }
        let mut best = win::ping_ms(&self.ping_host);
        if self.ping_host != "1.1.1.1" {
            if let Some(other) = win::ping_ms("1.1.1.1") {
                best = Some(best.map_or(other, |b| b.min(other)));
            }
        }
        self.ping_cache = Some((Instant::now(), best));
        best
    }

    pub fn set_tarifa_kwh(&mut self, tarifa: f64) {
        if tarifa > 0.0 && tarifa < 100.0 {
            self.tarifa_kwh = tarifa;
        }
    }

    /// 1.5.4: parametros do total estimado do PC, vindos da config.
    pub fn set_energia_pc(&mut self, restante_w: f64, eficiencia_percent: f64,
                          incluir_monitores: bool, monitores_w: f64) {
        self.restante_pc_w = restante_w.clamp(0.0, 300.0);
        self.eficiencia_fonte_percent = eficiencia_percent.clamp(50.0, 100.0);
        self.incluir_monitores = incluir_monitores;
        self.monitores_w = monitores_w.clamp(0.0, 500.0);
    }

    pub fn ultima_sessao(&self) -> Option<&ResumoSessao> {
        self.ultima_sessao.as_ref()
    }

    /// Restaura a ultima sessao guardada em arquivo (nova=false:
    /// nao reabre a tela de resumo ao reiniciar o painel).
    pub fn historico(&self) -> &HistoricoJogos {
        &self.historico
    }

    /// Restaura o historico guardado em arquivo (1.3.0 item 4).
    pub fn set_historico(&mut self, historico: HistoricoJogos) {
        self.historico = historico;
    }

    pub fn set_ultima_sessao(&mut self, resumo: Option<ResumoSessao>) {
        self.ultima_sessao = resumo.map(|mut r| {
            r.nova = false;
            r
        });
    }

    fn agora_unix() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }

    /// Fecha a sessao atual (se houver) e guarda o resumo quando
    /// ela durou o minimo; sessao curta some sem tela.
    fn encerrar_sessao(&mut self) {
        if let (Some(sessao), Some(inicio)) = (self.sessao.take(), self.sessao_inicio.take()) {
            let duracao = inicio.elapsed().as_secs_f64();
            if let Some(mut resumo) =
                sessao.finalizar(duracao, Self::agora_unix(), self.tarifa_kwh)
            {
                // Historico por jogo (item 4): compara com as
                // sessoes anteriores do mesmo jogo e guarda esta.
                self.historico.registrar(&mut resumo);
                self.ultima_sessao = Some(resumo);
            }
        }
        self.anel_pos_anterior = None;
    }

    /// FPS via RTSS (1.2.0): escolhe o app capturado fresco de
    /// maior FPS, alimenta a sessao com os frames novos do anel
    /// (frame a frame real) e fecha a sessao apos 5 leituras sem
    /// jogo. Entrada velha do RTSS (app parou de apresentar, ex.:
    /// launcher aberto) nao conta como jogo: dwTime1 precisa estar
    /// a menos de 3s do tick do Windows.
    fn fps(
        &mut self,
        notes: &mut Vec<String>,
        gpu_temp_c: Option<f64>,
        cpu_temp_c: Option<f64>,
        potencia_total_w: Option<f64>,
    ) -> FpsInfo {
        let apps = win::read_rtss();
        let rtss_running = apps.is_some();
        let tick = win::tick_ms();
        let fresco = |time1_ms: u32| match tick {
            Some(t) => time1_ms != 0 && t.wrapping_sub(time1_ms) <= 3000,
            None => true,
        };
        let best = apps
            .unwrap_or_default()
            .into_iter()
            .filter(|a| fresco(a.time1_ms))
            .max_by(|a, b| a.fps.partial_cmp(&b.fps).unwrap_or(std::cmp::Ordering::Equal));
        match best {
            Some(mut app) => {
                // RTSS guarda o caminho completo; a tela mostra so o nome.
                app.name = app
                    .name
                    .rsplit('\\')
                    .next()
                    .unwrap_or(&app.name)
                    .to_string();
                self.sem_jogo_seguidos = 0;
                let trocou = self
                    .sessao
                    .as_ref()
                    .map(|s| s.jogo != app.name)
                    .unwrap_or(false);
                if trocou {
                    self.encerrar_sessao();
                }
                if self.sessao.is_none() {
                    self.sessao = Some(SessaoAtual::nova(app.name.clone(), Self::agora_unix()));
                    self.sessao_inicio = Some(Instant::now());
                    self.anel_pos_anterior = None;
                }
                // Frames novos do anel desde a leitura anterior. Na
                // primeira leitura da sessao, aproveita o anel
                // inteiro (ultimos ~1024 frames reais do jogo).
                let mut ultimo_frame_ms: Option<f64> = None;
                if let Some(anel) = &app.anel {
                    let delta = match self.anel_pos_anterior {
                        Some(anterior) => {
                            (anel.pos + RTSS_ANEL_TAMANHO - anterior) % RTSS_ANEL_TAMANHO
                        }
                        None => RTSS_ANEL_TAMANHO,
                    };
                    let novos_ms: Vec<f64> = (0..delta)
                        .map(|k| {
                            let idx = (anel.pos + RTSS_ANEL_TAMANHO - delta + k)
                                % RTSS_ANEL_TAMANHO;
                            anel.frame_times_us[idx] as f64 / 1000.0
                        })
                        .collect();
                    if let Some(sessao) = &mut self.sessao {
                        sessao.registrar_frames(&novos_ms);
                    }
                    self.anel_pos_anterior = Some(anel.pos);
                    ultimo_frame_ms = novos_ms.last().copied().filter(|v| *v > 0.0);
                }
                if ultimo_frame_ms.is_none() {
                    ultimo_frame_ms = app.frame_time_us.map(|us| us as f64 / 1000.0);
                }
                let sessao_segundos = self
                    .sessao_inicio
                    .map(|t| t.elapsed().as_secs_f64());
                let sessao = self.sessao.as_mut().unwrap();
                sessao.registrar_amostra(
                    Some(app.fps),
                    gpu_temp_c,
                    cpu_temp_c,
                    potencia_total_w,
                );
                let recentes: Vec<f64> = sessao
                    .frames_ms
                    .iter()
                    .rev()
                    .take(1500)
                    .rev()
                    .copied()
                    .collect();
                FpsInfo {
                    frametime_ms: frametime_ms(Some(app.fps)),
                    fps: Some(app.fps),
                    average: sessao.fps_medio(),
                    one_percent_low: sessao.one_percent_low(),
                    zero_one_percent_low: sessao.zero_one_percent_low(),
                    frame_time_ultimo_ms: ultimo_frame_ms,
                    frame_time_fonte: Some(sessao.fonte_frame_time().to_string()),
                    stutters_sessao: Some(sessao.stutters),
                    sessao_segundos,
                    frame_times_ms: recentes,
                    frames_total: Some(sessao.frames_ms.len() as u64),
                    game_name: Some(app.name),
                    rtss_running,
                }
            }
            None => {
                self.sem_jogo_seguidos += 1;
                if self.sem_jogo_seguidos >= 5 && self.sessao.is_some() {
                    self.encerrar_sessao();
                }
                if !rtss_running {
                    notes.push("fps: RTSS fechado, sem captura de FPS".into());
                }
                FpsInfo { rtss_running, ..Default::default() }
            }
        }
    }

    /// Amostra inicial: CPU % e rede precisam de duas leituras.
    pub fn prime(&mut self) {
        self.sys.refresh_cpu_usage();
        self.networks.refresh(true);
        self.prev_net = self
            .networks
            .iter()
            .map(|(name, d)| (name.clone(), (d.total_received(), d.total_transmitted())))
            .collect();
        self.prev_net_at = Some(Instant::now());
    }

    fn network(&mut self, notes: &mut Vec<String>) -> Option<NetworkInfo> {
        self.networks.refresh(true);
        let now = Instant::now();
        let elapsed = self
            .prev_net_at
            .map(|t| now.duration_since(t).as_secs_f64())
            .unwrap_or(0.0);
        let candidates: Vec<NetCandidate> = self
            .networks
            .iter()
            .map(|(name, d)| NetCandidate {
                name: name.clone(),
                total_received: d.total_received(),
                total_transmitted: d.total_transmitted(),
            })
            .collect();
        let current: HashMap<String, (u64, u64)> = candidates
            .iter()
            .map(|c| (c.name.clone(), (c.total_received, c.total_transmitted)))
            .collect();
        let picked = pick_network_interface(&candidates).cloned();
        let result = picked.map(|c| {
            let (prx, ptx) = self.prev_net.get(&c.name).copied().unwrap_or((c.total_received, c.total_transmitted));
            NetworkInfo {
                interface: c.name.clone(),
                down_bytes_per_sec: rate_per_sec(prx, c.total_received, elapsed),
                up_bytes_per_sec: rate_per_sec(ptx, c.total_transmitted, elapsed),
            }
        });
        if result.is_none() {
            notes.push("network: nenhuma interface encontrada".into());
        }
        self.prev_net = current;
        self.prev_net_at = Some(now);
        result
    }

    fn disk_temperature(&mut self, n: u32) -> Option<f64> {
        // Temperatura muda devagar; 10s de cache poupa IOCTL a cada segundo.
        if let Some((at, v)) = self.disk_temp_cache.get(&n) {
            if at.elapsed() < Duration::from_secs(10) {
                return *v;
            }
        }
        let v = match win::disk_temperature_c(n) {
            Ok(t) => Some(t),
            Err(e) => {
                // 2.1.1: disco SATA sem descritor (E: WD Blue) so
                // entrega temperatura com admin; a tarefa agendada
                // elevada grava temperaturas-discos.json ao lado do
                // exe e o painel (sem elevacao) le o arquivo fresco.
                match temperatura_do_arquivo(n) {
                    Some(t) => {
                        win::debug(&format!(
                            "PhysicalDrive{n} temperatura {t} via temperaturas-discos.json"
                        ));
                        Some(t)
                    }
                    None => {
                        win::debug(&format!("PhysicalDrive{n} temperatura: {e}"));
                        None
                    }
                }
            }
        };
        self.disk_temp_cache.insert(n, (Instant::now(), v));
        v
    }

    pub fn snapshot(&mut self) -> Snapshot {
        let mut notes: Vec<String> = Vec::new();
        let t = Instant::now();
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        timing("refresh cpu+mem", t);

        // Fontes compartilhadas (Afterburner tem prioridade, igual ao painel).
        let afterburner = win::read_afterburner();
        let hwinfo = win::read_hwinfo();
        let ab_readings: &[SharedReading] = afterburner
            .as_ref()
            .map(|(r, _)| r.as_slice())
            .unwrap_or(&[]);
        let hw_readings: &[SharedReading] = hwinfo.as_deref().unwrap_or(&[]);

        // --- GPU -----------------------------------------------------------
        let mut gpu: Option<GpuInfo> = None;
        let mut pmlog_sensors: Option<Vec<(bool, i32)>> = None;
        if let Some(adl) = &self.adl {
            pmlog_sensors = adl.read_pmlog();
            if let Some(s) = &pmlog_sensors {
                let mut g = GpuInfo {
                    name: adl.name().to_string(),
                    usage_percent: pmlog_value(s, pmlog::INFO_ACTIVITY_GFX, 0, 100),
                    vram_total_bytes: adl.vram_total_bytes(),
                    temperature_c: pmlog_value(s, pmlog::TEMPERATURE_EDGE, 0, 130),
                    hotspot_c: pmlog_value(s, pmlog::TEMPERATURE_HOTSPOT, 0, 150),
                    memory_temperature_c: pmlog_value(s, pmlog::TEMPERATURE_MEM, 0, 130),
                    fan_rpm: pmlog_value(s, pmlog::FAN_RPM, 0, 10000),
                    fan_percent: pmlog_value(s, pmlog::FAN_PERCENTAGE, 0, 100),
                    power_w: pmlog_value(s, pmlog::BOARD_POWER, 0, 1000)
                        .or_else(|| pmlog_value(s, pmlog::ASIC_POWER, 0, 1000)),
                    gfx_clock_mhz: pmlog_value(s, pmlog::CLK_GFXCLK, 0, 5000),
                    memory_clock_mhz: pmlog_value(s, pmlog::CLK_MEMCLK, 0, 5000),
                    source: "adl-pmlog".into(),
                    ..Default::default()
                };
                if let Some(used) = win::pdh_vram_used_bytes() {
                    g.vram_used_bytes = Some(used);
                    g.source = "adl-pmlog+pdh".into();
                } else {
                    notes.push("gpu.vram_used_bytes: contador do Windows nao respondeu".into());
                }
                gpu = Some(g);
            } else {
                notes.push("gpu: ADL presente mas PMLog nao respondeu".into());
            }
        } else if let Some(e) = &self.adl_error {
            notes.push(format!("gpu: ADL indisponivel ({e})"));
        }

        // Reserva/complemento da GPU pelo Afterburner (mesma sessao).
        if !ab_readings.is_empty() {
            let ab_gpu = |names: &[&str]| find_exact(ab_readings, names).map(|r| r.value);
            let g = gpu.get_or_insert_with(|| GpuInfo {
                name: afterburner
                    .as_ref()
                    .and_then(|(_, names)| names.first().cloned())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| "GPU".into()),
                source: "msi-afterburner".into(),
                ..Default::default()
            });
            let mut filled = false;
            if g.usage_percent_afterburner.is_none() {
                g.usage_percent_afterburner = ab_gpu(&["gpu usage"]);
            }
            let mut fill = |slot: &mut Option<f64>, value: Option<f64>| {
                if slot.is_none() && value.is_some() {
                    *slot = value;
                    filled = true;
                }
            };
            fill(&mut g.usage_percent, ab_gpu(&["gpu usage"]));
            fill(&mut g.temperature_c, ab_gpu(&["gpu temperature"]).and_then(plausible_temp));
            fill(&mut g.fan_percent, ab_gpu(&["fan speed"]));
            fill(&mut g.fan_rpm, ab_gpu(&["fan tachometer"]));
            fill(&mut g.power_w, ab_gpu(&["gpu power", "power"]).and_then(plausible_power));
            fill(&mut g.gfx_clock_mhz, ab_gpu(&["core clock"]));
            fill(&mut g.memory_clock_mhz, ab_gpu(&["memory clock"]));
            if g.vram_used_bytes.is_none() {
                if let Some(mb) = ab_gpu(&["memory usage"]) {
                    g.vram_used_bytes = Some((mb * 1024.0 * 1024.0) as u64);
                    filled = true;
                }
            }
            if filled && !g.source.contains("afterburner") {
                g.source = format!("{}+msi-afterburner", g.source);
            }
        }
        // Hotspot reserva pelo HWiNFO.
        if let Some(g) = &mut gpu {
            if g.hotspot_c.is_none() {
                if let Some(r) = find_hwinfo(hw_readings, &["hotspot"], &[], "")
                    .or_else(|| find_hwinfo(hw_readings, &["junction"], &[], ""))
                {
                    g.hotspot_c = plausible_temp(r.value);
                    if g.hotspot_c.is_some() {
                        g.source = format!("{}+hwinfo", g.source);
                    }
                }
            }
        }
        if gpu.is_none() {
            notes.push("gpu: sem ADL e sem Afterburner na sessao".into());
        }

        // --- CPU temperatura/potencia --------------------------------------
        let mut cpu_temperature_c = None;
        let mut cpu_power_w = None;
        let mut cpu_sensor_source: Option<String> = None;
        if let Some(r) = find_exact(ab_readings, &["cpu temperature"]) {
            cpu_temperature_c = plausible_temp(r.value);
            if cpu_temperature_c.is_some() {
                cpu_sensor_source = Some("msi-afterburner".into());
            }
        }
        if let Some(r) = find_exact(ab_readings, &["cpu power"]) {
            cpu_power_w = plausible_power(r.value);
            if cpu_power_w.is_some() && cpu_sensor_source.is_none() {
                cpu_sensor_source = Some("msi-afterburner".into());
            }
        }
        if cpu_temperature_c.is_none() {
            if let Some(r) = find_hwinfo(hw_readings, &["cpu"], &["gpu"], "c")
                .filter(|r| {
                    let n = r.name.to_lowercase();
                    n.contains("temp") || n.contains("tctl") || n.contains("tdie")
                })
            {
                cpu_temperature_c = plausible_temp(r.value);
                if cpu_temperature_c.is_some() {
                    cpu_sensor_source = Some("hwinfo".into());
                }
            }
        }
        if cpu_power_w.is_none() {
            if let Some(r) = find_hwinfo(hw_readings, &["cpu", "power"], &["gpu"], "w") {
                cpu_power_w = plausible_power(r.value);
                if cpu_power_w.is_some() && cpu_sensor_source.is_none() {
                    cpu_sensor_source = Some("hwinfo".into());
                }
            }
        }
        if cpu_temperature_c.is_none() || cpu_power_w.is_none() {
            if let Some(s) = &pmlog_sensors {
                if cpu_temperature_c.is_none() {
                    cpu_temperature_c = pmlog_value(s, pmlog::TEMPERATURE_CPU, 1, 130);
                    if cpu_temperature_c.is_some() && cpu_sensor_source.is_none() {
                        cpu_sensor_source = Some("adl-pmlog".into());
                    }
                }
                if cpu_power_w.is_none() {
                    cpu_power_w = pmlog_value(s, pmlog::CPU_POWER, 0, 1000);
                    if cpu_power_w.is_some() && cpu_sensor_source.is_none() {
                        cpu_sensor_source = Some("adl-pmlog".into());
                    }
                }
            }
        }
        // Clock e ventoinha da CPU (1.3.0 item 7): mesma fonte da
        // temperatura (Afterburner/HWiNFO). Sem fonte, None ("--"):
        // o clock base do sistema nao entra, seria numero parado.
        let mut cpu_clock_mhz = find_exact(ab_readings, &["cpu clock"])
            .and_then(|r| plausible_clock_mhz(r.value));
        if cpu_clock_mhz.is_none() {
            cpu_clock_mhz = find_hwinfo(hw_readings, &["cpu", "clock"], &["gpu"], "mhz")
                .and_then(|r| plausible_clock_mhz(r.value));
        }
        let mut cpu_fan_rpm = find_exact(
            ab_readings,
            &["cpu fan tachometer", "cpu fan speed", "cpu fan"],
        )
        .and_then(|r| plausible_fan_rpm(r.value));
        if cpu_fan_rpm.is_none() {
            cpu_fan_rpm = find_hwinfo(hw_readings, &["cpu", "fan"], &["gpu"], "rpm")
                .and_then(|r| plausible_fan_rpm(r.value));
        }
        if cpu_temperature_c.is_none() {
            notes.push(
                "cpu_temperature_c: sem fonte aberta (Afterburner na mesma sessao ou HWiNFO); igual ao painel atual"
                    .into(),
            );
        }
        if cpu_power_w.is_none() {
            notes.push("cpu_power_w: sem fonte aberta (Afterburner na mesma sessao ou HWiNFO)".into());
        }

        // --- Discos ---------------------------------------------------------
        let t = Instant::now();
        self.disks.refresh(true);
        timing("refresh disks", t);
        let mut list: Vec<DiskInfo> = self
            .disks
            .iter()
            .map(|d| DiskInfo {
                mount: d.mount_point().to_string_lossy().into_owned(),
                total_bytes: d.total_space(),
                free_bytes: d.available_space(),
                temperature_c: None,
                physical_disk: None,
                model: None,
            })
            .filter(|d| d.total_bytes > 0)
            .collect();
        list.sort_by(|a, b| a.mount.cmp(&b.mount));
        list.dedup_by(|a, b| a.mount == b.mount);
        let mut temp_failures: Vec<String> = Vec::new();
        for d in &mut list {
            let numero = *self
                .disk_number_cache
                .entry(d.mount.clone())
                .or_insert_with(|| win::physical_disk_number(&d.mount));
            if let Some(n) = numero {
                d.physical_disk = Some(n);
                d.temperature_c = self.disk_temperature(n);
                if d.temperature_c.is_none() {
                    temp_failures.push(format!("{} (PhysicalDrive{n})", d.mount));
                }
                let model = self
                    .disk_model_cache
                    .entry(n)
                    .or_insert_with(|| win::disk_model(n))
                    .clone();
                d.model = model;
            }
        }
        if !temp_failures.is_empty() {
            notes.push(format!(
                "disk temperature_c null em: {} (driver nao respondeu ao IOCTL sem admin)",
                temp_failures.join(", ")
            ));
        }

        let network = self.network(&mut notes);
        let power_total_w = power_total(cpu_power_w, gpu.as_ref().and_then(|g| g.power_w));
        // 1.5.4: numero principal = total estimado do PC na
        // tomada; a sessao de jogo tambem acumula esse total.
        let power_pc_w = power_pc_total(
            cpu_power_w,
            gpu.as_ref().and_then(|g| g.power_w),
            self.restante_pc_w,
            self.eficiencia_fonte_percent,
            self.incluir_monitores,
            self.monitores_w,
        );
        let ping_ms = self.ping();
        if ping_ms.is_none() {
            notes.push("ping_ms: sem resposta (internet?)".into());
        }
        // 1.6.0: idle unificado mouse/teclado + controle. Com o
        // controle em uso, o descanso nao entra mesmo com o
        // mouse parado ha muito tempo (e vice-versa).
        let (idle_segundos, atividade) = match &self.atividade {
            Some(estado) => crate::atividade::AtividadeInfo::montar(
                win::idle_segundos(),
                &estado.lock().unwrap(),
                Instant::now(),
            ),
            None => {
                let sistema = win::idle_segundos();
                let (unificado, info) = crate::atividade::AtividadeInfo::montar(
                    sistema,
                    &crate::atividade::EstadoControle::default(),
                    Instant::now(),
                );
                (unificado, info)
            }
        };
        let gpu_temp_c = gpu.as_ref().and_then(|g| g.temperature_c);
        let fps = self.fps(&mut notes, gpu_temp_c, cpu_temperature_c, power_pc_w);

        Snapshot {
            cpu_name: self
                .sys
                .cpus()
                .first()
                .map(|c| c.brand().trim().to_string())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "CPU".into()),
            cpu_percent: self.sys.global_cpu_usage(),
            cpu_cores: self.sys.cpus().len(),
            cpu_temperature_c,
            cpu_power_w,
            cpu_clock_mhz,
            cpu_fan_rpm,
            cpu_sensor_source,
            ram_total_bytes: self.sys.total_memory(),
            ram_used_bytes: self.sys.used_memory(),
            uptime_seconds: System::uptime(),
            gpu,
            network,
            power_total_w,
            power_pc_w,
            ping_ms,
            fps,
            ultima_sessao: self.ultima_sessao.clone(),
            idle_segundos,
            atividade,
            disks: list,
            notes,
        }
    }
}

