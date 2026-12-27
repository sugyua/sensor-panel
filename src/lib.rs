//! Logica pura do sensor-core (fase 1: nucleo completo, sem UI).
//! Calculos, parsers e formatacao JSON separados da leitura do sistema
//! (src/win.rs) para poder testar sem hardware.
//!
//! Regra: sem fonte de sensor = null no JSON + nota explicando, nunca
//! numero inventado.

pub mod alerta;
pub mod atividade;
pub mod atualizacao;
pub mod clima;
pub mod discos;
pub mod collector;
pub mod energia;
pub mod perfis;
pub mod personalizacao;
pub mod phone;
pub mod sessao;
pub mod widgets;
pub mod win;

#[derive(Debug, Clone, PartialEq)]
pub struct DiskInfo {
    pub mount: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub temperature_c: Option<f64>,
    pub physical_disk: Option<u32>,
    pub model: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct GpuInfo {
    pub name: String,
    pub usage_percent: Option<f64>,
    /// Uso da GPU segundo o MSI Afterburner, quando aberto. Diverge do
    /// ADL (definicoes/janelas diferentes); a UI mostra os dois rotulados.
    pub usage_percent_afterburner: Option<f64>,
    pub vram_used_bytes: Option<u64>,
    pub vram_total_bytes: Option<u64>,
    pub temperature_c: Option<f64>,
    pub hotspot_c: Option<f64>,
    pub memory_temperature_c: Option<f64>,
    pub fan_rpm: Option<f64>,
    pub fan_percent: Option<f64>,
    pub power_w: Option<f64>,
    pub gfx_clock_mhz: Option<f64>,
    pub memory_clock_mhz: Option<f64>,
    /// Fonte dos valores, ex.: "adl-pmlog", "adl-pmlog+pdh".
    pub source: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NetworkInfo {
    pub interface: String,
    pub down_bytes_per_sec: f64,
    pub up_bytes_per_sec: f64,
}

/// FPS do jogo capturado pelo RTSS (fase 3). Sem jogo capturado,
/// fps/game_name = None e a tela mostra "--" honesto.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FpsInfo {
    pub fps: Option<f64>,
    /// Frame time medio do segundo em ms, derivado 1000/fps
    /// (o RTSS entrega FPS medio de 1s, nao frame a frame). 1.1.4.
    pub frametime_ms: Option<f64>,
    /// Media da sessao do jogo atual (frame a frame quando ha anel
    /// do RTSS; senao media das amostras de 1s). 1.2.0.
    pub average: Option<f64>,
    /// 1% low da sessao (piores 1% frames; reserva: amostras 1s).
    pub one_percent_low: Option<f64>,
    /// 0,1% low da sessao (piores 0,1% frames). So com pelo menos
    /// 1000 frames capturados; antes disso None ("--"). 1.2.0.
    pub zero_one_percent_low: Option<f64>,
    /// Frame time do ultimo frame de verdade (ms), do anel do RTSS.
    /// None sem anel: ai vale frametime_ms (media do segundo).
    pub frame_time_ultimo_ms: Option<f64>,
    /// "rtss-anel" (frame a frame real) ou "amostras-1s" (media).
    pub frame_time_fonte: Option<String>,
    /// Stutters contados na sessao (criterio em sessao.rs).
    pub stutters_sessao: Option<u64>,
    /// Segundos da sessao atual (desde que o painel viu o jogo).
    pub sessao_segundos: Option<f64>,
    /// Frame times recentes (ms, ate 1500 = ~10s a 150 FPS) para
    /// o grafico de rolagem suave (1.5.0; antes 180, ~2-3s).
    pub frame_times_ms: Vec<f64>,
    /// Total de frames da sessao: a tela usa para saber quantos
    /// frames do lote de 1s sao novos e revelar no ritmo real
    /// (replay), sem a janela pular. 1.5.0.
    pub frames_total: Option<u64>,
    pub game_name: Option<String>,
    /// RTSS aberto (memoria compartilhada presente), mesmo sem jogo.
    pub rtss_running: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub cpu_name: String,
    pub cpu_percent: f32,
    pub cpu_cores: usize,
    pub cpu_temperature_c: Option<f64>,
    pub cpu_power_w: Option<f64>,
    /// Clock da CPU (MHz) via Afterburner/HWiNFO; sem fonte, None
    /// (1.3.0 item 7). Nao usa o clock base do sistema: seria um
    /// numero parado se passando por leitura atual.
    pub cpu_clock_mhz: Option<f64>,
    /// Ventoinha da CPU (RPM) via Afterburner/HWiNFO; sem fonte, None.
    pub cpu_fan_rpm: Option<f64>,
    pub cpu_sensor_source: Option<String>,
    pub ram_total_bytes: u64,
    pub ram_used_bytes: u64,
    pub uptime_seconds: u64,
    pub gpu: Option<GpuInfo>,
    pub network: Option<NetworkInfo>,
    /// Consumo somado CPU+GPU (W). Soma parcial, nao e a tomada.
    /// None quando nenhuma das duas potencias tem fonte.
    pub power_total_w: Option<f64>,
    /// 1.5.4: total estimado do PC na tomada (W) via
    /// power_pc_total. Numero principal de consumo/custo.
    pub power_pc_w: Option<f64>,
    /// Ping de internet (ms), cache de 5s. None sem internet.
    pub ping_ms: Option<u32>,
    pub fps: FpsInfo,
    /// Resumo da ultima sessao de jogo encerrada (1.2.0 item 2).
    pub ultima_sessao: Option<sessao::ResumoSessao>,
    /// Segundos desde a ultima atividade de verdade (1.6.0):
    /// mouse/teclado do sistema inteiro (GetLastInputInfo) OU
    /// controle (DualSense/Xbox), o que for mais recente.
    /// None sem nenhuma fonte: protecao por idle e tela de
    /// descanso simplesmente nao entram, sem chutar tempo parado.
    pub idle_segundos: Option<u64>,
    /// Detalhe da atividade por fonte (diagnostico, 1.6.0).
    pub atividade: atividade::AtividadeInfo,
    pub disks: Vec<DiskInfo>,
    /// Motivos de campos null (fonte fechada, sem permissao etc.).
    pub notes: Vec<String>,
}

/// Percentual usado (0..=100). Total zero => 0, sem divisao por zero.
pub fn percent_used(used: u64, total: u64) -> f64 {
    if total == 0 {
        return 0.0;
    }
    ((used as f64 / total as f64) * 100.0).clamp(0.0, 100.0)
}

/// Bytes -> GiB (para leitura humana; o JSON leva bytes exatos).
pub fn gib(bytes: u64) -> f64 {
    bytes as f64 / 1_073_741_824.0
}

/// Taxa bytes/s a partir de contadores acumulados. Contador que andou
/// para tras (interface reiniciou) => 0, nao numero negativo absurdo.
pub fn rate_per_sec(before: u64, after: u64, elapsed_secs: f64) -> f64 {
    if elapsed_secs <= 0.0 || after < before {
        return 0.0;
    }
    (after - before) as f64 / elapsed_secs
}

/// Escapa uma string para JSON (aspas, barra invertida e controles).
pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

pub(crate) fn opt_f64(v: Option<f64>, decimals: usize) -> String {
    match v {
        Some(x) if x.is_finite() => format!("{x:.decimals$}"),
        _ => "null".to_string(),
    }
}

fn opt_u64(v: Option<u64>) -> String {
    match v {
        Some(x) => x.to_string(),
        None => "null".to_string(),
    }
}

fn opt_str(v: &Option<String>) -> String {
    match v {
        Some(s) => format!("\"{}\"", json_escape(s)),
        None => "null".to_string(),
    }
}

/// Serializa o snapshot em JSON de uma linha (schema 3, sem serde).
/// Campos dos schemas 1 e 2 mantidos com os mesmos nomes; a fase 3
/// acrescenta power_total_w, ping_ms e fps{...}; a 1.2.0 acrescenta
/// campos no fps{...} e ultima_sessao; a 1.3.0 acrescenta
/// cpu_clock_mhz/cpu_fan_rpm e a comparacao do historico dentro de
/// ultima_sessao; a 1.4.0 acrescenta idle_segundos (tudo aditivo,
/// schema continua 3).
pub fn snapshot_to_json(s: &Snapshot) -> String {
    let disks: Vec<String> = s
        .disks
        .iter()
        .map(|d| {
            format!(
                "{{\"mount\":\"{}\",\"total_bytes\":{},\"free_bytes\":{},\"total_gib\":{:.2},\"free_gib\":{:.2},\"used_percent\":{:.1},\"temperature_c\":{},\"physical_disk\":{},\"model\":{}}}",
                json_escape(&d.mount),
                d.total_bytes,
                d.free_bytes,
                gib(d.total_bytes),
                gib(d.free_bytes),
                percent_used(d.total_bytes.saturating_sub(d.free_bytes), d.total_bytes),
                opt_f64(d.temperature_c, 1),
                d.physical_disk.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
                opt_str(&d.model),
            )
        })
        .collect();
    let gpu = match &s.gpu {
        Some(g) => format!(
            "{{\"name\":\"{}\",\"usage_percent\":{},\"usage_percent_afterburner\":{},\"vram_used_bytes\":{},\"vram_total_bytes\":{},\"vram_used_gib\":{},\"vram_total_gib\":{},\"temperature_c\":{},\"hotspot_c\":{},\"memory_temperature_c\":{},\"fan_rpm\":{},\"fan_percent\":{},\"power_w\":{},\"gfx_clock_mhz\":{},\"memory_clock_mhz\":{},\"source\":\"{}\"}}",
            json_escape(&g.name),
            opt_f64(g.usage_percent, 1),
            opt_f64(g.usage_percent_afterburner, 1),
            opt_u64(g.vram_used_bytes),
            opt_u64(g.vram_total_bytes),
            opt_f64(g.vram_used_bytes.map(gib), 2),
            opt_f64(g.vram_total_bytes.map(gib), 2),
            opt_f64(g.temperature_c, 1),
            opt_f64(g.hotspot_c, 1),
            opt_f64(g.memory_temperature_c, 1),
            opt_f64(g.fan_rpm, 0),
            opt_f64(g.fan_percent, 1),
            opt_f64(g.power_w, 1),
            opt_f64(g.gfx_clock_mhz, 0),
            opt_f64(g.memory_clock_mhz, 0),
            json_escape(&g.source),
        ),
        None => "null".to_string(),
    };
    let network = match &s.network {
        Some(n) => format!(
            "{{\"interface\":\"{}\",\"down_bytes_per_sec\":{:.0},\"up_bytes_per_sec\":{:.0}}}",
            json_escape(&n.interface),
            n.down_bytes_per_sec,
            n.up_bytes_per_sec,
        ),
        None => "null".to_string(),
    };
    let notes: Vec<String> = s
        .notes
        .iter()
        .map(|n| format!("\"{}\"", json_escape(n)))
        .collect();
    let frame_times: Vec<String> = s
        .fps
        .frame_times_ms
        .iter()
        .map(|v| format!("{v:.2}"))
        .collect();
    let fps = format!(
        "{{\"fps\":{},\"frametime_ms\":{},\"average\":{},\"one_percent_low\":{},\"zero_one_percent_low\":{},\"frame_time_ultimo_ms\":{},\"frame_time_fonte\":{},\"stutters_sessao\":{},\"sessao_segundos\":{},\"frame_times_ms\":[{}],\"frames_total\":{},\"game_name\":{},\"rtss_running\":{}}}",
        opt_f64(s.fps.fps, 0),
        opt_f64(s.fps.frametime_ms, 2),
        opt_f64(s.fps.average, 0),
        opt_f64(s.fps.one_percent_low, 0),
        opt_f64(s.fps.zero_one_percent_low, 0),
        opt_f64(s.fps.frame_time_ultimo_ms, 2),
        opt_str(&s.fps.frame_time_fonte),
        s.fps.stutters_sessao.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
        opt_f64(s.fps.sessao_segundos, 0),
        frame_times.join(","),
        s.fps.frames_total.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
        opt_str(&s.fps.game_name),
        s.fps.rtss_running,
    );
    let ultima_sessao = match &s.ultima_sessao {
        Some(r) => r.to_json(),
        None => "null".to_string(),
    };
    format!(
        "{{\"schema\":3,\"cpu_name\":\"{}\",\"cpu_percent\":{:.1},\"cpu_cores\":{},\"cpu_temperature_c\":{},\"cpu_power_w\":{},\"cpu_clock_mhz\":{},\"cpu_fan_rpm\":{},\"cpu_sensor_source\":{},\"ram_total_bytes\":{},\"ram_used_bytes\":{},\"ram_total_gib\":{:.2},\"ram_used_gib\":{:.2},\"ram_used_percent\":{:.1},\"uptime_seconds\":{},\"gpu\":{},\"network\":{},\"power_total_w\":{},\"power_pc_w\":{},\"ping_ms\":{},\"fps\":{},\"ultima_sessao\":{},\"idle_segundos\":{},\"atividade\":{},\"disks\":[{}],\"notes\":[{}]}}",
        json_escape(&s.cpu_name),
        s.cpu_percent.clamp(0.0, 100.0),
        s.cpu_cores,
        opt_f64(s.cpu_temperature_c, 1),
        opt_f64(s.cpu_power_w, 1),
        opt_f64(s.cpu_clock_mhz, 0),
        opt_f64(s.cpu_fan_rpm, 0),
        opt_str(&s.cpu_sensor_source),
        s.ram_total_bytes,
        s.ram_used_bytes,
        gib(s.ram_total_bytes),
        gib(s.ram_used_bytes),
        percent_used(s.ram_used_bytes, s.ram_total_bytes),
        s.uptime_seconds,
        gpu,
        network,
        opt_f64(s.power_total_w, 1),
        opt_f64(s.power_pc_w, 1),
        s.ping_ms.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
        fps,
        ultima_sessao,
        s.idle_segundos.map(|n| n.to_string()).unwrap_or_else(|| "null".into()),
        s.atividade.to_json(s.idle_segundos),
        disks.join(","),
        notes.join(","),
    )
}

// ---------------------------------------------------------------------------
// ADL PMLog (driver AMD): indices do enum ADL_PMLOG_SENSORS.
// ---------------------------------------------------------------------------

pub mod pmlog {
    pub const CLK_GFXCLK: usize = 1;
    pub const CLK_MEMCLK: usize = 2;
    pub const TEMPERATURE_EDGE: usize = 8;
    pub const TEMPERATURE_MEM: usize = 9;
    pub const FAN_RPM: usize = 14;
    pub const FAN_PERCENTAGE: usize = 15;
    pub const INFO_ACTIVITY_GFX: usize = 19;
    pub const ASIC_POWER: usize = 23;
    /// RDNA3 (RX 7800 XT) expoe a potencia da placa no sensor 73;
    /// o 23 (ASIC) vem nao suportado. LibreHardwareMonitor faz o mesmo.
    pub const BOARD_POWER: usize = 73;
    pub const TEMPERATURE_HOTSPOT: usize = 27;
    pub const TEMPERATURE_CPU: usize = 32;
    pub const CPU_POWER: usize = 33;
}

/// Valor de um sensor PMLog: so vale se o driver marcou supported.
/// Faixa plausivel barra lixo (ex.: -1, 9999) virando numero na tela.
pub fn pmlog_value(sensors: &[(bool, i32)], index: usize, min: i32, max: i32) -> Option<f64> {
    let (supported, value) = sensors.get(index)?;
    if *supported && *value >= min && *value <= max {
        Some(*value as f64)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Memoria compartilhada (MSI Afterburner MAHM / HWiNFO): leituras genericas.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct SharedReading {
    pub name: String,
    pub unit: String,
    pub value: f64,
}

fn norm(s: &str) -> String {
    s.trim().to_lowercase()
}

/// Acha leitura por nomes exatos (Afterburner usa nomes fixos em ingles).
pub fn find_exact<'a>(readings: &'a [SharedReading], names: &[&str]) -> Option<&'a SharedReading> {
    readings
        .iter()
        .find(|r| names.iter().any(|n| norm(&r.name) == *n) && r.value.is_finite())
}

/// Acha leitura HWiNFO por rotulo contendo todos os termos e unidade.
pub fn find_hwinfo<'a>(
    readings: &'a [SharedReading],
    terms: &[&str],
    avoid: &[&str],
    unit_hint: &str,
) -> Option<&'a SharedReading> {
    readings.iter().find(|r| {
        let name = norm(&r.name);
        r.value.is_finite()
            && terms.iter().all(|t| name.contains(t))
            && !avoid.iter().any(|a| name.contains(a))
            && (unit_hint.is_empty() || norm(&r.unit).contains(unit_hint))
    })
}

