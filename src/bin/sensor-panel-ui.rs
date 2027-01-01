//! Sensor Panel — interface Tauri (Rust).
//! Nucleo de sensores embutido (biblioteca sensor_core), sem processo
//! PowerShell. Frontend estatico em ui-dist/.
//! Arquivos ao lado do exe (pasta do painel, gravavel):
//!   window-state.json  monitor/posicao/tela cheia
//!   config.json        letras, tema, tarifa, avisos, celular...
//!   recordes-rust.json maximos persistentes
//!   consumo.json       conta de luz acumulada por dia (1.1.0)
//!   ultima-sessao.json resumo da ultima sessao de jogo (1.2.0)
//!   historico-jogos.json sessoes por jogo, ultimas 20/jogo (1.3.0)
//!   clima.json         ultima leitura boa do clima (1.6.3)
//!   atualizacao/       preparo/backup da atualizacao (1.1.0)
//! Servidor do celular: desligado por padrao, so rede local, com
//! senha; o QR leva so a URL.
//! 1.0.1: fora da barra de tarefas, icone na bandeja do sistema.
//! 1.1.0: atualizacao automatica (avisa; baixar/aplicar e acao dele,
//! com sha256 conferido e backup), conta de luz hoje/semana/mes,
//! modo jogo na tela, qualquer telinha (responsivo) e alerta no
//! celular via ntfy (desligado por padrao).
//! 1.4.0: protecao da telinha (noturno/parado/pixel shift), controle
//! pelo celular em lista branca e tela de descanso com clima
//! (Open-Meteo, Penha Circular aproximada, cache 30 min).
//! 1.6.0: atividade de verdade (mouse/teclado do sistema inteiro
//! + DualSense/Xbox) para o descanso de 5 min nao entrar com ele
//! jogando no controle.
//! 1.6.3: clima buscado ao abrir e a cada 15 min (persistido em
//! clima.json), para a linha ja existir quando a espera entrar.
//! 1.7.0: espera agora (botao, atalho global Ctrl+Alt+D e
//! celular), fundacao do celular (QR + PIN de 6 digitos na
//! telinha, sessao lembrada 30 dias, revogavel), clima completo
//! na espera e animacao adaptativa com a GPU saturada.
//! 1.8.0: grafico da conta de luz (7 dias + mes) no painel e no
//! celular, comparativo de sessoes (hoje vs media) + exportar
//! JSON/CSV, alertas ntfy com limites editaveis e VRAM.
//! 1.9.0: paginas de widgets na espera (agenda local opcional,
//! views do canal com cache/idade, musica do player), perfis
//! por jogo (layout + limites) e saude dos discos com
//! tendencia dos registros diarios proprios.
//! 2.0.0: personalizacao de verdade (temas novos + cor de
//! destaque, foto de fundo na espera enviada do celular ou
//! escolhida no PC, backup completo exportar/importar sem
//! segredos) e central do celular em secoes com atalho na
//! tela inicial. Roteiro ate a 2.0.0: 10/10.
//! 2.0.1: correcoes da QA completa (titulo/legenda do
//! cartao Desempenho cortados; Acordar pelo celular
//! tambem acorda a espera que entrou pelo timer).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use sensor_core::alerta::{self, AlertState};
use sensor_core::atualizacao::{self, ReleaseInfo};
use sensor_core::collector::Collector;
use sensor_core::energia::EnergyLog;
use sensor_core::clima::{self, ClimaCache};
use sensor_core::discos;
use sensor_core::perfis::{self, PerfilJogo};
use sensor_core::personalizacao;
use sensor_core::widgets::{self, CanalCache, RedeCache, RedesInfo};
use sensor_core::phone::{
    lan_ip, AcaoCelular, AcaoProvider, ExportProvider, PhoneServer, SnapshotProvider,
    UploadProvider,
};
use sensor_core::{
    format_config, json_escape, parse_config, snapshot_to_json, Config, EstadoEspera, Records,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, WindowEvent};

enum Pedido {
    Snapshot(std::sync::mpsc::Sender<String>),
    PingHost(String),
    /// 2.0.0: backup importado gravou arquivos novos no disco;
    /// o coletor rele recordes/consumo/sessao/historico/discos
    /// para nao sobrescrever o restaurado com a memoria velha.
    RecarregarDados,
}

/// Estado da atualizacao (item 1): checagem em segundo plano,
/// download/aplicacao so com acao dele nas configuracoes.
#[derive(Debug, Clone, Default)]
struct UpdateState {
    verificando: bool,
    disponivel: Option<ReleaseInfo>,
    erro: Option<String>,
    progresso: Option<String>,
    checado_em_unix: u64,
}

impl UpdateState {
    fn to_json(&self) -> String {
        let disp = match &self.disponivel {
            Some(r) => format!("\"{}\"", json_escape(&r.versao)),
            None => "null".into(),
        };
        let erro = match &self.erro {
            Some(e) => format!("\"{}\"", json_escape(e)),
            None => "null".into(),
        };
        let prog = match &self.progresso {
            Some(p) => format!("\"{}\"", json_escape(p)),
            None => "null".into(),
        };
        format!(
            "{{\"atual\":\"{}\",\"verificando\":{},\"disponivel\":{},\"erro\":{},\"progresso\":{},\"checado_em_unix\":{}}}",
            atualizacao::VERSAO_ATUAL, self.verificando, disp, erro, prog, self.checado_em_unix
        )
    }
}

