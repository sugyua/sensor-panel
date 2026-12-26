//! Coletor de sensores (fase 1): monta o Snapshot a partir do sistema.
//! Reaproveitado pelo CLI (sensor-core) e pela interface Tauri (fase 2),
//! sem duplicar leitura de sensor.

use crate::win;
use crate::{
    find_exact, find_hwinfo, fps_stats, frametime_ms, pick_network_interface, plausible_power, plausible_temp,
    pmlog, pmlog_value, power_total, rate_per_sec, DiskInfo, FpsInfo, GpuInfo, NetCandidate,
    NetworkInfo, SharedReading, Snapshot,
};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};
use sysinfo::{Disks, Networks, System};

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
    /// Sessao de FPS do jogo atual: amostras de 1s para media/1% low.
    fps_game: Option<String>,
    fps_samples: VecDeque<f64>,
    fps_last_seen: Option<Instant>,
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
            fps_game: None,
            fps_samples: VecDeque::new(),
            fps_last_seen: None,
        }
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

    /// FPS via RTSS: escolhe o app capturado de maior FPS (igual ao
    /// painel atual), acumula amostras da sessao do jogo para media
    /// e 1% low, e zera a sessao ao trocar de jogo ou ficar 10s sem FPS.
    fn fps(&mut self, notes: &mut Vec<String>) -> FpsInfo {
        let apps = win::read_rtss();
        let rtss_running = apps.is_some();
        let best = apps
            .unwrap_or_default()
            .into_iter()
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
                if self.fps_game.as_deref() != Some(app.name.as_str()) {
                    self.fps_game = Some(app.name.clone());
                    self.fps_samples.clear();
                }
                self.fps_samples.push_back(app.fps);
                if self.fps_samples.len() > 3600 {
                    // VecDeque: tirar da frente e O(1); o remove(0)
                    // do Vec deslocava ate 3600 amostras por segundo.
                    self.fps_samples.pop_front();
                }
                self.fps_last_seen = Some(Instant::now());
                let (average, low) = fps_stats(self.fps_samples.make_contiguous());
                FpsInfo {
                    frametime_ms: frametime_ms(Some(app.fps)),
                    fps: Some(app.fps),
                    average,
                    one_percent_low: low,
                    game_name: Some(app.name),
                    rtss_running,
                }
            }
            None => {
                if self
                    .fps_last_seen
                    .map(|t| t.elapsed() > Duration::from_secs(10))
                    .unwrap_or(true)
                {
                    self.fps_game = None;
                    self.fps_samples.clear();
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
                win::debug(&format!("PhysicalDrive{n} temperatura: {e}"));
                None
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
        let ping_ms = self.ping();
        if ping_ms.is_none() {
            notes.push("ping_ms: sem resposta (internet?)".into());
        }
        let fps = self.fps(&mut notes);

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
            cpu_sensor_source,
            ram_total_bytes: self.sys.total_memory(),
            ram_used_bytes: self.sys.used_memory(),
            uptime_seconds: System::uptime(),
            gpu,
            network,
            power_total_w,
            ping_ms,
            fps,
            disks: list,
            notes,
        }
    }
}

