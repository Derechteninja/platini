//! Erfundener Spielstand und Ereignisse für `platini --showcase`. Alles liegt in einem eigenen Ordner, nie im Spielstand des Nutzers.
use crate::{
    cli, profiles,
    sessions::{self, Tracker},
    trophies::{self, Earned, Result, Settings},
    DB_FILE,
};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    net::TcpListener,
    path::{Path, PathBuf},
};

const SET: &str = "nebelwald";
const DAY: i64 = 86_400;

/// Leert den Ordner vom letzten Mal und legt den Spielstand neu an.
pub fn prepare() -> Result<PathBuf> {
    let dir = dirs::cache_dir().ok_or_else(|| tr!("Kein Ordner für Zwischendateien gefunden", "No cache folder found"))?.join("platini-showcase");
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| tr!("Läuft der Showcase schon? {}: {e}", "Is the showcase already running? {}: {e}", dir.display()))?;
    }
    fs::create_dir_all(&dir)?;
    seed(&dir)?;
    Ok(dir)
}

fn trophy(slug: &str, tier: &str, title: &str, target: i64) -> Value {
    json!({ "slug": slug, "tier": tier, "title": title, "description": "Earned in Mistwood.", "target": target })
}

fn seed(dir: &Path) -> Result<()> {
    for folder in ["watchers", "logs"] {
        fs::create_dir_all(dir.join(folder))?;
    }
    let mut conn = trophies::open(&dir.join(DB_FILE))?;
    // Eigener Port, falls Platini nebenher läuft. Dessen Tastenkürzel bleiben ebenfalls frei.
    let port = TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port();
    let settings = Settings { port, hotkey_main: String::new(), hotkey_hud: String::new(), launcher_tracking: false, ..Settings::default() };
    trophies::save_settings(&mut conn, &settings)?;

    let mut trophies = vec![
        json!({ "slug": "platinum", "tier": "PLATINUM", "title": "Lord of the Forest", "description": "Earn all base trophies." }),
        trophy("last_light", "GOLD", "The Last Light", 1),
        trophy("castle_gate", "GOLD", "Keeper of the Glade", 1),
        trophy("fog_path", "SILVER", "Through the Mist", 1),
        trophy("fireflies", "BRONZE", "Fireflies", 50),
        json!({ "slug": "winter", "tier": "SILVER", "title": "Winter Summit", "description": "Climb every summit.", "target": 12, "dlc": true }),
    ];
    let earned = [
        ("bridge", "SILVER", "The Old Bridge"),
        ("wolf", "SILVER", "Friend of Wolves"),
        ("camp", "BRONZE", "First Camp"),
        ("map", "BRONZE", "Mapmaker"),
        ("fish", "BRONZE", "Angler's Luck"),
        ("night", "BRONZE", "Night Watch"),
    ];
    trophies.extend(earned.iter().map(|(slug, tier, title)| trophy(slug, tier, title, 1)));
    trophies::import_set(&mut conn, &json!({ "id": SET, "title": "Mistwood", "trophies": trophies }).to_string(), None)?;

    let (now, first) = (trophies::now(), profiles::active(&conn)?.id);
    profiles::rename(&mut conn, first, "Luna")?;
    // Zum Set muss ein Spiel gehören, sonst zeigt Lunas Übersicht die Demo.
    play(&conn, first, now, &[("steam:showcase-1", "Mistwood", 5, 1)])?;
    trophies::sync(&mut conn, SET, &[done("camp", now - 2 * DAY), done("map", now - DAY)], now)?;

    let nova = profiles::create(&mut conn, "Nova")?;
    profiles::switch(&mut conn, nova)?;
    let mut stand: Vec<Earned> = earned.iter().enumerate().map(|(i, (slug, ..))| done(slug, now - (3 + 2 * i as i64) * DAY)).collect();
    stand.push(Earned { slug: "fireflies".into(), progress: 42, unlocked_at: None });
    stand.push(Earned { slug: "winter".into(), progress: 7, unlocked_at: None });
    trophies::sync(&mut conn, SET, &stand, now)?;
    play(
        &conn,
        nova,
        now,
        &[
            ("steam:showcase-1", "Mistwood", 41, 1),
            ("epic:showcase-2", "Neon Drift", 8, 2),
            ("heroic:showcase-3", "Crystal Cave", 23, 4),
            ("lutris:showcase-4", "Star Voyage", 67, 9),
        ],
    )?;
    collect(&mut conn, now)?;
    let pins: Vec<i64> = trophies::state(&conn)?.sets.iter().flat_map(|s| &s.trophies).filter(|t| ["fireflies", "winter"].contains(&t.slug.as_str())).map(|t| t.id).collect();
    for id in pins {
        trophies::set_pinned(&mut conn, id, true)?;
    }
    profiles::switch(&mut conn, first)?;

    let watcher = json!({ "name": "Mistwood", "set_id": SET, "log": "nebelwald.log", "rules": [{ "pattern": "^ERFOLG (\\w+)$", "event": "$1" }] });
    fs::write(dir.join("watchers/nebelwald.json"), watcher.to_string())?;
    fs::write(dir.join("logs/nebelwald.log"), "Spiel gestartet\n")?;
    Ok(())
}

