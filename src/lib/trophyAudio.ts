import type { Tier } from "../api";

// Ersatzklänge, falls keine Sounddatei da ist: Frequenzen in Hz
const NOTES: Record<Tier, number[]> = {
  BRONZE: [659, 988],
  SILVER: [659, 880, 1175],
  GOLD: [659, 880, 1109, 1319],
  PLATINUM: [523, 659, 784, 1047, 1319, 1568],
};

export interface AudioSettings {
  volume: number;
  muted: boolean;
}

const STORAGE_KEY = "platini-audio";

function loadSettings(): AudioSettings {
  try {
    const { volume, muted } = JSON.parse(localStorage.getItem(STORAGE_KEY)!);
    if (volume >= 0 && volume <= 1) return { volume, muted: muted === true };
  } catch {
    // Noch nichts oder nichts Lesbares gespeichert
  }
  return { volume: 0.7, muted: false };
}

let settings = loadSettings();
let output: { context: AudioContext; gain: GainNode } | undefined;
const files = new Map<Tier, Promise<AudioBuffer | null>>();

export const getAudioSettings = () => settings;

export function setAudioSettings(next: AudioSettings) {
  settings = next;
  localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  if (output) output.gain.gain.value = next.muted ? 0 : next.volume;
}

function getOutput() {
  if (!output) {
    const context = new AudioContext();
    const gain = new GainNode(context, { gain: settings.muted ? 0 : settings.volume });
    gain.connect(context.destination);
    output = { context, gain };
  }
  return output;
}

/** Lädt die erste lesbare Datei. Fehlt eine, liefern Vite und Tauri stattdessen index.html; dann scheitert das Dekodieren. */
async function loadFile(context: AudioContext, urls: string[]) {
  for (const url of urls) {
    try {
      const response = await fetch(url);
      if (response.ok) return await context.decodeAudioData(await response.arrayBuffer());
    } catch {
      // Nächste Datei versuchen
    }
  }
  return null;
}

function playNotes(context: AudioContext, target: AudioNode, tier: Tier) {
  NOTES[tier].forEach((frequency, i) => {
    const start = context.currentTime + i * 0.11;
    const envelope = new GainNode(context, { gain: 0 });
    envelope.gain.setValueAtTime(0, start);
    envelope.gain.linearRampToValueAtTime(0.18, start + 0.015);
    envelope.gain.exponentialRampToValueAtTime(0.0001, start + 0.9);
    const tone = new OscillatorNode(context, { type: "triangle", frequency });
    tone.connect(envelope).connect(target);
    tone.start(start);
    tone.stop(start + 0.9);
  });
}

/** Spielt den Sound der Stufe oder den eigenen Sound der Trophäe (`custom`) ab. Wirft nie: Ohne Sounddatei klingt der Ersatz, ohne Audiogerät bleibt es still. */
export async function playTrophySound(tier: Tier, custom?: string): Promise<"file" | "fallback" | "silent"> {
  // Regler und Popup laufen in getrennten Fenstern, deshalb den gespeicherten Stand neu lesen.
  settings = loadSettings();
  if (settings.muted) return "silent";
  try {
    const { context, gain } = getOutput();
    gain.gain.value = settings.volume;
    void context.resume().catch(() => {});
    // Eine MP3 hat Vorrang vor der berechneten WAV.
    if (!files.has(tier)) files.set(tier, loadFile(context, ["mp3", "wav"].map((extension) => `/sounds/${tier.toLowerCase()}.${extension}`)));
    const buffer = (custom && (await loadFile(context, [custom]))) || (await files.get(tier));
    if (!buffer) {
      playNotes(context, gain, tier);
      return "fallback";
    }
    const source = new AudioBufferSourceNode(context, { buffer });
    source.connect(gain);
    source.start();
    return "file";
  } catch (e) {
    console.warn("Trophäen-Sound nicht abspielbar:", e);
    return "silent";
  }
}
