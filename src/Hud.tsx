import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { getState, type State, type Trophy } from "./api";
import { number } from "./lib/format";
import TrophyIcon from "./TrophyIcon";

/** Kleines Fenster mit den angepinnten Trophäen. Ist es nicht fixiert, lässt es sich überall anfassen und verschieben. */
export default function Hud() {
  const [state, setState] = useState<State>();
  useEffect(() => {
    const load = () => getState().then(setState).catch(console.error);
    const unlisten = listen("changed", load);
    void unlisten.then(load);
    return () => void unlisten.then((stop) => stop());
  }, []);
  const pinned = state?.sets.flatMap((s) => s.trophies).filter((t) => t.pinned) ?? [];
  if (!state || !pinned.length) return null;
  const movable = !state.settings.hud_locked;
  return (
    <div className={`m-3 rounded-xl border bg-night/70 p-3 ${movable ? "relative cursor-move border-cyan" : "border-white/15"}`}>
      <PinnedList trophies={pinned} />
      {movable && <div data-tauri-drag-region className="absolute inset-0" />}
    </div>
  );
}

export function PinnedList({ trophies }: { trophies: Trophy[] }) {
  return (
    <ul className="space-y-2.5">
      {trophies.map((t) => (
        <li key={t.id} className="flex items-center gap-3">
          <TrophyIcon tier={t.tier} icon={t.icon} className="h-9 shrink-0" />
          <div className="min-w-0 flex-1">
            <p className="truncate text-sm font-semibold">{t.title}</p>
            <label className="flex items-center gap-2 text-xs text-ice tabular-nums">
              <progress value={t.current_progress} max={t.target_value} />
              <span className="shrink-0">
                {number(t.current_progress)} / {number(t.target_value)}
              </span>
            </label>
          </div>
        </li>
      ))}
    </ul>
  );
}
