# Mitmachen

Fehler und Ideen gehören in ein Issue, Schwachstellen nicht: Dafür gilt [SECURITY.md](SECURITY.md). Bei größeren Änderungen lohnt sich ein Issue vor dem Pull Request.

## Einrichten

Voraussetzungen und Startbefehle stehen unter [Selbst bauen](docs/bauen.md).

## Vor dem Pull Request

Diese Befehle laufen auch in der CI. Das Frontend muss zuerst gebaut sein, weil Tauri den Ordner `dist/` einbindet.

```sh
npm ci
npm run build
npm audit
cd src-tauri
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo audit
```

`cargo audit` braucht einmalig `cargo install cargo-audit --locked`.

## Regeln

- Oberfläche, Fehlermeldungen und Dokumentation sind auf Deutsch.
- Neue Logik bekommt einen Rust-Test.
- SQL-Werte immer als Parameter übergeben, nie in den Text einsetzen.
- Ein neuer Tauri-Befehl kommt in `src-tauri/build.rs` und nur in die Datei unter `src-tauri/capabilities/`, deren Fenster ihn braucht.
- Pfade aus JSON-Dateien laufen durch `inside()` in `src-tauri/src/lib.rs`.

## Bilder, Sounds und Namen

Reiche nur Dateien ein, die du selbst gemacht hast oder die unter einer Lizenz stehen, die zu MIT passt. Nenne im Pull Request Quelle und Lizenz.

Nicht ins Repository gehören Logos, Symbole, Trophäen-Grafiken, Sounds und Screenshots von Konsolen oder Spielen, auch nicht nachgezeichnet. Ebenso wenig Spielstände, Tokens und `.env`-Dateien.

Mit einem Pull Request stellst du deinen Beitrag unter die [MIT-Lizenz](LICENSE).
