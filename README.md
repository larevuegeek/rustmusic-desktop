<div align="center">

<img src="sonora-logo.png" alt="Sonora logo" width="84" height="84">

# Sonora

**A refined, low-overhead audiophile music player for Windows.**  
Built on the RustMusic audio engine with adaptive performance modes, tactile queue interaction, upgraded offline romanized lyrics, and strict Apple Music-style lyric synchronization.

[![Release](https://img.shields.io/badge/version-v1.0.0-C9A779)](https://github.com/jodrony/Sonora/releases/latest)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-C9A779)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20(64--bit)-858A94)](https://github.com/jodrony/Sonora/releases/latest)

[**Download v1.0.0**](https://github.com/jodrony/Sonora/releases/latest) · [**Release Notes**](RELEASE_NOTES_v1.0.0.md) · [**License**](LICENSE)

</div>

<!--
Screenshots (add captures to .github/assets/ and uncomment when ready):
![Sonora Home — Dark Mode](.github/assets/sonora-home-dark.png)
![Sonora Home — Light Mode](.github/assets/sonora-home-light.png)
![Sonora Now Playing & Lyrics](.github/assets/sonora-now-playing.png)
-->

---

## Features

### Adaptive Performance Modes (Low-End PC Friendly)
- **Standard Mode:** Full frosted glass surfaces, ambient album-art backdrops, and subtle zero-idle-cost cursor spotlight.
- **Low Power Mode:** Replaces blurred/glass surfaces with crisp opaque Obsidian (`#0B0C0E`) or warm Light Mode surfaces, unmounts spotlight and ambient backdrop layers, and disables decorative glows/flashes while preserving smooth playback and queue reordering.
- **Mini Player Mode:** Compact playback-only layout that unmounts the full Library, Sidebar, Queue, and Lyrics views while reusing the shared audio engine and smooth scrollable volume. *(Note: Mini Player reduces GPU, CPU, and JS/DOM overhead; WebView2's baseline Chromium runtime memory stays resident.)*
- **Auto-Suspend:** Automatically pauses UI progress animation ticks, pointer listeners, and non-essential polls when the window is hidden or minimized, then resyncs playback position immediately on return without interrupting audio.

### Playback & Audiophile Controls
- Supports **FLAC, ALAC, WAV, AIFF, MP3, AAC / M4A, OGG Vorbis, Opus, DSF, and DFF**, with **WASAPI Exclusive**, **bit-perfect** output, and **native DSD over DoP**.
- **Smooth scrollable volume** (`Now Playing`, bottom player bar, and `Mini Player`): non-passive wheel stepping (`2%` per notch, `1%` with `Shift`), short eased visual ramp, and coalesced IPC writes.
- **`>= 1s` listened-only `Previous` history:** Tracks actually played for at least 1 second appear in the collapsed-by-default `Previous` accordion above `PLAYING NOW`; quick skips never pollute history.
- **Tactile Queue reordering:** Pointer-event drag-and-drop with a fixed floating preview card, live parting rows, edge auto-scroll, `Escape` cancel, and animated `↑` / `↓` WAAPI swaps.
- **Library Folder Picker & 3-state shuffle:** Queue or append indexed folders directly from the Queue header without interrupting playback, and cycle `Normal → Shuffle → Most Played`.

### Lyrics & Offline Romanization
- **Strict Apple Music-style sync:** Tight clock lock against decoded audio (`180ms` drift re-anchor, `1.15s` stall clamp), standard LRC `[offset:]` semantics, and zero fake lookahead on line-synced-only lyrics.
- **Enhanced LRC word-by-word sweep:** Active-line-only linear fill sweep with word click-to-seek when inline `<mm:ss.xx>` timestamps are present.
- **Persistent `Sync Offset` stepper:** Adjust lyrics from `-2000ms` to `+2000ms` (`25ms` steps) directly in the `Lyrics` header to compensate for HDMI, TV, or Bluetooth audio latency.
- **Upgraded offline `Aa Romanize`:** Zero-dependency transliteration for **Devanagari (Hindi/Urdu/Haryanvi/Marathi)**, **Gurmukhi (Punjabi)**, and **Bengali** with an 836-word curated lyric override map, nuqta handling, schwa deletion, anusvara/chandrabindu assimilation, Gurmukhi `addak` doubling, Bengali phala/conjunct rules, and a bounded 500-line cache.

### Dual Theme & Clean Branding
- Refined **Obsidian Dark Mode** (`#0B0C0E` / `#C9A779` Champagne / `#F1F0EC` Ivory) and **Warm Alabaster Light Mode** (`#F5F3EE` / `#ECE9E1` linen / `#8F6934` burnished bronze / `#161513` charcoal controls).
- Custom `Sonora` icons (app, taskbar, system tray, NSIS installer/uninstaller) and clean English tray menu (`Show Sonora`, `Quit`).
- Upstream RustMusic auto-updater disabled so Sonora never polls or overwrites itself with upstream releases.

---

## System Requirements
- **Windows 10 or Windows 11 (64-bit)**
- **Microsoft Edge WebView2 Runtime** (pre-installed on Windows 11 and most Windows 10 systems; downloaded automatically by the installer if missing)

---

## Download
Download the latest Windows installer from:  
**[https://github.com/jodrony/Sonora/releases/latest](https://github.com/jodrony/Sonora/releases/latest)**

> **Upgrade Note (Old Beta Users):** `v1.0.0` uses the decoupled app/installer identity `com.jodrony.sonora` (publisher `jodrony`) and a fresh WebView2 profile, so uninstall any older beta build once before installing `v1.0.0`. The existing SQLite library database and cover cache remain in the legacy `com.larevuegeek.rustmusic` folder to preserve local libraries until a future migration.

> **Windows SmartScreen Note:** Because this release is not signed with a commercial code-signing certificate, Windows SmartScreen may show a warning on first launch. Click **More info → Run anyway** after verifying the file's SHA-256 checksum from the release page.

---

## Build from Source

### Prerequisites
- [Node.js](https://nodejs.org) 24 (or 20+ supporting `Promise.withResolvers`)
- [Rust](https://rustup.rs) (stable)
- [CMake](https://cmake.org) (required to build `libopus`)
- Visual Studio Build Tools with C++ desktop workload (Windows)

### Commands
```powershell
npm ci
# Development preview
npm run dev
# Frontend production build check
npm run build
# Windows installer bundle (NSIS)
npm run tauri -- build
```

---

## License & Attribution

Sonora is distributed under the **GNU General Public License v3.0 (GPL-3.0)** — see [LICENSE](LICENSE).

Forked from **[RustMusic](https://github.com/larevuegeek/rustmusic-desktop)** by LaRevueGeeK (also licensed under GPL-3.0).  
Sonora builds on RustMusic's Rust audio engine and core desktop architecture with:
- Custom Dark (`Obsidian` / `Champagne`) & Light (`Alabaster` / `Burnished Bronze`) design system
- Adaptive performance modes (`Standard`, `Low Power`, `Mini Player`, and `Auto-Suspend`)
- Smooth scrollable volume control and `>= 1s` listened-only `Previous` history
- Physical queue drag-and-drop and WAAPI `↑` / `↓` swaps
- Strict Apple Music-style lyric synchronization, Enhanced LRC word sweep, `Sync Offset` stepper, and upgraded offline `Aa Romanize`
- Decoupled app identity (`com.jodrony.sonora`), custom Sonora icons, English tray labels, NSIS lifecycle hooks, and disabled upstream auto-updater
