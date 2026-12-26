// Nimmt `platini --showcase` Bild für Bild auf und schneidet daraus trailer/platini-showcase.mp4. Aufruf und Fallbacks: docs/building.md, Abschnitt Trailer
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdirSync, readFileSync, renameSync, rmSync } from "node:fs";
import { createServer } from "node:net";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { parseArgs } from "node:util";

const ROOT = join(import.meta.dirname, "..");
const EXE = join(ROOT, "src-tauri/target/release/platini.exe");
const TARGET = join(ROOT, "trailer/platini-showcase.mp4");
const PART = join(ROOT, "trailer/platini-showcase.teil.mp4");
const SOUNDTRACK = join(ROOT, "trailer/soundtrack.mp3");
const FFMPEG = process.env.FFMPEG || "ffmpeg";
const plan = JSON.parse(readFileSync(join(ROOT, "src/showcase/ablauf.json"), "utf8"));

const { values: options } = parseArgs({
  options: { check: { type: "boolean" }, fps: { type: "string", default: "60" }, video: { type: "string" }, start: { type: "string", default: "0" } },
});
const fps = Number(options.fps);
const start = Number(options.start);
if (!(fps >= 1 && fps <= 60)) quit("--fps braucht eine Zahl von 1 bis 60");
if (!(start >= 0)) quit("--start braucht eine Zahl ab 0");

function quit(message) {
  console.error(message);
  process.exit(1);
}

if (!options.check && spawnSync(FFMPEG, ["-version"]).status !== 0) {
  quit(`ffmpeg fehlt, ohne entsteht kein Video. So installierst du es:
  Windows: winget install Gyan.FFmpeg.Essentials   (danach ein neues Terminal öffnen)
  macOS:   brew install ffmpeg
  Linux:   sudo apt install ffmpeg
Liegt es woanders, setze die Umgebungsvariable FFMPEG auf den Pfad. Ansehen kannst du die Vorführung auch ohne: platini --showcase`);
}
if (options.video) {
  if (!existsSync(options.video)) quit(`${options.video} gibt es nicht`);
} else {
  if (process.platform !== "win32") {
    quit(`Bild für Bild geht nur unter Windows, weil nur WebView2 sich so steuern lässt. Auf anderen Systemen:
  1. Vollbild-Aufnahme starten, zum Beispiel mit OBS, und dann: platini --showcase
  2. npm run trailer -- --video aufnahme.mp4 --start <Sekunde, in der die Vorführung beginnt>`);
  }
  if (!existsSync(EXE)) quit("Zuerst bauen: npm run tauri build -- --no-bundle");
}

/** Mischt Bild, Trophäen-Sounds und den optionalen Soundtrack. */
function encoder(input) {
  const hits = plan.popups.map(({ at, tier }) => {
    const file = ["mp3", "wav"].map((end) => join(ROOT, `public/sounds/${tier.toLowerCase()}.${end}`)).find(existsSync);
    if (!file) quit(`Der Sound für ${tier} fehlt. Zuerst: npm run synthesize:sounds`);
    return { at, file };
  });
  const music = existsSync(SOUNDTRACK);
  console.log(music ? "Soundtrack: trailer/soundtrack.mp3" : "Kein trailer/soundtrack.mp3, der Trailer bekommt nur die Trophäen-Sounds");
  const end = plan.seconds;
  const filters = [
    "[0:v]scale=1920:1080:force_original_aspect_ratio=decrease:out_range=tv:out_color_matrix=bt709,pad=1920:1080:-1:-1,setsar=1,format=yuv420p[v]",
    ...hits.map(({ at }, i) => `[${i + 1}:a]aresample=48000,aformat=channel_layouts=stereo,adelay=${Math.round(at * 1000)}:all=1[hit${i}]`),
    `${hits.map((_, i) => `[hit${i}]`).join("")}amix=inputs=${hits.length}:normalize=0,apad,atrim=0:${end}[hits]`,
    ...(music
      ? [
          "[hits]asplit[clear][key]",
          // Jeder Track landet auf derselben Lautheit und weicht zurück, sobald eine Trophäe klingt.
          `[${hits.length + 1}:a]atrim=0:${end},loudnorm=I=-19:TP=-2,aresample=48000,aformat=channel_layouts=stereo,afade=t=in:d=0.4,afade=t=out:st=${end - 2}:d=2[music]`,
          "[music][key]sidechaincompress=threshold=0.02:ratio=8:attack=10:release=600[ducked]",
          "[ducked][clear]amix=inputs=2:normalize=0,alimiter=limit=0.95:level=0[a]",
        ]
      : ["[hits]alimiter=limit=0.95:level=0[a]"]),
  ];
  mkdirSync(join(ROOT, "trailer"), { recursive: true });
  return spawn(
    FFMPEG,
    [
      "-loglevel", "error", "-y", ...input,
      ...hits.flatMap(({ file }) => ["-i", file]),
      ...(music ? ["-stream_loop", "-1", "-i", SOUNDTRACK] : []),
      "-filter_complex", filters.join(";"), "-map", "[v]", "-map", "[a]", "-t", String(end), "-r", String(fps),
      "-c:v", "libx264", "-crf", "17", "-preset", "medium", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709",
      "-c:a", "aac", "-b:a", "256k", "-movflags", "+faststart", PART,
    ],
    { stdio: ["pipe", "inherit", "inherit"] },
  );
}

async function freePort() {
  const server = createServer().listen(0, "127.0.0.1");
  await once(server, "listening");
  const { port } = server.address();
  server.close();
  await once(server, "close");
  return port;
}

