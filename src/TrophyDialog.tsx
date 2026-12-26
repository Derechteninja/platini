import { useState } from "react";
import { fileUrl, revealTrophy, setPinned, type Trophy } from "./api";
import { date, number } from "./lib/format";
import Modal from "./Modal";
import { TierBadge } from "./Popup";
import TrophyIcon from "./TrophyIcon";
import { tr } from "./lib/i18n";

interface Props {
  trophy: Trophy;
  error: string;
  run: (action: () => Promise<unknown>) => Promise<boolean>;
  onClose: () => void;
}

export default function TrophyDialog({ trophy, error, run, onClose }: Props) {
  const [revealed, setRevealed] = useState<Trophy>();
  // Der Screenshot wird nach dem Speichern noch einmal mit Banner überschrieben, deshalb nicht aus dem Cache laden.
  const [version] = useState(Date.now);
  const earned = trophy.unlocked_at !== null;
  const secret = trophy.is_hidden && !earned;
  const shown = secret && revealed ? revealed : trophy;
  return (
    <Modal title={shown.title} error={error} onClose={onClose}>
      <div className="flex gap-5">
        <TrophyIcon tier={shown.tier} icon={shown.icon} className={`h-24 shrink-0 ${earned ? "" : "opacity-60"}`} />
        <div className="min-w-0 flex-1">
          <p>{shown.description}</p>
          <TierBadge tier={shown.tier} />
          {shown.unlock_type === "PROGRESS" && (
            <p className="mt-2 text-sm text-ice tabular-nums">
              {tr("Fortschritt", "Progress")}: {number(trophy.current_progress)} / {number(trophy.target_value)}
            </p>
          )}
          {earned && <p className="mt-2 text-sm text-mist">{tr("Verdient am", "Earned on")} {date(trophy.unlocked_at!)}</p>}
        </div>
      </div>
      <div className="mt-5 flex flex-wrap gap-2">
        {secret && !revealed && (
          <button className="button" onClick={() => run(async () => setRevealed(await revealTrophy(trophy.id)))}>
            {tr("Spoiler trotzdem anzeigen", "Show spoiler anyway")}
          </button>
        )}
        {!earned && (
          <button className="button bg-royal" aria-pressed={trophy.pinned} onClick={() => run(() => setPinned(trophy.id, !trophy.pinned))}>
            {trophy.pinned ? tr("Vom Mini-HUD lösen", "Unpin from mini HUD") : tr("Ans Mini-HUD anpinnen", "Pin to mini HUD")}
          </button>
        )}
      </div>
      {trophy.screenshot && (
        <img
          className="mt-5 w-full rounded-lg"
          src={`${fileUrl("screenshots", trophy.screenshot)}?${version}`}
          alt={tr("Screenshot vom Moment der Platin-Trophäe", "Screenshot of the moment the platinum trophy was earned")}
        />
      )}
      {trophy.clip && <video className="mt-5 w-full rounded-lg" src={fileUrl("screenshots", trophy.clip)} controls />}
    </Modal>
  );
}
