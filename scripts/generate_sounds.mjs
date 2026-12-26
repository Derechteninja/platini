// Erzeugt die vier Trophäen-Sounds über ElevenLabs. Jeder Lauf verbraucht Guthaben und ersetzt vorhandene Dateien.
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dirname, "..");
const envFile = join(root, ".env");
if (existsSync(envFile)) process.loadEnvFile(envFile);

const SOUNDS = {
  bronze: {
    text: "Short clean warm metallic console UI notification chime, subtle bronze bell resonance, crisp modern game achievement pop",
    duration_seconds: 1.5,
    prompt_influence: 0.45,
  },
  silver: {
    text: "Bright crystalline two-note console UI achievement chime, shimmering silver harmonic bell, clean futuristic game notification",
    duration_seconds: 1.8,
    prompt_influence: 0.45,
  },
  gold: {
    text: "Noble triumphant three-note golden chime, warm orchestral bell and subtle sparkle, prestigious game trophy unlock sound",
    duration_seconds: 2.2,
    prompt_influence: 0.45,
  },
  platinum: {
    text: "Epic majestic crystalline fanfare chime with deep warm sub-bass pulse and ethereal glass shimmer, ultimate platinum trophy unlock sound effect",
    duration_seconds: 3.0,
    prompt_influence: 0.5,
  },
};

async function generate(name, body, apiKey) {
  const response = await fetch("https://api.elevenlabs.io/v1/sound-generation", {
    method: "POST",
    headers: { "xi-api-key": apiKey, "Content-Type": "application/json" },
    body: JSON.stringify(body),
    signal: AbortSignal.timeout(60_000),
  });
  if (!response.ok) throw new Error(`HTTP ${response.status}: ${await response.text()}`);

  const audio = Buffer.from(await response.arrayBuffer());
  // MP3 beginnt mit einem ID3-Tag oder direkt mit dem Frame-Sync aus 11 gesetzten Bits.
  const isMp3 = audio.toString("latin1", 0, 3) === "ID3" || (audio[0] === 0xff && audio[1] >= 0xe0);
  if (!isMp3) throw new Error("Die Antwort ist keine MP3-Datei");

  writeFileSync(join(root, "public/sounds", `${name}.mp3`), audio);
  console.log(`${name}.mp3: ${(audio.length / 1024).toFixed(0)} KB`);
}

const apiKey = process.env.ELEVENLABS_API_KEY;
if (!apiKey) {
  console.error("ELEVENLABS_API_KEY fehlt. Trage ihn in .env ein (Vorlage: .env.example).");
  process.exit(1);
}
mkdirSync(join(root, "public/sounds"), { recursive: true });
for (const [name, body] of Object.entries(SOUNDS)) {
  try {
    await generate(name, body, apiKey);
  } catch (e) {
    console.error(`${name}.mp3 fehlgeschlagen: ${e.message}`);
    process.exitCode = 1;
  }
}
