import { fileUrl, TIER_NAME, type Tier, type Trophy, type TrophySet } from "../api";
import platinumIcon from "../platinum.svg";
import { date, playtime } from "./format";
import { tr } from "./i18n";

const FONT = '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif';
const TIER_FILL: Record<Tier, string> = { PLATINUM: "#a5fbff", GOLD: "#f3c44f", SILVER: "#cfd8e2", BRONZE: "#e0a08a" };

async function loadImage(url: string) {
  const image = new Image();
  image.crossOrigin = "anonymous"; // Sonst lässt sich die Zeichenfläche nicht mehr als PNG auslesen.
  image.src = url;
  await image.decode();
  return image;
}

export async function toPng(canvas: HTMLCanvasElement) {
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, "image/png"));
  if (!blob) throw new Error(tr("Das Bild lässt sich nicht erzeugen", "Could not create the image"));
  return new Uint8Array(await blob.arrayBuffer());
}

/** Schreibt eine Zeile und kürzt sie mit „…“, wenn sie breiter als `width` ist. */
function line(ctx: CanvasRenderingContext2D, text: string, x: number, y: number, width: number, font: string, color: string) {
  ctx.font = `${font} ${FONT}`;
  ctx.fillStyle = color;
  let fitted = text;
  while (fitted && ctx.measureText(fitted).width > width) fitted = fitted.slice(0, fitted.endsWith("…") ? -2 : -1) + "…";
  ctx.fillText(fitted, x, y);
}

async function drawTrophy(ctx: CanvasRenderingContext2D, x: number, y: number, height: number, glow: number) {
  const icon = await loadImage(platinumIcon);
  ctx.save();
  ctx.shadowColor = "#45e0ff";
  ctx.shadowBlur = glow;
  ctx.drawImage(icon, x, y, (height * 100) / 120, height);
  ctx.restore();
}

/** Zeichnet das Platin-Banner in die untere linke Ecke des Screenshots. */
export async function drawScreenshotBanner(set: TrophySet, platinum: Trophy) {
  const shot = await loadImage(`${fileUrl("screenshots", platinum.screenshot!)}?ohne-banner`);
  const canvas = document.createElement("canvas");
  canvas.width = shot.naturalWidth;
  canvas.height = shot.naturalHeight;
  const ctx = canvas.getContext("2d")!;
  ctx.drawImage(shot, 0, 0);
  // Für 1080 Pixel Bildhöhe entworfen; hochkant begrenzt die Breite.
  const scale = Math.min(canvas.height / 1080, canvas.width / 700);
  ctx.translate(32 * scale, canvas.height - 182 * scale);
  ctx.scale(scale, scale);
  const background = ctx.createLinearGradient(0, 0, 620, 0);
  background.addColorStop(0, "#04123df2");
  background.addColorStop(1, "#0a2a86cc");
  ctx.beginPath();
  ctx.roundRect(0, 0, 620, 150, 18);
  ctx.fillStyle = background;
  ctx.fill();
  ctx.strokeStyle = "#a5fbff";
  ctx.lineWidth = 2;
  ctx.stroke();
  await drawTrophy(ctx, 22, 17, 116, 24);
  line(ctx, set.title, 142, 46, 455, "400 22px", "#b5f6ff");
  line(ctx, platinum.title, 142, 86, 455, "600 32px", "#ffffff");
  line(ctx, `${tr("Platin verdient am", "Platinum earned on")} ${date(platinum.unlocked_at!)}`, 142, 122, 455, "400 20px", "#b4c6f2");
  return toPng(canvas);
}

/** Zeichnet die Platin-Card, 1600 × 900 Pixel. */
export async function drawCard(canvas: HTMLCanvasElement, set: TrophySet, playerName: string, withScreenshot: boolean) {
  const platinum = set.trophies.find((t) => t.tier === "PLATINUM");
  const earned = set.trophies.filter((t) => t.unlocked_at !== null);
  const backdropUrl =
    withScreenshot && platinum?.screenshot ? fileUrl("screenshots", platinum.screenshot) : set.banner && fileUrl("sets", set.banner);
  const backdrop = backdropUrl ? await loadImage(`${backdropUrl}?${Date.now()}`) : null;

  canvas.width = 1600;
  canvas.height = 900;
  const ctx = canvas.getContext("2d")!;
  const base = ctx.createLinearGradient(0, 0, 1600, 900);
  base.addColorStop(0, "#04123d");
  base.addColorStop(0.6, "#0a2a86");
  base.addColorStop(1, "#0b56d6");
  ctx.fillStyle = base;
  ctx.fillRect(0, 0, 1600, 900);
  if (backdrop) {
    const scale = Math.max(1600 / backdrop.naturalWidth, 900 / backdrop.naturalHeight);
    const [w, h] = [backdrop.naturalWidth * scale, backdrop.naturalHeight * scale];
    ctx.drawImage(backdrop, (1600 - w) / 2, (900 - h) / 2, w, h);
    const shade = ctx.createLinearGradient(0, 0, 1600, 0);
    shade.addColorStop(0, "#04123df5");
    shade.addColorStop(0.6, "#04123dcc");
    shade.addColorStop(1, "#04123d66");
    ctx.fillStyle = shade;
    ctx.fillRect(0, 0, 1600, 900);
  }

  const halo = ctx.createRadialGradient(1260, 430, 0, 1260, 430, 420);
  halo.addColorStop(0, "#45e0ff66");
  halo.addColorStop(1, "#45e0ff00");
  ctx.fillStyle = halo;
  ctx.fillRect(840, 0, 760, 900);
  if (!platinum?.unlocked_at) ctx.globalAlpha = 0.4;
  await drawTrophy(ctx, 1035, 160, 540, 70);
  ctx.globalAlpha = 1;

  line(ctx, `${tr("Profil", "Profile")}: ${playerName}`, 90, 150, 850, "600 40px", "#b5f6ff");
  line(ctx, set.title, 90, 250, 850, "700 76px", "#ffffff");
  const status = platinum?.unlocked_at
    ? `${platinum.title}, ${tr("Platin am", "platinum on")} ${date(platinum.unlocked_at)}`
    : tr(`${earned.length} von ${set.trophies.length} Trophäen verdient`, `${earned.length} of ${set.trophies.length} trophies earned`);
  line(ctx, status, 90, 320, 850, "400 36px", "#a5fbff");

  (["PLATINUM", "GOLD", "SILVER", "BRONZE"] as Tier[]).forEach((tier, i) => {
    const y = 440 + i * 66;
    line(ctx, TIER_NAME[tier], 90, y, 250, "600 36px", TIER_FILL[tier]);
    const total = set.trophies.filter((t) => t.tier === tier).length;
    line(ctx, `${earned.filter((t) => t.tier === tier).length} / ${total}`, 300, y, 300, "400 36px", "#ffffff");
  });
  if (set.playtime_seconds) line(ctx, `${tr("Spielzeit", "Playtime")}: ${playtime(set.playtime_seconds)}`, 90, 750, 850, "400 36px", "#ffffff");
  line(ctx, "Platini", 90, 830, 300, "700 30px", "#b4c6f2");
}
