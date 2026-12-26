//! Liest, welche Spiele die Launcher installiert haben, und ordnet ihnen laufende Prozesse zu.
use crate::trophies::Result;
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::{
    collections::HashSet,
    fs,
    path::{Component, Path, PathBuf},
};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    /// Zum Beispiel `steam:250820`
    pub id: String,
    pub title: String,
    /// Spielordner oder einzelne Programmdatei
    pub path: PathBuf,
}

/// Steht für ein laufendes Minecraft: Dort heißt das Programm nur `java`.
pub const MINECRAFT: &str = "//java/minecraft";

/// Prozessliste, die sich zwischen den Abfragen die Pfade merkt
pub struct Processes(System);

impl Processes {
    pub fn new() -> Result<Self> {
        Ok(Processes(System::new()?))
    }

    /// Pfade aller laufenden Programme. Unter Wine und Proton steht das Spiel nur in der Befehlszeile.
    pub fn paths(&mut self) -> Vec<String> {
        let mut what = ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet).with_cmd(UpdateKind::OnlyIfNotSet);
        if cfg!(target_os = "linux") {
            what = what.with_environ(UpdateKind::OnlyIfNotSet);
        }
        self.0.refresh_processes_specifics(ProcessesToUpdate::All, true, what);
        let mut paths = HashSet::new();
        for process in self.0.processes().values() {
            paths.extend(process.exe().map(|exe| normalize(&exe.to_string_lossy())));
            if process.cmd().iter().any(|arg| arg == "--assetIndex") {
                paths.insert(MINECRAFT.to_string());
            }
            if cfg!(target_os = "linux") {
                let prefix = process.environ().iter().find_map(|v| v.to_str()?.strip_prefix("WINEPREFIX="));
                let args = process.cmd().iter().map(|arg| wine_path(&arg.to_string_lossy(), prefix));
                paths.extend(args.filter(|arg| arg.to_lowercase().ends_with(".exe")));
            }
        }
        paths.into_iter().collect()
    }
}

/// Macht Pfade vergleichbar: Schrägstriche, Wine-Laufwerk Z: und Groß-/Kleinschreibung.
pub(crate) fn normalize(path: &str) -> String {
    let path = path.replace('\\', "/");
    if cfg!(target_os = "linux") {
        path.strip_prefix("Z:").or(path.strip_prefix("z:")).unwrap_or(&path).to_string()
    } else {
        path.strip_prefix("//?/").unwrap_or(&path).to_lowercase()
    }
}

/// Laufwerk C: liegt unter Wine im Präfix.
fn wine_path(arg: &str, prefix: Option<&str>) -> String {
    let path = normalize(arg);
    match (path.strip_prefix("C:/").or(path.strip_prefix("c:/")), prefix) {
        (Some(rest), Some(prefix)) => format!("{}/drive_c/{rest}", prefix.trim_end_matches('/')),
        _ => path,
    }
}

/// Das Spiel, in dessen Ordner das Programm liegt
pub fn owner<'a>(games: &'a [Installed], process: &str) -> Option<&'a Installed> {
    let folder = |g: &Installed| normalize(&g.path.to_string_lossy()).trim_end_matches('/').to_string();
    let inside = games.iter().map(|g| (folder(g), g)).filter(|(path, _)| {
        // Ein Laufwerk oder /home wäre kein Spielordner.
        path.matches('/').count() >= 2 && process.strip_prefix(path.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    });
    // Bei verschachtelten Ordnern gilt der genaueste.
    inside.max_by_key(|(path, _)| path.len()).map(|(_, game)| game)
}

/// Alle installierten Spiele. `process_paths` verrät unter Windows, wo Steam liegt.
pub fn installed(process_paths: &[String]) -> Vec<Installed> {
    let mut games = vec![];
    for root in steam_roots(process_paths) {
        games.extend(steam(&root));
        games.extend(steam_shortcuts(&root));
    }
    for root in heroic_roots() {
        games.extend(heroic(&root));
    }
    for (data, config) in lutris_roots() {
        games.extend(lutris(&data, &config));
    }
    for root in faugus_roots() {
        games.extend(faugus(&root));
    }
    if let Some(folder) = epic_manifests() {
        games.extend(epic(&folder));
    }
    games.extend(registry());
    let mut seen = HashSet::new();
    games.retain(|g| seen.insert(g.id.clone()));
    games
}