/// O coletor vive numa thread dedicada (o contexto ADL nao e Send e
/// nao deve trocar de thread); o comando pede a leitura por canal.
/// A mesma thread acumula a conta de luz e avalia alertas a cada
/// ~5s, mesmo com a janela oculta na bandeja.
struct AppState {
    pedidos: Mutex<std::sync::mpsc::Sender<Pedido>>,
    config: Arc<Mutex<Config>>,
    phone: Mutex<Option<PhoneServer>>,
    phone_url: Mutex<Option<String>>,
    phone_erro: Mutex<Option<String>>,
    update: Arc<Mutex<UpdateState>>,
    /// Clima da tela de descanso (1.4.0 item 10), cache 15 min.
    clima: Arc<Mutex<ClimaCache>>,
    /// Atividade do controle (1.6.0), thread em win.rs.
    atividade: sensor_core::atividade::AtividadeCompartilhada,
    /// Espera manual (1.7.0): botao/atalho/celular compartilham.
    espera: Arc<Mutex<EstadoEspera>>,
    /// Ultimo recado dos alertas (1.8.0) para a pagina do celular
    /// mostrar (ex.: resultado do teste). Nunca leva o topico.
    alerta_status: Arc<Mutex<Option<String>>>,
    /// Redes do canal (1.9.0 item 7; 2.1.0: YouTube, Instagram
    /// e TikTok), cache 6 h por rede persistido em canal.json.
    redes: RedesCaches,
    /// Perfis por jogo (1.9.0 item 8), perfis-jogos.json.
    perfis: Arc<Mutex<Vec<PerfilJogo>>>,
    /// Ultimo jogo detectado pelo coletor (criar perfil em 1
    /// clique no painel/celular mesmo entre snapshots).
    jogo_atual: Arc<Mutex<Option<String>>>,
    /// Saude dos discos (1.9.0 item 9), atualizada no coletor.
    discos_saude: Arc<Mutex<Vec<discos::SaudeDisco>>>,
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn config_path() -> PathBuf {
    exe_dir().join("config.json")
}

fn load_config() -> Config {
    std::fs::read_to_string(config_path())
        .map(|t| parse_config(&t))
        .unwrap_or_default()
}

fn save_config_file(c: &Config) {
    let _ = std::fs::write(config_path(), format_config(c));
}

fn agora_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn pedir_snapshot(tx: &std::sync::mpsc::Sender<Pedido>) -> String {
    let (resposta_tx, resposta_rx) = std::sync::mpsc::channel();
    if tx.send(Pedido::Snapshot(resposta_tx)).is_err() {
        return "{\"schema\":3,\"notes\":[\"coletor parou\"]}".into();
    }
    resposta_rx
        .recv()
        .unwrap_or_else(|_| "{\"schema\":3,\"notes\":[\"coletor parou\"]}".into())
}

/// Uma leitura completa em JSON (schema 3 + recordes + energia).
#[tauri::command]
fn get_snapshot(state: tauri::State<'_, AppState>) -> String {
    pedir_snapshot(&state.pedidos.lock().unwrap())
}

/// Atividade agora (1.6.0): idle unificado + fonte + controle.
/// A tela pede a cada 250 ms so com o descanso aberto (acordar
/// na hora) ou com as Configuracoes abertas (diagnostico).
#[tauri::command]
fn atividade_status(state: tauri::State<'_, AppState>) -> String {
    let (unificado, info) = sensor_core::atividade::AtividadeInfo::montar(
        sensor_core::win::idle_segundos(),
        &state.atividade.lock().unwrap(),
        std::time::Instant::now(),
    );
    info.to_json(unificado)
}

#[tauri::command]
fn get_config(state: tauri::State<'_, AppState>) -> String {
    format_config(&state.config.lock().unwrap())
}

fn phone_status_json(state: &AppState) -> String {
    let ligado = state.phone.lock().unwrap().is_some();
    let url = state.phone_url.lock().unwrap().clone();
    let erro = state.phone_erro.lock().unwrap().clone();
    // O PIN so aparece aqui, para a tela de Configuracoes da
    // telinha mostrar (pareamento). Nunca vai para o celular,
    // para log nem para o estado de controle.
    let pin = if ligado {
        let senha = state.config.lock().unwrap().celular_senha.clone();
        if pin_valido(&senha) {
            format!("\"{}\"", json_escape(&senha))
        } else {
            "null".into()
        }
    } else {
        "null".into()
    };
    format!(
        "{{\"ligado\":{},\"url\":{},\"erro\":{},\"pin\":{}}}",
        ligado,
        url.map(|u| format!("\"{}\"", json_escape(&u))).unwrap_or_else(|| "null".into()),
        erro.map(|e| format!("\"{}\"", json_escape(&e))).unwrap_or_else(|| "null".into()),
        pin,
    )
}

fn pin_valido(senha: &str) -> bool {
    senha.len() == 6 && senha.chars().all(|c| c.is_ascii_digit())
}

/// Novo PIN + revoga as sessoes lembradas (1.7.0): o celular
/// pareado precisa digitar o PIN novo. Devolve o status (com o
/// PIN novo) para as Configuracoes mostrarem na telinha.
#[tauri::command]
fn celular_novo_pin(state: tauri::State<'_, AppState>) -> String {
    {
        let phone = state.phone.lock().unwrap();
        if let Some(server) = phone.as_ref() {
            server.revogar_sessoes();
        }
    }
    {
        let mut config = state.config.lock().unwrap();
        config.celular_senha = gerar_pin();
        save_config_file(&config);
    }
    {
        let mut phone = state.phone.lock().unwrap();
        if let Some(server) = phone.take() {
            server.stop();
        }
    }
    sync_phone(&state);
    phone_status_json(&state)
}

/// Espera manual (1.7.0): a tela consulta 2x/s (e reporta se ha
/// jogo, para a prioridade do jogo valer tambem no comando do
/// celular/atalho). Devolve o estado para a tela desenhar.
#[tauri::command]
fn espera_status(state: tauri::State<'_, AppState>, jogando: bool) -> String {
    let mut espera = state.espera.lock().unwrap();
    espera.registrar_jogando(jogando);
    espera_json(&espera)
}

fn espera_json(espera: &EstadoEspera) -> String {
    let aviso = match &espera.aviso {
        Some(a) => format!("\"{}\"", json_escape(a)),
        None => "null".into(),
    };
    format!(
        "{{\"forcada\":{},\"jogando\":{},\"aviso\":{},\"acordado_ate_unix\":{}}}",
        espera.forcada, espera.jogando, aviso, espera.acordado_ate_unix
    )
}

#[tauri::command]
fn espera_agora(state: tauri::State<'_, AppState>) -> String {
    let mut espera = state.espera.lock().unwrap();
    let _ = espera.pedir_espera();
    espera_json(&espera)
}

#[tauri::command]
fn espera_acordar(state: tauri::State<'_, AppState>) -> String {
    let mut espera = state.espera.lock().unwrap();
    espera.acordar(agora_unix());
    espera_json(&espera)
}

#[tauri::command]
fn phone_status(state: tauri::State<'_, AppState>) -> String {
    phone_status_json(&state)
}

/// Estado seguro para o controle pelo celular (1.4.0 item 9):
/// so modo jogo/layout/tema/versao/atualizacao. Senha do celular
/// e topico ntfy NUNCA entram nesta resposta.
fn controle_estado_json(
    config: &Config,
    update: &UpdateState,
    espera: &EstadoEspera,
    alerta_status: Option<&str>,
) -> String {
    let disponivel = match &update.disponivel {
        Some(r) => format!("\"{}\"", json_escape(&r.versao)),
        None => "null".into(),
    };
    let aviso = match &espera.aviso {
        Some(a) => format!("\"{}\"", json_escape(a)),
        None => "null".into(),
    };
    let alerta_status_json = match alerta_status {
        Some(a) => format!("\"{}\"", json_escape(a)),
        None => "null".into(),
    };
    format!(
        "{{\"modo_jogo\":{},\"layout\":\"{}\",\"tema\":\"{}\",\"versao\":\"{}\",\"verificando_atualizacao\":{},\"atualizacao_disponivel\":{},\"espera_forcada\":{},\"aviso_espera\":{},\"descanso_minutos\":{},\"animacoes_fluidas\":{},\"alerta_ligado\":{},\"alerta_temp_c\":{},\"alerta_vram_percent\":{},\"alerta_disco_percent\":{},\"alerta_status\":{},\"espera_pagina_segundos\":{},\"espera_pagina_agenda\":{},\"espera_pagina_canal\":{},\"espera_pagina_musica\":{},\"disco_aviso_dias\":{},\"cor_destaque\":\"{}\",\"espera_foto_escurecer_percent\":{},\"tem_foto_espera\":{}}}",
        config.modo_jogo,
        json_escape(&config.modo_jogo_layout),
        json_escape(&config.tema),
        atualizacao::VERSAO_ATUAL,
        update.verificando,
        disponivel,
        espera.forcada,
        aviso,
        config.descanso_minutos,
        config.animacoes_fluidas,
        config.alerta_celular_ligado,
        config.alerta_temp_c,
        config.alerta_vram_percent,
        config.alerta_disco_percent,
        alerta_status_json,
        config.espera_pagina_segundos,
        config.espera_pagina_agenda,
        config.espera_pagina_canal,
        config.espera_pagina_musica,
        config.disco_aviso_dias,
        json_escape(&config.cor_destaque),
        config.espera_foto_escurecer_percent,
        personalizacao::tem_foto(&exe_dir()),
    )
}

/// Foto da espera para a pagina pareada (2.0.0): data URL ou
/// null honesto. A foto fica so neste PC (espera-foto.img).
fn foto_estado_json() -> String {
    match personalizacao::foto_data_url(&exe_dir()) {
        Some(url) => format!("{{\"foto\":\"{}\"}}", json_escape(&url)),
        None => "{\"foto\":null}".into(),
    }
}

/// Importa um backup (celular pareado ou Configuracoes): valida,
/// guarda copia do estado atual antes, restaura preservando
/// PIN/porta/servidor/topico e manda o coletor reler os dados.
fn importar_backup_bytes(
    bytes: &[u8],
    config: &Arc<Mutex<Config>>,
    perfis: &Arc<Mutex<Vec<PerfilJogo>>>,
    pedidos: &std::sync::mpsc::Sender<Pedido>,
) -> Result<String, String> {
    let texto = std::str::from_utf8(bytes)
        .map_err(|_| "Arquivo de backup ilegível.".to_string())?;
    let backup = personalizacao::ler_backup(texto)?;
    let atual = config.lock().unwrap().clone();
    let nova = personalizacao::aplicar_backup(&exe_dir(), &backup, &atual, agora_unix())?;
    let ping = nova.ping_host.clone();
    *config.lock().unwrap() = nova;
    *perfis.lock().unwrap() = std::fs::read_to_string(perfis_path())
        .map(|t| perfis::parse_perfis(&t))
        .unwrap_or_default();
    let _ = pedidos.send(Pedido::RecarregarDados);
    let _ = pedidos.send(Pedido::PingHost(ping));
    Ok("Backup importado. O estado anterior ficou guardado em backup-antes-importar.".into())
}

/// Comandos locais da personalizacao (2.0.0) para as
/// Configuracoes da telinha: foto da espera e backup completo.
#[tauri::command]
fn get_foto_espera() -> String {
    foto_estado_json()
}

#[tauri::command]
fn salvar_foto_espera(data_url: String) -> String {
    // A tela ja corta/redimensiona para 1280x400 JPEG no canvas;
    // aqui so decodifica e valida de novo (tipo/tamanho/dimensao).
    let Some((_, base64)) = data_url.split_once(',') else {
        return "Foto ilegível.".into();
    };
    let Some(bytes) = personalizacao::base64_decode(base64.trim()) else {
        return "Foto ilegível.".into();
    };
    match personalizacao::salvar_foto(&exe_dir(), &bytes) {
        Ok(()) => "Foto de fundo salva. Ela aparece na tela de espera.".into(),
        Err(e) => e,
    }
}

#[tauri::command]
fn remover_foto_espera() -> String {
    personalizacao::remover_foto(&exe_dir());
    "Foto de fundo removida.".into()
}

#[tauri::command]
fn exportar_backup(state: tauri::State<'_, AppState>) -> String {
    let pasta = exe_dir().join("exportacoes");
    if std::fs::create_dir_all(&pasta).is_err() {
        return "Não deu para criar a pasta exportacoes/.".into();
    }
    let caminho = pasta.join("sensor-panel-backup.json");
    let texto = personalizacao::montar_backup(
        &exe_dir(),
        &state.config.lock().unwrap(),
        agora_unix(),
    );
    match std::fs::write(&caminho, texto) {
        Ok(()) => format!(
            "Backup exportado para {} (sem PIN, sessões nem tópico de alerta).",
            caminho.display()
        ),
        Err(e) => format!("Não exportou: {e}"),
    }
}

#[tauri::command]
fn importar_backup(state: tauri::State<'_, AppState>, text: String) -> String {
    let pedidos = state.pedidos.lock().unwrap().clone();
    match importar_backup_bytes(text.as_bytes(), &state.config, &state.perfis, &pedidos) {
        Ok(recado) => recado,
        Err(e) => e,
    }
}

/// Resumo para o celular: ultima-sessao.json + historico-jogos.json
/// como estao no disco (sem arquivo = null honesto, sem inventar).
fn resumo_celular_json() -> String {
    // 1.8.0: ultima sessao enriquecida com o comparativo (hoje
    // vs media) calculado do historico real; sem arquivo, null.
    let historico = std::fs::read_to_string(exe_dir().join("historico-jogos.json"))
        .map(|t| sensor_core::sessao::HistoricoJogos::parse(&t))
        .unwrap_or_default();
    let ultima = std::fs::read_to_string(exe_dir().join("ultima-sessao.json"))
        .ok()
        .and_then(|t| sensor_core::sessao::ResumoSessao::parse(&t))
        .map(|mut r| {
            historico.comparativo_para(&mut r);
            r.to_json()
        })
        .unwrap_or_else(|| "null".into());
    format!(
        "{{\"ultima_sessao\":{},\"historico\":{}}}",
        ultima,
        historico.to_json()
    )
}

/// Energia para o celular (1.8.0): le o consumo.json como esta
/// no disco e devolve o resumo com o grafico (7 dias + mes).
/// Sem arquivo = log vazio honesto (barras ausentes).
fn energia_celular_json() -> String {
    let log = std::fs::read_to_string(exe_dir().join("consumo.json"))
        .map(|t| EnergyLog::parse(&t))
        .unwrap_or_default();
    log.summary_json(sensor_core::win::local_date())
}

/// Exportar sessoes (1.8.0) para o download autenticado do
/// celular: JSON do historico ou CSV, direto dos arquivos.
fn exportar_sessoes(formato: &str) -> String {
    let historico = std::fs::read_to_string(exe_dir().join("historico-jogos.json"))
        .map(|t| sensor_core::sessao::HistoricoJogos::parse(&t))
        .unwrap_or_default();
    if formato == "csv" {
        historico.to_csv()
    } else {
        historico.to_json()
    }
}

/// Exportar pelo painel (1.8.0): grava JSON/CSV em
/// exportacoes/ ao lado do exe e devolve o caminho para a tela.
#[tauri::command]
fn exportar_historico(formato: String) -> String {
    let csv = formato == "csv";
    let pasta = exe_dir().join("exportacoes");
    if std::fs::create_dir_all(&pasta).is_err() {
        return "Não deu para criar a pasta exportacoes/.".into();
    }
    let nome = if csv {
        "sensor-panel-sessoes.csv"
    } else {
        "sensor-panel-sessoes.json"
    };
    let caminho = pasta.join(nome);
    match std::fs::write(&caminho, exportar_sessoes(if csv { "csv" } else { "json" })) {
        Ok(()) => format!("Exportado para {}", caminho.display()),
        Err(e) => format!("Não exportou: {e}"),
    }
}

fn clima_path() -> PathBuf {
    exe_dir().join("clima.json")
}

/// Uma rodada de busca se o cache pedir (uma por vez, guard no
/// cache). Sucesso persiste em clima.json para sobreviver a
/// restart. Roda em thread de fundo: nunca trava a interface.
fn buscar_clima_se_preciso(cache: &Arc<Mutex<ClimaCache>>) {
    if !cache.lock().unwrap().tentar_iniciar_busca(agora_unix()) {
        return;
    }
    let resultado = clima::buscar_agora(agora_unix());
    if let Some(c) = &resultado {
        let _ = std::fs::write(clima_path(), c.to_json());
    }
    cache.lock().unwrap().registrar(resultado, agora_unix());
}

/// Clima da tela de descanso (item 10): devolve o cache na hora
/// (com idade, se velho) e dispara renovacao em segundo plano se
/// passou de 15 min — inclusive ao entrar na espera. Sem dado =
/// "null" e a tela esconde a linha; o resto funciona igual.
#[tauri::command]
fn get_clima(state: tauri::State<'_, AppState>) -> String {
    let agora = agora_unix();
    let atual = state.clima.lock().unwrap().atual(agora);
    let cache = state.clima.clone();
    std::thread::spawn(move || buscar_clima_se_preciso(&cache));
    match atual {
        Some(c) => c.to_json_em(agora),
        None => "null".into(),
    }
}


fn canal_path() -> PathBuf {
    exe_dir().join("canal.json")
}

fn perfis_path() -> PathBuf {
    exe_dir().join("perfis-jogos.json")
}

fn discos_path() -> PathBuf {
    exe_dir().join("discos-historico.json")
}

fn hoje_str() -> String {
    let (ano, mes, dia) = sensor_core::win::local_date();
    format!("{ano:04}-{mes:02}-{dia:02}")
}

/// Os 3 caches das redes juntos (clonavel: so Arcs), para a
/// thread de fundo e o comando da tela compartilharem.
#[derive(Clone)]
struct RedesCaches {
    youtube: Arc<Mutex<CanalCache>>,
    instagram: Arc<Mutex<RedeCache>>,
    tiktok: Arc<Mutex<RedeCache>>,
}

impl RedesCaches {
    /// Persiste as 3 redes juntas em canal.json (ultima leitura
    /// de cada cache, mesmo a velha: a idade rotulada decide o
    /// que a tela mostra, o arquivo so guarda a leitura).
    fn persistir(&self) {
        let redes = RedesInfo {
            youtube: self.youtube.lock().unwrap().valor_salvo().cloned(),
            instagram: self.instagram.lock().unwrap().valor_salvo().cloned(),
            tiktok: self.tiktok.lock().unwrap().valor_salvo().cloned(),
        };
        let _ = std::fs::write(canal_path(), widgets::redes_salvo_json(&redes));
    }
    fn atuais(&self, agora: u64) -> RedesInfo {
        RedesInfo {
            youtube: self.youtube.lock().unwrap().atual(agora).cloned(),
            instagram: self.instagram.lock().unwrap().atual(agora).cloned(),
            tiktok: self.tiktok.lock().unwrap().atual(agora).cloned(),
        }
    }
}

/// Busca uma rede se o cache pedir (6 h; falha espera 30 min).
/// Thread de fundo: a pagina publica e pesada e a tela nunca
/// espera por ela. Sucesso persiste as 3 em canal.json.
fn buscar_rede_se_preciso<T: Clone>(
    cache: &Arc<Mutex<widgets::FonteCache<T>>>,
    buscar: fn(u64) -> Result<T, String>,
    redes: &RedesCaches,
) {
    {
        let mut c = cache.lock().unwrap();
        if !c.precisa_buscar(agora_unix()) {
            return;
        }
        c.buscando = true;
    }
    let resultado = buscar(agora_unix());
    let sucesso = cache.lock().unwrap().registrar(resultado, agora_unix());
    if sucesso {
        redes.persistir();
    }
}

/// As 3 redes do canal, cada uma no seu cache/ritmo. Rede que
/// falha ou bloqueia (ex.: Instagram pedindo login) mantem a
/// ultima leitura com idade ou some sozinha; as outras seguem.
fn buscar_canal_se_preciso(redes: &RedesCaches) {
    buscar_rede_se_preciso(&redes.youtube, widgets::buscar_canal, redes);
    buscar_rede_se_preciso(&redes.instagram, widgets::buscar_instagram, redes);
    buscar_rede_se_preciso(&redes.tiktok, widgets::buscar_tiktok, redes);
}

/// Widgets da espera (1.9.0 item 7): agenda do agenda.json local
/// (sem arquivo = pagina ausente, nada inventado), canal do
/// cache com idade e musica do player tocando. So le as fontes
/// das paginas ligadas na config.
#[tauri::command]
fn get_espera_widgets(state: tauri::State<'_, AppState>) -> String {
    let config = state.config.lock().unwrap().clone();
    if config.espera_pagina_canal {
        let redes = state.redes.clone();
        std::thread::spawn(move || buscar_canal_se_preciso(&redes));
    }
    let agenda_texto = if config.espera_pagina_agenda {
        std::fs::read_to_string(exe_dir().join("agenda.json")).ok()
    } else {
        None
    };
    let agenda_disponivel = agenda_texto.is_some();
    let eventos = agenda_texto
        .as_deref()
        .map(|texto| widgets::agenda_de_hoje(&widgets::parse_agenda(texto), &hoje_str()))
        .unwrap_or_default();
    let canal = if config.espera_pagina_canal {
        Some(state.redes.atuais(agora_unix()))
    } else {
        None
    };
    let musica = if config.espera_pagina_musica {
        widgets::musica_tocando()
    } else {
        None
    };
    widgets::widgets_json(agenda_disponivel, &eventos, canal.as_ref(), agora_unix(), musica.as_ref())
}

fn salvar_perfis(perfis: &[PerfilJogo]) {
    let _ = std::fs::write(perfis_path(), perfis::perfis_json(perfis, None));
}

/// Cria/atualiza o perfil do jogo atual com o layout e os
/// limites que estao valendo na config (1 clique). Sem jogo
/// detectado, nao cria nada.
fn criar_perfil_do_jogo_atual(
    perfis: &Arc<Mutex<Vec<PerfilJogo>>>,
    jogo_atual: &Arc<Mutex<Option<String>>>,
    config: &Config,
) -> bool {
    let Some(jogo) = jogo_atual.lock().unwrap().clone() else {
        return false;
    };
    let mut lista = perfis.lock().unwrap();
    perfis::upsert(
        &mut lista,
        PerfilJogo {
            jogo,
            layout: config.modo_jogo_layout.clone(),
            alerta_temp_c: config.alerta_temp_c,
            alerta_vram_percent: config.alerta_vram_percent,
            alerta_disco_percent: config.alerta_disco_percent,
        },
    );
    salvar_perfis(&lista);
    true
}

/// Perfis por jogo (1.9.0 item 8) para as Configuracoes: lista
/// + jogo atual detectado.
#[tauri::command]
fn get_perfis(state: tauri::State<'_, AppState>) -> String {
    perfis::perfis_json(
        &state.perfis.lock().unwrap(),
        state.jogo_atual.lock().unwrap().as_deref(),
    )
}

#[tauri::command]
fn perfil_criar_atual(state: tauri::State<'_, AppState>) -> String {
    let config = state.config.lock().unwrap().clone();
    criar_perfil_do_jogo_atual(&state.perfis, &state.jogo_atual, &config);
    get_perfis(state)
}

/// Salva a lista editada nas Configuracoes (layout/limites por
/// perfil). Parse tolerante: perfil invalido cai fora, nunca
/// quebra o arquivo.
#[tauri::command]
fn perfil_salvar_lista(state: tauri::State<'_, AppState>, text: String) -> String {
    let lista = perfis::parse_perfis(&text);
    salvar_perfis(&lista);
    *state.perfis.lock().unwrap() = lista;
    get_perfis(state)
}

#[tauri::command]
fn perfil_excluir(state: tauri::State<'_, AppState>, jogo: String) -> String {
    {
        let mut lista = state.perfis.lock().unwrap();
        perfis::remover(&mut lista, &jogo);
        salvar_perfis(&lista);
    }
    get_perfis(state)
}

/// Saude dos discos (1.9.0 item 9) para as Configuracoes.
#[tauri::command]
fn get_discos(state: tauri::State<'_, AppState>) -> String {
    let aviso = state.config.lock().unwrap().disco_aviso_dias;
    discos::saude_json(&state.discos_saude.lock().unwrap(), aviso)
}

/// Liga/desliga o servidor do celular conforme a config atual.
/// Senha vazia ao ligar = gera uma e grava na config (a tela mostra).
fn sync_phone(state: &AppState) {
    let mut config = state.config.lock().unwrap();
    let mut phone = state.phone.lock().unwrap();
    if !config.celular_ligado {
        if let Some(server) = phone.take() {
            server.stop();
        }
        *state.phone_url.lock().unwrap() = None;
        *state.phone_erro.lock().unwrap() = None;
        return;
    }
    if phone.is_some() {
        return;
    }
    if !pin_valido(&config.celular_senha) {
        // 1.7.0: pareamento por PIN de 6 digitos (antes era uma
        // senha gerada de 8 caracteres). Senha antiga nao serve
        // como PIN: gera um novo e a telinha mostra.
        config.celular_senha = gerar_pin();
        save_config_file(&config);
    }
    let tx = state.pedidos.lock().unwrap().clone();
    let provider: SnapshotProvider = Arc::new(move || pedir_snapshot(&tx));
    // Controle pelo celular (item 9): estado seguro, resumo dos
    // arquivos e acoes da lista branca. A acao grava a config e a
    // tela percebe na releitura periodica (sem reiniciar o
    // servidor, para nao derrubar a sessao do celular).
    let config_controle = state.config.clone();
    let update_controle = state.update.clone();
    let espera_controle = state.espera.clone();
    let alerta_status_controle = state.alerta_status.clone();
    let controle: SnapshotProvider = Arc::new(move || {
        controle_estado_json(
            &config_controle.lock().unwrap(),
            &update_controle.lock().unwrap(),
            &espera_controle.lock().unwrap(),
            alerta_status_controle.lock().unwrap().as_deref(),
        )
    });
    let resumo: SnapshotProvider = Arc::new(resumo_celular_json);
    let energia: SnapshotProvider = Arc::new(energia_celular_json);
    // 1.9.0: saude dos discos e perfis para a pagina pareada.
    let discos_estado = state.discos_saude.clone();
    let config_discos = state.config.clone();
    let discos: SnapshotProvider = Arc::new(move || {
        discos::saude_json(
            &discos_estado.lock().unwrap(),
            config_discos.lock().unwrap().disco_aviso_dias,
        )
    });
    let perfis_estado = state.perfis.clone();
    let jogo_estado = state.jogo_atual.clone();
    let perfis: SnapshotProvider = Arc::new(move || {
        perfis::perfis_json(
            &perfis_estado.lock().unwrap(),
            jogo_estado.lock().unwrap().as_deref(),
        )
    });
    let exportar: ExportProvider = Arc::new(exportar_sessoes);
    // 2.0.0: foto da espera e backup pela pagina pareada.
    let foto: SnapshotProvider = Arc::new(foto_estado_json);
    let config_foto = state.config.clone();
    let update_foto = state.update.clone();
    let espera_foto = state.espera.clone();
    let alerta_foto = state.alerta_status.clone();
    let foto_upload: UploadProvider = Arc::new(move |bytes: &[u8]| {
        personalizacao::salvar_foto(&exe_dir(), bytes)?;
        Ok(controle_estado_json(
            &config_foto.lock().unwrap(),
            &update_foto.lock().unwrap(),
            &espera_foto.lock().unwrap(),
            alerta_foto.lock().unwrap().as_deref(),
        ))
    });
    let config_backup = state.config.clone();
    let backup: SnapshotProvider = Arc::new(move || {
        personalizacao::montar_backup(&exe_dir(), &config_backup.lock().unwrap(), agora_unix())
    });
    let config_importar = state.config.clone();
    let perfis_importar = state.perfis.clone();
    let pedidos_importar = state.pedidos.lock().unwrap().clone();
    let update_importar = state.update.clone();
    let espera_importar = state.espera.clone();
    let alerta_importar = state.alerta_status.clone();
    let backup_upload: UploadProvider = Arc::new(move |bytes: &[u8]| {
        importar_backup_bytes(bytes, &config_importar, &perfis_importar, &pedidos_importar)?;
        Ok(controle_estado_json(
            &config_importar.lock().unwrap(),
            &update_importar.lock().unwrap(),
            &espera_importar.lock().unwrap(),
            alerta_importar.lock().unwrap().as_deref(),
        ))
    });
    let config_acao = state.config.clone();
    let update_acao = state.update.clone();
    let espera_acao = state.espera.clone();
    let alerta_status_acao = state.alerta_status.clone();
    let perfis_acao = state.perfis.clone();
    let jogo_acao = state.jogo_atual.clone();
    let acao: AcaoProvider = Arc::new(move |acao: AcaoCelular| {
        match acao {
            AcaoCelular::VerificarAtualizacao => {
                // So verificar (baixar/aplicar continua clique no PC).
                checar_atualizacao(update_acao.clone());
            }
            // 1.7.0: espera pelo celular (jogo aberto recusa com
            // aviso, que volta no estado para a pagina mostrar).
            AcaoCelular::EsperaAgora => {
                let _ = espera_acao.lock().unwrap().pedir_espera();
            }
            AcaoCelular::Acordar => {
                espera_acao.lock().unwrap().acordar(agora_unix());
            }
            AcaoCelular::AlertaTeste => {
                // Teste pelo celular pareado: so com alerta ligado;
                // o resultado volta no estado (sem topico).
                let (ligado, topico) = {
                    let c = config_acao.lock().unwrap();
                    (c.alerta_celular_ligado, c.alerta_topico.clone())
                };
                let recado = if !ligado || topico.is_empty() {
                    "Alertas desligados: ligue aqui e assine pelo QR na telinha.".to_string()
                } else {
                    let teste = alerta::Alerta {
                        chave: "teste".into(),
                        titulo: "Sensor Panel: teste".into(),
                        mensagem: "Alerta de teste do Sensor Panel. Se chegou, está tudo certo.".into(),
                    };
                    match alerta::enviar(&topico, &teste) {
                        Ok(()) => "Teste enviado. Confira a notificação no celular.".to_string(),
                        Err(e) => format!("Não enviou: {e}"),
                    }
                };
                *alerta_status_acao.lock().unwrap() = Some(recado);
            }
            // 1.9.0 item 8: perfis pelo celular pareado.
            AcaoCelular::PerfilCriarAtual => {
                let config = config_acao.lock().unwrap().clone();
                criar_perfil_do_jogo_atual(&perfis_acao, &jogo_acao, &config);
            }
            AcaoCelular::PerfilExcluir(jogo) => {
                let mut lista = perfis_acao.lock().unwrap();
                perfis::remover(&mut lista, &jogo);
                salvar_perfis(&lista);
            }
            AcaoCelular::PerfilLayout(jogo, layout) => {
                let mut lista = perfis_acao.lock().unwrap();
                if let Some(perfil) = lista
                    .iter_mut()
                    .find(|pf| perfis::chave_jogo(&pf.jogo) == perfis::chave_jogo(&jogo))
                {
                    perfil.layout = layout;
                    salvar_perfis(&lista);
                }
            }
            outra => {
                let mut c = config_acao.lock().unwrap();
                match outra {
                    AcaoCelular::ModoJogo(ligar) => c.modo_jogo = ligar,
                    AcaoCelular::Layout(layout) => c.modo_jogo_layout = layout,
                    AcaoCelular::Tema(tema) => c.tema = tema,
                    AcaoCelular::DescansoMinutos(minutos) => {
                        c.descanso_minutos = minutos;
                        c.descanso = true;
                    }
                    AcaoCelular::Animacoes(ligar) => c.animacoes_fluidas = ligar,
                    AcaoCelular::AlertaLigado(ligar) => {
                        c.alerta_celular_ligado = ligar;
                        if ligar && c.alerta_topico.is_empty() {
                            c.alerta_topico = alerta::gerar_topico();
                        }
                    }
                    AcaoCelular::AlertaTemp(v) => c.alerta_temp_c = v,
                    AcaoCelular::AlertaVram(v) => c.alerta_vram_percent = v,
                    AcaoCelular::AlertaDisco(v) => c.alerta_disco_percent = v,
                    AcaoCelular::EsperaPaginaSegundos(s) => c.espera_pagina_segundos = s,
                    AcaoCelular::PaginaAgenda(ligar) => c.espera_pagina_agenda = ligar,
                    AcaoCelular::PaginaCanal(ligar) => c.espera_pagina_canal = ligar,
                    AcaoCelular::PaginaMusica(ligar) => c.espera_pagina_musica = ligar,
                    AcaoCelular::DiscoAvisoDias(d) => c.disco_aviso_dias = d,
                    AcaoCelular::CorDestaque(cor) => c.cor_destaque = cor,
                    AcaoCelular::FotoEscurecer(v) => c.espera_foto_escurecer_percent = v,
                    AcaoCelular::FotoRemover => {
                        personalizacao::remover_foto(&exe_dir());
                    }
                    _ => {}
                }
                save_config_file(&c);
            }
        }
        controle_estado_json(
            &config_acao.lock().unwrap(),
            &update_acao.lock().unwrap(),
            &espera_acao.lock().unwrap(),
            alerta_status_acao.lock().unwrap().as_deref(),
        )
    });
    match PhoneServer::start(
        "0.0.0.0",
        config.celular_porta,
        config.celular_senha.clone(),
        config.tarifa_kwh,
        provider,
        controle,
        resumo,
        energia,
        discos,
        perfis,
        exportar,
        foto,
        foto_upload,
        backup,
        backup_upload,
        acao,
        Some(exe_dir().join("celular-sessoes.json")),
    ) {
        Ok(server) => {
            let ip = lan_ip().unwrap_or_else(|| "127.0.0.1".into());
            *state.phone_url.lock().unwrap() = Some(format!("http://{ip}:{}/", server.port));
            *state.phone_erro.lock().unwrap() = None;
            *phone = Some(server);
        }
        Err(e) => {
            *state.phone_url.lock().unwrap() = None;
            *state.phone_erro.lock().unwrap() = Some(e);
        }
    }
}

fn gerar_pin() -> String {
    // PIN de 6 digitos para parear o celular (1.7.0): aparece so
    // na telinha, digitado uma vez; 5 erros bloqueiam por 60 s.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut x = (nanos as u64) ^ ((std::process::id() as u64) << 21) ^ 0x2545_F491_4F6C_DD1D;
    for _ in 0..8 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
    }
    format!("{:06}", 100_000 + (x % 900_000))
}

