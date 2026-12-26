import { getCurrentWindow } from "@tauri-apps/api/window";

/** Deutsch auf deutschen Systemen, sonst Englisch. Der Trailer ist immer englisch. */
export const german = navigator.language.startsWith("de") && getCurrentWindow().label !== "showcase";

export const tr = (de: string, en: string) => (german ? de : en);