pub(crate) fn steam_roots(process_paths: &[String]) -> Vec<PathBuf> {
    let mut roots = vec![];
    if cfg!(windows) {
        roots.extend(std::env::var_os("ProgramFiles(x86)").map(|p| Path::new(&p).join("Steam")));
        // Steam auf einem anderen Laufwerk: Der laufende Client zeigt es.
        roots.extend(process_paths.iter().filter_map(|p| p.strip_suffix("/steam.exe")).map(PathBuf::from));
    } else if cfg!(target_os = "macos") {
        roots.extend(dirs::data_dir().map(|d| d.join("Steam")));
    } else {
        roots.extend(dirs::data_dir().map(|d| d.join("Steam")));
        roots.extend(dirs::home_dir().map(|d| d.join(".steam/steam")));
        roots.extend(dirs::home_dir().map(|d| d.join(".var/app/com.valvesoftware.Steam/.local/share/Steam")));
    }
    roots
}

fn heroic_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = dirs::config_dir().map(|d| d.join("heroic")).into_iter().collect();
    if cfg!(target_os = "linux") {
        roots.extend(dirs::home_dir().map(|d| d.join(".var/app/com.heroicgameslauncher.hgl/config/heroic")));
    }
    roots
}

/// Lutris gibt es nur unter Linux. Je Installation Daten- und Konfigurationsordner.
fn lutris_roots() -> Vec<(PathBuf, PathBuf)> {
    if !cfg!(target_os = "linux") {
        return vec![];
    }
    let native = dirs::data_dir().zip(dirs::config_dir()).map(|(d, c)| (d.join("lutris"), c.join("lutris")));
    let flatpak = dirs::home_dir().map(|h| h.join(".var/app/net.lutris.Lutris")).map(|r| (r.join("data/lutris"), r.join("config/lutris")));
    native.into_iter().chain(flatpak).collect()
}

/// Alle Werte zu einem Schlüssel aus Valves Textformat, dessen Zeilen `"key"  "value"` lauten
fn vdf_values(text: &str, key: &str) -> Vec<String> {
    let value = |line: &str| {
        let rest = line.trim().strip_prefix('"')?.strip_prefix(key)?.strip_prefix('"')?.trim();
        Some(rest.strip_prefix('"')?.strip_suffix('"')?.replace("\\\\", "\\").replace("\\\"", "\""))
    };
    text.lines().filter_map(value).collect()
}

fn steam(root: &Path) -> Vec<Installed> {
    let libraries = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    let mut games = vec![];
    for library in vdf_values(&libraries, "path") {
        let apps = Path::new(&library).join("steamapps");
        for entry in fs::read_dir(&apps).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            let text = fs::read_to_string(entry.path()).unwrap_or_default();
            let first = |key| vdf_values(&text, key).into_iter().next();
            let (Some(id), Some(title), Some(folder)) = (first("appid"), first("name"), first("installdir")) else { continue };
            // Steamworks, SteamVR, Wallpaper Engine und Proton laufen neben den Spielen mit.
            let runtime = ["228980", "250820", "431960"].contains(&id.as_str()) || title.starts_with("Proton ") || title.starts_with("Steam Linux Runtime");
            let mut parts = Path::new(&folder).components();
            if !runtime && matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None)) {
                // Steam trägt manchmal nur diesen Platzhalter ein.
                let title = if title == format!("appid_{id}") { folder.clone() } else { title };
                games.push(Installed { id: format!("steam:{id}"), title, path: apps.join("common").join(folder) });
            }
        }
    }
    games
}

