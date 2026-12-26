import { linkGame, type Game, type TrophySet } from "./api";
import { date, playtime } from "./lib/format";
import { tr } from "./lib/i18n";

const LAUNCHER: Record<string, string> = {
  steam: "Steam",
  heroic: "Heroic",
  lutris: "Lutris",
  faugus: "Faugus",
  epic: "Epic Games",
  gog: "GOG",
  ubisoft: "Ubisoft",
  rockstar: "Rockstar",
  java: "Java",
  exe: tr("Ohne Launcher", "No launcher"),
};

/** Vom aktiven Profil gespielte Spiele mit erfasster Zeit */
export default function Activity({ games, sets, run }: { games: Game[]; sets: TrophySet[]; run: (action: () => Promise<unknown>) => void }) {
  if (!games.length) return null;
  return (
    <section aria-labelledby="activity" className="mb-4">
      <h2 id="activity" className="mb-2 font-semibold">
        {tr("Zuletzt gespielt", "Recently played")}
      </h2>
      <div className="flex gap-2 overflow-x-auto pb-2">
        {games.map((g) => (
          <article key={g.id} className={`w-60 shrink-0 rounded-lg border p-3 ${g.running ? "border-cyan bg-deep" : "border-transparent bg-deep/50"}`}>
            <h3 className="truncate font-semibold" title={g.title}>
              {g.title}
            </h3>
            <p className="text-lg tabular-nums">{playtime(g.seconds)}</p>
            <p className="text-xs text-mist">
              {LAUNCHER[g.id.split(":")[0]]}, {g.running ? <span className="text-cyan">{tr("läuft gerade", "playing now")}</span> : `${tr("zuletzt am", "last played")} ${date(g.last_played)}`}
            </p>
            <select
              aria-label={`${tr("Trophäen-Set für", "Trophy set for")} ${g.title}`}
              className="mt-2 w-full rounded bg-night/60 px-1 py-1 text-xs"
              value={g.ignored ? "ignore" : g.set_id === null ? "" : `set:${g.set_id}`}
              onChange={(e) => {
                const value = e.target.value;
                run(() => linkGame(g.id, value.startsWith("set:") ? value.slice(4) : null, value === "ignore"));
              }}
            >
              <option value="">{tr("Keinem Set zugeordnet", "No set assigned")}</option>
              {sets.map((s) => (
                <option key={s.id} value={`set:${s.id}`}>
                  Set: {s.title}
                </option>
              ))}
              <option value="ignore">{tr("Nicht mehr erfassen", "Stop tracking")}</option>
            </select>
          </article>
        ))}
      </div>
    </section>
  );
}
