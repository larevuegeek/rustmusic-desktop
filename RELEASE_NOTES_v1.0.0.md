# Sonora v1.0.0

First stable release of **Sonora** — a refined, low-overhead Windows audiophile music player forked from [RustMusic](https://github.com/larevuegeek/rustmusic-desktop) (GPL-3.0).

## Highlights

- **Adaptive Performance Modes:**
  - **Standard Mode:** Full frosted glass chrome, ambient album-art backdrops, and zero-idle-cost dot-grid cursor spotlight.
  - **Low Power Mode:** Opaque Obsidian / warm Light Mode surfaces with blur, spotlight, and decorative glows unmounted for smooth GT 710 / low-RAM performance.
  - **Mini Player Mode:** Compact playback-only layout that unmounts Library, Sidebar, Queue, and Lyrics views *(reduces GPU/CPU and JS/DOM overhead; WebView2 runtime memory stays resident)*.
  - **Auto-Suspend:** Pauses UI progress ticking, pointer listeners, and non-essential polls when hidden/minimized without interrupting audio.
- **Refined Dark & Light Modes:** Obsidian `#0B0C0E` + Champagne `#C9A779` Dark Mode, and elevated warm Alabaster `#F5F3EE` + Linen `#ECE9E1` + Burnished Bronze `#8F6934` + Charcoal `#161513` Play controls in Light Mode.
- **Strict Apple Music-Style Lyrics Sync:**
  - Fixed LRC `[offset:]` semantics and tightened clock locking (`180ms` drift re-anchor, `1.15s` stall clamp).
  - Active-line-only Enhanced LRC word-by-word linear sweep with word click-to-seek (line-only lyrics stay cleanly line-synced with zero fake drift).
  - Persistent `Sync Offset` control (`-2000ms` to `+2000ms`, `25ms` steps) in the `Lyrics` header for HDMI/TV/Bluetooth audio latency.
- **Upgraded Offline `Aa Romanize`:** Curated 836-word override map plus improved Devanagari, Gurmukhi (Punjabi), and Bengali rules with a bounded 500-line cache.
- **Physical Queue Interaction:** Floating portal drag-and-drop card, live parting rows, edge auto-scroll, `Escape` cancel, animated `↑` / `↓` WAAPI swaps, `>= 1s` listened-only `Previous` history, folder picker, and 3-state shuffle (`Normal → Shuffle → Most Played`).
- **Smooth Scrollable Volume:** Shared non-passive wheel stepping (`2%` / `1%` with `Shift`) and coalesced IPC writes across `Now Playing`, bottom player bar, and `Mini Player`.
- **Clean Release Hygiene:** Removed `BETA` badge, updated `About Sonora` to `v1.0.0`, decoupled app identity (`com.jodrony.sonora`, publisher `jodrony`), disabled upstream RustMusic auto-updater, custom Sonora installer/uninstaller icons, and NSIS pre-install/pre-uninstall process cleanup hooks.

## Important Upgrade Note (Old Beta Users)

`v1.0.0` uses a new decoupled app/installer identity (`com.jodrony.sonora`, publisher `jodrony`) and a fresh WebView2 profile.  
If you previously installed a beta build (`com.larevuegeek.rustmusic`), **uninstall the old beta once before installing `v1.0.0`** so Windows Apps & Features and shortcuts stay clean.

Your existing SQLite library database and cover cache remain in the legacy `com.larevuegeek.rustmusic` folder to preserve local libraries until a future migration.

## Windows SmartScreen Note

This installer is not signed with a commercial code-signing certificate. If Windows SmartScreen appears on first launch, verify the SHA-256 checksum below and then click **More info → Run anyway**.

## Verify Checksum (PowerShell)

Compare the output of the command below against the attached `.sha256` file:

```powershell
Get-FileHash .\Sonora*.exe -Algorithm SHA256
```

## License & Attribution

Licensed under **GPL-3.0**. Forked from **[RustMusic](https://github.com/larevuegeek/rustmusic-desktop)** by LaRevueGeeK.
