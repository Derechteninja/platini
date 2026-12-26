#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use platini_core::{
    auto, capture, cli_main, data_dir, detect, german, profiles, server,
    sessions::{self, Tracker},
    saves, sets, showcase,
    trophies::{self, Result, Settings, Trophy},
    tr, watchers, DB_FILE,
};
use rusqlite::Connection;
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    process::ExitCode,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{
    async_runtime::JoinHandle,
    ipc::{InvokeBody, Request},
    menu::{CheckMenuItem, Menu, MenuItem, Submenu},
    tray::{MouseButton, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, Monitor, PhysicalPosition, RunEvent, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::broadcast;

/// Wie in tauri.conf.json
const OVERLAY_WIDTH: f64 = 430.0;

/// Ergebnis eines Befehls für die Oberfläche
type Reply<T> = std::result::Result<T, String>;

struct Platini {
    db: Mutex<Connection>,
    data_dir: PathBuf,
    /// Probleme im Hintergrund je Bereich, die Oberfläche zeigt sie an
    warnings: Mutex<BTreeMap<&'static str, Vec<String>>>,
    server: Mutex<Option<JoinHandle<()>>>,
    stream: broadcast::Sender<String>,
    /// Zuletzt verschobene HUD-Position; `watch` speichert sie gebündelt.
    hud_moved: Mutex<Option<(i32, i32)>>,
    /// Laufende Spiele. Liegt hier, damit der Stand auch beim Beenden gesichert wird.
    tracker: Mutex<Tracker>,
    /// Vorführung mit Testdaten: keine Systemmeldungen und kein Blick auf den echten Bildschirm
    showcase: bool,
}

const TRAY: &str = "platini";

#[derive(Serialize)]
struct View {
    #[serde(flatten)]
    state: trophies::State,
    settings: Settings,
    warnings: Vec<String>,
    data_dir: PathBuf,
}

fn text(e: impl ToString) -> String {
    e.to_string()
}

#[tauri::command]
fn get_state(app: State<Platini>) -> Reply<View> {
    let conn = app.db.lock().unwrap();
    Ok(View {
        state: trophies::state(&conn).map_err(text)?,
        settings: trophies::settings(&conn).map_err(text)?,
        warnings: app.warnings.lock().unwrap().values().flatten().cloned().collect(),
        data_dir: app.data_dir.clone(),
    })
}

/// Neue Freischaltungen für das Overlay; meldet sie auch ans Betriebssystem und nimmt bei Platin den Bildschirm auf.
#[tauri::command(async)]
fn take_unlocks(handle: AppHandle, app: State<Platini>) -> Reply<Vec<Trophy>> {
    let (unlocks, settings) = {
        let mut conn = app.db.lock().unwrap();
        (trophies::take_unlocks(&mut conn).map_err(text)?, trophies::settings(&conn).map_err(text)?)
    };
    for platinum in capture::fresh_platinums(&unlocks, trophies::now()) {
        if app.showcase {
            showcase_screenshot(&handle, &platinum).map_err(text)?;
        } else {
            capture_platinum(&handle, platinum, &settings);
        }
    }
    if app.showcase {
        return Ok(unlocks);
    }
    if settings.do_not_disturb {
        return Ok(vec![]);
    }
    if unlocks.len() > 3 {
        notify(&handle, &tr!("Trophäen verdient", "Trophies earned"), &tr!("{} neue Trophäen", "{} new trophies", unlocks.len()));
    } else {
        for t in &unlocks {
            let title = if t.tier == "PLATINUM" { tr!("Platin-Trophäe verdient", "Platinum trophy earned") } else { tr!("Trophäe verdient", "Trophy earned") };
            notify(&handle, &title, &format!("{} – {}", t.title, t.description));
        }
    }
    Ok(if settings.popup_overlay { unlocks } else { vec![] })
}

/// Der Screenshot entsteht sofort, also noch ohne Popup. Speichern und Clip laufen im Hintergrund.
fn capture_platinum(handle: &AppHandle, trophy: Trophy, settings: &Settings) {
    let folder = handle.state::<Platini>().data_dir.join("screenshots");
    let stem = capture::file_stem(&trophy);
    if settings.platinum_clip {
        let (handle, target, file) = (handle.clone(), folder.join(format!("{stem}.mp4")), format!("{stem}.mp4"));
        let trophy = trophy.clone();
        std::thread::spawn(move || {
            let result = capture::record_clip(&target)
                .and_then(|()| trophies::set_clip(&handle.state::<Platini>().db.lock().unwrap(), &trophy, &file));
            warn(&handle, "clip", result.err().map(|e| format!("Platin-Clip: {e}")));
        });
    }
    if !settings.platinum_screenshot {
        return;
    }
    let image = cursor_point(handle).and_then(|(x, y)| capture::screenshot(x, y));
    let (handle, banner) = (handle.clone(), settings.screenshot_banner);
    std::thread::spawn(move || {
        let file = format!("{stem}.png");
        let result = image.and_then(|image| {
            image.save(folder.join(&file))?;
            trophies::set_screenshot(&handle.state::<Platini>().db.lock().unwrap(), &trophy, &file)?;
            if banner {
                // Das Overlay-Fenster zeichnet das Banner und schickt das Bild an `save_banner` zurück.
                handle.emit_to("overlay", "platinum-screenshot", &file)?;
            }
            Ok(())
        });
        warn(&handle, "screenshot", result.err().map(|e| format!("Platin-Screenshot: {e}")));
    });
}

/// Nimmt das Bild der erfundenen Spielszene statt des Bildschirms.
fn showcase_screenshot(handle: &AppHandle, trophy: &Trophy) -> Result<()> {
    let app = handle.state::<Platini>();
    let scene = handle.asset_resolver().get("showcase/spiel.webp".into()).ok_or_else(|| tr!("showcase/spiel.webp fehlt", "showcase/spiel.webp is missing"))?;
    // Noch WebP: Browser achten auf den Inhalt, und `save_banner` ersetzt die Datei gleich durch ein PNG.
    let file = format!("{}.png", capture::file_stem(trophy));
    std::fs::write(app.data_dir.join("screenshots").join(&file), scene.bytes)?;
    trophies::set_screenshot(&app.db.lock().unwrap(), trophy, &file)?;
    Ok(handle.emit("platinum-screenshot", &file)?)
}

/// Nächstes Ereignis der Vorführung. Außerhalb von `--showcase` gesperrt.
#[tauri::command(async)]
fn showcase_beat(app: State<Platini>, action: &str) -> Reply<Vec<Value>> {
    if !app.showcase {
        return Err(tr!("Nur mit --showcase möglich", "Only possible with --showcase"));
    }
    showcase::beat(action, &app.data_dir).map_err(text)
}

fn cursor_point(handle: &AppHandle) -> Result<(i32, i32)> {
    let cursor = handle.cursor_position()?;
    // macOS rechnet bei Bildschirmaufnahmen in Punkten, nicht in Pixeln.
    let scale = match handle.primary_monitor()? {
        Some(monitor) if cfg!(target_os = "macos") => monitor.scale_factor(),
        _ => 1.0,
    };
    Ok(((cursor.x / scale) as i32, (cursor.y / scale) as i32))
}

fn png_body<'a>(request: &'a Request) -> Reply<&'a [u8]> {
    match request.body() {
        InvokeBody::Raw(bytes) if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => Ok(bytes),
        _ => Err(tr!("Erwartet wird ein PNG-Bild", "A PNG image is expected")),
    }
}

