//! Erkennt laufende Spiele: erst über die Listen der Launcher, dann an typischen Dateien neben dem Programm.
use crate::{
    launchers::{self, normalize, Installed, Processes},
    trophies::Result,
};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Dateien und Ordner, die fast nur neben Spielen liegen
const MARKERS: [&str; 28] = [
    "unityplayer.dll", "unityplayer.so", "unityplayer.dylib", "gameassembly.dll", "steam_api.dll", "steam_api64.dll", "libsteam_api.so",
    "libsteam_api.dylib", "galaxy.dll", "galaxy64.dll", "eossdk-win64-shipping.dll", "eossdk-win32-shipping.dll", "microsoftgame.config",
    ".egstore", "__installer", "gameinfo", "data.win", "game.unx", "renpy", "game.rgss3a", "game.rgss2a", "game.rgssad", "rpg_core.js",
    "bink2w64.dll", "binkw32.dll", "fmod64.dll", "fmodex64.dll", "fmodex.dll",
];
/// Programme, die solche Dateien mitbringen können, aber keine Spiele sind. Es zählt ein Teil des Namens.
const NOT_GAMES: [&str; 22] = [
    "launcher", "setup", "install", "unins", "crash", "updat", "helper", "overlay", "redist", "anticheat", "battleye", "beservice", "editor",
    "unityhub", "webhelper", "galaxyclient", "ubisoftconnect", "eadesktop", "battle.net", "playnite", "wallpaper", "platini",
];
/// Hier zählt der ganze Name.
const TOOLS: [&str; 22] = [
    "steam", "steamservice", "upc", "origin", "heroic", "lutris", "chrome", "msedge", "firefox", "brave", "opera", "discord", "spotify", "obs64", "obs",
    "blender", "code", "vlc", "explorer", "unity", "godot", "roblox studio",
];
/// Ordnernamen ohne Aussage, der Titel steht dann weiter oben.
pub(crate) const GENERIC: [&str; 24] = [
    "bin", "bin32", "bin64", "binaries", "win32", "win64", "x64", "x86", "x86_64", "windows", "windowsnoeditor", "windowsclient", "linux", "linuxnoeditor",
    "wingdk", "release", "retail", "_retail_", "build", "game", "client", "live", "content", "versions",
];
/// Hier enden die Spielordner, darüber liegt keiner mehr.
const SHELVES: [&str; 14] = [
    "program files", "program files (x86)", "programme", "games", "spiele", "xboxgames", "downloads", "desktop", "schreibtisch", "documents", "dokumente",
    "applications", "programs", "drive_c",
];

pub struct Detector {
    processes: Processes,
    paths: Vec<String>,
    installed: Vec<Installed>,
    /// Ergebnis je Programmpfad, damit nicht alle fünf Sekunden Ordner gelesen werden
    guesses: HashMap<String, Option<Installed>>,
    known_to_windows: HashSet<String>,
    scanned: Option<Instant>,
}

impl Detector {
    pub fn new() -> Result<Self> {
        Ok(Detector { processes: Processes::new()?, paths: vec![], installed: vec![], guesses: HashMap::new(), known_to_windows: HashSet::new(), scanned: None })
    }

    /// Alle Spiele, die gerade laufen
    pub fn running(&mut self) -> Vec<Installed> {
        self.paths = self.processes.paths();
        if self.scanned.is_none_or(|at| at.elapsed() > Duration::from_secs(60)) {
            self.installed = launchers::installed(&self.paths);
            self.known_to_windows = windows_games();
            self.guesses.clear();
            self.scanned = Some(Instant::now());
        }
        let mut found: Vec<Installed> = vec![];
        for path in &self.paths {
            let game = launchers::owner(&self.installed, path).cloned().or_else(|| {
                let guess = self.guesses.entry(path.clone()).or_insert_with(|| guess(path, self.known_to_windows.contains(path)));
                guess.as_ref().map(|g| with_launcher(g, &self.installed))
            });
            if let Some(game) = game.filter(|g| found.iter().all(|f| f.id != g.id)) {
                found.push(game);
            }
        }
        found
    }

    pub fn steam_roots(&self) -> Vec<PathBuf> {
        launchers::steam_roots(&self.paths)
    }
}

/// Manche Launcher kennen nur eine Datei im Spielordner und nicht das Programm, das sie nachstartet.
fn with_launcher(guess: &Installed, installed: &[Installed]) -> Installed {
    let folder = normalize(&guess.path.to_string_lossy()) + "/";
    installed.iter().find(|g| normalize(&g.path.to_string_lossy()).starts_with(&folder)).unwrap_or(guess).clone()
}

/// Programme wie Browser oder Launcher, erkannt am Dateinamen ohne Endung
pub(crate) fn is_tool(stem: &str) -> bool {
    let name = stem.to_lowercase();
    TOOLS.contains(&name.as_str()) || NOT_GAMES.iter().any(|n| name.contains(n))
}

