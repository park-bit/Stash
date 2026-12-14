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
- **Spotify** — sign in with the web player's `sp_dc` cookie, mirror Liked Songs and playlists into
  the library (tags, duration and cover art), keep them across restarts, and open any track in
  Spotify. Synced playlists appear in the sidebar with a green source dot. Spotify's own audio is
  DRM-protected, so playback stays local; optionally resolve a Spotify track from YouTube through
  a locally installed `yt-dlp` (Settings → Playback).
- **Extensions** — Revera's extension model: drop `manifest.json` + `main.js` into
  `%APPDATA%\Stash\extensions`, or install a `.zip`. Extensions run in a Boa JavaScript sandbox with
  a closed action catalogue. `lyrics.provide`, `network` (declared HTTPS hosts only) and
  `settings.page` are hosted; the bundled LRCLIB sample supplies synced lyrics when no `.lrc`
  exists.
- **Lyrics** — sidecar `.lrc` (or embedded lyrics) with a word/line-synced highlight that follows
  playback; click a line to seek. Extension lyrics fill the gap when no local lyrics exist.
- **Playlists** — create, rename, delete, add from any track's right-click menu, Liked Songs.
- **Themes** — dark, light and pure black, persisted with your folders, volume and queue history in
  `%APPDATA%\Stash\state.json`.
- **Keyboard** — `Space` play/pause, `Ctrl+→` next, `Ctrl+←` previous, `Ctrl+F` search, `N` Now
  Playing, `Esc` back.

## Spotify sign-in

1. Open <https://open.spotify.com> in a browser and sign in.
2. DevTools → Application → Cookies → `open.spotify.com` → copy the `sp_dc` value.
3. Settings → Spotify → paste it → **Sign in**.

The cookie is stored only in `%APPDATA%\Stash\spotify.json` and is used only to mint the short-lived
web token that reads your library. Liked Songs and playlists are a mirror: liking a track in Stash
does not write back to Spotify. Spotify audio is DRM-protected and is not extracted.

## Extensions

An extension is a folder with `manifest.json` and `main.js` (the Revera format). The host exposes:

```js
myspoti.log(message)
myspoti.query({ key: value })        // URL query string
myspoti.settings.get(key)            // declared settings
myspoti.settings.set(key, value)
myspoti.http.get(url, { timeout })   // declared hosts only, HTTPS only
myspoti.provide('lyrics', (track) => ({ provider, lines, plain }))
```

`main.js` has no DOM, filesystem, clock or browser APIs. See `extensions/lrclib/` for the bundled
sample and `%APPDATA%\Stash\extensions` for installed ones.

## Credits

The Spotify sign-in flow, Web Player GraphQL operations and extension catalogue follow
[Myspoti](https://github.com/kota-zo/myspoti) and its Revera fork (GPL-3.0). The bundled LRCLIB
sample is ported from Revera's `docs/extensions/samples/lrclib-lyrics` (GPL-3.0). Stash Desktop is
GPL-3.0-or-later, like both.

## What's intentionally not here

Spotify DRM audio extraction, YouTube Music sign-in, the Android lossless relay, casting and Listen
Together stay Android-side. The domain model keeps the same source vocabulary (`Local`, `Spotify`,
`YouTube`, `Qobuz`) so another importer can be added without reshaping the library.

## Architecture

| File | Responsibility |
| --- | --- |
| `src/main.rs` | eframe window, icon, startup |
| `src/app.rs` | shell, navigation, sidebar, docked player, menus, persistence |
| `src/model.rs` | tracks, albums, artists, playlists, persisted state |
| `src/library.rs` | folder scan, lofty tags, artwork decode, grouping |
| `src/spotify.rs` | `sp_dc` sign-in, Web Player GraphQL library sync, cover cache |
| `src/extensions.rs` | extension manifests, zip install, Boa sandbox, lyrics host |
| `src/player.rs` | rodio/symphonia thread, queue, shuffle/repeat, seek, yt-dlp bridge |
| `src/lyrics.rs` | LRC parsing and embedded lyrics |
| `src/theme.rs` | Stash tokens, fonts, palette, ambient glow |
| `src/icons.rs` | hand-painted vector icons (no icon font) |
| `src/ui/` | screens and shared cards/rows/chips |

Design tokens mirror `core/ui` on Android: canvas `#06060C`, violet `#8B5CF6`, cyan `#06B6D4`,
8 dp radii, 4 dp spacing scale. The fonts are the same files shipped in the Android app.

## Build requirements

- Rust 1.82+ (MSVC toolchain recommended on Windows)
- No Node, no SDK, no external runtime. The release build is a single `Stash.exe`.
- Optional: `yt-dlp` on `PATH` for the experimental Spotify→YouTube playback bridge.

GitHub Actions builds and tests it on `windows-latest`; tagged `desktop-v*` builds publish a
release with `Stash.exe`.

## License

GPL-3.0-or-later, same as Stash. Stash Desktop is an unofficial port and is not affiliated with
Spotify, YouTube, Qobuz or any other service.