fn header<'a>(request: &'a Request, name: &str) -> Reply<&'a str> {
    request.headers().get(name).and_then(|v| v.to_str().ok()).ok_or_else(|| format!("{name} fehlt"))
}

/// Ersetzt den Platin-Screenshot durch die Fassung mit Banner.
#[tauri::command(async)]
fn save_banner(app: State<Platini>, request: Request) -> Reply<()> {
    let id = header(&request, "trophy-id")?.parse().map_err(text)?;
    let trophy = trophies::reveal(&app.db.lock().unwrap(), id).map_err(text)?;
    let file = trophy.screenshot.ok_or_else(|| tr!("Diese Trophäe hat keinen Screenshot", "This trophy has no screenshot"))?;
    if !capture::is_capture_name(&file, ".png") {
        return Err(tr!("Ungültiger Dateiname", "Invalid file name"));
    }
    let folder = app.data_dir.join("screenshots");
    let target = platini_core::inside(&folder, &folder.join(file)).map_err(text)?;
    std::fs::write(target, png_body(&request)?).map_err(text)
}

/// Speichert die Platin-Card im Bilder-Ordner und gibt den Pfad zurück.
#[tauri::command(async)]
fn save_card(app: State<Platini>, request: Request) -> Reply<PathBuf> {
    let folder = dirs::picture_dir().unwrap_or_else(|| app.data_dir.clone()).join("Platini");
    std::fs::create_dir_all(&folder).map_err(text)?;
    let path = folder.join(format!("platin-card-{}-{}.png", capture::safe_name(header(&request, "card-name")?), trophies::now()));
    std::fs::write(&path, png_body(&request)?).map_err(text)?;
    Ok(path)
}

