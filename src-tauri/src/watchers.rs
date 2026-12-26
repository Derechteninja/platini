//! Log-Watcher: liest neue Zeilen aus Log-Dateien und übersetzt sie nach Regeln aus `watchers/*.json` in Events.
use crate::trophies::{self, Result};
use regex::{Regex, RegexBuilder};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior::Immediate};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

const MAX_FILE: u64 = 64 * 1024;
const MAX_WATCHERS: usize = 50;
const MAX_RULES: usize = 100;
const MAX_PATTERN: usize = 512;
/// Für Namen und Vorlagen in der JSON-Datei
const MAX_TEXT: usize = 128;
const MAX_PATH: usize = 1024;
/// Längere Zeilen werden übersprungen.
const MAX_LINE: usize = 8 * 1024;
/// So viel liest ein Durchgang je Datei, der Rest folgt im nächsten.
const MAX_CHUNK: u64 = 1024 * 1024;
const MAX_AMOUNT: i64 = 1_000_000;
/// So viele Bytes vom Dateianfang erkennen, ob es noch dieselbe Datei ist.
const HEAD: u64 = 256;
const MAX_TEST_HITS: usize = 200;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WatcherFile {
    name: String,
    set_id: String,
    log: String,
    #[serde(default = "yes")]
    enabled: bool,
    rules: Vec<RuleFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleFile {
    pattern: String,
    event: String,
    #[serde(default)]
    amount: Option<Amount>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Amount {
    Fixed(i64),
    /// Zum Beispiel `$1`: die Menge steht in der Zeile
    Captured(String),
}

fn yes() -> bool {
    true
}

pub struct Watcher {
    /// Dateiname ohne Endung
    pub id: String,
    pub name: String,
    pub set_id: String,
    pub log: String,
    pub enabled: bool,
    rules: Vec<(Regex, String, String)>,
}

/// Treffer eines Probelaufs
#[derive(Serialize, Debug)]
pub struct Hit {
    pub line: String,
    pub event: String,
    pub amount: i64,
    /// Warum die Zeile im echten Betrieb kein Event auslösen würde
    pub problem: Option<String>,
}

#[derive(Serialize, Debug)]
pub struct Test {
    pub lines: usize,
    pub hits: Vec<Hit>,
}

impl Watcher {
    /// Die erste passende Regel gewinnt.
    fn matches(&self, line: &str) -> Option<(String, std::result::Result<i64, String>)> {
        self.rules.iter().find_map(|(pattern, event, amount)| {
            let captures = pattern.captures(line)?;
            let expand = |template: &str| {
                let mut text = String::new();
                captures.expand(template, &mut text);
                text
            };
            let amount = expand(amount);
            let parsed = amount.trim().parse().ok().filter(|n| (1..=MAX_AMOUNT).contains(n));
            Some((expand(event), parsed.ok_or(tr!("Menge '{amount}' ist keine Zahl von 1 bis {MAX_AMOUNT}", "The amount '{amount}' is not a number from 1 to {MAX_AMOUNT}"))))
        })
    }

    /// Probelauf ohne Datenbankänderung und ohne die Leseposition zu verschieben
    pub fn test(&self, conn: &Connection, text: &str) -> Result<Test> {
        let state = trophies::state(conn)?;
        let set = state.sets.iter().find(|s| s.id() == self.set_id);
        let mut test = Test { lines: 0, hits: vec![] };
        for line in lines(text.as_bytes()) {
            test.lines += 1;
            let Some((event, amount)) = self.matches(&line).filter(|_| test.hits.len() < MAX_TEST_HITS) else { continue };
            let trophy = set.and_then(|s| s.trophies.iter().find(|t| t.slug == event));
            let problem = match (&amount, set, trophy) {
                (Err(e), ..) => Some(e.clone()),
                (_, None, _) => Some(tr!("Das Set '{}' gibt es nicht", "The set '{}' does not exist", self.set_id)),
                (_, _, None) => Some(tr!("Das Event '{event}' gibt es im Set nicht", "The event '{event}' does not exist in the set")),
                (_, _, Some(t)) if t.tier == "PLATINUM" => Some(tr!("Platin hat kein eigenes Event", "Platinum has no event of its own")),
                _ => None,
            };
            test.hits.push(Hit { line, event, amount: amount.unwrap_or(0), problem });
        }
        Ok(test)
    }
}

/// Zeilen ohne überlange und leere
fn lines(bytes: &[u8]) -> impl Iterator<Item = String> + '_ {
    bytes.split(|b| *b == b'\n').filter(|l| l.len() <= MAX_LINE).map(|l| String::from_utf8_lossy(l).trim_end().to_string()).filter(|l| !l.is_empty())
}

/// Liest alle Watcher aus dem Ordner. Fehlerhafte Dateien werden gemeldet und übergangen.
pub fn load(folder: &Path) -> (Vec<Watcher>, Vec<String>) {
    let mut files: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).collect();
    files.retain(|p| p.extension().is_some_and(|e| e == "json"));
    files.sort();
    let (mut watchers, mut errors) = (vec![], vec![]);
    if files.len() > MAX_WATCHERS {
        errors.push(tr!("watchers/: Nur die ersten {MAX_WATCHERS} Dateien werden benutzt", "watchers/: Only the first {MAX_WATCHERS} files are used"));
        files.truncate(MAX_WATCHERS);
    }
    for file in files {
        match crate::inside(folder, &file).and_then(|real| load_file(&real)) {
            Ok(watcher) => watchers.push(watcher),
            Err(e) => errors.push(format!("watchers/{}: {e}", file.file_name().unwrap_or_default().to_string_lossy())),
        }
    }
    (watchers, errors)
}

