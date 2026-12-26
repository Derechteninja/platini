import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { emitEvent, fileUrl, getState, resetDemo, switchProfile, TIER_NAME, type State, type Tier, type Trophy, type TrophySet } from "./api";
import Activity from "./Activity";
import AudioControls from "./AudioControls";
import CardDialog from "./CardDialog";
import { date, number, playtime } from "./lib/format";
import { TIER_COLOR, TierBadge } from "./Popup";
import ProfilesDialog from "./ProfilesDialog";
import SettingsDialog from "./SettingsDialog";
import TrophyDialog from "./TrophyDialog";
import TrophyIcon from "./TrophyIcon";
import WatchersDialog from "./WatchersDialog";
import { tr } from "./lib/i18n";

const FILTERS = {
  all: () => true,
  earned: (t: Trophy) => t.unlocked_at !== null,
  open: (t: Trophy) => t.unlocked_at === null,
  hidden: (t: Trophy) => t.is_hidden,
};
const FILTER_NAME = { all: tr("Alle", "All"), earned: tr("Verdient", "Earned"), open: tr("Offen", "Locked"), hidden: tr("Versteckt", "Hidden") };

const LINEUP: [Tier, string][] = [
  ["BRONZE", "h-20"],
  ["GOLD", "h-28"],
  ["PLATINUM", "h-44"],
  ["SILVER", "h-28"],
  ["BRONZE", "h-20"],
];

export default function App() {
  const [state, setState] = useState<State>();
  const [error, setError] = useState("");
  const [setId, setSetId] = useState("");
  const [filter, setFilter] = useState<keyof typeof FILTERS>("all");
  const [dialog, setDialog] = useState<DialogName | number | null>(null);

  /** Führt eine Aktion aus und lädt den neuen Stand. `false` heißt: fehlgeschlagen, die Meldung steht in `error`. */
  async function run(action: () => Promise<unknown>) {
    try {
      await action();
      setState(await getState());
      setError("");
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    }
  }

  useEffect(() => {
    // Hier bleibt eine Fehlermeldung stehen: Hintergrund-Änderungen sollen sie nicht wegwischen.
    const unlisten = listen("changed", () => getState().then(setState, (e) => setError(String(e))));
    run(() => unlisten);
    return () => void unlisten.then((stop) => stop());
  }, []);

  const set = [setId, state?.games[0]?.set_id].map((id) => state?.sets.find((s) => s.id === id)).find(Boolean) ?? state?.sets[0];
  const selected = set?.trophies.find((t) => t.id === dialog);
  const open = (next: typeof dialog) => {
    setError("");
    setDialog(next);
  };
  const dialogProps = { error, run, onClose: () => open(null) };

  return (
    <>
      {[...(error && dialog === null ? [error] : []), ...(state?.warnings ?? [])].map((message) => (
        <p key={message} role="alert" className="bg-red-700 px-6 py-2 text-sm">
          {message}
        </p>
      ))}
      {state && set && (
        <>
          <Hero state={state} set={set} onSelect={setSetId} onOpen={open} run={run} />
          <main className="mx-auto max-w-6xl px-6 pb-8">
            <PlatinumBanner set={set} onOpen={open} />
            <div className="mt-6 mb-3 flex flex-wrap gap-2">
              {(Object.keys(FILTERS) as (keyof typeof FILTERS)[]).map((name) => (
                <button
                  key={name}
                  className={`button ${filter === name ? "bg-royal hover:bg-royal" : ""}`}
                  aria-pressed={filter === name}
                  onClick={() => setFilter(name)}
                >
                  {FILTER_NAME[name]} <span className="text-mist tabular-nums">{set.trophies.filter(FILTERS[name]).length}</span>
                </button>
              ))}
              <AudioControls />
            </div>
            <Activity games={state.games} sets={state.sets} run={run} />
            <TrophyList trophies={set.trophies.filter(FILTERS[filter])} onOpen={open} />
          </main>
          {set.id === "demo" && <DemoBar set={set} run={run} />}
          {dialog === "settings" && <SettingsDialog state={state} {...dialogProps} />}
          {dialog === "profiles" && <ProfilesDialog profiles={state.profiles} {...dialogProps} />}
          {dialog === "watchers" && <WatchersDialog state={state} {...dialogProps} />}
          {dialog === "card" && <CardDialog set={set} playerName={state.profile.player_name} {...dialogProps} />}
          {selected && <TrophyDialog trophy={selected} {...dialogProps} />}
        </>
      )}
    </>
  );
}

