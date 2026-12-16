# Stroka

**Zero-bloat, pure-Rust desktop Russian phonetic transliteration pad.**

Summon it from anywhere with a global hotkey, type Russian phonetically on any Latin keyboard using `translit.ru` ("Osnovnoj") rules, copy back to any app with one chord, and tuck it right back into the tray. No OS input layout switching, no browser engine, no Node runtime.

![Stroka desktop window](./stroka.png)

---

## Why Stroka

Flipping OS keyboard layouts breaks rhythm fast when you mix Cyrillic replies with URLs, commands, or code. Stroka sits quietly in your system tray behind a customizable global shortcut (`Ctrl+Alt+T` by default): hit the hotkey, write in live phonetic transliteration or toggle back to raw Latin (`F2`), press `Ctrl+Enter` to copy and hide, and stay right where you were.

---

## Highlights

- **Pure Rust Native Stack (`iced` + `wgpu` / `tiny-skia`):** Hardware-accelerated GPU rendering with automatic `tiny-skia` software fallback, fast cold start, and minimal memory footprint.
- **Exact `translit.ru` ("Osnovnoj") Engine:** O(1) incremental live rewriting preserves caret and selection on every keystroke, handles digraphs and trigraphs (`zh`, `ch`, `sh`, `shh`, `tvz`, `mjz`), umlauts (`ö`, `ä`, `ü`), soft/hard signs (`'`, `#`), `+` disambiguation (`s+h` -> `сх`, `j+o` -> `йо`, `z+h` -> `зх`), and full-buffer `To Russian` / `To Latin` conversion.
- **Customizable Keybindings:** Click any shortcut chip in the Keybindings modal (`F1` or from the menu) to rebind `GlobalToggle`, `SwitchMode`, `CopyAndHide`, `HideWindow`, or `OpenKeybindings` live, with conflict detection, editor-shortcut protection, and physical-key matching even under a Cyrillic OS layout.
- **Auto-Expanding Editor + Smart Scroll:** Compact input box that grows downward as you type, switches to a theme-matched Stroka pill scrollbar on overflow, and follows the caret automatically when editing at the bottom.
- **Full 33-Letter Russian Virtual Keyboard & Guide:** Focus-preserving clickable ЙЦУКЕН drawer covering all 33 modern Cyrillic letters (lowercase and uppercase via `Shift`) plus Russian typographic quotes (`« »`, `„ “`), `№`, and punctuation, alongside a wrapping quick-reference chip bar.
- **100-Step Coalesced History:** Word-boundary and burst Undo/Redo (`Ctrl+Z` / `Ctrl+Y` / `Ctrl+Shift+Z`) across live transliteration rewrites, pastes, virtual keyboard input, batch transforms, and 1-click `Undo clear`.
- **Tray Daemon & Launch at Login:** Silent `--minimized` / `--hidden` startup mode, live-synced tray tooltip/menu, Always on Top pin, 4px drag threshold with double-click maximize/restore, 8-edge borderless window resizing, and cross-platform autostart toggle (Windows `HKCU\...\Run` and Linux XDG `.desktop`).
- **3 Locales (`EN` / `HU` / `RU`) & Live `theme.css`:** Instant language switching with CLDR plurals and crisp inline SVG flags, built-in Dark/Light palettes, and live-reloaded user CSS (`theme.css`, including Noctalia templates in [`noctalia/stroka/`](./noctalia/stroka/README.md)) guarded against `@import`/`url()` with a 128 KiB cap.

---

## Phonetic Mapping Reference

| Latin input | Cyrillic | Notes |
| --- | --- | --- |
| `jo`, `yo`, `ö` | `ё` | Uppercase rules match (`Jo`, `Yo`, `Ö`) |
| `zh` | `ж` | Split with `+`: `z+h` -> `зх` |
| `h`, `x` | `х` | Cyrillic `kha` |
| `c` | `ц` | Soft/hard disambiguation supported |
| `ch` | `ч` | Split with `+`: `c+h` -> `цх` |
| `sh` | `ш` | Split with `+`: `s+h` -> `сх` |
| `shh`, `w` | `щ` | Split `sh+h` -> `шх`, `sx+h` -> `схх` |
| `#`, `tvz` | `ъ` | Double `##` produces uppercase `Ъ` |
| `y` | `ы` | Vowel yery |
| `'`, `mjz` | `ь` | Double `''` produces uppercase `Ь` |
| `je`, `ä` | `э` | Plain `e` produces `е` |
| `ju`, `yu`, `ü` | `ю` | Same for uppercase |
| `ja`, `ya`, `q` | `я` | Same for uppercase |

