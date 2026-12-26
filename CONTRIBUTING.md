# Contributing

Bugs and ideas belong in an issue. Vulnerabilities do not: see [SECURITY.md](SECURITY.md). For larger changes, open an issue before the pull request.

## Setup

[Building Platini](docs/building.md) lists the requirements and commands.

## Before the pull request

These commands also run in CI. Build the frontend first, because Tauri embeds the `dist/` folder.

```sh
npm ci
npm run build
npm audit
cd src-tauri
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo audit
```

`cargo audit` needs `cargo install cargo-audit --locked` once.

## Rules

- The documentation is in English. All texts a user can see come in both languages: `tr("Deutsch", "English")` from `src/lib/i18n.ts` in the interface, `tr!("Deutsch", "English")` in Rust. The demo set is in `seed.json` and `seed.en.json`. Code comments are in German.
- New logic gets a Rust test.
- Always pass SQL values as parameters, never insert them into the text.
- A new Tauri command goes into `src-tauri/build.rs` and only into the file in `src-tauri/capabilities/` whose window needs it.
- Paths from JSON files go through `inside()` in `src-tauri/src/lib.rs`.

## Images, sounds and names

Only submit files that you made yourself or whose license is compatible with MIT. State the source and license in the pull request.

Logos, symbols, trophy graphics, sounds and screenshots from consoles or games do not belong in the repository, not even redrawn. The same goes for save data, tokens and `.env` files.

By opening a pull request, you put your contribution under the [MIT license](LICENSE).
