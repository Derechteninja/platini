import { useState } from "react";
import { TIER_NAME, type Tier } from "./api";
import { getAudioSettings, playTrophySound, setAudioSettings, type AudioSettings } from "./lib/trophyAudio";
import TrophyIcon from "./TrophyIcon";
import { tr } from "./lib/i18n";

export default function AudioControls() {
  const [settings, setSettings] = useState(getAudioSettings);
  const update = (next: AudioSettings) => {
    setAudioSettings(next);
    setSettings(next);
  };
  return (
    <div role="group" aria-label={tr("Ton", "Sound")} className="ml-auto flex items-center gap-1">
      <button
        className="button px-2"
        aria-label={tr("Stummschalten", "Mute")}
        title={tr("Stummschalten", "Mute")}
        aria-pressed={settings.muted}
        onClick={() => update({ ...settings, muted: !settings.muted })}
      >
        <svg viewBox="0 0 24 24" className="size-5" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M4 9v6h4l5 4V5L8 9Z" fill="currentColor" />
          <path d={settings.muted ? "M17 9.500l5 5M22 9.500l-5 5" : "M16.500 9a4 4 0 0 1 0 6M19 6.500a8 8 0 0 1 0 11"} />
        </svg>
      </button>
      <input
        type="range"
        aria-label={tr("Lautstärke", "Volume")}
        title={tr("Lautstärke", "Volume")}
        min={0}
        max={1}
        step={0.05}
        className="mx-2 w-24 accent-cyan"
        value={settings.volume}
        onChange={(e) => update({ volume: e.target.valueAsNumber, muted: false })}
      />
      {(Object.keys(TIER_NAME) as Tier[]).map((tier) => (
        <button
          key={tier}
          className="button px-2"
          aria-label={tr(`${TIER_NAME[tier]}-Sound anhören`, `Play ${TIER_NAME[tier]} sound`)}
          title={tr(`${TIER_NAME[tier]}-Sound anhören`, `Play ${TIER_NAME[tier]} sound`)}
          disabled={settings.muted}
          onClick={() => void playTrophySound(tier)}
        >
          <TrophyIcon tier={tier} className="h-5" />
        </button>
      ))}
    </div>
  );
}
