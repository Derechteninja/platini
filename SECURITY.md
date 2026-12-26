# Sicherheit

## Schwachstelle melden

Bitte melde Schwachstellen nicht in einem öffentlichen Issue. Nutze auf GitHub im Reiter „Security“ den Knopf „Report a vulnerability“. Die Meldung sehen nur die Betreuer des Projekts.

Hilfreich sind Betriebssystem, Platini-Version, die Schritte zum Nachstellen und was ein Angreifer damit erreicht. Schicke keine echten Inhalte von `api-token`, `signing-key` oder `platini.db` mit.

Korrekturen gibt es nur für die neueste Version.

## Was Platini schützt

| Bereich | Schutz |
| --- | --- |
| Lokale API | Lauscht nur auf `127.0.0.1`. Jede Anfrage braucht ein zufälliges 256-Bit-Token im Header `Authorization: Bearer`. Nur der WebSocket-Stream nimmt es auch in der Adresse. |
| Webseiten im Browser | Anfragen mit fremdem `Host` oder `Origin` werden abgelehnt. CORS-Freigaben gibt es nicht. |
| Überlast | 64 KB je Anfrage, 100 Anfragen pro Sekunde, 5 pro Sekunde am Webhook, 16 offene Streams. |
| Sets und Watcher | Strenges JSON-Schema mit Längen- und Mengengrenzen. Bilder und Sounds werden am Dateianfang geprüft. Pfade müssen nach Auflösen von `..` und Links im erlaubten Ordner liegen. |
| Spielstand | HMAC-SHA256 je Eintrag. Der Schlüssel wird je Installation zufällig erzeugt und mit einem Zufallswert je Profil kombiniert. |
| Oberfläche | Jedes Fenster darf nur die Befehle aufrufen, die es braucht. Die Content Security Policy erlaubt keine fremden oder eingebetteten Skripte. |

Unter Linux und macOS darf nur dein Benutzer den Datenordner öffnen (0700) und `api-token` und `signing-key` lesen (0600). Unter Windows gilt die Zugriffsliste deines Benutzerordners: du, Administratoren und das System.

## Was Platini nicht schützt

- Programme unter deinem eigenen Benutzerkonto können Token, Schlüssel und Datenbank lesen und damit Trophäen freischalten.
- Backups sind mit einem Schlüssel aus dem Quelltext signiert, damit sie auf anderen Rechnern lesbar sind. Das erkennt Beschädigung und einfaches Editieren, keine gezielte Fälschung.
- Der Platin-Screenshot zeigt alles, was gerade auf dem Bildschirm ist.
