//! Sichert neue Spielstände, solange ein Spiel ohne lesbare Erfolge läuft. Aus dem Vergleich zweier Stände lässt sich
//! ablesen, wo ein Spiel seinen Fortschritt speichert. Nur auf Wunsch, alles bleibt auf diesem Rechner.
use crate::{capture, detect, launchers::Installed, trophies::Result};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const PAUSE: Duration = Duration::from_secs(30);
const MAX_FILE: u64 = 5 * 1024 * 1024;
/// shortcut: danach endet das Sichern bis zum nächsten Spielstart. Für Spiele mit großen Spielständen bräuchte es ein Aufräumen.
const MAX_SESSION: u64 = 200 * 1024 * 1024;
const MAX_DEPTH: usize = 10;
/// Zwischenspeicher, Protokolle und alles, worin Anmeldedaten stehen können
const SKIP: [&str; 11] = ["temp", "cache", "cookie", "social club", "launcher", "microsoft", "token", "signin", "crash", ".log", ".dmp"];

struct Session {
    game: Installed,
    since: SystemTime,
    target: PathBuf,
    bytes: u64,
}

pub struct Saves {
    folder: PathBuf,
    homes: Vec<PathBuf>,
    sessions: HashMap<String, Session>,
}

impl Saves {
    /// `homes` sind die Ordner des Systems, in denen Spiele ihre Spielstände ablegen, siehe `homes()`.
    pub fn new(folder: PathBuf, homes: Vec<PathBuf>) -> Self {
        Saves { folder, homes, sessions: HashMap::new() }
    }

    /// Alle paar Sekunden aufrufen.
    pub fn tick(&mut self, now: SystemTime, running: &[Installed], steam_roots: &[PathBuf]) -> Result<()> {
        // Die Erfolge echter Steam-Spiele liest Platini schon direkt.
        for game in running.iter().filter(|g| !g.id.starts_with("steam:")) {
            let start = || Session { game: game.clone(), since: now, target: self.folder.join(capture::safe_name(&game.title)).join(seconds(now)), bytes: 0 };
            self.sessions.entry(game.id.clone()).or_insert_with(start);
        }
        let mut result = Ok(());
        self.sessions.retain(|id, session| {
            // Viele Spiele speichern erst beim Beenden, deshalb folgt danach noch ein Durchgang.
            let runs = running.iter().any(|g| g.id == *id);
            if !runs || now.duration_since(session.since).is_ok_and(|d| d >= PAUSE) {
                if let Err(e) = session.collect(now, steam_roots, &self.homes) {
                    result = Err(e);
                }
            }
            runs
        });
        result
    }
}

impl Session {
    fn collect(&mut self, now: SystemTime, steam_roots: &[PathBuf], homes: &[PathBuf]) -> Result<()> {
        let since = std::mem::replace(&mut self.since, now);
        for (i, root) in roots(&self.game, steam_roots, homes).iter().enumerate() {
            let mut found = vec![];
            changed(root, Path::new(""), since, &mut found);
            for (file, size) in found {
                if self.bytes + size > MAX_SESSION {
                    return Ok(());
                }
                let target = self.target.join(seconds(now)).join(i.to_string()).join(&file);
                fs::create_dir_all(target.parent().unwrap_or(&self.target))?;
                match fs::copy(root.join(&file), target) {
                    Ok(n) => self.bytes += n,
                    // Spiele legen beim Speichern oft kurz eine Zwischendatei an.
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e.into()),
                }
            }
        }
        Ok(())
    }
}

/// Dokumente, "Gespeicherte Spiele" und die Datenordner der Programme
pub fn homes() -> Vec<PathBuf> {
    let windows = dirs::home_dir().filter(|_| cfg!(windows)).map(|h| [h.join("Saved Games"), h.join("AppData/LocalLow")]);
    let common = [dirs::document_dir(), dirs::data_dir(), dirs::data_local_dir(), dirs::config_dir()];
    common.into_iter().flatten().chain(windows.into_iter().flatten()).collect()
}

/// Ordner, die nach dem Spiel heißen, direkt in `home` oder eine Ebene tiefer wie `My Games/Spiel` oder `Hersteller/Spiel`.
/// Alles andere dort sind private Dateien und bleibt unangetastet.
fn named_folders(home: &Path, game: &Installed) -> Vec<PathBuf> {
    let key = |name: &str| name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let program = game.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let names: Vec<String> = [key(&game.title), key(&program)].into_iter().filter(|n| n.chars().count() >= 4 && !detect::GENERIC.contains(&n.as_str())).collect();
    let matches = |path: &Path| {
        let folder = key(&path.file_name().unwrap_or_default().to_string_lossy());
        names.iter().any(|n| folder == *n || (n.chars().count() >= 6 && folder.contains(n)))
    };
    let folders = |path: &Path| fs::read_dir(path).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path());
    folders(home).flat_map(|f| if matches(&f) { vec![f] } else { folders(&f).filter(|f| matches(f)).collect() }).collect()
}

