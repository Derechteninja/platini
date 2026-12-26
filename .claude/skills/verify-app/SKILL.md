---
name: verify-app
description: Baut Platini, steuert die echte App und prüft Popups, Sounds, Filter, Pins, Spoiler-Schutz, API, Webhook, Profile, Platin-Screenshot, Platin-Card und CLI.
disable-model-invocation: true
---

Nur Windows: Das Skript steuert WebView2 über dessen Debug-Port.

Der Test nutzt die echte Datenbank, aber ein eigenes Profil „Platini-Prüflauf“, das er am Ende löscht. Der Spielstand der anderen Profile bleibt unberührt. Der Platin-Screenshot zeigt den Desktop; das Skript löscht die Datei wieder, in `2-platin.png` bleibt sie als kleine Vorschau.

1. Aus dem Projektordner bauen: `npm run tauri build -- --no-bundle`. Fehlt `cargo` im PATH, liegt es in `~/.cargo/bin`.
2. Testen: `node .claude/skills/verify-app/verify.mjs`. Läuft Platini schon, bricht das Skript ab. Dann den Nutzer bitten, die App über das Symbol im Infobereich zu beenden, und sie nicht selbst beenden.
3. Die Screenshots aus dem ausgegebenen Ordner ansehen und auf abgeschnittene, überlappende oder unlesbare Elemente prüfen.
4. Berichten, was bestanden hat und was nicht. Bei einem Fehler die Ausgabe zitieren.