/// Atalho global da espera (1.7.0): observa a combinacao da
/// config (padrao Ctrl+Alt+D) no sistema inteiro, sem registrar
/// hotkey nem roubar a tecla do jogo. Apertar de novo acorda.
fn iniciar_atalho_espera(
    config: Arc<Mutex<Config>>,
    espera: Arc<Mutex<EstadoEspera>>,
) {
    std::thread::spawn(move || {
        let mut pressionado = false;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let atalho = config.lock().unwrap().atalho_espera.clone();
            // VK: Ctrl 0x11, Alt 0x12, Shift 0x10, D 0x44, R 0x52.
            let combo = match atalho.as_str() {
                "ctrl+alt+d" => Some((0x12, 0x44)),
                "ctrl+alt+r" => Some((0x12, 0x52)),
                "ctrl+shift+d" => Some((0x10, 0x44)),
                _ => None,
            };
            let agora = match combo {
                Some((modificador, letra)) => {
                    sensor_core::win::tecla_pressionada(0x11)
                        && sensor_core::win::tecla_pressionada(modificador)
                        && sensor_core::win::tecla_pressionada(letra)
                }
                None => false,
            };
            if agora && !pressionado {
                let _ = espera.lock().unwrap().alternar(agora_unix());
            }
            pressionado = agora;
        }
    });
}