/// Der Spielordner, Ordner mit dem Namen des Spiels und die Benutzerordner, die Proton für jedes Spiel einzeln anlegt
fn roots(game: &Installed, steam_roots: &[PathBuf], homes: &[PathBuf]) -> Vec<PathBuf> {
    let folder = if game.path.is_dir() { Some(game.path.as_path()) } else { game.path.parent() };
    // Liegt das Programm lose in Downloads, gehört der Ordner nicht zum Spiel.
    let mut roots: Vec<PathBuf> = folder.filter(|f| f.is_dir() && !detect::is_shelf(f)).map(Path::to_path_buf).into_iter().collect();
    roots.extend(homes.iter().flat_map(|home| named_folders(home, game)));
    for steam in steam_roots {
        let prefixes = fs::read_dir(steam.join("steamapps/compatdata")).into_iter().flatten().flatten();
        roots.extend(prefixes.map(|p| p.path().join("pfx/drive_c/users")).filter(|p| p.is_dir()));
    }
    // ~/.steam/steam zeigt meist auf denselben Ordner wie ~/.local/share/Steam.
    let mut seen = HashSet::new();
    roots.into_iter().filter_map(|r| fs::canonicalize(r).ok()).filter(|r| seen.insert(r.clone())).collect()
}

/// Verknüpfungen bleiben außen vor: Wine legt darüber die echten Dokumente des Nutzers ins Präfix.
fn changed(root: &Path, inner: &Path, since: SystemTime, found: &mut Vec<(PathBuf, u64)>) {
    for entry in fs::read_dir(root.join(inner)).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let (Ok(kind), path) = (entry.file_type(), inner.join(entry.file_name())) else { continue };
        if SKIP.iter().any(|s| name.contains(s)) {
            continue;
        }
        if kind.is_dir() && path.components().count() < MAX_DEPTH {
            changed(root, &path, since, found);
        } else if kind.is_file() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.len() <= MAX_FILE && meta.modified().is_ok_and(|at| at >= since) {
                found.push((path, meta.len()));
            }
        }
    }
}

fn seconds(at: SystemTime) -> String {
    at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;

    fn copies(folder: &Path) -> Vec<String> {
        let mut found = vec![];
        changed(folder, Path::new(""), UNIX_EPOCH, &mut found);
        let mut texts: Vec<String> = found.iter().map(|(f, _)| format!("{} {}", f.file_name().unwrap().to_string_lossy(), fs::read_to_string(folder.join(f)).unwrap())).collect();
        texts.sort();
        texts
    }

    #[test]
    fn new_saves_are_copied_while_playing_and_after_quitting() {
        let dir = test_dir("saves");
        let users = dir.join("steam/steamapps/compatdata/9/pfx/drive_c/users/steamuser");
        for folder in ["Documents/MP3", "Temp", "Documents/Social Club"] {
            fs::create_dir_all(users.join(folder)).unwrap();
        }
        fs::create_dir_all(dir.join("MP3")).unwrap();
        fs::write(dir.join("MP3/game.exe"), "").unwrap();
        let set = |path: PathBuf, text: &str, at: SystemTime| {
            fs::write(&path, text).unwrap();
            fs::File::options().write(true).open(&path).unwrap().set_modified(at).unwrap();
        };
        let start = SystemTime::now();
        let at = |s: u64| start + Duration::from_secs(s);
        set(users.join("Documents/MP3/alt.sav"), "alt", start - Duration::from_secs(100));

        let game = |id: &str| Installed { id: id.into(), title: "Max: Payne".into(), path: dir.join("MP3/game.exe") };
        let (running, roots) = ([game("exe:mp3")], [dir.join("steam"), dir.join("steam")]);
        let mut saves = Saves::new(dir.join("saves"), vec![]);
        saves.tick(at(0), &running, &roots).unwrap();
        set(users.join("Documents/MP3/slot.sav"), "eins", at(5));
        set(users.join("Temp/x.sav"), "nein", at(5));
        set(users.join("Documents/Social Club/autosignin.dat"), "nein", at(5));
        saves.tick(at(10), &running, &roots).unwrap();
        assert!(!dir.join("saves").exists(), "erst nach der Pause");
        saves.tick(at(31), &running, &roots).unwrap();
        saves.tick(at(62), &running, &roots).unwrap();
        assert_eq!(copies(&dir.join("saves")), ["slot.sav eins"], "nur einmal je Änderung");

        set(users.join("Documents/MP3/slot.sav"), "zwei", at(64));
        set(dir.join("MP3/save.dat"), "drei", at(64));
        saves.tick(at(65), &[], &roots).unwrap();
        assert_eq!(copies(&dir.join("saves")), ["save.dat drei", "slot.sav eins", "slot.sav zwei"]);
        assert!(saves.sessions.is_empty());

        saves.tick(at(70), &[game("steam:1")], &roots).unwrap();
        assert!(saves.sessions.is_empty());
    }

    #[test]
    fn only_folders_named_after_the_game_are_read() {
        let home = test_dir("saves-home");
        for folder in ["Rockstar Games/Max Payne 3/saves", "MaxPayne3", "My Games/Max Payne", "Steuer/Max Payne 3 Rechnung/tief", "Privat", "bin", "a/b/Max Payne 3"] {
            fs::create_dir_all(home.join(folder)).unwrap();
        }
        let find = |title: &str, exe: &str| {
            let mut found = named_folders(&home, &Installed { id: "exe:x".into(), title: title.into(), path: home.join(exe) });
            found.sort();
            found.iter().map(|f| f.strip_prefix(&home).unwrap().to_string_lossy().replace('\\', "/")).collect::<Vec<_>>()
        };
        assert_eq!(find("Max Payne 3", "x.exe"), ["MaxPayne3", "Rockstar Games/Max Payne 3", "Steuer/Max Payne 3 Rechnung"]);
        assert_eq!(find("MP", "MaxPayne3.exe").len(), 3, "der Programmname zählt auch");
        assert_eq!(find("Bin", "bin.exe"), Vec::<String>::new(), "zu kurz oder ohne Aussage");
    }
}
