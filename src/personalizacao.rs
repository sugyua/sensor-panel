//! Personalizacao de verdade (2.0.0 item 10): foto de fundo da
//! espera e backup/exportar+importar num arquivo so.
//!
//! Foto: enviada da galeria pelo celular pareado ou escolhida nas
//! Configuracoes; a tela/celular ja redimensionam para a telinha
//! (canvas 1280x400, JPEG) antes de enviar. Aqui so validamos
//! tipo (magic bytes JPEG/PNG/WebP), tamanho e dimensoes, e
//! guardamos em `espera-foto.img` ao lado do exe — a foto dele
//! fica so no PC dele, nunca sai da rede de casa.
//!
//! Backup: um JSON so com config (SEM segredos: PIN do celular e
//! topico ntfy ficam fora), recordes, historico, consumo, perfis,
//! ultima sessao, discos e a foto (base64). Importar guarda antes
//! uma copia do estado atual em `backup-antes-importar-<unix>/`
//! e preserva PIN/topico/servidor atuais: restaurar nunca
//! derruba o pareamento do celular.

use crate::{format_config, json_escape, parse_config, Config};
use std::path::{Path, PathBuf};

/// Teto do upload da foto (ja redimensionada no aparelho).
pub const FOTO_MAX_BYTES: usize = 8 * 1024 * 1024;
/// Teto do arquivo de backup importado.
pub const BACKUP_MAX_BYTES: usize = 16 * 1024 * 1024;
/// Arquivos de dados que entram no backup (JSON ao lado do exe).
pub const ARQUIVOS_BACKUP: [&str; 7] = [
    "config.json",
    "recordes-rust.json",
    "historico-jogos.json",
    "consumo.json",
    "perfis-jogos.json",
    "ultima-sessao.json",
    "discos-historico.json",
];

pub fn foto_path(dir: &Path) -> PathBuf {
    dir.join("espera-foto.img")
}

/// Tipo da imagem pelos magic bytes. None = nao e JPEG/PNG/WebP.
pub fn foto_tipo(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        Some("image/jpeg")
    } else if bytes.len() >= 8 && &bytes[..8] == b"\x89PNG\r\n\x1a\n" {
        Some("image/png")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Dimensoes (largura, altura) de PNG/JPEG/WebP sem decodificar.
pub fn foto_dimensoes(bytes: &[u8]) -> Option<(u32, u32)> {
    match foto_tipo(bytes)? {
        "image/png" => {
            if bytes.len() < 24 {
                return None;
            }
            let w = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
            let h = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
            Some((w, h))
        }
        "image/jpeg" => {
            // Procura um marcador SOF0/SOF2 com as dimensoes.
            let mut i = 2;
            while i + 9 < bytes.len() {
                if bytes[i] != 0xFF {
                    i += 1;
                    continue;
                }
                let marcador = bytes[i + 1];
                if marcador == 0xC0 || marcador == 0xC2 {
                    let h = u16::from_be_bytes(bytes[i + 5..i + 7].try_into().ok()?) as u32;
                    let w = u16::from_be_bytes(bytes[i + 7..i + 9].try_into().ok()?) as u32;
                    return Some((w, h));
                }
                if marcador == 0xD8 || marcador == 0x01 || (0xD0..=0xD7).contains(&marcador) {
                    i += 2;
                    continue;
                }
                let tam = u16::from_be_bytes(bytes[i + 2..i + 4].try_into().ok()?) as usize;
                if tam < 2 {
                    return None;
                }
                i += 2 + tam;
            }
            None
        }
        "image/webp" => {
            // VP8X guarda (largura-1, altura-1) em 24 bits LE.
            if bytes.len() >= 30 && &bytes[12..16] == b"VP8X" {
                let w = 1 + (bytes[24] as u32 | (bytes[25] as u32) << 8 | (bytes[26] as u32) << 16);
                let h = 1 + (bytes[27] as u32 | (bytes[28] as u32) << 8 | (bytes[29] as u32) << 16);
                Some((w, h))
            } else {
                // VP8/VP8L: aceita sem dimensoes (o teto de bytes
                // ja segura); a tela mostra com object-fit cover.
                Some((0, 0))
            }
        }
        _ => None,
    }
}

/// Valida a foto recebida. Erro em portugues, pronto para a tela.
pub fn validar_foto(bytes: &[u8]) -> Result<&'static str, String> {
    if bytes.is_empty() {
        return Err("Foto vazia.".into());
    }
    if bytes.len() > FOTO_MAX_BYTES {
        return Err("Foto grande demais (máximo 8 MB já redimensionada).".into());
    }
    let tipo = foto_tipo(bytes).ok_or("Arquivo não é foto JPEG, PNG ou WebP.")?;
    let (w, h) = foto_dimensoes(bytes).ok_or("Foto corrompida ou ilegível.")?;
    if w > 2560 || h > 2560 {
        return Err("Foto grande demais para a telinha (máximo 2560 px).".into());
    }
    Ok(tipo)
}