/// Spiele, die jemand in Steam als "steamfremdes Spiel" hinzugefügt hat
fn steam_shortcuts(root: &Path) -> Vec<Installed> {
    let mut games: Vec<Installed> = vec![];
    for user in fs::read_dir(root.join("userdata")).into_iter().flatten().flatten() {
        let Ok(file) = crate::auto::read_vdf(&user.path().join("config/shortcuts.vdf")) else { continue };
        for shortcut in file["shortcuts"].as_object().into_iter().flat_map(|s| s.values()) {
            // Je nach Alter der Datei heißt der Schlüssel `AppName` oder `appname`.
            let text = |key: &str| shortcut.as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(key))?.1.as_str();
            let (Some(title), Some(exe)) = (text("appname").map(str::trim), text("exe")) else { continue };
            // Vor und hinter dem Pfad stehen Anführungszeichen, dahinter manchmal noch Argumente.
            let exe = exe.strip_prefix('"').and_then(|e| e.split('"').next()).unwrap_or(exe);
            let path = PathBuf::from(exe);
            let tool = path.file_stem().is_none_or(|stem| crate::detect::is_tool(&stem.to_string_lossy()));
            if !title.is_empty() && path.is_absolute() && !tool {
                games.push(Installed { id: crate::detect::exe_id(title), title: title.into(), path });
            }
        }
    }
    // Startet ein Programm mehrere Einträge, ist es ein Emulator und sagt nichts über das Spiel.
    let shared = |g: &Installed| games.iter().any(|other| other.path == g.path && other.id != g.id);
    games.iter().filter(|g| !shared(g)).cloned().collect()
}

fn json(path: PathBuf) -> Value {
    fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or(Value::Null)
}

fn heroic(root: &Path) -> Vec<Installed> {
    let mut games = vec![];
    let mut add = |id: &Value, title: &Value, path: &Value| {
        let (Some(id), Some(path)) = (id.as_str(), path.as_str().filter(|p| Path::new(p).is_absolute())) else { return };
        let path = PathBuf::from(path);
        let title = title.as_str().map(str::to_string).or_else(|| Some(path.file_name()?.to_string_lossy().into_owned()));
        games.push(Installed { id: format!("heroic:{id}"), title: title.unwrap_or_else(|| id.to_string()), path });
    };
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();

    let epic = json(root.join("legendaryConfig/legendary/installed.json"));
    for (id, game) in epic.as_object().into_iter().flatten().filter(|(_, g)| g["is_dlc"] != true) {
        add(&Value::from(id.as_str()), &game["title"], &game["install_path"]);
    }
    for (installed, id_key, path_key, titles) in [
        (json(root.join("gog_store/installed.json"))["installed"].take(), "appName", "install_path", json(root.join("store_cache/gog_library.json"))["games"].take()),
        (json(root.join("nile_config/nile/installed.json")), "id", "path", json(root.join("store_cache/nile_library.json"))["library"].take()),
    ] {
        let titles = list(&titles);
        for game in list(&installed).iter().filter(|g| g["is_dlc"] != true) {
            let title = titles.iter().find(|t| t["app_name"] == game[id_key]).map_or(&Value::Null, |t| &t["title"]);
            add(&game[id_key], title, &game[path_key]);
        }
    }
    for game in list(&json(root.join("sideload_apps/library.json"))["games"]) {
        add(&game["app_name"], &game["title"], &game["install"]["executable"]);
    }
    games
}

fn lutris(data: &Path, config: &Path) -> Vec<Installed> {
    let read = || -> rusqlite::Result<Vec<Installed>> {
        let conn = Connection::open_with_flags(data.join("pga.db"), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut stmt = conn.prepare("SELECT slug, name, coalesce(directory, ''), coalesce(configpath, '') FROM games WHERE installed = 1 AND slug <> ''")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?;
        let mut games = vec![];
        for row in rows {
            let (slug, title, folder, config_name) = row?;
            let exe = [config, data].iter().find_map(|d| lutris_exe(&d.join("games").join(format!("{config_name}.yml")), &folder));
            let path = exe.unwrap_or_else(|| PathBuf::from(folder));
            if path.is_absolute() {
                games.push(Installed { id: format!("lutris:{slug}"), title, path });
            }
        }
        Ok(games)
    };
    read().unwrap_or_default()
}

/// shortcut: liest nur die Zeile `exe:` statt der ganzen YAML-Datei, ein YAML-Parser lohnt sich erst für weitere Felder.
fn lutris_exe(config: &Path, folder: &str) -> Option<PathBuf> {
    let text = fs::read_to_string(config).ok()?;
    let exe = text.lines().find_map(|line| line.trim().strip_prefix("exe:"))?.trim().trim_matches(['"', '\'']);
    // Relative Angaben zählen ab dem Spielordner.
    (!exe.is_empty()).then(|| Path::new(folder).join(exe))
}

fn faugus_roots() -> Vec<PathBuf> {
    if !cfg!(target_os = "linux") {
        return vec![];
    }
    let flatpak = dirs::home_dir().map(|h| h.join(".var/app/io.github.Faugus.faugus-launcher/data"));
    dirs::data_dir().into_iter().chain(flatpak).map(|d| d.join("faugus-launcher")).collect()
}

fn faugus(root: &Path) -> Vec<Installed> {
    let games = json(root.join("games.json"));
    let read = |g: &Value| {
        let (id, title, path) = (g["gameid"].as_str()?, g["title"].as_str()?, PathBuf::from(g["path"].as_str()?));
        path.is_absolute().then(|| Installed { id: format!("faugus:{id}"), title: title.into(), path })
    };
    games.as_array().into_iter().flatten().filter_map(read).collect()
}

/// Den Epic Games Launcher gibt es für Windows und macOS.
fn epic_manifests() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("ProgramData").map(|d| Path::new(&d).join("Epic"))
    } else if cfg!(target_os = "macos") {
        dirs::data_dir().map(|d| d.join("Epic"))
    } else {
        None
    };
    base.map(|b| b.join("EpicGamesLauncher/Data/Manifests"))
}

