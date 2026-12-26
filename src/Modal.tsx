import { useEffect, useRef, type ReactNode } from "react";
import { tr } from "./lib/i18n";

/** Natives Dialogfenster: Esc, Fokus und Hintergrundsperre übernimmt der Browser. */
export default function Modal({ title, error, onClose, children }: { title: string; error: string; onClose: () => void; children: ReactNode }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current!.showModal(), []);
  return (
    <dialog
      ref={dialog}
      aria-label={title}
      onClose={onClose}
      className="m-auto max-h-[90vh] w-[42rem] max-w-[94vw] overflow-y-auto rounded-xl border border-white/20 bg-night p-6 text-white shadow-2xl backdrop:bg-black/60"
    >
      <div className="mb-4 flex items-start justify-between gap-4">
        <h2 className="text-xl font-semibold text-balance">{title}</h2>
        <button type="button" className="button" onClick={() => dialog.current!.close()}>
          {tr("Schließen", "Close")}
        </button>
      </div>
      {error && (
        <p role="alert" className="mb-4 rounded-md bg-red-700 px-3 py-2 text-sm">
          {error}
        </p>
      )}
      {children}
    </dialog>
  );
}
