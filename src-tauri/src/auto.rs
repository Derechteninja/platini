//! Gibt jedem gespielten Spiel ein Trophäen-Set und schaltet daraus frei, was im Spiel geschafft wurde.
//! Echte Erfolge liest Platini dort, wo Steam und Comet (GOG) sie auf diesem Rechner ablegen. Sonst zählen Meilensteine der Spielzeit.
//! Gibt es das Spiel auch auf der PlayStation, gelten deren Trophäen: ihre Stufen, ihr Platin und nur ihr Grundspiel als Bedingung dafür.
use crate::{
    launchers::{gog_info, Installed},
    profiles,
    psn,
    trophies::{self, Earned, Result},
};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior::Immediate};
use serde_json::{json, Map, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

const MAX_FILE: u64 = 32 * 1024 * 1024;
/// So lange nach dem Spielen achtet Platini noch auf nachgereichte Erfolge.
const WATCH_SECONDS: i64 = 86_400;

/// Ein Erfolg, wie ihn das Spiel beschreibt
struct Achievement {
    slug: String,
    title: String,
    /// Englischer Titel, unter dem die PlayStation-Liste die Trophäe führt
    english: String,
    description: String,
    hidden: bool,
    target: i64,
    /// Anteil der Spieler in Prozent, die ihn haben
    rarity: Option<f64>,
    source: Source,
}

enum Source {
    /// Gruppe und Bit in der Steam-Datei, dazu der Zähler für den Fortschritt
    Steam { group: String, bit: String, stat: Option<Stat> },
    /// Freischaltzeit aus der GOG-Datenbank
    Gog(Option<i64>),
}

#[derive(Clone)]
struct Stat {
    id: String,
    is_float: bool,
}

struct Played {
    id: String,
    title: String,
    set_id: Option<String>,
    started_at: i64,
}

/// Gelesene Steam-Dateien mit ihrer Änderungszeit
type Schemas = HashMap<PathBuf, (SystemTime, Vec<Achievement>)>;

#[derive(Default)]
pub struct Auto {
    schemas: Schemas,
    /// Zuletzt eingetragener Stand je Profil und Spiel
    done: HashMap<(i64, String), Vec<Earned>>,
    /// Spiele, deren Set seit dem Start von Platini schon geschrieben wurde, mit der Zahl der Erfolge
    written: HashMap<String, usize>,
}

impl Auto {
    /// Alle paar Sekunden aufrufen. Gibt je Spiel, das sich nicht lesen ließ, eine Meldung zurück.
    pub fn tick(&mut self, conn: &mut Connection, now: i64, running: &[Installed], steam_roots: &[PathBuf]) -> Result<Vec<String>> {
        let profile = profiles::active(conn)?.id;
        let mut errors = vec![];
        for game in played(conn, profile, now)? {
            let path = running.iter().find(|g| g.id == game.id).map(|g| g.path.as_path());
            if let Err(e) = self.game(conn, profile, &game, path, steam_roots) {
                errors.push(tr!("Trophäen für {}: {e}", "Trophies for {}: {e}", game.title));
            }
        }
        Ok(errors)
    }

    fn game(&mut self, conn: &mut Connection, profile: i64, game: &Played, path: Option<&Path>, steam_roots: &[PathBuf]) -> Result<()> {
        let set_id: String = game.id.chars().take(64).collect();
        let exists = conn.query_row("SELECT count(*) > 0 FROM trophy_sets WHERE id = ?1", [&set_id], |r| r.get::<_, bool>(0))?;
        // Ein anderes Set oder "kein Set" hat der Nutzer selbst gewählt.
        if game.set_id.as_deref() != Some(&set_id) && (game.set_id.is_some() || exists) {
            return Ok(());
        }

        let mut stand = milestones(conn, profile, &game.id)?;
        let gog;
        let mut achievements: &[Achievement] = &[];
        if let Some(app) = game.id.strip_prefix("steam:") {
            if let Some((list, user)) = steam(&mut self.schemas, app, steam_roots)? {
                achievements = list;
                stand.extend(steam_stand(list, &user));
            }
        } else if let Some(folder) = path {
            gog = comet_roots().iter().find_map(|root| comet(root, folder)).unwrap_or_default();
            stand.extend(gog.iter().map(|a| Earned { slug: a.slug.clone(), progress: 0, unlocked_at: if let Source::Gog(at) = a.source { at } else { None } }));
            achievements = &gog;
        }

        if !exists || self.written.get(&game.id).is_none_or(|n| *n < achievements.len()) {
            write(conn, &set_id, game, achievements, exists)?;
            self.written.insert(game.id.clone(), achievements.len());
        }
        let key = (profile, game.id.clone());
        if self.done.get(&key) != Some(&stand) {
            // Was vor dieser Sitzung geschafft war, zählt ohne Popup. Eine Minute Spielraum für ungenaue Uhren.
            trophies::sync(conn, &set_id, &stand, game.started_at - 60)?;
            self.done.insert(key, stand);
        }
        Ok(())
    }
}

/// Erfolge eines Steam-Spiels und der Stand des Kontos, das zuletzt gespielt hat
fn steam<'a>(known: &'a mut Schemas, app: &str, roots: &[PathBuf]) -> Result<Option<(&'a [Achievement], Value)>> {
    let changed = |path: &Path| fs::metadata(path).and_then(|m| m.modified()).ok();
    let schemas = roots.iter().map(|r| (r, r.join(format!("appcache/stats/UserGameStatsSchema_{app}.bin"))));
    let Some((time, root, file)) = schemas.filter_map(|(r, f)| Some((changed(&f)?, r, f))).max_by_key(|(time, ..)| *time) else { return Ok(None) };
    if known.get(&file).is_none_or(|(old, _)| *old != time) {
        let mut list = steam_schema(&read_vdf(&file)?, app);
        let rarity = steam_rarity(root, app);
        for a in &mut list {
            a.rarity = rarity.get(&a.slug).copied();
        }
        known.insert(file.clone(), (time, list));
    }
    let suffix = format!("_{app}.bin");
    let files = fs::read_dir(root.join("appcache/stats")).into_iter().flatten().flatten().filter(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        name.starts_with("UserGameStats_") && name.ends_with(&suffix)
    });
    let user = files.map(|e| e.path()).max_by_key(|p| changed(p));
    // Steam schreibt die Datei vielleicht gerade neu. Dann gilt bis zur nächsten Abfrage der alte Stand.
    let user = user.map_or(Ok(Value::Null), |p| read_vdf(&p))?;
    let list = &known[&file].1;
    Ok((!list.is_empty()).then_some((list.as_slice(), user)))
}

