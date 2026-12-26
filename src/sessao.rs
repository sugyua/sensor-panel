//! Sessao de jogo (1.2.0, itens 1-2 do lote A): frame time real
//! frame a frame, 1%/0,1% low, stutters e o resumo ao fechar o jogo.
//!
//! Fonte do frame a frame: o anel `dwStatFrameTimeBuf[1024]` do RTSS
//! (memoria compartilhada, sem admin e sem programa novo). Cada
//! posicao guarda o tempo de um frame em microssegundos; conferido
//! no PC real em 26/12/2026 (RTSS v2.21, Coroq a ~97 FPS: anel no
//! offset 924 da entrada do app, posicao de escrita no offset 5020
//! avancando ~97/s, media do anel 10,48 ms). Sem anel valido, cai
//! para as amostras de 1s (media do segundo) e rotula a fonte —
//! nunca chama media de frame time real.
//!
//! Definicoes (documentadas tambem no LEIA-ME):
//! - 1% / 0,1% low: media do frame time dos piores 1% / 0,1% frames
//!   da sessao, convertida para FPS (1000 / ms). 0,1% low so aparece
//!   com pelo menos 1000 frames capturados; antes disso, "--".
//! - Stutter: frame com tempo maior que 2x a mediana dos ultimos
//!   120 frames E maior que 25 ms (com pelo menos 30 frames de
//!   historico). O piso de 25 ms evita contar variacao normal de
//!   jogo rapido (ex.: 15 ms a 144 FPS) como travada.
//! - Frame acima de 1000 ms (carregamento/pausa) nao entra nas
//!   contas: e pausa, nao desempenho.
//! - Resumo so para sessao de 60s ou mais (abertura acidental nao
//!   mostra tela). Custo = W medio das amostras x horas x tarifa;
//!   W e a soma parcial CPU+GPU, nao a tomada.

use crate::{cfg_num, cfg_str, json_escape, opt_f64};

/// Duracao minima para mostrar/guardar o resumo da sessao.
pub const SESSAO_MINIMA_SEGUNDOS: f64 = 60.0;
/// Stutter = frame acima deste fator da mediana recente...
pub const STUTTER_FATOR_MEDIANA: f64 = 2.0;
/// ...e acima deste piso absoluto (ms).
pub const STUTTER_MINIMO_MS: f64 = 25.0;
/// Janela da mediana recente (frames).
pub const JANELA_MEDIANA_FRAMES: usize = 120;
/// Historico minimo para julgar stutter.
pub const HISTORICO_MINIMO_STUTTER: usize = 30;
/// Frames minimos para o 0,1% low fazer sentido.
pub const FRAMES_MINIMOS_ZERO_UM_LOW: usize = 1000;
/// Teto de frames guardados por sessao (~5h a 100 FPS; alem disso
/// para de acumular frame a frame, o resto da sessao continua).
pub const MAX_FRAMES_SESSAO: usize = 2_000_000;
/// Frame plausivel para as contas (ms): fora disso e pausa/lixo.
pub const FRAME_MIN_MS: f64 = 0.2;
pub const FRAME_MAX_MS: f64 = 1000.0;

fn valido(ft_ms: f64) -> bool {
    ft_ms.is_finite() && (FRAME_MIN_MS..=FRAME_MAX_MS).contains(&ft_ms)
}

/// Mediana de uma lista (None se vazia).
pub fn mediana(valores: &[f64]) -> Option<f64> {
    let mut v: Vec<f64> = valores.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let meio = v.len() / 2;
    if v.len() % 2 == 1 {
        Some(v[meio])
    } else {
        Some((v[meio - 1] + v[meio]) / 2.0)
    }
}

