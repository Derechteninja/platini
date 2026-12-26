// Berechnet die vier Trophäen-Sounds ohne fremde Dienste und speichert sie als WAV (44,1 kHz, 16 Bit, Stereo).
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const RATE = 44100;
const dir = join(import.meta.dirname, "../public/sounds");

// Glocke: [Frequenzverhältnis, Lautstärke, Ausklang relativ zum Grundton]
const BELL = [[0.5, 0.2, 1.2], [1, 1, 1], [2, 0.5, 0.7], [3.01, 0.28, 0.45], [4.17, 0.18, 0.3], [5.43, 0.12, 0.2], [6.8, 0.07, 0.12]];

const note = (semitones) => 523.25 * 2 ** (semitones / 12); // 0 = C5

function sound(seconds) {
  const length = Math.round(seconds * RATE);
  return { length, left: new Float64Array(length), right: new Float64Array(length) };
}

/** Mischt einen Ton mit weichem Einsatz und exponentiellem Ausklang; pan von -1 (links) bis 1 (rechts). */
function tone(out, start, frequency, volume, decay, { attack = 0.002, pan = 0 } = {}) {
  if (frequency > 16000) return;
  const first = Math.round(start * RATE);
  for (let i = first; i < out.length; i++) {
    const t = (i - first) / RATE;
    const value = Math.sin(2 * Math.PI * frequency * t) * volume * Math.min(1, t / attack) * Math.exp(-t / decay);
    out.left[i] += value * Math.sqrt((1 - pan) / 2);
    out.right[i] += value * Math.sqrt((1 + pan) / 2);
  }
}

function bell(out, start, frequency, volume, decay, pan = 0) {
  for (const [ratio, level, ring] of BELL) {
    // Zwei leicht verstimmte Töne ergeben die Schwebung einer echten Glocke.
    tone(out, start, frequency * ratio * 0.9992, (volume * level) / 2, decay * ring, { pan: pan - 0.25 });
    tone(out, start, frequency * ratio * 1.0008, (volume * level) / 2, decay * ring, { pan: pan + 0.25 });
  }
}

/** Helle, zufällig verteilte Funken; der feste Startwert macht jeden Lauf gleich. */
function sparkle(out, start, end, count, volume) {
  let seed = 7;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  for (let i = 0; i < count; i++) {
    const semitones = [24, 28, 31, 36, 40, 43][Math.floor(random() * 6)];
    tone(out, start + random() * (end - start), note(semitones), volume * (0.4 + 0.6 * random()), 0.09, { pan: random() * 1.6 - 0.8 });
  }
}

/** Hall nach Schroeder: vier parallele Kammfilter, danach zwei Allpässe. */
function reverb(input, delays, amount) {
  const wet = new Float64Array(input.length);
  for (const delay of delays) {
    const comb = new Float64Array(input.length);
    for (let i = 0; i < input.length; i++) {
      comb[i] = input[i] + (i >= delay ? comb[i - delay] * 0.78 : 0);
      wet[i] += comb[i] / delays.length;
    }
  }
  for (const delay of [225, 556]) {
    const dry = wet.slice();
    for (let i = 0; i < wet.length; i++) {
      wet[i] = -0.5 * dry[i] + (i >= delay ? dry[i - delay] + 0.5 * wet[i - delay] : 0);
    }
  }
  return input.map((value, i) => value + wet[i] * amount);
}

function save(name, out, peak, hall) {
  const left = reverb(out.left, [1557, 1617, 1491, 1422], hall);
  const right = reverb(out.right, [1580, 1640, 1514, 1445], hall);
  const loudest = left.reduce((max, value, i) => Math.max(max, Math.abs(value), Math.abs(right[i])), 0);
  const fade = 0.35 * RATE;
  const wav = Buffer.alloc(44 + out.length * 4);
  wav.write("RIFF", 0);
  wav.writeUInt32LE(36 + out.length * 4, 4);
  wav.write("WAVEfmt ", 8);
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(1, 20);
  wav.writeUInt16LE(2, 22);
  wav.writeUInt32LE(RATE, 24);
  wav.writeUInt32LE(RATE * 4, 28);
  wav.writeUInt16LE(4, 32);
  wav.writeUInt16LE(16, 34);
  wav.write("data", 36);
  wav.writeUInt32LE(out.length * 4, 40);
  for (let i = 0; i < out.length; i++) {
    const gain = (peak / loudest) * Math.min(1, (out.length - 1 - i) / fade) * 32767;
    wav.writeInt16LE(Math.round(left[i] * gain), 44 + i * 4);
    wav.writeInt16LE(Math.round(right[i] * gain), 46 + i * 4);
  }
  writeFileSync(join(dir, `${name}.wav`), wav);
  console.log(`${name}.wav: ${(out.length / RATE).toFixed(1)} s, ${Math.round(wav.length / 1024)} KB`);
}

mkdirSync(dir, { recursive: true });

// Bronze: ein warmer Schlag mit kurzem Vorschlag
const bronze = sound(1.5);
bell(bronze, 0, note(-5), 0.5, 0.25);
bell(bronze, 0.09, note(0), 1, 0.45);
save("bronze", bronze, 0.6, 0.25);

// Silber: zwei helle Töne aufwärts
const silver = sound(1.8);
bell(silver, 0, note(7), 0.8, 0.4, -0.3);
bell(silver, 0.14, note(12), 1, 0.6, 0.3);
sparkle(silver, 0.2, 0.7, 6, 0.07);
save("silver", silver, 0.62, 0.35);

// Gold: Dreiklang aufwärts, der als Akkord stehen bleibt
const gold = sound(2.2);
[0, 4, 7].forEach((semitones, i) => bell(gold, i * 0.13, note(semitones), 0.8, 0.8, i * 0.4 - 0.4));
bell(gold, 0.39, note(12), 1, 0.8);
tone(gold, 0.39, note(-12), 0.5, 0.7, { attack: 0.02 });
sparkle(gold, 0.4, 1.2, 14, 0.08);
save("gold", gold, 0.68, 0.4);

// Platin: schneller Lauf, dann Akkord mit tiefem Bass, Fläche und Glasfunkeln
const platinum = sound(3);
[-5, 0, 4, 7].forEach((semitones, i) => bell(platinum, i * 0.1, note(semitones), 0.6, 0.6, i * 0.4 - 0.6));
[0, 7, 12, 16].forEach((semitones, i) => bell(platinum, 0.45, note(semitones), 0.7, 1.3, i * 0.4 - 0.6));
tone(platinum, 0.45, 65.41, 2.2, 0.6, { attack: 0.012 });
tone(platinum, 0.95, 65.41, 1.2, 0.6, { attack: 0.012 });
[-12, -5, 0, 4].forEach((semitones, i) => tone(platinum, 0.45, note(semitones), 0.22, 1.6, { attack: 0.3, pan: i * 0.4 - 0.6 }));
sparkle(platinum, 0.45, 2.1, 36, 0.1);
save("platinum", platinum, 0.75, 0.5);