fn done(slug: &str, at: i64) -> Earned {
    Earned { slug: slug.into(), progress: 1, unlocked_at: Some(at) }
}

/// Spiele als (ID, Titel, Stunden, vor so vielen Tagen)
fn play(conn: &Connection, profile_id: i64, now: i64, games: &[(&str, &str, i64, i64)]) -> Result<()> {
    let list: Vec<Value> = games
        .iter()
        .map(|(id, title, hours, days)| {
            let (end, seconds) = (now - days * DAY, hours * 3600 + 720);
            json!({ "game_id": id, "title": title, "set_id": (*title == "Mistwood").then_some(SET), "started_at": end - seconds, "ended_at": end, "seconds": seconds })
        })
        .collect();
    sessions::import(conn, profile_id, &serde_json::from_value::<Vec<sessions::BackupSession>>(json!(list))?)
}

/// Eine Sammlung fertiger Spiele, damit das aktive Profil ein hohes Level hat
fn collect(conn: &mut Connection, now: i64) -> Result<()> {
    let tiers = ["PLATINUM"].into_iter().chain(["GOLD"; 6]).chain(["SILVER"; 12]).chain(["BRONZE"; 30]);
    let list: Vec<Value> = tiers.enumerate().map(|(i, tier)| json!({ "slug": format!("t{i}"), "tier": tier, "title": format!("Trophy {i}"), "description": "" })).collect();
    let stand: Vec<Earned> = (1..list.len()).map(|i| done(&format!("t{i}"), now - 30 * DAY)).collect();
    for n in 1..=42 {
        let id = format!("sammlung-{n:02}");
        trophies::import_set(conn, &json!({ "id": id, "title": format!("Collection {n:02}"), "trophies": list }).to_string(), None)?;
        trophies::sync(conn, &id, &stand, now)?;
    }
    Ok(())
}