fn played(conn: &Connection, profile: i64, now: i64) -> Result<Vec<Played>> {
    let mut stmt = conn.prepare(
        "SELECT g.id, g.title, g.set_id, max(s.started_at) FROM sessions s JOIN games g ON g.id = s.game_id
         WHERE s.profile_id = ?1 AND NOT g.ignored AND s.last_seen > ?2 GROUP BY g.id",
    )?;
    let rows = stmt.query_map([profile, now - WATCH_SECONDS], |r| Ok(Played { id: r.get(0)?, title: r.get(1)?, set_id: r.get(2)?, started_at: r.get(3)? }))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Kürzel, Stufe, Titel und Beschreibung (deutsch, englisch), Ziel und Zähler: Minuten gesamt, Minuten am Stück oder Tage
type Milestone = (&'static str, &'static str, [&'static str; 2], [&'static str; 2], i64, usize);

const MILESTONES: [Milestone; 8] = [
    ("platini-start", "BRONZE", ["Los geht's", "Here We Go"], ["Starte {} zum ersten Mal.", "Start {} for the first time."], 1, 2),
    ("platini-1h", "BRONZE", ["Eingespielt", "Warmed Up"], ["Spiele {} insgesamt 1 Stunde.", "Play {} for 1 hour in total."], 60, 0),
    ("platini-3d", "BRONZE", ["Wieder da", "Back Again"], ["Spiele {} an 3 verschiedenen Tagen.", "Play {} on 3 different days."], 3, 2),
    ("platini-5h", "BRONZE", ["Angekommen", "Settled In"], ["Spiele {} insgesamt 5 Stunden.", "Play {} for 5 hours in total."], 300, 0),
    ("platini-2h", "SILVER", ["Nur noch eine Runde", "Just One More Round"], ["Spiele {} 2 Stunden am Stück.", "Play {} for 2 hours in one go."], 120, 1),
    ("platini-10d", "SILVER", ["Stammgast", "Regular"], ["Spiele {} an 10 verschiedenen Tagen.", "Play {} on 10 different days."], 10, 2),
    ("platini-20h", "SILVER", ["Kenner", "Expert"], ["Spiele {} insgesamt 20 Stunden.", "Play {} for 20 hours in total."], 1200, 0),
    ("platini-50h", "GOLD", ["Meister", "Master"], ["Spiele {} insgesamt 50 Stunden.", "Play {} for 50 hours in total."], 3000, 0),
];

fn milestones(conn: &Connection, profile: i64, game: &str) -> Result<Vec<Earned>> {
    let counts: [i64; 3] = conn.query_row(
        "SELECT sum(seconds) / 60, max(seconds) / 60, count(DISTINCT date(started_at, 'unixepoch', 'localtime'))
         FROM sessions WHERE profile_id = ?1 AND game_id = ?2",
        params![profile, game],
        |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?]),
    )?;
    let stand = |(slug, _, _, _, target, counter): (&str, _, _, _, i64, usize)| Earned {
        slug: slug.into(),
        progress: counts[counter].min(target),
        unlocked_at: (counts[counter] >= target).then_some(i64::MAX),
    };
    Ok(MILESTONES.map(stand).into())
}

