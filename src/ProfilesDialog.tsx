import { useState } from "react";
import { createProfile, deleteProfile, renameProfile, switchProfile, type PlayerProfile } from "./api";
import Modal from "./Modal";
import { tr } from "./lib/i18n";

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
    <Modal title={tr("Profile", "Profiles")} error={error} onClose={onClose}>
      <p className="mb-4 text-sm text-mist">{tr("Jedes Profil hat eigene Trophäen, Level, Spielzeit und Pins. Events zählen immer für das aktive Profil.", "Each profile has its own trophies, level, playtime and pins. Events always count for the active profile.")}</p>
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
            <input name="name" aria-label={tr("Profilname", "Profile name")} required maxLength={32} defaultValue={p.name} className="min-w-0 flex-1 rounded-md bg-night px-2 py-1.5" />
            <button className="button">{tr("Umbenennen", "Rename")}</button>
            {p.active ? (
              <span className="px-3 text-cyan">{tr("Aktiv", "Active")}</span>
            ) : (
              <>
                <button type="button" className="button bg-royal" onClick={() => run(() => switchProfile(p.id))}>
                  {tr("Aktivieren", "Activate")}
                </button>
                <button
                  type="button"
                  className={`button ${deleting === p.id ? "bg-red-700 hover:bg-red-600" : ""}`}
                  onClick={() => (deleting === p.id ? run(() => deleteProfile(p.id)) : setDeleting(p.id))}
                >
                  {deleting === p.id ? tr("Spielstand endgültig löschen", "Delete progress for good") : tr("Löschen", "Delete")}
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
          aria-label={tr("Name des neuen Profils", "Name of the new profile")}
          placeholder={tr("Neues Profil", "New profile")}
          required
          maxLength={32}
          value={name}
          onChange={(e) => setName(e.target.value)}
          className="min-w-0 flex-1 rounded-md bg-deep px-2 py-1.5"
        />
        <button className="button bg-royal">{tr("Anlegen", "Create")}</button>
      </form>
    </Modal>
  );
}
