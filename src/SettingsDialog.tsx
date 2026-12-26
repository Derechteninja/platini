import { useState } from "react";
import { updateSettings, type Settings, type State } from "./api";
import Modal from "./Modal";

const SWITCHES: [keyof Settings, string][] = [
  ["popup_overlay", "Popup über dem Spiel zeigen"],
  ["do_not_disturb", "Bitte nicht stören: kein Popup, kein Ton, keine Systemmeldung"],
  ["platinum_screenshot", "Screenshot bei Platin aufnehmen"],
  ["screenshot_banner", "Platin-Banner in den Screenshot einfügen"],
  ["platinum_clip", "Clip von 10 Sekunden bei Platin aufnehmen (braucht ffmpeg)"],
  ["launcher_tracking", "Gestartete Spiele erkennen, mit Spielzeit und Trophäen"],
  ["session_popups", "Start und Ende einer Spielsitzung einblenden"],
  ["close_to_tray", "Beim Schließen im Infobereich weiterlaufen"],
  ["hud_visible", "Mini-HUD mit angepinnten Trophäen zeigen"],
  ["hud_locked", "Mini-HUD fixieren, Klicks gehen ans Spiel (aus: verschiebbar)"],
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
    <Modal title="Einstellungen" error={error} onClose={onClose}>
      <form
        className="space-y-5 text-sm"
        onSubmit={async (e) => {
          e.preventDefault();
          if (await run(() => updateSettings(draft))) onClose();
        }}
      >
        <div className="grid grid-cols-2 gap-4">
          <label className="col-span-2">
            Port der API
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
            Tastenkürzel Übersicht
            <input className={input} placeholder="aus" value={values.hotkey_main} onChange={(e) => set({ hotkey_main: e.target.value.trim() })} />
          </label>
          <label>
            Tastenkürzel Mini-HUD
            <input className={input} placeholder="aus" value={values.hotkey_hud} onChange={(e) => set({ hotkey_hud: e.target.value.trim() })} />
          </label>
        </div>
        <p className="text-mist">Tastenkürzel zum Beispiel Alt+P oder Ctrl+Shift+F9. Ein leeres Feld schaltet das Kürzel ab.</p>
        <fieldset className="space-y-2">
          <legend className="sr-only">Verhalten</legend>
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
          Datenordner mit API-Token (<code>api-token</code>), Sets, Watchern und Screenshots:
          <br />
          <code className="break-all select-text">{state.data_dir}</code>
        </p>
        <button className="button bg-royal">Speichern</button>
      </form>
    </Modal>
  );
}
