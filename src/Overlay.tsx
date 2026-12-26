import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { getState, saveBanner, showOverlay, takeUnlocks, type SessionEvent, type Trophy } from "./api";
import { drawScreenshotBanner } from "./lib/drawing";
import Popup, { SessionPopup } from "./Popup";

export async function addBanner(file: string) {
  const { sets } = await getState();
  for (const set of sets) {
    const platinum = set.trophies.find((t) => t.screenshot === file);
    if (platinum) await saveBanner(platinum.id, await drawScreenshotBanner(set, platinum));
  }
}

/** Inhalt des durchsichtigen Fensters, das über dem Spiel liegt. */
export default function Overlay() {
  const [queue, setQueue] = useState<(Trophy | SessionEvent)[]>([]);
  const visible = queue.length > 0;
  const next = queue[0];
  const popup = { hurry: queue.length > 1, onDone: () => setQueue((q) => q.slice(1)) };

  useEffect(() => {
    const load = () =>
      takeUnlocks()
        .then((unlocks) => setQueue((q) => [...q, ...unlocks]))
        .catch(console.error);
    const listeners = Promise.all([
      listen("changed", load),
      listen<string>("platinum-screenshot", (e) => void addBanner(e.payload).catch(console.error)),
      listen<SessionEvent>("session", (e) => setQueue((q) => [...q, e.payload])),
    ]);
    // getState legt den Datenordner für eigene Bilder und Sounds fest.
    void listeners.then(getState).then(load);
    return () => void listeners.then((stops) => stops.forEach((stop) => stop()));
  }, []);

  useEffect(() => void showOverlay(visible).catch(console.error), [visible]);

  return (
    <div role="status" className="flex justify-end p-6">
      {next &&
        ("tier" in next ? (
          <Popup key={next.id} trophy={next} {...popup} />
        ) : (
          <SessionPopup key={next.type + next.started_at} session={next} {...popup} />
        ))}
    </div>
  );
}