/// FPS dos piores `fracao` frames (ex.: 0.01 = 1% low): media do
/// frame time deles convertida para FPS. None sem frame valido.
pub fn low_fps(frame_times_ms: &[f64], fracao: f64) -> Option<f64> {
    let mut v: Vec<f64> = frame_times_ms.iter().copied().filter(|x| valido(*x)).collect();
    if v.is_empty() || fracao <= 0.0 {
        return None;
    }
    v.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    let n = ((fracao * v.len() as f64).ceil() as usize).clamp(1, v.len());
    let media_piores = v[..n].iter().sum::<f64>() / n as f64;
    if media_piores > 0.0 {
        Some(1000.0 / media_piores)
    } else {
        None
    }
}

/// Este frame e um stutter, dado o historico recente (sem ele)?
pub fn eh_stutter(ft_ms: f64, historico_recente: &[f64]) -> bool {
    if !valido(ft_ms) || historico_recente.len() < HISTORICO_MINIMO_STUTTER {
        return false;
    }
    match mediana(historico_recente) {
        Some(m) => ft_ms > STUTTER_MINIMO_MS && ft_ms > STUTTER_FATOR_MEDIANA * m,
        None => false,
    }
}

/// Sessao de jogo em andamento (acumula enquanto o jogo esta aberto).
#[derive(Debug, Clone, PartialEq)]
pub struct SessaoAtual {
    pub jogo: String,
    pub inicio_unix: u64,
    /// Frame times reais (ms), na ordem em que aconteceram.
    pub frames_ms: Vec<f64>,
    /// Amostras de FPS de 1s (reserva quando nao ha anel do RTSS).
    pub fps_amostras: Vec<f64>,
    pub stutters: u64,
    pub gpu_temp_max_c: Option<f64>,
    pub cpu_temp_max_c: Option<f64>,
    potencia_soma_w: f64,
    potencia_amostras: u64,
    /// True se pelo menos um frame veio do anel do RTSS.
    pub tem_frame_a_frame: bool,
}

impl SessaoAtual {
    pub fn nova(jogo: String, inicio_unix: u64) -> SessaoAtual {
        SessaoAtual {
            jogo,
            inicio_unix,
            frames_ms: Vec::new(),
            fps_amostras: Vec::new(),
            stutters: 0,
            gpu_temp_max_c: None,
            cpu_temp_max_c: None,
            potencia_soma_w: 0.0,
            potencia_amostras: 0,
            tem_frame_a_frame: false,
        }
    }

    /// Registra frames novos (ms, em ordem) e conta os stutters.
    /// Devolve quantos stutters novos apareceram.
    pub fn registrar_frames(&mut self, novos_ms: &[f64]) -> u64 {
        let mut novos_stutters = 0;
        for &ft in novos_ms {
            if !valido(ft) {
                continue;
            }
            self.tem_frame_a_frame = true;
            let inicio_janela = self.frames_ms.len().saturating_sub(JANELA_MEDIANA_FRAMES);
            if eh_stutter(ft, &self.frames_ms[inicio_janela..]) {
                self.stutters += 1;
                novos_stutters += 1;
            }
            if self.frames_ms.len() < MAX_FRAMES_SESSAO {
                self.frames_ms.push(ft);
            }
        }
        novos_stutters
    }

    /// Amostra de 1s: FPS do segundo, temperaturas e potencia.
    pub fn registrar_amostra(
        &mut self,
        fps: Option<f64>,
        gpu_temp_c: Option<f64>,
        cpu_temp_c: Option<f64>,
        potencia_total_w: Option<f64>,
    ) {
        if let Some(f) = fps.filter(|f| *f > 0.0 && f.is_finite()) {
            self.fps_amostras.push(f);
        }
        if let Some(t) = gpu_temp_c.filter(|t| t.is_finite()) {
            self.gpu_temp_max_c = Some(self.gpu_temp_max_c.map_or(t, |m| m.max(t)));
        }
        if let Some(t) = cpu_temp_c.filter(|t| t.is_finite()) {
            self.cpu_temp_max_c = Some(self.cpu_temp_max_c.map_or(t, |m| m.max(t)));
        }
        if let Some(w) = potencia_total_w.filter(|w| *w >= 0.0 && w.is_finite()) {
            self.potencia_soma_w += w;
            self.potencia_amostras += 1;
        }
    }

