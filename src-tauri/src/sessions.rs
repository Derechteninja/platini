//! Spielsitzungen je Profil. Kurze Unterbrechungen beenden eine Sitzung nicht, die Lücke zählt aber auch nicht als Spielzeit.
use crate::{
    launchers::Installed,
    profiles,
    trophies::{self, Result},
};
use rusqlite::{params, Connection, TransactionBehavior::Immediate};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// So lange muss ein Spiel laufen, bis die Sitzung zählt. Filtert Startfenster und sofortige Abstürze.
const MIN_SECONDS: i64 = 10;
/// Startet das Spiel innerhalb dieser Zeit neu, läuft die alte Sitzung weiter.
const GRACE_SECONDS: i64 = 60;
/// Größere Abstände zwischen zwei Abfragen heißen Ruhezustand, nicht Spielzeit.
const MAX_STEP: i64 = 15;
const FLUSH_SECONDS: i64 = 60;

#[derive(Serialize, Clone, Debug)]
pub struct Game {
    pub id: String,
    pub title: String,
    pub set_id: Option<String>,
    pub ignored: bool,
    pub running: bool,
    pub seconds: i64,
    pub last_played: i64,
}

struct Live {
    game: Installed,
    profile_id: i64,
    /// Bleibt leer, bis die Sitzung lang genug ist.
    session_id: Option<i64>,
    started_at: i64,
    last_seen: i64,
    seconds: i64,
    saved_seconds: i64,
}

/// Zählt die laufenden Spiele mit. Es darf nur einen geben, sonst zählt die Zeit doppelt.
pub struct Tracker {
    live: Vec<Live>,
}

impl Tracker {
    /// Nimmt Sitzungen wieder auf, die beim letzten Beenden von Platini noch liefen.
    pub fn load(conn: &Connection) -> Result<Tracker> {
        let mut stmt = conn.prepare(
            "SELECT s.id, s.profile_id, s.game_id, g.title, s.started_at, s.last_seen, s.seconds
             FROM sessions s JOIN games g ON g.id = s.game_id WHERE s.ended_at IS NULL",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Live {
                game: Installed { id: r.get(2)?, title: r.get(3)?, path: Default::default() },
                profile_id: r.get(1)?,
                session_id: Some(r.get(0)?),
                started_at: r.get(4)?,
                last_seen: r.get(5)?,
                seconds: r.get(6)?,
                saved_seconds: r.get(6)?,
            })
        })?;
        Ok(Tracker { live: rows.collect::<rusqlite::Result<_>>()? })
    }

    /// Alle paar Sekunden mit den gerade laufenden Spielen aufrufen. Gibt Ereignisse für Overlay und Stream zurück.
    pub fn tick(&mut self, conn: &mut Connection, now: i64, running: &[Installed]) -> Result<Vec<Value>> {
        let profile_id = profiles::active(conn)?.id;
        let mut stmt = conn.prepare("SELECT id FROM games WHERE ignored")?;
        let ignored: Vec<String> = stmt.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        drop(stmt);
        let running: Vec<&Installed> = running.iter().filter(|g| !ignored.contains(&g.id)).collect();
        let mut events = vec![];
        let mut open = vec![];
        for mut live in self.live.drain(..) {
            let is_running = running.iter().any(|g| g.id == live.game.id);
            let gap = now - live.last_seen;
            // Nach einem Profilwechsel beginnt für das neue Profil eine eigene Sitzung.
            let ended = live.profile_id != profile_id || gap > GRACE_SECONDS;
            if is_running && !ended {
                live.seconds += if (0..=MAX_STEP).contains(&gap) { gap } else { 0 };
                live.last_seen = now;
            }
            if ended {
                if let Some(id) = live.session_id {
                    // Wurde das Profil inzwischen gelöscht, ist auch die Zeile weg und nichts zu melden.
                    let changed = conn.execute(
                        "UPDATE sessions SET last_seen = ?2, ended_at = ?2, seconds = ?3 WHERE id = ?1",
                        params![id, live.last_seen, live.seconds],
                    );
                    match changed {
                        Ok(0) => {}
                        Ok(_) => events.push(event("session_stop", &live)),
                        Err(e) => {
                            eprintln!("{}", tr!("Sitzung nicht gespeichert, nächster Versuch folgt: {e}", "Session not saved, trying again: {e}"));
                            open.push(live);
                        }
                    }
                }
            } else {
                open.push(live);
            }
        }
        self.live = open;
        for game in &running {
            if !self.live.iter().any(|l| l.game.id == game.id) {
                self.live.push(Live { game: (*game).clone(), profile_id, session_id: None, started_at: now, last_seen: now, seconds: 0, saved_seconds: 0 });
            }
        }
        for live in &mut self.live {
            if live.session_id.is_none() && live.seconds >= MIN_SECONDS {
                live.session_id = Some(start(conn, live)?);
                live.saved_seconds = live.seconds;
                events.push(event("session_start", live));
            }
            if let Some(id) = live.session_id.filter(|_| live.seconds - live.saved_seconds >= FLUSH_SECONDS) {
                conn.execute("UPDATE sessions SET last_seen = ?2, seconds = ?3 WHERE id = ?1", params![id, live.last_seen, live.seconds])?;
                live.saved_seconds = live.seconds;
            }
        }
        Ok(events)
    }

    /// Sichert den Stand beim Beenden von Platini. Läuft das Spiel beim nächsten Start noch, geht die Sitzung weiter.
    pub fn flush(&self, conn: &Connection) -> Result<()> {
        for live in &self.live {
            conn.execute("UPDATE sessions SET last_seen = ?2, seconds = ?3 WHERE id = ?1", params![live.session_id, live.last_seen, live.seconds])?;
        }
        Ok(())
    }
}

