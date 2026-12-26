import { useState } from "react";
import { updateSettings, type Settings, type State } from "./api";
import Modal from "./Modal";
import { tr } from "./lib/i18n";

const SWITCHES: [keyof Settings, string][] = [
  ["popup_overlay", tr("Popup über dem Spiel zeigen", "Show popup over the game")],
  ["do_not_disturb", tr("Bitte nicht stören: kein Popup, kein Ton, keine Systemmeldung", "Do not disturb: no popup, no sound, no system notification")],
  ["platinum_screenshot", tr("Screenshot bei Platin aufnehmen", "Take a screenshot on platinum")],
  ["screenshot_banner", tr("Platin-Banner in den Screenshot einfügen", "Add the platinum banner to the screenshot")],
  ["platinum_clip", tr("Clip von 10 Sekunden bei Platin aufnehmen (braucht ffmpeg)", "Record a 10-second clip on platinum (needs ffmpeg)")],
  ["launcher_tracking", tr("Gestartete Spiele erkennen, mit Spielzeit und Trophäen", "Detect running games, with playtime and trophies")],
  ["session_popups", tr("Start und Ende einer Spielsitzung einblenden", "Show when a play session starts and ends")],
  ["collect_saves", tr("Spielstände von Spielen ohne Steam-Erfolge in den Datenordner kopieren", "Copy save files of games without Steam achievements to the data folder")],
  ["close_to_tray", tr("Beim Schließen im Infobereich weiterlaufen", "Keep running in the tray when closed")],
  ["hud_visible", tr("Mini-HUD mit angepinnten Trophäen zeigen", "Show the mini HUD with pinned trophies")],
  ["hud_locked", tr("Mini-HUD fixieren, Klicks gehen ans Spiel (aus: verschiebbar)", "Lock the mini HUD, clicks go to the game (off: movable)")],
];

interface Props {
  state: State;
  error: string;
  run: (action: () => Promise<unknown>) => Promise<boolean>;
  onClose: () => void;
}

export default function SettingsDialog({ state, error, run, onClose }: Props) {
  const [draft, setDraft] = useState<Partial<Settings>>({});
  const values = { ...state.settings, ...draft };
  const set = (patch: Partial<Settings>) => setDraft({ ...draft, ...patch });
  const input = "w-full rounded-md bg-deep px-2 py-1.5";
  return (
    <Modal title={tr("Einstellungen", "Settings")} error={error} onClose={onClose}>
      <form
        className="space-y-5 text-sm"
        onSubmit={async (e) => {
          e.preventDefault();
          if (await run(() => updateSettings(draft))) onClose();
        }}
      >
        <div className="grid grid-cols-2 gap-4">
          <label className="col-span-2">
            {tr("Port der API", "API port")}
            <input
              className={input}
              type="number"
              required
              min={1024}
              max={65535}
              value={values.port || ""}
              onChange={(e) => set({ port: e.target.valueAsNumber || 0 })}
            />
          </label>
          <label>
            {tr("Tastenkürzel Übersicht", "Main window hotkey")}
            <input className={input} placeholder={tr("aus", "off")} value={values.hotkey_main} onChange={(e) => set({ hotkey_main: e.target.value.trim() })} />
          </label>
          <label>
            {tr("Tastenkürzel Mini-HUD", "Mini HUD hotkey")}
            <input className={input} placeholder={tr("aus", "off")} value={values.hotkey_hud} onChange={(e) => set({ hotkey_hud: e.target.value.trim() })} />
          </label>
        </div>
        <p className="text-mist">{tr("Tastenkürzel zum Beispiel Alt+P oder Ctrl+Shift+F9. Ein leeres Feld schaltet das Kürzel ab.", "Hotkeys look like Alt+P or Ctrl+Shift+F9. An empty field turns the hotkey off.")}</p>
        <fieldset className="space-y-2">
          <legend className="sr-only">{tr("Verhalten", "Behavior")}</legend>
          {SWITCHES.map(([key, label]) => (
            <label key={key} className="flex items-center gap-3">
              <input
                type="checkbox"
                className="size-4 accent-cyan"
                checked={values[key] as boolean}
                onChange={(e) => set({ [key]: e.target.checked })}
              />
              {label}
            </label>
          ))}
        </fieldset>
        <p className="text-mist">
          {tr("Datenordner mit API-Token", "Data folder with API token")} (<code>api-token</code>), {tr("Sets, Watchern und Screenshots", "sets, watchers and screenshots")}:
          <br />
          <code className="break-all select-text">{state.data_dir}</code>
        </p>
        <button className="button bg-royal">{tr("Speichern", "Save")}</button>
      </form>
    </Modal>
  );
}
