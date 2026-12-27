//! Sessao de jogo (1.2.0, itens 1-2 do lote A; historico por jogo
//! na 1.3.0, item 4 do lote B): frame time real frame a frame,
//! 1%/0,1% low, stutters, o resumo ao fechar o jogo e o historico
//! de sessoes por nome de jogo (historico-jogos.json).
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
            hist_primeira_sessao: None,
            hist_sessoes_anteriores: None,
            hist_melhor_fps_medio: None,
            hist_melhor_one_percent_low: None,
            hist_media_fps_medio: None,
            hist_media_one_percent_low: None,
            hist_media_gpu_temp_max_c: None,
            hist_media_cpu_temp_max_c: None,
            hist_media_custo_rs: None,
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
    /// Media das amostras do total estimado do PC (1.5.4;
    /// sessoes antigas guardaram a soma CPU+GPU).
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
    /// Comparacao com o historico do mesmo jogo (1.3.0 item 4),
    /// calculada ANTES de guardar esta sessao: true = primeira
    /// sessao registrada deste jogo; None = resumo antigo/sem
    /// historico (a tela nao inventa comparacao).
    pub hist_primeira_sessao: Option<bool>,
    /// Quantas sessoes anteriores deste jogo havia no historico.
    pub hist_sessoes_anteriores: Option<u64>,
    /// Melhor FPS medio das sessoes anteriores deste jogo.
    pub hist_melhor_fps_medio: Option<f64>,
    /// Melhor 1% low das sessoes anteriores deste jogo.
    pub hist_melhor_one_percent_low: Option<f64>,
    /// 1.8.0: media das sessoes anteriores do mesmo jogo ("hoje
    /// vs sua media"). So com pelo menos 2 sessoes anteriores;
    /// com menos, None e a tela diz que falta sessao, sem media
    /// inventada. Cada media usa as sessoes que tem o dado.
    pub hist_media_fps_medio: Option<f64>,
    pub hist_media_one_percent_low: Option<f64>,
    pub hist_media_gpu_temp_max_c: Option<f64>,
    pub hist_media_cpu_temp_max_c: Option<f64>,
    pub hist_media_custo_rs: Option<f64>,
}

impl ResumoSessao {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"jogo\":\"{}\",\"inicio_unix\":{},\"fim_unix\":{},\"duracao_segundos\":{:.0},\"fps_medio\":{},\"one_percent_low\":{},\"zero_one_percent_low\":{},\"gpu_temp_max_c\":{},\"cpu_temp_max_c\":{},\"potencia_media_w\":{},\"custo_rs\":{},\"tarifa_kwh\":{},\"stutters\":{},\"frames_capturados\":{},\"fonte_frame_time\":\"{}\",\"nova\":{},\"hist_primeira_sessao\":{},\"hist_sessoes_anteriores\":{},\"hist_melhor_fps_medio\":{},\"hist_melhor_one_percent_low\":{},\"hist_media_fps_medio\":{},\"hist_media_one_percent_low\":{},\"hist_media_gpu_temp_max_c\":{},\"hist_media_cpu_temp_max_c\":{},\"hist_media_custo_rs\":{}}}",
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
            match self.hist_primeira_sessao {
                Some(v) => v.to_string(),
                None => "null".to_string(),
            },
            self.hist_sessoes_anteriores
                .map(|n| n.to_string())
                .unwrap_or_else(|| "null".into()),
            opt_f64(self.hist_melhor_fps_medio, 1),
            opt_f64(self.hist_melhor_one_percent_low, 1),
            opt_f64(self.hist_media_fps_medio, 1),
            opt_f64(self.hist_media_one_percent_low, 1),
            opt_f64(self.hist_media_gpu_temp_max_c, 1),
            opt_f64(self.hist_media_cpu_temp_max_c, 1),
            opt_f64(self.hist_media_custo_rs, 4),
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
            hist_primeira_sessao: if text.contains("\"hist_primeira_sessao\":true") {
                Some(true)
            } else if text.contains("\"hist_primeira_sessao\":false") {
                Some(false)
            } else {
                None
            },
            hist_sessoes_anteriores: cfg_num(text, "hist_sessoes_anteriores")
                .map(|v| v as u64),
            hist_melhor_fps_medio: cfg_num(text, "hist_melhor_fps_medio"),
            hist_melhor_one_percent_low: cfg_num(text, "hist_melhor_one_percent_low"),
            hist_media_fps_medio: cfg_num(text, "hist_media_fps_medio"),
            hist_media_one_percent_low: cfg_num(text, "hist_media_one_percent_low"),
            hist_media_gpu_temp_max_c: cfg_num(text, "hist_media_gpu_temp_max_c"),
            hist_media_cpu_temp_max_c: cfg_num(text, "hist_media_cpu_temp_max_c"),
            hist_media_custo_rs: cfg_num(text, "hist_media_custo_rs"),
        })
    }
}

