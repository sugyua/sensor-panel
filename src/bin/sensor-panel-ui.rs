//! Sensor Panel — interface Tauri (Rust).
//! Nucleo de sensores embutido (biblioteca sensor_core), sem processo
//! PowerShell. Frontend estatico em ui-dist/.
//! Arquivos ao lado do exe (pasta do piloto, gravavel):
//!   window-state.json  monitor/posicao/tela cheia
//!   config.json        letras, tema, tarifa, avisos, celular...
//!   recordes-rust.json maximos persistentes (proprio, nao mexe nos
//!                      recordes do painel atual)
//! Servidor do celular: desligado por padrao, so rede local, com
//! senha; o QR leva so a URL.
//! 1.0.1: fora da barra de tarefas, com icone na bandeja do sistema
//! (clique mostra/oculta; menu com Configuracoes e Sair). Fechar a
//! janela oculta para a bandeja; sair de verdade e pelo menu.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use sensor_core::collector::Collector;
use sensor_core::phone::{lan_ip, PhoneServer, SnapshotProvider};
use sensor_core::{format_config, json_escape, parse_config, snapshot_to_json, Config, Records};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, WindowEvent};

enum Pedido {
    Snapshot(std::sync::mpsc::Sender<String>),
    PingHost(String),
}

/// O coletor vive numa thread dedicada (o contexto ADL nao e Send e
/// nao deve trocar de thread); o comando pede a leitura por canal.
struct AppState {
    pedidos: Mutex<std::sync::mpsc::Sender<Pedido>>,
    config: Mutex<Config>,
    phone: Mutex<Option<PhoneServer>>,
    phone_url: Mutex<Option<String>>,
    phone_erro: Mutex<Option<String>>,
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

fn pedir_snapshot(tx: &std::sync::mpsc::Sender<Pedido>) -> String {
    let (resposta_tx, resposta_rx) = std::sync::mpsc::channel();
    if tx.send(Pedido::Snapshot(resposta_tx)).is_err() {
        return "{\"schema\":3,\"notes\":[\"coletor parou\"]}".into();
    }
    resposta_rx
        .recv()
        .unwrap_or_else(|_| "{\"schema\":3,\"notes\":[\"coletor parou\"]}".into())
}

/// Uma leitura completa em JSON (schema 3 + recordes), igual ao CLI.
#[tauri::command]
fn get_snapshot(state: tauri::State<'_, AppState>) -> String {
    pedir_snapshot(&state.pedidos.lock().unwrap())
}

#[tauri::command]
fn get_config(state: tauri::State<'_, AppState>) -> String {
    format_config(&state.config.lock().unwrap())
}

fn phone_status_json(state: &AppState) -> String {
    let ligado = state.phone.lock().unwrap().is_some();
    let url = state.phone_url.lock().unwrap().clone();
    let erro = state.phone_erro.lock().unwrap().clone();
    format!(
        "{{\"ligado\":{},\"url\":{},\"erro\":{}}}",
        ligado,
        url.map(|u| format!("\"{}\"", json_escape(&u))).unwrap_or_else(|| "null".into()),
        erro.map(|e| format!("\"{}\"", json_escape(&e))).unwrap_or_else(|| "null".into()),
    )
}

#[tauri::command]
fn phone_status(state: tauri::State<'_, AppState>) -> String {
    phone_status_json(&state)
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
    if config.celular_senha.is_empty() {
        config.celular_senha = gerar_senha();
        save_config_file(&config);
    }
    let tx = state.pedidos.lock().unwrap().clone();
    let provider: SnapshotProvider = Arc::new(move || pedir_snapshot(&tx));
    match PhoneServer::start(
        "0.0.0.0",
        config.celular_porta,
        config.celular_senha.clone(),
        config.tarifa_kwh,
        provider,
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

fn gerar_senha() -> String {
    // 8 caracteres legiveis a partir do relogio (senha local do celular;
    // ele pode trocar na tela de configuracoes).
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let alfabeto: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
    let mut x = (nanos as u64) ^ ((std::process::id() as u64) << 21);
    (0..8)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            alfabeto[(x % alfabeto.len() as u64) as usize] as char
        })
        .collect()
}

/// Salva a config vinda da tela, aplica ping/celular e devolve o
/// estado do servidor do celular em JSON.
#[tauri::command]
fn save_config(state: tauri::State<'_, AppState>, text: String) -> String {
    let novo = parse_config(&text);
    let ping_mudou = {
        let mut atual = state.config.lock().unwrap();
        let mudou = atual.ping_host != novo.ping_host;
        *atual = novo.clone();
        mudou
    };
    save_config_file(&novo);
    if ping_mudou {
        let _ = state
            .pedidos
            .lock()
            .unwrap()
            .send(Pedido::PingHost(novo.ping_host.clone()));
    }
    // Senha/porta/tarifa mudaram com o servidor ligado: reinicia.
    {
        let mut phone = state.phone.lock().unwrap();
        if let Some(server) = phone.take() {
            server.stop();
        }
    }
    sync_phone(&state);
    phone_status_json(&state)
}

/// QR code (SVG) da URL do celular. So a URL, nunca a senha.
#[tauri::command]
fn phone_qr(state: tauri::State<'_, AppState>) -> String {
    let url = state.phone_url.lock().unwrap().clone();
    match url {
        Some(url) => match qrcode::QrCode::new(url.as_bytes()) {
            Ok(code) => code
                .render::<qrcode::render::svg::Color>()
                .min_dimensions(220, 220)
                .dark_color(qrcode::render::svg::Color("#0d1017"))
                .light_color(qrcode::render::svg::Color("#ffffff"))
                .build(),
            Err(_) => String::new(),
        },
        None => String::new(),
    }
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
        // pedido do usuario ("ainda aparece em modo janela").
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
    let sair = MenuItem::with_id(app, "sair", "Sair", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &mostrar_ocultar,
            &configuracoes,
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
            "configuracoes" => {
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
    let config = load_config();
    // Garante o config.json legivel na pasta desde a primeira abertura.
    if !config_path().exists() {
        save_config_file(&config);
    }
    let ping_host_inicial = config.ping_host.clone();

    let (tx, rx) = std::sync::mpsc::channel::<Pedido>();
    std::thread::spawn(move || {
        let mut collector = Collector::new();
        collector.set_ping_host(&ping_host_inicial);
        collector.prime();
        let records_path = exe_dir().join("recordes-rust.json");
        let mut records = std::fs::read_to_string(&records_path)
            .map(|t| Records::parse(&t))
            .unwrap_or_default();
        while let Ok(pedido) = rx.recv() {
            match pedido {
                Pedido::PingHost(host) => collector.set_ping_host(&host),
                Pedido::Snapshot(resposta) => {
                    let snapshot = collector.snapshot();
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    if records.update(&snapshot, now) {
                        let _ = std::fs::write(
                            &records_path,
                            format!("{}\n", records.to_json()),
                        );
                    }
                    let mut json = snapshot_to_json(&snapshot);
                    json.pop(); // tira o } final e encaixa os recordes
                    json.push_str(&format!(",\"recordes\":{}}}", records.to_json()));
                    let _ = resposta.send(json);
                }
            }
        }
    });

    let state = AppState {
        pedidos: Mutex::new(tx),
        config: Mutex::new(config),
        phone: Mutex::new(None),
        phone_url: Mutex::new(None),
        phone_erro: Mutex::new(None),
    };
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
            get_config,
            save_config,
            phone_status,
            phone_qr,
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
    fn senha_gerada_tem_8_caracteres() {
        let s = gerar_senha();
        assert_eq!(s.len(), 8);
        assert!(s.chars().all(|c| c.is_ascii_alphanumeric()));
    }
}