/// Legt das Set an oder ergänzt es und ordnet es dem Spiel zu.
fn write(conn: &mut Connection, set_id: &str, game: &Played, achievements: &[Achievement], exists: bool) -> Result<()> {
    let tx = conn.transaction_with_behavior(Immediate)?;
    let mut trophies = vec![];
    let console = psn::find(achievements.iter().map(|a| a.english.as_str()));
    if achievements.is_empty() {
        if !exists {
            let language = usize::from(!crate::german());
            for (slug, tier, titles, descriptions, target, _) in MILESTONES {
                trophies.push(json!({ "slug": slug, "tier": tier, "title": titles[language], "description": descriptions[language].replace("{}", &game.title), "target": target }));
            }
        }
    } else {
        // Kamen die Erfolge erst nach den Meilensteinen, sollen nur noch sie für Platin zählen.
        tx.execute("UPDATE trophies SET is_base_game = 0 WHERE set_id = ?1 AND slug GLOB 'platini-*' AND tier <> 'PLATINUM'", [set_id])?;
        for (i, a) in achievements.iter().take(trophies::MAX_TROPHIES - 1).enumerate() {
            let matched = console.as_ref().map(|list| list.trophy(&a.english));
            // Die Seltenheit schwankt. Eine einmal vergebene Stufe bleibt, sonst änderten sich Punkte nachträglich. Nur die PlayStation-Stufe geht vor.
            let old = tx.query_row("SELECT tier FROM trophies WHERE set_id = ?1 AND slug = ?2", [set_id, &a.slug], |r| r.get::<_, String>(0)).optional()?;
            let tier = match matched.flatten() {
                Some((tier, _)) => tier.into(),
                None => old.unwrap_or_else(|| tier(a.rarity, i, achievements.len()).into()),
            };
            // Was es auf der PlayStation nicht oder nur als DLC gibt, bleibt Zugabe.
            let dlc = matched.is_some_and(|t| t.is_none_or(|(_, base)| !base));
            trophies.push(json!({ "slug": a.slug, "tier": tier, "title": a.title, "description": a.description, "target": a.target, "hidden": a.hidden, "dlc": dlc }));
        }
    }
    if !trophies.is_empty() {
        let (title, description) = match &console {
            Some(list) => (
                Some(list.platinum).filter(|name| !name.is_empty()).unwrap_or(&game.title),
                tr!("Hole alle Trophäen des Grundspiels in {}. Liste: {}", "Earn every base game trophy in {}. List: {}", game.title, list.console),
            ),
            None => (game.title.as_str(), tr!("Hole alle Trophäen in {}.", "Earn every trophy in {}.", game.title)),
        };
        trophies.push(json!({ "slug": "platini-platin", "tier": "PLATINUM", "title": clean(title, 200), "description": description }));
        let set = json!({ "id": set_id, "title": clean(&game.title, 200), "trophies": trophies });
        trophies::import_in(&tx, &set.to_string())?;
        tx.execute("UPDATE games SET set_id = ?2 WHERE id = ?1", [&game.id, set_id])?;
    }
    tx.commit()?;
    Ok(())
}

