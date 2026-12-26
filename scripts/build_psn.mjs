// Baut src-tauri/psn.bin aus games.csv und achievements.csv (PlayStation-Ordner von "Gaming Profiles 2025", CC0,
// https://www.kaggle.com/datasets/artyomkruglov/gaming-profiles-2025-steam-playstation-xbox).
// Aufruf: node scripts/build_psn.mjs <Ordner mit den beiden Dateien>
// Enthalten sind nur Prüfsummen der Trophäennamen, die Stufen und die Namen der Platin-Trophäen.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const PLATFORMS = { PS3: 1, PS4: 2, PS5: 4 };
const UNKNOWN = 8;
const TIERS = { Bronze: 1, Silver: 2, Gold: 3 };
const POINTS = { Bronze: 15, Silver: 30, Gold: 90 };
const BASE_POINTS = 1050; // Mehr Punkte darf ein Grundspiel ohne Platin nicht vergeben, der Rest ist DLC.

function csv(file) {
  const text = readFileSync(file, "utf8");
  const rows = [];
  let row = [];
  for (const [, quoted, plain, end] of text.matchAll(/(?:"((?:[^"]|"")*)"|([^",\r\n]*))(,|\r?\n|$)/g)) {
    row.push(quoted === undefined ? plain : quoted.replaceAll('""', '"'));
    if (end !== ",") {
      if (row.length > 1) rows.push(row);
      row = [];
    }
  }
  return rows.slice(1);
}

// Muss zu `hash` in src-tauri/src/psn.rs passen: FNV-1a, die unteren zwei Bits gehören der Stufe.
function hash(name) {
  const key = name.toLowerCase().replace(/[^\p{Alphabetic}\p{N}]+/gu, "");
  if (!key) return 0;
  let h = 0x811c9dc5;
  for (const byte of Buffer.from(key)) h = Math.imul(h ^ byte, 0x01000193) >>> 0;
  return (h & ~3) >>> 0;
}

const folder = process.argv[2];
const platform = new Map(csv(join(folder, "games.csv")).map((g) => [g[0], PLATFORMS[g[2]] ?? 0]));
const games = new Map();
for (const [, game, title, , tier] of csv(join(folder, "achievements.csv"))) {
  if (!games.has(game)) games.set(game, []);
  games.get(game).push({ title, tier });
}

const lists = new Map();
for (const [game, trophies] of games) {
  const mask = platform.get(game) ?? UNKNOWN;
  if (!mask) continue; // nur PS Vita
  const others = trophies.filter((t) => TIERS[t.tier]);
  const total = others.reduce((sum, t) => sum + POINTS[t.tier], 0);
  const seen = new Set();
  const entries = [];
  let points = 0;
  let base = 0;
  for (const t of others) {
    points += POINTS[t.tier];
    const h = hash(t.title);
    if (!h || seen.has(h)) continue;
    seen.add(h);
    entries.push((h | TIERS[t.tier]) >>> 0);
    if (total <= BASE_POINTS + POINTS.Gold || points <= BASE_POINTS) base = entries.length;
  }
  if (entries.length < 5) continue;
  const platinum = trophies.find((t) => t.tier === "Platinum")?.title.trim().slice(0, 60) ?? "";
  const key = `${base}|${platinum}|${entries}`;
  const list = lists.get(key) ?? { mask: 0, base, platinum, entries };
  list.mask |= mask;
  lists.set(key, list);
}

const parts = [];
for (const { mask, base, platinum, entries } of lists.values()) {
  const name = Buffer.from(platinum);
  const head = Buffer.alloc(6);
  head.writeUInt8(mask, 0);
  head.writeUInt8(name.length, 1);
  head.writeUInt16LE(base, 2);
  head.writeUInt16LE(entries.length, 4);
  const body = Buffer.alloc(entries.length * 4);
  entries.forEach((e, i) => body.writeUInt32LE(e, i * 4));
  parts.push(head, name, body);
}
const file = Buffer.concat(parts);
writeFileSync(new URL("../src-tauri/psn.bin", import.meta.url), file);
console.log(`${lists.size} Listen, ${(file.length / 1e6).toFixed(1)} MB`);