#[tauri::command]
fn emit_event(app: State<Platini>, set_id: &str, event_key: &str, amount: i64) -> Reply<()> {
    trophies::emit_event(&mut app.db.lock().unwrap(), set_id, event_key, amount).map(|_| ()).map_err(text)
}

#[tauri::command]
fn reset_demo(app: State<Platini>) -> Reply<()> {
    trophies::reset_set(&app.db.lock().unwrap(), trophies::DEMO_SET).map_err(text)
}

#[tauri::command]
fn reveal_trophy(app: State<Platini>, trophy_id: i64) -> Reply<Trophy> {
    trophies::reveal(&app.db.lock().unwrap(), trophy_id).map_err(text)
}

#[tauri::command]
fn set_pinned(app: State<Platini>, trophy_id: i64, pinned: bool) -> Reply<()> {
    trophies::set_pinned(&mut app.db.lock().unwrap(), trophy_id, pinned).map_err(text)
}

#[tauri::command]
fn create_profile(app: State<Platini>, name: &str) -> Reply<i64> {
    profiles::create(&mut app.db.lock().unwrap(), name).map_err(text)
}

#[tauri::command]
fn rename_profile(app: State<Platini>, id: i64, name: &str) -> Reply<()> {
    profiles::rename(&mut app.db.lock().unwrap(), id, name).map_err(text)
}

#[tauri::command]
fn switch_profile(app: State<Platini>, id: i64) -> Reply<()> {
    profiles::switch(&mut app.db.lock().unwrap(), id).map_err(text)
}

#[tauri::command]
fn delete_profile(app: State<Platini>, id: i64) -> Reply<()> {
    profiles::delete(&mut app.db.lock().unwrap(), id).map_err(text)
}

#[tauri::command]
fn link_game(app: State<Platini>, game_id: &str, set_id: Option<&str>, ignored: bool) -> Reply<()> {
    sessions::link(&app.db.lock().unwrap(), game_id, set_id, ignored).map_err(text)
}

#[derive(Serialize)]
struct WatcherView {
    id: String,
    name: String,
    log: String,
    enabled: bool,
}

#[tauri::command(async)]
fn list_watchers(app: State<Platini>) -> Vec<WatcherView> {
    let (watchers, _) = watchers::load(&app.data_dir.join("watchers"));
    watchers.into_iter().map(|w| WatcherView { id: w.id, name: w.name, log: w.log, enabled: w.enabled }).collect()
}

/// Probelauf mit eingefügtem Text oder, ohne `sample`, mit dem Ende der echten Log-Datei
#[tauri::command(async)]
fn test_watcher(app: State<Platini>, id: &str, sample: Option<&str>) -> Reply<watchers::Test> {
    let (watchers, _) = watchers::load(&app.data_dir.join("watchers"));
    let watcher = watchers.iter().find(|w| w.id == id).ok_or_else(|| tr!("Diesen Watcher gibt es nicht mehr", "This watcher no longer exists"))?;
    let conn = app.db.lock().unwrap();
    let run = || match sample {
        Some(sample) => watcher.test(&conn, sample),
        None => watcher.test(&conn, &watchers::tail(watcher, &app.data_dir, &trophies::settings(&conn)?.watcher_folders)?),
    };
    run().map_err(text)
}

