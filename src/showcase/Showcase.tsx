import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { flushSync } from "react-dom";
import { fileUrl, getState, takeUnlocks, type SessionEvent, type State, type Tier, type Trophy } from "../api";
import App from "../App";
import { PinnedList } from "../Hud";
import { drawCard } from "../lib/drawing";
import { setAudioSettings } from "../lib/trophyAudio";
import { addBanner } from "../Overlay";
import Popup, { SessionPopup } from "../Popup";
import TrophyIcon from "../TrophyIcon";
import plan from "./ablauf.json";

declare global {
  interface Window {
    showcasePaused?: boolean;
    /** Schaltet die angehaltene Vorführung auf eine Sekunde vor und wartet, bis alles zu sehen ist. */
    showcaseSeek?: (seconds: number) => Promise<void>;
  }
}

const [WIDTH, HEIGHT] = [1920, 1080];
/** Fenster der App auf der Bühne */
const [APP_WIDTH, APP_HEIGHT] = [1200, 760];
const PINS = ["fireflies", "winter"];

type Key = [at: number, value: number];

/** Wert zwischen zwei Schlüsselbildern, am Anfang und Ende sanft abgebremst */
function track(t: number, keys: Key[]) {
  const next = keys.findIndex(([at]) => at > t);
  if (next === 0) return keys[0][1];
  if (next < 0) return keys[keys.length - 1][1];
  const [[from, a], [to, b]] = [keys[next - 1], keys[next]];
  const x = (t - from) / (to - from);
  return a + (b - a) * (x < 0.5 ? 4 * x ** 3 : 1 - (2 - 2 * x) ** 3 / 2);
}

const fade = (t: number, from: number, to: number, length = 0.5) => track(t, [[from, 0], [from + length, 1], [to - length, 1], [to, 0]]);

const born = new WeakMap<Animation, number>();

/** Stellt CSS-Animationen auf die Uhr der Vorführung, damit jedes Einzelbild stimmt. */
function holdAnimations(t: number) {
  for (const animation of document.getAnimations()) {
    if (!born.has(animation)) {
      born.set(animation, t);
      animation.pause();
    }
    const at = (t - born.get(animation)!) * 1000;
    if (at >= Number(animation.effect!.getComputedTiming().endTime)) animation.finish();
    else animation.currentTime = at;
  }
}

const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

