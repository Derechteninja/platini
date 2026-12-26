//! Befehle von `platini-cli`. Sie arbeiten direkt auf der Datenbank, die App muss dafür nicht laufen.
use crate::{
    profiles, server, sets,
    trophies::{self, Result},
    watchers, DB_FILE,
};
use rusqlite::TransactionBehavior::Immediate;
use std::{fmt::Write, fs, io::Read, net::TcpStream, path::Path, time::Duration};

const USAGE: [&str; 2] = [
    "Aufruf:
  platini-cli emit <set_id> <event_key> [--amount N] [--dry-run]
  platini-cli webhook <set_id> <event_key> [--amount N] [--dry-run]
  platini-cli unlock <set_id> <trophy_slug>
  platini-cli status [set_id]
  platini-cli reset <set_id> --confirm
  platini-cli import <trophies.json>
  platini-cli backup export <pfad.json>
  platini-cli backup import <pfad.json>
  platini-cli profile list
  platini-cli profile create <name>
  platini-cli profile switch <name>
  platini-cli profile delete <name> --confirm
  platini-cli watcher list
  platini-cli watcher test <watcher> [log-datei]
  platini-cli watcher allow <ordner>

Alle Befehle gelten für das aktive Profil.",
    "Usage:
  platini-cli emit <set_id> <event_key> [--amount N] [--dry-run]
  platini-cli webhook <set_id> <event_key> [--amount N] [--dry-run]
  platini-cli unlock <set_id> <trophy_slug>
  platini-cli status [set_id]
  platini-cli reset <set_id> --confirm
  platini-cli import <trophies.json>
  platini-cli backup export <path.json>
  platini-cli backup import <path.json>
  platini-cli profile list
  platini-cli profile create <name>
  platini-cli profile switch <name>
  platini-cli profile delete <name> --confirm
  platini-cli watcher list
  platini-cli watcher test <watcher> [log-file]
  platini-cli watcher allow <folder>

All commands apply to the active profile.",
];

fn usage() -> &'static str {
    USAGE[usize::from(!crate::german())]
}

