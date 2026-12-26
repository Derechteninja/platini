//! Screenshot und Clip, ausschließlich für frisch verdiente Platin-Trophäen.
use crate::trophies::{Result, Trophy};
use std::{path::Path, process::Command};
use xcap::{image::RgbaImage, Monitor};

const CLIP_SECONDS: &str = "10";

/// Platin-Trophäen aus `unlocks`, die gerade eben verdient wurden. Ältere, etwa vom letzten
/// Mal, als die App nicht lief, zählen nicht: Der Bildschirm zeigt dann längst etwas anderes.
pub fn fresh_platinums(unlocks: &[Trophy], now: i64) -> Vec<Trophy> {
    let fresh = |t: &&Trophy| t.tier == "PLATINUM" && t.unlocked_at.is_some_and(|at| (0..=10).contains(&(now - at)));
    unlocks.iter().filter(fresh).cloned().collect()
}

/// Nimmt den Bildschirm am angegebenen Punkt auf. Unter Wayland kann das System die Aufnahme ablehnen.
pub fn screenshot(x: i32, y: i32) -> Result<RgbaImage> {
    let monitor = match Monitor::from_point(x, y) {
        Ok(monitor) => monitor,
        Err(_) => Monitor::all()?.into_iter().next().ok_or_else(|| tr!("Kein Bildschirm gefunden", "No screen found"))?,
    };
    Ok(monitor.capture_image()?)
}

/// Dateiname ohne Endung; Set-IDs dürfen Zeichen enthalten, die im Dateisystem nicht erlaubt sind.
pub fn file_stem(t: &Trophy) -> String {
    format!("{}-{}", safe_name(&t.set_id), t.unlocked_at.unwrap_or(0))
}

pub fn safe_name(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect()
}

/// Nur Namen, wie Platini sie selbst vergibt. Sie werden zu Pfaden in screenshots/.
pub fn is_capture_name(name: &str, extension: &str) -> bool {
    let safe = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    name.strip_suffix(extension).is_some_and(|stem| (1..=128).contains(&stem.len()) && stem.chars().all(safe))
}

/// Nimmt mit ffmpeg zehn Sekunden ab der Freischaltung auf. Blockiert so lange.
pub fn record_clip(target: &Path) -> Result<()> {
    let mut command = Command::new("ffmpeg");
    command.args(["-loglevel", "error", "-y", "-framerate", "30"]);
    if cfg!(windows) {
        command.args(["-f", "gdigrab", "-i", "desktop"]);
    } else if cfg!(target_os = "macos") {
        command.args(["-f", "avfoundation", "-i", "Capture screen 0:none"]);
    } else {
        command.args(["-f", "x11grab", "-i", &std::env::var("DISPLAY").unwrap_or(":0".into())]);
    }
    command.args(["-t", CLIP_SECONDS, "-vf", "crop=trunc(iw/2)*2:trunc(ih/2)*2", "-pix_fmt", "yuv420p"]).arg(target);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // CREATE_NO_WINDOW
    let status = command.status().map_err(|e| tr!("ffmpeg lässt sich nicht starten: {e}", "ffmpeg could not be started: {e}"))?;
    if !status.success() {
        return Err(tr!("ffmpeg ist fehlgeschlagen ({status})", "ffmpeg failed ({status})").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{test_dir, trophies};

    #[test]
    fn only_a_fresh_platinum_triggers_a_capture() {
        let dir = test_dir("capture");
        let mut conn = trophies::open(&dir.join("t.db")).unwrap();
        let events: Vec<_> = trophies::state(&conn).unwrap().sets[0].trophies.iter().filter(|t| t.tier != "PLATINUM").map(|t| t.slug.clone()).collect();
        let (last, others) = events.split_last().unwrap();
        for slug in others {
            let unlocks = trophies::unlock(&mut conn, "demo", slug).unwrap();
            assert_eq!(unlocks.len(), 1);
            assert!(fresh_platinums(&unlocks, trophies::now()).is_empty(), "{slug}");
        }
        let unlocks = trophies::unlock(&mut conn, "demo", last).unwrap();
        let platinums = fresh_platinums(&unlocks, trophies::now());
        assert_eq!(platinums.iter().map(|t| t.slug.as_str()).collect::<Vec<_>>(), ["platinum"]);
        assert!(fresh_platinums(&unlocks, trophies::now() + 60).is_empty(), "zu alt");
    }

    #[test]
    fn file_names_are_safe() {
        assert_eq!(safe_name("../Spiel: ä/1"), "___Spiel____1");
        assert!(is_capture_name("___Spiel-17.png", ".png"));
        for bad in ["../x.png", "a/b.png", "a\\b.png", "C:x.png", "..", ".png", "x.png.exe", "x.svg"] {
            assert!(!is_capture_name(bad, ".png"), "{bad}");
        }
    }
}
