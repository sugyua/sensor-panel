//! Atividade de verdade (1.6.0): mouse/teclado do sistema inteiro
//! (GetLastInputInfo, em win.rs) + controle (DualSense via HID cru
//! e Xbox via XInput, leitura em win.rs). Aqui fica so a logica
//! pura e testavel: o que conta como atividade num report, a zona
//! morta contra drift e a uniao das fontes num idle unico.
//!
//! Privacidade: so o INSTANTE da ultima atividade e guardado.
//! Nenhuma tecla/botao e registrado, em lugar nenhum.

use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Zona morta dos analogicos do DualSense (0-255, centro 128):
/// drift tipico fica abaixo de ~10; 28 (~22%) so conta movimento
/// de verdade, sem exigir empurrar o analogico ate o fim.
pub const DUALSENSE_ZONA_MORTA: i32 = 28;
/// Gatilho analogico (0-255) acima disso conta como atividade.
pub const DUALSENSE_GATILHO_MIN: u8 = 30;
/// Zona morta dos analogicos XInput (-32768..32767).
pub const XINPUT_ZONA_MORTA: i32 = 8000;
/// Gatilho XInput (0-255) acima disso conta como atividade.
pub const XINPUT_GATILHO_MIN: u8 = 30;

/// Estado do controle compartilhado entre a thread de leitura
/// (win.rs, polling ~8x/s) e quem monta o snapshot/diagnostico.
#[derive(Debug, Clone, Default)]
pub struct EstadoControle {
    /// Algum controle reconhecido conectado agora (DualSense ou
    /// Xbox/XInput).
    pub conectado: bool,
    /// Nome amigavel para o diagnostico ("DualSense (PS5)",
    /// "Controle Xbox (XInput)").
    pub nome: Option<String>,
    /// Instante da ultima atividade de verdade no controle.
    /// None = conectado mas ainda sem uso desde que o painel abriu.
    pub ultima_atividade: Option<Instant>,
}

pub type AtividadeCompartilhada = Arc<Mutex<EstadoControle>>;

pub fn nova_atividade_compartilhada() -> AtividadeCompartilhada {
    Arc::new(Mutex::new(EstadoControle::default()))
}

/// Segundos desde a ultima atividade no controle, se houve alguma.
pub fn controle_idle_segundos(estado: &EstadoControle, agora: Instant) -> Option<u64> {
    estado
        .ultima_atividade
        .map(|t| agora.saturating_duration_since(t).as_secs())
}

/// Idle unificado: o menor entre mouse/teclado (sistema) e
/// controle. Sem nenhuma fonte = None (descanso nao entra no
/// chute, como sempre).
pub fn idle_unificado(sistema: Option<u64>, controle: Option<u64>) -> Option<u64> {
    match (sistema, controle) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

/// Qual fonte teve a atividade mais recente (para o diagnostico
/// das Configuracoes). GetLastInputInfo nao separa mouse de
/// teclado, entao os dois sao uma fonte so no rotulo.
pub fn fonte_ultima_atividade(
    sistema: Option<u64>,
    controle: Option<u64>,
) -> Option<&'static str> {
    match (sistema, controle) {
        (Some(a), Some(b)) => Some(if b < a { "controle" } else { "mouse-teclado" }),
        (Some(_), None) => Some("mouse-teclado"),
        (None, Some(_)) => Some("controle"),
        (None, None) => None,
    }
}

fn eixo_dualsense_ativo(v: u8) -> bool {
    (v as i32 - 128).abs() > DUALSENSE_ZONA_MORTA
}