/// Seltene Erfolge geben Gold, häufige Bronze.
/// shortcut: Steam speichert die Seltenheit nur für einen Teil der Erfolge. Ohne sie zählt die Position in der Liste, weil späte Erfolge meist schwerer sind; genauer ginge es nur mit einer Abfrage im Netz.
fn tier(rarity: Option<f64>, index: usize, count: usize) -> &'static str {
    match rarity {
        Some(p) if p < 5.0 => "GOLD",
        Some(p) if p < 20.0 => "SILVER",
        Some(_) => "BRONZE",
        None if (index + 1) * 10 > count * 9 => "GOLD",
        None if (index + 1) * 10 > count * 6 => "SILVER",
        None => "BRONZE",
    }
}

/// Entfernt Steuerzeichen und kürzt, damit fremde Texte in jedes Set passen.
fn clean(text: &str, max: usize) -> String {
    let text: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    text.trim().chars().take(max).collect()
}

fn achievement(slug: &str, title: &str, description: &str, hidden: bool, target: i64, source: Source) -> Option<Achievement> {
    let slug = clean(slug, 64);
    let title = Some(clean(title, 200)).filter(|t| !t.is_empty()).unwrap_or_else(|| slug.clone());
    let usable = !slug.is_empty() && !slug.starts_with("platini-");
    usable.then(|| Achievement { slug, english: title.clone(), title, description: clean(description, 1000), hidden, target, rarity: None, source })
}

fn steam_schema(file: &Value, app: &str) -> Vec<Achievement> {
    let empty = Map::new();
    let stats = file[app]["stats"].as_object().unwrap_or(&empty);
    // Steam legt Texte je Sprache ab, bei manchen Spielen aber nur als einfache Zeichenkette.
    let languages = if crate::german() { ["german", "english"] } else { ["english", "german"] };
    let text = |v: &Value| languages.iter().find_map(|l| v[*l].as_str().filter(|t| !t.is_empty())).or(v.as_str()).unwrap_or("").to_string();
    let number = |v: &Value| v.as_f64().or_else(|| v.as_str()?.parse().ok()).unwrap_or(0.0);
    let by_name: HashMap<&str, Stat> = stats
        .iter()
        .filter_map(|(id, s)| {
            let kind = s["type"].as_str().map(str::to_string).unwrap_or_else(|| s["type"].to_string());
            Some((s["name"].as_str()?, Stat { id: id.clone(), is_float: ["FLOAT", "AVGRATE", "2", "3"].contains(&kind.as_str()) }))
        })
        .collect();
    let mut found = vec![];
    for (group, stat) in stats {
        for (bit, a) in stat["bits"].as_object().into_iter().flatten() {
            let (display, progress) = (&a["display"], &a["progress"]);
            let stat = progress["value"]["operand1"].as_str().and_then(|name| by_name.get(name)).cloned();
            let max = number(&progress["max_val"]);
            let target = if stat.is_some() && number(&progress["min_val"]) == 0.0 && (2.0..=1e9).contains(&max) { max as i64 } else { 1 };
            let hidden = number(&display["hidden"]) != 0.0;
            let source = Source::Steam { group: group.clone(), bit: bit.clone(), stat };
            let order = (group.parse().unwrap_or(u32::MAX), bit.parse().unwrap_or(u32::MAX));
            found.extend(achievement(a["name"].as_str().unwrap_or(""), &text(&display["name"]), &text(&display["desc"]), hidden, target, source).map(|a| {
                let english = display["name"]["english"].as_str().map_or_else(|| a.title.clone(), str::to_string);
                (order, Achievement { english, ..a })
            }));
        }
    }
    found.sort_by_key(|(order, _)| *order);
    let mut seen = HashSet::new();
    found.into_iter().map(|(_, a)| a).filter(|a| seen.insert(a.slug.clone())).collect()
}

