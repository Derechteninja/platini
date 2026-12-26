import { useId } from "react";
import { fileUrl, type Tier } from "./api";
import platinum from "./platinum.svg";

// Farben: [Licht, Mittelton, Schatten]; Gravur: Pfad um den Mittelpunkt des Kelchs
const CUPS = {
  BRONZE: { colors: ["#ffd3bd", "#b9705a", "#5e2c25"], emblem: "M50 23L62 30V44L50 51L38 44V30Z" },
  SILVER: { colors: ["#ffffff", "#98a4b1", "#465260"], emblem: "M50 22L64 37L50 52L36 37ZM50 30L57 37L50 44L43 37Z" },
  GOLD: {
    colors: ["#fff3b0", "#dba42a", "#79500a"],
    emblem: "M50 21L54.500 31.500L66 32.500L57.300 40L60 51.500L50 45.500L40 51.500L42.700 40L34 32.500L45.500 31.500Z",
  },
};

/** `icon` ist ein eigenes Bild aus dem Set-Ordner. */
export default function TrophyIcon({ tier, icon, className }: { tier: Tier; icon?: string | null; className?: string }) {
  const id = useId();
  if (icon) return <img src={fileUrl("sets", icon)} alt="" className={`aspect-5/6 object-contain ${className}`} />;
  if (tier === "PLATINUM") return <img src={platinum} alt="" className={className} />;

  const { colors: [light, mid, dark], emblem } = CUPS[tier];
  const metal = `url(#${id})`;
  return (
    <svg viewBox="0 0 100 120" className={className} aria-hidden="true">
      <linearGradient id={id}>
        <stop offset="0" stopColor={mid} />
        <stop offset=".25" stopColor={light} />
        <stop offset=".5" stopColor={mid} />
        <stop offset=".85" stopColor={dark} />
        <stop offset="1" stopColor={mid} />
      </linearGradient>
      <g fill="none" strokeLinejoin="round">
        <path d="M27 19H9C9 43 20 55 39 61M73 19H91C91 43 80 55 61 61" stroke={dark} strokeWidth="7" />
        <path d="M27 18H9C9 42 20 54 39 60M73 18H91C91 42 80 54 61 60" stroke={mid} strokeWidth="5" />
        <path d="M27 17H8.500C8.500 40 19 52 37 58.500M73 17H90" stroke={light} strokeWidth="1.300" />
      </g>
      <path d="M46 66H54C54 88 59 97 71 104H29C41 97 46 88 46 66Z" fill={metal} />
      <rect x="26" y="103" width="48" height="6" rx="3" fill={metal} />
      <rect x="22" y="108" width="56" height="8" rx="3" fill={metal} />
      <path d="M24 10H76C78 42 70 63 50 70C30 63 22 42 24 10Z" fill={metal} />
      <ellipse cx="50" cy="10" rx="26" ry="4" fill={dark} stroke={light} strokeWidth="1.400" />
      <path d={emblem} fill="none" stroke={light} strokeWidth="2" opacity=".7" transform="translate(.8 .9)" />
      <path d={emblem} fill="none" stroke={dark} strokeWidth="2" strokeLinejoin="round" />
    </svg>
  );
}