fn epic(manifests: &Path) -> Vec<Installed> {
    let files = fs::read_dir(manifests).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "item"));
    let read = |path: PathBuf| {
        let item = json(path);
        // Erweiterungen und die Unreal Engine stehen in derselben Liste.
        let categories = item["AppCategories"].as_array().map_or(&[][..], |c| c);
        let is_game = categories.is_empty() || (categories.iter().any(|c| c == "games") && !categories.iter().any(|c| c == "addons"));
        let (id, title, path) = (item["AppName"].as_str()?, item["DisplayName"].as_str()?, PathBuf::from(item["InstallLocation"].as_str()?));
        (is_game && path.is_absolute()).then(|| Installed { id: format!("epic:{id}"), title: title.into(), path })
    };
    files.filter_map(read).collect()
}

/// GOG, Ubisoft und Rockstar tragen ihre Spiele nur unter Windows ein, und zwar in der Registry.
#[cfg(windows)]
fn registry() -> Vec<Installed> {
    use winreg::{enums::KEY_READ, enums::KEY_WOW64_32KEY, enums::KEY_WOW64_64KEY, RegKey, HKLM};
    let children = |path: &str, view: u32| -> Vec<(String, RegKey)> {
        let Ok(parent) = HKLM.open_subkey_with_flags(path, KEY_READ | view) else { return vec![] };
        let names: Vec<String> = parent.enum_keys().flatten().collect();
        names.into_iter().filter_map(|n| parent.open_subkey_with_flags(&n, KEY_READ | view).ok().map(|k| (n, k))).collect()
    };
    let mut games = vec![];
    let mut add = |launcher: &str, id: &str, title: Option<String>, path: Option<String>| {
        let Some(path) = path.map(|p| PathBuf::from(p.trim_matches('"'))).filter(|p| p.is_absolute()) else { return };
        let title = title.or_else(|| Some(path.file_name()?.to_string_lossy().into_owned()));
        games.extend(title.map(|title| Installed { id: format!("{launcher}:{id}"), title, path }));
    };
    for (id, key) in children(r"SOFTWARE\GOG.com\Games", KEY_WOW64_32KEY) {
        add("gog", &id, key.get_value("gameName").ok(), key.get_value("path").ok());
    }
    for (id, key) in children(r"SOFTWARE\Ubisoft\Launcher\Installs", KEY_WOW64_32KEY) {
        add("ubisoft", &id, None, key.get_value("InstallDir").ok());
    }
    for view in [KEY_WOW64_32KEY, KEY_WOW64_64KEY] {
        for (_, key) in children(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", view) {
            let command: String = key.get_value("UninstallString").unwrap_or_default();
            if let Some(id) = rockstar_id(&command) {
                add("rockstar", id, key.get_value("DisplayName").ok(), key.get_value("InstallLocation").ok());
            }
        }
    }
    games
}

#[cfg(not(windows))]
fn registry() -> Vec<Installed> {
    vec![]
}

/// Der Rockstar-Launcher deinstalliert seine Spiele mit `Launcher.exe … -uninstall=gta5`.
#[cfg_attr(not(windows), allow(dead_code))]
fn rockstar_id(uninstall: &str) -> Option<&str> {
    let (program, id) = uninstall.split_once("uninstall=")?;
    let id = id.trim().trim_matches('"');
    (program.contains("Rockstar") && !id.is_empty() && !["launcher", "socialclub"].contains(&id)).then_some(id)
}