fn steam_stand(list: &[Achievement], user: &Value) -> Vec<Earned> {
    let cache = &user["cache"];
    let read = |a: &Achievement| {
        let Source::Steam { group, bit, stat } = &a.source else { return None };
        let progress = stat.as_ref().and_then(|s| {
            let raw = cache[&s.id]["data"].as_i64()?;
            Some(if s.is_float { f32::from_bits(raw as u32) as i64 } else { raw })
        });
        let progress = if a.target > 1 { progress.unwrap_or(0) } else { 0 };
        Some(Earned { slug: a.slug.clone(), progress, unlocked_at: cache[group]["AchievementTimes"][bit].as_i64().map(|at| at.max(1)) })
    };
    list.iter().filter_map(read).collect()
}

/// Seltenheit aus dem Zwischenspeicher der Steam-Bibliothek. Fehlt sie, schätzt `tier` die Stufe.
fn steam_rarity(root: &Path, app: &str) -> HashMap<String, f64> {
    let mut found = HashMap::new();
    for user in fs::read_dir(root.join("userdata")).into_iter().flatten().flatten() {
        let text = crate::read_limited(&user.path().join(format!("config/librarycache/{app}.json")), MAX_FILE).unwrap_or_default();
        let sections: Vec<(String, Value)> = serde_json::from_str(&text).unwrap_or_default();
        let data = sections.into_iter().find(|(name, _)| name == "achievements").map(|(_, mut v)| v["data"].take()).unwrap_or_default();
        for a in ["vecHighlight", "vecUnachieved", "vecAchievedHidden"].iter().flat_map(|k| data[*k].as_array().into_iter().flatten()) {
            if let (Some(id), Some(percent)) = (a["strID"].as_str(), a["flAchieved"].as_f64().filter(|p| *p > 0.0)) {
                found.insert(id.to_string(), percent);
            }
        }
    }
    found
}

pub(crate) fn read_vdf(path: &Path) -> Result<Value> {
    if fs::metadata(path)?.len() > MAX_FILE {
        return Err(tr!("{} ist zu groß", "{} is too large", path.display()).into());
    }
    let bytes = fs::read(path)?;
    vdf(&mut bytes.as_slice(), 0).ok_or_else(|| tr!("Steam-Datei ist unvollständig oder hat ein neues Format", "The Steam file is incomplete or has a new format").into())
}

/// Valves Binärformat: je Eintrag ein Typ-Byte, der Name mit Nullbyte am Ende und der Wert
fn vdf(rest: &mut &[u8], depth: usize) -> Option<Value> {
    fn take<'a>(rest: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        let (head, tail) = rest.split_at_checked(n)?;
        *rest = tail;
        Some(head)
    }
    fn text(rest: &mut &[u8]) -> Option<String> {
        let end = rest.iter().position(|b| *b == 0)?;
        let text = String::from_utf8_lossy(take(rest, end)?).into_owned();
        take(rest, 1)?;
        Some(text)
    }
    if depth > 16 {
        return None;
    }
    let mut object = Map::new();
    loop {
        // Die oberste Ebene darf auch mit der Datei enden.
        let kind = match take(rest, 1) {
            Some(b) => b[0],
            None if depth == 0 => return Some(Value::Object(object)),
            None => return None,
        };
        if kind == 8 {
            return Some(Value::Object(object));
        }
        let name = text(rest)?;
        let value = match kind {
            0 => vdf(rest, depth + 1)?,
            1 => text(rest)?.into(),
            2 => i32::from_le_bytes(take(rest, 4)?.try_into().ok()?).into(),
            3 => f32::from_le_bytes(take(rest, 4)?.try_into().ok()?).into(),
            7 => u64::from_le_bytes(take(rest, 8)?.try_into().ok()?).into(),
            _ => return None,
        };
        object.insert(name, value);
    }
}

/// Comet ersetzt GOG Galaxy, zum Beispiel in Heroic, und führt je Spiel eine kleine Datenbank.
fn comet_roots() -> Vec<PathBuf> {
    let flatpak = dirs::home_dir().filter(|_| cfg!(target_os = "linux")).map(|h| h.join(".var/app/com.heroicgameslauncher.hgl/data"));
    dirs::data_local_dir().into_iter().chain(flatpak).map(|d| d.join("comet/gameplay")).collect()
}