type DialogName = "settings" | "card" | "profiles" | "watchers";
type Open = (dialog: DialogName | number) => void;
type Run = (action: () => Promise<unknown>) => void;

function Hero({ state, set, onSelect, onOpen, run }: { state: State; set: TrophySet; onSelect: (id: string) => void; onOpen: Open; run: Run }) {
  const earned = set.trophies.filter(FILTERS.earned).length;
  const percent = Math.floor((earned / (set.trophies.length || 1)) * 100);
  return (
    <header className="hero">
      <ProfileBar state={state} onOpen={onOpen} run={run} />
      <div className="mx-auto flex max-w-6xl flex-wrap items-end justify-between gap-x-10 gap-y-6 px-6 pt-6 pb-10">
        <div className="min-w-72 flex-1">
          <h1 className="text-4xl font-bold tracking-tight">Platini</h1>
          {state.sets.length > 1 ? (
            <select
              aria-label={tr("Trophäen-Set", "Trophy set")}
              className="mt-1 -ml-2 max-w-full rounded bg-night/60 px-1 py-1"
              value={set.id}
              onChange={(e) => onSelect(e.target.value)}
            >
              {state.sets.map((s) => (
                <option key={s.id} value={s.id} className="bg-night">
                  {s.title}
                </option>
              ))}
            </select>
          ) : (
            <p className="mt-1 text-lg text-ice">{set.title}</p>
          )}
          <div className="mt-6 flex flex-wrap items-end gap-6">
            <label className="w-56">
              <span className="text-3xl font-semibold tabular-nums">{percent}{tr(" %", "%")}</span>
              <progress className="my-2" value={earned} max={set.trophies.length || 1} />
              <span className="text-sm text-ice">
                {earned} {tr("von", "of")} {set.trophies.length} {tr("Trophäen", "trophies")}
                {set.playtime_seconds > 0 && `, ${playtime(set.playtime_seconds)} ${tr("gespielt", "played")}`}
              </span>
            </label>
            <button className="button" onClick={() => onOpen("card")}>
              {tr("Platin-Card", "Platinum card")}
            </button>
          </div>
        </div>
        <div className="lineup flex items-end gap-3">
          {LINEUP.map(([tier, size], i) => (
            <TrophyIcon key={i} tier={tier} className={size} />
          ))}
        </div>
      </div>
    </header>
  );
}