/// Temperatura plausivel de CPU/GPU (0..=130 C); fora disso, descarta.
pub fn plausible_temp(v: f64) -> Option<f64> {
    if (1.0..=130.0).contains(&v) {
        Some(v)
    } else {
        None
    }
}

/// Clock plausivel de CPU/GPU (100..=10000 MHz).
pub fn plausible_clock_mhz(v: f64) -> Option<f64> {
    if (100.0..=10000.0).contains(&v) {
        Some(v)
    } else {
        None
    }
}

/// Ventoinha plausivel (1..=10000 RPM). Zero nao entra: sensor
/// ausente costuma reportar 0, e 0 RPM inventado e pior que "--".
pub fn plausible_fan_rpm(v: f64) -> Option<f64> {
    if (1.0..=10000.0).contains(&v) {
        Some(v)
    } else {
        None
    }
}

/// Temperatura do log de saude NVMe (SMART/Health Information,
/// pagina 0x02): bytes 1-2 = temperatura composta em Kelvin
/// (little-endian). Tentativa sem admin para disco que nao responde
/// ao descritor de temperatura (1.3.0 item 7); fora da faixa
/// plausivel = None, nunca numero inventado.
pub fn parse_nvme_health_temperature_c(bytes: &[u8]) -> Option<f64> {
    if bytes.len() < 3 {
        return None;
    }
    let kelvin = u16::from_le_bytes([bytes[1], bytes[2]]) as f64;
    let celsius = kelvin - 273.15;
    if (1.0..=100.0).contains(&celsius) {
        Some(celsius.round())
    } else {
        None
    }
}