/// Löst ein Ereignis aus `src/showcase/ablauf.json` aus, auf demselben Weg wie ein echtes Spiel. Gibt Meldungen fürs Overlay zurück.
pub fn beat(action: &str, dir: &Path) -> Result<Vec<Value>> {
    let run = |args: &[&str]| cli::run(args, dir).map(|_| vec![]);
    match action {
        "profil" => run(&["profile", "switch", "Nova"]),
        // Läuft mit Token über die Schnittstelle auf 127.0.0.1.
        "webhook" => run(&["webhook", SET, "fireflies", "--amount", "2"]),
        "platin" => run(&["webhook", SET, "last_light"]),
        "cli" => run(&["unlock", SET, "castle_gate"]),
        // Den Rest erledigt der Log-Watcher der App.
        "log" => {
            fs::File::options().append(true).open(dir.join("logs/nebelwald.log"))?.write_all(b"ERFOLG fog_path\n")?;
            Ok(vec![])
        }
        "spiel" => {
            let mut conn = trophies::open(&dir.join(DB_FILE))?;
            let game = crate::launchers::Installed { id: "steam:showcase-1".into(), title: "Mistwood".into(), path: PathBuf::new() };
            let (mut tracker, now) = (Tracker::load(&conn)?, trophies::now());
            // Zwei Abfragen im Abstand von zwölf Sekunden, erst dann zählt eine Sitzung.
            tracker.tick(&mut conn, now - 12, std::slice::from_ref(&game))?;
            tracker.tick(&mut conn, now, &[game])
        }
        _ => Err(tr!("Unbekanntes Showcase-Ereignis '{action}'", "Unknown showcase event '{action}'").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{server, test_dir, watchers};
    use std::{collections::HashSet, sync::Arc};

    /// Spielt den ganzen Ablauf mit echtem Server durch, nur ohne Fenster.
    #[test]
    fn showcase_ends_with_platinum() {
        let dir = test_dir("showcase");
        seed(&dir).unwrap();
        let mut conn = trophies::open(&dir.join(DB_FILE)).unwrap();
        let state = trophies::state(&conn).unwrap();
        assert_eq!((state.profile.player_name.as_str(), state.profile.level < 10), ("Luna", true));
        assert!(trophies::take_unlocks(&mut conn).unwrap().is_empty(), "Popup vor dem ersten Ereignis");

        let port = trophies::settings(&conn).unwrap().port;
        let listener = server::bind(port).unwrap();
        assert!(listener.local_addr().unwrap().ip().is_loopback());
        let api = server::Api::new(trophies::open(&dir.join(DB_FILE)).unwrap(), server::load_token(&dir).unwrap(), tokio::sync::broadcast::channel(8).0);
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.spawn(async move { axum::serve(tokio::net::TcpListener::from_std(listener).unwrap(), server::router(Arc::new(api))).await });

        let plan: Value = serde_json::from_str(include_str!("../../src/showcase/ablauf.json")).unwrap();
        let (watcher, errors) = watchers::load(&dir.join("watchers"));
        assert!(errors.is_empty(), "{errors:?}");
        let poll = |conn: &mut Connection| assert_eq!(watchers::poll(conn, &watcher[0], &dir, &[]).unwrap(), None);
        poll(&mut conn); // Merkt sich das Ende der Datei, wie die App beim Start.

        let (mut tiers, mut sessions, mut last) = (HashSet::new(), 0, 0.0);
        for step in plan["beats"].as_array().unwrap() {
            let (at, action) = (step["at"].as_f64().unwrap(), step["action"].as_str().unwrap());
            assert!(at >= last && at < plan["seconds"].as_f64().unwrap(), "{action} liegt falsch");
            last = at;
            sessions += beat(action, &dir).unwrap_or_else(|e| panic!("{action}: {e}")).len();
            poll(&mut conn);
            tiers.extend(trophies::take_unlocks(&mut conn).unwrap().into_iter().map(|t| t.tier));
            // Jedes Popup braucht seine Freischaltung, bevor es an der Reihe ist.
            if action == "webhook" {
                assert!(trophies::state(&conn).unwrap().profile.level > 300);
            }
        }
        for popup in plan["popups"].as_array().unwrap() {
            assert!(tiers.contains(popup["tier"].as_str().unwrap()), "{popup}");
        }
        assert_eq!(sessions, 1);
        let state = trophies::state(&conn).unwrap();
        let set = state.sets.iter().find(|s| s.id() == SET).unwrap();
        assert_eq!(set.trophies.iter().find(|t| t.slug == "fireflies").unwrap().current_progress, 50);
        assert!(state.games[0].running && state.games.len() == 4);
        assert!(beat("quatsch", &dir).is_err());
    }
}