export default function Showcase() {
  const [t, setT] = useState(0);
  const [state, setState] = useState<State>();
  const [unlocks, setUnlocks] = useState<Partial<Record<Tier, Trophy>>>({});
  const [session, setSession] = useState<SessionEvent>();
  const [shot, setShot] = useState("");
  const [error, setError] = useState("");
  const [scale, setScale] = useState(1);
  const card = useRef<HTMLCanvasElement>(null);
  const app = useRef<HTMLDivElement>(null);
  // Für die Uhr, die außerhalb von React läuft
  const ready = useRef({ tiers: new Set<string>(), shot: false, card: false });

  useEffect(() => {
    const fail = (e: unknown) => setError(String(e));
    let stopped = false;
    let fired = 0;
    let filtered = false;

    const load = async () => {
      const [next, fresh] = [await getState(), await takeUnlocks()];
      setState(next);
      // Die erste Freischaltung je Stufe gewinnt, die letzte Gold-Trophäe geht im Platin auf.
      setUnlocks((old) => ({ ...Object.fromEntries(fresh.map((u) => [u.tier, u])), ...old }));
      fresh.forEach((u) => ready.current.tiers.add(u.tier));
    };

    async function advance(now: number) {
      const due = [];
      while (fired < plan.beats.length && plan.beats[fired].at <= now) due.push(plan.beats[fired++].action);
      for (const action of due) {
        const events = await invoke<SessionEvent[]>("showcase_beat", { action });
        if (events[0]) setSession(events[0]);
      }
      if (!filtered && now >= 17) {
        filtered = true;
        [...app.current!.querySelectorAll("button")].find((b) => b.innerText.startsWith("Verdient"))?.click();
      }
      return due.length > 0;
    }

    async function seek(now: number) {
      // Der Beobachter der Datenbank meldet Änderungen nach höchstens 100 ms.
      if (await advance(now)) await pause(350);
      const missing = () =>
        plan.popups.some((p) => p.at <= now && !ready.current.tiers.has(p.tier)) || (now >= 21.3 && !(ready.current.shot && ready.current.card));
      for (let i = 0; missing(); i++) {
        if (i > 200) throw new Error(`Bei Sekunde ${now} fehlt eine Freischaltung`);
        await pause(50);
      }
      flushSync(() => setT(now));
      holdAnimations(now);
      await Promise.all([...document.images].filter((i) => i.src).map((i) => i.decode().catch(() => {})));
    }

    const resize = () => setScale(Math.min(innerWidth / WIDTH, innerHeight / HEIGHT));
    const close = (e: KeyboardEvent) => e.key === "Escape" && void getCurrentWindow().close();
    resize();
    addEventListener("resize", resize);
    addEventListener("keydown", close);

    const listeners = Promise.all([
      listen("changed", () => void load().catch(fail)),
      listen<string>("platinum-screenshot", (e) => {
        addBanner(e.payload)
          .then(getState)
          .then(async (next) => {
            const set = next.sets.find((s) => s.trophies.some((x) => x.screenshot === e.payload))!;
            await drawCard(card.current!, set, next.profile.player_name, false);
            setShot(`${fileUrl("screenshots", e.payload)}?mit-banner`);
            Object.assign(ready.current, { shot: true, card: true });
          })
          .catch(fail);
      }),
    ]);

    void listeners
      .then(load)
      .then(async () => {
        if (window.showcasePaused) {
          // Den Ton mischt das Aufnahmeskript, sonst wäre er doppelt und nicht im Takt.
          setAudioSettings({ volume: 0, muted: true });
          window.showcaseSeek = seek;
          return;
        }
        const start = performance.now();
        const frame = () => {
          if (stopped) return;
          const now = Math.min((performance.now() - start) / 1000, plan.seconds);
          setT(now);
          void advance(now).catch(fail);
          if (now < plan.seconds) requestAnimationFrame(frame);
        };
        requestAnimationFrame(frame);
      })
      .catch(fail);

    return () => {
      stopped = true;
      removeEventListener("resize", resize);
      removeEventListener("keydown", close);
      void listeners.then((stops) => stops.forEach((stop) => stop()));
    };
  }, []);

  const trophies = state?.sets.find((s) => s.id === "nebelwald")?.trophies ?? [];
  // Anders als im echten HUD bleibt die Trophäe nach 50 von 50 stehen, sonst sähe man das Ziel nicht.
  const pinned = PINS.map((slug) => trophies.find((x) => x.slug === slug)).filter((x) => x !== undefined);
  const popup = plan.popups.find((p) => t >= p.at && t < p.until);
  const trophy = popup && unlocks[popup.tier as Tier];
  const platinum = trophy?.tier === "PLATINUM";

  // Kamera über dem App-Fenster: Punkt im Fenster, der in der Bildmitte liegt, und Vergrößerung
  const zoom = track(t, [[1, 1.32], [2, 1.32], [3, 2.3], [5, 2.4], [5.9, 1.32], [13.9, 1.32], [15, 1.7], [16.7, 1.78], [17.6, 1.5], [20.2, 1.56]]);
  const lookX = track(t, [[2, 600], [3, 412], [5, 396], [5.9, 600], [13.9, 600], [15, 560], [16.7, 535], [17.6, 600]]);
  const lookY = track(t, [[2, 380], [3, 215], [5, 225], [5.9, 380], [13.9, 380], [15, 400], [16.7, 400], [17.6, 390]]);
  const scroll = track(t, [[13.4, 0], [14.8, 270], [17, 270], [20.2, 560]]);
  const appIn = track(t, [[0.8, 0], [1.9, 1], [5.3, 1], [6.2, 0], [13, 0], [13.9, 1], [20.3, 1], [21, 0]]);
  const gameZoom = track(t, [[0, 1.12], [6, 1.02], [8.4, 1.1], [13, 1.03], [21, 1.02], [24, 1.14]]);

  const hud = track(t, [[6, 0], [6.6, 1], [10, 1], [10.6, 0]]);
  const flash = track(t, [[23.55, 0], [23.65, 0.95], [24.1, 0]]);
  const shotIn = t >= 23.65 ? track(t, [[27.9, 1], [28.4, 0]]) : 0;
  const shotSize = track(t, [[23.65, 1], [24.6, 0.72], [25.6, 0.72], [26.5, 0.44]]);
  const cardIn = track(t, [[25.6, 0], [26.6, 1]]);
  const outro = track(t, [[27.9, 0], [28.5, 1]]);

  return (
    <div className="fixed inset-0 grid cursor-none place-items-center overflow-hidden bg-black select-none">
      <div className="relative shrink-0 overflow-hidden bg-night" style={{ width: WIDTH, height: HEIGHT, transform: `scale(${scale})` }}>
        <Layer>
          <img src="/showcase/spiel.webp" alt="" className="size-full object-cover" style={{ transform: `scale(${gameZoom})` }} />
        </Layer>
        <Layer opacity={0.72 * appIn} className="bg-night" />
        <Layer opacity={0.85 * track(t, [[24, 0], [24.6, 1]])} className="hero" />

        <Layer opacity={appIn}>
          <div
            ref={app}
            className="absolute overflow-hidden rounded-2xl bg-night shadow-[0_30px_120px_#000c] ring-1 ring-white/25"
            style={{
              width: APP_WIDTH,
              height: APP_HEIGHT,
              transformOrigin: "0 0",
              transform: `translate(${WIDTH / 2 - lookX * zoom}px, ${HEIGHT / 2 - lookY * zoom + (1 - appIn) * 260}px) scale(${zoom})`,
            }}
          >
            <div style={{ transform: `translateY(${-scroll}px)` }}>
              <App />
            </div>
          </div>
        </Layer>

        <Layer opacity={hud}>
          <div
            className="absolute top-10 left-10 w-80 rounded-xl border border-white/15 bg-night/80 p-4 shadow-2xl"
            style={{ transformOrigin: "0 0", transform: `translateX(${(hud - 1) * 120}px) scale(${track(t, [[6.4, 1.7], [7.2, 2.15], [8.6, 2.15], [9.5, 1.7]])})` }}
          >
            <PinnedList trophies={pinned} />
          </div>
        </Layer>

        {trophy && (
          <Layer key={trophy.id} opacity={track(t, [[popup.until - 0.25, 1], [popup.until, 0]])}>
            {platinum && <div className="absolute inset-0" style={{ background: "radial-gradient(circle at 72% 24%, #45e0ff66, transparent 55%)", opacity: fade(t, popup.at, popup.until) }} />}
            <div className="absolute top-14 right-14 w-88" style={{ transformOrigin: "100% 0", transform: `scale(${platinum ? 2.6 : 2})` }}>
              <Popup trophy={trophy} hurry={false} onDone={() => {}} />
            </div>
          </Layer>
        )}
        {session && t >= 13.2 && (
          <Layer opacity={track(t, [[15.2, 1], [15.6, 0]])}>
            <div className="absolute top-12 right-12 w-88" style={{ transformOrigin: "100% 0", transform: "scale(1.7)" }}>
              <SessionPopup session={session} hurry={false} onDone={() => {}} />
            </div>
          </Layer>
        )}

        <Layer opacity={shotIn}>
          {shot && (
            <img
              src={shot}
              alt=""
              className="absolute inset-0 size-full rounded-2xl shadow-[0_30px_120px_#000c] ring-4 ring-white/90"
              style={{
                transform: `translate(${track(t, [[25.6, 0], [26.5, -450]])}px, ${track(t, [[23.65, 0], [24.6, -40], [25.6, -40], [26.5, -210]])}px) scale(${shotSize}) rotate(${track(t, [[23.65, 0], [24.6, -2], [25.6, -2], [26.5, -5]])}deg)`,
              }}
            />
          )}
        </Layer>
        <Layer opacity={cardIn * (1 - outro)}>
          <canvas
            ref={card}
            className="absolute rounded-3xl shadow-[0_30px_120px_#000c] ring-2 ring-platinum/70"
            style={{ left: 760, top: 300, width: 1080, height: 607.5, transform: `translateY(${(1 - cardIn) * 700}px) rotate(${(1 - cardIn) * 8 + 1.5}deg)` }}
          />
        </Layer>
        <Layer opacity={flash} className="bg-white" />

        <Caption t={t} from={2.6} to={5.4} dense>Dein Level, von 1 bis 999</Caption>
        <Caption t={t} from={6.5} to={9.6}>Fortschritt direkt im Spiel</Caption>
        <Caption t={t} from={9.9} to={12.8}>Popups für jede Trophäe</Caption>
        <Caption t={t} from={14.4} to={16.9} dense>Platini zählt deine Spielzeit</Caption>
        <Caption t={t} from={17.4} to={20.4} dense>Alles, was du geholt hast</Caption>
        <Caption t={t} from={21.4} to={23.5}>Alle Trophäen? Platin.</Caption>
        <Caption t={t} from={24.2} to={25.8}>Der Moment als Screenshot</Caption>
        <Caption t={t} from={26.3} to={28}>Deine Card zum Teilen</Caption>

        <Layer opacity={outro} className="hero grid place-items-center">
          <div className="text-center" style={{ transform: `scale(${track(t, [[28, 0.94], [30, 1.03]])})` }}>
            <div className="flex items-end justify-center gap-10">
              <TrophyIcon tier="BRONZE" className="h-56" />
              <TrophyIcon tier="GOLD" className="h-72" />
              <TrophyIcon tier="PLATINUM" className="platinum-glow h-108" />
              <TrophyIcon tier="SILVER" className="h-72" />
              <TrophyIcon tier="BRONZE" className="h-56" />
            </div>
            <p className="mt-10 text-[150px] leading-none font-bold tracking-tight">Platini</p>
            <p className="mt-6 text-5xl text-ice">Windows, Linux und macOS</p>
          </div>
        </Layer>
        <Layer opacity={track(t, [[0, 1], [0.6, 0]])} className="bg-black" />

        {error && (
          <p role="alert" className="absolute inset-x-0 top-0 bg-red-700 p-4 text-2xl">
            {error}
          </p>
        )}
      </div>
    </div>
  );
}

function Layer({ opacity = 1, className = "", children }: { opacity?: number; className?: string; children?: ReactNode }) {
  const style: CSSProperties = { opacity, visibility: opacity > 0 ? "visible" : "hidden" };
  return (
    <div className={`absolute inset-0 ${className}`} style={style}>
      {children}
    </div>
  );
}

/** `dense` deckt den Text der App hinter dem Untertitel ab. */
function Caption({ t, from, to, dense, children }: { t: number; from: number; to: number; dense?: boolean; children: ReactNode }) {
  const shown = fade(t, from, to, 0.45);
  return (
    <Layer opacity={shown}>
      <div className={`absolute inset-x-0 bottom-0 bg-linear-to-t to-transparent ${dense ? "h-80 from-night from-55%" : "h-64 from-night/90"}`} />
      <p className="absolute bottom-16 left-20 text-7xl font-bold tracking-tight" style={{ transform: `translateX(${(1 - shown) * -40}px)` }}>
        {children}
      </p>
    </Layer>
  );
}
