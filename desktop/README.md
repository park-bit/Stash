# Stash for Windows

A native Rust port of [Stash](https://github.com/rawnaldclark/Stash) for Windows. It keeps the
Stash design language — near-black canvas, violet accent, cyan for signal, Space Grotesk titles,
Inter body, FLAC badges — and turns it into a local-first desktop music app.

```powershell
cd desktop
cargo run --release
```

Add a music folder, and Stash scans it for MP3, FLAC, M4A/AAC, OGG and WAV files, reads tags and
embedded artwork, and starts building your library.

## What works

- **Library** — background scan, tag metadata, album/artist grouping, embedded and folder artwork,
  lossless quality badges (`FLAC 24/48`), recently added ordering.
- **Playback** — Symphonia decoders through rodio: MP3, AAC/M4A, ALAC, FLAC, Ogg Vorbis and WAV.
  Queue, shuffle, repeat off/all/one, seek, volume, automatic next track.
- **Views** — Home (Daily Discover generated from your own library, album and artist rails, jump
  back in), Library (songs/liked/playlists/artists/albums), Search, album, artist, playlist,
  full-window Now Playing with an ambient colour wash from the cover.
- **Lyrics** — sidecar `.lrc` (or embedded lyrics) with a word/line-synced highlight that follows
  playback; click a line to seek.
- **Playlists** — create, rename, delete, add from any track's right-click menu, Liked Songs.
- **Themes** — dark, light and pure black, persisted with your folders, volume and queue history in
  `%APPDATA%\Stash\state.json`.
- **Keyboard** — `Space` play/pause, `Ctrl+→` next, `Ctrl+←` previous, `Ctrl+F` search, `Esc` back.

## What's intentionally not here

The Android app's Spotify and YouTube Music sync use private, signed-in web sessions, reverse
engineering and a lossless relay. Those are service integrations, not UI, and they do not belong in
a fresh desktop port. The domain model keeps the same source vocabulary (`Local`, `Spotify`,
`YouTube`, `Qobuz`) so an importer can be added without reshaping the library. Casting, the
lossless relay and Listen Together are also Android-side.

## Architecture

| File | Responsibility |
| --- | --- |
| `src/main.rs` | eframe window, icon, startup |
| `src/app.rs` | shell, navigation, sidebar, docked player, menus, persistence |
| `src/model.rs` | tracks, albums, artists, playlists, persisted state |
| `src/library.rs` | folder scan, lofty tags, artwork decode, grouping |
| `src/player.rs` | rodio/symphonia thread, queue, shuffle/repeat, seek |
| `src/lyrics.rs` | LRC parsing and embedded lyrics |
| `src/theme.rs` | Stash tokens, fonts, palette, ambient glow |
| `src/icons.rs` | hand-painted vector icons (no icon font) |
| `src/ui/` | screens and shared cards/rows/chips |

Design tokens mirror `core/ui` on Android: canvas `#06060C`, violet `#8B5CF6`, cyan `#06B6D4`,
8 dp radii, 4 dp spacing scale. The fonts are the same files shipped in the Android app.

## Build requirements

- Rust 1.80+ (MSVC toolchain recommended on Windows)
- No Node, no SDK, no external runtime. The release build is a single `Stash.exe`.

GitHub Actions builds and tests it on `windows-latest`; tagged `desktop-v*` builds publish a
release with `Stash.exe`.

## License

GPL-3.0-or-later, same as Stash. Stash Desktop is an unofficial port and is not affiliated with
Spotify, YouTube, Qobuz or any other service.
