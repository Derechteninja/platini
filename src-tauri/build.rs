/// Jeder Befehl braucht eine Freigabe in capabilities/, sonst darf ihn kein Fenster aufrufen.
const COMMANDS: &[&str] = &[
    "get_state",
    "take_unlocks",
    "show_overlay",
    "emit_event",
    "reset_demo",
    "reveal_trophy",
    "set_pinned",
    "update_settings",
    "save_banner",
    "save_card",
    "create_profile",
    "rename_profile",
    "switch_profile",
    "delete_profile",
    "link_game",
    "list_watchers",
    "test_watcher",
    "showcase_beat",
];

fn main() {
    let attributes = tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(COMMANDS));
    tauri_build::try_build(attributes).expect("Tauri-Konfiguration ist ungültig");
}
