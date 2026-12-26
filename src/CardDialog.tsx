import { useEffect, useRef, useState } from "react";
import { saveCard, type TrophySet } from "./api";
import { drawCard, toPng } from "./lib/drawing";
import Modal from "./Modal";
import { tr } from "./lib/i18n";

interface Props {
  set: TrophySet;
  playerName: string;
  error: string;
  run: (action: () => Promise<unknown>) => Promise<boolean>;
  onClose: () => void;
}

export default function CardDialog({ set, playerName, error, run, onClose }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const hasScreenshot = set.trophies.some((t) => t.screenshot);
  const [withScreenshot, setWithScreenshot] = useState(false);
  const [path, setPath] = useState("");
  useEffect(() => {
    setPath("");
    void run(() => drawCard(canvas.current!, set, playerName, withScreenshot));
  }, [withScreenshot]);
  return (
    <Modal title={`${tr("Platin-Card", "Platinum card")}: ${set.title}`} error={error} onClose={onClose}>
      <canvas ref={canvas} role="img" aria-label={tr("Vorschau der Platin-Card", "Platinum card preview")} className="aspect-video w-full rounded-lg" />
      <div className="mt-4 flex flex-wrap items-center gap-4 text-sm">
        <button className="button bg-royal" onClick={() => run(async () => setPath(await saveCard(`${playerName}-${set.id}`, await toPng(canvas.current!))))}>
          {tr("Als PNG speichern", "Save as PNG")}
        </button>
        {hasScreenshot && (
          <label className="flex items-center gap-2">
            <input type="checkbox" className="size-4 accent-cyan" checked={withScreenshot} onChange={(e) => setWithScreenshot(e.target.checked)} />
            {tr("Platin-Screenshot als Hintergrund", "Platinum screenshot as background")}
          </label>
        )}
      </div>
      {path && (
        <p role="status" className="mt-3 text-sm break-all text-ice select-text">
          {tr("Gespeichert", "Saved")}: {path}
        </p>
      )}
    </Modal>
  );
}
