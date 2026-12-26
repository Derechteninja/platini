import { useState } from "react";
import { createProfile, deleteProfile, renameProfile, switchProfile, type PlayerProfile } from "./api";
import Modal from "./Modal";

interface Props {
  profiles: PlayerProfile[];
  error: string;
  run: (action: () => Promise<unknown>) => Promise<boolean>;
  onClose: () => void;
}

export default function ProfilesDialog({ profiles, error, run, onClose }: Props) {
  const [name, setName] = useState("");
  const [deleting, setDeleting] = useState<number>();
  return (
    <Modal title="Profile" error={error} onClose={onClose}>
      <p className="mb-4 text-sm text-mist">Jedes Profil hat eigene Trophäen, Level, Spielzeit und Pins. Events zählen immer für das aktive Profil.</p>
      <div className="space-y-2 text-sm">
        {profiles.map((p) => (
          <form
            key={p.id}
            className={`flex flex-wrap items-center gap-2 rounded-lg border p-2 ${p.active ? "border-cyan bg-deep" : "border-transparent bg-deep/50"}`}
            onSubmit={(e) => {
              e.preventDefault();
              const value = String(new FormData(e.currentTarget).get("name"));
              void run(() => renameProfile(p.id, value));
            }}
          >
            <input name="name" aria-label="Profilname" required maxLength={32} defaultValue={p.name} className="min-w-0 flex-1 rounded-md bg-night px-2 py-1.5" />
            <button className="button">Umbenennen</button>
            {p.active ? (
              <span className="px-3 text-cyan">Aktiv</span>
            ) : (
              <>
                <button type="button" className="button bg-royal" onClick={() => run(() => switchProfile(p.id))}>
                  Aktivieren
                </button>
                <button
                  type="button"
                  className={`button ${deleting === p.id ? "bg-red-700 hover:bg-red-600" : ""}`}
                  onClick={() => (deleting === p.id ? run(() => deleteProfile(p.id)) : setDeleting(p.id))}
                >
                  {deleting === p.id ? "Spielstand endgültig löschen" : "Löschen"}
                </button>
              </>
            )}
          </form>
        ))}
      </div>
      <form
        className="mt-5 flex gap-2 text-sm"
        onSubmit={async (e) => {
          e.preventDefault();
          if (await run(() => createProfile(name))) setName("");
        }}
      >
        <input
          aria-label="Name des neuen Profils"
          placeholder="Neues Profil"
          required
          maxLength={32}
          value={name}
          onChange={(e) => setName(e.target.value)}
          className="min-w-0 flex-1 rounded-md bg-deep px-2 py-1.5"
        />
        <button className="button bg-royal">Anlegen</button>
      </form>
    </Modal>
  );
}