/// Ordner, in denen Spiele nur nebeneinander liegen
pub(crate) fn is_shelf(p: &Path) -> bool {
    let home = || dirs::home_dir().and_then(|h| fs::canonicalize(h).ok());
    p.parent().is_none() || SHELVES.contains(&folder_name(p).to_lowercase().as_str()) || home().as_deref() == Some(p)
}

/// Kennung für Spiele, denen kein Launcher eine gibt
pub(crate) fn exe_id(title: &str) -> String {
    let slug: String = title.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).take(48).collect();
    format!("exe:{slug}")
}

/// Sieht das Programm wie ein Spiel aus? `known` heißt, dass Windows es selbst als Spiel führt.
fn guess(process: &str, known: bool) -> Option<Installed> {
    if process == launchers::MINECRAFT {
        return Some(Installed { id: "java:minecraft".into(), title: "Minecraft".into(), path: process.into() });
    }
    let lower = process.to_lowercase();
    let system = ["/usr/", "/bin/", "/sbin/", "/lib", "/system/", "/snap/"].iter().any(|p| lower.starts_with(p)) && !lower.contains("/games/");
    if system || lower.get(1..).is_some_and(|p| p.starts_with(":/windows/")) || lower.contains("/drive_c/windows/") {
        return None;
    }
    let exe = fs::canonicalize(process).ok()?; // Bringt unter Windows die echte Schreibweise zurück.
    let stem = exe.file_stem()?.to_string_lossy().into_owned();
    let name = stem.to_lowercase();
    if is_tool(&stem) {
        return None;
    }
    if let Some(bundle) = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")) {
        return mac_bundle(bundle);
    }

    let folder = exe.parent()?;
    let levels: Vec<&Path> = folder.ancestors().take(5).take_while(|p| !is_shelf(p)).collect();

    if let Some((root, info)) = levels.iter().find_map(|p| Some((p, launchers::gog_info(p)?))) {
        if let (Some(id), Some(title)) = (info["gameId"].as_str(), info["name"].as_str()) {
            return Some(Installed { id: format!("gog:{id}"), title: title.into(), path: root.to_path_buf() });
        }
    }
    // Direkt neben dem Programm zählen auch Dateien, die seinen Namen tragen (Unity, Godot).
    let here = entries(folder);
    let engine = here.contains(&format!("{name}_data")) || here.contains(&format!("{name}.pck")) || name.contains("-shipping") || lower.contains("/usr/games/");
    let marked = |files: &HashSet<String>| MARKERS.iter().any(|m| files.contains(*m));
    if !known && !engine && !marked(&here) && !levels.iter().skip(1).any(|p| marked(&entries(p))) {
        return None;
    }

    let root = levels.iter().find(|p| {
        let name = folder_name(p).to_lowercase();
        !GENERIC.contains(&name.as_str()) && !name.starts_with("version-")
    });
    // In einem Unreal-Spiel steht über Binaries erst das Projekt, dann der Spielordner.
    let root = match levels.iter().position(|p| folder_name(p).eq_ignore_ascii_case("binaries")) {
        Some(i) => levels.get(i + 2).or(levels.get(i + 1)).or(root),
        None => root,
    };
    let title = unity_name(folder, &stem).or(root.map(|p| folder_name(p))).unwrap_or(stem);
    Some(Installed { id: exe_id(&title), title, path: root.map_or(exe.clone(), |p| p.to_path_buf()) })
}

fn folder_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn entries(folder: &Path) -> HashSet<String> {
    let names = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_lowercase());
    names.take(2000).collect()
}