/// Salva a config vinda da tela, aplica ping/celular e devolve o
/// estado do servidor do celular em JSON. Alerta ligado sem topico
/// = gera o topico aleatorio aqui (so fica no config.json dele).
#[tauri::command]
fn save_config(state: tauri::State<'_, AppState>, text: String) -> String {
    let mut novo = parse_config(&text);
    if novo.alerta_celular_ligado && novo.alerta_topico.is_empty() {
        novo.alerta_topico = alerta::gerar_topico();
    }
    let (ping_mudou, celular_mudou) = {
        let mut atual = state.config.lock().unwrap();
        let ping = atual.ping_host != novo.ping_host;
        // 1.8.0: so reinicia o servidor do celular se algo dele
        // mudou de verdade — salvar limite de alerta etc. nao pode
        // derrubar o pareamento/sessao em andamento.
        let celular = atual.celular_ligado != novo.celular_ligado
            || atual.celular_porta != novo.celular_porta
            || atual.celular_senha != novo.celular_senha
            || atual.tarifa_kwh != novo.tarifa_kwh;
        *atual = novo.clone();
        (ping, celular)
    };
    save_config_file(&novo);
    if ping_mudou {
        let _ = state
            .pedidos
            .lock()
            .unwrap()
            .send(Pedido::PingHost(novo.ping_host.clone()));
    }
    if celular_mudou {
        let mut phone = state.phone.lock().unwrap();
        if let Some(server) = phone.take() {
            server.stop();
        }
        drop(phone);
    }
    // sync_phone e no-op com o servidor ja no ar (nao derruba a
    // sessao) e sobe de novo se ele tiver falhado antes.
    sync_phone(&state);
    phone_status_json(&state)
}

