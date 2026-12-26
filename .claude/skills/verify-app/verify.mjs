// Steuert die gebaute App über den Debug-Port von WebView2. Ablauf und Folgen: siehe SKILL.md.
import assert from "node:assert/strict";
import { execSync, spawn, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const EXE = "src-tauri/target/release/platini.exe";
const CLI = "src-tauri/target/release/platini-cli.exe";
const PORT = 9333;
const DATA = join(process.env.APPDATA, "Platini");
const shots = mkdtempSync(join(tmpdir(), "platini-verify-"));

assert(!execSync('tasklist /FI "IMAGENAME eq platini.exe"').includes("platini.exe"), "Platini läuft bereits, bitte zuerst schließen");

const cli = (...args) => spawnSync(CLI, args, { encoding: "utf8" });
const pictures = () => (existsSync(join(DATA, "screenshots")) ? readdirSync(join(DATA, "screenshots")) : []);

async function until(check, what, timeout = 10_000) {
  for (const end = Date.now() + timeout; Date.now() < end; await sleep(150)) {
    if (await check()) return console.log("ok  ", what);
  }
  assert.fail(`Zeitüberschreitung: ${what}`);
}

async function launch() {
  const app = spawn(EXE, {
    stdio: "inherit",
    env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` },
  });
  try {
    let main, overlay, hud;
    await until(async () => {
      const pages = await fetch(`http://127.0.0.1:${PORT}/json`).then((r) => r.json(), () => []);
      main = pages.find((p) => p.title === "Platini");
      overlay = pages.find((p) => p.title === "Platini Overlay");
      hud = pages.find((p) => p.title === "Platini HUD");
      return main && overlay && hud;
    }, "App, Overlay und HUD gestartet", 20_000);
    const page = await connect(main);
    await until(async () => (await page.text("header")).includes("Platini"), "Galerie geladen");
    return {
      ...page,
      overlay: await connect(overlay),
      hud: await connect(hud),
      close: async () => {
        const exited = new Promise((resolve) => app.once("exit", resolve));
        app.kill();
        await exited;
      },
    };
  } catch (e) {
    app.kill();
    throw e;
  }
}

async function connect(page) {
    const ws = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => ((ws.onopen = resolve), (ws.onerror = reject)));
    let id = 0;
    const pending = {};
    ws.onmessage = ({ data }) => {
      const message = JSON.parse(data);
      pending[message.id]?.(message.result);
    };
    const send = (method, params = {}) =>
      new Promise((resolve) => ((pending[++id] = resolve), ws.send(JSON.stringify({ id, method, params }))));
    const js = async (expression) => {
      const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, returnByValue: true });
      assert(!exceptionDetails, exceptionDetails?.exception?.description);
      return result.value;
    };
    const text = (selector) => js(`document.querySelector(${JSON.stringify(selector)})?.innerText ?? ""`);
    return {
      send,
      js,
      text,
      click: (label) => js(`[...document.querySelectorAll("button")].find((b) => b.innerText.startsWith("${label}")).click()`),
      shot: async (name) =>
        writeFileSync(join(shots, `${name}.png`), Buffer.from((await send("Page.captureScreenshot")).data, "base64")),
    };
}

// Eigenes Profil, damit der Spielstand des Nutzers unberührt bleibt
const PROFILE = "Platini-Prüflauf";
const player = cli("profile", "list").stdout.split(/\r?\n/).find((l) => l.startsWith("* ")).slice(2);
assert.notEqual(player, PROFILE, "Ein abgebrochener Prüflauf ist noch aktiv, bitte zuerst das Profil wechseln");
cli("profile", "delete", PROFILE, "--confirm"); // Rest eines abgebrochenen Laufs
for (const step of ["create", "switch"]) assert.equal(cli("profile", step, PROFILE).status, 0);