fn load_file(path: &Path) -> Result<Watcher> {
    let file: WatcherFile = serde_json::from_str(&crate::read_limited(path, MAX_FILE)?)?;
    let texts = [&file.name, &file.set_id].into_iter().chain(file.rules.iter().map(|r| &r.event));
    if texts.into_iter().any(|t| t.len() > MAX_TEXT) || file.log.len() > MAX_PATH {
        return Err(tr!("name, set_id und event dürfen {MAX_TEXT} Bytes lang sein, log {MAX_PATH}", "name, set_id and event can be up to {MAX_TEXT} bytes long, log up to {MAX_PATH}").into());
    }
    if file.rules.is_empty() || file.rules.len() > MAX_RULES {
        return Err(tr!("Es müssen 1 bis {MAX_RULES} Regeln sein", "There must be 1 to {MAX_RULES} rules").into());
    }
    let mut rules = vec![];
    for rule in file.rules {
        if rule.pattern.is_empty() || rule.pattern.len() > MAX_PATTERN {
            return Err(tr!("Ein pattern braucht 1 bis {MAX_PATTERN} Zeichen", "A pattern needs 1 to {MAX_PATTERN} characters").into());
        }
        let regex = RegexBuilder::new(&rule.pattern).size_limit(1 << 20).build()?;
        if rule.event.trim().is_empty() {
            return Err(tr!("Zum pattern '{}' fehlt das event", "The pattern '{}' has no event", rule.pattern).into());
        }
        let amount = match rule.amount {
            None => "1".to_string(),
            Some(Amount::Fixed(n)) if (1..=MAX_AMOUNT).contains(&n) => n.to_string(),
            Some(Amount::Captured(template)) if template.contains('$') && template.len() <= MAX_TEXT => template,
            _ => return Err(tr!("amount muss eine Zahl von 1 bis {MAX_AMOUNT} sein oder eine Gruppe wie \"$1\"", "amount must be a number from 1 to {MAX_AMOUNT} or a group like \"$1\"").into()),
        };
        rules.push((regex, rule.event, amount));
    }
    let id = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    Ok(Watcher { id, name: file.name, set_id: file.set_id, log: file.log, enabled: file.enabled, rules })
}

