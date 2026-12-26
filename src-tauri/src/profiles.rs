//! Lokale Spieler. Genau ein Profil ist aktiv; der ganze Kern liest und schreibt nur dessen Spielstand.
use crate::trophies::Result;
use rusqlite::{params, Connection, TransactionBehavior::Immediate};
use serde::Serialize;

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Profile {
    pub id: i64,
    pub name: String,
    pub active: bool,
    /// Zufallswert, aus dem der Signaturschlüssel des Profils entsteht
    #[serde(skip)]
    pub salt: Vec<u8>,
}

pub fn list(conn: &Connection) -> Result<Vec<Profile>> {
    let mut stmt = conn.prepare("SELECT id, name, active, salt FROM profiles ORDER BY id")?;
    let rows = stmt.query_map([], |r| Ok(Profile { id: r.get(0)?, name: r.get(1)?, active: r.get(2)?, salt: r.get(3)? }))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn active(conn: &Connection) -> Result<Profile> {
    list(conn)?.into_iter().find(|p| p.active).ok_or_else(|| tr!("Kein aktives Profil", "No active profile").into())
}

/// Findet ein Profil über seinen Namen.
pub fn find(conn: &Connection, name: &str) -> Result<Profile> {
    list(conn)?.into_iter().find(|p| p.name == name).ok_or_else(|| tr!("Unbekanntes Profil '{name}'", "Unknown profile '{name}'").into())
}

pub fn new_salt() -> Result<[u8; 16]> {
    let mut salt = [0; 16];
    getrandom::fill(&mut salt).map_err(|e| e.to_string())?;
    Ok(salt)
}

fn check_name(conn: &Connection, name: &str, own_id: Option<i64>) -> Result<String> {
    let name = name.trim();
    if !(1..=32).contains(&name.chars().count()) || name.chars().any(char::is_control) {
        return Err(tr!("Der Profilname braucht 1 bis 32 Zeichen", "The profile name needs 1 to 32 characters").into());
    }
    if list(conn)?.iter().any(|p| Some(p.id) != own_id && p.name.to_lowercase() == name.to_lowercase()) {
        return Err(tr!("Das Profil '{name}' gibt es schon", "The profile '{name}' already exists").into());
    }
    Ok(name.to_string())
}

/// Legt ein leeres Profil an, ohne es zu aktivieren.
pub fn create(conn: &mut Connection, name: &str) -> Result<i64> {
    let tx = conn.transaction_with_behavior(Immediate)?;
    let name = check_name(&tx, name, None)?;
    tx.execute("INSERT INTO profiles (name, salt) VALUES (?1, ?2)", params![name, new_salt()?.as_slice()])?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    Ok(id)
}

pub fn rename(conn: &mut Connection, id: i64, name: &str) -> Result<()> {
    let tx = conn.transaction_with_behavior(Immediate)?;
    let name = check_name(&tx, name, Some(id))?;
    tx.execute("UPDATE profiles SET name = ?2 WHERE id = ?1", params![id, name])?;
    Ok(tx.commit()?)
}

pub fn switch(conn: &mut Connection, id: i64) -> Result<()> {
    let tx = conn.transaction_with_behavior(Immediate)?;
    tx.execute("UPDATE profiles SET active = 0 WHERE active = 1", [])?;
    if tx.execute("UPDATE profiles SET active = 1 WHERE id = ?1", [id])? == 0 {
        return Err(tr!("Unbekanntes Profil", "Unknown profile").into());
    }
    Ok(tx.commit()?)
}

/// Löscht ein Profil samt Spielstand. Das aktive bleibt geschützt, also gibt es immer mindestens eines.
pub fn delete(conn: &mut Connection, id: i64) -> Result<()> {
    let tx = conn.transaction_with_behavior(Immediate)?;
    if active(&tx)?.id == id {
        return Err(tr!("Das aktive Profil lässt sich nicht löschen, wechsle zuerst zu einem anderen", "The active profile cannot be deleted, switch to another one first").into());
    }
    if tx.execute("DELETE FROM profiles WHERE id = ?1", [id])? == 0 {
        return Err(tr!("Unbekanntes Profil", "Unknown profile").into());
    }
    Ok(tx.commit()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{sessions, test_dir, trophies};

    #[test]
    fn profiles_share_nothing() {
        let mut c = trophies::open(&test_dir("profile").join("t.db")).unwrap();
        let first = active(&c).unwrap().id;
        let trophy = |c: &Connection, slug: &str| trophies::state(c).unwrap().sets.remove(0).trophies.into_iter().find(|t| t.slug == slug).unwrap();
        trophies::emit_event(&mut c, "demo", "photo", 1).unwrap();
        trophies::emit_event(&mut c, "demo", "defeat_100", 7).unwrap();
        trophies::add_playtime(&c, "demo", 60).unwrap();
        for slug in ["first_boss", "craft_item", "no_damage", "collect_50", "all_planets"] {
            let id = trophy(&c, slug).id;
            trophies::set_pinned(&mut c, id, true).unwrap();
        }

        let second = create(&mut c, " Testlauf ").unwrap();
        switch(&mut c, second).unwrap();
        let s = trophies::state(&c).unwrap();
        assert_eq!((s.profile.player_name.as_str(), s.profile.points, s.sets[0].earned(), s.sets[0].playtime_seconds), ("Testlauf", 0, 0, 0));
        assert!(trophies::take_unlocks(&mut c).unwrap().is_empty(), "fremde Freischaltung gemeldet");
        // Fünf Pins im anderen Profil zählen hier nicht mit.
        let id = trophy(&c, "first_boss").id;
        trophies::set_pinned(&mut c, id, true).unwrap();
        trophies::emit_event(&mut c, "demo", "defeat_100", 1).unwrap();
        trophies::reset_set(&c, "demo").unwrap();

        switch(&mut c, first).unwrap();
        let s = trophies::state(&c).unwrap();
        assert_eq!((s.profile.points, s.sets[0].playtime_seconds), (15, 60));
        assert_eq!(trophy(&c, "defeat_100").current_progress, 7);
        assert_eq!(s.sets[0].trophies.iter().filter(|t| t.pinned).count(), 5);
        assert!(sessions::games(&c).unwrap().is_empty());
    }

    #[test]
    fn signatures_are_only_valid_in_their_own_profile() {
        let mut c = trophies::open(&test_dir("profile-sig").join("t.db")).unwrap();
        trophies::emit_event(&mut c, "demo", "photo", 1).unwrap();
        let second = create(&mut c, "Zwei").unwrap();
        c.execute(
            "INSERT INTO user_trophies SELECT ?1, trophy_id, current_progress, unlocked_at, notified, signature, screenshot, clip FROM user_trophies",
            [second],
        )
        .unwrap();
        switch(&mut c, second).unwrap();
        let s = trophies::state(&c).unwrap();
        assert_eq!(s.profile.points, 0);
        assert!(s.sets[0].trophies.iter().any(|t| t.slug == "photo" && t.tampered));
    }

    #[test]
    fn names_are_unique_and_the_active_profile_is_protected() {
        let mut c = trophies::open(&test_dir("profile-names").join("t.db")).unwrap();
        let id = create(&mut c, "Familie").unwrap();
        for bad in ["", "  ", "familie", &"x".repeat(33), "a\nb"] {
            assert!(create(&mut c, bad).is_err(), "{bad:?}");
        }
        rename(&mut c, id, "FAMILIE").unwrap();
        switch(&mut c, id).unwrap();
        assert!(delete(&mut c, id).is_err());
        assert!(switch(&mut c, 99).is_err());
        assert_eq!(active(&c).unwrap().id, id, "fehlgeschlagener Wechsel darf nichts ändern");
        trophies::emit_event(&mut c, "demo", "photo", 1).unwrap();
        switch(&mut c, 1).unwrap();
        delete(&mut c, id).unwrap();
        assert_eq!(c.query_row("SELECT count(*) FROM user_trophies", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }
}