function ProfileBar({ state: { profile, profiles }, onOpen, run }: { state: State; onOpen: Open; run: Run }) {
  const { level, level_points, level_target } = profile;
  const top = level === 999;
  const share = top ? 1 : level_points / level_target;
  return (
    <section aria-label={tr("Profil", "Profile")} className="mx-auto flex max-w-6xl flex-wrap items-center gap-x-5 gap-y-3 px-6 pt-5">
      <div className="relative size-20 shrink-0">
        <svg viewBox="0 0 80 80" className="size-full -rotate-90" fill="none" strokeWidth="6" aria-hidden="true">
          <circle cx="40" cy="40" r="35" className="stroke-white/20" />
          <circle cx="40" cy="40" r="35" className="stroke-cyan" strokeLinecap="round" pathLength="1" strokeDasharray={`${share} 2`} opacity={share && 1} />
        </svg>
        <span className="absolute inset-0 grid place-items-center text-2xl font-bold tabular-nums">{level}</span>
      </div>
      <div className="min-w-0 flex-1">
        <p className="flex items-center gap-2 text-xl font-semibold">
          {profiles.length > 1 ? (
            <select
              aria-label={tr("Aktives Profil", "Active profile")}
              title={tr("Aktives Profil", "Active profile")}
              className="-ml-1 max-w-56 truncate rounded bg-night/60 px-1 py-0.5"
              value={profile.id}
              onChange={(e) => run(() => switchProfile(Number(e.target.value)))}
            >
              {profiles.map((p) => (
                <option key={p.id} value={p.id} className="bg-night">
                  {p.name}
                </option>
              ))}
            </select>
          ) : (
            <span className="truncate">{profile.player_name}</span>
          )}
          <svg viewBox="0 0 24 24" className={`size-6 shrink-0 ${TIER_COLOR[profile.rank]}`} fill="currentColor" role="img" aria-label={`${tr("Rang", "Rank")} ${TIER_NAME[profile.rank]}`}>
            <path d="M12 1.500l3.200 6.700 7.300 1-5.300 5.100 1.300 7.300L12 18.100l-6.500 3.500 1.300-7.300L1.500 9.200l7.300-1Z" />
          </svg>
        </p>
        <p className="text-sm text-ice">
          Level {level}, {number(profile.points)} {tr("Punkte", "points")}
          {!top && tr(`, noch ${number(level_target - level_points)} bis Level ${level + 1}`, `, ${number(level_target - level_points)} to level ${level + 1}`)}
        </p>
      </div>
      <dl className="flex gap-4" aria-label={tr("Alle verdienten Trophäen", "All earned trophies")}>
        {(["PLATINUM", "GOLD", "SILVER", "BRONZE"] as Tier[]).map((tier) => (
          <div key={tier} className="flex items-center gap-1.5" title={TIER_NAME[tier]}>
            <dt>
              <TrophyIcon tier={tier} className="h-7" />
              <span className="sr-only">{TIER_NAME[tier]}</span>
            </dt>
            <dd className="font-semibold tabular-nums">{number(profile.earned[tier])}</dd>
          </div>
        ))}
      </dl>
      <div className="flex gap-2">
        <button className="button" onClick={() => onOpen("profiles")}>
          {tr("Profile", "Profiles")}
        </button>
        <button className="button" onClick={() => onOpen("watchers")}>
          {tr("Log-Watcher", "Log watchers")}
        </button>
        <button className="button" onClick={() => onOpen("settings")}>
          {tr("Einstellungen", "Settings")}
        </button>
      </div>
    </section>
  );
}

function PlatinumBanner({ set, onOpen }: { set: TrophySet; onOpen: Open }) {
  const platinum = set.trophies.find((t) => t.tier === "PLATINUM");
  if (!platinum) return null;
  const open = set.trophies.filter((t) => t.is_base_game && t !== platinum && t.unlocked_at === null).length;
  const earned = platinum.unlocked_at !== null;
  return (
    <section
      className={`flex items-center gap-5 rounded-xl border p-4 ${earned ? "border-platinum bg-royal" : "border-white/15 bg-deep/50"}`}
    >
      <TrophyIcon tier="PLATINUM" className={`h-16 ${earned ? "platinum-glow" : "opacity-50 grayscale"}`} />
      <div>
        <h2 className="text-lg font-semibold">
          {earned
            ? tr(`Platin verdient am ${date(platinum.unlocked_at!)}`, `Platinum earned on ${date(platinum.unlocked_at!)}`)
            : tr(`Noch ${open} Basis-Trophäe${open === 1 ? "" : "n"} bis Platin`, `${open} base ${open === 1 ? "trophy" : "trophies"} to platinum`)}
        </h2>
        <p className="text-sm text-ice">{platinum.title}</p>
      </div>
      {platinum.screenshot && (
        <button className="ml-auto cursor-pointer" onClick={() => onOpen(platinum.id)} title={tr("Platin-Screenshot ansehen", "View platinum screenshot")}>
          <img src={fileUrl("screenshots", platinum.screenshot)} alt={tr("Platin-Screenshot ansehen", "View platinum screenshot")} className="h-16 rounded" />
        </button>
      )}
    </section>
  );
}