/** Startet die angehaltene Vorführung und verbindet sich mit ihrem Fenster. */
async function openShowcase() {
  const port = await freePort();
  const app = spawn(EXE, ["--showcase", "--paused"], {
    stdio: "inherit",
    env: {
      ...process.env,
      // Ein verdecktes Fenster hört sonst auf zu zeichnen.
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --disable-features=CalculateNativeWinOcclusion --disable-renderer-backgrounding --disable-backgrounding-occluded-windows`,
    },
  });
  const close = async () => {
    if (app.exitCode !== null || app.signalCode !== null) return;
    const exited = once(app, "exit");
    app.kill();
    await exited;
  };
  try {
    let page;
    for (let i = 0; !page; i++) {
      if (i > 150 || app.exitCode !== null) throw new Error("Der Showcase startet nicht");
      await sleep(200);
      const pages = await fetch(`http://127.0.0.1:${port}/json`).then((r) => r.json(), () => []);
      page = pages.find((p) => p.type === "page" && p.url.includes("tauri.localhost"));
    }
    const socket = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => ((socket.onopen = resolve), (socket.onerror = () => reject(new Error("Keine Verbindung zum Showcase")))));
    const pending = new Map();
    let id = 0;
    socket.onmessage = ({ data }) => {
      const { id, result, error } = JSON.parse(data);
      const waiting = pending.get(id);
      pending.delete(id);
      if (error) waiting?.reject(new Error(error.message));
      else waiting?.resolve(result);
    };
    socket.onclose = () => pending.forEach(({ reject }) => reject(new Error("Der Showcase wurde geschlossen")));
    const send = (method, params = {}) => new Promise((resolve, reject) => (pending.set(++id, { resolve, reject }), socket.send(JSON.stringify({ id, method, params }))));
    const js = async (expression) => {
      const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
      if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
      return result.value;
    };
    await send("Emulation.setDeviceMetricsOverride", { width: 1920, height: 1080, deviceScaleFactor: 1, mobile: false });
    await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "no-preference" }] });
    for (let i = 0; !(await js("!!window.showcaseSeek")); i++) {
      if (i > 100) throw new Error("Der Showcase wird nicht bereit");
      await sleep(100);
    }
    const seek = async (at) => {
      await js(`showcaseSeek(${at})`);
      const alert = await js('document.querySelector("[role=alert]")?.innerText ?? ""');
      if (alert) throw new Error(`Sekunde ${at}: ${alert}`);
    };
    return { close, js, seek, shot: async () => Buffer.from((await send("Page.captureScreenshot", { format: "jpeg", quality: 96 })).data, "base64") };
  } catch (e) {
    await close();
    throw e;
  }
}

/** Prüft jede Szene ohne ffmpeg, in Schritten von einer halben Sekunde. */
async function check(showcase) {
  const text = () => showcase.js("document.body.innerText");
  const expected = new Map([
    [2.5, "Luna"],
    [4, "Nova"],
    [6.5, "42 / 50"],
    [8.5, "50 / 50"],
    [14, "Platini is tracking your playtime"],
    [16, "playing now"],
    [29, "Windows, Linux and macOS"],
    ...plan.popups.map(({ at, until, tier }) => [Math.ceil(((at + until) / 2) * 2) / 2, { BRONZE: "Fireflies", SILVER: "Through the Mist", GOLD: "Keeper of the Glade", PLATINUM: "Lord of the Forest" }[tier]]),
  ]);
  let found = 0;
  for (let at = 0; at <= plan.seconds; at += 0.5) {
    await showcase.seek(at);
    if (at === 27.5) {
      assert(await showcase.js('document.querySelector("canvas").width === 1600'), "Platin-Card fehlt");
      assert(await showcase.js('[...document.images].some((i) => i.src.includes("mit-banner") && i.naturalWidth === 1920)'), "Platin-Screenshot fehlt");
    }
    const wanted = expected.get(at);
    if (!wanted) continue;
    assert((await text()).includes(wanted), `Bei Sekunde ${at} fehlt „${wanted}“`);
    console.log(`ok   ${at} s: ${wanted}`);
    found++;
  }
  assert.equal(found, expected.size, "Nicht jede Erwartung wurde geprüft");
}

async function record(showcase) {
  const ffmpeg = encoder(["-f", "image2pipe", "-c:v", "mjpeg", "-framerate", String(fps), "-i", "pipe:0"]);
  const exit = once(ffmpeg, "exit");
  ffmpeg.stdin.on("error", () => {}); // Den Grund meldet ffmpeg selbst, der Exit-Code folgt unten.
  const frames = plan.seconds * fps;
  for (let n = 0; n < frames && ffmpeg.exitCode === null; n++) {
    await showcase.seek(n / fps);
    if (!ffmpeg.stdin.write(await showcase.shot())) await Promise.race([once(ffmpeg.stdin, "drain"), exit]);
    if (n % (fps * 5) === 0) console.log(`${n / fps} von ${plan.seconds} s aufgenommen`);
  }
  ffmpeg.stdin.end();
  return exit;
}

async function finish(exit) {
  const [code] = await exit;
  if (code !== 0) {
    rmSync(PART, { force: true });
    throw new Error("ffmpeg ist fehlgeschlagen");
  }
  renameSync(PART, TARGET);
  console.log(`Fertig: ${TARGET}`);
}

try {
  if (options.video) {
    await finish(once(encoder(["-ss", String(start), "-i", options.video]), "exit"));
  } else {
    const showcase = await openShowcase();
    try {
      if (options.check) await check(showcase);
      else await finish(record(showcase));
    } finally {
      await showcase.close();
    }
    if (options.check) console.log("Showcase in Ordnung");
  }
} catch (e) {
  quit(`Abgebrochen: ${e.message}`);
}
process.exit();