fn qr_svg(texto: &str) -> String {
    match qrcode::QrCode::new(texto.as_bytes()) {
        Ok(code) => code
            .render::<qrcode::render::svg::Color>()
            .min_dimensions(220, 220)
            .dark_color(qrcode::render::svg::Color("#0d1017"))
            .light_color(qrcode::render::svg::Color("#ffffff"))
            .build(),
        Err(_) => String::new(),
    }
}

/// QR code (SVG) da URL do celular. So a URL, nunca a senha.
#[tauri::command]
fn phone_qr(state: tauri::State<'_, AppState>) -> String {
    match state.phone_url.lock().unwrap().clone() {
        Some(url) => qr_svg(&url),
        None => String::new(),
    }
}

/// QR de assinatura do alerta no celular (ntfy). So com o recurso
/// ligado; o topico e segredo local e nao sai da tela dele.
#[tauri::command]
fn alerta_qr(state: tauri::State<'_, AppState>) -> String {
    let config = state.config.lock().unwrap();
    if config.alerta_celular_ligado && !config.alerta_topico.is_empty() {
        qr_svg(&alerta::url_assinatura(&config.alerta_topico))
    } else {
        String::new()
    }
}

/// Botao "enviar teste" das configuracoes: so funciona com o alerta
/// ligado (ele assina o QR antes; o teste vai para o topico dele).
#[tauri::command]
fn alerta_teste(state: tauri::State<'_, AppState>) -> String {
    let (ligado, topico) = {
        let config = state.config.lock().unwrap();
        (config.alerta_celular_ligado, config.alerta_topico.clone())
    };
    if !ligado || topico.is_empty() {
        return "Ligue o alerta e salve antes de testar.".into();
    }
    let teste = alerta::Alerta {
        chave: "teste".into(),
        titulo: "Sensor Panel: teste".into(),
        mensagem: "Alerta de teste do Sensor Panel. Se chegou, está tudo certo.".into(),
    };
    match alerta::enviar(&topico, &teste) {
        Ok(()) => "Teste enviado. Confira a notificação no celular.".into(),
        Err(e) => format!("Não enviou: {e}"),
    }
}

// ---------------------------------------------------------------------------
// Atualizacao (item 1)
// ---------------------------------------------------------------------------

fn checar_atualizacao(update: Arc<Mutex<UpdateState>>) {
    {
        let mut u = update.lock().unwrap();
        if u.verificando {
            return;
        }
        u.verificando = true;
        u.erro = None;
    }
    std::thread::spawn(move || {
        let resultado = atualizacao::checar_ultima_release();
        let mut u = update.lock().unwrap();
        u.verificando = false;
        u.checado_em_unix = agora_unix();
        match resultado {
            Ok(info) => {
                u.disponivel = if atualizacao::tem_atualizacao(atualizacao::VERSAO_ATUAL, &info.versao) {
                    Some(info)
                } else {
                    None // nunca oferece downgrade nem a mesma versao
                };
            }
            Err(e) => u.erro = Some(e),
        }
    });
}

#[tauri::command]
fn update_status(state: tauri::State<'_, AppState>) -> String {
    state.update.lock().unwrap().to_json()
}

#[tauri::command]
fn update_check(state: tauri::State<'_, AppState>) -> String {
    checar_atualizacao(state.update.clone());
    state.update.lock().unwrap().to_json()
}

fn pasta_atualizacao() -> PathBuf {
    exe_dir().join("atualizacao")
}

/// Baixa, confere sha256, extrai e prepara a troca. So roda com o
/// clique dele em Atualizar. Ao final, reinicia o painel pelo
/// caminho --aplicar-atualizacao (backup da versao atual guardado).
#[tauri::command]
fn update_apply(app: tauri::AppHandle, state: tauri::State<'_, AppState>) -> String {
    let info = {
        let mut u = state.update.lock().unwrap();
        match u.disponivel.clone() {
            Some(info) => {
                u.progresso = Some(format!("Baixando a versão {}…", info.versao));
                u.erro = None;
                info
            }
            None => return u.to_json(),
        }
    };
    let update = state.update.clone();
    std::thread::spawn(move || {
        let preparo = (|| -> Result<PathBuf, String> {
            let pasta = pasta_atualizacao();
            let zip = atualizacao::baixar_e_conferir(&info, &pasta)?;
            {
                let mut u = update.lock().unwrap();
                u.progresso = Some("Download conferido (sha256). Preparando…".into());
            }
            let destino = pasta.join(format!("nova-{}", info.versao));
            let _ = std::fs::remove_dir_all(&destino);
            let exe_novo = atualizacao::extrair_zip(&zip, &destino)?;
            // Marcador da troca pendente, lido no reinicio.
            let marcador = format!(
                "{{\"versao\":\"{}\",\"exe_novo\":\"{}\"}}\n",
                json_escape(&info.versao),
                json_escape(&exe_novo.to_string_lossy())
            );
            std::fs::write(pasta.join("pendente.json"), marcador)
                .map_err(|e| format!("nao gravou o marcador da atualizacao: {e}"))?;
            Ok(exe_novo)
        })();
        match preparo {
            Ok(_) => {
                {
                    let mut u = update.lock().unwrap();
                    u.progresso = Some("Pronto. Reiniciando o painel para aplicar…".into());
                }
                // Reinicia pelo caminho de troca; este processo sai e
                // o novo (ainda codigo atual) troca os arquivos com
                // backup e abre a versao nova.
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe)
                        .arg("--aplicar-atualizacao")
                        .spawn();
                }
                std::thread::sleep(std::time::Duration::from_millis(600));
                app.exit(0);
            }
            Err(e) => {
                let mut u = update.lock().unwrap();
                u.progresso = None;
                u.erro = Some(format!("Atualização não aplicada: {e}. A versão atual continua intacta."));
            }
        }
    });
    state.update.lock().unwrap().to_json()
}

