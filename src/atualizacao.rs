//! Atualizacao automatica (item 1 da 1.1.0).
//! Checa a release mais recente do GitHub oficial do projeto,
//! avisa na tela e so baixa/aplica com acao do usuario. O zip e
//! conferido pelo .sha256 publicado antes de qualquer troca, a
//! versao anterior fica guardada para volta atras, e nada e trocado
//! no meio de um jogo sem ele mandar.
//!
//! HTTPS pelo curl.exe que ja vem no Windows (audivel, sem crate
//! nova); a conferencia sha256 e feita aqui dentro (implementacao
//! propria testada contra vetores conhecidos).

use std::path::{Path, PathBuf};
use std::process::Command;

pub const REPO: &str = "sugyua/sensor-panel";
pub const VERSAO_ATUAL: &str = env!("CARGO_PKG_VERSION");

/// Intervalo entre checagens automaticas de atualizacao (1.1.5):
/// ao abrir e depois de hora em hora, para o botao de atualizacao
/// aparecer sem precisar reabrir o painel. 1 checagem/hora nao
/// martela a API do GitHub; falha de rede so reagenda para a
/// proxima hora (sem retry apertado, sem erro na tela principal).
pub const INTERVALO_CHECAGEM_SEGUNDOS: u64 = 3600;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReleaseInfo {
    pub versao: String, // sem o "v" da tag
    pub zip_nome: String,
    pub zip_url: String,
    pub sha_url: String,
}