fn start(conn: &mut Connection, live: &Live) -> Result<i64> {
    let tx = conn.transaction_with_behavior(Immediate)?;
    // Beim ersten Mal gehört ein Spiel zum Set mit demselben Titel, danach entscheidet der Nutzer.
    // Automatische Sets tragen die ID ihres Spiels und zählen nur für dieses.
    tx.execute(
        "INSERT INTO games (id, title, set_id) VALUES (?1, ?2, (SELECT id FROM trophy_sets WHERE title = ?2 COLLATE NOCASE AND id NOT IN (SELECT id FROM games) LIMIT 1))
         ON CONFLICT (id) DO UPDATE SET title = excluded.title",
        params![live.game.id, live.game.title],
    )?;
    tx.execute(
        "INSERT INTO sessions (profile_id, game_id, started_at, last_seen, seconds) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![live.profile_id, live.game.id, live.started_at, live.last_seen, live.seconds],
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    Ok(id)
}

fn event(kind: &str, live: &Live) -> Value {
    json!({ "type": kind, "profile_id": live.profile_id, "game_id": live.game.id, "title": live.game.title, "started_at": live.started_at, "seconds": live.seconds })
}

/// Vom aktiven Profil gespielte Spiele, zuletzt gespielte zuerst
pub fn games(conn: &Connection) -> Result<Vec<Game>> {
    let mut stmt = conn.prepare(
        "SELECT g.id, g.title, g.set_id, g.ignored, max(s.ended_at IS NULL), sum(s.seconds), max(s.last_seen) AS last_played
         FROM games g JOIN sessions s ON s.game_id = g.id WHERE s.profile_id = ?1 GROUP BY g.id ORDER BY last_played DESC",
    )?;
    let rows = stmt.query_map([profiles::active(conn)?.id], |r| {
        Ok(Game { id: r.get(0)?, title: r.get(1)?, set_id: r.get(2)?, ignored: r.get(3)?, running: r.get(4)?, seconds: r.get(5)?, last_played: r.get(6)? })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Ordnet ein Spiel einem Set zu. `ignored` beendet die Erfassung, bisherige Zeit bleibt stehen.
pub fn link(conn: &Connection, game_id: &str, set_id: Option<&str>, ignored: bool) -> Result<()> {
    if conn.execute("UPDATE games SET set_id = ?2, ignored = ?3 WHERE id = ?1", params![game_id, set_id, ignored])? == 0 {
        return Err(tr!("Unbekanntes Spiel '{game_id}'", "Unknown game '{game_id}'").into());
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupSession {
    game_id: String,
    title: String,
    set_id: Option<String>,
    started_at: i64,
    ended_at: i64,
    seconds: i64,
}

pub fn export(conn: &Connection, profile_id: i64) -> Result<Vec<BackupSession>> {
    let mut stmt = conn.prepare(
        "SELECT g.id, g.title, g.set_id, s.started_at, s.last_seen, s.seconds
         FROM sessions s JOIN games g ON g.id = s.game_id WHERE s.profile_id = ?1 ORDER BY s.id",
    )?;
    let rows = stmt.query_map([profile_id], |r| {
        Ok(BackupSession { game_id: r.get(0)?, title: r.get(1)?, set_id: r.get(2)?, started_at: r.get(3)?, ended_at: r.get(4)?, seconds: r.get(5)? })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Schon vorhandene Sitzungen bleiben, wie sie sind.
pub fn import(conn: &Connection, profile_id: i64, sessions: &[BackupSession]) -> Result<()> {
    for s in sessions {
        let length = s.ended_at.saturating_sub(s.started_at).min(trophies::MAX_SECONDS);
        if s.game_id.is_empty() || s.game_id.len() > 512 || s.title.len() > 1024 || s.started_at < 0 || !(0..=length).contains(&s.seconds) {
            return Err(tr!("Die Sitzung von '{}' im Backup ist ungültig, nichts übernommen", "The session of '{}' in the backup is invalid, nothing was imported", s.title).into());
        }
        conn.execute("INSERT OR IGNORE INTO games (id, title, set_id) VALUES (?1, ?2, ?3)", params![s.game_id, s.title, s.set_id])?;
        conn.execute(
            "INSERT INTO sessions (profile_id, game_id, started_at, last_seen, ended_at, seconds) VALUES (?1, ?2, ?3, ?4, ?4, ?5)
             ON CONFLICT (profile_id, game_id, started_at) DO NOTHING",
            params![profile_id, s.game_id, s.started_at, s.ended_at, s.seconds],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;

    fn game() -> Installed {
        Installed { id: "steam:1".into(), title: "sternenreise (demo)".into(), path: "/x".into() }
    }

    /// Fragt alle 5 Sekunden ab, wie die App. Gibt die Ereignistypen zurück.
    fn play(tracker: &mut Tracker, conn: &mut Connection, from: i64, to: i64, running: &[Installed]) -> Vec<String> {
        let ticks = (from..=to).step_by(5);
        ticks.flat_map(|now| tracker.tick(conn, now, running).unwrap()).map(|e| e["type"].as_str().unwrap().to_string()).collect()
    }

    fn setup(name: &str) -> (Connection, Tracker) {
        let conn = trophies::open(&test_dir(name).join("t.db")).unwrap();
        let tracker = Tracker::load(&conn).unwrap();
        (conn, tracker)
    }

    fn rows(conn: &Connection) -> Vec<(i64, i64)> {
        export(conn, 1).unwrap().iter().map(|s| (s.started_at, s.seconds)).collect()
    }

    #[test]
    fn a_quick_restart_continues_the_session() {
        let (mut conn, mut t) = setup("s-debounce");
        assert_eq!(play(&mut t, &mut conn, 0, 100, &[game()]), ["session_start"]);
        assert!(play(&mut t, &mut conn, 105, 130, &[]).is_empty());
        assert!(play(&mut t, &mut conn, 135, 235, &[game()]).is_empty());
        assert_eq!(play(&mut t, &mut conn, 240, 400, &[]), ["session_stop"]);
        assert_eq!(rows(&conn), [(0, 200)], "eine Sitzung, die Lücke zählt nicht mit");
        // Nach der Frist beginnt eine neue Sitzung.
        assert_eq!(play(&mut t, &mut conn, 500, 520, &[game()]), ["session_start"]);
        assert_eq!(rows(&conn).len(), 2);
        // Gleicher Titel, also gehört die Zeit zum Demo-Set.
        assert_eq!(trophies::state(&conn).unwrap().sets[0].playtime_seconds, 210);
    }

    #[test]
    fn crashes_at_start_and_sleep_do_not_count() {
        let (mut conn, mut t) = setup("s-short");
        assert!(play(&mut t, &mut conn, 0, 5, &[game()]).is_empty());
        assert!(play(&mut t, &mut conn, 10, 100, &[]).is_empty());
        assert!(rows(&conn).is_empty());
        play(&mut t, &mut conn, 200, 230, &[game()]);
        // 40 Sekunden ohne Abfrage: Rechner war im Ruhezustand.
        play(&mut t, &mut conn, 270, 280, &[game()]);
        play(&mut t, &mut conn, 285, 400, &[]);
        assert_eq!(rows(&conn), [(200, 40)]);
    }

    #[test]
    fn restarting_platini_does_not_split_or_double_a_session() {
        let (mut conn, mut t) = setup("s-resume");
        play(&mut t, &mut conn, 0, 50, &[game()]);
        t.flush(&conn).unwrap();
        let mut t = Tracker::load(&conn).unwrap();
        assert!(play(&mut t, &mut conn, 60, 100, &[game()]).is_empty());
        t.flush(&conn).unwrap();
        assert_eq!(rows(&conn), [(0, 100)]);
        // Platini war lange aus: Die alte Sitzung endet dort, wo sie zuletzt gesehen wurde.
        let mut t = Tracker::load(&conn).unwrap();
        assert_eq!(play(&mut t, &mut conn, 9000, 9010, &[game()]), ["session_stop", "session_start"]);
        assert_eq!(rows(&conn), [(0, 100), (9000, 10)]);
    }

    #[test]
    fn playtime_belongs_to_the_profile_that_played() {
        let (mut conn, mut t) = setup("s-profile");
        play(&mut t, &mut conn, 0, 50, &[game()]);
        let other = profiles::create(&mut conn, "Zwei").unwrap();
        profiles::switch(&mut conn, other).unwrap();
        assert_eq!(play(&mut t, &mut conn, 55, 85, &[game()]), ["session_stop", "session_start"]);
        t.flush(&conn).unwrap();
        assert_eq!(games(&conn).unwrap()[0].seconds, 30);
        profiles::switch(&mut conn, 1).unwrap();
        assert_eq!(games(&conn).unwrap()[0].seconds, 50);
    }

    #[test]
    fn ignored_games_are_not_recorded() {
        let (mut conn, mut t) = setup("s-ignored");
        play(&mut t, &mut conn, 0, 20, &[game()]);
        play(&mut t, &mut conn, 25, 100, &[]);
        link(&conn, "steam:1", None, true).unwrap();
        assert!(play(&mut t, &mut conn, 200, 300, &[game()]).is_empty());
        assert_eq!(rows(&conn).len(), 1);
    }

    #[test]
    fn backup_restores_sessions_once() {
        let (mut conn, mut t) = setup("s-backup");
        play(&mut t, &mut conn, 0, 100, &[game()]);
        t.flush(&conn).unwrap();
        let backup = trophies::export_backup(&conn).unwrap();
        let (mut new, _) = setup("s-backup-new");
        trophies::import_backup(&mut new, &backup).unwrap();
        trophies::import_backup(&mut new, &backup).unwrap();
        assert_eq!(rows(&new), [(0, 100)]);
        assert_eq!(trophies::state(&new).unwrap().sets[0].playtime_seconds, 100);
    }
}