/// Prüft einen Ordner, den der Nutzer für Watcher freigibt, und gibt seinen echten Pfad zurück.
pub fn check_folder(folder: &str) -> Result<String> {
    let path = expand_home(folder.trim());
    if !path.is_absolute() {
        return Err(tr!("'{folder}' ist kein vollständiger Pfad", "'{folder}' is not a full path").into());
    }
    let path = fs::canonicalize(&path).map_err(|e| format!("{folder}: {e}"))?;
    if !path.is_dir() {
        return Err(tr!("'{folder}' ist kein Ordner", "'{folder}' is not a folder").into());
    }
    if path.parent().is_none() || dirs::home_dir().and_then(|h| fs::canonicalize(h).ok()).is_some_and(|home| home.starts_with(&path)) {
        return Err(tr!("'{folder}' ist zu weit gefasst, gib den Ordner mit den Logs an", "'{folder}' is too broad, choose the folder that contains the logs").into());
    }
    let path = path.to_string_lossy();
    Ok(path.strip_prefix(r"\\?\").filter(|p| !p.starts_with("UNC")).unwrap_or(&path).to_string())
}

fn expand_home(path: &str) -> PathBuf {
    match path.strip_prefix("~/").zip(dirs::home_dir()) {
        Some((rest, home)) => home.join(rest),
        None => PathBuf::from(path),
    }
}

/// Echter Pfad der Log-Datei. Er muss nach Auflösen von `..` und Links in einem freigegebenen Ordner liegen.
/// `None` heißt: Die Datei gibt es (noch) nicht.
fn resolve(log: &str, logs_folder: &Path, allowed: &[String]) -> Result<Option<PathBuf>> {
    let path = logs_folder.join(expand_home(log)); // Relative Pfade zählen ab logs/, absolute bleiben absolut.
    let Ok(real) = fs::canonicalize(&path) else { return Ok(None) };
    let inside = |folder: &Path| fs::canonicalize(folder).is_ok_and(|f| real.starts_with(f));
    if !inside(logs_folder) && !allowed.iter().any(|f| inside(Path::new(f))) {
        return Err(tr!("'{log}' liegt in keinem freigegebenen Ordner", "'{log}' is not in an allowed folder").into());
    }
    if !real.is_file() {
        return Err(tr!("'{log}' ist keine Datei", "'{log}' is not a file").into());
    }
    if read_at(&mut File::open(&real)?, 0, 512)?.contains(&0) {
        return Err(tr!("'{log}' ist keine Textdatei in UTF-8", "'{log}' is not a UTF-8 text file").into());
    }
    Ok(Some(real))
}

/// Das Ende der Log-Datei für einen Probelauf
pub fn tail(watcher: &Watcher, data_dir: &Path, allowed: &[String]) -> Result<String> {
    let path = resolve(&watcher.log, &data_dir.join("logs"), allowed)?.ok_or_else(|| tr!("'{}' gibt es noch nicht", "'{}' does not exist yet", watcher.log))?;
    read_tail(&path)
}

/// Die letzten vollständigen Zeilen einer Datei, höchstens 1 MB
pub fn read_tail(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let start = file.metadata()?.len().saturating_sub(MAX_CHUNK);
    let bytes = read_at(&mut file, start, MAX_CHUNK)?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(if start > 0 { text.split_once('\n').map_or("", |(_, rest)| rest).to_string() } else { text.into_owned() })
}

fn read_at(file: &mut File, start: u64, length: u64) -> Result<Vec<u8>> {
    let mut bytes = vec![];
    file.seek(SeekFrom::Start(start))?;
    file.take(length).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Verarbeitet neue Zeilen eines Watchers. Events und Leseposition landen in einer Transaktion,
/// deshalb zählt jede Zeile genau einmal, auch wenn Platini mittendrin beendet wird.
/// Gibt das erste Problem aus den Zeilen zurück, etwa ein unbekanntes Event. Diese Zeilen gelten trotzdem als gelesen.
pub fn poll(conn: &mut Connection, watcher: &Watcher, data_dir: &Path, allowed: &[String]) -> Result<Option<String>> {
    let resolved = resolve(&watcher.log, &data_dir.join("logs"), allowed)?;
    let saved = conn
        .query_row("SELECT position, head_length, head_hash FROM watcher_offsets WHERE watcher = ?1 AND path = ?2", [&watcher.id, &watcher.log], |r| {
            Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64, r.get::<_, Vec<u8>>(2)?))
        })
        .optional()?;
    let Some(path) = resolved else {
        // Erscheint die Datei später, ist ihr ganzer Inhalt neu.
        if saved.is_none() {
            save_position(conn, watcher, 0, &[])?;
        }
        return Ok(None);
    };
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    let start = match &saved {
        // Beim ersten Mal zählt nur, was ab jetzt dazukommt.
        None => {
            let start = line_start(&mut file, length)?;
            let head = read_at(&mut file, 0, HEAD.min(start))?;
            save_position(conn, watcher, start, &head)?;
            return Ok(None);
        }
        // Kürzer oder anderer Anfang: Das Log wurde geleert oder neu angelegt.
        Some((position, head_length, hash)) if length < *position || Sha256::digest(read_at(&mut file, 0, *head_length)?).as_slice() != hash.as_slice() => 0,
        Some((position, ..)) => *position,
    };
    if start == length {
        return Ok(None);
    }
    let chunk = read_at(&mut file, start, MAX_CHUNK)?;
    let end = match chunk.iter().rposition(|b| *b == b'\n') {
        Some(i) => i + 1,
        // shortcut: vom Rest einer Zeile über 1 MB wird das letzte Stück als eigene Zeile gelesen; stört erst bei Binärdateien.
        None if chunk.len() as u64 == MAX_CHUNK => chunk.len(),
        None => return Ok(None), // Die letzte Zeile wird noch geschrieben.
    };
    let mut events: BTreeMap<String, i64> = BTreeMap::new();
    let mut problems = vec![];
    for line in lines(&chunk[..end]) {
        match watcher.matches(&line) {
            Some((event, Ok(amount))) => {
                let sum = events.entry(event).or_default();
                *sum = sum.saturating_add(amount);
            }
            Some((_, Err(e))) => problems.push(e),
            None => {}
        }
    }
    let position = start + end as u64;
    let head = read_at(&mut file, 0, HEAD.min(position))?;
    let tx = conn.transaction_with_behavior(Immediate)?;
    for (event, amount) in events {
        if let Err(e) = trophies::emit_in(&tx, &watcher.set_id, &event, amount) {
            problems.push(e.to_string());
        }
    }
    save_position(&tx, watcher, position, &head)?;
    tx.commit()?;
    Ok(problems.into_iter().next())
}

/// Anfang der letzten, noch unvollständigen Zeile
fn line_start(file: &mut File, length: u64) -> Result<u64> {
    let start = length.saturating_sub(MAX_LINE as u64);
    let bytes = read_at(file, start, length - start)?;
    Ok(bytes.iter().rposition(|b| *b == b'\n').map_or(if start == 0 { 0 } else { length }, |i| start + i as u64 + 1))
}

fn save_position(conn: &Connection, watcher: &Watcher, position: u64, head: &[u8]) -> Result<()> {
    conn.execute(
        "INSERT INTO watcher_offsets (watcher, path, position, head_length, head_hash) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (watcher) DO UPDATE SET path = excluded.path, position = excluded.position,
           head_length = excluded.head_length, head_hash = excluded.head_hash",
        params![watcher.id, watcher.log, position as i64, head.len() as i64, Sha256::digest(head).as_slice()],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;
    use std::io::Write;

    const RULES: &str = r#"[{"pattern":"^BOSS (\\w+)","event":"$1"},{"pattern":"kills=(\\d+)","event":"defeat_100","amount":"$1"},{"pattern":"^foto","event":"photo"}]"#;

    struct Setup {
        dir: PathBuf,
        conn: Connection,
        watcher: Watcher,
    }

    fn watcher(dir: &Path, log: &str) -> Watcher {
        let file = dir.join("w.json");
        let log = serde_json::to_string(log).unwrap();
        fs::write(&file, format!(r#"{{"name":"W","set_id":"demo","log":{log},"rules":{RULES}}}"#)).unwrap();
        load_file(&file).unwrap()
    }

    fn setup(name: &str) -> Setup {
        let dir = test_dir(name);
        fs::create_dir_all(dir.join("logs")).unwrap();
        Setup { conn: trophies::open(&dir.join("t.db")).unwrap(), watcher: watcher(&dir, "spiel.log"), dir }
    }

    impl Setup {
        fn append(&self, text: &str) {
            File::options().append(true).create(true).open(self.dir.join("logs/spiel.log")).unwrap().write_all(text.as_bytes()).unwrap();
        }
        fn poll(&mut self) -> Result<Option<String>> {
            poll(&mut self.conn, &self.watcher, &self.dir, &[])
        }
        fn kills(&self) -> i64 {
            trophies::state(&self.conn).unwrap().sets[0].trophies.iter().find(|t| t.slug == "defeat_100").unwrap().current_progress
        }
    }

    #[test]
    fn every_line_counts_exactly_once() {
        let mut s = setup("w-offset");
        s.append("kills=50\n");
        s.poll().unwrap();
        assert_eq!(s.kills(), 0, "alte Zeilen zählen nicht");
        s.append("kills=2\nkills=3\nkil");
        s.poll().unwrap();
        s.poll().unwrap();
        assert_eq!(s.kills(), 5);
        s.append("ls=4\n");
        // Neustart: Die Position kommt aus der Datenbank.
        s.conn = trophies::open(&s.dir.join("t.db")).unwrap();
        s.poll().unwrap();
        assert_eq!(s.kills(), 9);
    }

    #[test]
    fn truncated_and_replaced_logs_start_over() {
        let mut s = setup("w-rotate");
        s.poll().unwrap();
        s.append("kills=1\n");
        s.poll().unwrap();
        assert_eq!(s.kills(), 1, "die Datei entstand erst nach dem Start");
        let log = s.dir.join("logs/spiel.log");
        fs::write(&log, "kills=2").unwrap();
        s.poll().unwrap();
        s.append("\n");
        s.poll().unwrap();
        assert_eq!(s.kills(), 3);
        // Neues Log, länger als die gemerkte Position
        fs::write(&log, "neuer Lauf\nkills=4\n").unwrap();
        s.poll().unwrap();
        assert_eq!(s.kills(), 7);
    }

    #[test]
    fn long_lines_and_bad_events_do_not_block_the_log() {
        let mut s = setup("w-limits");
        s.poll().unwrap();
        s.append(&format!("{} kills=9\nBOSS gibtsnicht\nkills=0\nkills=6\n", "x".repeat(MAX_LINE)));
        assert!(s.poll().unwrap().is_some());
        assert_eq!(s.kills(), 6);
        s.poll().unwrap();
        assert_eq!(s.kills(), 6);
    }

    #[test]
    fn logs_outside_allowed_folders_are_never_read() {
        let mut s = setup("w-paths");
        let other = s.dir.join("fremd");
        fs::create_dir_all(&other).unwrap();
        let secret = other.join("geheim.log");
        fs::write(&secret, "kills=5\n").unwrap();
        for log in ["../fremd/geheim.log", secret.to_str().unwrap(), "../t.db"] {
            s.watcher = watcher(&s.dir, log);
            assert!(s.poll().is_err(), "{log}");
            assert!(tail(&s.watcher, &s.dir, &[]).is_err(), "{log}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&secret, s.dir.join("logs/link.log")).unwrap();
            s.watcher = watcher(&s.dir, "link.log");
            assert!(s.poll().is_err());
        }
        fs::write(s.dir.join("logs/binaer.log"), b"MZ\0\0").unwrap();
        s.watcher = watcher(&s.dir, "binaer.log");
        assert!(s.poll().is_err());
        let allowed = [check_folder(other.to_str().unwrap()).unwrap()];
        s.watcher = watcher(&s.dir, secret.to_str().unwrap());
        poll(&mut s.conn, &s.watcher, &s.dir, &allowed).unwrap();
        let home = dirs::home_dir().unwrap();
        for bad in ["logs", home.to_str().unwrap(), home.ancestors().last().unwrap().to_str().unwrap(), secret.to_str().unwrap()] {
            assert!(check_folder(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn dry_run_changes_nothing() {
        let s = setup("w-test");
        let test = s.watcher.test(&s.conn, "kills=5\nnichts\nBOSS first_boss\nBOSS platinum\nBOSS quatsch\nkills=0\n").unwrap();
        assert_eq!(test.lines, 6);
        assert_eq!(test.hits.iter().map(|h| (h.event.as_str(), h.problem.is_some())).collect::<Vec<_>>(), [
            ("defeat_100", false), ("first_boss", false), ("platinum", true), ("quatsch", true), ("defeat_100", true)
        ]);
        assert_eq!(s.kills(), 0);
        assert_eq!(s.conn.query_row("SELECT count(*) FROM watcher_offsets", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    #[test]
    fn invalid_profiles_are_reported() {
        let dir = test_dir("w-invalid");
        for (i, rules) in ["[]", r#"[{"pattern":"(","event":"a"}]"#, r#"[{"pattern":"a","event":"a","amount":0}]"#, r#"[{"pattern":"a","event":""}]"#, r#"[{"pattern":"a","event":"a","x":1}]"#].iter().enumerate() {
            fs::write(dir.join(format!("{i}.json")), format!(r#"{{"name":"W","set_id":"demo","log":"a","rules":{rules}}}"#)).unwrap();
        }
        fs::write(dir.join("lang.json"), format!(r#"{{"name":"W","set_id":"demo","log":"a","rules":[{{"pattern":"{}","event":"a"}}]}}"#, "x".repeat(MAX_PATTERN + 1))).unwrap();
        fs::write(dir.join("name.json"), format!(r#"{{"name":"{}","set_id":"demo","log":"a","rules":[{{"pattern":"a","event":"a"}}]}}"#, "x".repeat(MAX_TEXT + 1))).unwrap();
        fs::write(dir.join("gross.json"), " ".repeat(MAX_FILE as usize + 1)).unwrap();
        let (watchers, errors) = load(&dir);
        assert_eq!((watchers.len(), errors.len()), (0, 8), "{errors:?}");
    }
}
