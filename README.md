# MUSCIS — Mono Lossless Player

Native Windows music player written in Rust with a [Slint](https://slint.dev) UI. No Electron, no Chromium.
Strict black-and-white monochrome design, Tamil script support (Noto Sans Tamil) and a Tamil-only Smart Shuffle.

## Status

**Phase 1 — UI shell (this commit).**

- Native window with sidebar, track list, queue drawer, transport bar and settings modal.
- Monochrome theme tokens (`ui/theme.slint`), bundled Inter + Noto Sans Tamil fonts.
- Demo catalogue (24 tracks) to exercise search, Tamil filter, queue, shuffle/repeat and Smart Shuffle gating.
  Playback is **simulated** — there is no audio output yet.
- JSON config persisted to `%APPDATA%\MonoTamilPlayer\config.json`.
- Windows DPAPI credential vault (`src/platform/dpapi.rs`), ready for the provider connectors.

Planned:

| Phase | Scope |
|-------|-------|
| 2 | Symphonia decoding, WASAPI Shared/Exclusive output, local library scanner, EQ, gapless/crossfade, SMTC |
| 3 | SQLite + FTS5, provider connectors (Spotify, YouTube Music, Apple Music, Gaana) via official APIs |
| 4 | Tamil classifier and weighted Smart Shuffle scorer, tray integration, release hardening |

## Build

Requires Rust 1.80+ and the MSVC toolchain (Visual Studio Build Tools with the Windows SDK).

```sh
cargo build --release
cargo test
```

The binary is `target/release/MonoTamilPlayer.exe`.

## Keyboard shortcuts

| Key | Action |
|-----|--------|
| Space | Play / pause |
| Ctrl+→ / Ctrl+← | Next / previous |
| Ctrl+S | Cycle shuffle (Off → Standard → Tamil Smart) |
| Ctrl+F | Focus search |
| Ctrl+E | Settings |
| M | Mute |

## License

GPL-3.0. Bundled fonts are under the SIL Open Font License (see `assets/fonts/`).