pub fn run(args: &[&str], data_dir: &Path) -> Result<String> {
    let open = || trophies::open(&data_dir.join(DB_FILE));
    match args {
        ["emit", rest @ .., "--dry-run"] if !rest.is_empty() => {
            let (set, event, amount) = event_args(rest)?;
            let mut conn = open()?;
            // Ohne Commit verwirft SQLite alles wieder.
            let tx = conn.transaction_with_behavior(Immediate)?;
            Ok(serde_json::to_string(&trophies::emit_in(&tx, set, event, amount)?)?)
        }
        ["webhook", rest @ .., "--dry-run"] => webhook(&open()?, data_dir, rest, true),
        ["webhook", rest @ ..] => webhook(&open()?, data_dir, rest, false),
        ["emit", set, event] => emit(&mut open()?, set, event, "1"),
        ["emit", set, event, "--amount", amount] | ["emit", set, event, amount] => emit(&mut open()?, set, event, amount),
        ["unlock", set, slug] => Ok(serde_json::to_string(&trophies::unlock(&mut open()?, set, slug)?)?),
        ["status"] => status(&open()?, None),
        ["status", set] => status(&open()?, Some(set)),
        ["reset", set, "--confirm"] => {
            trophies::reset_set(&open()?, set)?;
            Ok(tr!("Fortschritt von '{set}' gelöscht", "Progress of '{set}' deleted"))
        }
        ["reset", set] => Err(tr!("Das löscht den gesamten Fortschritt von '{set}'. Zum Ausführen --confirm anhängen.", "This deletes all progress of '{set}'. Add --confirm to do it.").into()),
        ["import", file] => Ok(tr!("Set '{}' importiert", "Set '{}' imported", trophies::import_set(&mut open()?, &read(file, sets::MAX_FILE)?, None)?)),
        ["backup", "export", file] => {
            let json = trophies::export_backup(&open()?)?;
            // create_new überschreibt kein älteres Backup.
            let mut target = fs::File::create_new(file).map_err(|e| format!("{file}: {e}"))?;
            std::io::Write::write_all(&mut target, json.as_bytes())?;
            Ok(tr!("Backup von Profil '{}' gespeichert: {file}", "Backup of profile '{}' saved: {file}", profiles::active(&open()?)?.name))
        }
        ["backup", "import", file] => {
            let mut conn = open()?;
            let (source, count) = trophies::import_backup(&mut conn, &read(file, trophies::MAX_BACKUP)?)?;
            Ok(tr!("{count} Trophäen-Einträge von '{source}' ins Profil '{}' übernommen", "{count} trophy entries from '{source}' added to profile '{}'", profiles::active(&conn)?.name))
        }
        ["profile", "list"] => {
            let line = |p: &profiles::Profile| format!("{} {}", if p.active { "*" } else { " " }, p.name);
            Ok(profiles::list(&open()?)?.iter().map(line).collect::<Vec<_>>().join("\n"))
        }
        ["profile", "create", name] => {
            profiles::create(&mut open()?, name)?;
            Ok(tr!("Profil '{}' angelegt", "Profile '{}' created", name.trim()))
        }
        ["profile", "switch", name] => {
            let mut conn = open()?;
            let id = profiles::find(&conn, name)?.id;
            profiles::switch(&mut conn, id)?;
            Ok(tr!("Aktives Profil: {name}", "Active profile: {name}"))
        }
        ["profile", "delete", name, "--confirm"] => {
            let mut conn = open()?;
            let id = profiles::find(&conn, name)?.id;
            profiles::delete(&mut conn, id)?;
            Ok(tr!("Profil '{name}' gelöscht", "Profile '{name}' deleted"))
        }
        ["profile", "delete", name] => Err(tr!("Das löscht das Profil '{name}' mit seinem gesamten Spielstand. Zum Ausführen --confirm anhängen.", "This deletes the profile '{name}' with all its progress. Add --confirm to do it.").into()),
        ["watcher", "list"] => {
            let (watchers, errors) = watchers::load(&data_dir.join("watchers"));
            let line = |w: &watchers::Watcher| format!("{} ({}): {} -> {}{}", w.id, w.name, w.log, w.set_id, if w.enabled { String::new() } else { tr!(", aus", ", off") });
            Ok(watchers.iter().map(line).chain(errors).collect::<Vec<_>>().join("\n"))
        }
        ["watcher", "test", id, file @ ..] if file.len() < 2 => {
            let conn = open()?;
            let (watchers, errors) = watchers::load(&data_dir.join("watchers"));
            let watcher = watchers.iter().find(|w| w.id == *id).ok_or_else(|| tr!("Kein gültiger Watcher '{id}'\n{}", "No valid watcher '{id}'\n{}", errors.join("\n")))?;
            let text = match file.first() {
                Some(file) => watchers::read_tail(Path::new(file)).map_err(|e| format!("{file}: {e}"))?,
                None => watchers::tail(watcher, data_dir, &trophies::settings(&conn)?.watcher_folders)?,
            };
            let test = watcher.test(&conn, &text)?;
            let mut out = tr!("Probelauf: {} Zeilen, {} Treffer, nichts gespeichert", "Dry run: {} lines, {} matches, nothing saved", test.lines, test.hits.len());
            for hit in &test.hits {
                write!(out, "\n  {} +{}  <- {}", hit.event, hit.amount, hit.line)?;
                if let Some(problem) = &hit.problem {
                    write!(out, "\n    {}: {problem}", tr!("Fehler", "Error"))?;
                }
            }
            Ok(out)
        }
        ["watcher", "allow", folder] => {
            let mut conn = open()?;
            let mut settings = trophies::settings(&conn)?;
            let folder = watchers::check_folder(folder)?;
            if !settings.watcher_folders.contains(&folder) {
                settings.watcher_folders.push(folder.clone());
                trophies::save_settings(&mut conn, &settings)?;
            }
            Ok(tr!("Log-Watcher dürfen jetzt lesen: {folder}", "Log watchers may now read: {folder}"))
        }
        [] | ["help" | "--help" | "-h"] => Ok(usage().into()),
        _ => Err(usage().into()),
    }
}

