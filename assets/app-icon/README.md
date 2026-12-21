# Brum app icon

The Brum iso mark (`public/brand/brum-iso.svg`) in butter `#feed9d` on a charcoal `#2d2825` rounded tile
(`viewBox="0 0 512 512"`, `rx=112`). Nightly builds use a darker field, `#171412`. The macOS files add
Apple's transparent margin (tile = 824/1024 of the canvas). Licence: see `LICENSE.txt`.

| File | Used by |
|---|---|
| `brum.svg`, `brum-small.svg`, `brum-1024.png` | master art, docs |
| `brum-macos-512.png` | runtime Dock icon (`apps/brum/src/main.rs`) |
| `brum.icns` | `cargo xtask bundle` |
| `brum.ico` | embedded in the Windows `.exe` (`apps/brum/build.rs`) |
| `hicolor/*/apps/com.kiogu.brum.{png,svg}` | Linux icons; the 128 px one is also the mark in the app bar and About box |
| `brum-nightly*` | Nightly builds |

`packaging/icons.sh` regenerates the stable PNGs, `.ico` and `.icns` from `brum.svg` (needs `resvg`).