/// O report de entrada do DualSense mostra uso de verdade?
/// USB: report 0x01 (64 bytes, dados do byte 1). Bluetooth
/// completo: 0x31 (78 bytes, dados do byte 2 — um byte a mais de
/// sequencia). Bluetooth simples: 0x01 curto (10 bytes, layout do
/// DualShock: eixos, botoes, gatilhos). Layout confirmado no
/// hid-playstation do kernel e no DualSense real do Marcio (USB).
pub fn dualsense_ativo(report: &[u8]) -> bool {
    if report.is_empty() {
        return false;
    }
    // Onde comeca o corpo comum (LX, LY, RX, RY, L2, R2, seq,
    // botoes0, botoes1, botoes2...).
    let base = match report[0] {
        0x01 if report.len() >= 64 => 1, // USB completo
        0x31 if report.len() >= 78 => 2, // Bluetooth completo
        0x01 if report.len() >= 10 => {
            // Bluetooth simples: LX LY RX RY botoes0 botoes1
            // botoes2 L2 R2 (sem byte de sequencia).
            let eixos = report[1..5].iter().any(|&v| eixo_dualsense_ativo(v));
            let botoes = (report[5] & 0xF0) != 0
                || (report[5] & 0x0F) < 8
                || report[6] != 0
                || (report[7] & 0xF7) != 0;
            let gatilhos =
                report[8] > DUALSENSE_GATILHO_MIN || report[9] > DUALSENSE_GATILHO_MIN;
            return eixos || botoes || gatilhos;
        }
        _ => return false,
    };
    if report.len() < base + 10 {
        return false;
    }
    let b = &report[base..];
    // b[0..4] analogicos, b[4]/b[5] gatilhos analogicos,
    // b[6] sequencia, b[7] d-pad (nibble baixo, 8 = neutro) +
    // quadrado/X/bola/triangulo, b[8] L1/R1/L2/R2/create/options/
    // L3/R3, b[9] PS/touchpad/mute (+ paddles no Edge; o bit
    // reservado 0x08 nao conta).
    let eixos = b[0..4].iter().any(|&v| eixo_dualsense_ativo(v));
    let gatilhos = b[4] > DUALSENSE_GATILHO_MIN || b[5] > DUALSENSE_GATILHO_MIN;
    let botoes = (b[7] & 0xF0) != 0 || (b[7] & 0x0F) < 8 || b[8] != 0 || (b[9] & 0xF7) != 0;
    eixos || gatilhos || botoes
}

/// Estado XInput (Xbox) mostra uso de verdade? Botoes = bitmask
/// wButtons, analogicos -32768..32767, gatilhos 0..255.
pub fn xinput_ativo(
    botoes: u16,
    lx: i16,
    ly: i16,
    rx: i16,
    ry: i16,
    lt: u8,
    rt: u8,
) -> bool {
    if botoes != 0 || lt > XINPUT_GATILHO_MIN || rt > XINPUT_GATILHO_MIN {
        return true;
    }
    [lx, ly, rx, ry]
        .iter()
        .any(|&v| (v as i32).abs() > XINPUT_ZONA_MORTA)
}

/// Informacao de atividade que vai no snapshot (diagnostico das
/// Configuracoes + idle unificado ja aplicado em idle_segundos).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AtividadeInfo {
    /// Idle de mouse/teclado do sistema (GetLastInputInfo).
    pub mouse_teclado_idle_segundos: Option<u64>,
    /// Idle do controle (None = sem controle ou sem uso ainda).
    pub controle_idle_segundos: Option<u64>,
    pub controle_conectado: bool,
    pub controle_nome: Option<String>,
    /// "mouse-teclado" | "controle" | None.
    pub fonte_ultima: Option<String>,
}

impl AtividadeInfo {
    pub fn montar(
        sistema_idle: Option<u64>,
        estado: &EstadoControle,
        agora: Instant,
    ) -> (Option<u64>, AtividadeInfo) {
        let controle_idle = controle_idle_segundos(estado, agora);
        let unificado = idle_unificado(sistema_idle, controle_idle);
        let info = AtividadeInfo {
            mouse_teclado_idle_segundos: sistema_idle,
            controle_idle_segundos: controle_idle,
            controle_conectado: estado.conectado,
            controle_nome: estado.nome.clone(),
            fonte_ultima: fonte_ultima_atividade(sistema_idle, controle_idle)
                .map(|s| s.to_string()),
        };
        (unificado, info)
    }