fn read(file: &str, max: u64) -> Result<String> {
    Ok(crate::read_limited(Path::new(file), max).map_err(|e| format!("{file}: {e}"))?)
}

fn emit(conn: &mut rusqlite::Connection, set: &str, event: &str, amount: &str) -> Result<String> {
    let amount = amount.parse().map_err(|_| tr!("Die Menge '{amount}' ist keine ganze Zahl", "The amount '{amount}' is not a whole number"))?;
    Ok(serde_json::to_string(&trophies::emit_event(conn, set, event, amount)?)?)
}

fn event_args<'a>(args: &[&'a str]) -> Result<(&'a str, &'a str, i64)> {
    let (set, event, amount) = match args {
        [set, event] => (set, event, "1"),
        [set, event, "--amount", amount] => (set, event, *amount),
        _ => return Err(usage().into()),
    };
    Ok((set, event, amount.parse().map_err(|_| tr!("Die Menge '{amount}' ist keine ganze Zahl", "The amount '{amount}' is not a whole number"))?))
}

/// Schickt ein Event über den Webhook an die laufende App, so wie es ein fremdes Skript täte.
fn webhook(conn: &rusqlite::Connection, data_dir: &Path, args: &[&str], dry_run: bool) -> Result<String> {
    let (set_id, event_key, amount) = event_args(args)?;
    let port = trophies::settings(conn)?.port;
    let body = serde_json::json!({ "source": "platini-cli", "dry_run": dry_run, "events": [{ "set_id": set_id, "event_key": event_key, "amount": amount }] }).to_string();
    let mut socket = TcpStream::connect(("127.0.0.1", port)).map_err(|e| tr!("Platini antwortet nicht auf Port {port}, läuft die App? {e}", "Platini does not answer on port {port}, is the app running? {e}"))?;
    socket.set_read_timeout(Some(Duration::from_secs(10)))?;
    std::io::Write::write_all(
        &mut socket,
        format!(
            "POST /api/v1/webhook HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            server::load_token(data_dir)?,
            body.len()
        )
        .as_bytes(),
    )?;
    let mut response = String::new();
    socket.read_to_string(&mut response)?;
    let (head, body) = response.split_once("\r\n\r\n").ok_or_else(|| tr!("Unerwartete Antwort", "Unexpected response"))?;
    if head.split(' ').nth(1) == Some("200") { Ok(body.into()) } else { Err(body.into()) }
}