// ---------------------------------------------------------------------------
// Historico por jogo (1.3.0 item 4): sessoes guardadas por nome do
// jogo (como vem do RTSS, sem inventar nome bonito), em
// historico-jogos.json ao lado do exe. Limite de crescimento:
// ultimas 20 sessoes por jogo e no maximo 50 jogos (os de sessao
// mais recente ficam); o arquivo nao cresce sem fim.
// ---------------------------------------------------------------------------

pub const HISTORICO_MAX_SESSOES_POR_JOGO: usize = 20;
pub const HISTORICO_MAX_JOGOS: usize = 50;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct HistoricoJogos {
    /// Sessoes em ordem cronologica (mais antiga primeiro).
    pub sessoes: Vec<ResumoSessao>,
}

impl HistoricoJogos {
    /// Preenche a comparacao do resumo com as sessoes ANTERIORES do
    /// mesmo jogo e guarda a sessao no historico (com os limites).
    /// A comparacao e honesta: primeira sessao nao compara com nada.
    /// Preenche comparacao (melhor + media 1.8.0) a partir das
    /// sessoes anteriores do mesmo jogo, sem guardar nada. Serve
    /// ao registrar e a enriquecer um resumo vindo do arquivo.
    /// A propria sessao (mesmo fim_unix) nao entra na media.
    pub fn comparativo_para(&self, resumo: &mut ResumoSessao) {
        let anteriores: Vec<&ResumoSessao> = self
            .sessoes
            .iter()
            .filter(|r| r.jogo == resumo.jogo && r.fim_unix != resumo.fim_unix)
            .collect();
        resumo.hist_sessoes_anteriores = Some(anteriores.len() as u64);
        resumo.hist_primeira_sessao = Some(anteriores.is_empty());
        resumo.hist_melhor_fps_medio = anteriores
            .iter()
            .filter_map(|r| r.fps_medio)
            .fold(None, |acc: Option<f64>, v| Some(acc.map_or(v, |a| a.max(v))));
        resumo.hist_melhor_one_percent_low = anteriores
            .iter()
            .filter_map(|r| r.one_percent_low)
            .fold(None, |acc: Option<f64>, v| Some(acc.map_or(v, |a| a.max(v))));
        // Media so com 2+ sessoes anteriores: com 0 ou 1, a tela
        // diz que falta sessao em vez de fingir uma media.
        let media = |valores: Vec<f64>| -> Option<f64> {
            if anteriores.len() < 2 || valores.is_empty() {
                None
            } else {
                Some(valores.iter().sum::<f64>() / valores.len() as f64)
            }
        };
        resumo.hist_media_fps_medio =
            media(anteriores.iter().filter_map(|r| r.fps_medio).collect());
        resumo.hist_media_one_percent_low =
            media(anteriores.iter().filter_map(|r| r.one_percent_low).collect());
        resumo.hist_media_gpu_temp_max_c =
            media(anteriores.iter().filter_map(|r| r.gpu_temp_max_c).collect());
        resumo.hist_media_cpu_temp_max_c =
            media(anteriores.iter().filter_map(|r| r.cpu_temp_max_c).collect());
        resumo.hist_media_custo_rs =
            media(anteriores.iter().filter_map(|r| r.custo_rs).collect());
    }

    pub fn registrar(&mut self, resumo: &mut ResumoSessao) {
        self.comparativo_para(resumo);
        let mut guardado = resumo.clone();
        guardado.nova = false;
        self.sessoes.push(guardado);
        self.aplicar_limites();
    }

    fn aplicar_limites(&mut self) {
        // Ultimas N sessoes por jogo.
        let mut contagem: std::collections::HashMap<String, usize> = Default::default();
        let mut manter = vec![true; self.sessoes.len()];
        for (i, r) in self.sessoes.iter().enumerate().rev() {
            let n = contagem.entry(r.jogo.clone()).or_insert(0);
            *n += 1;
            if *n > HISTORICO_MAX_SESSOES_POR_JOGO {
                manter[i] = false;
            }
        }
        let mut i = 0;
        self.sessoes.retain(|_| {
            let m = manter[i];
            i += 1;
            m
        });
        // No maximo N jogos: ficam os de sessao mais recente.
        let mut ultimos: Vec<(u64, String)> = Vec::new();
        for r in &self.sessoes {
            match ultimos.iter_mut().find(|(_, j)| *j == r.jogo) {
                Some(e) => e.0 = e.0.max(r.fim_unix),
                None => ultimos.push((r.fim_unix, r.jogo.clone())),
            }
        }
        if ultimos.len() > HISTORICO_MAX_JOGOS {
            ultimos.sort_by(|a, b| b.0.cmp(&a.0));
            let ficam: std::collections::HashSet<String> = ultimos
                .into_iter()
                .take(HISTORICO_MAX_JOGOS)
                .map(|(_, j)| j)
                .collect();
            self.sessoes.retain(|r| ficam.contains(&r.jogo));
        }
    }

