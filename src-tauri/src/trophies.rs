//! Trophy-Engine: Schema, Event-Verarbeitung, Platin-Regel, Signaturprüfung, Pins, Einstellungen und Backup.
use crate::{
    capture, profiles,
    sessions::{self, Game},
};
use hmac::{Hmac, Mac};
use rusqlite::{params, Connection, Transaction, TransactionBehavior::Immediate};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::Read,
    path::{Component, Path},
    time::SystemTime,
};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub const DEMO_SET: &str = "demo";
pub const MAX_PINS: usize = 5;
pub const MAX_BACKUP: u64 = 16 * 1024 * 1024;
/// 100 Jahre; mehr Spielzeit in einem Backup ist Unsinn und ließe Summen überlaufen.
pub const MAX_SECONDS: i64 = 100 * 366 * 86_400;
/// Manche Steam-Spiele haben über 1000 Erfolge.
pub const MAX_TROPHIES: usize = 2000;
const MAX_TARGET: i64 = 1_000_000_000;
const MAX_ASSET: u64 = 10 * 1024 * 1024;
const KEY_FILE: &str = "signing-key";
const TIERS: [&str; 4] = ["BRONZE", "SILVER", "GOLD", "PLATINUM"];

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS trophy_sets (
  id TEXT PRIMARY KEY CHECK (id <> ''),
  title TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS trophies (
  id INTEGER PRIMARY KEY,
  set_id TEXT NOT NULL REFERENCES trophy_sets(id),
  slug TEXT NOT NULL CHECK (slug <> ''),
  title TEXT NOT NULL,
  description TEXT NOT NULL,
  tier TEXT NOT NULL CHECK (tier IN ('BRONZE', 'SILVER', 'GOLD', 'PLATINUM')),
  unlock_type TEXT NOT NULL CHECK (unlock_type IN ('INSTANT', 'PROGRESS')),
  target_value INTEGER NOT NULL CHECK (target_value >= 1),
  is_hidden INTEGER NOT NULL,
  is_base_game INTEGER NOT NULL,
  UNIQUE (set_id, slug)
);
CREATE UNIQUE INDEX IF NOT EXISTS one_platinum_per_set ON trophies(set_id) WHERE tier = 'PLATINUM';
CREATE TABLE IF NOT EXISTS user_trophies (
  trophy_id INTEGER PRIMARY KEY REFERENCES trophies(id),
  current_progress INTEGER NOT NULL,
  unlocked_at INTEGER,
  notified INTEGER NOT NULL DEFAULT 0,
  signature BLOB NOT NULL
);";

/// Demo-Set auf Deutsch und Englisch
const SEED: [&str; 2] = [include_str!("../seed.json"), include_str!("../seed.en.json")];

const SCHEMA_V2: &str = "
ALTER TABLE trophy_sets ADD COLUMN banner TEXT;
ALTER TABLE trophy_sets ADD COLUMN playtime_seconds INTEGER NOT NULL DEFAULT 0;
ALTER TABLE trophies ADD COLUMN icon TEXT;
ALTER TABLE trophies ADD COLUMN sound TEXT;
ALTER TABLE user_trophies ADD COLUMN screenshot TEXT;
ALTER TABLE user_trophies ADD COLUMN clip TEXT;
CREATE TABLE pins (trophy_id INTEGER PRIMARY KEY REFERENCES trophies(id));
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
PRAGMA user_version = 2;";

/// Ab hier gehören Fortschritt, Pins und Spielzeit zu einem Profil.
const SCHEMA_V3: &str = "
CREATE TABLE profiles (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  salt BLOB NOT NULL,
  active INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX one_active_profile ON profiles(active) WHERE active = 1;
INSERT INTO profiles (id, name, salt, active)
  VALUES (1, coalesce((SELECT json_extract(value, '$') FROM settings WHERE key = 'player_name'), 'Spieler'), randomblob(16), 1);
DELETE FROM settings WHERE key = 'player_name';
ALTER TABLE user_trophies RENAME TO old_user_trophies;
CREATE TABLE user_trophies (
  profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  trophy_id INTEGER NOT NULL REFERENCES trophies(id),
  current_progress INTEGER NOT NULL,
  unlocked_at INTEGER,
  notified INTEGER NOT NULL DEFAULT 0,
  signature BLOB NOT NULL,
  screenshot TEXT,
  clip TEXT,
  PRIMARY KEY (profile_id, trophy_id)
);
INSERT INTO user_trophies SELECT 1, trophy_id, current_progress, unlocked_at, notified, signature, screenshot, clip FROM old_user_trophies;
DROP TABLE old_user_trophies;
ALTER TABLE pins RENAME TO old_pins;
CREATE TABLE pins (
  profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  trophy_id INTEGER NOT NULL REFERENCES trophies(id),
  PRIMARY KEY (profile_id, trophy_id)
);
INSERT INTO pins SELECT 1, trophy_id FROM old_pins;
DROP TABLE old_pins;
CREATE TABLE playtime (
  profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  set_id TEXT NOT NULL REFERENCES trophy_sets(id),
  seconds INTEGER NOT NULL,
  PRIMARY KEY (profile_id, set_id)
);
INSERT INTO playtime SELECT 1, id, playtime_seconds FROM trophy_sets WHERE playtime_seconds > 0;
ALTER TABLE trophy_sets DROP COLUMN playtime_seconds;
CREATE TABLE games (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  set_id TEXT REFERENCES trophy_sets(id),
  ignored INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE sessions (
  id INTEGER PRIMARY KEY,
  profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  game_id TEXT NOT NULL REFERENCES games(id),
  started_at INTEGER NOT NULL,
  last_seen INTEGER NOT NULL,
  ended_at INTEGER,
  seconds INTEGER NOT NULL,
  UNIQUE (profile_id, game_id, started_at)
);
CREATE TABLE watcher_offsets (
  watcher TEXT PRIMARY KEY,
  path TEXT NOT NULL,
  position INTEGER NOT NULL,
  head_length INTEGER NOT NULL,
  head_hash BLOB NOT NULL
);
PRAGMA user_version = 3;";

#[derive(Serialize, Clone, Debug)]
pub struct Trophy {
    #[serde(skip)]
    pub profile_id: i64,
    pub id: i64,
    pub set_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub tier: String,
    pub unlock_type: String,
    pub target_value: i64,
    pub is_hidden: bool,
    pub is_base_game: bool,
    pub current_progress: i64,
    /// Unix-Zeit in Sekunden
    pub unlocked_at: Option<i64>,
    /// Gespeicherter Stand passt nicht zur Signatur und zählt deshalb nicht.
    pub tampered: bool,
    pub pinned: bool,
    /// Pfade relativ zum Ordner sets/
    pub icon: Option<String>,
    pub sound: Option<String>,
    /// Dateinamen im Ordner screenshots/, nur bei Platin
    pub screenshot: Option<String>,
    pub clip: Option<String>,
    #[serde(skip)]
    notified: bool,
}

#[derive(Serialize)]
pub struct TrophySet {
    id: String,
    title: String,
    banner: Option<String>,
    pub playtime_seconds: i64,
    pub trophies: Vec<Trophy>,
}

#[derive(Serialize)]
pub struct Profile {
    pub id: i64,
    pub player_name: String,
    pub points: i64,
    pub level: i64,
    level_points: i64,
    level_target: i64,
    rank: &'static str,
    /// Verdiente Trophäen je Stufe über alle Sets
    earned: HashMap<String, usize>,
}

#[derive(Serialize)]
pub struct State {
    pub sets: Vec<TrophySet>,
    pub profile: Profile,
    pub profiles: Vec<profiles::Profile>,
    /// Vom aktiven Profil gespielte Spiele, zuletzt gespielte zuerst
    pub games: Vec<Game>,
}

impl TrophySet {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn earned(&self) -> usize {
        self.trophies.iter().filter(|t| t.unlocked_at.is_some()).count()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub port: u16,
    pub hotkey_main: String,
    pub hotkey_hud: String,
    pub popup_overlay: bool,
    pub do_not_disturb: bool,
    pub platinum_screenshot: bool,
    pub screenshot_banner: bool,
    pub platinum_clip: bool,
    pub close_to_tray: bool,
    pub hud_visible: bool,
    /// Fest heißt klickdurchlässig, sonst lässt sich das HUD verschieben.
    pub hud_locked: bool,
    pub hud_position: Option<(i32, i32)>,
    pub launcher_tracking: bool,
    pub session_popups: bool,
    /// Neue Spielstände nach saves/ kopieren
    pub collect_saves: bool,
    /// Ordner, aus denen Log-Watcher lesen dürfen, zusätzlich zu logs/ im Datenordner
    pub watcher_folders: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            port: 47821,
            hotkey_main: "Alt+P".into(),
            hotkey_hud: "Alt+H".into(),
            popup_overlay: true,
            do_not_disturb: false,
            platinum_screenshot: true,
            screenshot_banner: true,
            platinum_clip: false,
            close_to_tray: true,
            hud_visible: true,
            hud_locked: true,
            hud_position: None,
            launcher_tracking: true,
            session_popups: true,
            collect_saves: false,
            watcher_folders: vec![],
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SetFile {
    id: String,
    title: String,
    #[serde(default)]
    banner: Option<String>,
    trophies: Vec<TrophyFile>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TrophyFile {
    slug: String,
    tier: String,
    title: String,
    description: String,
    #[serde(default = "one")]
    target: i64,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    dlc: bool,
    #[serde(default)]
    icon: Option<String>,
    #[serde(default)]
    sound: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Backup {
    version: u32,
    /// Fehlt in Version 1, dort gab es noch keine Profile.
    #[serde(default)]
    profile: Option<BackupProfile>,
    sets: Vec<SetFile>,
    playtime_seconds: HashMap<String, i64>,
    progress: Vec<BackupRow>,
    #[serde(default)]
    sessions: Vec<sessions::BackupSession>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BackupProfile {
    name: String,
    salt: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BackupRow {
    set_id: String,
    slug: String,
    current_progress: i64,
    unlocked_at: Option<i64>,
    screenshot: Option<String>,
    clip: Option<String>,
    signature: String,
}

fn one() -> i64 {
    1
}

/// Öffnet die Datenbank. Der Signaturschlüssel liegt daneben in `signing-key`.
pub fn open(path: &Path) -> Result<Connection> {
    init(Connection::open(path)?, Some(&path.with_file_name(KEY_FILE)))
}

/// Ohne `key_file` gilt der Schlüssel nur für diese Verbindung.
fn init(mut conn: Connection, key_file: Option<&Path>) -> Result<Connection> {
    conn.pragma_update(None, "temp_store", "MEMORY")?; // Der Schlüssel steht in einer Temp-Tabelle und darf nicht auf die Platte.
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", true)?;
    let tx = conn.transaction_with_behavior(Immediate)?;
    tx.execute_batch(SCHEMA)?;
    let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version < 2 {
        tx.execute_batch(SCHEMA_V2)?;
    }
    if version < 3 {
        tx.execute_batch(&SCHEMA_V3.replace("'Spieler'", &tr!("'Spieler'", "'Player'")))?;
    }
    // Innerhalb der Transaktion, damit App und platini-cli nicht gleichzeitig zwei Schlüssel anlegen.
    let key = match key_file {
        None => crate::hex_key()?,
        Some(file) => match crate::read_secret(file)? {
            Some(key) => key,
            None if version >= 4 && tx.query_row("SELECT count(*) > 0 FROM user_trophies", [], |r| r.get(0))? => {
                return Err(tr!(
                    "Der Signaturschlüssel {} fehlt oder ist beschädigt. Ohne ihn gilt der Spielstand nicht. Kopiere die Datei zurück, oder benenne platini.db um und spiele ein Backup ein.",
                    "The signing key {} is missing or damaged. Without it your progress is not valid. Copy the file back, or rename platini.db and import a backup.",
                    file.display()
                )
                .into())
            }
            None => crate::create_secret(file)?,
        },
    };
    tx.execute_batch("CREATE TEMP TABLE install_key (key TEXT NOT NULL)")?;
    tx.execute("INSERT INTO temp.install_key VALUES (?1)", [key])?;
    if version < 4 {
        sign_with_install_key(&tx)?;
        tx.execute_batch("PRAGMA user_version = 4")?;
    }
    if tx.query_row("SELECT count(*) = 0 FROM trophy_sets", [], |r| r.get(0))? {
        write_set(&tx, &parse_set(if crate::german() { SEED[0] } else { SEED[1] }, None)?)?;
    }
    tx.commit()?;
    Ok(conn)
}

/// Legt ein Set an oder aktualisiert es. Der Spielstand bleibt erhalten.
/// `assets` ist der Ordner der Bilder und Sounds samt seinem Pfad unterhalb von sets/. Gibt die Set-ID zurück.
pub fn import_set(conn: &mut Connection, json: &str, assets: Option<(&Path, &str)>) -> Result<String> {
    let set = parse_set(json, assets)?;
    let tx = conn.transaction_with_behavior(Immediate)?;
    write_set(&tx, &set)?;
    tx.commit()?;
    Ok(set.id)
}

/// Wie `import_set`, aber ohne Dateien und innerhalb einer Transaktion
pub fn import_in(tx: &Transaction, json: &str) -> Result<()> {
    write_set(tx, &parse_set(json, None)?)
}

fn parse_set(json: &str, assets: Option<(&Path, &str)>) -> Result<SetFile> {
    let mut set: SetFile = serde_json::from_str(json)?;
    check_set(&set)?;
    let files = set.trophies.iter_mut().flat_map(|t| [&mut t.icon, &mut t.sound]).chain([&mut set.banner]);
    for file in files.flatten() {
        let (folder, prefix) = assets.ok_or_else(|| tr!("Bilder und Sounds gehen nur über den Ordner sets/", "Images and sounds only work through the sets/ folder"))?;
        if !folder.join(&*file).is_file() {
            return Err(tr!("Datei '{file}' fehlt", "File '{file}' is missing").into());
        }
        crate::inside(folder, &folder.join(&*file)).and_then(|real| check_asset(&real)).map_err(|e| tr!("Datei '{file}': {e}", "File '{file}': {e}"))?;
        *file = format!("{prefix}{file}");
    }
    Ok(set)
}

/// Prüft am Dateianfang, ob der Inhalt zur Endung passt.
fn check_asset(path: &Path) -> Result<()> {
    let mut head = vec![];
    let file = File::open(path)?;
    if file.metadata()?.len() > MAX_ASSET {
        return Err(tr!("größer als {} MB", "larger than {} MB", MAX_ASSET / 1024 / 1024).into());
    }
    file.take(4096).read_to_end(&mut head)?;
    let riff = |kind: &[u8]| head.starts_with(b"RIFF") && head.get(8..12) == Some(kind);
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let valid = match extension.as_str() {
        "png" => head.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpg" | "jpeg" => head.starts_with(b"\xff\xd8\xff"),
        "webp" => riff(b"WEBP"),
        "wav" => riff(b"WAVE"),
        "ogg" => head.starts_with(b"OggS"),
        // Ohne ID3-Kopf beginnt eine MP3 mit elf gesetzten Bits.
        "mp3" => head.starts_with(b"ID3") || matches!(head[..], [0xff, b, ..] if b >= 0xe0),
        "svg" => {
            let text = String::from_utf8_lossy(&head);
            text.trim_start_matches('\u{feff}').trim_start().starts_with('<') && text.contains("<svg")
        }
        _ => false,
    };
    if valid { Ok(()) } else { Err(tr!("Der Inhalt passt nicht zur Endung", "The content does not match the file extension").into()) }
}

fn check_set(set: &SetFile) -> Result<()> {
    let is_text = |text: &str, max: usize| !text.trim().is_empty() && text.chars().count() <= max && !text.chars().any(char::is_control);
    if !is_text(&set.id, 64) || !is_text(&set.title, 200) {
        return Err(tr!("Das Set braucht eine id (höchstens 64 Zeichen) und einen title (höchstens 200)", "The set needs an id (at most 64 characters) and a title (at most 200)").into());
    }
    if !(1..=MAX_TROPHIES).contains(&set.trophies.len()) {
        return Err(tr!("Ein Set braucht 1 bis {MAX_TROPHIES} Trophäen", "A set needs 1 to {MAX_TROPHIES} trophies").into());
    }
    let mut slugs = HashSet::new();
    for t in &set.trophies {
        let problem = if !is_text(&t.slug, 64) {
            tr!("slug braucht 1 bis 64 Zeichen", "slug needs 1 to 64 characters")
        } else if !is_text(&t.title, 200) || t.description.chars().count() > 1000 {
            tr!("title braucht 1 bis 200 Zeichen, description höchstens 1000", "title needs 1 to 200 characters, description at most 1000")
        } else if !slugs.insert(&t.slug) {
            tr!("slug kommt doppelt vor", "slug appears twice")
        } else if !TIERS.contains(&t.tier.as_str()) {
            tr!("tier muss BRONZE, SILVER, GOLD oder PLATINUM sein", "tier must be BRONZE, SILVER, GOLD or PLATINUM")
        } else if !(1..=MAX_TARGET).contains(&t.target) {
            tr!("target muss zwischen 1 und 1000000000 liegen", "target must be between 1 and 1000000000")
        } else if t.tier == "PLATINUM" && (t.dlc || t.target > 1) {
            tr!("Platin darf weder dlc noch target haben", "Platinum cannot have dlc or target")
        } else {
            continue;
        };
        return Err(tr!("Trophäe '{}' ist ungültig: {problem}", "Trophy '{}' is invalid: {problem}", t.slug).into());
    }
    if set.trophies.iter().filter(|t| t.tier == "PLATINUM").count() > 1 {
        return Err(tr!("Ein Set darf nur eine Platin-Trophäe haben", "A set can only have one platinum trophy").into());
    }
    let images = set.trophies.iter().map(|t| &t.icon).chain([&set.banner]).flatten().map(|f| (f, &["png", "jpg", "jpeg", "webp", "svg"][..]));
    let sounds = set.trophies.iter().filter_map(|t| t.sound.as_ref()).map(|f| (f, &["mp3", "wav", "ogg"][..]));
    for (file, extensions) in images.chain(sounds) {
        let path = Path::new(file);
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        // Nur Pfade innerhalb des Set-Ordners: kein "..", kein absoluter Pfad, kein Laufwerk
        let inside = !file.contains(['\\', ':']) && path.components().all(|c| matches!(c, Component::Normal(_)));
        if !inside || !extensions.contains(&extension.as_str()) {
            return Err(tr!("Datei '{file}' ist nicht erlaubt (nur {} im Set-Ordner)", "File '{file}' is not allowed (only {} in the set folder)", extensions.join(", ")).into());
        }
    }
    Ok(())
}

fn write_set(tx: &Transaction, set: &SetFile) -> Result<()> {
    tx.execute(
        "INSERT INTO trophy_sets (id, title, banner) VALUES (?1, ?2, ?3)
         ON CONFLICT (id) DO UPDATE SET title = excluded.title, banner = excluded.banner",
        params![set.id, set.title, set.banner],
    )?;
    for t in &set.trophies {
        let unlock_type = if t.target > 1 { "PROGRESS" } else { "INSTANT" };
        tx.execute(
            "INSERT INTO trophies (set_id, slug, title, description, tier, unlock_type, target_value, is_hidden, is_base_game, icon, sound)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT (set_id, slug) DO UPDATE SET
               title = excluded.title, description = excluded.description, tier = excluded.tier,
               unlock_type = excluded.unlock_type, target_value = excluded.target_value,
               is_hidden = excluded.is_hidden, is_base_game = excluded.is_base_game,
               icon = excluded.icon, sound = excluded.sound",
            params![set.id, t.slug, t.title, t.description, t.tier, unlock_type, t.target, t.hidden, !t.dlc, t.icon, t.sound],
        )
        .map_err(|e| tr!("Trophäe '{}' ist ungültig: {e}", "Trophy '{}' is invalid: {e}", t.slug))?;
    }
    Ok(())
}

// Steht im offenen Quelltext: Bei Backups erkennt er Beschädigung und einfaches Editieren, keine gezielte Fälschung.
// Nur so lässt sich ein Backup auf einem anderen Rechner prüfen. Der Spielstand selbst nutzt den Schlüssel aus `signing-key`.
const BACKUP_KEY: &[u8] = b"platini-savegame-v1";

/// Eigener Schlüssel je Profil: Zeilen aus einem anderen Profil sind damit ungültig.
fn profile_key(master: &[u8], salt: &[u8]) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(master).expect("HMAC nimmt jede Schlüssellänge");
    mac.update(salt);
    mac.finalize().into_bytes().to_vec()
}

fn signing_key(conn: &Connection, salt: &[u8]) -> Result<Vec<u8>> {
    let master: String = conn.query_row("SELECT key FROM temp.install_key", [], |r| r.get(0))?;
    Ok(profile_key(master.as_bytes(), salt))
}

fn mac(key: &[u8], set_id: &str, slug: &str, progress: i64, unlocked_at: Option<i64>) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC nimmt jede Schlüssellänge");
    mac.update(format!("{:?}", (set_id, slug, progress, unlocked_at)).as_bytes());
    mac
}

/// Stellt Signaturen mit dem alten, festen Schlüssel um. Manipulierte Zeilen behalten ihre und bleiben so ungültig.
fn sign_with_install_key(tx: &Transaction) -> Result<()> {
    let mut stmt = tx.prepare(
        "SELECT u.rowid, t.set_id, t.slug, u.current_progress, u.unlocked_at, u.signature, p.salt
         FROM user_trophies u JOIN trophies t ON t.id = u.trophy_id JOIN profiles p ON p.id = u.profile_id",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let (set_id, slug, progress, unlocked_at) = (r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get(3)?, r.get(4)?);
        let (old, salt) = (r.get::<_, Vec<u8>>(5)?, r.get::<_, Vec<u8>>(6)?);
        // Vor den Profilen galt der feste Schlüssel direkt.
        if [BACKUP_KEY.to_vec(), profile_key(BACKUP_KEY, &salt)].iter().any(|k| mac(k, &set_id, &slug, progress, unlocked_at).verify_slice(&old).is_ok()) {
            let signature = mac(&signing_key(tx, &salt)?, &set_id, &slug, progress, unlocked_at).finalize().into_bytes();
            tx.execute("UPDATE user_trophies SET signature = ?2 WHERE rowid = ?1", params![r.get::<_, i64>(0)?, signature.as_slice()])?;
        }
    }
    Ok(())
}

/// Alle Trophäen mit dem Stand des aktiven Profils
fn load(conn: &Connection) -> Result<Vec<Trophy>> {
    let profile = profiles::active(conn)?;
    let key = signing_key(conn, &profile.salt)?;
    let mut stmt = conn.prepare(
        "SELECT t.*, u.current_progress, u.unlocked_at, u.notified, u.signature, u.screenshot, u.clip,
                p.trophy_id IS NOT NULL AS pinned
         FROM trophies t LEFT JOIN user_trophies u ON u.trophy_id = t.id AND u.profile_id = ?1
         LEFT JOIN pins p ON p.trophy_id = t.id AND p.profile_id = ?1 ORDER BY t.id",
    )?;
    let rows = stmt.query_map([profile.id], |r| {
        let mut t = Trophy {
            profile_id: profile.id,
            id: r.get("id")?,
            set_id: r.get("set_id")?,
            slug: r.get("slug")?,
            title: r.get("title")?,
            description: r.get("description")?,
            tier: r.get("tier")?,
            unlock_type: r.get("unlock_type")?,
            target_value: r.get("target_value")?,
            is_hidden: r.get("is_hidden")?,
            is_base_game: r.get("is_base_game")?,
            current_progress: r.get::<_, Option<i64>>("current_progress")?.unwrap_or(0),
            unlocked_at: r.get("unlocked_at")?,
            tampered: false,
            pinned: r.get("pinned")?,
            icon: r.get("icon")?,
            sound: r.get("sound")?,
            screenshot: r.get("screenshot")?,
            clip: r.get("clip")?,
            notified: r.get::<_, Option<bool>>("notified")?.unwrap_or(false),
        };
        if let Some(signature) = r.get::<_, Option<Vec<u8>>>("signature")? {
            let expected = mac(&key, &t.set_id, &t.slug, t.current_progress, t.unlocked_at);
            if expected.verify_slice(&signature).is_err() {
                (t.current_progress, t.unlocked_at, t.tampered) = (0, None, true);
            }
        }
        Ok(t)
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn save(tx: &Transaction, t: &Trophy, notified: bool) -> Result<()> {
    let salt: Vec<u8> = tx.query_row("SELECT salt FROM profiles WHERE id = ?1", [t.profile_id], |r| r.get(0))?;
    let signature = mac(&signing_key(tx, &salt)?, &t.set_id, &t.slug, t.current_progress, t.unlocked_at).finalize().into_bytes();
    tx.execute(
        "INSERT INTO user_trophies (trophy_id, current_progress, unlocked_at, notified, signature, profile_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (profile_id, trophy_id) DO UPDATE SET current_progress = excluded.current_progress,
           unlocked_at = excluded.unlocked_at, notified = excluded.notified, signature = excluded.signature",
        params![t.id, t.current_progress, t.unlocked_at, notified, signature.as_slice(), t.profile_id],
    )?;
    Ok(())
}

/// Verarbeitet ein Spiel-Event; `event_key` ist der Slug der Trophäe.
/// Gibt nur die Trophäen zurück, die genau dieser Aufruf freigeschaltet hat.
pub fn emit_event(conn: &mut Connection, set_id: &str, event_key: &str, amount: i64) -> Result<Vec<Trophy>> {
    // IMMEDIATE sperrt schon vor dem Lesen, damit parallele Prozesse keinen Fortschritt verlieren.
    let tx = conn.transaction_with_behavior(Immediate)?;
    let unlocked = emit_in(&tx, set_id, event_key, amount)?;
    tx.commit()?;
    Ok(unlocked)
}

/// Wie `emit_event`, aber innerhalb einer Transaktion. Ohne Commit ist das ein Probelauf.
pub fn emit_in(tx: &Transaction, set_id: &str, event_key: &str, amount: i64) -> Result<Vec<Trophy>> {
    if amount < 1 {
        return Err(tr!("Die Menge muss mindestens 1 sein", "The amount must be at least 1").into());
    }
    let now = now();
    let mut set: Vec<Trophy> = load(tx)?.into_iter().filter(|t| t.set_id == set_id).collect();
    let mut unlocked = vec![];

    let t = set
        .iter_mut()
        .find(|t| t.slug == event_key)
        .ok_or_else(|| tr!("Unbekanntes Event '{event_key}' im Set '{set_id}'", "Unknown event '{event_key}' in set '{set_id}'"))?;
    if t.tier == "PLATINUM" {
        return Err(tr!("Platin wird automatisch vergeben und hat kein eigenes Event", "Platinum is awarded automatically and has no event of its own").into());
    }
    if t.unlocked_at.is_none() {
        t.current_progress = t.current_progress.saturating_add(amount).min(t.target_value);
        if t.current_progress == t.target_value {
            t.unlocked_at = Some(now);
            unlocked.push(t.clone());
        }
        save(tx, t, false)?;
    }

    if let Some(p) = earned_platinum(&mut set, now) {
        save(tx, p, false)?;
        unlocked.push(p.clone());
    }
    for t in &unlocked {
        unpin(tx, t)?;
    }
    Ok(unlocked)
}

/// Vergibt Platin, sobald alle Trophäen des Grundspiels da sind.
fn earned_platinum(set: &mut [Trophy], at: i64) -> Option<&mut Trophy> {
    let mut base = set.iter().filter(|t| t.is_base_game && t.tier != "PLATINUM").peekable();
    if base.peek().is_none() || !base.all(|t| t.unlocked_at.is_some()) {
        return None;
    }
    let p = set.iter_mut().find(|t| t.tier == "PLATINUM" && t.unlocked_at.is_none())?;
    (p.current_progress, p.unlocked_at) = (p.target_value, Some(at));
    Some(p)
}

/// Stand einer Trophäe, wie ihn das Spiel selbst führt. Eine Zeit in der Zukunft heißt: gerade eben.
#[derive(Clone, PartialEq, Debug)]
pub struct Earned {
    pub slug: String,
    pub progress: i64,
    pub unlocked_at: Option<i64>,
}

/// Übernimmt den Stand aus dem Spiel. Fortschritt geht dabei nie zurück.
/// Was vor `quiet_before` geschafft wurde, gilt schon als gemeldet.
pub fn sync(conn: &mut Connection, set_id: &str, stand: &[Earned], quiet_before: i64) -> Result<()> {
    let tx = conn.transaction_with_behavior(Immediate)?;
    let now = now();
    let stand: HashMap<&str, &Earned> = stand.iter().map(|e| (e.slug.as_str(), e)).collect();
    let mut set: Vec<Trophy> = load(&tx)?.into_iter().filter(|t| t.set_id == set_id).collect();
    for t in set.iter_mut().filter(|t| t.unlocked_at.is_none()) {
        let Some(e) = stand.get(t.slug.as_str()) else { continue };
        let progress = if e.unlocked_at.is_some() { t.target_value } else { e.progress.min(t.target_value - 1).max(t.current_progress) };
        if progress == t.current_progress && e.unlocked_at.is_none() {
            continue;
        }
        (t.current_progress, t.unlocked_at) = (progress, e.unlocked_at.map(|at| at.min(now)));
        save(&tx, t, t.unlocked_at.is_some_and(|at| at < quiet_before))?;
        if t.unlocked_at.is_some() {
            unpin(&tx, t)?;
        }
    }
    let last = set.iter().filter(|t| t.is_base_game).filter_map(|t| t.unlocked_at).max().unwrap_or(now);
    if let Some(p) = earned_platinum(&mut set, last) {
        save(&tx, p, last < quiet_before)?;
        unpin(&tx, p)?;
    }
    tx.commit()?;
    Ok(())
}

fn unpin(conn: &Connection, t: &Trophy) -> Result<()> {
    conn.execute("DELETE FROM pins WHERE profile_id = ?1 AND trophy_id = ?2", [t.profile_id, t.id])?;
    Ok(())
}

/// Schaltet eine Trophäe unabhängig vom bisherigen Fortschritt frei.
pub fn unlock(conn: &mut Connection, set_id: &str, slug: &str) -> Result<Vec<Trophy>> {
    emit_event(conn, set_id, slug, i64::MAX)
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Holt alle noch nicht gemeldeten Freischaltungen genau einmal ab, Platin zuletzt.
pub fn take_unlocks(conn: &mut Connection) -> Result<Vec<Trophy>> {
    let tx = conn.transaction_with_behavior(Immediate)?;
    let mut new: Vec<Trophy> = load(&tx)?.into_iter().filter(|t| t.unlocked_at.is_some() && !t.notified).collect();
    for t in &new {
        tx.execute("UPDATE user_trophies SET notified = 1 WHERE profile_id = ?1 AND trophy_id = ?2", [t.profile_id, t.id])?;
    }
    tx.commit()?;
    new.sort_by_key(|t| (t.unlocked_at, t.tier == "PLATINUM"));
    Ok(new)
}

/// Löscht den Fortschritt eines Sets im aktiven Profil. Gespeicherte Screenshots bleiben als Dateien liegen.
pub fn reset_set(conn: &Connection, set_id: &str) -> Result<()> {
    set_exists(conn, set_id)?;
    conn.execute(
        "DELETE FROM user_trophies WHERE profile_id = ?1 AND trophy_id IN (SELECT id FROM trophies WHERE set_id = ?2)",
        params![profiles::active(conn)?.id, set_id],
    )?;
    Ok(())
}

pub fn set_exists(conn: &Connection, set_id: &str) -> Result<()> {
    match conn.query_row("SELECT count(*) FROM trophy_sets WHERE id = ?1", [set_id], |r| r.get(0))? {
        0 => Err(tr!("Unbekanntes Set '{set_id}'", "Unknown set '{set_id}'").into()),
        _ => Ok(()),
    }
}

/// Das Spiel meldet gespielte Sekunden, Platini zählt sie nur zusammen.
pub fn add_playtime(conn: &Connection, set_id: &str, seconds: i64) -> Result<()> {
    if !(1..=86_400).contains(&seconds) {
        return Err(tr!("seconds muss zwischen 1 und 86400 liegen", "seconds must be between 1 and 86400").into());
    }
    set_exists(conn, set_id)?;
    conn.execute(
        "INSERT INTO playtime (profile_id, set_id, seconds) VALUES (?1, ?2, ?3)
         ON CONFLICT (profile_id, set_id) DO UPDATE SET seconds = seconds + excluded.seconds",
        params![profiles::active(conn)?.id, set_id, seconds],
    )?;
    Ok(())
}

pub fn set_pinned(conn: &mut Connection, trophy_id: i64, pinned: bool) -> Result<()> {
    let tx = conn.transaction_with_behavior(Immediate)?;
    let trophies = load(&tx)?;
    let trophy = trophies.iter().find(|t| t.id == trophy_id).ok_or_else(|| tr!("Unbekannte Trophäe", "Unknown trophy"))?;
    if pinned {
        if trophy.unlocked_at.is_some() {
            return Err(tr!("Verdiente Trophäen lassen sich nicht anpinnen", "Earned trophies cannot be pinned").into());
        }
        if !trophy.pinned && trophies.iter().filter(|t| t.pinned).count() >= MAX_PINS {
            return Err(tr!("Es lassen sich höchstens {MAX_PINS} Trophäen anpinnen", "At most {MAX_PINS} trophies can be pinned").into());
        }
        tx.execute("INSERT OR IGNORE INTO pins (profile_id, trophy_id) VALUES (?1, ?2)", [trophy.profile_id, trophy.id])?;
    } else {
        unpin(&tx, trophy)?;
    }
    Ok(tx.commit()?)
}

/// Eine einzelne Trophäe ohne Spoiler-Schutz
pub fn reveal(conn: &Connection, trophy_id: i64) -> Result<Trophy> {
    load(conn)?.into_iter().find(|t| t.id == trophy_id).ok_or_else(|| tr!("Unbekannte Trophäe", "Unknown trophy").into())
}

pub fn set_screenshot(conn: &Connection, t: &Trophy, file: &str) -> Result<()> {
    conn.execute("UPDATE user_trophies SET screenshot = ?3 WHERE profile_id = ?1 AND trophy_id = ?2", params![t.profile_id, t.id, file])?;
    Ok(())
}

pub fn set_clip(conn: &Connection, t: &Trophy, file: &str) -> Result<()> {
    conn.execute("UPDATE user_trophies SET clip = ?3 WHERE profile_id = ?1 AND trophy_id = ?2", params![t.profile_id, t.id, file])?;
    Ok(())
}

pub fn settings(conn: &Connection) -> Result<Settings> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut map = serde_json::Map::new();
    for row in rows {
        let (key, value) = row?;
        map.insert(key, serde_json::from_str(&value)?);
    }
    Ok(serde_json::from_value(map.into())?)
}

/// Ändert nur die übergebenen Einstellungen und gibt den neuen Gesamtstand zurück, ohne ihn zu speichern.
pub fn merge_settings(old: &Settings, patch: serde_json::Map<String, serde_json::Value>) -> Result<Settings> {
    let mut map = serde_json::to_value(old)?;
    map.as_object_mut().expect("Settings ist ein Objekt").extend(patch);
    let mut new: Settings = serde_json::from_value(map)?;
    if new.watcher_folders != old.watcher_folders {
        new.watcher_folders = new.watcher_folders.iter().map(|f| crate::watchers::check_folder(f)).collect::<Result<_>>()?;
        new.watcher_folders.sort();
        new.watcher_folders.dedup();
    }
    if new.port < 1024 {
        return Err(tr!("Der Port muss zwischen 1024 und 65535 liegen", "The port must be between 1024 and 65535").into());
    }
    if !new.hotkey_main.is_empty() && new.hotkey_main.eq_ignore_ascii_case(&new.hotkey_hud) {
        return Err(tr!("Beide Tastenkürzel sind gleich", "Both shortcuts are the same").into());
    }
    Ok(new)
}

pub fn save_settings(conn: &mut Connection, settings: &Settings) -> Result<()> {
    let tx = conn.transaction_with_behavior(Immediate)?;
    for (key, value) in serde_json::to_value(settings)?.as_object().expect("Settings ist ein Objekt") {
        tx.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value.to_string()],
        )?;
    }
    Ok(tx.commit()?)
}

/// Sets, Spielzeit und Fortschritt des aktiven Profils als JSON; Einträge mit ungültiger Signatur bleiben draußen.
pub fn export_backup(conn: &Connection) -> Result<String> {
    let profile = profiles::active(conn)?;
    let key = profile_key(BACKUP_KEY, &profile.salt);
    let state = state(conn)?;
    let trophies = load(conn)?;
    let sets = state.sets.iter().map(|set| SetFile {
        id: set.id.clone(),
        title: set.title.clone(),
        banner: set.banner.clone(),
        trophies: trophies.iter().filter(|t| t.set_id == set.id).map(|t| TrophyFile {
            slug: t.slug.clone(),
            tier: t.tier.clone(),
            title: t.title.clone(),
            description: t.description.clone(),
            target: t.target_value,
            hidden: t.is_hidden,
            dlc: !t.is_base_game,
            icon: t.icon.clone(),
            sound: t.sound.clone(),
        }).collect(),
    }).collect();
    let progress = trophies.iter().filter(|t| t.current_progress > 0).map(|t| BackupRow {
        set_id: t.set_id.clone(),
        slug: t.slug.clone(),
        current_progress: t.current_progress,
        unlocked_at: t.unlocked_at,
        screenshot: t.screenshot.clone(),
        clip: t.clip.clone(),
        signature: hex(&mac(&key, &t.set_id, &t.slug, t.current_progress, t.unlocked_at).finalize().into_bytes()),
    }).collect();
    let backup = Backup {
        version: 2,
        profile: Some(BackupProfile { name: profile.name, salt: hex(&profile.salt) }),
        sets,
        playtime_seconds: reported_playtime(conn, profile.id)?,
        progress,
        sessions: sessions::export(conn, profile.id)?,
    };
    Ok(serde_json::to_string_pretty(&backup)?)
}

/// Vom Spiel selbst gemeldete Sekunden je Set
fn reported_playtime(conn: &Connection, profile_id: i64) -> Result<HashMap<String, i64>> {
    let mut stmt = conn.prepare("SELECT set_id, seconds FROM playtime WHERE profile_id = ?1")?;
    let rows = stmt.query_map([profile_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Führt ein Backup mit dem Spielstand des aktiven Profils zusammen: Fortschritt wächst dabei nur, vorhandene Sets bleiben, wie sie sind.
/// Gibt den Profilnamen aus dem Backup und die Zahl der übernommenen Trophäen zurück.
pub fn import_backup(conn: &mut Connection, json: &str) -> Result<(String, usize)> {
    let backup: Backup = serde_json::from_str(json)?;
    let (source, key) = match (backup.version, &backup.profile) {
        (1, None) => (tr!("Spieler", "Player").to_string(), BACKUP_KEY.to_vec()),
        (2, Some(p)) => (p.name.clone(), profile_key(BACKUP_KEY, &unhex(&p.salt)?)),
        _ => return Err(tr!("Backup-Version {} wird nicht unterstützt", "Backup version {} is not supported", backup.version).into()),
    };
    let tx = conn.transaction_with_behavior(Immediate)?;
    let profile_id = profiles::active(&tx)?.id;
    for set in &backup.sets {
        check_set(set)?;
        if set_exists(&tx, &set.id).is_err() {
            write_set(&tx, set)?;
        }
    }
    for (set_id, seconds) in &backup.playtime_seconds {
        if !(0..=MAX_SECONDS).contains(seconds) {
            return Err(tr!("Die Spielzeit von '{set_id}' im Backup ist ungültig, nichts übernommen", "The playtime of '{set_id}' in the backup is invalid, nothing was imported").into());
        }
        tx.execute(
            "INSERT INTO playtime (profile_id, set_id, seconds) VALUES (?1, ?2, ?3)
             ON CONFLICT (profile_id, set_id) DO UPDATE SET seconds = max(seconds, excluded.seconds)",
            params![profile_id, set_id, seconds],
        )?;
    }
    sessions::import(&tx, profile_id, &backup.sessions)?;
    let mut trophies = load(&tx)?;
    let mut restored = 0;
    for row in &backup.progress {
        if hex(&mac(&key, &row.set_id, &row.slug, row.current_progress, row.unlocked_at).finalize().into_bytes()) != row.signature {
            return Err(tr!("Der Eintrag '{}' im Backup wurde verändert, nichts übernommen", "The entry '{}' in the backup was modified, nothing was imported", row.slug).into());
        }
        let valid = |file: &Option<String>, extension| file.as_ref().is_none_or(|f| capture::is_capture_name(f, extension));
        if !valid(&row.screenshot, ".png") || !valid(&row.clip, ".mp4") {
            return Err(tr!("Der Eintrag '{}' im Backup hat einen ungültigen Dateinamen, nichts übernommen", "The entry '{}' in the backup has an invalid file name, nothing was imported", row.slug).into());
        }
        let Some(t) = trophies.iter_mut().find(|t| t.set_id == row.set_id && t.slug == row.slug) else { continue };
        if t.unlocked_at.is_some() || (row.unlocked_at.is_none() && row.current_progress <= t.current_progress) {
            continue;
        }
        (t.current_progress, t.unlocked_at) = (row.current_progress.clamp(0, t.target_value), row.unlocked_at);
        save(&tx, t, true)?;
        tx.execute("UPDATE user_trophies SET screenshot = ?3, clip = ?4 WHERE profile_id = ?1 AND trophy_id = ?2", params![profile_id, t.id, row.screenshot, row.clip])?;
        if t.unlocked_at.is_some() {
            unpin(&tx, t)?;
        }
        restored += 1;
    }
    tx.commit()?;
    Ok((source, restored))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Result<Vec<u8>> {
    let digits: Option<Vec<u8>> = text.chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect();
    Ok(digits.filter(|d| d.len() % 2 == 0).ok_or_else(|| tr!("Ungültiger Hexwert im Backup", "Invalid hex value in the backup"))?.chunks(2).map(|c| c[0] << 4 | c[1]).collect())
}

/// Alle Sets und das Profil; Titel, Beschreibung, Bild und Sound offener versteckter Trophäen sind maskiert.
pub fn state(conn: &Connection) -> Result<State> {
    let mut trophies = load(conn)?;
    let unlocked = || trophies.iter().filter(|t| t.unlocked_at.is_some());
    let points = unlocked().map(|t| points(&t.tier)).sum();
    let earned = TIERS.iter().map(|tier| (tier.to_string(), unlocked().filter(|t| t.tier == *tier).count())).collect();
    for t in trophies.iter_mut().filter(|t| t.is_hidden && t.unlocked_at.is_none()) {
        t.title = tr!("Versteckte Trophäe", "Hidden trophy");
        t.description = tr!("Spiele weiter, um mehr zu erfahren.", "Keep playing to find out more.");
        (t.icon, t.sound) = (None, None);
    }
    let profile = profiles::active(conn)?;
    let games = sessions::games(conn)?;
    let reported = reported_playtime(conn, profile.id)?;
    let mut stmt = conn.prepare("SELECT id, title, banner FROM trophy_sets ORDER BY rowid")?;
    let mut sets = stmt
        .query_map([], |r| {
            Ok(TrophySet { id: r.get(0)?, title: r.get(1)?, banner: r.get(2)?, playtime_seconds: 0, trophies: vec![] })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for set in &mut sets {
        set.trophies = trophies.iter().filter(|t| t.set_id == set.id).cloned().collect();
        // Beide Quellen messen dieselbe Zeit, addieren würde doppelt zählen.
        let tracked = games.iter().filter(|g| g.set_id.as_ref() == Some(&set.id)).map(|g| g.seconds).sum();
        set.playtime_seconds = reported.get(&set.id).copied().unwrap_or(0).max(tracked);
    }
    let (level, level_points, level_target) = level(points);
    let profile = Profile { id: profile.id, player_name: profile.name, points, level, level_points, level_target, rank: rank(level), earned };
    Ok(State { sets, profile, profiles: profiles::list(conn)?, games })
}

/// Stern neben dem Level
fn rank(level: i64) -> &'static str {
    match level {
        ..=299 => "BRONZE",
        300..=599 => "SILVER",
        600..=998 => "GOLD",
        _ => "PLATINUM",
    }
}

fn points(tier: &str) -> i64 {
    match tier {
        "PLATINUM" => 300,
        "GOLD" => 90,
        "SILVER" => 30,
        _ => 15,
    }
}

/// Stufenkurve: (Level, Punkte im Level, Punkte bis zum nächsten Level).
fn level(mut points: i64) -> (i64, i64, i64) {
    let mut level = 1;
    loop {
        let step = match level / 100 {
            0 => 60,
            1 => 90,
            n => (n - 1) * 450,
        };
        if points < step || level == 999 {
            return (level, points.min(step), step);
        }
        points -= step;
        level += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Connection {
        init(Connection::open_in_memory().unwrap(), None).unwrap()
    }

    fn get(conn: &Connection, slug: &str) -> Trophy {
        load(conn).unwrap().into_iter().find(|t| t.slug == slug).unwrap()
    }

    fn slugs(unlocked: &[Trophy]) -> Vec<&str> {
        unlocked.iter().map(|t| t.slug.as_str()).collect()
    }

    /// Schaltet alle Basis-Trophäen außer `except` frei.
    fn unlock_base(conn: &mut Connection, except: &str) {
        for t in load(conn).unwrap() {
            if t.is_base_game && t.tier != "PLATINUM" && t.slug != except {
                emit_event(conn, DEMO_SET, &t.slug, t.target_value).unwrap();
            }
        }
    }

    #[test]
    fn both_demo_sets_differ_only_in_their_texts() {
        let rules = |json| {
            let set = parse_set(json, None).unwrap();
            (set.id, set.trophies.into_iter().map(|t| (t.slug, t.tier, t.target, t.hidden)).collect::<Vec<_>>())
        };
        assert_eq!(rules(SEED[0]), rules(SEED[1]));
    }

    #[test]
    fn seed_has_required_trophies() {
        let all = load(&db()).unwrap();
        let count = |tier| all.iter().filter(|t| t.tier == tier).count();
        assert_eq!([count("PLATINUM"), count("GOLD"), count("SILVER"), count("BRONZE")], [1, 2, 4, 8]);
        assert!(all.iter().filter(|t| t.is_hidden).count() >= 2);
        assert_eq!(all.iter().filter(|t| t.unlock_type == "PROGRESS").count(), 3);
    }

    #[test]
    fn progress_increments_and_unlocks_at_target() {
        let mut c = db();
        assert!(emit_event(&mut c, DEMO_SET, "all_planets", 5).unwrap().is_empty());
        assert_eq!(get(&c, "all_planets").current_progress, 5);
        let unlocked = emit_event(&mut c, DEMO_SET, "all_planets", i64::MAX).unwrap();
        assert_eq!(slugs(&unlocked), ["all_planets"]);
        assert_eq!(get(&c, "all_planets").current_progress, 12);
    }

    #[test]
    fn repeated_events_unlock_and_notify_once() {
        let mut c = db();
        assert_eq!(emit_event(&mut c, DEMO_SET, "photo", 1).unwrap().len(), 1);
        assert_eq!(take_unlocks(&mut c).unwrap().len(), 1);
        assert!(emit_event(&mut c, DEMO_SET, "photo", 1).unwrap().is_empty());
        assert!(take_unlocks(&mut c).unwrap().is_empty());
    }

    #[test]
    fn invalid_events_are_rejected() {
        let mut c = db();
        assert!(emit_event(&mut c, DEMO_SET, "platinum", 1).is_err());
        assert!(emit_event(&mut c, DEMO_SET, "unknown", 1).is_err());
        assert!(emit_event(&mut c, "unknown", "photo", 1).is_err());
        assert!(emit_event(&mut c, DEMO_SET, "defeat_100", -1).is_err());
    }

    #[test]
    fn hidden_trophies_are_masked_until_unlocked() {
        let mut c = db();
        let json = |c: &Connection| serde_json::to_string(&state(c).unwrap()).unwrap();
        assert!(!json(&c).contains("Hinter der Wand") && !json(&c).contains("verborgene Werkstatt"));
        emit_event(&mut c, DEMO_SET, "secret_room", 1).unwrap();
        assert!(json(&c).contains("Hinter der Wand") && json(&c).contains("verborgene Werkstatt"));
    }

    #[test]
    fn platinum_unlocks_with_last_base_trophy() {
        let mut c = db();
        unlock_base(&mut c, "photo");
        assert!(get(&c, "platinum").unlocked_at.is_none());
        assert_eq!(slugs(&emit_event(&mut c, DEMO_SET, "photo", 1).unwrap()), ["photo", "platinum"]);
        assert_eq!(take_unlocks(&mut c).unwrap().last().unwrap().slug, "platinum");
        let s = state(&c).unwrap();
        assert_eq!((s.profile.points, s.profile.level), (720, 13));
        assert_eq!(s.profile.earned["PLATINUM"], 1);
    }

    #[test]
    fn dlc_does_not_block_platinum() {
        let mut c = db();
        let dlc = r#"{"id":"demo","title":"Demo","trophies":[
            {"slug":"dlc_boss","tier":"GOLD","title":"DLC","description":"","dlc":true}]}"#;
        import_set(&mut c, dlc, None).unwrap();
        unlock_base(&mut c, "");
        assert!(get(&c, "platinum").unlocked_at.is_some());
        assert!(get(&c, "dlc_boss").unlocked_at.is_none());
        assert_eq!(slugs(&emit_event(&mut c, DEMO_SET, "dlc_boss", 1).unwrap()), ["dlc_boss"]);
    }

    #[test]
    fn manipulated_rows_do_not_count() {
        let mut c = db();
        emit_event(&mut c, DEMO_SET, "defeat_100", 1).unwrap();
        c.execute("UPDATE user_trophies SET current_progress = 100, unlocked_at = 1", []).unwrap();
        let t = get(&c, "defeat_100");
        assert!(t.tampered && t.unlocked_at.is_none() && t.current_progress == 0);
        assert!(take_unlocks(&mut c).unwrap().is_empty());
        unlock_base(&mut c, "defeat_100");
        assert!(get(&c, "platinum").unlocked_at.is_none());
    }

    #[test]
    fn reimport_keeps_progress() {
        let mut c = db();
        emit_event(&mut c, DEMO_SET, "defeat_100", 7).unwrap();
        import_set(&mut c, include_str!("../seed.json"), None).unwrap();
        assert_eq!(get(&c, "defeat_100").current_progress, 7);
    }

    #[test]
    fn invalid_import_names_trophy_and_changes_nothing() {
        let mut c = db();
        let bad = r#"{"id":"neu","title":"Neu","trophies":[
            {"slug":"holz","tier":"HOLZ","title":"","description":""}]}"#;
        assert!(import_set(&mut c, bad, None).unwrap_err().to_string().contains("'holz'"));
        assert_eq!(state(&c).unwrap().sets.len(), 1);
    }

    #[test]
    fn parallel_connections_lose_no_progress() {
        let dir = std::env::temp_dir().join(format!("platini-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.db");
        open(&path).unwrap();
        let unlocks: usize = std::thread::scope(|s| {
            let threads: Vec<_> = (0..5)
                .map(|_| {
                    s.spawn(|| {
                        let mut c = open(&path).unwrap();
                        (0..21).map(|_| emit_event(&mut c, DEMO_SET, "defeat_100", 1).unwrap().len()).sum::<usize>()
                    })
                })
                .collect();
            threads.into_iter().map(|t| t.join().unwrap()).sum()
        });
        assert_eq!(unlocks, 1);
        assert_eq!(get(&open(&path).unwrap(), "defeat_100").current_progress, 100);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn level_covers_1_to_999_without_gaps() {
        let (mut points, mut previous_step) = (0, 0);
        for expected in 1..999 {
            let (current, into, step) = level(points);
            assert_eq!((current, into), (expected, 0));
            assert_eq!(level(points + step - 1).0, expected);
            assert!(step >= previous_step, "Die Kurve muss steigen");
            (points, previous_step) = (points + step, step);
        }
        assert_eq!(level(points).0, 999);
        assert_eq!([1, 299, 300, 599, 600, 998, 999].map(rank), ["BRONZE", "BRONZE", "SILVER", "SILVER", "GOLD", "GOLD", "PLATINUM"]);
    }

    #[test]
    fn level_counts_all_sets() {
        let mut c = db();
        import_set(&mut c, r#"{"id":"b","title":"B","trophies":[{"slug":"x","tier":"GOLD","title":"X","description":""}]}"#, None).unwrap();
        emit_event(&mut c, DEMO_SET, "photo", 1).unwrap();
        emit_event(&mut c, "b", "x", 1).unwrap();
        assert_eq!(state(&c).unwrap().profile.points, 105);
    }

    #[test]
    fn at_most_five_open_trophies_can_be_pinned() {
        let mut c = db();
        let ids: Vec<i64> = load(&c).unwrap().iter().map(|t| t.id).collect();
        for id in &ids[1..6] {
            set_pinned(&mut c, *id, true).unwrap();
        }
        set_pinned(&mut c, ids[1], true).unwrap();
        assert!(set_pinned(&mut c, ids[6], true).is_err());
        // Freischalten löst den Pin und macht Platz.
        emit_event(&mut c, DEMO_SET, "final_boss", 1).unwrap();
        set_pinned(&mut c, ids[6], true).unwrap();
        assert!(set_pinned(&mut c, ids[1], true).is_err(), "verdiente Trophäe");
        set_pinned(&mut c, ids[2], false).unwrap();
        assert_eq!(load(&c).unwrap().iter().filter(|t| t.pinned).count(), 4);
    }

    #[test]
    fn reveal_shows_hidden_trophy_but_state_stays_masked() {
        let c = db();
        let id = get(&c, "secret_room").id;
        assert_eq!(reveal(&c, id).unwrap().title, "Hinter der Wand");
        assert!(!serde_json::to_string(&state(&c).unwrap()).unwrap().contains("Hinter der Wand"));
    }

    #[test]
    fn settings_are_patched_and_checked() {
        let mut c = db();
        let patch = |json: &str| serde_json::from_str(json).unwrap();
        let new = merge_settings(&settings(&c).unwrap(), patch(r#"{"port":50000}"#)).unwrap();
        save_settings(&mut c, &new).unwrap();
        let s = settings(&c).unwrap();
        assert_eq!((s.port, s.hotkey_main.as_str()), (50000, "Alt+P"));
        for bad in [r#"{"port":80}"#, r#"{"port":70000}"#, r#"{"watcher_folders":["gibt/es/nicht"]}"#, r#"{"hotkey_hud":"alt+p"}"#, r#"{"foo":1}"#] {
            assert!(merge_settings(&s, patch(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn backup_restores_and_never_reduces_progress() {
        let mut old = db();
        emit_event(&mut old, DEMO_SET, "defeat_100", 40).unwrap();
        emit_event(&mut old, DEMO_SET, "photo", 1).unwrap();
        add_playtime(&old, DEMO_SET, 90).unwrap();
        import_set(&mut old, r#"{"id":"b","title":"B","trophies":[{"slug":"x","tier":"GOLD","title":"X","description":""}]}"#, None).unwrap();
        let backup = export_backup(&old).unwrap();

        let mut new = db();
        emit_event(&mut new, DEMO_SET, "defeat_100", 60).unwrap();
        assert_eq!(import_backup(&mut new, &backup).unwrap(), ("Spieler".into(), 1));
        assert_eq!(get(&new, "defeat_100").current_progress, 60);
        assert!(get(&new, "photo").unlocked_at.is_some());
        assert_eq!(state(&new).unwrap().sets.len(), 2);
        assert!(take_unlocks(&mut new).unwrap().is_empty(), "alte Trophäen melden sich nicht erneut");

        let forged = backup.replace("\"current_progress\": 40", "\"current_progress\": 99");
        assert_ne!(forged, backup);
        let mut other = db();
        assert!(import_backup(&mut other, &forged).is_err());
        assert_eq!(state(&other).unwrap().sets.len(), 1);
    }

    #[test]
    fn backups_from_before_profiles_still_work() {
        let signature = hex(&mac(BACKUP_KEY, DEMO_SET, "photo", 1, Some(5)).finalize().into_bytes());
        let json = format!(
            r#"{{"version":1,"sets":[],"playtime_seconds":{{"demo":60}},"progress":[{{"set_id":"demo","slug":"photo","current_progress":1,"unlocked_at":5,"screenshot":null,"clip":null,"signature":"{signature}"}}]}}"#
        );
        let mut c = db();
        assert_eq!(import_backup(&mut c, &json).unwrap().1, 1);
        assert_eq!((get(&c, "photo").unlocked_at, get(&c, "photo").tampered), (Some(5), false));
        assert!(import_backup(&mut db(), &json.replace("\"screenshot\":null", r#""screenshot":"../x.png""#)).is_err());
    }

    #[test]
    fn version_1_database_is_upgraded_with_progress() {
        let path = crate::test_dir("upgrade").join("t.db");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        conn.execute_batch("INSERT INTO trophy_sets VALUES ('demo', 'Alt');
            INSERT INTO trophies VALUES (1, 'demo', 'photo', 'Foto', '', 'BRONZE', 'INSTANT', 1, 0, 1), (2, 'demo', 'x', 'X', '', 'BRONZE', 'INSTANT', 1, 0, 1);
            INSERT INTO user_trophies VALUES (2, 1, 5, 1, x'00');").unwrap();
        conn.execute("INSERT INTO user_trophies VALUES (1, 1, 5, 1, ?1)", [mac(BACKUP_KEY, "demo", "photo", 1, Some(5)).finalize().into_bytes().as_slice()]).unwrap();
        drop(conn);
        drop(open(&path).unwrap());
        let conn = open(&path).unwrap();
        assert_eq!(get(&conn, "photo").unlocked_at, Some(5));
        assert!(get(&conn, "x").tampered, "Manipuliertes darf durch die Umstellung nicht gültig werden");
    }

    #[test]
    fn the_public_key_cannot_sign_a_save() {
        let path = crate::test_dir("key").join("t.db");
        let mut conn = open(&path).unwrap();
        emit_event(&mut conn, DEMO_SET, "photo", 1).unwrap();
        let photo = get(&conn, "photo");
        // Wer den Quelltext kennt und die Datenbank ändert, kann trotzdem nicht gültig signieren.
        let salt = profiles::active(&conn).unwrap().salt;
        for key in [BACKUP_KEY.to_vec(), profile_key(BACKUP_KEY, &salt)] {
            let forged = mac(&key, DEMO_SET, "photo", 1, photo.unlocked_at).finalize().into_bytes();
            conn.execute("UPDATE user_trophies SET signature = ?1", [forged.as_slice()]).unwrap();
            assert!(get(&conn, "photo").tampered);
            drop(conn);
            conn = open(&path).unwrap();
            assert!(get(&conn, "photo").tampered, "erneutes Öffnen darf nicht nachsignieren");
        }
        // Ohne Schlüssel startet Platini nicht, statt still alles für ungültig zu erklären.
        let key_file = path.with_file_name(KEY_FILE);
        let key = std::fs::read(&key_file).unwrap();
        std::fs::remove_file(&key_file).unwrap();
        assert!(open(&path).unwrap_err().to_string().contains("Signaturschlüssel"));
        assert!(!key_file.exists());
        std::fs::write(&key_file, key).unwrap();
        assert!(open(&path).is_ok());
    }

    #[test]
    fn asset_content_must_match_the_extension() {
        let dir = crate::test_dir("assets");
        for (name, content, valid) in [
            ("a.png", &b"\x89PNG\r\n\x1a\n"[..], true), ("b.png", b"<svg>", false), ("a.jpg", b"\xff\xd8\xff\xe0", true), ("b.jpg", b"", false),
            ("a.webp", b"RIFF0000WEBP", true), ("b.webp", b"RIFF0000WAVE", false), ("a.wav", b"RIFF0000WAVE", true), ("a.ogg", b"OggS", true),
            ("a.mp3", b"\xff\xfb", true), ("b.mp3", b"\xff", false), ("a.svg", b"<?xml version='1.0'?><svg/>", true), ("b.svg", b"MZ<svg", false), ("a.exe", b"MZ", false),
        ] {
            std::fs::write(dir.join(name), content).unwrap();
            assert_eq!(check_asset(&dir.join(name)).is_ok(), valid, "{name}");
        }
    }

    #[test]
    fn level_curve() {
        assert_eq!(level(0), (1, 0, 60));
        assert_eq!(level(60), (2, 0, 60));
        assert_eq!(level(99 * 60 + 90), (101, 0, 90));
        assert_eq!(level(i64::MAX).0, 999);
    }
}