---

## Default Shortcuts

All five application shortcuts can be inspected and rebound live inside Stroka via the menu or `F1`:

| Default | Action |
| --- | --- |
| `Ctrl+Alt+T` | Global toggle: show/focus Stroka or hide to tray from any app |
| `F2` | Switch live mode between Russian transliteration and Latin |
| `Ctrl+Enter` | Copy buffer to clipboard and hide Stroka |
| `Esc` | Close active menu/modal, or hide Stroka keeping your draft |
| `F1` | Open or toggle Keybindings modal |

Standard editor controls (`Ctrl+Z`, `Ctrl+Y`, `Ctrl+Shift+Z`, `Ctrl+C`, `Ctrl+V`, `Ctrl+X`, `Ctrl+A`) remain active inside the editor at all times.

---

## Architecture

Stroka enforces `unsafe_code = "forbid"`, strict `clippy::pedantic`, zero `unwrap`/`expect`/`panic` in runtime paths, and clean module boundaries:

```text
src/
  main.rs              iced daemon entrypoint, window lifecycle, event routing
  lib.rs               Core domain exports
  translit.rs          O(1) live patch + O(N) translit.ru ("Osnovnoj") engine
  editor_bridge.rs     iced TextEditor bridge, UTF-8 cursor sync, cached metrics
  history.rs           Bounded 100-step word/burst Undo/Redo stack
  keybindings.rs       Table-driven shortcuts, conflict validator, physical-key matching
  keyboard.rs          33-letter Russian ЙЦУКЕН virtual keyboard layout
  i18n.rs              Embedded en/hu/ru dictionaries, CLDR plurals, number grouping
  prefs.rs             Non-blocking coalesced prefs.json background writer
  theme.rs             Dark/Light tokens, CSS override parser, 1s theme.css watcher
  css_color.rs         Zero-dependency CSS hex/rgb/rgba/color-mix parser
  desktop.rs           System tray, global-hotkey live rebinding, clipboard, PNG icons
  autostart.rs         Safe Windows Run registry & XDG .desktop login autostart
  logger.rs            Async 1 MiB x 3 rotating UTC disk logger (stroka.log)
  ui/
    mod.rs             Workspace layout, auto-expanding editor, 8-way resize handles
    titlebar.rs        Draggable chrome (4px drag threshold), anchored menus
    overlays.rs        Interactive Keybindings capture modal & About modal
    styles.rs          Cached SVG handles, themed buttons, custom pill scrollbar
```

---

## Build & Run

### Prerequisites

- Stable **Rust** toolchain (`rustc`, `cargo`, `rustfmt`, `clippy`)
- On Linux: standard tray/clipboard/Wayland/X11 system libs (`libdbus`, `libxkbcommon`, Wayland/X11 client dev packages)

### Commands

```bash
# Run in development mode (start hidden with --minimized)
cargo run --release
cargo run -- --minimized

# Format, lint cleanly (-D warnings), and run all unit tests
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test

# Build release binary for host OS
cargo build --release

# Build Linux release artifact (also works from WSL2 on Windows)
./scripts/build-linux.sh

# Nix / NixOS (bundles Wayland, X11, xkbcommon, and GPU runtime RPATHs)
nix run
nix build
nix develop -c cargo run --release
```

---

## Custom User Themes

Create or drop a `theme.css` overriding Stroka's `:root` tokens into the first matching location:

- `$XDG_CONFIG_HOME/stroka/theme.css`
- `~/.config/stroka/theme.css`
- Platform config directory shown inside `About Stroka` (for example `%APPDATA%\swaya\stroka\config\theme.css` on Windows)

Stroka monitors candidate paths every second and updates colors live without restarting. Ready-to-use Noctalia dynamic templates live in [`noctalia/stroka/`](./noctalia/stroka/README.md).

---

## License

Open source under the [MIT License](./LICENSE) at [stargate91/Stroka-translit](https://github.com/stargate91/Stroka-translit). See [CHANGELOG.md](./CHANGELOG.md) for release notes.