    /// FPS medio da sessao: com frame a frame, frames / tempo total
    /// dos frames (1000 / frame time medio); sem, media das
    /// amostras de 1s.
    pub fn fps_medio(&self) -> Option<f64> {
        if self.frames_ms.len() >= 30 {
            let media_ft = self.frames_ms.iter().sum::<f64>() / self.frames_ms.len() as f64;
            if media_ft > 0.0 {
                return Some(1000.0 / media_ft);
            }
        }
        if self.fps_amostras.is_empty() {
            None
        } else {
            Some(self.fps_amostras.iter().sum::<f64>() / self.fps_amostras.len() as f64)
        }
    }

    pub fn one_percent_low(&self) -> Option<f64> {
        if self.frames_ms.len() >= 100 {
            low_fps(&self.frames_ms, 0.01)
        } else if !self.fps_amostras.is_empty() {
            // Mesma conta historica das amostras de 1s.
            crate::fps_stats(&self.fps_amostras).1
        } else {
            None
        }
    }

    pub fn zero_one_percent_low(&self) -> Option<f64> {
        if self.frames_ms.len() >= FRAMES_MINIMOS_ZERO_UM_LOW {
            low_fps(&self.frames_ms, 0.001)
        } else {
            None
        }
    }

    pub fn potencia_media_w(&self) -> Option<f64> {
        if self.potencia_amostras == 0 {
            None
        } else {
            Some(self.potencia_soma_w / self.potencia_amostras as f64)
        }
    }

    pub fn fonte_frame_time(&self) -> &'static str {
        if self.tem_frame_a_frame {
            "rtss-anel"
        } else {
            "amostras-1s"
        }
    }

    /// Fecha a sessao. None se durou menos que o minimo (abertura
    /// acidental nao vira resumo).
    pub fn finalizar(
        self,
        duracao_segundos: f64,
        fim_unix: u64,
        tarifa_kwh: f64,
    ) -> Option<ResumoSessao> {
        if duracao_segundos < SESSAO_MINIMA_SEGUNDOS {
            return None;
        }
        let potencia_media_w = self.potencia_media_w();
        let custo_rs = potencia_media_w
            .map(|w| w / 1000.0 * (duracao_segundos / 3600.0) * tarifa_kwh);
        Some(ResumoSessao {
            jogo: self.jogo.clone(),
            inicio_unix: self.inicio_unix,
            fim_unix,
            duracao_segundos,
            fps_medio: self.fps_medio(),
            one_percent_low: self.one_percent_low(),
            zero_one_percent_low: self.zero_one_percent_low(),
            gpu_temp_max_c: self.gpu_temp_max_c,
            cpu_temp_max_c: self.cpu_temp_max_c,
            potencia_media_w,
            custo_rs,
            tarifa_kwh,
            stutters: self.stutters,
            frames_capturados: self.frames_ms.len() as u64,
            fonte_frame_time: self.fonte_frame_time().to_string(),
            nova: true,
        })
    }
}

/// Resumo da ultima sessao encerrada. Estrutura limpa para reuso
/// futuro (historico por jogo, celular): vai no JSON do snapshot e
/// fica guardada em ultima-sessao.json ao lado do exe.
#[derive(Debug, Clone, PartialEq)]
pub struct ResumoSessao {
    pub jogo: String,
    pub inicio_unix: u64,
    pub fim_unix: u64,
    pub duracao_segundos: f64,
    pub fps_medio: Option<f64>,
    pub one_percent_low: Option<f64>,
    pub zero_one_percent_low: Option<f64>,
    pub gpu_temp_max_c: Option<f64>,
    pub cpu_temp_max_c: Option<f64>,
    /// Media das amostras de potencia CPU+GPU (soma parcial).
    pub potencia_media_w: Option<f64>,
    pub custo_rs: Option<f64>,
    pub tarifa_kwh: f64,
    pub stutters: u64,
    pub frames_capturados: u64,
    /// "rtss-anel" (frame a frame real) ou "amostras-1s" (reserva).
    pub fonte_frame_time: String,
    /// True so na sessao que acabou de fechar neste processo (a tela
    /// de resumo aparece uma vez); vinda do arquivo, false.
    pub nova: bool,
}

