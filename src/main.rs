//! sensor-core: nucleo Rust do Sensor Panel (sem UI), fase 1.
//! Uso:
//!   sensor-core --once            uma leitura em JSON e sai
//!   sensor-core --watch           JSON a cada 1s (Ctrl+C para parar)
//!   sensor-core --once --out arq  grava o JSON no arquivo (diagnostico)
//!   sensor-core --atualizacao     checa a release nova no GitHub (JSON)
//!   sensor-core --atualizacao-baixar <pasta>
//!                                 baixa o zip da release e confere o
//!                                 sha256 na pasta (nao instala nada)
//!   sensor-core --atividade       diagnostico de atividade
//!                                 (mouse/teclado/controle) em JSON
//! Sem argumento = --once.
//! A leitura em si mora na biblioteca (collector.rs), reaproveitada
//! pela interface Tauri da fase 2.

use sensor_core::atualizacao;
use sensor_core::collector::Collector;
use sensor_core::snapshot_to_json;
use std::io::Write;
use std::time::{Duration, Instant};

fn timing(label: &str, start: Instant) {
    if std::env::var_os("SENSOR_CORE_TIMING").is_some() {
        eprintln!("timing {label}: {} ms", start.elapsed().as_millis());
    }
}

fn main() {
    let total = Instant::now();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut mode = "--once";
    let mut out_path: Option<String> = None;
    let mut baixar_para: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--once" | "--watch" => mode = if args[i] == "--watch" { "--watch" } else { "--once" },
            "--out" => {
                i += 1;
                out_path = args.get(i).cloned();
                if out_path.is_none() {
                    eprintln!("--out precisa de um caminho");
                    std::process::exit(2);
                }
            }
            "--atualizacao" => mode = "--atualizacao",
            "--atividade" => mode = "--atividade",
            "--atualizacao-baixar" => {
                mode = "--atualizacao-baixar";
                i += 1;
                baixar_para = args.get(i).cloned();
                if baixar_para.is_none() {
                    eprintln!("--atualizacao-baixar precisa de uma pasta");
                    std::process::exit(2);
                }
            }
            "--help" | "-h" => {
                println!("sensor-core --once | --watch [--out arquivo] | --atualizacao | --atualizacao-baixar <pasta> | --atividade");
                return;
            }
            other => {
                eprintln!("argumento desconhecido: {other} (use --once ou --watch)");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    // Diagnostico da atualizacao (item 1 da 1.1.0): mesmo caminho
    // de codigo da interface, sem instalar nada.
    if mode == "--atualizacao" || mode == "--atualizacao-baixar" {
        match atualizacao::checar_ultima_release() {
            Ok(info) => {
                let tem = atualizacao::tem_atualizacao(atualizacao::VERSAO_ATUAL, &info.versao);
                println!(
                    "{{\"atual\":\"{}\",\"ultima_release\":\"{}\",\"tem_atualizacao\":{}}}",
                    atualizacao::VERSAO_ATUAL, info.versao, tem
                );
                if mode == "--atualizacao-baixar" {
                    let pasta = std::path::PathBuf::from(baixar_para.unwrap());
                    match atualizacao::baixar_e_conferir(&info, &pasta) {
                        Ok(zip) => println!("baixado e sha256 conferido: {}", zip.display()),
                        Err(e) => {
                            eprintln!("download/conferencia falhou: {e}");
                            std::process::exit(1);
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("checagem de atualizacao falhou: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    // 1.6.0/1.6.1: monitor do controle tambem no CLI, para o
    // snapshot e o --atividade enxergarem o DualSense/Xbox.
    let atividade = sensor_core::atividade::nova_atividade_compartilhada();
    sensor_core::win::iniciar_monitor_controle(atividade.clone());
    if mode == "--atividade" {
        // Janela curta de escuta: enumerar o controle e pegar
        // atividade se ele estiver em uso agora.
        std::thread::sleep(Duration::from_millis(2000));
        let (unificado, info) = sensor_core::atividade::AtividadeInfo::montar(
            sensor_core::win::idle_segundos(),
            &atividade.lock().unwrap(),
            Instant::now(),
        );
        println!("{}", info.to_json(unificado));
        return;
    }

    let t = Instant::now();
    let mut collector = Collector::new();
    collector.set_atividade(atividade);
    collector.prime();
    timing("init+primeira amostra", t);

    // Janela de amostragem de 1s: CPU %, rede e atividade da GPU ficam
    // comparaveis com o painel (que tambem atualiza de 1 em 1s).
    std::thread::sleep(Duration::from_millis(1000));

    if mode == "--once" {
        let json = snapshot_to_json(&collector.snapshot());
        match &out_path {
            Some(path) => {
                if let Err(e) = std::fs::write(path, format!("{json}\n")) {
                    eprintln!("nao gravou {path}: {e}");
                    std::process::exit(1);
                }
            }
            None => println!("{json}"),
        }
        timing("total", total);
    } else {
        let stdout = std::io::stdout();
        loop {
            let line = snapshot_to_json(&collector.snapshot());
            let mut lock = stdout.lock();
            if writeln!(lock, "{line}").is_err() || lock.flush().is_err() {
                break; // pipe fechado
            }
            drop(lock);
            std::thread::sleep(Duration::from_secs(1));
        }
    }
}