fn status(conn: &rusqlite::Connection, set_id: Option<&str>) -> Result<String> {
    let state = trophies::state(conn)?;
    let mut out = tr!("{}: Level {}, {} Punkte", "{}: level {}, {} points", state.profile.player_name, state.profile.level, state.profile.points);
    for set in state.sets.iter().filter(|s| set_id.is_none_or(|id| id == s.id())) {
        write!(out, "\n{} ({}): ", set.title(), set.id())?;
        out += &tr!("{} von {} Trophäen", "{} of {} trophies", set.earned(), set.trophies.len());
        if set_id.is_some() {
            for t in &set.trophies {
                let mark = if t.unlocked_at.is_some() { "x" } else { " " };
                write!(out, "\n  [{mark}] {:<8} {:<20} {}", t.tier, t.slug, t.title)?;
                if t.unlock_type == "PROGRESS" {
                    write!(out, " ({}/{})", t.current_progress, t.target_value)?;
                }
            }
        }
    }
    match set_id {
        Some(id) if !state.sets.iter().any(|s| s.id() == id) => Err(tr!("Unbekanntes Set '{id}'", "Unknown set '{id}'").into()),
        _ => Ok(out),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;

    #[test]
    fn emit_unlock_status_and_reset() {
        let dir = test_dir("cli");
        assert_eq!(run(&["emit", "demo", "defeat_100", "--amount", "40"], &dir).unwrap(), "[]");
        assert!(run(&["status", "demo"], &dir).unwrap().contains("(40/100)"));
        assert!(run(&["unlock", "demo", "defeat_100"], &dir).unwrap().contains("defeat_100"));
        assert!(run(&["status"], &dir).unwrap().contains("1 von 15"));
        assert!(!run(&["status", "demo"], &dir).unwrap().contains("Hinter der Wand"));

        assert!(run(&["reset", "demo"], &dir).is_err());
        assert!(run(&["status"], &dir).unwrap().contains("1 von 15"));
        run(&["reset", "demo", "--confirm"], &dir).unwrap();
        assert!(run(&["status"], &dir).unwrap().contains("0 von 15"));

        for bad in [&["unlock", "demo", "platinum"][..], &["emit", "demo", "photo", "--amount", "x"], &["reset", "nix", "--confirm"], &["status", "nix"], &["quatsch"]] {
            assert!(run(bad, &dir).is_err(), "{bad:?}");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn profiles_and_dry_runs() {
        let dir = test_dir("cli-profile");
        assert!(run(&["emit", "demo", "photo", "--dry-run"], &dir).unwrap().contains("photo"));
        assert!(run(&["status"], &dir).unwrap().contains("0 von 15"));
        run(&["unlock", "demo", "photo"], &dir).unwrap();
        run(&["profile", "create", "Testlauf"], &dir).unwrap();
        run(&["profile", "switch", "Testlauf"], &dir).unwrap();
        assert!(run(&["status"], &dir).unwrap().starts_with("Testlauf: Level 1, 0 Punkte"));
        assert_eq!(run(&["profile", "list"], &dir).unwrap(), "  Spieler\n* Testlauf");
        assert!(run(&["profile", "delete", "Spieler"], &dir).is_err());
        run(&["profile", "delete", "Spieler", "--confirm"], &dir).unwrap();
        assert_eq!(run(&["profile", "list"], &dir).unwrap(), "* Testlauf");
    }

    #[test]
    fn watcher_test_reads_log_without_saving() {
        let dir = test_dir("cli-watcher");
        fs::create_dir_all(dir.join("watchers")).unwrap();
        fs::create_dir_all(dir.join("logs")).unwrap();
        fs::write(dir.join("logs/a.log"), "Foto gemacht\n").unwrap();
        fs::write(dir.join("watchers/emu.json"), r#"{"name":"Emu","set_id":"demo","log":"a.log","rules":[{"pattern":"^Foto","event":"photo"}]}"#).unwrap();
        assert!(run(&["watcher", "list"], &dir).unwrap().contains("emu (Emu)"));
        assert!(run(&["watcher", "test", "emu"], &dir).unwrap().contains("photo +1"));
        assert!(run(&["watcher", "test", "fehlt"], &dir).is_err());
        assert!(run(&["status"], &dir).unwrap().contains("0 von 15"));
    }

    #[test]
    fn backup_round_trip_does_not_overwrite_files() {
        let dir = test_dir("backup");
        let file = dir.join("b.json");
        let file = file.to_str().unwrap();
        run(&["unlock", "demo", "photo"], &dir).unwrap();
        run(&["backup", "export", file], &dir).unwrap();
        assert!(run(&["backup", "export", file], &dir).is_err());
        run(&["reset", "demo", "--confirm"], &dir).unwrap();
        run(&["backup", "import", file], &dir).unwrap();
        assert!(run(&["status"], &dir).unwrap().contains("1 von 15"));
        fs::remove_dir_all(dir).unwrap();
    }
}
