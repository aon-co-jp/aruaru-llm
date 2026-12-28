// Bundled copy of RFold plugin manager (source of truth: RFold/src/plugin.rs). x3mem bundles the same file.
#![allow(dead_code)]
//! Plugin manager shared by aruaru-llm and x3mem. Both ship the same plugin; whichever is installed
//! first puts it in one shared folder, the other one then says "already installed".
//! aruaru-llm と x3mem の両方に同梱。先に入れた方が共有フォルダに置き、後からは「既にインストール済み」と表示する。
//!
//! Shared folder: `$RFOLD_HOME`, else Windows `%PROGRAMDATA%\aon-co-jp\rfold`, else
//! `$XDG_DATA_HOME/aon-co-jp/rfold` or `$HOME/.local/share/aon-co-jp/rfold`.
//! Files: `VERSION` (text) and optionally the `rfold` executable. Only this folder is written.
//! "Latest" means the version bundled with the host app; nothing is downloaded (no network code).

use std::fs;
use std::path::{Path, PathBuf};

pub const PLUGIN_VERSION: &str = "0.1.0";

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
}