/// Processo de troca (--aplicar-atualizacao): espera o painel sair,
/// guarda backup da versao atual, copia a nova por cima e reabre.
/// Qualquer falha restaura o backup e reabre a versao atual.
/// Nunca volta para a interface: sempre encerra o processo.
fn aplicar_atualizacao_e_reabrir() -> ! {
    std::thread::sleep(std::time::Duration::from_millis(1200));
    let pasta = pasta_atualizacao();
    let log_path = pasta.join("atualizacao.log");
    let mut log = String::new();
    let resultado = (|| -> Result<String, String> {
        let marcador = std::fs::read_to_string(pasta.join("pendente.json"))
            .map_err(|e| format!("sem marcador pendente: {e}"))?;
        let exe_novo = extrair_campo(&marcador, "exe_novo")
            .ok_or("marcador sem exe_novo")?;
        let versao = extrair_campo(&marcador, "versao").unwrap_or_default();
        let exe_atual = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
        let backup = pasta.join(format!("backup-{}", atualizacao::VERSAO_ATUAL));
        std::fs::create_dir_all(&backup).map_err(|e| format!("backup: {e}"))?;
        // Renomear o exe em execucao e permitido no Windows; o
        // processo atual ja saiu (espera acima), entao e so troca.
        let backup_exe = backup.join("sensor-panel-ui.exe");
        let _ = std::fs::remove_file(&backup_exe);
        std::fs::rename(&exe_atual, &backup_exe)
            .map_err(|e| format!("nao guardou backup do exe atual: {e}"))?;
        if let Err(e) = std::fs::copy(&exe_novo, &exe_atual) {
            let _ = std::fs::rename(&backup_exe, &exe_atual); // volta atras
            return Err(format!("nao copiou o exe novo ({e}); versao anterior restaurada"));
        }
        // sensor-core.exe acompanha, se veio no zip e existe aqui.
        if let Some(pai_novo) = PathBuf::from(&exe_novo).parent().map(|p| p.to_path_buf()) {
            let core_novo = pai_novo.join("sensor-core.exe");
            let core_atual = exe_dir().join("sensor-core.exe");
            if core_novo.exists() && core_atual.exists() {
                let backup_core = backup.join("sensor-core.exe");
                let _ = std::fs::remove_file(&backup_core);
                if std::fs::rename(&core_atual, &backup_core).is_ok() {
                    if std::fs::copy(&core_novo, &core_atual).is_err() {
                        let _ = std::fs::rename(&backup_core, &core_atual);
                    }
                }
            }
            // LEIA-ME novo por cima, se veio.
            let leia_novo = pai_novo.join("LEIA-ME.txt");
            if leia_novo.exists() {
                let _ = std::fs::copy(&leia_novo, exe_dir().join("LEIA-ME.txt"));
            }
        }
        let _ = std::fs::remove_file(pasta.join("pendente.json"));
        Ok(format!(
            "atualizado de {} para {versao}; backup em {}",
            atualizacao::VERSAO_ATUAL,
            backup.display()
        ))
    })();
    match &resultado {
        Ok(msg) => log.push_str(&format!("{} OK {msg}\n", agora_unix())),
        Err(e) => log.push_str(&format!("{} ERRO {e}\n", agora_unix())),
    }
    let _ = std::fs::create_dir_all(&pasta);
    let _ = std::fs::write(&log_path, log);
    // Reabre o painel (novo se deu certo, atual se falhou). A espera
    // do --pos-atualizacao evita choque com a instancia unica.
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe)
            .arg("--pos-atualizacao")
            .spawn();
    }
    std::process::exit(0);
}

fn extrair_campo(texto: &str, campo: &str) -> Option<String> {
    let pat = format!("\"{campo}\"");
    let at = texto.find(&pat)? + pat.len();
    let resto = texto[at..].trim_start_matches([':', ' ', '\t']);
    let resto = resto.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = resto.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(outro) => out.push(outro),
                None => return None,
            },
            c => out.push(c),
        }
    }
    None
}

/// Esc/F11 na tela: alterna tela cheia/janela (saida obvia p/ nao prender).
#[tauri::command]
fn toggle_fullscreen(window: tauri::WebviewWindow) -> bool {
    let fs = !window.is_fullscreen().unwrap_or(false);
    let _ = window.set_fullscreen(fs);
    fs
}

/// Botao X da tela: oculta para a bandeja (nao encerra). O painel
/// volta pelo clique no icone da bandeja; sair e pelo menu dela.
#[tauri::command]
fn close_app(window: tauri::WebviewWindow) {
    let _ = window.hide();
}

/// Mostra o painel na telinha (traz de volta da bandeja).
fn mostrar_painel(window: &tauri::WebviewWindow) {
    let _ = window.show();
    let _ = window.set_focus();
    // Na telinha continua por cima, igual ao comportamento de abertura.
    if let Ok(Some(monitor)) = window.current_monitor() {
        let s = monitor.size();
        if (1100..=1400).contains(&s.width) && (320..=520).contains(&s.height) {
            let _ = window.set_always_on_top(true);
        }
    }
}

/// Clique no icone da bandeja: alterna mostrar/ocultar.
fn alternar_painel(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
        } else {
            mostrar_painel(&window);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct WindowState {
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    maximized: bool,
    fullscreen: bool,
}

fn state_path() -> PathBuf {
    exe_dir().join("window-state.json")
}

fn format_state(s: &WindowState) -> String {
    format!(
        "{{\"width\":{},\"height\":{},\"x\":{},\"y\":{},\"maximized\":{},\"fullscreen\":{}}}\n",
        s.width, s.height, s.x, s.y, s.maximized, s.fullscreen
    )
}

/// Parser minimo do nosso proprio arquivo (sem serde): le os numeros
/// pelos nomes dos campos. Arquivo estranho/corrompido = None.
fn parse_state(text: &str) -> Option<WindowState> {
    fn num(text: &str, key: &str) -> Option<i64> {
        let at = text.find(&format!("\"{key}\""))? + key.len() + 2;
        let rest = text[at..].trim_start_matches([':', ' ', '\t']);
        let end = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '-'))
            .unwrap_or(rest.len());
        rest[..end].parse().ok()
    }
    let width = num(text, "width")?;
    let height = num(text, "height")?;
    if !(400..=10000).contains(&width) || !(300..=10000).contains(&height) {
        return None;
    }
    Some(WindowState {
        width: width as u32,
        height: height as u32,
        x: num(text, "x")? as i32,
        y: num(text, "y")? as i32,
        maximized: text.contains("\"maximized\":true") || text.contains("\"maximized\": true"),
        // Estado antigo (so maximizado) migra para tela cheia: foi o
        // pedido do Marcio em 25/12 ("ainda aparece em modo janela").
        fullscreen: text.contains("\"fullscreen\":true")
            || text.contains("\"fullscreen\": true")
            || !text.contains("\"fullscreen\""),
    })
}

fn load_state() -> Option<WindowState> {
    std::fs::read_to_string(state_path())
        .ok()
        .and_then(|t| parse_state(&t))
}

fn save_state(maximized: bool, fullscreen: bool, inner: tauri::PhysicalSize<u32>, pos: tauri::PhysicalPosition<i32>) {
    // Maximizado: mantem tamanho/posicao normais ja salvos, so marca.
    let state = if maximized || fullscreen {
        match load_state() {
            Some(mut s) => {
                s.maximized = maximized;
                s.fullscreen = fullscreen;
                s
            }
            None => WindowState {
                width: inner.width,
                height: inner.height,
                x: pos.x,
                y: pos.y,
                maximized,
                fullscreen,
            },
        }
    } else {
        WindowState {
            width: inner.width,
            height: inner.height,
            x: pos.x,
            y: pos.y,
            maximized: false,
            fullscreen: false,
        }
    };
    let _ = std::fs::write(state_path(), format_state(&state));
}

fn telinha(window: &tauri::WebviewWindow) -> Option<tauri::Monitor> {
    window
        .available_monitors()
        .ok()?
        .into_iter()
        .find(|m| {
            let s = m.size();
            (1100..=1400).contains(&s.width) && (320..=520).contains(&s.height)
        })
}

