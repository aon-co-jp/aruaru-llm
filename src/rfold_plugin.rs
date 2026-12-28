// Bundled copy of RFold plugin manager v0.2.1 (source of truth: RFold/src/plugin.rs). x3mem bundles the same file.
#![allow(dead_code)]
//! Plugin manager shared by aruaru-llm and x3mem. Both ship the same plugin; whichever is installed
//! first puts it in one shared folder, the other one then says "already installed".
//! aruaru-llm と x3mem の両方に同梱。先に入れた方が共有フォルダに置き、後からは「既にインストール済み」と表示する。
//!
//! Shared folder: `$RFOLD_HOME`, else Windows `%PROGRAMDATA%\aon-co-jp\rfold`, else
//! `$XDG_DATA_HOME/aon-co-jp/rfold` or `$HOME/.local/share/aon-co-jp/rfold`.
//! Files: `VERSION` (text) and optionally the `rfold` executable. Only this folder is written.
//! "Latest" has two meanings: `ensure` compares with the version bundled in the host app (offline);
//! `check_online` / `install_online` ask GitHub Releases of aon-co-jp/RFold (via the system `curl`, HTTPS only),
//! download the binary plus its `.sha256` file, verify SHA-256 and only then store it. The downloaded file is
//! never executed by this code. A checksum served from the same place catches corruption, not a hijacked repo.

use std::fs;
use std::path::{Path, PathBuf};

pub const PLUGIN_VERSION: &str = "0.2.1";

pub fn default_dir() -> PathBuf {
    if let Some(h) = std::env::var_os("RFOLD_HOME") {
        return PathBuf::from(h);
    }
    if cfg!(windows) {
        if let Some(p) = std::env::var_os("PROGRAMDATA") {
            return PathBuf::from(p).join("aon-co-jp").join("rfold");
        }
    }
    if let Some(x) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(x).join("aon-co-jp").join("rfold");
    }
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share/aon-co-jp/rfold")
}

pub fn installed_version(dir: &Path) -> Option<String> {
    let s = fs::read_to_string(dir.join("VERSION")).ok()?;
    let v = s.trim().to_string();
    if v.is_empty() { None } else { Some(v) }
}

fn parse(v: &str) -> Vec<u64> {
    v.trim_start_matches('v').split('.').map(|p| p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0)).collect()
}

/// -1 / 0 / 1 like `a.cmp(b)` on dotted numbers.
pub fn compare(a: &str, b: &str) -> i32 {
    let (x, y) = (parse(a), parse(b));
    for i in 0..x.len().max(y.len()) {
        let (p, q) = (x.get(i).copied().unwrap_or(0), y.get(i).copied().unwrap_or(0));
        if p != q {
            return if p < q { -1 } else { 1 };
        }
    }
    0
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    NotInstalled,
    UpToDate(String),
    Older { installed: String, bundled: String },
    Newer { installed: String, bundled: String },
}

pub fn status(dir: &Path, bundled: &str) -> Status {
    match installed_version(dir) {
        None => Status::NotInstalled,
        Some(i) => match compare(&i, bundled) {
            0 => Status::UpToDate(i),
            -1 => Status::Older { installed: i, bundled: bundled.into() },
            _ => Status::Newer { installed: i, bundled: bundled.into() },
        },
    }
}