/// Prüft und übernimmt geänderte Einstellungen. Schlägt etwas fehl, bleibt alles beim Alten.
#[tauri::command(async)]
fn update_settings(handle: AppHandle, patch: Map<String, Value>) -> Reply<()> {
    change_settings(&handle, patch).map_err(text)
}

fn change_settings(handle: &AppHandle, patch: Map<String, Value>) -> Result<()> {
    let app = handle.state::<Platini>();
    let old = trophies::settings(&app.db.lock().unwrap())?;
    let new = trophies::merge_settings(&old, patch)?;
    if (&new.hotkey_main, &new.hotkey_hud) != (&old.hotkey_main, &old.hotkey_hud) {
        if let Err(e) = register_hotkeys(handle, &new) {
            let _ = register_hotkeys(handle, &old);
            return Err(e);
        }
        warn(handle, "hotkeys", None);
    }
    if new.port != old.port {
        start_server(handle, new.port)?;
        warn(handle, "server", None);
    }
    let mut conn = app.db.lock().unwrap();
    trophies::save_settings(&mut conn, &new)
}

fn toggle_setting(handle: &AppHandle, key: &str) {
    let app = handle.state::<Platini>();
    let current = trophies::settings(&app.db.lock().unwrap()).and_then(|s| Ok(serde_json::to_value(s)?));
    let result = current.and_then(|s| change_settings(handle, Map::from_iter([(key.to_string(), json!(s[key] != json!(true)))])));
    warn(handle, "settings", result.err().map(text));
}

fn register_hotkeys(handle: &AppHandle, settings: &Settings) -> Result<()> {
    let shortcuts = handle.global_shortcut();
    shortcuts.unregister_all()?;
    type Action = fn(&AppHandle);
    let actions: [(&str, Action); 2] = [
        (&settings.hotkey_main, toggle_main),
        (&settings.hotkey_hud, |handle| toggle_setting(handle, "hud_visible")),
    ];
    for (keys, action) in actions.into_iter().filter(|(keys, _)| !keys.is_empty()) {
        shortcuts
            .on_shortcut(keys, move |handle, _, event| {
                if event.state() == ShortcutState::Pressed {
                    action(handle);
                }
            })
            .map_err(|e| tr!("Tastenkürzel '{keys}' ist ungültig oder schon belegt: {e}", "Shortcut '{keys}' is invalid or already in use: {e}"))?;
    }
    Ok(())
}

fn start_server(handle: &AppHandle, port: u16) -> Result<()> {
    let app = handle.state::<Platini>();
    let listener = server::bind(port).map_err(|e| tr!("Port {port} ist nicht verfügbar: {e}", "Port {port} is not available: {e}"))?;
    let api = Arc::new(server::Api::new(trophies::open(&app.data_dir.join(DB_FILE))?, server::load_token(&app.data_dir)?, app.stream.clone()));
    let task = tauri::async_runtime::spawn(async move {
        match tokio::net::TcpListener::from_std(listener) {
            Ok(listener) => {
                let _ = axum::serve(listener, server::router(api)).await;
            }
            Err(e) => eprintln!("{}", tr!("API-Server: {e}", "API server: {e}")),
        }
    });
    if let Some(old) = app.server.lock().unwrap().replace(task) {
        old.abort();
    }
    Ok(())
}

fn show_main(handle: &AppHandle) {
    if let Some(window) = handle.get_webview_window("main") {
        let _ = window.show().and_then(|()| window.unminimize()).and_then(|()| window.set_focus());
    }
}

fn toggle_main(handle: &AppHandle) {
    let Some(window) = handle.get_webview_window("main") else { return };
    if window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false) {
        let _ = window.hide();
    } else {
        show_main(handle);
    }
}