    pub fn to_json(&self) -> String {
        let itens: Vec<String> = self.sessoes.iter().map(|r| r.to_json()).collect();
        format!(
            "{{\"versao\":1,\"max_sessoes_por_jogo\":{},\"max_jogos\":{},\"sessoes\":[{}]}}\n",
            HISTORICO_MAX_SESSOES_POR_JOGO,
            HISTORICO_MAX_JOGOS,
            itens.join(",")
        )
    }

    /// Exportacao CSV (1.8.0): uma linha por sessao, separador
    /// ";" e decimal com ponto (planilha le sem brigar). Campo
    /// sem dado fica vazio, nunca zero inventado.
    pub fn to_csv(&self) -> String {
        fn num(v: Option<f64>, dec: usize) -> String {
            v.map(|x| format!("{x:.dec$}")).unwrap_or_default()
        }
        let mut out = String::from(
            "jogo;inicio_unix;fim_unix;duracao_segundos;fps_medio;one_percent_low;zero_one_percent_low;gpu_temp_max_c;cpu_temp_max_c;potencia_media_w;custo_rs;tarifa_kwh;stutters;frames_capturados;fonte_frame_time\n",
        );
        for r in &self.sessoes {
            let jogo = r.jogo.replace(';', ",");
            out.push_str(&format!(
                "{};{};{};{:.0};{};{};{};{};{};{};{};{};{};{};{}\n",
                jogo,
                r.inicio_unix,
                r.fim_unix,
                r.duracao_segundos,
                num(r.fps_medio, 1),
                num(r.one_percent_low, 1),
                num(r.zero_one_percent_low, 1),
                num(r.gpu_temp_max_c, 1),
                num(r.cpu_temp_max_c, 1),
                num(r.potencia_media_w, 1),
                num(r.custo_rs, 4),
                r.tarifa_kwh,
                r.stutters,
                r.frames_capturados,
                r.fonte_frame_time.replace(';', ","),
            ));
        }
        out
    }

    /// Le o historico-jogos.json (tolerante: lixo = vazio; sessao
    /// invalida e pulada, as outras ficam).
    pub fn parse(text: &str) -> HistoricoJogos {
        let mut sessoes = Vec::new();
        for objeto in objetos_json(text) {
            // O objeto de fora (com "sessoes") tambem aparece na
            // varredura; ele nao tem "jogo" proprio no nivel dele...
            // na verdade o parser de campos acharia o primeiro jogo
            // de dentro. Por isso so aceita objeto sem "sessoes".
            if objeto.contains("\"sessoes\"") {
                continue;
            }
            if let Some(r) = ResumoSessao::parse(&objeto) {
                sessoes.push(r);
            }
        }
        sessoes.sort_by_key(|r| r.fim_unix);
        let mut h = HistoricoJogos { sessoes };
        h.aplicar_limites();
        h
    }
}

