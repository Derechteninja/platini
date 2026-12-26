//! Sucht zu den Erfolgen eines PC-Spiels die Trophäenliste von PS5, PS4 oder PS3.
//! `psn.bin` entsteht mit `scripts/build_psn.mjs` und enthält Prüfsummen der Trophäennamen, keine Texte der Spiele.
use std::collections::HashSet;

const LISTS: &[u8] = include_bytes!("../psn.bin");
/// So viele Namen müssen mindestens passen, und so viel Prozent der Liste. Sonst träfen Allerweltsnamen fremde Spiele.
const MIN_HITS: usize = 5;
const MIN_PERCENT: usize = 70;

pub struct List {
    /// Neueste Konsole mit dieser Liste
    pub console: &'static str,
    /// Name der Platin-Trophäe, leer bei Spielen ohne Platin
    pub platinum: &'static str,
    base: usize,
    entries: &'static [u8],
}

impl List {
    /// Stufe der Trophäe und ob sie zum Grundspiel gehört
    pub fn trophy(&self, name: &str) -> Option<(&'static str, bool)> {
        let wanted = hash(name)?;
        let (index, entry) = entries(self.entries).enumerate().find(|(_, e)| e & !3 == wanted)?;
        Some((["BRONZE", "SILVER", "GOLD"][(entry & 3).checked_sub(1)? as usize], index < self.base))
    }
}

/// Muss zu `hash` in `scripts/build_psn.mjs` passen.
fn hash(name: &str) -> Option<u32> {
    let key: String = name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    let hash = key.bytes().fold(0x811c_9dc5, |h: u32, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    (!key.is_empty()).then_some(hash & !3)
}

fn entries(bytes: &[u8]) -> impl Iterator<Item = u32> + '_ {
    bytes.as_chunks().0.iter().map(|b| u32::from_le_bytes(*b))
}

/// Die Liste mit den meisten passenden Namen, bei Gleichstand die der neueren Konsole
pub fn find<'a>(names: impl Iterator<Item = &'a str>) -> Option<List> {
    let names: HashSet<u32> = names.filter_map(hash).collect();
    let mut rest = LISTS;
    let mut best = None;
    while let [mask, name, base0, base1, count0, count1, tail @ ..] = rest {
        let (platinum, tail) = tail.split_at_checked(usize::from(*name))?;
        let (list, tail) = tail.split_at_checked(usize::from(u16::from_le_bytes([*count0, *count1])) * 4)?;
        rest = tail;
        let hits = entries(list).filter(|e| names.contains(&(e & !3))).count();
        if hits < MIN_HITS || hits * 100 < list.len() / 4 * MIN_PERCENT {
            continue;
        }
        // Bei manchen Listen nennt die Quelle die Konsole nicht. Sie zählen zuletzt.
        let (age, console) = match mask {
            m if m & 4 != 0 => (3, "PS5"),
            m if m & 2 != 0 => (2, "PS4"),
            m if m & 1 != 0 => (1, "PS3"),
            _ => (0, "PlayStation"),
        };
        if best.as_ref().is_none_or(|(old, _)| (hits, age) > *old) {
            let base = usize::from(u16::from_le_bytes([*base0, *base1]));
            best = Some(((hits, age), List { console, platinum: std::str::from_utf8(platinum).ok()?, base, entries: list }));
        }
    }
    best.map(|(_, list)| list)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WITCHER: [&str; 6] = ["Lilac and Gooseberries", "A Friend in Need", "Necromancer", "Something More", "Xenonaut", "The King is Dead"];

    #[test]
    fn the_whole_file_is_readable() {
        let (mut rest, mut lists) = (LISTS, 0);
        while !rest.is_empty() {
            let (name, count) = (usize::from(rest[1]), usize::from(u16::from_le_bytes([rest[4], rest[5]])));
            assert!(rest[0] != 0 && count >= 5 && usize::from(u16::from_le_bytes([rest[2], rest[3]])) <= count);
            std::str::from_utf8(&rest[6..6 + name]).unwrap();
            assert!(entries(&rest[6 + name..][..count * 4]).all(|e| e & 3 != 0));
            rest = &rest[6 + name + count * 4..];
            lists += 1;
        }
        assert!(lists > 10_000, "{lists}");
    }

    #[test]
    fn few_or_foreign_names_find_nothing() {
        assert!(find(std::iter::empty()).is_none());
        assert!(find(WITCHER.into_iter()).is_none(), "sechs von 78 reichen nicht");
        assert!(find((0..60).map(|i| ["Quark mit Soße", "Nur auf dem PC", "Xyzzy"][i % 3])).is_none());
    }

    #[test]
    fn names_ignore_case_and_punctuation() {
        assert_eq!(hash("It's a Trap!™"), hash("ITS A TRAP"));
        assert_ne!(hash("Boss 1"), hash("Boss 2"));
        assert_eq!(hash("…"), None);
    }
}