fn comet(root: &Path, folder: &Path) -> Option<Vec<Achievement>> {
    let info = gog_info(folder)?;
    let client = info["clientId"].as_str().filter(|c| c.chars().all(|c| c.is_ascii_alphanumeric()))?;
    let databases = fs::read_dir(root.join(client)).ok()?.flatten().map(|e| e.path().join("gameplay.db"));
    let file = databases.filter_map(|p| Some((fs::metadata(&p).ok()?.modified().ok()?, p))).max()?.1;
    let read = || -> rusqlite::Result<Vec<Achievement>> {
        let conn = Connection::open_with_flags(&file, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut stmt = conn.prepare(
            "SELECT key, name, description, NOT visible_while_locked, rarity,
                    CASE WHEN unlock_time IS NOT NULL THEN coalesce(CAST(strftime('%s', substr(unlock_time, 1, 19)) AS INTEGER), 1) END
             FROM achievement ORDER BY id",
        )?;
        let rows = stmt.query_map([], |r| {
            let texts: [String; 3] = [r.get(0)?, r.get(1)?, r.get(2)?];
            let found = achievement(&texts[0], &texts[1], &texts[2], r.get(3)?, 1, Source::Gog(r.get(5)?));
            let rarity = r.get::<_, f64>(4)?;
            Ok(found.map(|a| Achievement { rarity: (rarity > 0.0).then_some(rarity), ..a }))
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?.into_iter().flatten().collect())
    };
    read().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{sessions, test_dir};

    /// Gegenstück zu `vdf`, nur für Testdateien
    fn pack(value: &Value, out: &mut Vec<u8>) {
        for (name, v) in value.as_object().unwrap() {
            let mut head = |kind: u8| {
                out.push(kind);
                out.extend(name.as_bytes());
                out.push(0);
            };
            match v {
                Value::Object(_) => {
                    head(0);
                    pack(v, out);
                    out.push(8);
                }
                Value::String(s) => {
                    head(1);
                    out.extend(s.as_bytes());
                    out.push(0);
                }
                _ => {
                    head(2);
                    out.extend((v.as_i64().unwrap() as i32).to_le_bytes());
                }
            }
        }
    }

    fn put(path: PathBuf, value: Value) {
        let mut bytes = vec![];
        pack(&value, &mut bytes);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    const START: i64 = 1_790_000_000;

    fn open(name: &str, game: &str) -> (PathBuf, Connection) {
        let dir = test_dir(name);
        let conn = trophies::open(&dir.join("t.db")).unwrap();
        conn.execute("INSERT INTO games (id, title) VALUES (?1, 'Mein Spiel')", [game]).unwrap();
        session(&conn, game, START, 20);
        (dir, conn)
    }

    fn session(conn: &Connection, game: &str, at: i64, seconds: i64) {
        let sql = "INSERT INTO sessions (profile_id, game_id, started_at, last_seen, seconds) VALUES (1, ?1, ?2, ?2 + ?3, ?3)";
        conn.execute(sql, params![game, at, seconds]).unwrap();
    }

    fn schema() -> Value {
        json!({ "10": { "stats": {
            "1": { "type": "ACHIEVEMENTS", "bits": {
                "2": { "name": "BOSS", "display": { "name": { "english": "Boss", "german": "Endgegner" }, "desc": { "english": "Beat\u{7}it" }, "hidden": 1 } },
                "10": { "name": "KILLS", "display": { "name": { "english": "Hunter" }, "desc": "Kill 5", "hidden": 0 },
                        "progress": { "min_val": 0, "max_val": 5, "value": { "operation": "statvalue", "operand1": "kills" } } },
            } },
            "2": { "type": "INT", "name": "kills" },
        } } })
    }

    fn set(conn: &Connection, id: &str) -> Vec<trophies::Trophy> {
        trophies::state(conn).unwrap().sets.into_iter().find(|s| s.id() == id).map(|s| s.trophies).unwrap_or_default()
    }

    #[test]
    fn steam_achievements_become_trophies() {
        let (dir, mut conn) = open("auto-steam", "steam:10");
        let stats = dir.join("appcache/stats");
        put(stats.join("UserGameStatsSchema_10.bin"), schema());
        let user = |times: Value| put(stats.join("UserGameStats_7_10.bin"), json!({ "cache": { "1": { "data": 4, "AchievementTimes": times }, "2": { "data": 3 } } }));
        let mut auto = Auto::default();
        let mut tick = |conn: &mut Connection| assert!(auto.tick(conn, START + 60, &[], std::slice::from_ref(&dir)).unwrap().is_empty());

        user(json!({ "2": START - 5000 }));
        tick(&mut conn);
        let t = set(&conn, "steam:10");
        assert_eq!(t.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Endgegner", "Hunter", "Mein Spiel"]);
        assert_eq!((t[0].description.as_str(), t[0].is_hidden, t[0].unlocked_at), ("Beat it", true, Some(START - 5000)));
        assert_eq!((t[1].current_progress, t[1].target_value, t[1].unlocked_at), (3, 5, None));
        assert!(trophies::take_unlocks(&mut conn).unwrap().is_empty(), "früher Geschafftes meldet sich nicht");

        // Neuer Erfolg während der Sitzung: Popup, und weil es der letzte war, auch Platin
        user(json!({ "2": START - 5000, "10": START + 30 }));
        tick(&mut conn);
        let new = trophies::take_unlocks(&mut conn).unwrap();
        assert_eq!(new.iter().map(|t| (t.slug.as_str(), t.unlocked_at)).collect::<Vec<_>>(), [("KILLS", Some(START + 30)), ("platini-platin", Some(START + 30))]);
        tick(&mut conn);
        assert!(trophies::take_unlocks(&mut conn).unwrap().is_empty());
    }

    #[test]
    fn games_on_playstation_get_its_trophies() {
        let (dir, mut conn) = open("auto-psn", "steam:10");
        let stats = dir.join("appcache/stats");
        let names = ["Hawk Peak", "The End", "Feather Finder", "Feathers Forever", "The Fish Are Biting Today", "Parkour Master", "Not a Scratch", "Green Thumb", "Crispy", "Only on PC"];
        let bits: Map<String, Value> = names
            .iter()
            .enumerate()
            .map(|(i, name)| (i.to_string(), json!({ "name": format!("A{i}"), "display": { "name": { "english": name, "german": format!("Titel {i}") }, "desc": "x" } })))
            .collect();
        // Der erste Stand kennt nur vier Erfolge. Das reicht nicht, um die PlayStation-Liste zu erkennen.
        let few: Map<String, Value> = bits.clone().into_iter().filter(|(bit, _)| bit.as_str() < "4").collect();
        let file = stats.join("UserGameStatsSchema_10.bin");
        let schema = |bits: Map<String, Value>| json!({ "10": { "stats": { "1": { "type": "ACHIEVEMENTS", "bits": bits } } } });
        put(file.clone(), schema(few));
        Auto::default().tick(&mut conn, START, &[], std::slice::from_ref(&dir)).unwrap();
        let platinum = |conn: &Connection| set(conn, "steam:10").into_iter().find(|t| t.tier == "PLATINUM").unwrap();
        assert_eq!(platinum(&conn).title, "Mein Spiel");
        assert_eq!(set(&conn, "steam:10").iter().filter(|t| t.tier == "BRONZE").count(), 2, "Stufen erst geschätzt");

        put(file, schema(bits));
        let all_but_pc: Map<String, Value> = (0..9).map(|i| (i.to_string(), json!(START + i))).collect();
        put(stats.join("UserGameStats_7_10.bin"), json!({ "cache": { "1": { "data": 1, "AchievementTimes": all_but_pc } } }));
        Auto::default().tick(&mut conn, START + 60, &[], &[dir]).unwrap();
        let t = set(&conn, "steam:10");
        let find = |slug: &str| t.iter().find(|t| t.slug == slug).unwrap();
        assert_eq!((find("A0").tier.as_str(), find("A0").title.as_str()), ("GOLD", "Titel 0"), "Text bleibt der des PC-Spiels");
        assert_eq!((find("A1").tier.as_str(), find("A2").tier.as_str(), find("A8").tier.as_str()), ("GOLD", "SILVER", "GOLD"));
        assert!(find("A8").is_base_game && !find("A9").is_base_game);
        assert_eq!(platinum(&conn).title, "Vacation Maximized");
        assert!(platinum(&conn).description.ends_with("PS4"), "{}", platinum(&conn).description);
        assert!(platinum(&conn).unlocked_at.is_some(), "der PC-Erfolg fehlt noch, zählt aber nicht für Platin");
    }

    #[test]
    fn games_without_achievements_get_milestones() {
        let (_, mut conn) = open("auto-time", "exe:spiel");
        let mut auto = Auto::default();
        assert!(auto.tick(&mut conn, START + 60, &[], &[]).unwrap().is_empty());
        let slugs = |conn: &mut Connection| trophies::take_unlocks(conn).unwrap().into_iter().map(|t| t.slug).collect::<Vec<_>>();
        assert_eq!(slugs(&mut conn), ["platini-start"]);
        assert_eq!(set(&conn, "exe:spiel").len(), 9);
        session(&conn, "exe:spiel", START + 100, 7200);
        auto.tick(&mut conn, START + 7300, &[], &[]).unwrap();
        assert_eq!(slugs(&mut conn), ["platini-1h", "platini-2h"]);
    }

    #[test]
    fn late_achievements_replace_milestones_for_platinum() {
        let (dir, mut conn) = open("auto-late", "steam:10");
        let mut auto = Auto::default();
        auto.tick(&mut conn, START, &[], std::slice::from_ref(&dir)).unwrap();
        put(dir.join("appcache/stats/UserGameStatsSchema_10.bin"), schema());
        auto.tick(&mut conn, START, &[], &[dir]).unwrap();
        let base: Vec<_> = set(&conn, "steam:10").into_iter().filter(|t| t.is_base_game).map(|t| t.slug).collect();
        assert_eq!(base, ["platini-platin", "BOSS", "KILLS"]);
    }

    #[test]
    fn the_choice_of_the_user_stays() {
        let (_, mut conn) = open("auto-choice", "exe:spiel");
        sessions::link(&conn, "exe:spiel", Some("demo"), false).unwrap();
        Auto::default().tick(&mut conn, START, &[], &[]).unwrap();
        assert!(set(&conn, "exe:spiel").is_empty());
        sessions::link(&conn, "exe:spiel", None, false).unwrap();
        Auto::default().tick(&mut conn, START, &[], &[]).unwrap();
        sessions::link(&conn, "exe:spiel", None, false).unwrap();
        Auto::default().tick(&mut conn, START, &[], &[]).unwrap();
        assert_eq!(sessions::games(&conn).unwrap()[0].set_id, None);
    }

    #[test]
    fn broken_steam_files_are_rejected() {
        let mut bytes = vec![];
        pack(&schema(), &mut bytes);
        assert!(vdf(&mut &bytes[..], 0).is_some());
        assert!(vdf(&mut &bytes[..bytes.len() / 2], 0).is_none());
        assert!(vdf(&mut &b"\x09x\0"[..], 0).is_none());
        assert!(vdf(&mut &b"\0a\0".repeat(100_000)[..], 0).is_none(), "zu tief verschachtelt");
    }

    #[test]
    fn gog_achievements_come_from_comet() {
        let dir = test_dir("auto-gog");
        fs::create_dir_all(dir.join("comet/77/1")).unwrap();
        fs::create_dir_all(dir.join("spiel")).unwrap();
        fs::write(dir.join("spiel/goggame-5.info"), r#"{"gameId":"5","rootGameId":"5","name":"Fünf","clientId":"77"}"#).unwrap();
        let conn = Connection::open(dir.join("comet/77/1/gameplay.db")).unwrap();
        conn.execute_batch(
            "CREATE TABLE achievement (id INTEGER PRIMARY KEY, key TEXT, name TEXT, description TEXT, visible_while_locked INTEGER, unlock_time TEXT, rarity REAL);
             INSERT INTO achievement VALUES (1, 'a', 'A', 'x', 1, '2026-09-21T14:13:20+00:00', 60.5), (2, 'b', 'B', 'y', 0, NULL, 0);",
        )
        .unwrap();
        let found = comet(&dir.join("comet"), &dir.join("spiel")).unwrap();
        let view: Vec<_> = found.iter().map(|a| (a.slug.as_str(), a.hidden, a.rarity, matches!(a.source, Source::Gog(Some(START))))).collect();
        assert_eq!(view, [("a", false, Some(60.5), true), ("b", true, None, false)]);
    }
}