/// Objetos {...} de um JSON, respeitando strings e aninhamento
/// (devolve tambem os objetos internos; quem chama filtra).
fn objetos_json(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut pilha: Vec<usize> = Vec::new();
    let mut em_string = false;
    let mut escape = false;
    for (i, &b) in bytes.iter().enumerate() {
        if em_string {
            if escape {
                escape = false;
            } else if b == b'\\' {
                escape = true;
            } else if b == b'"' {
                em_string = false;
            }
            continue;
        }
        match b {
            b'"' => em_string = true,
            b'{' => pilha.push(i),
            b'}' => {
                if let Some(inicio) = pilha.pop() {
                    out.push(text[inicio..=i].to_string());
                }
            }
            _ => {}
        }
    }
    out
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
    fn resumo(jogo: &str, fim: u64, fps: f64, low: f64) -> ResumoSessao {
        ResumoSessao {
            jogo: jogo.into(),
            inicio_unix: fim - 3600,
            fim_unix: fim,
            duracao_segundos: 3600.0,
            fps_medio: Some(fps),
            one_percent_low: Some(low),
            zero_one_percent_low: None,
            gpu_temp_max_c: None,
            cpu_temp_max_c: None,
            potencia_media_w: None,
            custo_rs: None,
            tarifa_kwh: 1.2298,
            stutters: 0,
            frames_capturados: 0,
            fonte_frame_time: "rtss-anel".into(),
            nova: true,
            hist_primeira_sessao: None,
            hist_sessoes_anteriores: None,
            hist_melhor_fps_medio: None,
            hist_melhor_one_percent_low: None,
            hist_media_fps_medio: None,
            hist_media_one_percent_low: None,
            hist_media_gpu_temp_max_c: None,
            hist_media_cpu_temp_max_c: None,
            hist_media_custo_rs: None,
        }
    }

    #[test]
    fn historico_primeira_sessao_e_comparacao() {
        let mut h = HistoricoJogos::default();
        let mut r1 = resumo("coroq-engine.exe", 10000, 90.0, 40.0);
        h.registrar(&mut r1);
        assert_eq!(r1.hist_primeira_sessao, Some(true));
        assert_eq!(r1.hist_sessoes_anteriores, Some(0));
        assert_eq!(r1.hist_melhor_fps_medio, None); // nao inventa comparacao
        let mut r2 = resumo("coroq-engine.exe", 20000, 95.0, 35.0);
        h.registrar(&mut r2);
        assert_eq!(r2.hist_primeira_sessao, Some(false));
        assert_eq!(r2.hist_sessoes_anteriores, Some(1));
        assert_eq!(r2.hist_melhor_fps_medio, Some(90.0));
        assert_eq!(r2.hist_melhor_one_percent_low, Some(40.0));
        // 1 sessao anterior nao vira "media" (1.8.0).
        assert_eq!(r2.hist_media_fps_medio, None);
        // Com 2 anteriores, media de verdade: (90+95)/2.
        let mut r2b = resumo("coroq-engine.exe", 25000, 100.0, 45.0);
        r2b.gpu_temp_max_c = Some(70.0);
        r2b.custo_rs = Some(0.30);
        h.registrar(&mut r2b);
        assert_eq!(r2b.hist_sessoes_anteriores, Some(2));
        assert_eq!(r2b.hist_media_fps_medio, Some(92.5));
        assert_eq!(r2b.hist_media_one_percent_low, Some(37.5));
        // Sem temp/custo nas anteriores: media None, nao inventa.
        assert_eq!(r2b.hist_media_gpu_temp_max_c, None);
        assert_eq!(r2b.hist_media_custo_rs, None);
        // Exportar CSV: cabecalho + linhas, vazio onde falta dado.
        let csv = h.to_csv();
        assert!(csv.starts_with("jogo;inicio_unix;"), "{csv}");
        assert!(csv.contains("coroq-engine.exe;"), "{csv}");
        assert_eq!(csv.lines().count(), 1 + h.sessoes.len());
        // Outro jogo nao mistura.
        let mut r3 = resumo("outro.exe", 30000, 60.0, 30.0);
        h.registrar(&mut r3);
        assert_eq!(r3.hist_primeira_sessao, Some(true));
        // Ida e volta pelo arquivo, com nome como veio do RTSS.
        let lido = HistoricoJogos::parse(&h.to_json());
        assert_eq!(lido.sessoes.len(), 4);
        assert_eq!(lido.sessoes[0].jogo, "coroq-engine.exe");
        assert!(!lido.sessoes[0].nova);
        assert_eq!(HistoricoJogos::parse("lixo").sessoes.len(), 0);
    }

    #[test]
    fn historico_limite_de_crescimento() {
        let mut h = HistoricoJogos::default();
        for i in 0..30u64 {
            h.registrar(&mut resumo("jogo.exe", 10000 + i * 100, 90.0, 40.0));
        }
        assert_eq!(h.sessoes.len(), HISTORICO_MAX_SESSOES_POR_JOGO);
        // Ficam as mais recentes.
        assert_eq!(h.sessoes.last().unwrap().fim_unix, 10000 + 29 * 100);
        // Teto de jogos diferentes.
        let mut h2 = HistoricoJogos::default();
        for i in 0..60u64 {
            h2.registrar(&mut resumo(&format!("jogo{i}.exe"), 10000 + i * 100, 90.0, 40.0));
        }
        let jogos: std::collections::HashSet<&str> =
            h2.sessoes.iter().map(|r| r.jogo.as_str()).collect();
        assert_eq!(jogos.len(), HISTORICO_MAX_JOGOS);
        assert!(jogos.contains("jogo59.exe")); // mais recente fica
        assert!(!jogos.contains("jogo0.exe")); // mais antigo sai
    }
}
