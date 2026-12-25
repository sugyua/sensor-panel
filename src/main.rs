//! sensor-core: nucleo Rust do Sensor Panel (sem UI), fase 1.
//! Uso:
//!   sensor-core --once            uma leitura em JSON e sai
//!   sensor-core --watch           JSON a cada 1s (Ctrl+C para parar)
//!   sensor-core --once --out arq  grava o JSON no arquivo (diagnostico)
//! Sem argumento = --once.
//! A leitura em si mora na biblioteca (collector.rs), reaproveitada
//! pela interface Tauri da fase 2.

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
            "--help" | "-h" => {
                println!("sensor-core --once | --watch [--out arquivo]");
                return;
            }
            other => {
                eprintln!("argumento desconhecido: {other} (use --once ou --watch)");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    let t = Instant::now();
    let mut collector = Collector::new();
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