let app = await launch();
// Auch den Teilfortschritt prüfen: "0 von 15" gilt schon vor dem Zurücksetzen, wenn noch nichts verdient ist.
const isReset = async () => (await app.text("header")).includes("0 von 15") && /\s0 \/ 100/.test(await app.text("main"));
try {
  await app.click("Demo zurücksetzen");
  await until(isReset, "Demo zurückgesetzt");
  await app.close();

  const emitted = cli("emit", "demo", "photo");
  assert.equal(emitted.status, 0, emitted.stderr);
  assert.deepEqual(JSON.parse(emitted.stdout).map((t) => t.slug), ["photo"]);
  assert.notEqual(cli("emit", "demo", "platinum").status, 0, "Platin darf kein Event haben");

  app = await launch();
  await until(async () => (await app.overlay.text("[role=status]")).includes("Schnappschuss"), "Verpasstes Popup beim Start");
  await sleep(700);
  await app.shot("1-start");

  assert.equal(cli("emit", "demo", "defeat_100", "--amount", "40").status, 0);
  await until(async () => (await app.text("main")).includes("40 / 100"), "Fortschritt aus fremdem Prozess live");
  assert(!(await app.text("main")).includes("Hinter der Wand"), "Versteckte Trophäe ist sichtbar");

  for (const [filter, count] of [["Verdient", 1], ["Offen", 14], ["Versteckt", 2], ["Alle", 15]]) {
    await app.click(filter);
    await until(async () => (await app.js('document.querySelectorAll("main li").length')) === count, `Filter ${filter}: ${count}`);
  }

  // Pin, Spoiler-Schutz und Mini-HUD
  const dialog = () => app.text("dialog[open]");
  await app.click("Hundertfach bewährt");
  await until(async () => (await dialog()).includes("40 / 100"), "Detailansicht");
  if ((await dialog()).includes("anpinnen")) await app.click("Ans Mini-HUD anpinnen");
  await until(async () => (await app.hud.text("body")).includes("40 / 100"), "Mini-HUD zeigt die angepinnte Trophäe");
  await app.click("Schließen");
  await app.click("Versteckte Trophäe");
  await until(async () => (await dialog()).includes("Spoiler trotzdem anzeigen"), "Spoiler-Schutz");
  assert(!(await dialog()).includes("Jenseits des Horizonts"), "Spoiler steht schon vor dem Klick da");
  await app.click("Spoiler trotzdem anzeigen");
  await until(async () => (await dialog()).includes("Jenseits des Horizonts"), "Spoiler aufgedeckt");
  await app.click("Schließen");

  // API: Der Port steht in den Einstellungen, das Token im Datenordner.
  await app.click("Einstellungen");
  await until(async () => (await dialog()).includes("Port der API"), "Einstellungen offen");
  const api = `127.0.0.1:${await app.js('document.querySelector("dialog input[type=number]").value')}/api/v1`;
  await app.shot("1-einstellungen");
  await app.click("Schließen");
  const token = readFileSync(join(DATA, "api-token"), "utf8");
  assert.equal((await fetch(`http://${api}/profile`)).status, 401);
  const stream = new WebSocket(`ws://${api}/stream?token=${token}`);
  const live = [];
  stream.onmessage = ({ data }) => live.push(JSON.parse(data));
  await new Promise((resolve, reject) => ((stream.onopen = resolve), (stream.onerror = reject)));
  const posted = await fetch(`http://${api}/events`, {
    method: "POST",
    headers: { Authorization: `Bearer ${token}`, "Content-Type": "application/json" },
    body: JSON.stringify({ set_id: "demo", event_key: "defeat_100", amount: 2 }),
  });
  assert.equal(posted.status, 200);
  await until(() => live.some((e) => e.type === "progress" && e.trophy.current_progress === 42), "API-Ereignis im WebSocket-Stream");
  await until(async () => (await app.hud.text("body")).includes("42 / 100"), "Mini-HUD aktualisiert sich live");
  stream.close();
  assert.equal(JSON.parse(cli("webhook", "demo", "defeat_100", "--amount", "3", "--dry-run").stdout).dry_run, true);
  assert.equal(cli("webhook", "demo", "defeat_100", "--amount", "3").status, 0);
  await until(async () => (await app.hud.text("body")).includes("45 / 100"), "Webhook zählt, Probelauf nicht");

  // Audio: gestartete Tonquellen zählen, die Einstellungen des Nutzers danach zurückschreiben
  for (const page of [app, app.overlay]) await page.js(`window.savedAudio = localStorage.getItem("platini-audio"); window.starts = [];
    for (const type of [AudioBufferSourceNode, OscillatorNode]) {
      const start = type.prototype.start;
      type.prototype.start = function (...args) { starts.push(type.name + ":" + this.context.state); return start.apply(this, args); };
    }`);
  const mute = 'document.querySelector("[aria-label=Stummschalten]")';
  if (await app.js(`${mute}.ariaPressed === "true"`)) await app.js(`${mute}.click()`);
  await sleep(200);
  for (const tier of ["Bronze", "Silber", "Gold", "Platin"]) {
    await app.js(`starts.length = 0; document.querySelector('[aria-label="${tier}-Sound anhören"]').click()`);
    await until(() => app.js("starts.length > 0"), `${tier}-Sound`);
    console.log("     Quelle:", (await app.js("starts[0]")).startsWith("AudioBufferSourceNode") ? "Datei" : "Ersatzklang");
  }
  await app.js(`${mute}.click()`);
  await until(() => app.js('document.querySelector("[aria-label=Gold-Sound\\\\ anhören]").disabled'), "Stummschalten sperrt das Vorhören");
  await app.js(`starts.length = 0; ${mute}.click()`);

  const before = pictures();
  assert.equal(cli("unlock", "demo", "first_boss").status, 0);
  await until(async () => (await app.text("header")).includes("2 von 15"), "platini-cli unlock");
  await sleep(1500);
  assert.deepEqual(pictures(), before, "Screenshot ohne Platin");
  await app.click("Alle freischalten");
  await until(async () => (await app.text("header")).includes("15 von 15"), "Alle Trophäen verdient");
  // "running" heißt: Der Browser blockiert den Ton nicht, obwohl im Overlay nie geklickt wird.
  await until(() => app.overlay.js("starts.length > 0 && starts.at(-1).endsWith(':running')"), "Popup spielt Sound");
  assert((await app.text("main")).includes("Platin verdient am"), "Platin-Banner fehlt");
  await until(async () => (await app.overlay.text("[role=status]")).includes("Legende der Sterne"), "Platin-Popup", 40_000);
  await sleep(1100);
  await app.shot("2-platin");
  await app.overlay.shot("2-platin-overlay");

  await until(() => pictures().length > before.length, "Screenshot bei Platin");
  await until(() => app.js('!!document.querySelector("main section img[alt*=Screenshot]")?.naturalWidth'), "Screenshot in der Galerie");
  await app.click("Platin-Card");
  await until(() => app.js('document.querySelector("dialog canvas")?.width === 1600'), "Platin-Card gezeichnet");
  await sleep(500);
  assert.equal(await app.text("dialog [role=alert]"), "");
  await app.shot("2-card");
  await app.click("Schließen");
  // Zeigt den Desktop, deshalb nicht liegen lassen
  for (const file of pictures().filter((f) => !before.includes(f))) unlinkSync(join(DATA, "screenshots", file));

  await app.send("Emulation.setDeviceMetricsOverride", { width: 640, height: 900, deviceScaleFactor: 1, mobile: false });
  await sleep(300);
  await app.shot("3-schmal");
  assert(!(await app.js("document.documentElement.scrollWidth > innerWidth")), "Schmales Fenster läuft seitlich über");

  await app.click("Demo zurücksetzen");
  await until(isReset, "Demo wieder leer");
  assert((await app.text("[aria-label=Profil] select")).includes(PROFILE), "Aktives Profil fehlt im Kopf");
  assert.equal(cli("profile", "switch", player).status, 0);
  await until(() => app.js(`document.querySelector("[aria-label=Profil] select").selectedOptions[0].text === ${JSON.stringify(player)}`), "Profilwechsel kommt in der App an");
  await app.js('savedAudio === null ? localStorage.removeItem("platini-audio") : localStorage.setItem("platini-audio", savedAudio)');
} finally {
  await Promise.race([app.close(), sleep(3000)]);
  cli("profile", "switch", player);
  cli("profile", "delete", PROFILE, "--confirm");
}
console.log(`Alles bestanden. Screenshots: ${shots}`);
process.exit();
