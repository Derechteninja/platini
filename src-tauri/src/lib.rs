//! Gemeinsamer Kern der App `platini` und des Befehls `platini-cli`.
/// Text in der Systemsprache; `german()` entscheidet. Platzhalter wie bei `format!`, in beiden Sprachen gleich.
#[macro_export]
macro_rules! tr {
    ($de:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::german() { format!($de $(, $arg)*) } else { format!($en $(, $arg)*) }
    };
}

pub mod auto;
pub mod capture;
pub mod cli;
pub mod detect;
pub mod launchers;
pub mod profiles;
pub mod psn;
pub mod saves;
pub mod server;
pub mod sessions;
pub mod sets;
pub mod showcase;
pub mod trophies;
pub mod watchers;

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
};
use trophies::Result;

/// Deutsch auf deutschen Systemen, sonst Englisch. Tests laufen immer auf Deutsch, egal auf welchem Rechner.
pub fn german() -> bool {
    static GERMAN: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| cfg!(test) || sys_locale::get_locale().is_some_and(|l| l.starts_with("de")));
    *GERMAN
}

pub const DB_FILE: &str = "platini.db";

/// Linux: ~/.local/share/platini, Windows: %APPDATA%\Platini, macOS: ~/Library/Application Support/Platini
pub fn data_dir() -> Result<PathBuf> {
    let folder = if cfg!(target_os = "linux") { "platini" } else { "Platini" };
    let dir = dirs::data_dir().ok_or_else(|| tr!("Kein Datenverzeichnis gefunden", "No data folder found"))?.join(folder);
    fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    Ok(dir)
}

/// Echter Pfad einer Datei, die nach Auflösen von `..` und Links noch in `root` liegen muss
pub fn inside(root: &Path, path: &Path) -> Result<PathBuf> {
    let real = fs::canonicalize(path)?;
    if !real.starts_with(fs::canonicalize(root)?) {
        return Err(tr!("Der Pfad führt aus dem erlaubten Ordner heraus", "The path leads out of the allowed folder").into());
    }
    Ok(real)
}

/// Liest eine Textdatei, aber nie mehr als `max` Bytes.
pub fn read_limited(path: &Path, max: u64) -> Result<String> {
    let mut text = String::new();
    File::open(path)?.take(max + 1).read_to_string(&mut text)?;
    if text.len() as u64 > max {
        return Err(tr!("Die Datei ist größer als {} KB", "The file is larger than {} KB", max / 1024).into());
    }
    Ok(text)
}

fn hex_key() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
    Ok(trophies::hex(&bytes))
}

/// Liest ein 256-Bit-Geheimnis. `None` heißt: Es fehlt oder ist beschädigt.
pub fn read_secret(path: &Path) -> Result<Option<String>> {
    match fs::read(path) {
        Ok(bytes) => {
            restrict(path)?;
            let text = String::from_utf8_lossy(&bytes).trim().to_string();
            Ok(Some(text).filter(|t| t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit())))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display()).into()),
    }
}

/// Legt ein zufälliges 256-Bit-Geheimnis an, das nur der eigene Benutzer lesen darf.
/// Unter Windows sorgt dafür die geerbte Zugriffsliste des Benutzerordners.
pub fn create_secret(path: &Path) -> Result<String> {
    let secret = hex_key()?;
    let mut options = File::options();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    restrict(path)?; // Eine vorhandene Datei behielte sonst ihre alten Rechte.
    file.write_all(secret.as_bytes())?;
    file.sync_all()?;
    Ok(secret)
}

fn restrict(_path: &Path) -> Result<()> {
    #[cfg(unix)]
    fs::set_permissions(_path, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    Ok(())
}

/// Führt einen Befehl der Kommandozeile aus und gibt den Exit-Code zurück.
pub fn cli_main(args: &[String]) -> std::process::ExitCode {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match data_dir().and_then(|dir| cli::run(&args, &dir)) {
        Ok(output) => {
            println!("{output}");
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("platini: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// Leerer Ordner für einen Test; `name` hält parallele Tests auseinander.
#[cfg(test)]
fn test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("platini-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_random_private_and_replaced_when_damaged() {
        let path = test_dir("secret").join("s");
        assert!(read_secret(&path).unwrap().is_none());
        fs::write(&path, "kaputt").unwrap();
        assert!(read_secret(&path).unwrap().is_none());
        let secret = create_secret(&path).unwrap();
        assert_eq!(read_secret(&path).unwrap().as_ref(), Some(&secret));
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&fs::metadata(&path).unwrap().permissions()) & 0o777, 0o600);
        assert_ne!(create_secret(&path).unwrap(), secret);
    }

    #[test]
    fn paths_and_sizes_are_limited() {
        let dir = test_dir("inside");
        fs::create_dir(dir.join("a")).unwrap();
        fs::write(dir.join("a/ok"), "1234").unwrap();
        fs::write(dir.join("geheim"), "x").unwrap();
        assert!(inside(&dir.join("a"), &dir.join("a/ok")).is_ok());
        assert!(inside(&dir.join("a"), &dir.join("a/../geheim")).is_err());
        assert!(read_limited(&dir.join("a/ok"), 4).is_ok());
        assert!(read_limited(&dir.join("a/ok"), 3).is_err());
    }
}