/// Unity schreibt Hersteller und Titel in die ersten beiden Zeilen von `<Name>_Data/app.info`.
fn unity_name(folder: &Path, stem: &str) -> Option<String> {
    let text = crate::read_limited(&folder.join(format!("{stem}_Data/app.info")), 4096).ok()?;
    text.lines().nth(1).map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// macOS-Programme nennen ihre App-Store-Kategorie selbst, etwa `public.app-category.puzzle-games`.
fn mac_bundle(bundle: &Path) -> Option<Installed> {
    let info: plist::Dictionary = plist::from_file(bundle.join("Contents/Info.plist")).ok()?;
    let text = |key: &str| info.get(key).and_then(|v| v.as_string()).filter(|v| !v.trim().is_empty());
    let marked = ["MacOS", "Frameworks", "Resources"].iter().any(|d| {
        let files = entries(&bundle.join("Contents").join(d));
        MARKERS.iter().any(|m| files.contains(*m)) || files.iter().any(|f| f.starts_with("goggame-") || f.ends_with(".pck"))
    });
    if !marked && !text("LSApplicationCategoryType").is_some_and(|c| c.ends_with("games")) {
        return None;
    }
    let title = text("CFBundleDisplayName").or(text("CFBundleName")).map_or_else(|| bundle.file_stem().unwrap_or_default().to_string_lossy().into_owned(), str::to_string);
    let id = text("CFBundleIdentifier").unwrap_or(&title);
    Some(Installed { id: format!("exe:{}", id.chars().take(48).collect::<String>()), title, path: bundle.to_path_buf() })
}

/// Programme, die die Windows-Spielleiste schon als Spiel erkannt hat
#[cfg(windows)]
fn windows_games() -> HashSet<String> {
    let children = winreg::HKCU.open_subkey(r"System\GameConfigStore\Children");
    let keys: Vec<_> = children.iter().flat_map(|c| c.enum_keys().flatten().filter_map(|k| c.open_subkey(k).ok())).collect();
    keys.iter().filter_map(|k| k.get_value::<String, _>("MatchedExeFullPath").ok()).filter(|p| !p.is_empty()).map(|p| normalize(&p)).collect()
}

#[cfg(not(windows))]
fn windows_games() -> HashSet<String> {
    HashSet::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;

    /// Legt leere Dateien an und rät für die erste.
    fn look(root: &Path, files: &[&str], known: bool) -> Option<(String, String)> {
        for file in files {
            fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
            if !root.join(file).exists() {
                fs::write(root.join(file), "").unwrap();
            }
        }
        guess(&normalize(&root.join(files[0]).to_string_lossy()), known).map(|g| (g.title, folder_name(&g.path)))
    }

    #[test]
    fn recognises_games_by_their_files() {
        let root = test_dir("guess").join("Games");
        let is = |title: &str, folder: &str| Some((title.to_string(), folder.to_string()));
        assert_eq!(look(&root, &["Fuchs/Fuchs.exe", "Fuchs/UnityPlayer.dll"], false), is("Fuchs", "Fuchs"));
        assert_eq!(look(&root, &["Wald Spiel/Wald/Binaries/Win64/Wald-Win64-Shipping.exe"], false), is("Wald Spiel", "Wald Spiel"));
        assert_eq!(look(&root, &["Tief/bin/x64/tief.exe", "Tief/steam_api64.dll"], false), is("Tief", "Tief"));
        assert_eq!(look(&root, &["Knoten/k.x86_64", "Knoten/k.pck"], false), is("Knoten", "Knoten"));
        assert_eq!(look(&root, &["Blox/Versions/version-1a/BloxPlayer.exe"], true), is("Blox", "Blox"));

        fs::create_dir_all(root.join("u/U_Data")).unwrap();
        fs::write(root.join("u/U_Data/app.info"), "Firma\nEchter Titel\n").unwrap();
        assert_eq!(look(&root, &["u/U.exe"], false), is("Echter Titel", "u"));

        fs::create_dir_all(root.join("g")).unwrap();
        fs::write(root.join("g/goggame-7.info"), r#"{"gameId":"7","name":"Die Sieben"}"#).unwrap();
        assert_eq!(look(&root, &["g/bin/s.exe"], false), is("Die Sieben", "g"));

        // Liegt das Programm lose im Regal, gehört der Ordner nicht dazu.
        assert_eq!(look(&root, &["lose.exe"], true), is("lose", "lose.exe"));
    }

    #[test]
    fn ignores_ordinary_programs() {
        let root = test_dir("guess-no").join("Programme");
        assert_eq!(look(&root, &["Editor/schreiben.exe", "Editor/app.dll"], false), None);
        assert_eq!(look(&root, &["Fuchs/FuchsLauncher.exe", "Fuchs/UnityPlayer.dll"], false), None);
        assert_eq!(look(&root, &["Fuchs/UnityCrashHandler64.exe"], false), None);
        assert_eq!(guess("c:/windows/system32/notepad.exe", true), None);
        assert_eq!(guess("/home/a/.wine/drive_c/windows/system32/services.exe", true), None);
        assert_eq!(guess("/usr/bin/bash", false), None);
    }

    #[test]
    fn mac_games_name_their_category() {
        let app = |name: &str, category: &str| {
            let bundle = test_dir(name).join("Spiel.app");
            fs::create_dir_all(bundle.join("Contents")).unwrap();
            let text = format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleName</key><string>Mein Spiel</string><key>LSApplicationCategoryType</key><string>{category}</string></dict></plist>");
            fs::write(bundle.join("Contents/Info.plist"), text).unwrap();
            mac_bundle(&bundle).map(|g| g.title)
        };
        assert_eq!(app("mac-game", "public.app-category.puzzle-games").as_deref(), Some("Mein Spiel"));
        assert_eq!(app("mac-tool", "public.app-category.utilities"), None);
    }

    #[test]
    fn a_neighbouring_program_belongs_to_the_launcher_entry() {
        let game = |id: &str, path: &str| Installed { id: id.into(), title: id.into(), path: path.into() };
        let installed = [game("faugus:a", "/spiele/fox/start.exe")];
        assert_eq!(with_launcher(&game("exe:fox", "/spiele/fox"), &installed).id, "faugus:a");
        assert_eq!(with_launcher(&game("exe:foxy", "/spiele/foxy"), &installed).id, "exe:foxy");
    }
}