/// Zeigt das Overlay oben rechts auf dem Bildschirm mit dem Mauszeiger, also dem des Spiels.
#[tauri::command]
fn show_overlay(window: WebviewWindow, visible: bool) -> tauri::Result<()> {
    if !visible {
        return window.hide();
    }
    let cursor = window.cursor_position()?;
    if let Some(monitor) = monitor_at(&window, cursor.x, cursor.y)? {
        let width = (OVERLAY_WIDTH * monitor.scale_factor()) as i32;
        let (origin, size) = (monitor.position(), monitor.size());
        window.set_position(PhysicalPosition::new(origin.x + size.width as i32 - width, origin.y))?;
    }
    window.show()?;
    // Unter Linux stürzt dieser Aufruf ab, solange das Fenster noch nie zu sehen war (tauri-apps/tao#1409).
    window.set_ignore_cursor_events(true)
}

fn monitor_at(window: &WebviewWindow, x: f64, y: f64) -> tauri::Result<Option<Monitor>> {
    Ok(match window.monitor_from_point(x, y)? {
        Some(monitor) => Some(monitor),
        None => window.primary_monitor()?,
    })
}

/// Bringt HUD und Tray-Menü auf den gespeicherten Stand.
fn refresh_desktop(handle: &AppHandle, state: &trophies::State, settings: &Settings) -> tauri::Result<()> {
    if let Some(tray) = handle.tray_by_id(TRAY) {
        tray.set_menu(Some(tray_menu(handle, &state.profiles, settings)?))?;
        tray.set_tooltip(Some(tr!("Platini – Profil {}", "Platini – profile {}", state.profile.player_name)))?;
    }
    let Some(hud) = handle.get_webview_window("hud") else { return Ok(()) };
    let has_pins = state.sets.iter().any(|s| s.trophies.iter().any(|t| t.pinned));
    if !(settings.hud_visible && has_pins) {
        return hud.hide();
    }
    if !hud.is_visible()? {
        // Eine Position auf einem inzwischen abgezogenen Bildschirm gilt nicht mehr.
        let saved = settings.hud_position.filter(|(x, y)| matches!(hud.monitor_from_point(*x as f64, *y as f64), Ok(Some(_))));
        let corner = hud.primary_monitor()?.map(|m| (m.position().x, m.position().y));
        if let Some((x, y)) = saved.or(corner) {
            hud.set_position(PhysicalPosition::new(x, y))?;
        }
        hud.show()?;
    }
    hud.set_ignore_cursor_events(settings.hud_locked) // Erst nach show(), siehe show_overlay.
}

/// Ohne Benachrichtigungsdienst bleibt das Popup im Overlay, deshalb ist ein Fehler hier nicht fatal.
fn notify(handle: &AppHandle, title: &str, body: &str) {
    // Linux-Desktops werten HTML im Text aus, und der kommt aus importierten Sets.
    let body = if cfg!(target_os = "linux") { body.replace('&', "&amp;").replace('<', "&lt;") } else { body.into() };
    if let Err(e) = handle.notification().builder().title(title).body(body).show() {
        eprintln!("{}", tr!("Systembenachrichtigung nicht möglich: {e}", "System notification failed: {e}"));
    }
}

/// Setzt oder löscht die Warnungen eines Bereichs.
fn warn(handle: &AppHandle, area: &'static str, messages: impl IntoIterator<Item = String>) {
    let messages: Vec<String> = messages.into_iter().collect();
    let old = handle.state::<Platini>().warnings.lock().unwrap().insert(area, messages.clone()).unwrap_or_default();
    if old != messages {
        let _ = handle.emit("changed", ());
    }
}