function TrophyList({ trophies, onOpen }: { trophies: Trophy[]; onOpen: Open }) {
  if (!trophies.length) return <p className="py-10 text-center text-mist">{tr("Keine Trophäen in dieser Ansicht.", "No trophies in this view.")}</p>;
  return (
    <ul className="grid gap-2 md:grid-cols-2">
      {trophies.map((t) => {
        const earned = t.unlocked_at !== null;
        return (
          <li key={t.id} className={`relative flex items-center gap-4 rounded-lg p-3 hover:bg-royal/60 ${earned ? "bg-deep" : "bg-deep/35"}`}>
            <TrophyIcon tier={t.tier} icon={t.icon} className={`h-14 shrink-0 ${earned ? "" : "opacity-45 grayscale-60"}`} />
            <div className="min-w-0 flex-1">
              <h3 className="font-semibold">
                {/* after:inset-0 macht die ganze Zeile klickbar */}
                <button className="cursor-pointer text-left after:absolute after:inset-0" onClick={() => onOpen(t.id)}>
                  {t.title}
                </button>
              </h3>
              <p className="text-sm text-mist">{t.description}</p>
              {t.unlock_type === "PROGRESS" && !earned && (
                <label className="mt-2 flex items-center gap-3 text-xs text-ice tabular-nums">
                  <progress value={t.current_progress} max={t.target_value} />
                  <span className="shrink-0">
                    {number(t.current_progress)} / {number(t.target_value)}
                  </span>
                </label>
              )}
              {t.tampered && <p className="mt-1 text-xs text-gold">{tr("Ungültige Signatur, Fortschritt zählt nicht", "Invalid signature, progress does not count")}</p>}
            </div>
            <div className="shrink-0 text-right text-xs text-mist">
              <TierBadge tier={t.tier} />
              {!t.is_base_game && <p className="mt-1">DLC</p>}
              {t.pinned && <p className="mt-1 text-cyan">{tr("Angepinnt", "Pinned")}</p>}
              {earned && <p className="mt-1">{date(t.unlocked_at!)}</p>}
            </div>
          </li>
        );
      })}
    </ul>
  );
}

function DemoBar({ set, run }: { set: TrophySet; run: (action: () => Promise<unknown>) => void }) {
  const events = set.trophies.filter((t) => t.tier !== "PLATINUM");
  const [slug, setSlug] = useState(events[0].slug);
  const [amount, setAmount] = useState(1);
  const open = events.filter((t) => t.unlocked_at === null);
  const unlock = (t: Trophy) => emitEvent(set.id, t.slug, t.target_value);
  return (
    <form
      className="sticky bottom-0 border-t border-white/15 bg-night"
      onSubmit={(e) => {
        e.preventDefault();
        run(() => emitEvent(set.id, slug, amount));
      }}
    >
      <div className="mx-auto flex max-w-6xl flex-wrap items-center gap-2 px-6 py-3 text-sm">
        <strong className="mr-2">Demo</strong>
        <select aria-label="Event" className="rounded-md bg-deep px-2 py-1.5" value={slug} onChange={(e) => setSlug(e.target.value)}>
          {events.map((t) => (
            <option key={t.id} value={t.slug}>
              {t.slug} ({TIER_NAME[t.tier]})
            </option>
          ))}
        </select>
        <input
          aria-label={tr("Menge", "Amount")}
          type="number"
          min={1}
          required
          className="w-20 rounded-md bg-deep px-2 py-1.5"
          value={amount || ""}
          onChange={(e) => setAmount(e.target.valueAsNumber)}
        />
        <button className="button bg-royal">{tr("Event auslösen", "Send event")}</button>
        <button type="button" className="button" disabled={!open.length} onClick={() => run(() => unlock(open[0]))}>
          {tr("Nächste freischalten", "Unlock next")}
        </button>
        <button
          type="button"
          className="button"
          disabled={!open.length}
          onClick={() =>
            run(async () => {
              for (const t of open) await unlock(t);
            })
          }
        >
          {tr("Alle freischalten", "Unlock all")}
        </button>
        <button type="button" className="button ml-auto" onClick={() => run(resetDemo)}>
          {tr("Demo zurücksetzen", "Reset demo")}
        </button>
      </div>
    </form>
  );
}
