//! Importiert `sets/trophies.json` und `sets/<ordner>/trophies.json` beim Start und nach jeder Änderung.
use crate::trophies::{self, Result};
use notify::{RecursiveMode, Watcher};
use rusqlite::Connection;
use std::{collections::HashSet, fs, path::Path, sync::mpsc, time::Duration};

const FILE: &str = "trophies.json";
pub const MAX_FILE: u64 = 1024 * 1024;
const MAX_FOLDERS: usize = 200;

/// Importiert alle Sets und gibt eine Meldung je fehlerhaftem Set zurück.
pub fn scan(conn: &mut Connection, sets_dir: &Path) -> Vec<String> {
    let mut folders = vec![(sets_dir.to_path_buf(), String::new())];
    for entry in fs::read_dir(sets_dir).into_iter().flatten().flatten() {
        if entry.path().is_dir() {
            folders.push((entry.path(), format!("{}/", entry.file_name().to_string_lossy())));
        }
    }
    folders.sort();
    let mut seen = HashSet::new();
    let mut errors = vec![];
    if folders.len() > MAX_FOLDERS {
        errors.push(tr!("sets/: Nur die ersten {MAX_FOLDERS} Ordner werden gelesen", "sets/: Only the first {MAX_FOLDERS} folders are read"));
        folders.truncate(MAX_FOLDERS);
    }
    for (folder, prefix) in folders {
        let file = folder.join(FILE);
        if !file.is_file() {
            continue;
        }
        let imported = crate::inside(sets_dir, &file)
            .and_then(|file| crate::read_limited(&file, MAX_FILE))
            .and_then(|json| trophies::import_set(conn, &json, Some((&folder, &prefix))));
        match imported {
            Ok(id) if !seen.insert(id.clone()) => errors.push(tr!("sets/{prefix}{FILE}: Die id '{id}' kommt in mehreren Ordnern vor", "sets/{prefix}{FILE}: The id '{id}' appears in several folders")),
            Ok(_) => {}
            Err(e) => errors.push(format!("sets/{prefix}{FILE}: {e}")),
        }
    }
    errors
}

