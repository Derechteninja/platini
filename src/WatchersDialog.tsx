import { useEffect, useState } from "react";
import { listWatchers, testWatcher, updateSettings, type State, type Watcher, type WatcherTest } from "./api";
import Modal from "./Modal";
import { tr } from "./lib/i18n";

interface Props {
  state: State;
  error: string;
  run: (action: () => Promise<unknown>) => Promise<boolean>;
  onClose: () => void;
}

export default function WatchersDialog({ state, error, run, onClose }: Props) {
  const [watchers, setWatchers] = useState<Watcher[]>([]);
  const [selected, setSelected] = useState("");
  const [sample, setSample] = useState("");
  const [result, setResult] = useState<WatcherTest>();
  const [folder, setFolder] = useState("");
  const id = selected || watchers[0]?.id;
  const folders = state.settings.watcher_folders;

  useEffect(() => void run(async () => setWatchers(await listWatchers())), []);

  const test = (text: string | null) => {
    setResult(undefined);
    void run(async () => setResult(await testWatcher(id, text)));
  };

  return (
    <Modal title={tr("Log-Watcher", "Log watchers")} error={error} onClose={onClose}>
      <div className="space-y-6 text-sm">
        {watchers.length ? (
          <section className="space-y-3">
            <h3 className="font-semibold">{tr("Regeln testen", "Test rules")}</h3>
            <select aria-label="Watcher" className="w-full rounded-md bg-deep px-2 py-1.5" value={id} onChange={(e) => (setSelected(e.target.value), setResult(undefined))}>
              {watchers.map((w) => (
                <option key={w.id} value={w.id}>
                  {w.name} ({w.log}){w.enabled ? "" : tr(", aus", ", off")}
                </option>
              ))}
            </select>
            <textarea
              aria-label={tr("Beispielzeilen", "Sample lines")}
              placeholder={tr("Beispielzeilen aus dem Log einfügen", "Paste sample lines from the log")}
              rows={4}
              className="w-full rounded-md bg-deep px-2 py-1.5 font-mono text-xs"
              value={sample}
              onChange={(e) => setSample(e.target.value)}
            />
            <div className="flex flex-wrap gap-2">
              <button className="button bg-royal" disabled={!sample.trim()} onClick={() => test(sample)}>
                {tr("Beispielzeilen testen", "Test sample lines")}
              </button>
              <button className="button" onClick={() => test(null)}>
                {tr("Echtes Log testen", "Test the real log")}
              </button>
            </div>
            {result && (
              <div role="status">
                <p>
                  {tr(`Probelauf: ${result.lines} Zeilen, ${result.hits.length} Treffer. Es wurde nichts gespeichert.`, `Dry run: ${result.lines} lines, ${result.hits.length} hits. Nothing was saved.`)}
                </p>
                <ul className="mt-2 max-h-60 space-y-1 overflow-y-auto">
                  {result.hits.map((hit, i) => (
                    <li key={i} className="rounded bg-deep/60 px-2 py-1">
                      <strong>
                        {hit.event} +{hit.amount}
                      </strong>
                      {hit.problem && <span className="text-gold"> {hit.problem}</span>}
                      <code className="block truncate text-xs text-mist">{hit.line}</code>
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </section>
        ) : (
          <p>
            {tr("Noch kein gültiger Watcher. Lege eine JSON-Datei in diesem Ordner an, ein Beispiel steht im Handbuch:", "No valid watcher yet. Create a JSON file in this folder, the manual has an example:")}{" "}
            <code className="break-all select-text">{state.data_dir}/watchers</code>
          </p>
        )}
        <section className="space-y-2">
          <h3 className="font-semibold">{tr("Freigegebene Ordner", "Allowed folders")}</h3>
          <p className="text-mist">{tr("Watcher lesen nur Logs aus diesen Ordnern und aus „logs“ im Datenordner.", "Watchers only read logs from these folders and from “logs” in the data folder.")}</p>
          {folders.map((f) => (
            <div key={f} className="flex items-center gap-2">
              <code className="min-w-0 flex-1 break-all">{f}</code>
              <button
                className="button"
                aria-label={tr(`${f} entfernen`, `Remove ${f}`)}
                onClick={() => run(() => updateSettings({ watcher_folders: folders.filter((x) => x !== f) }))}
              >
                {tr("Entfernen", "Remove")}
              </button>
            </div>
          ))}
          <form
            className="flex gap-2"
            onSubmit={async (e) => {
              e.preventDefault();
              if (await run(() => updateSettings({ watcher_folders: [...folders, folder] }))) setFolder("");
            }}
          >
            <input
              aria-label={tr("Ordner freigeben", "Allow folder")}
              placeholder={tr("Vollständiger Pfad des Log-Ordners", "Full path of the log folder")}
              required
              value={folder}
              onChange={(e) => setFolder(e.target.value)}
              className="min-w-0 flex-1 rounded-md bg-deep px-2 py-1.5"
            />
            <button className="button">{tr("Freigeben", "Allow")}</button>
          </form>
        </section>
      </div>
    </Modal>
  );
}
