declare global {
  interface Window {
    /** Setzt der Rust-Teil beim Öffnen, damit Oberfläche und Meldungen dieselbe Sprache haben. Fehlt im Showcase, der Trailer ist immer englisch. */
    german?: boolean;
  }
}

/** Deutsch auf deutschen Systemen, sonst Englisch */
export const german = window.german ?? false;

export const tr = (de: string, en: string) => (german ? de : en);