/// Ruft `on_change` nach jeder Änderung im Ordner auf, sobald 500 ms Ruhe ist. Blockiert den Thread.
pub fn watch(sets_dir: &Path, mut on_change: impl FnMut()) -> Result<()> {
    let (sender, receiver) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        // Unter Linux meldet schon das Lesen ein Ereignis; das würde den Import endlos auslösen.
        if event.is_ok_and(|e| !e.kind.is_access()) {
            let _ = sender.send(());
        }
    })?;
    watcher.watch(sets_dir, RecursiveMode::Recursive)?;
    while receiver.recv().is_ok() {
        while receiver.recv_timeout(Duration::from_millis(500)).is_ok() {}
        on_change();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{test_dir, trophies::state};

    const SET: &str = r#"{"id":"spiel","title":"Spiel","banner":"banner.png","trophies":[
        {"slug":"a","tier":"GOLD","title":"A","description":"","icon":"a.png","sound":"a.mp3"},
        {"slug":"p","tier":"PLATINUM","title":"P","description":""}]}"#;

    fn setup(name: &str) -> (std::path::PathBuf, std::path::PathBuf, Connection) {
        let dir = test_dir(name);
        let folder = dir.join("sets/mein spiel");
        fs::create_dir_all(&folder).unwrap();
        for (file, content) in [("banner.png", &b"\x89PNG\r\n\x1a\n"[..]), ("a.png", b"\x89PNG\r\n\x1a\n"), ("a.mp3", b"ID3"), ("falsch.png", b"MZ kein Bild")] {
            fs::write(folder.join(file), content).unwrap();
        }
        let conn = trophies::open(&dir.join("t.db")).unwrap();
        (dir, folder, conn)
    }

    #[test]
    fn imports_and_updates_sets_with_assets() {
        let (dir, folder, mut conn) = setup("sets");
        fs::write(folder.join(FILE), SET).unwrap();
        assert_eq!(scan(&mut conn, &dir.join("sets")), Vec::<String>::new());
        assert_eq!(state(&conn).unwrap().sets[1].trophies[0].icon.as_deref(), Some("mein spiel/a.png"));

        fs::write(folder.join(FILE), SET.replace("\"title\":\"A\"", "\"title\":\"Neu\"")).unwrap();
        assert!(scan(&mut conn, &dir.join("sets")).is_empty());
        assert_eq!(state(&conn).unwrap().sets[1].trophies[0].title, "Neu");
        drop(conn);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rejects_invalid_sets_completely() {
        let (dir, folder, mut conn) = setup("sets-bad");
        fs::write(dir.join("geheim.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        for bad in [
            "kein json".to_string(),
            SET.replace("GOLD", "HOLZ"),
            SET.replace("GOLD", "PLATINUM"),
            SET.replace("\"slug\":\"p\"", "\"slug\":\"a\""),
            SET.replace("\"icon\":\"a.png\"", "\"icon\":\"fehlt.png\""),
            SET.replace("\"icon\":\"a.png\"", "\"icon\":\"../../geheim.png\""),
            SET.replace("\"icon\":\"a.png\"", "\"icon\":\"C:/Windows/a.png\""),
            SET.replace("\"icon\":\"a.png\"", "\"icon\":\"a.mp3\""),
            SET.replace("\"icon\"", "\"ikon\""),
            SET.replace("\"icon\":\"a.png\"", "\"icon\":\"falsch.png\""),
            SET.replace("\"title\":\"A\"", &format!("\"title\":\"{}\"", "x".repeat(201))),
            SET.replace("\"slug\":\"a\"", "\"slug\":\"a\\nb\""),
            SET.replace("\"slug\":\"a\"", "\"slug\":\"a\",\"target\":1000000001"),
            format!("{SET}{}", " ".repeat(MAX_FILE as usize)),
        ] {
            fs::write(folder.join(FILE), &bad).unwrap();
            assert_eq!(scan(&mut conn, &dir.join("sets")).len(), 1, "{bad}");
            assert_eq!(state(&conn).unwrap().sets.len(), 1, "{bad}");
        }
        drop(conn);
        fs::remove_dir_all(dir).unwrap();
    }

    /// Unter Windows brauchen Symlinks Sonderrechte, Ordner-Verknüpfungen (Junctions) nicht.
    fn link_folder(target: &Path, link: &Path) {
        #[cfg(unix)]
        std::os::unix::fs::symlink(target, link).unwrap();
        #[cfg(windows)]
        {
            let native = |path: &Path| path.to_string_lossy().replace('/', "\\"); // cmd hält / für einen Schalter.
            let output = std::process::Command::new("cmd").args(["/C", "mklink", "/J", &native(link), &native(target)]).output().unwrap();
            assert!(output.status.success(), "{output:?}");
        }
    }

    #[test]
    fn links_out_of_the_folder_are_rejected() {
        let (dir, folder, mut conn) = setup("sets-links");
        let outside = dir.join("fremd");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join(FILE), SET.replace("\"banner\":\"banner.png\",", "").replace(",\"icon\":\"a.png\",\"sound\":\"a.mp3\"", "")).unwrap();
        fs::write(outside.join("b.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        // Ein Bild hinter einer Verknüpfung im Set-Ordner und ein ganzer Set-Ordner als Verknüpfung
        link_folder(&outside, &folder.join("link"));
        fs::write(folder.join(FILE), SET.replace("\"icon\":\"a.png\"", "\"icon\":\"link/b.png\"")).unwrap();
        link_folder(&outside, &dir.join("sets/verlinkt"));
        let errors = scan(&mut conn, &dir.join("sets"));
        assert_eq!(errors.iter().filter(|e| e.contains("erlaubten Ordner")).count(), 2, "{errors:?}");
        assert_eq!(state(&conn).unwrap().sets.len(), 1);
    }

    #[test]
    fn watcher_reports_new_files() {
        let (dir, folder, _conn) = setup("sets-watch");
        let sets = dir.join("sets");
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || watch(&sets, || sender.send(()).unwrap()).unwrap());
        std::thread::sleep(Duration::from_millis(300));
        fs::write(folder.join(FILE), SET).unwrap();
        receiver.recv_timeout(Duration::from_secs(10)).unwrap();
    }
}