/// English line then Japanese line.
pub fn message(s: &Status) -> String {
    match s {
        Status::NotInstalled => "RFold plugin is not installed.\nRFold プラグインはまだインストールされていません。".into(),
        Status::UpToDate(v) => format!("RFold plugin is already installed (v{v}, up to date).\nRFold プラグインは既にインストール済みです(v{v}、最新)。"),
        Status::Older { installed, bundled } => format!(
            "RFold plugin v{installed} is already installed; a newer one (v{bundled}) is bundled. Choose \"install latest\" to update.\nRFold プラグイン v{installed} は既にインストール済みです。同梱の v{bundled} の方が新しいため、「最新版をインストール」を選べば更新できます。"),
        Status::Newer { installed, bundled } => format!(
            "RFold plugin v{installed} is already installed and newer than the bundled v{bundled}; nothing changed.\nRFold プラグイン v{installed} は既にインストール済みで、同梱の v{bundled} より新しいため、何も変更しません。"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Install only if missing; otherwise just report.
    IfMissing,
    /// Install the bundled version when it is newer (or missing); never downgrade.
    InstallLatest,
}

#[derive(Debug)]
pub struct Outcome {
    pub installed_now: bool,
    pub message: String,
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

/// `exe` = the plugin executable to copy next to VERSION (None: only the version marker, e.g. when
/// the host links the library directly).
pub fn ensure(dir: &Path, bundled: &str, exe: Option<&Path>, choice: Choice) -> std::io::Result<Outcome> {
    let st = status(dir, bundled);
    let do_install = match (&st, choice) {
        (Status::NotInstalled, _) => true,
        (Status::Older { .. }, Choice::InstallLatest) => true,
        _ => false,
    };
    if !do_install {
        return Ok(Outcome { installed_now: false, message: message(&st) });
    }
    fs::create_dir_all(dir)?;
    if let Some(e) = exe {
        let name = if cfg!(windows) { "rfold.exe" } else { "rfold" };
        fs::copy(e, dir.join(name))?;
    }
    write_atomic(&dir.join("VERSION"), format!("{bundled}\n").as_bytes())?;
    let m = format!("RFold plugin v{bundled} installed.\nRFold プラグイン v{bundled} をインストールしました。");
    Ok(Outcome { installed_now: true, message: m })
}


// ---------------- online "latest" ----------------

pub const RELEASES_API: &str = "https://api.github.com/repos/aon-co-jp/RFold/releases/latest";
pub const RELEASES_DL: &str = "https://github.com/aon-co-jp/RFold/releases/download";

/// SHA-256 (FIPS 180-4), std only.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74,
        0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d,
        0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e,
        0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5,
        0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut m = data.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend(((data.len() as u64) * 8).to_be_bytes());
    for c in m.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([c[4 * i], c[4 * i + 1], c[4 * i + 2], c[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let mj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(mj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// `"tag_name": "v1.2.3"` -> "1.2.3" from a GitHub release JSON (no JSON crate).
pub fn parse_tag(json: &str) -> Option<String> {
    let k = json.find("\"tag_name\"")?;
    let rest = &json[k + 10..];
    let q1 = rest.find('"')?;
    let q2 = rest[q1 + 1..].find('"')?;
    let t = rest[q1 + 1..q1 + 1 + q2].trim_start_matches('v').to_string();
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || c == '.') { None } else { Some(t) }
}

/// First 64 hex characters of a `sha256sum`-style file.
pub fn parse_checksum(text: &str) -> Option<String> {
    let w = text.split_whitespace().next()?.to_ascii_lowercase();
    if w.len() == 64 && w.chars().all(|c| c.is_ascii_hexdigit()) { Some(w) } else { None }
}

pub fn asset_name() -> String {
    let os = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "macos" } else { "linux" };
    let arch = if cfg!(target_arch = "aarch64") { "aarch64" } else { "x86_64" };
    format!("rfold-{os}-{arch}{}", if cfg!(windows) { ".exe" } else { "" })
}

fn fetch(url: &str) -> Result<Vec<u8>, String> {
    if !url.starts_with("https://") {
        return Err("only https is allowed".into());
    }
    let o = std::process::Command::new("curl")
        .args(["-fsSL", "--proto", "=https", "--max-time", "120", "--max-filesize", "268435456", url])
        .output()
        .map_err(|e| format!("curl not available / curl が使えません: {e}"))?;
    if !o.status.success() {
        return Err(format!("download failed / ダウンロード失敗: {url} ({})", o.status));
    }
    Ok(o.stdout)
}

/// Latest released version on GitHub (e.g. "0.2.0").
pub fn check_online() -> Result<String, String> {
    let b = fetch(RELEASES_API)?;
    parse_tag(&String::from_utf8_lossy(&b)).ok_or_else(|| "no release found / リリースが見つかりません".to_string())
}

/// Download the newest release, verify SHA-256, store it next to VERSION. Never runs the file.
/// `fetcher` is injectable for tests.
pub fn install_online_with(dir: &Path, fetcher: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Result<Outcome, String> {
    let latest = parse_tag(&String::from_utf8_lossy(&fetcher(RELEASES_API)?)).ok_or("no release found / リリースが見つかりません")?;
    if let Some(i) = installed_version(dir) {
        if compare(&i, &latest) >= 0 {
            return Ok(Outcome {
                installed_now: false,
                message: format!("Already up to date (installed v{i}, latest online v{latest}).\n既に最新です(導入済み v{i}、オンライン最新 v{latest})。"),
            });
        }
    }
    let name = asset_name();
    let base = format!("{RELEASES_DL}/v{latest}");
    let bin = fetcher(&format!("{base}/{name}"))?;
    let sum = parse_checksum(&String::from_utf8_lossy(&fetcher(&format!("{base}/{name}.sha256"))?)).ok_or("checksum file unreadable / チェックサムが読めません")?;
    if hex(&sha256(&bin)) != sum {
        return Err("SHA-256 mismatch: nothing was installed / SHA-256が一致しないため導入しませんでした".into());
    }
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    write_atomic(&dir.join(if cfg!(windows) { "rfold.exe" } else { "rfold" }), &bin).map_err(|e| e.to_string())?;
    write_atomic(&dir.join("VERSION"), format!("{latest}\n").as_bytes()).map_err(|e| e.to_string())?;
    Ok(Outcome {
        installed_now: true,
        message: format!("Downloaded and installed RFold plugin v{latest} (SHA-256 verified).\nRFold プラグイン v{latest} をダウンロードして導入しました(SHA-256確認済み)。"),
    })
}

pub fn install_online(dir: &Path) -> Result<Outcome, String> {
    install_online_with(dir, &fetch)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rfold-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }
    #[test]
    fn version_compare() {
        assert_eq!(compare("0.1.0", "0.1.0"), 0);
        assert_eq!(compare("0.2.0", "0.10.0"), -1);
        assert_eq!(compare("v1.0", "0.9.9"), 1);
    }
    #[test]
    fn first_install_then_already_installed_both_languages() {
        let d = tmp("a");
        let a = ensure(&d, "0.1.0", None, Choice::IfMissing).unwrap();
        assert!(a.installed_now);
        let b = ensure(&d, "0.1.0", None, Choice::IfMissing).unwrap();
        assert!(!b.installed_now);
        assert!(b.message.contains("already installed") && b.message.contains("既にインストール済み"));
        let _ = fs::remove_dir_all(&d);
    }
    #[test]
    fn older_is_updated_only_on_request_and_never_downgraded() {
        let d = tmp("b");
        ensure(&d, "0.1.0", None, Choice::IfMissing).unwrap();
        let r = ensure(&d, "0.2.0", None, Choice::IfMissing).unwrap();
        assert!(!r.installed_now && r.message.contains("install latest"));
        let u = ensure(&d, "0.2.0", None, Choice::InstallLatest).unwrap();
        assert!(u.installed_now);
        assert_eq!(installed_version(&d).as_deref(), Some("0.2.0"));
        let n = ensure(&d, "0.1.0", None, Choice::InstallLatest).unwrap();
        assert!(!n.installed_now);
        assert_eq!(installed_version(&d).as_deref(), Some("0.2.0"));
        let _ = fs::remove_dir_all(&d);
    }
    #[test]
    fn copies_executable() {
        let d = tmp("c");
        fs::create_dir_all(&d).unwrap();
        let exe = d.join("src-bin");
        fs::write(&exe, b"x").unwrap();
        let t = d.join("shared");
        ensure(&t, "0.1.0", Some(&exe), Choice::IfMissing).unwrap();
        assert!(t.join(if cfg!(windows) { "rfold.exe" } else { "rfold" }).exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(hex(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let long = vec![b'a'; 1000];
        assert_eq!(hex(&sha256(&long)), "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3");
    }
    #[test]
    fn parses_release_json_and_checksum() {
        assert_eq!(parse_tag("{\"url\":\"x\",\"tag_name\": \"v0.3.1\",\"name\":\"q\"}"), Some("0.3.1".into()));
        assert_eq!(parse_tag("{\"tag_name\":\"nightly\"}"), None);
        assert_eq!(parse_checksum(&format!("{}  rfold\n", "ab".repeat(32))), Some("ab".repeat(32)));
        assert_eq!(parse_checksum("zz"), None);
    }
    fn fake(bin: &'static [u8], good_sum: bool, tag: &'static str) -> impl Fn(&str) -> Result<Vec<u8>, String> {
        move |u: &str| {
            if u == RELEASES_API {
                Ok(format!("{{\"tag_name\":\"{tag}\"}}").into_bytes())
            } else if u.ends_with(".sha256") {
                let s = if good_sum { hex(&sha256(bin)) } else { "00".repeat(32) };
                Ok(format!("{s}  file\n").into_bytes())
            } else if u.contains("/download/") {
                Ok(bin.to_vec())
            } else {
                Err("unexpected url".into())
            }
        }
    }
    #[test]
    fn online_install_verifies_checksum_and_never_installs_a_bad_file() {
        let d = tmp("net");
        let bad = install_online_with(&d, &fake(b"BIN", false, "v0.2.0"));
        assert!(bad.is_err());
        assert!(installed_version(&d).is_none());
        let ok = install_online_with(&d, &fake(b"BIN", true, "v0.2.0")).unwrap();
        assert!(ok.installed_now);
        assert_eq!(installed_version(&d).as_deref(), Some("0.2.0"));
        assert_eq!(fs::read(d.join(if cfg!(windows) { "rfold.exe" } else { "rfold" })).unwrap(), b"BIN");
        let again = install_online_with(&d, &fake(b"BIN", true, "v0.2.0")).unwrap();
        assert!(!again.installed_now && again.message.contains("既に最新"));
        let _ = fs::remove_dir_all(&d);
    }
    #[test]
    fn offline_failure_is_a_clean_error() {
        let d = tmp("off");
        let r = install_online_with(&d, &|_| Err("no network".into()));
        assert_eq!(r.unwrap_err(), "no network");
        assert!(!d.exists());
    }
}