impl ResumoSessao {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"jogo\":\"{}\",\"inicio_unix\":{},\"fim_unix\":{},\"duracao_segundos\":{:.0},\"fps_medio\":{},\"one_percent_low\":{},\"zero_one_percent_low\":{},\"gpu_temp_max_c\":{},\"cpu_temp_max_c\":{},\"potencia_media_w\":{},\"custo_rs\":{},\"tarifa_kwh\":{},\"stutters\":{},\"frames_capturados\":{},\"fonte_frame_time\":\"{}\",\"nova\":{}}}",
            json_escape(&self.jogo),
            self.inicio_unix,
            self.fim_unix,
            self.duracao_segundos,
            opt_f64(self.fps_medio, 1),
            opt_f64(self.one_percent_low, 1),
            opt_f64(self.zero_one_percent_low, 1),
            opt_f64(self.gpu_temp_max_c, 1),
            opt_f64(self.cpu_temp_max_c, 1),
            opt_f64(self.potencia_media_w, 1),
            opt_f64(self.custo_rs, 4),
            self.tarifa_kwh,
            self.stutters,
            self.frames_capturados,
            json_escape(&self.fonte_frame_time),
            self.nova,
        )
    }

    /// Le o ultima-sessao.json (tolerante: lixo = None).
    pub fn parse(text: &str) -> Option<ResumoSessao> {
        let jogo = cfg_str(text, "jogo").filter(|s| !s.is_empty())?;
        let fim_unix = cfg_num(text, "fim_unix").map(|v| v as u64).filter(|v| *v > 0)?;
        Some(ResumoSessao {
            jogo,
            inicio_unix: cfg_num(text, "inicio_unix").map(|v| v as u64).unwrap_or(0),
            fim_unix,
            duracao_segundos: cfg_num(text, "duracao_segundos").unwrap_or(0.0),
            fps_medio: cfg_num(text, "fps_medio"),
            one_percent_low: cfg_num(text, "one_percent_low"),
            zero_one_percent_low: cfg_num(text, "zero_one_percent_low"),
            gpu_temp_max_c: cfg_num(text, "gpu_temp_max_c"),
            cpu_temp_max_c: cfg_num(text, "cpu_temp_max_c"),
            potencia_media_w: cfg_num(text, "potencia_media_w"),
            custo_rs: cfg_num(text, "custo_rs"),
            tarifa_kwh: cfg_num(text, "tarifa_kwh").unwrap_or(1.2298),
            stutters: cfg_num(text, "stutters").map(|v| v as u64).unwrap_or(0),
            frames_capturados: cfg_num(text, "frames_capturados").map(|v| v as u64).unwrap_or(0),
            fonte_frame_time: cfg_str(text, "fonte_frame_time")
                .unwrap_or_else(|| "amostras-1s".into()),
            nova: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mediana_par_e_impar() {
        assert_eq!(mediana(&[10.0, 12.0, 11.0]), Some(11.0));
        assert_eq!(mediana(&[10.0, 12.0]), Some(11.0));
        assert_eq!(mediana(&[]), None);
    }

    #[test]
    fn lows_dos_piores_frames() {
        // 1000 frames a 10 ms (100 FPS) + 10 frames a 50 ms (20 FPS):
        // 1% low = piores 11 frames (10 de 50 + 1 de 10) -> ~21,6 FPS;
        // 0,1% low = pior frame (50 ms) -> 20 FPS.
        let mut frames = vec![10.0; 1000];
        frames.extend(vec![50.0; 10]);
        let um = low_fps(&frames, 0.01).unwrap();
        assert!((um - 1000.0 / ((10.0 * 50.0 + 10.0) / 11.0)).abs() < 0.01, "{um}");
        assert_eq!(low_fps(&frames, 0.001), Some(20.0));
        assert_eq!(low_fps(&[], 0.01), None);
        // Pausa de carregamento nao entra.
        assert_eq!(low_fps(&[10.0, 5000.0], 0.5), Some(100.0));
    }

    #[test]
    fn stutter_criterio_documentado() {
        let hist = vec![10.0; 120]; // ~100 FPS estavel
        assert!(eh_stutter(30.0, &hist)); // >2x mediana e >25 ms
        assert!(!eh_stutter(20.0, &hist)); // 2x mediana, mas <=25 ms
        assert!(!eh_stutter(15.0, &hist));
        let hist_lento = vec![33.0; 120]; // ~30 FPS
        assert!(!eh_stutter(50.0, &hist_lento)); // >25, mas <2x mediana
        assert!(eh_stutter(70.0, &hist_lento));
        // Sem historico minimo nao julga.
        assert!(!eh_stutter(100.0, &[10.0; 10]));
    }

    #[test]
    fn sessao_conta_stutters_e_resumo() {
        let mut s = SessaoAtual::nova("jogo.exe".into(), 1000);
        s.registrar_frames(&vec![10.0; 2000]);
        assert_eq!(s.registrar_frames(&[40.0, 10.0, 40.0]), 2);
        for _ in 0..120 {
            s.registrar_amostra(Some(100.0), Some(65.0), Some(55.0), Some(200.0));
        }
        s.registrar_amostra(Some(90.0), Some(71.0), Some(58.0), Some(220.0));
        assert_eq!(s.stutters, 2);
        assert!(s.zero_one_percent_low().is_some());
        let r = s.finalizar(3600.0, 4600, 1.2298).unwrap();
        assert_eq!(r.jogo, "jogo.exe");
        assert_eq!(r.gpu_temp_max_c, Some(71.0));
        assert_eq!(r.cpu_temp_max_c, Some(58.0));
        assert_eq!(r.stutters, 2);
        assert_eq!(r.fonte_frame_time, "rtss-anel");
        assert!(r.nova);
        // W medio ~200,2 W por 1h a R$ 1,2298/kWh = ~R$ 0,2462.
        let custo = r.custo_rs.unwrap();
        assert!((custo - 0.2462).abs() < 0.001, "{custo}");
        // Ida e volta pelo arquivo: nova vira false.
        let lido = ResumoSessao::parse(&r.to_json()).unwrap();
        assert_eq!(lido.jogo, r.jogo);
        assert_eq!(lido.fim_unix, r.fim_unix);
        assert!(!lido.nova);
        assert_eq!(ResumoSessao::parse("lixo"), None);
    }

    #[test]
    fn sessao_curta_nao_vira_resumo() {
        let mut s = SessaoAtual::nova("jogo.exe".into(), 1000);
        s.registrar_frames(&vec![10.0; 500]);
        assert!(s.clone().finalizar(59.0, 1059, 1.2298).is_none());
        assert!(s.finalizar(60.0, 1060, 1.2298).is_some());
    }

    #[test]
    fn sem_anel_fonte_e_amostras_e_zero_um_e_none() {
        let mut s = SessaoAtual::nova("jogo.exe".into(), 1000);
        for _ in 0..120 {
            s.registrar_amostra(Some(60.0), None, None, None);
        }
        assert_eq!(s.fps_medio(), Some(60.0));
        assert_eq!(s.zero_one_percent_low(), None);
        let r = s.finalizar(120.0, 1120, 1.2298).unwrap();
        assert_eq!(r.fonte_frame_time, "amostras-1s");
        assert_eq!(r.custo_rs, None); // sem potencia, sem custo inventado
        assert_eq!(r.gpu_temp_max_c, None);
    }
}
