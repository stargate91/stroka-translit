# Changelog

All notable changes to Stroka are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.2.2] - 2026-12-17

### Added

- **Russian Stress Mark (`U+0301`) Support (`src/translit.rs`, `src/editor_bridge.rs`, `src/ui/`):** Added live `^` stress-mark insertion on stressable Russian vowels (intentionally excluding `ё`/`Ё`), `+^` literal escape, lossless `cyrillic_to_latin` / `latin_to_cyrillic` round-tripping, a clickable `^  ´` guide chip, and a virtual-keyboard `´` toggle key.
- **NixOS Packaging (`flake.nix`):** Added `flake.nix` with runtime library `RPATH` wrapping and development shell support.

### Fixed

- **Login Autostart Validation (`src/autostart.rs`):** Verified that the registered Windows `Run` / Linux `.desktop` `Exec=` executable exists and matches the current binary, respected Windows `StartupApproved\Run` disabled overrides in `is_enabled()`, cleared stale disabled overrides when re-enabling, and stripped `\\?\` verbatim prefixes.
- **Release Packaging (`scripts/build-linux.sh`, `.github/workflows/release.yml`):** Stripped carriage returns when parsing the crate version and matched all `Stroka*` artifacts when generating `SHA256SUMS.txt`.

## [0.2.1] - 2026-12-07

### Added

- **End-to-End Integration Suite (`tests/e2e_scenarios.rs`):** Added 45 real-memory and OS-integrated scenarios (`s00` + `s01`–`s44`) exercising live phonetic transliteration, `Ctrl+Z`/`Ctrl+Y`/QWERTZ undo/redo, real OS clipboard roundtrips, keybinding recording/conflict checks, titlebar drag/resize behavior, single-instance IPC wake-up, rotating disk logging, and live `theme.css` hot-reloading via `StrokaApp::new_isolated`.
- **Diagnostics & Panic Hook (`src/logger.rs`):** Installed an idempotent panic hook (`logger::install_panic_hook`) capturing unhandled panic locations and payloads into `stroka.log` before abort, surfaced previously swallowed IPC/prefs/theme/PNG/autostart errors, and added PII-free lifecycle debug logs across window visibility transitions and tray/hotkey events.
- **Automated Release Workflow (`.github/workflows/release.yml`):** Added a tag-triggered (`v*`) GitHub Actions release pipeline building and attaching Windows `.exe`, Linux `.deb`, Type-2 `.AppImage`, and `SHA256SUMS.txt` assets.

### Changed

- **Separation of Concerns Refactor (`src/app/`, `src/clipboard.rs`, `src/autostart.rs`):** Extracted persistent OS clipboard ownership into `ClipboardService`, moved `AutostartCoordinator` and off-thread worker wrappers into `src/autostart.rs`, and split window chrome/drag state (`WindowController`) and shortcut recording (`ShortcutRecorder`) into `src/app/` submodules.
- **CI Optimization (`.github/workflows/ci.yml`):** Restricted `push` CI triggers to `main` while keeping `pull_request` active to avoid duplicate workflow runs on open PRs.

## [0.2.0] - 2026-12-06

### Changed

- **Pure-Rust Desktop Architecture:** Replaced the Tauri v2, TypeScript, WebView2, and Node.js stack with a native pure-Rust `iced 0.14` daemon (`wgpu` hardware rendering with `tiny-skia` software fallback), reducing footprint and removing external JS/browser dependencies.
- **Incremental `O(1)` Live Transliteration:** Switched keystroke processing to prefix/lookback patching (`live_char_patch`) with cached UTF-8 character/word/selection metrics in `editor_bridge.rs`, non-blocking coalesced `prefs.json` saves, and cached `OnceLock` chrome SVG handles.
- **Refined UI Layout & Chrome:** Moved app utilities into a clean titlebar menu (`Launch at login`, `Keybindings`, `About Stroka`), adopted wrapping guide chips (`Row::wrap()`), removed the inner border below the titlebar, and updated `README.md` and `scripts/build-linux.sh`.

### Added

- **Customizable Keybindings (`src/keybindings.rs`):** Interactive Keybindings modal (`F1`) with click-to-record capture, live global hotkey rebinding (`DesktopController::rebind_global_hotkey`), conflict and reserved editor-shortcut validation (`NeedsModifier`, `ReservedEditor`, `Conflict`), `Reset defaults`, `physical_key` matching under Cyrillic layouts, and dynamic tray/menu hints.
- **Auto-Expanding Editor & Stroka Scrollbar:** Text editor grows dynamically downward as content expands and transitions cleanly to a theme-styled vertical pill scrollbar with smart last-line caret scroll following.
- **Borderless Drag Threshold & Edge Resizing:** Added a `4px` titlebar drag threshold with native double-click maximize/restore plus invisible `5px` edge / `10x5px` corner resize handles across all 8 directions when unmaximized.
- **Login Autostart & Silent Startup (`src/autostart.rs`):** Added `--minimized` / `--hidden` background tray startup and an OS-synced *Launch at login* toggle (Windows `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` via `reg.exe` with `CREATE_NO_WINDOW`, Linux XDG `autostart/stroka.desktop`).
- **Live Theme File Watching & About Dialog:** Added 1-second background polling of candidate `theme.css` files in `src/theme.rs` and an About dialog displaying version metadata and the resolved `theme.css` path.

### Removed

- **Tauri & Frontend Tooling:** Removed `src-tauri/`, `package.json`, `vite.config.ts`, `tsconfig.json`, TypeScript sources/CSS, ESLint/Stylelint/Knip configs, Vitest tests, and Playwright E2E scripts.

## [0.1.0] - 2026-12-06

### Added

- **Transliteration Engine:** Incremental O(N) phonetic transliteration matching `translit.ru` ("Osnovnoj") rules, supporting digraphs/trigraphs (`zh`, `ch`, `sh`, `shh`, `tvz`, `mjz`), umlauts (`ö`, `ä`, `ü`), `+` disambiguation (`s+h`, `j+o`), and batch `To Russian` / `To Latin` conversion.
- **Segmented Typing Mode (`F2`):** Monochrome `[ Russian | Latin ]` toggle switching live transliteration off for raw URLs or Latin text while updating textarea spellcheck context.
- **Interactive Guide & On-Screen Keyboard:** Clickable phonetic guide chips and a focus-preserving Russian virtual keyboard inserting directly at the current selection or caret.
- **Undo / Redo & Clear Recovery:** Bounded 100-entry `Ctrl+Z` / `Ctrl+Y` (`Ctrl+Shift+Z`) history stack covering live rewrites, pastes, batch transforms, and 1-click recovery after `Clear`.
- **Multi-Language Support (`EN` / `HU` / `RU`):** Zero-dependency typed JSON i18n engine with CLDR plural rules (`Intl.PluralRules`), localized number formatting (`Intl.NumberFormat`), keyboard-navigable dropdown with inline SVG flags, and synchronized native system tray menu labels.
- **Theming:** Built-in monochrome Dark and Light themes plus automatic hot-reloading of `$XDG_CONFIG_HOME/stroka/theme.css` (and Noctalia template compatibility) with `@import`/`url()` sanitization and a 128 KiB size cap.
- **Shortcuts Modal & Global Hotkey Diagnostics:** Minimalist 4-row keyboard shortcuts modal triggered via the clickable `Ctrl+Alt+T` badge or `F1`, with automatic warning indicators if the global hotkey fails to register.
- **Native Desktop Integration:** Single-instance window focusing, frame-throttled borderless window drag avoiding Win32 Aero Shake, titlebar maximize/restore/minimize/pin controls with monochrome inline SVG icons, multi-monitor offscreen bounds recovery, rotating disk logs (`stroka.log`, 1 MiB x 3 backups), and global frontend error forwarding.
- **Verification & Cross-Platform Builds:** Static checks (`tsc`, `eslint`, `stylelint`, `knip`, `rustfmt`, `clippy`), Vitest unit tests, Rust unit/integration tests, 35 Chromium Playwright E2E scenarios, and WSL Linux packaging script (`.deb` and `.AppImage`) alongside Windows NSIS installer builds.
- **Documentation & Licensing:** English `README.md` with desktop screenshot (`stroka.png`) and `MIT` `LICENSE`.

[Unreleased]: https://github.com/stargate91/Stroka-translit/compare/v0.2.2...HEAD
[0.2.2]: https://github.com/stargate91/Stroka-translit/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/stargate91/Stroka-translit/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/stargate91/Stroka-translit/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/stargate91/Stroka-translit/releases/tag/v0.1.0

