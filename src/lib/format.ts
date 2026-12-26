import { german, tr } from "./i18n";

const LOCALE = german ? "de-DE" : "en-US";

export const number = (n: number) => n.toLocaleString(LOCALE);
export const date = (seconds: number) => new Date(seconds * 1000).toLocaleDateString(LOCALE, { dateStyle: "medium" });
export const playtime = (seconds: number) => {
  const [hour, minute] = [tr("Std.", "h"), tr("Min.", "min")];
  return seconds < 3600 ? `${Math.ceil(seconds / 60)} ${minute}` : `${number(Math.floor(seconds / 3600))} ${hour} ${Math.floor((seconds % 3600) / 60)} ${minute}`;
};