/// Potencia plausivel (0..=1000 W).
pub fn plausible_power(v: f64) -> Option<f64> {
    if (0.0..=1000.0).contains(&v) {
        Some(v)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Temperatura de disco: STORAGE_TEMPERATURE_DATA_DESCRIPTOR.
// ---------------------------------------------------------------------------

/// Extrai a temperatura (C) do descritor devolvido pelo
/// IOCTL_STORAGE_QUERY_PROPERTY / StorageDeviceTemperatureProperty.
/// Layout conferido no PC real: cabecalho de 24 bytes (Version u32,
/// Size u32, Critical i16, Warning i16, InfoCount u16 em 12, reservado),
/// depois InfoCount registros de 12 bytes a partir do byte 24
/// (Index u16, Temperature i16, ...). Temperatura negativa
/// ou absurda = None (driver sem suporte costuma devolver lixo).
pub fn parse_temperature_descriptor(bytes: &[u8]) -> Option<f64> {
    if bytes.len() < 24 + 12 {
        return None;
    }
    let info_count = u16::from_le_bytes([bytes[12], bytes[13]]) as usize;
    if info_count == 0 || info_count > 16 {
        return None;
    }
    let mut best: Option<i16> = None;
    for i in 0..info_count {
        let off = 24 + i * 12;
        if off + 4 > bytes.len() {
            break;
        }
        let temp = i16::from_le_bytes([bytes[off + 2], bytes[off + 3]]);
        if (1..=100).contains(&temp) {
            best = Some(best.map_or(temp, |b| b.max(temp)));
        }
    }
    best.map(|t| t as f64)
}

// ---------------------------------------------------------------------------
// Rede: escolha da interface ativa.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct NetCandidate {
    pub name: String,
    pub total_received: u64,
    pub total_transmitted: u64,
}

const VIRTUAL_HINTS: &[&str] = &[
    "loopback",
    "vmware",
    "hyper-v",
    "vethernet",
    "tailscale",
    "vpn",
    "virtual",
    "bluetooth",
    "wsl",
];

/// Interface ativa = fisica (nao virtual) com mais trafego acumulado.
/// Sem nenhuma fisica, cai para a de maior trafego entre as demais.
pub fn pick_network_interface(candidates: &[NetCandidate]) -> Option<&NetCandidate> {
    let traffic = |c: &NetCandidate| c.total_received.saturating_add(c.total_transmitted);
    let physical: Vec<&NetCandidate> = candidates
        .iter()
        .filter(|c| {
            let n = norm(&c.name);
            !VIRTUAL_HINTS.iter().any(|h| n.contains(h))
        })
        .collect();
    let pool: Vec<&NetCandidate> = if physical.is_empty() {
        candidates.iter().collect()
    } else {
        physical
    };
    pool.into_iter().max_by_key(|c| traffic(c))
}

// ---------------------------------------------------------------------------
// RTSS (Global\RTSSSharedMemoryV2): mesmo formato que o Sensors.cs do
// painel atual le. Cabecalho: assinatura 'RTSS' @0, appEntrySize @8,
// appArrOffset @12, appArrSize @16. Entrada do app: PID @0, nome ANSI
// de 260 bytes @4, e os campos de frames/tempo nos offsets abaixo
// (variam por versao do RTSS; tenta todos, igual ao painel atual).
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct RtssApp {
    pub pid: u32,
    pub name: String,
    pub fps: f64,
    /// dwTime1: fim do periodo de medicao (tick ms do Windows).
    /// Entrada velha (app parou de apresentar) tem time1 antigo.
    pub time1_ms: u32,
    /// dwFrameTime: tempo do ultimo frame em microssegundos.
    pub frame_time_us: Option<u32>,
    /// Anel de frame times frame a frame, quando valido (1.2.0).
    pub anel: Option<RtssAnel>,
}

/// Anel dwStatFrameTimeBuf[1024] do RTSS: tempo de cada frame em
/// microssegundos, escrita circular. Offsets conferidos no PC real
/// (26/12/2026, RTSS v2.21 / shared memory 0x20015): buffer no
/// offset 924 da entrada do app, posicao de escrita em 5020
/// (avancando ~FPS por segundo, com volta em 1024) e
/// dwStatFrameTimeBufFramerate em 5024 (FPS x10). O campo em 280
/// (dwFrameTime) batia com o ultimo frame do anel nas 3 amostras.
#[derive(Debug, Clone, PartialEq)]
pub struct RtssAnel {
    /// Proxima posicao de escrita (0..1024).
    pub pos: usize,
    /// Os 1024 tempos crus (microssegundos), na ordem do anel.
    pub frame_times_us: Vec<u32>,
}

pub const RTSS_ANEL_OFFSET: usize = 924;
pub const RTSS_ANEL_POS_OFFSET: usize = 5020;
pub const RTSS_ANEL_TAMANHO: usize = 1024;
/// dwFrameTime na entrada do app (microssegundos).
pub const RTSS_FRAME_TIME_OFFSET: usize = 280;

const RTSS_OFFSET_SETS: [(usize, usize, usize); 4] = [
    (276, 268, 272), // frames, time0, time1
    (532, 524, 528),
    (796, 800, 804),
    (280, 284, 288),
];

fn rd_u32(b: &[u8], off: usize) -> Option<u32> {
    b.get(off..off + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// Le as entradas de app do mapa do RTSS. None = mapa invalido/ausente.
/// Lista vazia = RTSS aberto mas sem jogo capturado.
/// Assinatura real conferida no PC (25/12/2026, RTSS v2.15): bytes
/// "SSTR" = 0x52545353 (multichar 'RTSS' do SDK). O Sensors.cs do
/// painel atual compara com 0x53535452 e por isso nao enxerga mais
/// o RTSS; aceitamos as duas para nao quebrar em versao antiga.
pub fn parse_rtss(data: &[u8]) -> Option<Vec<RtssApp>> {
    if data.len() < 20 || !matches!(rd_u32(data, 0)?, 0x5254_5353 | 0x5353_5452) {
        return None;
    }
    let entry_size = rd_u32(data, 8)? as usize;
    let arr_offset = rd_u32(data, 12)? as usize;
    let arr_size = rd_u32(data, 16)? as usize;
    if entry_size == 0 || arr_size > 256 {
        return None;
    }
    if arr_offset.checked_add(arr_size.checked_mul(entry_size)?)? > data.len() {
        return None;
    }
    let mut apps = Vec::new();
    for i in 0..arr_size {
        let b = arr_offset + i * entry_size;
        let pid = rd_u32(data, b).unwrap_or(0);
        if pid == 0 {
            continue;
        }
        let name_bytes = data.get(b + 4..b + 4 + 260).unwrap_or(&[]);
        let end = name_bytes.iter().position(|&c| c == 0).unwrap_or(name_bytes.len());
        let name = String::from_utf8_lossy(&name_bytes[..end]).trim().to_string();
        let mut best = 0.0f64;
        for (o_frames, o_time0, o_time1) in RTSS_OFFSET_SETS {
            if entry_size <= o_frames + 4 {
                continue;
            }
            let frames = rd_u32(data, b + o_frames).unwrap_or(0) as f64;
            let time0 = rd_u32(data, b + o_time0).unwrap_or(0) as f64;
            let time1 = rd_u32(data, b + o_time1).unwrap_or(0) as f64;
            let elapsed = (time1 - time0) / 1000.0;
            if frames > 0.0 && elapsed > 0.01 {
                let fps = frames / elapsed;
                if fps > 0.0 && fps < 5000.0 && fps > best {
                    best = fps;
                }
            }
        }
        if best > 0.0 && !name.is_empty() {
            let frame_time_us = rd_u32(data, b + RTSS_FRAME_TIME_OFFSET)
                .filter(|us| (200..=1_000_000).contains(us));
            // Anel frame a frame: so com shared memory >= 2.5 e
            // entrada grande o bastante, posicao valida e quase
            // todos os tempos nao-zero plausiveis (200us..1s). Sem
            // isso, anel None e a tela usa a media de 1s rotulada.
            let versao = rd_u32(data, 4).unwrap_or(0);
            let anel = if versao >= 0x0002_0005 && entry_size >= RTSS_ANEL_POS_OFFSET + 4 {
                let pos = rd_u32(data, b + RTSS_ANEL_POS_OFFSET).unwrap_or(u32::MAX) as usize;
                if pos < RTSS_ANEL_TAMANHO {
                    let buf: Vec<u32> = (0..RTSS_ANEL_TAMANHO)
                        .map(|k| rd_u32(data, b + RTSS_ANEL_OFFSET + k * 4).unwrap_or(0))
                        .collect();
                    let nao_zero = buf.iter().filter(|v| **v > 0).count();
                    let plausiveis = buf
                        .iter()
                        .filter(|v| (200..=1_000_000).contains(*v))
                        .count();
                    if plausiveis >= 30 && plausiveis * 10 >= nao_zero * 9 {
                        Some(RtssAnel { pos, frame_times_us: buf })
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };
            apps.push(RtssApp {
                pid,
                name,
                fps: best,
                time1_ms: rd_u32(data, b + 272).unwrap_or(0),
                frame_time_us,
                anel,
            });
        }
    }
    Some(apps)
}

/// Frame time medio do segundo (ms) a partir do FPS do RTSS.
/// Sem FPS valido = None (tela mostra "--", nunca inventa).
pub fn frametime_ms(fps: Option<f64>) -> Option<f64> {
    match fps {
        Some(f) if f > 0.0 => Some(1000.0 / f),
        _ => None,
    }
}

/// Media e 1% low das amostras de FPS (mesma conta do Get-FpsStats do
/// painel atual: ordena e pega o indice floor(1% * (n-1))).
pub fn fps_stats(samples: &[f64]) -> (Option<f64>, Option<f64>) {
    let mut valid: Vec<f64> = samples.iter().copied().filter(|v| *v > 0.0 && v.is_finite()).collect();
    if valid.is_empty() {
        return (None, None);
    }
    let average = valid.iter().sum::<f64>() / valid.len() as f64;
    valid.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let index = (0.01 * (valid.len() - 1) as f64).floor() as usize;
    (Some(average), Some(valid[index]))
}

/// Consumo somado CPU+GPU (W). Com uma fonte so, soma o que tem
/// (continua sendo soma parcial); sem nenhuma, None.
pub fn power_total(cpu_w: Option<f64>, gpu_w: Option<f64>) -> Option<f64> {
    match (cpu_w, gpu_w) {
        (Some(c), Some(g)) => Some(c + g),
        (Some(c), None) => Some(c),
        (None, Some(g)) => Some(g),
        (None, None) => None,
    }
}

/// Custo por hora (R$/h) de uma potencia em W com a tarifa R$/kWh.
pub fn cost_per_hour(power_w: f64, tarifa_kwh: f64) -> f64 {
    power_w / 1000.0 * tarifa_kwh
}

/// 1.5.4: total estimado do PC na tomada (W), pedido do Marcio
/// ("bota do pc inteiro"). Sem medidor de tomada e estimativa:
/// (CPU medido + GPU medido + restante estimado [+ monitores])
/// dividido pela eficiencia da fonte. Restante = placa-mae, RAM,
/// discos, ventoinhas, USB/rede (padrao 45 W para o PC dele:
/// B550M, 32 GB, NVMe+2 SSD+HD, ventoinhas). Eficiencia padrao
/// 87% (fonte 80 Plus Bronze/Gold em carga media). Monitores
/// desligados por padrao: PC inteiro = torre na tomada.
/// Sem nenhuma fonte medida, None (nada inventado); com uma so,
/// estima a partir da parcial, igual ao comportamento anterior.
pub fn power_pc_total(
    cpu_w: Option<f64>,
    gpu_w: Option<f64>,
    restante_w: f64,
    eficiencia_percent: f64,
    incluir_monitores: bool,
    monitores_w: f64,
) -> Option<f64> {
    let medido = power_total(cpu_w, gpu_w)?;
    let restante = restante_w.clamp(0.0, 300.0);
    let monitores = if incluir_monitores {
        monitores_w.clamp(0.0, 500.0)
    } else {
        0.0
    };
    let eficiencia = eficiencia_percent.clamp(50.0, 100.0) / 100.0;
    Some((medido + restante + monitores) / eficiencia)
}

// ---------------------------------------------------------------------------
// Configuracao do painel Rust (config.json legivel ao lado do exe).
// Parser minimo do nosso proprio arquivo, tolerante: campo ausente ou
// invalido cai no padrao, nunca quebra a abertura.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub tamanho_letras_percent: u32,
    pub tema: String, // ver TEMAS (2.0.0: presets novos)
    /// 2.0.0 item 10: cor de destaque editavel (#rrggbb) ou ""
    /// para a cor padrao do tema. Vale no painel e no celular.
    pub cor_destaque: String,
    /// 2.0.0 item 10: quanto escurecer atras da foto de fundo
    /// da espera (0-85%) para o relogio continuar legivel.
    pub espera_foto_escurecer_percent: u32,
    pub tarifa_kwh: f64,
    pub avisos: bool,
    pub som_aviso: bool,
    pub celular_ligado: bool,
    pub celular_porta: u16,
    pub celular_senha: String,
    pub ping_host: String,
    /// Fase 4 (troca definitiva): apenas preparados, NAO ativados.
    pub iniciar_com_windows: bool,
    pub atalho_oficial: bool,
    /// 1.1.0 item 3: layout gigante de FPS/temperaturas com jogo.
    pub modo_jogo: bool,
    /// 1.1.0 item 1: checar release nova ao abrir e 1x/dia
    /// (baixar/aplicar continua sendo acao dele).
    pub atualizacao_automatica: bool,
    /// 1.1.0 item 9: alerta no celular via ntfy (desligado padrao).
    pub alerta_celular_ligado: bool,
    /// Topico ntfy gerado no PC dele; segredo local, nunca no repo.
    pub alerta_topico: String,
    /// 1.8.0: limites dos alertas no celular, editaveis no painel
    /// e na pagina pareada. Temperatura critica (CPU/GPU), VRAM
    /// no talo e disco enchendo, em % usado.
    pub alerta_temp_c: f64,
    pub alerta_vram_percent: f64,
    pub alerta_disco_percent: f64,
    /// 1.3.0 item 5: layout do modo jogo: "3cartoes" (padrao, o de
    /// sempre), "fps" (so FPS/frame time gigante), "fps-gpu"
    /// (2 cartoes) ou "completo" (FPS/GPU/CPU/Memoria).
    pub modo_jogo_layout: String,
    /// 1.3.0 item 7: silencia SO o aviso conhecido "temperatura do
    /// disco E: sem leitura sem admin" no rodape. Outros avisos
    /// continuam aparecendo.
    pub silenciar_aviso_temp_disco_e: bool,
    /// 1.4.0 item 8: protecao da telinha. Escurecimento noturno por
    /// horario (overlay do app, sem mexer no brilho de hardware),
    /// com pausa no modo jogo (ele joga de madrugada).
    pub protecao_noturna: bool,
    pub noturno_inicio_hora: u32,
    pub noturno_fim_hora: u32,
    pub noturno_intensidade_percent: u32,
    /// Escurecer com o PC parado: sem jogo, sem interacao
    /// (GetLastInputInfo) e carga baixa por X minutos.
    pub escurecer_parado: bool,
    pub escurecer_parado_minutos: u32,
    pub escurecer_parado_intensidade_percent: u32,
    /// Pixel shift anti burn-in: desloca o conteudo poucos px em
    /// ciclo lento, dentro da margem que ja existe nas bordas.
    pub pixel_shift: bool,
    /// 1.4.0 item 10: tela de descanso fora de jogo (relogio,
    /// consumo/custo do dia e clima), apos idle fora de jogo.
    pub descanso: bool,
    pub descanso_minutos: u32,
    /// 1.6.0: marcador da migracao do padrao do descanso de
    /// 10 para 5 min (pedido dele). Config antiga sem o marcador
    /// e com o padrao antigo (10 ou ausente) vira 5; valor
    /// customizado e preservado, e depois do marcador ate um
    /// 10 escolhido de proposito fica.
    pub descanso_padrao_5min: bool,
    /// 1.7.0: atalho global de teclado para entrar/sair da espera
    /// agora: "ctrl+alt+d" (padrao), "ctrl+alt+r", "ctrl+shift+d"
    /// ou "nenhum". Combinacoes com Ctrl+Alt/Shift nao conflitam
    /// com teclas de jogo.
    pub atalho_espera: String,
    /// 1.5.0: animacoes fluidas (graficos rolando via
    /// requestAnimationFrame). Desligada volta ao desenho de 1s.
    pub animacoes_fluidas: bool,
    /// 1.5.4: total estimado do PC na tomada. Restante estimado
    /// (placa-mae/RAM/discos/ventoinhas/USB), eficiencia da fonte
    /// e monitores opcionais (desligados: torre na tomada).
    pub restante_pc_w: f64,
    pub eficiencia_fonte_percent: f64,
    pub incluir_monitores: bool,
    pub monitores_w: f64,
    /// 1.9.0 item 7: paginas de widgets na espera. Tempo por
    /// pagina e quais paginas entram na rotacao (relogio/clima e
    /// sempre a principal). Agenda desligada por padrao (sem
    /// fonte local sem login; agenda.json opcional ao lado do exe).
    pub espera_pagina_segundos: u32,
    pub espera_pagina_agenda: bool,
    pub espera_pagina_canal: bool,
    pub espera_pagina_musica: bool,
    /// 1.9.0 item 9: avisar (alertas item 6) quando a tendencia
    /// projeta o disco enchendo dentro destes dias.
    pub disco_aviso_dias: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            tamanho_letras_percent: 120,
            tema: "escuro".into(),
            cor_destaque: String::new(),
            espera_foto_escurecer_percent: 55,
            tarifa_kwh: 1.2298,
            avisos: true,
            som_aviso: true,
            celular_ligado: false,
            celular_porta: 8080,
            celular_senha: String::new(),
            ping_host: "8.8.8.8".into(),
            iniciar_com_windows: false,
            atalho_oficial: false,
            modo_jogo: true,
            atualizacao_automatica: true,
            alerta_celular_ligado: false,
            alerta_topico: String::new(),
            alerta_temp_c: 85.0,
            alerta_vram_percent: 95.0,
            alerta_disco_percent: 92.0,
            modo_jogo_layout: "3cartoes".into(),
            silenciar_aviso_temp_disco_e: false,
            // Padroes 1.4.0: noturno 23h-7h leve (25%) e pausado no
            // modo jogo; parado 5 min a 50%; pixel shift ligado;
            // descanso apos 10 min parado fora de jogo. Tudo
            // desligavel nas Configuracoes.
            protecao_noturna: true,
            noturno_inicio_hora: 23,
            noturno_fim_hora: 7,
            noturno_intensidade_percent: 25,
            escurecer_parado: true,
            escurecer_parado_minutos: 5,
            escurecer_parado_intensidade_percent: 50,
            pixel_shift: true,
            descanso: true,
            descanso_minutos: 5,
            descanso_padrao_5min: true,
            atalho_espera: "ctrl+alt+d".into(),
            animacoes_fluidas: true,
            restante_pc_w: 45.0,
            eficiencia_fonte_percent: 87.0,
            incluir_monitores: false,
            monitores_w: 75.0,
            espera_pagina_segundos: 15,
            espera_pagina_agenda: false,
            espera_pagina_canal: true,
            espera_pagina_musica: true,
            disco_aviso_dias: 30,
        }
    }
}

pub(crate) fn cfg_num(text: &str, key: &str) -> Option<f64> {
    let at = text.find(&format!("\"{key}\""))? + key.len() + 2;
    let rest = text[at..].trim_start_matches([':', ' ', '\t', '\r', '\n']);
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.'))
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn cfg_bool(text: &str, key: &str) -> Option<bool> {
    let at = text.find(&format!("\"{key}\""))? + key.len() + 2;
    let rest = text[at..].trim_start_matches([':', ' ', '\t', '\r', '\n']);
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

pub(crate) fn cfg_str(text: &str, key: &str) -> Option<String> {
    let at = text.find(&format!("\"{key}\""))? + key.len() + 2;
    let rest = text[at..].trim_start_matches([':', ' ', '\t', '\r', '\n']);
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => return None,
            },
            c => out.push(c),
        }
    }
    None
}

pub fn parse_config(text: &str) -> Config {
    let d = Config::default();
    let tema = cfg_str(text, "tema").unwrap_or_else(|| d.tema.clone());
    Config {
        tamanho_letras_percent: cfg_num(text, "tamanho_letras_percent")
            .map(|v| (v as u32).clamp(90, 150))
            .unwrap_or(d.tamanho_letras_percent),
        tema: if TEMAS.contains(&tema.as_str()) {
            tema
        } else {
            d.tema
        },
        cor_destaque: cfg_str(text, "cor_destaque")
            .filter(|c| cor_hex_valida(c))
            .unwrap_or_default(),
        espera_foto_escurecer_percent: cfg_num(text, "espera_foto_escurecer_percent")
            .map(|v| (v as i64).clamp(0, 85) as u32)
            .unwrap_or(d.espera_foto_escurecer_percent),
        tarifa_kwh: cfg_num(text, "tarifa_kwh")
            .filter(|v| *v > 0.0 && *v < 100.0)
            .unwrap_or(d.tarifa_kwh),
        avisos: cfg_bool(text, "avisos").unwrap_or(d.avisos),
        som_aviso: cfg_bool(text, "som_aviso").unwrap_or(d.som_aviso),
        celular_ligado: cfg_bool(text, "celular_ligado").unwrap_or(d.celular_ligado),
        celular_porta: cfg_num(text, "celular_porta")
            .map(|v| v as u32)
            .filter(|v| (1024..=65535).contains(v))
            .map(|v| v as u16)
            .unwrap_or(d.celular_porta),
        celular_senha: cfg_str(text, "celular_senha").unwrap_or_default(),
        ping_host: cfg_str(text, "ping_host")
            .filter(|s| !s.trim().is_empty() && s.len() <= 64)
            .unwrap_or(d.ping_host),
        iniciar_com_windows: cfg_bool(text, "iniciar_com_windows").unwrap_or(false),
        atalho_oficial: cfg_bool(text, "atalho_oficial").unwrap_or(false),
        modo_jogo: cfg_bool(text, "modo_jogo").unwrap_or(d.modo_jogo),
        atualizacao_automatica: cfg_bool(text, "atualizacao_automatica")
            .unwrap_or(d.atualizacao_automatica),
        alerta_celular_ligado: cfg_bool(text, "alerta_celular_ligado").unwrap_or(false),
        alerta_topico: cfg_str(text, "alerta_topico")
            .filter(|t| t.len() <= 128 && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or_default(),
        alerta_temp_c: cfg_num(text, "alerta_temp_c")
            .map(|v| v.clamp(50.0, 110.0))
            .unwrap_or(d.alerta_temp_c),
        alerta_vram_percent: cfg_num(text, "alerta_vram_percent")
            .map(|v| v.clamp(50.0, 100.0))
            .unwrap_or(d.alerta_vram_percent),
        alerta_disco_percent: cfg_num(text, "alerta_disco_percent")
            .map(|v| v.clamp(50.0, 100.0))
            .unwrap_or(d.alerta_disco_percent),
        modo_jogo_layout: cfg_str(text, "modo_jogo_layout")
            .filter(|v| ["3cartoes", "fps", "fps-gpu", "completo"].contains(&v.as_str()))
            .unwrap_or_else(|| d.modo_jogo_layout.clone()),
        silenciar_aviso_temp_disco_e: cfg_bool(text, "silenciar_aviso_temp_disco_e")
            .unwrap_or(false),
        protecao_noturna: cfg_bool(text, "protecao_noturna").unwrap_or(d.protecao_noturna),
        noturno_inicio_hora: cfg_num(text, "noturno_inicio_hora")
            .map(|v| v as i64)
            .filter(|v| (0..=23).contains(v))
            .map(|v| v as u32)
            .unwrap_or(d.noturno_inicio_hora),
        noturno_fim_hora: cfg_num(text, "noturno_fim_hora")
            .map(|v| v as i64)
            .filter(|v| (0..=23).contains(v))
            .map(|v| v as u32)
            .unwrap_or(d.noturno_fim_hora),
        noturno_intensidade_percent: cfg_num(text, "noturno_intensidade_percent")
            .map(|v| (v as i64).clamp(0, 70) as u32)
            .unwrap_or(d.noturno_intensidade_percent),
        escurecer_parado: cfg_bool(text, "escurecer_parado").unwrap_or(d.escurecer_parado),
        escurecer_parado_minutos: cfg_num(text, "escurecer_parado_minutos")
            .map(|v| (v as i64).clamp(1, 120) as u32)
            .unwrap_or(d.escurecer_parado_minutos),
        escurecer_parado_intensidade_percent: cfg_num(
            text,
            "escurecer_parado_intensidade_percent",
        )
        .map(|v| (v as i64).clamp(0, 70) as u32)
        .unwrap_or(d.escurecer_parado_intensidade_percent),
        pixel_shift: cfg_bool(text, "pixel_shift").unwrap_or(d.pixel_shift),
        descanso: cfg_bool(text, "descanso").unwrap_or(d.descanso),
        descanso_minutos: {
            let bruto = cfg_num(text, "descanso_minutos")
                .map(|v| (v as i64).clamp(1, 120) as u32);
            let migrado = cfg_bool(text, "descanso_padrao_5min").unwrap_or(false);
            match bruto {
                // Padrao antigo (10) sem marcador: ele pediu 5.
                Some(10) if !migrado => 5,
                Some(v) => v,
                None => d.descanso_minutos,
            }
        },
        descanso_padrao_5min: true,
        atalho_espera: cfg_str(text, "atalho_espera")
            .filter(|v| {
                ["ctrl+alt+d", "ctrl+alt+r", "ctrl+shift+d", "nenhum"].contains(&v.as_str())
            })
            .unwrap_or_else(|| d.atalho_espera.clone()),
        animacoes_fluidas: cfg_bool(text, "animacoes_fluidas")
            .unwrap_or(d.animacoes_fluidas),
        restante_pc_w: cfg_num(text, "restante_pc_w")
            .map(|v| v.clamp(0.0, 300.0))
            .unwrap_or(d.restante_pc_w),
        eficiencia_fonte_percent: cfg_num(text, "eficiencia_fonte_percent")
            .map(|v| v.clamp(50.0, 100.0))
            .unwrap_or(d.eficiencia_fonte_percent),
        incluir_monitores: cfg_bool(text, "incluir_monitores")
            .unwrap_or(d.incluir_monitores),
        monitores_w: cfg_num(text, "monitores_w")
            .map(|v| v.clamp(0.0, 500.0))
            .unwrap_or(d.monitores_w),
        espera_pagina_segundos: cfg_num(text, "espera_pagina_segundos")
            .map(|v| (v as i64).clamp(5, 120) as u32)
            .unwrap_or(d.espera_pagina_segundos),
        espera_pagina_agenda: cfg_bool(text, "espera_pagina_agenda")
            .unwrap_or(d.espera_pagina_agenda),
        espera_pagina_canal: cfg_bool(text, "espera_pagina_canal")
            .unwrap_or(d.espera_pagina_canal),
        espera_pagina_musica: cfg_bool(text, "espera_pagina_musica")
            .unwrap_or(d.espera_pagina_musica),
        disco_aviso_dias: cfg_num(text, "disco_aviso_dias")
            .map(|v| (v as i64).clamp(1, 365) as u32)
            .unwrap_or(d.disco_aviso_dias),
    }
}

pub fn format_config(c: &Config) -> String {
    format!(
        "{{\n  \"tamanho_letras_percent\": {},\n  \"tema\": \"{}\",\n  \"tarifa_kwh\": {},\n  \"avisos\": {},\n  \"som_aviso\": {},\n  \"celular_ligado\": {},\n  \"celular_porta\": {},\n  \"celular_senha\": \"{}\",\n  \"ping_host\": \"{}\",\n  \"iniciar_com_windows\": {},\n  \"atalho_oficial\": {},\n  \"modo_jogo\": {},\n  \"atualizacao_automatica\": {},\n  \"alerta_celular_ligado\": {},\n  \"alerta_topico\": \"{}\",\n  \"alerta_temp_c\": {},\n  \"alerta_vram_percent\": {},\n  \"alerta_disco_percent\": {},\n  \"modo_jogo_layout\": \"{}\",\n  \"silenciar_aviso_temp_disco_e\": {},\n  \"protecao_noturna\": {},\n  \"noturno_inicio_hora\": {},\n  \"noturno_fim_hora\": {},\n  \"noturno_intensidade_percent\": {},\n  \"escurecer_parado\": {},\n  \"escurecer_parado_minutos\": {},\n  \"escurecer_parado_intensidade_percent\": {},\n  \"pixel_shift\": {},\n  \"descanso\": {},\n  \"descanso_minutos\": {},\n  \"descanso_padrao_5min\": {},\n  \"atalho_espera\": \"{}\",\n  \"animacoes_fluidas\": {},\n  \"restante_pc_w\": {},\n  \"eficiencia_fonte_percent\": {},\n  \"incluir_monitores\": {},\n  \"monitores_w\": {},\n  \"espera_pagina_segundos\": {},\n  \"espera_pagina_agenda\": {},\n  \"espera_pagina_canal\": {},\n  \"espera_pagina_musica\": {},\n  \"disco_aviso_dias\": {},\n  \"cor_destaque\": \"{}\",\n  \"espera_foto_escurecer_percent\": {}\n}}\n",
        c.tamanho_letras_percent,
        json_escape(&c.tema),
        c.tarifa_kwh,
        c.avisos,
        c.som_aviso,
        c.celular_ligado,
        c.celular_porta,
        json_escape(&c.celular_senha),
        json_escape(&c.ping_host),
        c.iniciar_com_windows,
        c.atalho_oficial,
        c.modo_jogo,
        c.atualizacao_automatica,
        c.alerta_celular_ligado,
        json_escape(&c.alerta_topico),
        c.alerta_temp_c,
        c.alerta_vram_percent,
        c.alerta_disco_percent,
        json_escape(&c.modo_jogo_layout),
        c.silenciar_aviso_temp_disco_e,
        c.protecao_noturna,
        c.noturno_inicio_hora,
        c.noturno_fim_hora,
        c.noturno_intensidade_percent,
        c.escurecer_parado,
        c.escurecer_parado_minutos,
        c.escurecer_parado_intensidade_percent,
        c.pixel_shift,
        c.descanso,
        c.descanso_minutos,
        c.descanso_padrao_5min,
        json_escape(&c.atalho_espera),
        c.animacoes_fluidas,
        c.restante_pc_w,
        c.eficiencia_fonte_percent,
        c.incluir_monitores,
        c.monitores_w,
        c.espera_pagina_segundos,
        c.espera_pagina_agenda,
        c.espera_pagina_canal,
        c.espera_pagina_musica,
        c.disco_aviso_dias,
        json_escape(&c.cor_destaque),
        c.espera_foto_escurecer_percent,
    )
}

/// Temas prontos (2.0.0 item 10). Os tres primeiros sao os de
/// sempre; roxo/verde/ambar sao presets novos com o mesmo
/// contraste de texto dos temas escuros.
pub const TEMAS: [&str; 6] = ["escuro", "claro", "daltonico", "roxo", "verde", "ambar"];

/// Cor de destaque valida: "#rrggbb" (ou "" = padrao do tema).
pub fn cor_hex_valida(cor: &str) -> bool {
    cor.len() == 7
        && cor.starts_with('#')
        && cor[1..].chars().all(|c| c.is_ascii_hexdigit())
}

// ---------------------------------------------------------------------------
// Espera manual (1.7.0 item 1): "entrar em espera agora" pelo
// botao das Configuracoes, pelo atalho de teclado ou pelo
// celular. A espera forcada NAO e acordada pelo timer de idle:
// so por atividade de verdade (a tela detecta a queda do idle),
// pelo comando de acordar ou pelo atalho de novo. Jogo aberto
// continua tendo prioridade: pedir espera jogando e recusado
// com aviso claro, e se um jogo abrir com a espera forcada, ela
// sai sozinha.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EstadoEspera {
    pub forcada: bool,
    /// QA 2.0.1: acordar (celular/atalho/clique) suprime a
    /// espera por timer ate este unix; sem isso, "Acordar"
    /// pelo celular nao acordava a espera do timer (idle
    /// continua > 5 min e a tela mantinha o relogio).
    pub acordado_ate_unix: u64,
    /// Ultimo estado de jogo que a tela reportou (1x/s).
    pub jogando: bool,
    /// Aviso para mostrar (ex.: recusa durante o jogo).
    pub aviso: Option<String>,
}

impl EstadoEspera {
    /// Pede a espera agora. Jogando: recusa com aviso, sem entrar.
    pub fn pedir_espera(&mut self) -> Result<(), String> {
        if self.jogando {
            let aviso =
                "Jogo aberto: a espera não entra por cima do jogo.".to_string();
            self.aviso = Some(aviso.clone());
            return Err(aviso);
        }
        self.forcada = true;
        self.aviso = None;
        Ok(())
    }

    pub fn acordar(&mut self, agora_unix: u64) {
        self.forcada = false;
        self.aviso = None;
        self.acordado_ate_unix = agora_unix + 60;
    }

    /// Atalho de teclado: entra se nao esta, sai se esta.
    pub fn alternar(&mut self, agora_unix: u64) -> Result<(), String> {
        if self.forcada {
            self.acordar(agora_unix);
            Ok(())
        } else {
            self.pedir_espera()
        }
    }

    /// A tela reporta o jogo 1x/s; jogo abrindo derruba a espera
    /// forcada (prioridade do jogo, igual ao descanso normal).
    pub fn registrar_jogando(&mut self, jogando: bool) {
        self.jogando = jogando;
        if jogando {
            self.forcada = false;
        }
    }
}

// ---------------------------------------------------------------------------
// Recordes persistentes (recordes-rust.json, arquivo proprio; nao mexe
// nos recordes do painel atual).
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Records {
    pub maior_temp_cpu_c: Option<f64>,
    pub maior_temp_gpu_c: Option<f64>,
    pub maior_carga_cpu_percent: Option<f64>,
    pub maior_carga_gpu_percent: Option<f64>,
    pub maior_fps: Option<f64>,
    pub atualizado_em_unix: u64,
}

impl Records {
    /// Atualiza os maximos a partir de um snapshot. Devolve true se
    /// algum recorde mudou (ai vale gravar o arquivo).
    pub fn update(&mut self, s: &Snapshot, now_unix: u64) -> bool {
        let mut changed = false;
        let mut bump = |slot: &mut Option<f64>, value: Option<f64>| {
            if let Some(v) = value.filter(|v| v.is_finite() && *v > 0.0) {
                if slot.map_or(true, |cur| v > cur) {
                    *slot = Some(v);
                    changed = true;
                }
            }
        };
        bump(&mut self.maior_temp_cpu_c, s.cpu_temperature_c);
        bump(&mut self.maior_temp_gpu_c, s.gpu.as_ref().and_then(|g| g.temperature_c));
        bump(&mut self.maior_carga_cpu_percent, Some(s.cpu_percent as f64));
        bump(&mut self.maior_carga_gpu_percent, s.gpu.as_ref().and_then(|g| g.usage_percent));
        bump(&mut self.maior_fps, s.fps.fps);
        if changed {
            self.atualizado_em_unix = now_unix;
        }
        changed
    }

    pub fn to_json(&self) -> String {
        format!(
            "{{\"maior_temp_cpu_c\":{},\"maior_temp_gpu_c\":{},\"maior_carga_cpu_percent\":{},\"maior_carga_gpu_percent\":{},\"maior_fps\":{},\"atualizado_em_unix\":{}}}",
            opt_f64(self.maior_temp_cpu_c, 1),
            opt_f64(self.maior_temp_gpu_c, 1),
            opt_f64(self.maior_carga_cpu_percent, 0),
            opt_f64(self.maior_carga_gpu_percent, 0),
            opt_f64(self.maior_fps, 0),
            self.atualizado_em_unix,
        )
    }

    pub fn parse(text: &str) -> Records {
        Records {
            maior_temp_cpu_c: cfg_num(text, "maior_temp_cpu_c"),
            maior_temp_gpu_c: cfg_num(text, "maior_temp_gpu_c"),
            maior_carga_cpu_percent: cfg_num(text, "maior_carga_cpu_percent"),
            maior_carga_gpu_percent: cfg_num(text, "maior_carga_gpu_percent"),
            maior_fps: cfg_num(text, "maior_fps"),
            atualizado_em_unix: cfg_num(text, "atualizado_em_unix").map(|v| v as u64).unwrap_or(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_basico() {
        assert_eq!(percent_used(50, 100), 50.0);
        assert_eq!(percent_used(0, 100), 0.0);
        assert_eq!(percent_used(100, 100), 100.0);
        assert_eq!(percent_used(10, 0), 0.0);
        assert_eq!(percent_used(200, 100), 100.0);
    }

    #[test]
    fn gib_conversao() {
        assert_eq!(gib(1_073_741_824), 1.0);
        assert_eq!(gib(0), 0.0);
    }

    #[test]
    fn escape_de_caminho_windows() {
        assert_eq!(json_escape("C:\\"), "C:\\\\");
        assert_eq!(json_escape("a\"b"), "a\\\"b");
    }

    #[test]
    fn rate_basico_e_reset() {
        assert_eq!(rate_per_sec(1000, 3000, 2.0), 1000.0);
        assert_eq!(rate_per_sec(3000, 1000, 1.0), 0.0); // contador resetou
        assert_eq!(rate_per_sec(0, 100, 0.0), 0.0);
    }

    #[test]
    fn pmlog_so_suportado_e_plausivel() {
        let sensors = vec![(false, 50), (true, 2400), (true, -1), (true, 9999)];
        assert_eq!(pmlog_value(&sensors, 0, 0, 100), None);
        assert_eq!(pmlog_value(&sensors, 1, 0, 5000), Some(2400.0));
        assert_eq!(pmlog_value(&sensors, 2, 0, 100), None);
        assert_eq!(pmlog_value(&sensors, 3, 0, 130), None);
        assert_eq!(pmlog_value(&sensors, 99, 0, 100), None);
    }

    #[test]
    fn temperatura_descritor_valido() {
        let mut b = vec![0u8; 24 + 24];
        b[12] = 2; // InfoCount
        b[24 + 2] = 41; // temp registro 0
        b[24 + 12 + 2] = 44; // temp registro 1 (maior)
        assert_eq!(parse_temperature_descriptor(&b), Some(44.0));
    }

    #[test]
    fn temperatura_descritor_lixo() {
        assert_eq!(parse_temperature_descriptor(&[]), None);
        let mut b = vec![0u8; 24 + 12];
        b[12] = 1;
        b[26] = 0xFF;
        b[27] = 0xFF; // -1
        assert_eq!(parse_temperature_descriptor(&b), None);
        let mut c = vec![0u8; 24 + 12];
        c[12] = 0; // sem registros
        c[26] = 40;
        assert_eq!(parse_temperature_descriptor(&c), None);
    }

    #[test]
    fn rede_ignora_virtual() {
        let cands = vec![
            NetCandidate { name: "Tailscale".into(), total_received: 9_000_000_000, total_transmitted: 9_000_000_000 },
            NetCandidate { name: "Ethernet".into(), total_received: 5_000_000, total_transmitted: 1_000_000 },
            NetCandidate { name: "VMware Network Adapter VMnet8".into(), total_received: 8_000_000_000, total_transmitted: 0 },
        ];
        assert_eq!(pick_network_interface(&cands).unwrap().name, "Ethernet");
        assert!(pick_network_interface(&[]).is_none());
    }

    #[test]
    fn shared_find() {
        let r = vec![
            SharedReading { name: "GPU temperature".into(), unit: "C".into(), value: 55.0 },
            SharedReading { name: "CPU temperature".into(), unit: "C".into(), value: 62.0 },
            SharedReading { name: "CPU Package Power".into(), unit: "W".into(), value: 45.0 },
        ];
        assert_eq!(find_exact(&r, &["cpu temperature"]).unwrap().value, 62.0);
        assert_eq!(find_hwinfo(&r, &["cpu", "power"], &[], "w").unwrap().value, 45.0);
        assert!(find_exact(&r, &["fan speed"]).is_none());
    }

    #[test]
    fn plausibilidade() {
        assert_eq!(plausible_temp(62.0), Some(62.0));
        assert_eq!(plausible_temp(0.0), None);
        assert_eq!(plausible_temp(999.0), None);
        assert_eq!(plausible_power(180.0), Some(180.0));
        assert_eq!(plausible_power(-5.0), None);
        assert_eq!(plausible_clock_mhz(4650.0), Some(4650.0));
        assert_eq!(plausible_clock_mhz(0.0), None);
        assert_eq!(plausible_fan_rpm(1450.0), Some(1450.0));
        assert_eq!(plausible_fan_rpm(0.0), None);
    }

    #[test]
    fn nvme_health_temperatura() {
        // 44 C = 317,15 K -> 317 nos bytes 1-2 (little-endian).
        let mut b = vec![0u8; 512];
        b[1] = 317u16.to_le_bytes()[0];
        b[2] = 317u16.to_le_bytes()[1];
        assert_eq!(parse_nvme_health_temperature_c(&b), Some(44.0));
        assert_eq!(parse_nvme_health_temperature_c(&[0u8; 512]), None);
        assert_eq!(parse_nvme_health_temperature_c(&[]), None);
    }

    #[test]
    fn json_v3_com_nulls() {
        let s = Snapshot {
            cpu_name: "AMD Ryzen 5 5600X".into(),
            cpu_percent: 12.34,
            cpu_cores: 12,
            cpu_temperature_c: None,
            cpu_power_w: Some(45.26),
            cpu_clock_mhz: Some(4650.0),
            cpu_fan_rpm: None,
            cpu_sensor_source: Some("msi-afterburner".into()),
            ram_total_bytes: 34_359_738_368,
            ram_used_bytes: 17_179_869_184,
            uptime_seconds: 3600,
            gpu: Some(GpuInfo {
                name: "AMD Radeon RX 7800 XT".into(),
                usage_percent: Some(37.0),
                vram_total_bytes: Some(17_179_869_184),
                source: "adl-pmlog".into(),
                ..Default::default()
            }),
            network: Some(NetworkInfo {
                interface: "Ethernet".into(),
                down_bytes_per_sec: 125_000.0,
                up_bytes_per_sec: 8_000.0,
            }),
            power_total_w: Some(122.3),
            power_pc_w: Some(192.3),
            ping_ms: Some(9),
            fps: FpsInfo {
                fps: Some(144.0),
                frametime_ms: Some(6.94),
                average: Some(138.0),
                one_percent_low: Some(99.0),
                game_name: Some("jogo.exe".into()),
                rtss_running: true,
                ..Default::default()
            },
            ultima_sessao: None,
            idle_segundos: Some(42),
            atividade: Default::default(),
            disks: vec![DiskInfo {
                mount: "C:\\".into(),
                total_bytes: 1_073_741_824_000,
                free_bytes: 536_870_912_000,
                temperature_c: Some(44.0),
                physical_disk: Some(1),
                model: Some("Asgard AN4+".into()),
            }],
            notes: vec!["cpu_temperature_c: sem fonte aberta".into()],
        };
        let j = snapshot_to_json(&s);
        assert!(j.contains("\"schema\":3"), "{j}");
        assert!(j.contains("\"power_total_w\":122.3"), "{j}");
        assert!(j.contains("\"ping_ms\":9"), "{j}");
        assert!(j.contains("\"one_percent_low\":99"), "{j}");
        assert!(j.contains("\"game_name\":\"jogo.exe\""), "{j}");
        assert!(j.contains("\"cpu_temperature_c\":null"), "{j}");
        assert!(j.contains("\"cpu_power_w\":45.3"), "{j}");
        assert!(j.contains("\"cpu_clock_mhz\":4650"), "{j}");
        assert!(j.contains("\"idle_segundos\":42"), "{j}");
        assert!(j.contains("\"cpu_fan_rpm\":null"), "{j}");
        assert!(j.contains("\"usage_percent\":37.0"), "{j}");
        assert!(j.contains("\"vram_used_bytes\":null"), "{j}");
        assert!(j.contains("\"temperature_c\":44.0"), "{j}");
        assert!(j.contains("\"down_bytes_per_sec\":125000"), "{j}");
        assert!(j.starts_with('{') && j.ends_with('}'));
    }

    fn rtss_map(apps: &[(u32, &str, u32, u32, u32)]) -> Vec<u8> {
        // entry_size 1024, arr_offset 64; campos no primeiro offset set.
        let mut b = vec![0u8; 64 + apps.len() * 1024];
        b[0..4].copy_from_slice(&0x5254_5353u32.to_le_bytes()); // "SSTR" real
        b[8..12].copy_from_slice(&1024u32.to_le_bytes());
        b[12..16].copy_from_slice(&64u32.to_le_bytes());
        b[16..20].copy_from_slice(&(apps.len() as u32).to_le_bytes());
        for (i, (pid, name, frames, t0, t1)) in apps.iter().enumerate() {
            let base = 64 + i * 1024;
            b[base..base + 4].copy_from_slice(&pid.to_le_bytes());
            b[base + 4..base + 4 + name.len()].copy_from_slice(name.as_bytes());
            b[base + 276..base + 280].copy_from_slice(&frames.to_le_bytes());
            b[base + 268..base + 272].copy_from_slice(&t0.to_le_bytes());
            b[base + 272..base + 276].copy_from_slice(&t1.to_le_bytes());
        }
        b
    }

    #[test]
    fn rtss_com_jogo_e_sem_jogo() {
        let m = rtss_map(&[(1234, "jogo.exe", 1440, 1000, 11000), (0, "", 0, 0, 0)]);
        let apps = parse_rtss(&m).unwrap();
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "jogo.exe");
        assert_eq!(apps[0].fps, 144.0);
        // RTSS aberto sem captura: lista vazia, nao erro.
        assert_eq!(parse_rtss(&rtss_map(&[])), Some(vec![]));
        // Assinatura errada / mapa curto: None.
        assert_eq!(parse_rtss(&[0u8; 64]), None);
        assert_eq!(parse_rtss(&[]), None);
    }


    #[test]
    fn rtss_anel_frame_a_frame() {
        // Entrada grande (como a real, 12416) com anel valido:
        // buffer @924 com 10000us, pos @5020, dwFrameTime @280.
        let entry = 8192usize;
        let mut b = vec![0u8; 64 + entry];
        b[0..4].copy_from_slice(&0x5254_5353u32.to_le_bytes());
        b[4..8].copy_from_slice(&0x0002_0015u32.to_le_bytes()); // v2.21
        b[8..12].copy_from_slice(&(entry as u32).to_le_bytes());
        b[12..16].copy_from_slice(&64u32.to_le_bytes());
        b[16..20].copy_from_slice(&1u32.to_le_bytes());
        let base = 64;
        b[base..base + 4].copy_from_slice(&20632u32.to_le_bytes());
        b[base + 4..base + 4 + 16].copy_from_slice(b"coroq-engine.exe");
        b[base + 268..base + 272].copy_from_slice(&1000u32.to_le_bytes());
        b[base + 272..base + 276].copy_from_slice(&2000u32.to_le_bytes());
        b[base + 276..base + 280].copy_from_slice(&97u32.to_le_bytes());
        b[base + 280..base + 284].copy_from_slice(&10428u32.to_le_bytes());
        for k in 0..RTSS_ANEL_TAMANHO {
            let off = base + RTSS_ANEL_OFFSET + k * 4;
            b[off..off + 4].copy_from_slice(&10000u32.to_le_bytes());
        }
        b[base + RTSS_ANEL_POS_OFFSET..base + RTSS_ANEL_POS_OFFSET + 4]
            .copy_from_slice(&500u32.to_le_bytes());
        let apps = parse_rtss(&b).unwrap();
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].fps, 97.0);
        assert_eq!(apps[0].time1_ms, 2000);
        assert_eq!(apps[0].frame_time_us, Some(10428));
        let anel = apps[0].anel.as_ref().unwrap();
        assert_eq!(anel.pos, 500);
        assert_eq!(anel.frame_times_us.len(), 1024);
        assert!(anel.frame_times_us.iter().all(|v| *v == 10000));

        // Posicao invalida ou buffer lixo: anel None (reserva 1s),
        // nunca frame inventado.
        let mut c = b.clone();
        c[base + RTSS_ANEL_POS_OFFSET..base + RTSS_ANEL_POS_OFFSET + 4]
            .copy_from_slice(&9999u32.to_le_bytes());
        assert!(parse_rtss(&c).unwrap()[0].anel.is_none());
        let mut d = b.clone();
        for k in 0..RTSS_ANEL_TAMANHO {
            let off = base + RTSS_ANEL_OFFSET + k * 4;
            d[off..off + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        }
        assert!(parse_rtss(&d).unwrap()[0].anel.is_none());
        // Versao antiga da shared memory: sem anel.
        let mut e = b;
        e[4..8].copy_from_slice(&0x0002_0000u32.to_le_bytes());
        assert!(parse_rtss(&e).unwrap()[0].anel.is_none());
    }

    #[test]
    fn fps_stats_media_e_low() {
        let (avg, low) = fps_stats(&[100.0, 120.0, 80.0, 0.0, -5.0]);
        assert_eq!(avg, Some(100.0));
        assert_eq!(low, Some(80.0));
        assert_eq!(fps_stats(&[]), (None, None));
        let many: Vec<f64> = (1..=100).map(|v| v as f64).collect();
        let (avg, low) = fps_stats(&many);
        assert_eq!(avg, Some(50.5));
        assert_eq!(low, Some(1.0)); // floor(0.01*99)=0, igual ao painel atual
    }

    #[test]
    fn frametime_derivado_do_fps() {
        assert!((frametime_ms(Some(88.0)).unwrap() - 11.3636).abs() < 0.001);
        assert_eq!(frametime_ms(Some(50.0)), Some(20.0));
        assert_eq!(frametime_ms(None), None);
        assert_eq!(frametime_ms(Some(0.0)), None);
    }

    #[test]
    fn potencia_total_e_custo() {
        assert_eq!(power_total(Some(70.0), Some(80.0)), Some(150.0));
        assert_eq!(power_total(None, Some(80.0)), Some(80.0));
        assert_eq!(power_total(None, None), None);
        // 150 W com tarifa 1,2298 = R$ 0,18447/h
        assert!((cost_per_hour(150.0, 1.2298) - 0.18447).abs() < 1e-9);
    }

    #[test]
    fn total_estimado_do_pc() {
        // Exemplo do pedido: CPU 75 + GPU 204 + restante 45
        // = 324 / 0,87 = 372,4 W na tomada.
        let v = power_pc_total(Some(75.0), Some(204.0), 45.0, 87.0, false, 75.0).unwrap();
        assert!((v - 372.4138).abs() < 0.001, "{v}");
        // Monitores ligados somam antes da eficiencia.
        let m = power_pc_total(Some(75.0), Some(204.0), 45.0, 87.0, true, 75.0).unwrap();
        assert!((m - 458.6207).abs() < 0.001, "{m}");
        // Sem fonte medida: nada inventado.
        assert_eq!(power_pc_total(None, None, 45.0, 87.0, false, 75.0), None);
        // Uma fonte so: estima da parcial (comportamento anterior).
        let parcial = power_pc_total(None, Some(204.0), 45.0, 87.0, false, 75.0).unwrap();
        assert!((parcial - 286.2069).abs() < 0.001, "{parcial}");
        // Eficiencia fora da faixa e limitada, nao quebra.
        let lim = power_pc_total(Some(100.0), None, 0.0, 10.0, false, 0.0).unwrap();
        assert!((lim - 200.0).abs() < 1e-9, "{lim}");
    }

    #[test]
    fn config_antiga_ganha_padroes_do_total_do_pc() {
        // Config de antes da 1.5.4, sem os campos novos.
        let c = parse_config("{\"tarifa_kwh\": 1.2298, \"animacoes_fluidas\": true}");
        assert_eq!(c.restante_pc_w, 45.0);
        assert_eq!(c.eficiencia_fonte_percent, 87.0);
        assert!(!c.incluir_monitores);
        assert_eq!(c.monitores_w, 75.0);
    }

    #[test]
    fn descanso_migra_padrao_antigo_10_para_5() {
        // 1.6.0: config antiga no padrao (10 ou ausente) vira 5,
        // que foi o que ele pediu; customizado fica; com o
        // marcador, ate um 10 escolhido depois e preservado.
        assert_eq!(parse_config("{\"descanso_minutos\": 10}").descanso_minutos, 5);
        assert_eq!(parse_config("{}").descanso_minutos, 5);
        assert_eq!(parse_config("{\"descanso_minutos\": 20}").descanso_minutos, 20);
        assert_eq!(parse_config("{\"descanso_minutos\": 3}").descanso_minutos, 3);
        assert_eq!(
            parse_config("{\"descanso_minutos\": 10, \"descanso_padrao_5min\": true}")
                .descanso_minutos,
            10
        );
        // A config real dele (so campos antigos) migra para 5.
        let dele = parse_config(
            "{\"tamanho_letras_percent\": 120, \"iniciar_com_windows\": true}",
        );
        assert_eq!(dele.descanso_minutos, 5);
        assert!(dele.descanso_padrao_5min);
    }

    #[test]
    fn config_ida_e_volta_e_lixo() {
        let c = Config {
            tamanho_letras_percent: 135,
            tema: "daltonico".into(),
            cor_destaque: "#a855f7".into(),
            espera_foto_escurecer_percent: 40,
            tarifa_kwh: 1.2298,
            avisos: true,
            som_aviso: false,
            celular_ligado: true,
            celular_porta: 8080,
            celular_senha: "segredo \"x\"".into(),
            ping_host: "8.8.8.8".into(),
            iniciar_com_windows: false,
            atalho_oficial: false,
            modo_jogo: false,
            atualizacao_automatica: false,
            alerta_celular_ligado: true,
            alerta_topico: "sensor-panel-abc123".into(),
            alerta_temp_c: 90.0,
            alerta_vram_percent: 97.0,
            alerta_disco_percent: 95.0,
            modo_jogo_layout: "completo".into(),
            silenciar_aviso_temp_disco_e: true,
            protecao_noturna: false,
            noturno_inicio_hora: 22,
            noturno_fim_hora: 6,
            noturno_intensidade_percent: 40,
            escurecer_parado: false,
            escurecer_parado_minutos: 15,
            escurecer_parado_intensidade_percent: 60,
            pixel_shift: false,
            descanso: false,
            descanso_minutos: 20,
            descanso_padrao_5min: true,
            atalho_espera: "ctrl+alt+r".into(),
            animacoes_fluidas: false,
            restante_pc_w: 60.0,
            eficiencia_fonte_percent: 90.0,
            incluir_monitores: true,
            monitores_w: 80.0,
            espera_pagina_segundos: 20,
            espera_pagina_agenda: true,
            espera_pagina_canal: false,
            espera_pagina_musica: false,
            disco_aviso_dias: 45,
        };
        assert_eq!(parse_config(&format_config(&c)), c);
        // Lixo/ausente = padroes (celular desligado, tarifa 1,2298).
        let d = parse_config("nada a ver");
        assert_eq!(d, Config::default());
        assert!(!d.celular_ligado && d.tarifa_kwh == 1.2298);
        // Valores fora da faixa sao limitados, nao quebram.
        let e = parse_config("{\"tamanho_letras_percent\": 999, \"tema\": \"banana\", \"celular_porta\": 80, \"modo_jogo_layout\": \"banana\"}");
        assert_eq!(e.tamanho_letras_percent, 150);
        assert_eq!(e.tema, "escuro");
        // 2.0.0: presets novos valem; cor invalida cai no padrao.
        assert_eq!(parse_config("{\"tema\": \"roxo\"}").tema, "roxo");
        assert_eq!(parse_config("{\"cor_destaque\": \"vermelho\"}").cor_destaque, "");
        assert_eq!(parse_config("{\"cor_destaque\": \"#22c55e\"}").cor_destaque, "#22c55e");
        assert_eq!(e.celular_porta, 8080);
        assert_eq!(e.modo_jogo_layout, "3cartoes");
        assert!(!e.silenciar_aviso_temp_disco_e);
        // Padroes 1.4.0 e limites dos campos novos.
        assert!(d.protecao_noturna && d.noturno_inicio_hora == 23 && d.noturno_fim_hora == 7);
        assert!(d.noturno_intensidade_percent == 25 && d.escurecer_parado);
        assert!(d.escurecer_parado_minutos == 5 && d.pixel_shift);
        assert!(d.descanso && d.descanso_minutos == 5);
        // 1.8.0: limites de alerta padrao e clamp.
        assert_eq!((d.alerta_temp_c, d.alerta_vram_percent, d.alerta_disco_percent), (85.0, 95.0, 92.0));
        let lim = parse_config("{\"alerta_temp_c\": 999, \"alerta_vram_percent\": 1, \"alerta_disco_percent\": 88}");
        assert_eq!((lim.alerta_temp_c, lim.alerta_vram_percent, lim.alerta_disco_percent), (110.0, 50.0, 88.0));
        // 1.5.0: animacoes fluidas ligadas por padrao; config
        // antiga sem o campo tambem liga (padrao), desligar persiste.
        assert!(d.animacoes_fluidas);
        assert!(!parse_config("{\"animacoes_fluidas\": false}").animacoes_fluidas);
        let f = parse_config(
            "{\"noturno_inicio_hora\": 99, \"noturno_intensidade_percent\": 500, \"descanso_minutos\": 0}",
        );
        assert_eq!(f.noturno_inicio_hora, 23);
        assert_eq!(f.noturno_intensidade_percent, 70);
        assert_eq!(f.descanso_minutos, 1);
    }

    #[test]
    fn espera_manual_e_prioridade_do_jogo() {
        let mut e = EstadoEspera::default();
        assert!(e.pedir_espera().is_ok() && e.forcada);
        // Timer nao acorda: so acordar/alternar/atividade (tela).
        e.acordar(1_000);
        assert!(!e.forcada);
        // QA 2.0.1: acordar suprime a espera por timer por 60 s.
        assert_eq!(e.acordado_ate_unix, 1_060);
        assert!(e.alternar(2_000).is_ok() && e.forcada);
        assert!(e.alternar(3_000).is_ok() && !e.forcada);
        assert_eq!(e.acordado_ate_unix, 3_060);
        // Jogando: recusa com aviso claro e nao entra.
        e.registrar_jogando(true);
        let erro = e.pedir_espera().unwrap_err();
        assert!(erro.contains("Jogo aberto"), "{erro}");
        assert!(!e.forcada && e.aviso.is_some());
        // Jogo abrindo com a espera forcada: ela sai sozinha.
        e.registrar_jogando(false);
        assert!(e.pedir_espera().is_ok() && e.forcada);
        e.registrar_jogando(true);
        assert!(!e.forcada);
        // Atalho da config: padrao e valores invalidos.
        assert_eq!(Config::default().atalho_espera, "ctrl+alt+d");
        assert_eq!(
            parse_config("{\"atalho_espera\": \"banana\"}").atalho_espera,
            "ctrl+alt+d"
        );
        assert_eq!(
            parse_config("{\"atalho_espera\": \"nenhum\"}").atalho_espera,
            "nenhum"
        );
    }

    #[test]
    fn recordes_so_sobem() {
        let mut r = Records::default();
        let mut s = Snapshot {
            cpu_name: "CPU".into(),
            cpu_percent: 50.0,
            cpu_cores: 12,
            cpu_temperature_c: Some(60.0),
            cpu_power_w: None,
            cpu_clock_mhz: None,
            cpu_fan_rpm: None,
            cpu_sensor_source: None,
            ram_total_bytes: 1,
            ram_used_bytes: 0,
            uptime_seconds: 1,
            gpu: Some(GpuInfo {
                temperature_c: Some(52.0),
                usage_percent: Some(90.0),
                ..Default::default()
            }),
            network: None,
            power_total_w: None,
            power_pc_w: None,
            ping_ms: None,
            fps: FpsInfo { fps: Some(144.0), ..Default::default() },
            ultima_sessao: None,
            idle_segundos: None,
            atividade: Default::default(),
            disks: vec![],
            notes: vec![],
        };
        assert!(r.update(&s, 1000));
        assert_eq!(r.maior_temp_gpu_c, Some(52.0));
        assert_eq!(r.maior_fps, Some(144.0));
        assert_eq!(r.atualizado_em_unix, 1000);
        // Leitura menor nao muda nada nem o carimbo.
        s.cpu_temperature_c = Some(40.0);
        s.fps.fps = Some(60.0);
        assert!(!r.update(&s, 2000));
        assert_eq!(r.maior_temp_cpu_c, Some(60.0));
        assert_eq!(r.atualizado_em_unix, 1000);
        // Ida e volta pelo arquivo.
        assert_eq!(Records::parse(&r.to_json()), r);
    }
}