/// Infodatei, die GOG in jeden Spielordner legt
pub(crate) fn gog_info(folder: &Path) -> Option<Value> {
    let files = [folder.to_path_buf(), folder.join("Contents/Resources")].into_iter().flat_map(fs::read_dir).flatten().flatten();
    let mut infos: Vec<PathBuf> = files
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("goggame-") && n.ends_with(".info")))
        .collect();
    infos.sort();
    // Erweiterungen haben eigene Dateien, die auf das Hauptspiel zeigen.
    infos.into_iter().map(json).find(|i| i["gameId"].is_string() && (i["rootGameId"].is_null() || i["rootGameId"] == i["gameId"]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;

    fn write(path: PathBuf, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn reads_steam_libraries() {
        let root = test_dir("steam");
        let library = root.to_string_lossy().replace('\\', "\\\\");
        write(root.join("steamapps/libraryfolders.vdf"), &format!("\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{library}\"\n\t}}\n}}"));
        let manifest = |id: &str, name: &str, folder: &str| {
            write(root.join(format!("steamapps/appmanifest_{id}.acf")), &format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"installdir\"\t\t\"{folder}\"\n}}"));
        };
        manifest("10", "Mein Spiel", "My Game");
        manifest("11", "Proton 9.0", "Proton 9.0");
        manifest("12", "Böse", "../..");
        let games = steam(&root);
        assert_eq!(games, [Installed { id: "steam:10".into(), title: "Mein Spiel".into(), path: root.join("steamapps/common/My Game") }]);
    }

    #[test]
    fn reads_games_added_to_steam_by_hand() {
        let root = test_dir("steam-shortcuts");
        let at = |name: &str| root.join(name).to_string_lossy().into_owned();
        let entries = [
            ("AppName", "Max Payne 3", "Exe", format!("\"{}\"", at("MP3/MaxPayne3.exe"))),
            ("appname", "Sleeping Dogs", "exe", format!("\"{}\" -x", at("Hunde/HKShip.exe"))),
            ("AppName", "Browser", "Exe", at("chrome.exe")),
            ("AppName", "Mario", "Exe", at("retroarch.exe")),
            ("AppName", "Zelda", "Exe", at("retroarch.exe")),
            ("AppName", "Relativ", "Exe", "x.exe".into()),
        ];
        let mut file = b"\0shortcuts\0".to_vec();
        for (i, (name_key, name, exe_key, exe)) in entries.iter().enumerate() {
            file.extend(format!("\0{i}\0\x02appid\0abcd\x01{name_key}\0{name}\0\x01{exe_key}\0{exe}\0\0tags\0\x08\x08").bytes());
        }
        file.extend(b"\x08\x08");
        fs::create_dir_all(root.join("userdata/7/config")).unwrap();
        fs::write(root.join("userdata/7/config/shortcuts.vdf"), file).unwrap();
        let game = |id: &str, title: &str, path: &str| Installed { id: id.into(), title: title.into(), path: at(path).into() };
        let games = steam_shortcuts(&root);
        assert_eq!(games, [game("exe:max-payne-3", "Max Payne 3", "MP3/MaxPayne3.exe"), game("exe:sleeping-dogs", "Sleeping Dogs", "Hunde/HKShip.exe")]);
        assert_eq!(owner(&games, &normalize(&at("MP3/MaxPayne3.exe"))).map(|g| g.title.as_str()), Some("Max Payne 3"));
    }

    #[test]
    fn reads_heroic_stores() {
        let root = test_dir("heroic");
        let at = |name: &str| serde_json::to_string(&root.join(name)).unwrap();
        write(root.join("legendaryConfig/legendary/installed.json"), &format!(r#"{{"Fox":{{"title":"Fuchs","install_path":{},"is_dlc":false}},"D":{{"title":"DLC","install_path":"/x","is_dlc":true}}}}"#, at("Fuchs")));
        write(root.join("gog_store/installed.json"), &format!(r#"{{"installed":[{{"appName":"7","install_path":{},"is_dlc":false}}]}}"#, at("Sieben")));
        write(root.join("store_cache/gog_library.json"), r#"{"games":[{"app_name":"7","title":"Die Sieben"}]}"#);
        write(root.join("nile_config/nile/installed.json"), &format!(r#"[{{"id":"n1","path":{}}}]"#, at("Nil")));
        write(root.join("sideload_apps/library.json"), &format!(r#"{{"games":[{{"app_name":"s","title":"Eigenes","install":{{"executable":{}}}}}]}}"#, at("e.exe")));
        let found: Vec<_> = heroic(&root).into_iter().map(|g| (g.id, g.title)).collect();
        let expected = [("heroic:Fox", "Fuchs"), ("heroic:7", "Die Sieben"), ("heroic:n1", "Nil"), ("heroic:s", "Eigenes")];
        assert_eq!(found, expected.map(|(a, b)| (a.to_string(), b.to_string())));
    }

    #[test]
    fn reads_lutris_database() {
        let root = test_dir("lutris");
        let conn = Connection::open(root.join("pga.db")).unwrap();
        conn.execute_batch("CREATE TABLE games (slug TEXT, name TEXT, directory TEXT, configpath TEXT, installed INTEGER)").unwrap();
        let folder = root.join("spiel").to_string_lossy().into_owned();
        conn.execute("INSERT INTO games VALUES ('a', 'A', ?1, 'a-1', 1), ('b', 'B', ?1, NULL, 1), ('c', 'C', ?1, NULL, 0)", [&folder]).unwrap();
        write(root.join("games/a-1.yml"), "game:\n  exe: bin/a.exe\n");
        let found: Vec<_> = lutris(&root, &root.join("fehlt")).into_iter().map(|g| (g.id, g.path)).collect();
        assert_eq!(found, [("lutris:a".into(), root.join("spiel").join("bin/a.exe")), ("lutris:b".into(), root.join("spiel"))]);
    }

    #[test]
    fn processes_match_only_inside_the_game_folder() {
        let game = |id: &str, path: &str| Installed { id: id.into(), title: id.into(), path: path.into() };
        let games = [game("a", "/spiele/lib/fox"), game("b", "/spiele/lib/fox/mod"), game("c", "/spiele/lib/foxy"), game("d", "/spiele")];
        let owner = |path: &str| owner(&games, &normalize(path)).map(|g| g.id.as_str());
        assert_eq!(owner("/spiele/lib/fox/bin/fox.exe"), Some("a"));
        assert_eq!(owner("/spiele/lib/fox/mod/x"), Some("b"));
        assert_eq!(owner("/spiele/lib/foxy2/x"), None);
        assert_eq!(owner("/spiele/anderes"), None);
        if cfg!(target_os = "linux") {
            assert_eq!(owner("Z:\\spiele\\lib\\fox\\fox.exe"), Some("a"));
        }
        assert_eq!(wine_path("C:\\Spiele/x.exe", Some("/p/")).to_lowercase(), "/p/drive_c/spiele/x.exe");
    }

    #[test]
    fn reads_epic_and_faugus() {
        let root = test_dir("epic-faugus");
        let at = |name: &str| serde_json::to_string(&root.join(name)).unwrap();
        let item = |app: &str, category: &str| write(root.join(format!("{app}.item")), &format!(r#"{{"AppName":"{app}","DisplayName":"Titel","InstallLocation":{},"AppCategories":["public","{category}"]}}"#, at(app)));
        item("Fox", "games");
        item("UE_5", "engines");
        assert_eq!(epic(&root).iter().map(|g| g.id.as_str()).collect::<Vec<_>>(), ["epic:Fox"]);
        write(root.join("games.json"), &format!(r#"[{{"gameid":"wolf","title":"Wolf","path":{}}},{{"gameid":"x","title":"X","path":""}}]"#, at("wolf.exe")));
        assert_eq!(faugus(&root), [Installed { id: "faugus:wolf".into(), title: "Wolf".into(), path: root.join("wolf.exe") }]);
    }

    #[test]
    fn reads_rockstar_ids() {
        assert_eq!(rockstar_id(r#""C:\Program Files\Rockstar Games\Launcher\Launcher.exe" -enableFullMode -uninstall=rdr2"#), Some("rdr2"));
        assert_eq!(rockstar_id(r#""C:\Program Files\Rockstar Games\Launcher\uninstall.exe""#), None);
        assert_eq!(rockstar_id("C:\\x.exe -uninstall=foo"), None);
    }

    #[test]
    fn own_process_is_visible() {
        let own = normalize(&std::env::current_exe().unwrap().to_string_lossy());
        assert!(Processes::new().unwrap().paths().contains(&own));
    }
}