    pub fn to_json(&self, idle_unificado_segundos: Option<u64>) -> String {
        fn opt(v: Option<u64>) -> String {
            v.map(|n| n.to_string()).unwrap_or_else(|| "null".into())
        }
        let nome = match &self.controle_nome {
            Some(n) => format!("\"{}\"", crate::json_escape(n)),
            None => "null".into(),
        };
        let fonte = match &self.fonte_ultima {
            Some(f) => format!("\"{}\"", crate::json_escape(f)),
            None => "null".into(),
        };
        format!(
            "{{\"idle_segundos\":{},\"mouse_teclado_idle_segundos\":{},\"controle_idle_segundos\":{},\"controle_conectado\":{},\"controle_nome\":{},\"fonte_ultima\":{}}}",
            opt(idle_unificado_segundos),
            opt(self.mouse_teclado_idle_segundos),
            opt(self.controle_idle_segundos),
            self.controle_conectado,
            nome,
            fonte,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn report_usb() -> Vec<u8> {
        let mut r = vec![0u8; 64];
        r[0] = 0x01;
        r[1] = 128;
        r[2] = 128;
        r[3] = 128;
        r[4] = 128;
        r[8] = 0x08; // d-pad neutro
        r
    }

    #[test]
    fn dualsense_parado_e_drift_nao_contam() {
        assert!(!dualsense_ativo(&report_usb()));
        let mut drift = report_usb();
        drift[1] = 128 + 12; // drift tipico
        drift[2] = 128 - 9;
        drift[5] = 8; // gatilho encostado de leve
        assert!(!dualsense_ativo(&drift));
        assert!(!dualsense_ativo(&[]));
        assert!(!dualsense_ativo(&[0x02; 64]));
    }

    #[test]
    fn dualsense_uso_de_verdade_conta() {
        // Analogico empurrado (o caso real: LY no topo jogando).
        let mut r = report_usb();
        r[2] = 0;
        assert!(dualsense_ativo(&r));
        // Botao X (byte 8, bit 0x20).
        let mut r = report_usb();
        r[8] = 0x08 | 0x20;
        assert!(dualsense_ativo(&r));
        // D-pad para cima (nibble 0).
        let mut r = report_usb();
        r[8] = 0x00;
        assert!(dualsense_ativo(&r));
        // L1 (byte 9) e PS (byte 10).
        let mut r = report_usb();
        r[9] = 0x01;
        assert!(dualsense_ativo(&r));
        let mut r = report_usb();
        r[10] = 0x01;
        assert!(dualsense_ativo(&r));
        // Gatilho analogico.
        let mut r = report_usb();
        r[6] = 200;
        assert!(dualsense_ativo(&r));
    }

    #[test]
    fn dualsense_bluetooth_completo_e_simples() {
        // 0x31: corpo comeca um byte depois (byte 2).
        let mut r = vec![0u8; 78];
        r[0] = 0x31;
        r[2] = 128;
        r[3] = 128;
        r[4] = 128;
        r[5] = 128;
        r[9] = 0x08;
        assert!(!dualsense_ativo(&r));
        r[3] = 255; // LY todo para baixo
        assert!(dualsense_ativo(&r));
        // Simples 0x01 de 10 bytes.
        let mut s = vec![0u8; 10];
        s[0] = 0x01;
        s[1] = 128;
        s[2] = 128;
        s[3] = 128;
        s[4] = 128;
        s[5] = 0x08;
        assert!(!dualsense_ativo(&s));
        s[6] = 0x02; // R1
        assert!(dualsense_ativo(&s));
    }

    #[test]
    fn xinput_zona_morta_e_uso() {
        assert!(!xinput_ativo(0, 3000, -2000, 0, 0, 0, 0));
        assert!(xinput_ativo(0x1000, 0, 0, 0, 0, 0, 0)); // A
        assert!(xinput_ativo(0, 20000, 0, 0, 0, 0, 0));
        assert!(xinput_ativo(0, 0, 0, 0, 0, 0, 200));
    }

    #[test]
    fn idle_unificado_e_fonte() {
        assert_eq!(idle_unificado(Some(600), Some(5)), Some(5));
        assert_eq!(idle_unificado(Some(3), Some(600)), Some(3));
        assert_eq!(idle_unificado(None, Some(7)), Some(7));
        assert_eq!(idle_unificado(None, None), None);
        assert_eq!(fonte_ultima_atividade(Some(600), Some(5)), Some("controle"));
        assert_eq!(
            fonte_ultima_atividade(Some(3), Some(600)),
            Some("mouse-teclado")
        );
        assert_eq!(fonte_ultima_atividade(None, None), None);
    }

    #[test]
    fn montar_com_controle_ativo_zera_o_timer() {
        let agora = Instant::now();
        let estado = EstadoControle {
            conectado: true,
            nome: Some("DualSense (PS5)".into()),
            ultima_atividade: Some(agora - Duration::from_secs(2)),
        };
        // Mouse/teclado parados ha 10 min, controle usado ha 2 s:
        // o descanso NAO pode entrar.
        let (unificado, info) = AtividadeInfo::montar(Some(600), &estado, agora);
        assert_eq!(unificado, Some(2));
        assert_eq!(info.fonte_ultima.as_deref(), Some("controle"));
        assert!(info.controle_conectado);
        let json = info.to_json(unificado);
        assert!(json.contains("\"idle_segundos\":2"), "{json}");
        assert!(json.contains("\"fonte_ultima\":\"controle\""), "{json}");
    }
}