pub fn salvar_foto(dir: &Path, bytes: &[u8]) -> Result<(), String> {
    validar_foto(bytes)?;
    std::fs::write(foto_path(dir), bytes).map_err(|e| format!("Não guardou a foto: {e}"))
}

pub fn remover_foto(dir: &Path) {
    let _ = std::fs::remove_file(foto_path(dir));
}

pub fn tem_foto(dir: &Path) -> bool {
    foto_path(dir).exists()
}

/// Data URL da foto guardada (para a tela da espera desenhar).
/// Sem foto ou foto invalida = None (a espera fica como sempre).
pub fn foto_data_url(dir: &Path) -> Option<String> {
    let bytes = std::fs::read(foto_path(dir)).ok()?;
    let tipo = validar_foto(&bytes).ok()?;
    Some(format!("data:{tipo};base64,{}", base64_encode(&bytes)))
}

// ---------------------------------------------------------------------------
// Base64 minimo (sem crate): foto no backup e data URL da tela.
// ---------------------------------------------------------------------------

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(dados: &[u8]) -> String {
    let mut out = String::with_capacity((dados.len() + 2) / 3 * 4);
    for trio in dados.chunks(3) {
        let b = [trio[0], *trio.get(1).unwrap_or(&0), *trio.get(2).unwrap_or(&0)];
        out.push(B64[(b[0] >> 2) as usize] as char);
        out.push(B64[(((b[0] & 3) << 4) | (b[1] >> 4)) as usize] as char);
        out.push(if trio.len() > 1 {
            B64[(((b[1] & 15) << 2) | (b[2] >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if trio.len() > 2 {
            B64[(b[2] & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn base64_decode(texto: &str) -> Option<Vec<u8>> {
    let limpo: Vec<u8> = texto.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if limpo.len() % 4 != 0 {
        return None;
    }
    let valor = |b: u8| -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some((b - b'A') as u32),
            b'a'..=b'z' => Some((b - b'a' + 26) as u32),
            b'0'..=b'9' => Some((b - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(limpo.len() / 4 * 3);
    for quad in limpo.chunks(4) {
        let pad = quad.iter().filter(|&&b| b == b'=').count();
        if pad > 2 {
            return None;
        }
        let mut n: u32 = 0;
        for (i, &b) in quad.iter().enumerate() {
            let v = if b == b'=' {
                if i < 2 {
                    return None;
                }
                0
            } else {
                valor(b)?
            };
            n = (n << 6) | v;
        }
        out.push((n >> 16) as u8);
        if pad < 2 {
            out.push((n >> 8) as u8);
        }
        if pad < 1 {
            out.push(n as u8);
        }
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// Backup num arquivo so.
// ---------------------------------------------------------------------------

/// Config sem segredos para o backup: PIN e topico ntfy fora,
/// servidor do celular desligado no arquivo (quem restaurar liga
/// de novo se quiser; o pareamento atual nao e afetado).
pub fn config_sem_segredos(config: &Config) -> Config {
    let mut c = config.clone();
    c.celular_senha = String::new();
    c.alerta_topico = String::new();
    c.celular_ligado = false;
    c
}

/// Monta o JSON do backup a partir dos arquivos ao lado do exe.
/// Arquivo ausente simplesmente nao entra (sem inventar dado).
pub fn montar_backup(dir: &Path, config: &Config, criado_unix: u64) -> String {
    let mut arquivos = String::new();
    for nome in ARQUIVOS_BACKUP {
        let conteudo = if nome == "config.json" {
            Some(format_config(&config_sem_segredos(config)))
        } else {
            std::fs::read_to_string(dir.join(nome)).ok()
        };
        if let Some(texto) = conteudo {
            // So entra se for JSON de objeto/array plausivel.
            let t = texto.trim();
            if (t.starts_with('{') && t.ends_with('}')) || (t.starts_with('[') && t.ends_with(']')) {
                if !arquivos.is_empty() {
                    arquivos.push(',');
                }
                arquivos.push_str(&format!("\"{}\":{}", json_escape(nome), t));
            }
        }
    }
    let foto = std::fs::read(foto_path(dir))
        .ok()
        .filter(|b| validar_foto(b).is_ok())
        .map(|b| format!(",\"foto_espera_base64\":\"{}\"", base64_encode(&b)))
        .unwrap_or_default();
    format!(
        "{{\"app\":\"sensor-panel\",\"backup_versao\":1,\"criado_unix\":{criado_unix},\"arquivos\":{{{arquivos}}}{foto}}}\n"
    )
}

/// Extrai o valor JSON cru de uma chave de objeto, respeitando
/// strings e aninhamento. Devolve (valor, resto apos o valor).
fn extrair_valor_json(texto: &str) -> Option<(&str, &str)> {
    let t = texto.trim_start();
    let bytes = t.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    match bytes[0] {
        b'{' | b'[' => {
            let (abre, fecha) = if bytes[0] == b'{' { (b'{', b'}') } else { (b'[', b']') };
            let mut profundidade = 0i32;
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
                    b if b == abre => profundidade += 1,
                    b if b == fecha => {
                        profundidade -= 1;
                        if profundidade == 0 {
                            return Some((&t[..=i], &t[i + 1..]));
                        }
                    }
                    _ => {}
                }
            }
            None
        }
        b'"' => {
            let mut escape = false;
            for (i, &b) in bytes.iter().enumerate().skip(1) {
                if escape {
                    escape = false;
                } else if b == b'\\' {
                    escape = true;
                } else if b == b'"' {
                    return Some((&t[..=i], &t[i + 1..]));
                }
            }
            None
        }
        _ => {
            let fim = t
                .find(|c: char| c == ',' || c == '}' || c == ']' || c.is_whitespace())
                .unwrap_or(t.len());
            if fim == 0 {
                None
            } else {
                Some((&t[..fim], &t[fim..]))
            }
        }
    }
}

/// Le as entradas "nome": valor de um objeto JSON (nivel 1).
fn entradas_objeto(objeto: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut resto = objeto.trim();
    if !resto.starts_with('{') {
        return out;
    }
    resto = &resto[1..];
    loop {
        resto = resto.trim_start_matches([' ', '\t', '\r', '\n', ',']);
        if resto.starts_with('}') || resto.is_empty() {
            break;
        }
        let Some((chave_crua, depois)) = extrair_valor_json(resto) else { break };
        let chave = chave_crua.trim().trim_matches('"').to_string();
        let depois = depois.trim_start();
        let Some(depois) = depois.strip_prefix(':') else { break };
        let Some((valor, resto2)) = extrair_valor_json(depois) else { break };
        out.push((chave, valor.trim().to_string()));
        resto = resto2;
    }
    out
}

/// Resultado de um backup lido e validado.
pub struct BackupLido {
    pub arquivos: Vec<(String, String)>,
    pub foto: Option<Vec<u8>>,
}

/// Valida o texto de um backup: app certo, so arquivos conhecidos,
/// foto valida se vier. Segredos que por acaso venham no arquivo
/// sao descartados na importacao (ver aplicar_backup).
pub fn ler_backup(texto: &str) -> Result<BackupLido, String> {
    if texto.len() > BACKUP_MAX_BYTES {
        return Err("Arquivo de backup grande demais.".into());
    }
    let entradas = entradas_objeto(texto.trim());
    let app_ok = entradas
        .iter()
        .any(|(k, v)| k == "app" && v.trim_matches('"') == "sensor-panel");
    if !app_ok {
        return Err("Este arquivo não é um backup do Sensor Panel.".into());
    }
    let arquivos_texto = entradas
        .iter()
        .find(|(k, _)| k == "arquivos")
        .map(|(_, v)| v.clone())
        .ok_or("Backup sem a parte de arquivos.")?;
    let mut arquivos = Vec::new();
    for (nome, conteudo) in entradas_objeto(&arquivos_texto) {
        if ARQUIVOS_BACKUP.contains(&nome.as_str()) {
            arquivos.push((nome, conteudo));
        }
        // Nome desconhecido: ignora, nunca escreve fora da lista.
    }
    if arquivos.is_empty() {
        return Err("Backup sem nenhum arquivo conhecido.".into());
    }
    let foto = match entradas.iter().find(|(k, _)| k == "foto_espera_base64") {
        Some((_, v)) => {
            let bytes = base64_decode(v.trim_matches('"'))
                .ok_or("Foto do backup está corrompida.")?;
            validar_foto(&bytes)?;
            Some(bytes)
        }
        None => None,
    };
    Ok(BackupLido { arquivos, foto })
}

/// Aplica o backup na pasta: antes guarda copia do estado atual
/// em backup-antes-importar-<unix>/; a config restaurada preserva
/// PIN, porta, servidor ligado e topico atuais (pareamento e
/// alertas nao mudam). Devolve a config nova para a memoria.
pub fn aplicar_backup(
    dir: &Path,
    backup: &BackupLido,
    config_atual: &Config,
    agora_unix: u64,
) -> Result<Config, String> {
    let pasta_antes = dir.join(format!("backup-antes-importar-{agora_unix}"));
    std::fs::create_dir_all(&pasta_antes)
        .map_err(|e| format!("Não criou a cópia de segurança: {e}"))?;
    for nome in ARQUIVOS_BACKUP {
        let origem = dir.join(nome);
        if origem.exists() {
            let _ = std::fs::copy(&origem, pasta_antes.join(nome));
        }
    }
    if foto_path(dir).exists() {
        let _ = std::fs::copy(foto_path(dir), pasta_antes.join("espera-foto.img"));
    }

    let mut config_nova = config_atual.clone();
    for (nome, conteudo) in &backup.arquivos {
        if nome == "config.json" {
            let mut restaurada = parse_config(conteudo);
            // Segredos e servidor: valem os atuais, nunca os do
            // arquivo (que nem deveriam estar la).
            restaurada.celular_senha = config_atual.celular_senha.clone();
            restaurada.celular_porta = config_atual.celular_porta;
            restaurada.celular_ligado = config_atual.celular_ligado;
            restaurada.alerta_topico = config_atual.alerta_topico.clone();
            config_nova = restaurada;
            std::fs::write(dir.join(nome), format_config(&config_nova))
                .map_err(|e| format!("Não gravou {nome}: {e}"))?;
        } else {
            std::fs::write(dir.join(nome), format!("{}\n", conteudo.trim()))
                .map_err(|e| format!("Não gravou {nome}: {e}"))?;
        }
    }
    if let Some(foto) = &backup.foto {
        salvar_foto(dir, foto)?;
    }
    Ok(config_nova)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_minimo(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n".to_vec();
        b.extend_from_slice(&13u32.to_be_bytes());
        b.extend_from_slice(b"IHDR");
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&h.to_be_bytes());
        b.extend_from_slice(&[8, 2, 0, 0, 0, 0, 0, 0, 0]);
        b
    }

    #[test]
    fn foto_valida_tipos_e_tetos() {
        assert_eq!(validar_foto(&png_minimo(1280, 400)).unwrap(), "image/png");
        assert_eq!(foto_dimensoes(&png_minimo(1280, 400)), Some((1280, 400)));
        assert!(validar_foto(b"nao e foto").is_err());
        assert!(validar_foto(&png_minimo(4000, 400)).is_err());
        assert!(validar_foto(&vec![0xFFu8; FOTO_MAX_BYTES + 1]).is_err());
        // JPEG minimo com SOF0 1280x400.
        let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08];
        jpg.extend_from_slice(&400u16.to_be_bytes());
        jpg.extend_from_slice(&1280u16.to_be_bytes());
        jpg.extend_from_slice(&[0u8; 12]);
        assert_eq!(validar_foto(&jpg).unwrap(), "image/jpeg");
        assert_eq!(foto_dimensoes(&jpg), Some((1280, 400)));
    }

    #[test]
    fn base64_ida_e_volta() {
        for dados in [&b""[..], b"a", b"ab", b"abc", b"sensor-panel"] {
            assert_eq!(base64_decode(&base64_encode(dados)).unwrap(), dados);
        }
        assert!(base64_decode("!!!").is_none());
    }

    #[test]
    fn backup_sem_segredos_e_importacao_preserva_pareamento() {
        let dir = std::env::temp_dir().join(format!("sp-backup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut config = Config::default();
        config.celular_senha = "123456".into();
        config.alerta_topico = "topico-secreto".into();
        config.celular_ligado = true;
        config.tema = "roxo".into();
        std::fs::write(dir.join("recordes-rust.json"), "{\"gpu_temp_max_c\":71}\n").unwrap();
        salvar_foto(&dir, &png_minimo(1280, 400)).unwrap();

        let texto = montar_backup(&dir, &config, 123);
        assert!(!texto.contains("123456"), "PIN fora do backup");
        assert!(!texto.contains("topico-secreto"), "topico fora do backup");
        assert!(texto.contains("\"tema\": \"roxo\""));
        assert!(texto.contains("foto_espera_base64"));

        // Importa numa pasta "nova" com outro pareamento valendo.
        let dir2 = std::env::temp_dir().join(format!("sp-backup2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir2);
        std::fs::create_dir_all(&dir2).unwrap();
        let mut atual = Config::default();
        atual.celular_senha = "654321".into();
        atual.alerta_topico = "topico-atual".into();
        atual.celular_ligado = true;
        let lido = ler_backup(&texto).unwrap();
        let nova = aplicar_backup(&dir2, &lido, &atual, 999).unwrap();
        assert_eq!(nova.tema, "roxo");
        assert_eq!(nova.celular_senha, "654321", "PIN atual preservado");
        assert_eq!(nova.alerta_topico, "topico-atual");
        assert!(nova.celular_ligado);
        assert!(tem_foto(&dir2));
        assert!(dir2.join("backup-antes-importar-999").exists());
        let gravada = std::fs::read_to_string(dir2.join("config.json")).unwrap();
        assert!(gravada.contains("654321") && !gravada.contains("123456"));

        assert!(ler_backup("{\"app\":\"outro\"}").is_err());
        assert!(ler_backup("lixo").is_err());
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
    }
}
