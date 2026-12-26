import { useEffect } from "react";
import { fileUrl, TIER_NAME, type SessionEvent, type Trophy } from "./api";
import { playtime } from "./lib/format";
import { playTrophySound } from "./lib/trophyAudio";
import TrophyIcon from "./TrophyIcon";
import { tr } from "./lib/i18n";

export default function Popup({ trophy, hurry, onDone }: { trophy: Trophy; hurry: boolean; onDone: () => void }) {
  const isPlatinum = trophy.tier === "PLATINUM";

  useEffect(() => void playTrophySound(trophy.tier, trophy.sound ? fileUrl("sets", trophy.sound) : undefined), [trophy]);

  useEffect(() => {
    const timer = setTimeout(onDone, isPlatinum ? 8000 : hurry ? 1500 : 5000);
    return () => clearTimeout(timer);
  }, [trophy, hurry]);

  return (
    <div
      className={`${isPlatinum ? "popup-platinum border-platinum" : "popup border-white/25 bg-deep"} flex w-88 max-w-full items-center gap-4 rounded-xl border p-4 shadow-2xl`}
    >
      <TrophyIcon tier={trophy.tier} icon={trophy.icon} className={`h-16 shrink-0 ${isPlatinum ? "platinum-glow" : ""}`} />
      <div className="min-w-0">
        <p className="text-sm text-mist">{tr("Trophäe verdient", "Trophy earned")}</p>
        <p className="font-semibold text-balance">{trophy.title}</p>
        <TierBadge tier={trophy.tier} />
      </div>
    </div>
  );
}

export function SessionPopup({ session, hurry, onDone }: { session: SessionEvent; hurry: boolean; onDone: () => void }) {
  useEffect(() => {
    const timer = setTimeout(onDone, hurry ? 1500 : 4000);
    return () => clearTimeout(timer);
  }, [session, hurry]);
  return (
    <div className="popup w-88 max-w-full rounded-xl border border-white/25 bg-deep p-4 shadow-2xl">
      <p className="text-sm text-mist">{session.type === "session_start" ? tr("Platini zählt die Spielzeit", "Platini is tracking your playtime") : `${tr("Gespielt", "Played")}: ${playtime(session.seconds)}`}</p>
      <p className="truncate font-semibold">{session.title}</p>
    </div>
  );
}

export const TIER_COLOR = {
  BRONZE: "text-bronze",
  SILVER: "text-silver",
  GOLD: "text-gold",
  PLATINUM: "text-platinum",
};

export function TierBadge({ tier }: { tier: Trophy["tier"] }) {
  return (
    <span className={`mt-1 inline-block rounded border border-current px-1.5 text-xs font-semibold ${TIER_COLOR[tier]}`}>
      {TIER_NAME[tier]}
    </span>
  );
}