/// Compara "1.10.0" com "1.9.9" pelos numeros. Sufixo "-beta" na
/// mesma base e mais velho que a estavel; base maior vence sempre.
pub fn comparar_versoes(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    fn partes(v: &str) -> (Vec<u64>, bool) {
        let v = v.trim().trim_start_matches('v');
        let (base, tem_sufixo) = match v.split_once('-') {
            Some((base, _)) => (base, true),
            None => (v, false),
        };
        let nums = base
            .split('.')
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .collect();
        (nums, tem_sufixo)
    }
    let (na, sa) = partes(a);
    let (nb, sb) = partes(b);
    for i in 0..na.len().max(nb.len()) {
        let x = na.get(i).copied().unwrap_or(0);
        let y = nb.get(i).copied().unwrap_or(0);
        if x != y {
            return x.cmp(&y);
        }
    }
    match (sa, sb) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

pub fn tem_atualizacao(atual: &str, disponivel: &str) -> bool {
    comparar_versoes(disponivel, atual) == std::cmp::Ordering::Greater
}

fn json_str(text: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let at = text.find(&pat)? + pat.len();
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

/// Extrai tag e assets (zip windows + .sha256) da resposta da API
/// de releases. Parser minimo tolerante, igual ao resto do projeto.
pub fn parse_release(text: &str) -> Option<ReleaseInfo> {
    let tag = json_str(text, "tag_name")?;
    let versao = tag.trim_start_matches('v').to_string();
    // Cada asset tem "name" e "browser_download_url" proximos; varre
    // os nomes e pega a URL seguinte de cada um.
    let mut zip: Option<(String, String)> = None;
    let mut sha_url = String::new();
    let mut resto = text;
    while let Some(at) = resto.find("\"browser_download_url\"") {
        let antes = &resto[..at];
        let nome = antes
            .rfind("\"name\"")
            .and_then(|n| json_str(&antes[n..], "name"))
            .unwrap_or_default();
        let url = json_str(&resto[at..], "browser_download_url").unwrap_or_default();
        if nome.ends_with("-windows.zip") && !url.is_empty() {
            zip = Some((nome, url));
        } else if nome.ends_with("-windows.zip.sha256") && !url.is_empty() {
            sha_url = url;
        }
        resto = &resto[at + 22..];
    }
    let (zip_nome, zip_url) = zip?;
    if sha_url.is_empty() {
        return None; // sem conferencia publicada, nao oferece update
    }
    Some(ReleaseInfo { versao, zip_nome, zip_url, sha_url })
}

fn curl() -> Command {
    curl_com_timeout(60)
}

fn curl_com_timeout(segundos: u32) -> Command {
    // curl.exe vem no Windows 10/11; no Linux de teste e "curl".
    let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    c.args([
        "-fsSL",
        "--max-time",
        &segundos.to_string(),
        "-A",
        concat!("SensorPanel/", env!("CARGO_PKG_VERSION")),
    ]);
    c
}

/// GET simples devolvendo o corpo como texto.
pub fn http_get_text(url: &str) -> Result<String, String> {
    http_get_text_com_timeout(url, 60)
}

/// GET com teto proprio (clima da tela de descanso usa 10s para
/// nao segurar a interface se a rede estiver lenta/fora).
pub fn http_get_text_com_timeout(url: &str, segundos: u32) -> Result<String, String> {
    let out = curl_com_timeout(segundos)
        .arg(url)
        .output()
        .map_err(|e| format!("curl nao rodou: {e}"))?;
    if !out.status.success() {
        return Err(format!("download falhou ({}) em {url}", out.status));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Baixa um arquivo para o disco (cria a pasta se preciso).
pub fn http_download(url: &str, destino: &Path) -> Result<(), String> {
    if let Some(pai) = destino.parent() {
        std::fs::create_dir_all(pai).map_err(|e| format!("nao criou pasta: {e}"))?;
    }
    let out = curl()
        .arg("-o")
        .arg(destino)
        .arg(url)
        .output()
        .map_err(|e| format!("curl nao rodou: {e}"))?;
    if !out.status.success() {
        return Err(format!("download falhou ({}) em {url}", out.status));
    }
    Ok(())
}

/// POST de texto simples (alerta ntfy). Headers extras opcionais.
pub fn http_post_text(url: &str, corpo: &str, headers: &[(&str, &str)]) -> Result<(), String> {
    let mut cmd = curl();
    cmd.args(["-X", "POST", "--data-binary", corpo]);
    for (k, v) in headers {
        cmd.arg("-H").arg(format!("{k}: {v}"));
    }
    let out = cmd.arg(url).output().map_err(|e| format!("curl nao rodou: {e}"))?;
    if !out.status.success() {
        return Err(format!("envio falhou ({})", out.status));
    }
    Ok(())
}

/// Consulta a release mais recente no GitHub oficial do projeto.
pub fn checar_ultima_release() -> Result<ReleaseInfo, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let texto = http_get_text(&url)?;
    parse_release(&texto).ok_or_else(|| "resposta do GitHub sem zip/sha256 reconhecivel".to_string())
}

/// Baixa zip + .sha256 para a pasta de preparo e confere o hash.
/// Devolve o caminho do zip conferido. Nao instala nada.
pub fn baixar_e_conferir(info: &ReleaseInfo, pasta: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(pasta).map_err(|e| format!("nao criou pasta de atualizacao: {e}"))?;
    let zip_path = pasta.join(&info.zip_nome);
    http_download(&info.zip_url, &zip_path)?;
    let sha_texto = http_get_text(&info.sha_url)?;
    let esperado = sha_texto
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_lowercase();
    if esperado.len() != 64 || !esperado.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("arquivo .sha256 publicado esta ilegivel".into());
    }
    let dados = std::fs::read(&zip_path).map_err(|e| format!("nao leu o zip baixado: {e}"))?;
    let calculado = sha256_hex(&dados);
    if calculado != esperado {
        let _ = std::fs::remove_file(&zip_path);
        return Err("sha256 do zip nao bate com o publicado; download descartado".into());
    }
    Ok(zip_path)
}

/// Extrai o zip com o tar.exe do Windows (bsdtar le zip) para a
/// pasta destino. Devolve o caminho do exe da interface extraido.
pub fn extrair_zip(zip: &Path, destino: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(destino).map_err(|e| format!("nao criou pasta: {e}"))?;
    let tar = if cfg!(windows) { "tar.exe" } else { "tar" };
    let out = Command::new(tar)
        .arg("-xf")
        .arg(zip)
        .arg("-C")
        .arg(destino)
        .output()
        .map_err(|e| format!("tar nao rodou: {e}"))?;
    if !out.status.success() {
        return Err(format!("nao extraiu o zip ({})", out.status));
    }
    // O exe pode estar na raiz do zip ou numa subpasta.
    fn procurar(pasta: &Path, profundidade: u32) -> Option<PathBuf> {
        let exe = pasta.join("sensor-panel-ui.exe");
        if exe.exists() {
            return Some(exe);
        }
        if profundidade == 0 {
            return None;
        }
        for entrada in std::fs::read_dir(pasta).ok()?.flatten() {
            if entrada.path().is_dir() {
                if let Some(p) = procurar(&entrada.path(), profundidade - 1) {
                    return Some(p);
                }
            }
        }
        None
    }
    procurar(destino, 3).ok_or_else(|| "zip sem sensor-panel-ui.exe".to_string())
}

// ---------------------------------------------------------------------------
// SHA-256 (FIPS 180-4), implementacao propria sem crate nova.
// ---------------------------------------------------------------------------

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub fn sha256_hex(dados: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (dados.len() as u64).wrapping_mul(8);
    let mut msg = dados.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for bloco in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([bloco[i * 4], bloco[i * 4 + 1], bloco[i * 4 + 2], bloco[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering;

    #[test]
    fn sha256_vetores_conhecidos() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // 1.000.000 de "a" (vetor classico, cruza muitos blocos).
        assert_eq!(
            sha256_hex(&vec![b'a'; 1_000_000]),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn checagem_automatica_e_de_hora_em_hora() {
        // 1.1.5: ao abrir + 1x/hora (antes 1x/dia), para o botao
        // aparecer sem reabrir o painel, sem martelar a API.
        assert_eq!(INTERVALO_CHECAGEM_SEGUNDOS, 3600);
    }

    #[test]
    fn versoes_comparam_por_numero() {
        assert_eq!(comparar_versoes("1.10.0", "1.9.9"), Ordering::Greater);
        assert_eq!(comparar_versoes("v1.1.0", "1.1.0"), Ordering::Equal);
        assert_eq!(comparar_versoes("1.0.1", "1.1.0"), Ordering::Less);
        assert_eq!(comparar_versoes("1.1.0-beta", "1.1.0"), Ordering::Less);
        assert_eq!(comparar_versoes("1.2.0-beta", "1.1.0"), Ordering::Greater);
        assert!(tem_atualizacao("1.0.1", "1.1.0"));
        assert!(!tem_atualizacao("1.1.0", "1.0.1")); // nunca downgrade
        assert!(!tem_atualizacao("1.1.0", "1.1.0"));
    }

    #[test]
    fn release_parseia_assets() {
        let texto = r#"{"tag_name":"v1.1.0","assets":[
          {"name":"sensor-panel-1.1.0-windows.zip","browser_download_url":"https://example.com/a.zip"},
          {"name":"sensor-panel-1.1.0-windows.zip.sha256","browser_download_url":"https://example.com/a.zip.sha256"}
        ]}"#;
        let info = parse_release(texto).unwrap();
        assert_eq!(info.versao, "1.1.0");
        assert_eq!(info.zip_url, "https://example.com/a.zip");
        assert_eq!(info.sha_url, "https://example.com/a.zip.sha256");
        // Sem sha256 publicado nao oferece atualizacao.
        let sem_sha = r#"{"tag_name":"v9.9.9","assets":[
          {"name":"sensor-panel-9.9.9-windows.zip","browser_download_url":"https://example.com/a.zip"}]}"#;
        assert!(parse_release(sem_sha).is_none());
        assert!(parse_release("lixo").is_none());
    }
}