/// Icone na bandeja do sistema com menu em portugues. O Windows
/// decide se ele nasce visivel ou na area de icones ocultos.
fn montar_bandeja(app: &tauri::App) -> tauri::Result<()> {
    let mostrar_ocultar =
        MenuItem::with_id(app, "mostrar-ocultar", "Mostrar/Ocultar painel", true, None::<&str>)?;
    let configuracoes =
        MenuItem::with_id(app, "configuracoes", "Configurações", true, None::<&str>)?;
    let atualizacao_item =
        MenuItem::with_id(app, "atualizacao", "Verificar atualização", true, None::<&str>)?;
    let sair = MenuItem::with_id(app, "sair", "Sair", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &mostrar_ocultar,
            &configuracoes,
            &atualizacao_item,
            &PredefinedMenuItem::separator(app)?,
            &sair,
        ],
    )?;
    let mut builder = TrayIconBuilder::with_id("sensor-panel")
        .tooltip("Sensor Panel")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "mostrar-ocultar" => alternar_painel(app),
            "configuracoes" | "atualizacao" => {
                if let Some(window) = app.get_webview_window("main") {
                    mostrar_painel(&window);
                    let _ = window.emit("abrir-config", ());
                }
            }
            "sair" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                alternar_painel(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    let tray = builder.build(app)?;
    // Mantem o icone vivo pela vida do app.
    app.manage(tray);
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--aplicar-atualizacao") {
        aplicar_atualizacao_e_reabrir();
    }
    if args.iter().any(|a| a == "--pos-atualizacao") {
        // Espera o processo de troca sair para nao chocar com a
        // instancia unica do painel anterior.
        std::thread::sleep(std::time::Duration::from_millis(1200));
    }

    let config = load_config();
    // Garante o config.json legivel na pasta desde a primeira abertura.
    if !config_path().exists() {
        save_config_file(&config);
    }
    let ping_host_inicial = config.ping_host.clone();
    let config_compartilhada = Arc::new(Mutex::new(config));

    // 1.6.0: monitor do controle (DualSense/Xbox) em thread
    // propria; o coletor e o diagnostico leem o mesmo estado.
    let atividade = sensor_core::atividade::nova_atividade_compartilhada();
    sensor_core::win::iniciar_monitor_controle(atividade.clone());
    // 1.9.0: estado compartilhado entre coletor, tela e celular.
    let perfis_compartilhados: Arc<Mutex<Vec<PerfilJogo>>> = Arc::new(Mutex::new(
        std::fs::read_to_string(exe_dir().join("perfis-jogos.json"))
            .map(|texto| perfis::parse_perfis(&texto))
            .unwrap_or_default(),
    ));
    let jogo_atual_compartilhado: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let discos_saude_compartilhada: Arc<Mutex<Vec<discos::SaudeDisco>>> =
        Arc::new(Mutex::new(Vec::new()));
    let (tx, rx) = std::sync::mpsc::channel::<Pedido>();
    {
        let config_coletor = config_compartilhada.clone();
        let atividade_coletor = atividade.clone();
        let perfis_coletor = perfis_compartilhados.clone();
        let jogo_coletor = jogo_atual_compartilhado.clone();
        let discos_coletor = discos_saude_compartilhada.clone();
        std::thread::spawn(move || {
            let mut collector = Collector::new();
            collector.set_atividade(atividade_coletor);
            collector.set_ping_host(&ping_host_inicial);
            // Resumo da ultima sessao de jogo (1.2.0 item 2):
            // restaura o guardado e grava quando uma sessao nova
            // fecha (fim_unix muda).
            let sessao_path = exe_dir().join("ultima-sessao.json");
            collector.set_ultima_sessao(
                std::fs::read_to_string(&sessao_path)
                    .ok()
                    .and_then(|t| sensor_core::sessao::ResumoSessao::parse(&t)),
            );
            // Historico por jogo (1.3.0 item 4).
            let historico_path = exe_dir().join("historico-jogos.json");
            collector.set_historico(
                std::fs::read_to_string(&historico_path)
                    .map(|t| sensor_core::sessao::HistoricoJogos::parse(&t))
                    .unwrap_or_default(),
            );
            let mut sessao_guardada_unix: u64 = collector
                .ultima_sessao()
                .map(|r| r.fim_unix)
                .unwrap_or(0);
            collector.prime();
            let records_path = exe_dir().join("recordes-rust.json");
            let mut records = std::fs::read_to_string(&records_path)
                .map(|t| Records::parse(&t))
                .unwrap_or_default();
            // Conta de luz (item 2) e alerta no celular (item 9).
            let consumo_path = exe_dir().join("consumo.json");
            let mut energia = std::fs::read_to_string(&consumo_path)
                .map(|t| EnergyLog::parse(&t))
                .unwrap_or_default();
            // 1.5.4: registra a virada da regua (soma CPU+GPU ->
            // total estimado do PC) sem reescrever o passado.
            if energia.formula_pc_desde_unix == 0 {
                energia.formula_pc_desde_unix = agora_unix();
                let _ = std::fs::write(&consumo_path, energia.to_json());
            }
            let mut alertas = AlertState::default();
            // 1.9.0 item 9: registros diarios dos discos (comeca
            // agora; tendencia so com dias suficientes).
            let discos_registros_path = exe_dir().join("discos-historico.json");
            let mut discos_registros = std::fs::read_to_string(&discos_registros_path)
                .map(|texto| discos::parse_registros(&texto))
                .unwrap_or_default();
            let mut ultima_amostra: Option<std::time::Instant> = None;
            let mut ultimo_tick = std::time::Instant::now();
            let mut ultimo_salvar_consumo = std::time::Instant::now();

            // Processa uma leitura: recordes, energia e alertas.
            // Devolve o JSON completo para a tela/celular.
            let processar = |snapshot: &sensor_core::Snapshot,
                                 records: &mut Records,
                                 energia: &mut EnergyLog,
                                 alertas: &mut AlertState,
                                 ultima_amostra: &mut Option<std::time::Instant>,
                                 discos_registros: &mut Vec<discos::RegistroDisco>|
             -> String {
                let now = agora_unix();
                if records.update(snapshot, now) {
                    let _ = std::fs::write(&records_path, format!("{}\n", records.to_json()));
                }
                let agora = std::time::Instant::now();
                if let Some(anterior) = *ultima_amostra {
                    let dt = agora.duration_since(anterior).as_secs_f64();
                    energia.add_sample(
                        snapshot.power_pc_w,
                        dt,
                        sensor_core::win::local_date(),
                        now,
                    );
                }
                *ultima_amostra = Some(agora);
                // Alerta no celular: so com o recurso ligado e topico
                // gerado; envio em thread propria para nao travar o
                // coletor se a internet estiver lenta.
                // 1.9.0 item 8: jogo atual + limites do perfil
                // dele (sem perfil, valem os da config).
                *jogo_coletor.lock().unwrap() = snapshot.fps.game_name.clone();
                let (ligado, topico, limites, aviso_dias) = {
                    let c = config_coletor.lock().unwrap();
                    let perfil = snapshot
                        .fps
                        .game_name
                        .as_deref()
                        .and_then(|jogo| {
                            perfis::perfil_para(&perfis_coletor.lock().unwrap(), jogo).cloned()
                        });
                    let limites = match &perfil {
                        Some(pf) => pf.limites(),
                        None => alerta::LimitesAlerta {
                            temp_c: c.alerta_temp_c,
                            vram_percent: c.alerta_vram_percent,
                            disco_percent: c.alerta_disco_percent,
                        },
                    };
                    (
                        c.alerta_celular_ligado && !c.alerta_topico.is_empty(),
                        c.alerta_topico.clone(),
                        limites,
                        c.disco_aviso_dias,
                    )
                };
                for alerta in alertas.avaliar(snapshot, ligado, limites) {
                    let topico = topico.clone();
                    std::thread::spawn(move || {
                        let _ = alerta::enviar(&topico, &alerta);
                    });
                }
                // 1.9.0 item 9: registra o dia, calcula a saude e
                // avalia o aviso de tendencia (so dispara com os
                // alertas ja ligados por ele; nada liga sozinho).
                if discos::registrar(discos_registros, &snapshot.disks, &hoje_str()) {
                    let _ = std::fs::write(
                        &discos_registros_path,
                        discos::registros_json(discos_registros),
                    );
                }
                let saude = discos::saude(discos_registros, &snapshot.disks);
                for alerta in alertas.avaliar_extras(
                    discos::alertas_tendencia(&saude, aviso_dias),
                    ligado,
                ) {
                    let topico = topico.clone();
                    std::thread::spawn(move || {
                        let _ = alerta::enviar(&topico, &alerta);
                    });
                }
                *discos_coletor.lock().unwrap() = saude;
                let mut json = snapshot_to_json(snapshot);
                json.pop(); // tira o } final e encaixa recordes + energia
                json.push_str(&format!(
                    ",\"recordes\":{},\"energia\":{}}}",
                    records.to_json(),
                    energia.summary_json(sensor_core::win::local_date())
                ));
                json
            };

            loop {
                match rx.recv_timeout(std::time::Duration::from_secs(1)) {
                    Ok(Pedido::PingHost(host)) => collector.set_ping_host(&host),
                    Ok(Pedido::RecarregarDados) => {
                        // 2.0.0: backup importado; rele do disco
                        // para a memoria nao apagar o restaurado.
                        records = std::fs::read_to_string(&records_path)
                            .map(|t| Records::parse(&t))
                            .unwrap_or_default();
                        energia = std::fs::read_to_string(&consumo_path)
                            .map(|t| EnergyLog::parse(&t))
                            .unwrap_or_default();
                        collector.set_ultima_sessao(
                            std::fs::read_to_string(&sessao_path)
                                .ok()
                                .and_then(|t| sensor_core::sessao::ResumoSessao::parse(&t)),
                        );
                        collector.set_historico(
                            std::fs::read_to_string(&historico_path)
                                .map(|t| sensor_core::sessao::HistoricoJogos::parse(&t))
                                .unwrap_or_default(),
                        );
                        sessao_guardada_unix = collector
                            .ultima_sessao()
                            .map(|r| r.fim_unix)
                            .unwrap_or(0);
                        discos_registros = std::fs::read_to_string(&discos_registros_path)
                            .map(|texto| discos::parse_registros(&texto))
                            .unwrap_or_default();
                    }
                    Ok(Pedido::Snapshot(resposta)) => {
                        {
                            let c = config_coletor.lock().unwrap();
                            collector.set_tarifa_kwh(c.tarifa_kwh);
                            collector.set_energia_pc(c.restante_pc_w, c.eficiencia_fonte_percent, c.incluir_monitores, c.monitores_w);
                        }
                        let snapshot = collector.snapshot();
                        if let Some(r) = collector.ultima_sessao() {
                            if r.fim_unix != sessao_guardada_unix {
                                sessao_guardada_unix = r.fim_unix;
                                let _ = std::fs::write(
                                    &sessao_path,
                                    format!("{}\n", r.to_json()),
                                );
                                let _ = std::fs::write(
                                    &historico_path,
                                    collector.historico().to_json(),
                                );
                            }
                        }
                        let json = processar(
                            &snapshot,
                            &mut records,
                            &mut energia,
                            &mut alertas,
                            &mut ultima_amostra,
                            &mut discos_registros,
                        );
                        let _ = resposta.send(json);
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        // Tick de fundo a cada ~5s: conta de luz e
                        // alertas continuam com a janela oculta.
                        if ultimo_tick.elapsed() >= std::time::Duration::from_secs(5) {
                            ultimo_tick = std::time::Instant::now();
                            {
                            let c = config_coletor.lock().unwrap();
                            collector.set_tarifa_kwh(c.tarifa_kwh);
                            collector.set_energia_pc(c.restante_pc_w, c.eficiencia_fonte_percent, c.incluir_monitores, c.monitores_w);
                        }
                            let snapshot = collector.snapshot();
                            if let Some(r) = collector.ultima_sessao() {
                                if r.fim_unix != sessao_guardada_unix {
                                    sessao_guardada_unix = r.fim_unix;
                                    let _ = std::fs::write(
                                        &sessao_path,
                                        format!("{}\n", r.to_json()),
                                    );
                                    let _ = std::fs::write(
                                        &historico_path,
                                        collector.historico().to_json(),
                                    );
                                }
                            }
                            let _ = processar(
                                &snapshot,
                                &mut records,
                                &mut energia,
                                &mut alertas,
                                &mut ultima_amostra,
                                &mut discos_registros,
                            );
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                }
                if ultimo_salvar_consumo.elapsed() >= std::time::Duration::from_secs(60) {
                    ultimo_salvar_consumo = std::time::Instant::now();
                    let _ = std::fs::write(&consumo_path, energia.to_json());
                }
            }
        });
    }

    let update = Arc::new(Mutex::new(UpdateState::default()));
    // Checagem de atualizacao ao abrir e de hora em hora (se
    // ligada na config; desligada, nao checa). So avisa;
    // baixar/aplicar e clique dele. Falha de rede apenas espera
    // o proximo ciclo: sem retry apertado e sem erro visivel na
    // tela principal (botao ausente sem atualizacao confirmada).
    {
        let update = update.clone();
        let config = config_compartilhada.clone();
        std::thread::spawn(move || loop {
            if config.lock().unwrap().atualizacao_automatica {
                checar_atualizacao(update.clone());
            }
            std::thread::sleep(std::time::Duration::from_secs(
                atualizacao::INTERVALO_CHECAGEM_SEGUNDOS,
            ));
        });
    }

    // canal.json: formato novo (3 redes) ou antigo (so YouTube).
    let redes_salvas = std::fs::read_to_string(canal_path())
        .map(|texto| widgets::parse_redes_salvo(&texto))
        .unwrap_or_default();
    let state = AppState {
        pedidos: Mutex::new(tx),
        config: config_compartilhada,
        phone: Mutex::new(None),
        phone_url: Mutex::new(None),
        phone_erro: Mutex::new(None),
        update,
        clima: Arc::new(Mutex::new(ClimaCache::com_salvo(
            std::fs::read_to_string(clima_path())
                .ok()
                .and_then(|t| clima::parse_salvo(&t)),
        ))),
        atividade,
        espera: Arc::new(Mutex::new(EstadoEspera::default())),
        alerta_status: Arc::new(Mutex::new(None)),
        redes: RedesCaches {
            youtube: Arc::new(Mutex::new(widgets::canal_cache(redes_salvas.youtube))),
            instagram: Arc::new(Mutex::new(widgets::rede_cache(redes_salvas.instagram))),
            tiktok: Arc::new(Mutex::new(widgets::rede_cache(redes_salvas.tiktok))),
        },
        perfis: perfis_compartilhados,
        jogo_atual: jogo_atual_compartilhado,
        discos_saude: discos_saude_compartilhada,
    };
    iniciar_atalho_espera(state.config.clone(), state.espera.clone());
    // Clima (1.6.3): busca ao abrir e renova a cada 15 min em
    // segundo plano, para a linha ja existir quando a espera
    // entrar (antes so buscava ao entrar e a tela repedia 60 s
    // depois: print sem clima). Falha espera ~5 min (backoff no
    // cache); a thread so acorda a cada 30 s para conferir.
    {
        let cache = state.clima.clone();
        std::thread::spawn(move || loop {
            buscar_clima_se_preciso(&cache);
            std::thread::sleep(std::time::Duration::from_secs(30));
        });
    }

    // Canal (1.9.0): confere o cache a cada minuto; a busca em
    // si respeita 6 h (falha: 30 min) e so roda com a pagina
    // ligada na config. Sem martelar a pagina publica.
    {
        let redes = state.redes.clone();
        let config = state.config.clone();
        std::thread::spawn(move || loop {
            if config.lock().unwrap().espera_pagina_canal {
                buscar_canal_se_preciso(&redes);
            }
            std::thread::sleep(std::time::Duration::from_secs(60));
        });
    }

    // Celular so sobe se a config dele ja estiver ligada (padrao: nao).
    sync_phone(&state);

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                mostrar_painel(&window);
            }
        }))
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            atividade_status,
            get_config,
            save_config,
            phone_status,
            phone_qr,
            celular_novo_pin,
            espera_status,
            espera_agora,
            espera_acordar,
            alerta_qr,
            alerta_teste,
            exportar_historico,
            get_espera_widgets,
            get_perfis,
            perfil_criar_atual,
            perfil_salvar_lista,
            perfil_excluir,
            get_discos,
            get_foto_espera,
            salvar_foto_espera,
            remover_foto_espera,
            exportar_backup,
            importar_backup,
            update_status,
            update_check,
            update_apply,
            get_clima,
            toggle_fullscreen,
            close_app
        ])
        .setup(|app| {
            let window = app.get_webview_window("main").expect("janela main");
            if let Some(s) = load_state() {
                let _ = window.set_size(tauri::PhysicalSize::new(s.width, s.height));
                let _ = window.set_position(tauri::PhysicalPosition::new(s.x, s.y));
                if s.fullscreen {
                    let _ = window.set_fullscreen(true);
                } else if s.maximized {
                    let _ = window.maximize();
                }
            } else if let Some(monitor) = telinha(&window) {
                // Primeira abertura: vai direto para a telinha do painel
                // (1280x400), em tela cheia de verdade nela (sem moldura),
                // igual ao painel atual. Esc/F11 volta para janela.
                let pos = *monitor.position();
                let size = *monitor.size();
                let _ = window.set_position(pos);
                let _ = window.set_size(size);
                let _ = window.set_fullscreen(true);
            } else {
                let _ = window.center();
            }
            // Na telinha, fica por cima igual ao painel atual (que e
            // topmost); sem isso ele abre atras do 0.5.0 e some.
            if let Ok(Some(monitor)) = window.current_monitor() {
                let s = monitor.size();
                if (1100..=1400).contains(&s.width) && (320..=520).contains(&s.height) {
                    let _ = window.set_always_on_top(true);
                }
            }
            // Fora da barra de tarefas: programa de fundo, icone na
            // bandeja do sistema (perto do relogio).
            let _ = window.set_skip_taskbar(true);
            montar_bandeja(app)?;
            let _ = window.show();
            save_state(
                window.is_maximized().unwrap_or(false),
                window.is_fullscreen().unwrap_or(false),
                window.inner_size().unwrap_or_default(),
                window.outer_position().unwrap_or_default(),
            );
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::Resized(_) | WindowEvent::Moved(_) => {
                save_state(
                    window.is_maximized().unwrap_or(false),
                    window.is_fullscreen().unwrap_or(false),
                    window.inner_size().unwrap_or_default(),
                    window.outer_position().unwrap_or_default(),
                );
            }
            // Fechar a janela oculta para a bandeja; encerrar de
            // verdade e o "Sair" do menu da bandeja.
            WindowEvent::CloseRequested { api, .. } => {
                save_state(
                    window.is_maximized().unwrap_or(false),
                    window.is_fullscreen().unwrap_or(false),
                    window.inner_size().unwrap_or_default(),
                    window.outer_position().unwrap_or_default(),
                );
                api.prevent_close();
                let _ = window.hide();
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("erro ao abrir o Sensor Panel");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estado_janela_ida_e_volta() {
        let s = WindowState {
            width: 1500,
            height: 560,
            x: 120,
            y: -40,
            maximized: true,
            fullscreen: true,
        };
        assert_eq!(parse_state(&format_state(&s)), Some(s));
    }

    #[test]
    fn estado_janela_lixo() {
        assert_eq!(parse_state(""), None);
        assert_eq!(parse_state("{\"width\":10,\"height\":10,\"x\":0,\"y\":0}"), None);
        assert_eq!(parse_state("nada a ver"), None);
    }

    #[test]
    fn pin_gerado_tem_6_digitos() {
        for _ in 0..20 {
            let s = gerar_pin();
            assert!(pin_valido(&s), "{s}");
        }
        assert!(!pin_valido(""));
        assert!(!pin_valido("12345"));
        assert!(!pin_valido("abcdef12"));
    }

    #[test]
    fn marcador_atualizacao_le_campos() {
        let m = "{\"versao\":\"1.1.0\",\"exe_novo\":\"C:\\\\pasta\\\\sensor-panel-ui.exe\"}";
        assert_eq!(extrair_campo(m, "versao").as_deref(), Some("1.1.0"));
        assert_eq!(
            extrair_campo(m, "exe_novo").as_deref(),
            Some("C:\\pasta\\sensor-panel-ui.exe")
        );
        assert_eq!(extrair_campo("lixo", "versao"), None);
    }

    #[test]
    fn controle_estado_nao_vaza_segredo() {
        let mut c = Config::default();
        c.celular_senha = "senha-secreta".into();
        c.alerta_topico = "topico-secreto".into();
        let j = controle_estado_json(
            &c,
            &UpdateState::default(),
            &EstadoEspera::default(),
            Some("Teste enviado."),
        );
        assert!(j.contains("\"modo_jogo\":true"), "{j}");
        assert!(j.contains("\"layout\":\"3cartoes\""), "{j}");
        assert!(!j.contains("senha-secreta"), "{j}");
        assert!(!j.contains("topico-secreto"), "{j}");
        assert!(!j.contains("celular_senha") && !j.contains("alerta_topico"), "{j}");
        // 1.7.0: estado da espera/minutos/animacoes vai ao celular.
        assert!(j.contains("\"espera_forcada\":false"), "{j}");
        assert!(j.contains("\"descanso_minutos\":5"), "{j}");
        assert!(j.contains("\"animacoes_fluidas\":true"), "{j}");
        // 1.8.0: limites/status do alerta vao, o topico nao.
        assert!(j.contains("\"alerta_temp_c\":85"), "{j}");
        assert!(j.contains("\"alerta_vram_percent\":95"), "{j}");
        assert!(j.contains("\"alerta_disco_percent\":92"), "{j}");
        assert!(j.contains("\"alerta_status\":\"Teste enviado.\""), "{j}");
        // 1.9.0: paginas da espera + aviso de disco vao ao celular.
        assert!(j.contains("\"espera_pagina_segundos\":15"), "{j}");
        assert!(j.contains("\"espera_pagina_agenda\":false"), "{j}");
        assert!(j.contains("\"espera_pagina_canal\":true"), "{j}");
        assert!(j.contains("\"disco_aviso_dias\":30"), "{j}");
        // 2.0.0: cor de destaque/escurecimento da foto vao ao
        // celular; segredos continuam fora (acima).
        assert!(j.contains("\"cor_destaque\":\"\""), "{j}");
        assert!(j.contains("\"espera_foto_escurecer_percent\":55"), "{j}");
        assert!(j.contains("\"tem_foto_espera\":"), "{j}");
    }

    #[test]
    fn update_status_json_sem_disponivel() {
        let u = UpdateState::default();
        let j = u.to_json();
        assert!(j.contains("\"disponivel\":null"), "{j}");
        assert!(j.contains(&format!("\"atual\":\"{}\"", atualizacao::VERSAO_ATUAL)), "{j}");
    }
}