/// Bemerkt jede Änderung der Datenbank, auch durch platini-cli oder die API, und verteilt sie an Fenster und Stream.
fn watch(handle: AppHandle, mut conn: Connection) {
    let mut last = 0i64;
    let mut previous: Option<trophies::State> = None;
    let mut desktop = None;
    loop {
        let app = handle.state::<Platini>();
        let moved = app.hud_moved.lock().unwrap().take();
        let result = (|| -> Result<()> {
            if let Some(position) = moved {
                let settings = Settings { hud_position: Some(position), ..trophies::settings(&conn)? };
                trophies::save_settings(&mut conn, &settings)?;
            }
            let version = conn.query_row("PRAGMA data_version", [], |r| r.get(0))?;
            if version != last {
                last = version;
                let state = trophies::state(&conn)?;
                handle.emit("changed", ())?;
                let settings = trophies::settings(&conn)?;
                // Fortschritt allein baut das Tray-Menü nicht neu, es könnte gerade offen sein.
                let pins = state.sets.iter().flat_map(|s| &s.trophies).filter(|t| t.pinned).count();
                let shown = (state.profiles.clone(), pins, format!("{settings:?}"));
                if desktop.as_ref() != Some(&shown) {
                    refresh_desktop(&handle, &state, &settings)?;
                    desktop = Some(shown);
                }
                for event in previous.iter().flat_map(|old| server::changes(old, &state)) {
                    let _ = app.stream.send(event); // Fehler heißt nur: niemand hört zu.
                }
                previous = Some(state);
            }
            Ok(())
        })();
        if let Err(e) = result {
            eprintln!("{}", tr!("Überwachung der Datenbank: {e}", "Watching the database: {e}"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn watch_sets(handle: AppHandle, mut conn: Connection) {
    let folder = handle.state::<Platini>().data_dir.join("sets");
    warn(&handle, "sets", sets::scan(&mut conn, &folder));
    let result = sets::watch(&folder, || warn(&handle, "sets", sets::scan(&mut conn, &folder)));
    warn(&handle, "sets-watch", result.err().map(|e| tr!("Der Ordner sets/ wird nicht überwacht: {e}", "The sets/ folder is not being watched: {e}")));
}

/// Erkennt laufende Spiele der Launcher und zählt ihre Spielzeit.
fn watch_games(handle: AppHandle, mut conn: Connection) -> Result<()> {
    let mut detector = detect::Detector::new()?;
    let mut auto = auto::Auto::default();
    let new_saves = || saves::Saves::new(handle.state::<Platini>().data_dir.join("saves"), saves::homes());
    let mut saves = new_saves();
    loop {
        let app = handle.state::<Platini>();
        let result = (|| -> Result<()> {
            let settings = trophies::settings(&conn)?;
            let running = if settings.launcher_tracking { detector.running() } else { vec![] };
            let events = app.tracker.lock().unwrap().tick(&mut conn, trophies::now(), &running)?;
            for event in events {
                let _ = app.stream.send(event.to_string());
                if settings.session_popups && settings.popup_overlay && !settings.do_not_disturb {
                    handle.emit_to("overlay", "session", event)?;
                }
            }
            if settings.launcher_tracking {
                warn(&handle, "auto", auto.tick(&mut conn, trophies::now(), &running, &detector.steam_roots())?);
            }
            if settings.launcher_tracking && settings.collect_saves {
                let result = saves.tick(std::time::SystemTime::now(), &running, &detector.steam_roots());
                warn(&handle, "saves", result.err().map(|e| tr!("Spielstände sichern: {e}", "Collecting save files: {e}")));
            } else {
                saves = new_saves();
            }
            Ok(())
        })();
        warn(&handle, "games", result.err().map(|e| tr!("Spielzeit-Erfassung: {e}", "Playtime tracking: {e}")));
        std::thread::sleep(Duration::from_secs(5));
    }
}

fn watch_logs(handle: AppHandle, mut conn: Connection) {
    let data_dir = handle.state::<Platini>().data_dir.clone();
    let folder = data_dir.join("watchers");
    let mut version = None;
    let (mut watchers, mut errors) = (vec![], vec![]);
    // Probleme aus einzelnen Zeilen bleiben sichtbar, bis jemand die Regeln ändert.
    let mut problems = BTreeMap::new();
    loop {
        let files = std::fs::read_dir(&folder).into_iter().flatten().flatten();
        let mut found: Vec<_> = files.map(|e| (e.path(), e.metadata().ok().and_then(|m| Some((m.modified().ok()?, m.len()))))).collect();
        found.sort();
        if version.as_ref() != Some(&found) {
            (watchers, errors) = watchers::load(&folder);
            version = Some(found);
            problems.clear();
        }
        let mut messages = errors.clone();
        match trophies::settings(&conn) {
            Ok(settings) => {
                for watcher in watchers.iter().filter(|w| w.enabled) {
                    match watchers::poll(&mut conn, watcher, &data_dir, &settings.watcher_folders) {
                        Ok(Some(problem)) => {
                            problems.insert(watcher.id.clone(), problem);
                        }
                        Ok(None) => {}
                        Err(e) => messages.push(format!("Watcher '{}': {e}", watcher.id)),
                    }
                }
            }
            Err(e) => messages.push(tr!("Log-Watcher: {e}", "Log watchers: {e}")),
        }
        messages.extend(problems.iter().map(|(id, problem)| format!("Watcher '{id}': {problem}")));
        warn(&handle, "watchers", messages);
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn tray_menu(handle: &AppHandle, profiles: &[profiles::Profile], settings: &Settings) -> tauri::Result<Menu<Wry>> {
    let profile_menu = Submenu::new(handle, tr!("Profil", "Profile"), true)?;
    for p in profiles {
        let label = if p.active { tr!("{} (aktiv)", "{} (active)", p.name) } else { p.name.clone() };
        profile_menu.append(&MenuItem::with_id(handle, format!("profile:{}", p.id), label, !p.active, None::<&str>)?)?;
    }
    Menu::with_items(
        handle,
        &[
            &MenuItem::with_id(handle, "open", tr!("Übersicht öffnen", "Open overview"), true, None::<&str>)?,
            &profile_menu,
            &CheckMenuItem::with_id(handle, "hud_visible", "Mini-HUD", true, settings.hud_visible, None::<&str>)?,
            &CheckMenuItem::with_id(handle, "do_not_disturb", tr!("Bitte nicht stören", "Do not disturb"), true, settings.do_not_disturb, None::<&str>)?,
            &MenuItem::with_id(handle, "quit", tr!("Beenden", "Quit"), true, None::<&str>)?,
        ],
    )
}

fn on_tray_menu(handle: &AppHandle, id: &str) {
    match id.split_once(':') {
        Some(("profile", id)) => {
            let app = handle.state::<Platini>();
            let result = id.parse().map_err(Into::into).and_then(|id| profiles::switch(&mut app.db.lock().unwrap(), id));
            warn(handle, "profile", result.err().map(text));
        }
        _ if id == "open" => show_main(handle),
        _ if id == "quit" => handle.exit(0),
        _ => toggle_setting(handle, id),
    }
}

/// Das Menü füllt `refresh_desktop`, sobald die Überwachung läuft.
fn build_tray(handle: &AppHandle) -> tauri::Result<()> {
    let mut tray = TrayIconBuilder::with_id(TRAY)
        .tooltip("Platini")
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event(|handle, event| on_tray_menu(handle, event.id().as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } = event {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = handle.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(handle)?;
    Ok(())
}

/// Angehalten wartet die Vorführung auf `scripts/record_trailer.mjs`, das sie Bild für Bild weiterschaltet.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Normal,
    Showcase,
    ShowcasePaused,
}

fn showcase_window(handle: &AppHandle, paused: bool) -> tauri::Result<()> {
    let mut window = WebviewWindowBuilder::new(handle, "showcase", WebviewUrl::App("index.html".into()))
        .title("Platini Showcase")
        .inner_size(1280.0, 720.0)
        .decorations(false)
        // Lautstärke und Stummschaltung des Nutzers bleiben unberührt.
        .incognito(true);
    if paused {
        window = window.initialization_script("window.showcasePaused = true");
    }
    // Erst nach dem Anlegen: Beim Anlegen bliebe es unter Windows ein kleines Fenster.
    window.build()?.set_fullscreen(!paused)
}

fn setup(handle: &AppHandle, mode: Mode) -> Result<()> {
    let showcase = mode != Mode::Normal;
    let data_dir = if showcase { showcase::prepare()? } else { data_dir()? };
    let db = data_dir.join(DB_FILE);
    let conn = trophies::open(&db)?;
    let settings = trophies::settings(&conn)?;
    for folder in ["sets", "screenshots", "watchers", "logs"] {
        std::fs::create_dir_all(data_dir.join(folder))?;
    }
    for folder in ["sets", "screenshots"] {
        // Nur diese beiden Ordner: Daneben liegt das API-Token.
        handle.asset_protocol_scope().allow_directory(data_dir.join(folder), true)?;
    }
    let tracker = Mutex::new(Tracker::load(&conn)?);
    handle.manage(Platini {
        db: Mutex::new(conn),
        data_dir,
        warnings: Default::default(),
        server: Default::default(),
        stream: broadcast::channel(256).0,
        hud_moved: Default::default(),
        tracker,
        showcase,
    });
    if !showcase {
        if let Err(e) = build_tray(handle) {
            eprintln!("{}", tr!("Kein Tray-Symbol möglich: {e}", "No tray icon available: {e}"));
        }
    }
    warn(handle, "hotkeys", register_hotkeys(handle, &settings).err().map(text));
    warn(handle, "server", start_server(handle, settings.port).err().map(|e| tr!("API-Server: {e}", "API server: {e}")));
    // Erst hier, sonst fragen die Seiten nach Daten, bevor es sie gibt (deshalb "create": false in tauri.conf.json).
    if showcase {
        showcase_window(handle, mode == Mode::ShowcasePaused)?;
    } else {
        for config in &handle.config().app.windows {
            WebviewWindowBuilder::from_config(handle, config)?.initialization_script(format!("window.german = {}", german())).build()?;
        }
    }
    let (watcher, importer) = (trophies::open(&db)?, trophies::open(&db)?);
    let (first, second) = (handle.clone(), handle.clone());
    std::thread::spawn(move || watch(first, watcher));
    std::thread::spawn(move || watch_sets(second, importer));
    let (games, logs) = (trophies::open(&db)?, trophies::open(&db)?);
    let (first, second) = (handle.clone(), handle.clone());
    std::thread::spawn(move || {
        let result = watch_games(first.clone(), games);
        warn(&first, "games", result.err().map(|e| tr!("Spielzeit-Erfassung: {e}", "Playtime tracking: {e}")));
    });
    std::thread::spawn(move || watch_logs(second, logs));
    Ok(())
}

fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    let handle = window.app_handle();
    let app = handle.state::<Platini>();
    match (window.label(), event) {
        ("main", WindowEvent::CloseRequested { api, .. }) => {
            let to_tray = trophies::settings(&app.db.lock().unwrap()).map_or(true, |s| s.close_to_tray);
            // Ohne Tray-Symbol käme man an ein verstecktes Fenster nicht mehr heran.
            if to_tray && handle.tray_by_id(TRAY).is_some() {
                api.prevent_close();
                let _ = window.hide();
            } else {
                handle.exit(0);
            }
        }
        ("hud", WindowEvent::Moved(position)) if window.is_visible().unwrap_or(false) => {
            *app.hud_moved.lock().unwrap() = Some((position.x, position.y));
        }
        _ => {}
    }
}

fn run_app(mode: Mode) -> Result<()> {
    let mut builder = tauri::Builder::default();
    if mode == Mode::Normal {
        // Muss das erste Plugin sein: Ein zweiter Start holt nur das laufende Fenster nach vorn.
        builder = builder.plugin(tauri_plugin_single_instance::init(|handle, _, _| show_main(handle)));
    }
    builder
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(move |app| setup(app.handle(), mode).map_err(|e| e as Box<dyn std::error::Error>))
        .on_window_event(on_window_event)
        .invoke_handler(tauri::generate_handler![
            get_state, take_unlocks, show_overlay, emit_event, reset_demo, reveal_trophy, set_pinned, update_settings, save_banner, save_card,
            create_profile, rename_profile, switch_profile, delete_profile, link_game, list_watchers, test_watcher, showcase_beat
        ])
        .build(tauri::generate_context!())?
        .run(|handle, event| {
            if let RunEvent::Exit = event {
                let app = handle.state::<Platini>();
                let result = app.tracker.lock().unwrap().flush(&app.db.lock().unwrap());
                if let Err(e) = result {
                    eprintln!("{}", tr!("Spielzeit nicht gesichert: {e}", "Playtime not saved: {e}"));
                }
            }
        });
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => Mode::Normal,
        ["--showcase"] => Mode::Showcase,
        ["--showcase", "--paused"] => Mode::ShowcasePaused,
        _ => return cli_main(&args),
    };
    match run_app(mode) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("platini: {e}");
            ExitCode::FAILURE
        }
    }
}
