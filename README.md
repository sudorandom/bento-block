# Bento Block (Game Boy Advance)

<p align="center">
  <img src="docs/cartridge.png" alt="Bento Block Game Boy Advance Cartridge" width="560" />
</p>

A Cozy Pastel Retro block-puzzle game built in Rust with `agb` for Game Boy Advance emulators and real GBA hardware.

## Download

- **[Download `bento-block.gba` (Latest Release)](https://github.com/sudorandom/bento-block/releases/latest/download/bento-block.gba)** ([SHA-256](https://github.com/sudorandom/bento-block/releases/latest/download/bento-block.gba.sha256))
- [View release notes and all releases](https://github.com/sudorandom/bento-block/releases/latest)

Load `bento-block.gba` in any GBA emulator (mGBA, RetroArch, OpenEmu, Delta) or copy it to a flashcart or handheld like an R36S.

## Screenshots

| Title Screen | Active Gameplay |
| :---: | :---: |
| ![Bento Block Title Screen](docs/screenshots/title.png) | ![Bento Block Gameplay](docs/screenshots/gameplay.png) |

| Line Clear & Streak FX | Pause & BGM Switcher |
| :---: | :---: |
| ![Bento Block Line Clear](docs/screenshots/line_clear.png) | ![Bento Block Pause Menu](docs/screenshots/pause.png) |

## Gameplay & Features

- **Classic 8x8 Endless Puzzle**: Pack polyominoes from a 3-piece tray into the wooden 8x8 bento board to clear full rows and columns simultaneously.
- **Direct Ghost Cursor**: Cycle between the 3 tray pieces directly on the board with `L`, `R`, or `B`. Pre-clear golden highlights light up every row and column that will clear before you drop.
- **Combos & Streaks**: Clear lines within 3 placements to keep your streak alive and multiply line-clear points. Clearing the entire board grants a +500 All-Clear bonus.
- **Smart Fair Bag**: Deals 3 distinct pastel colors and checks playability so runs stay fair and engaging.
- **4-Track Cozy Lo-Fi Soundtrack**: Four original 18157 Hz seamlessly looping chiptune tracks (`SUNBEAM`, `MATCHA`, `MOONLIT`, `PEBBLE`) plus 8 tactile SFX. Press `SELECT` during gameplay to switch tracks live, or pick any track (or mute) from the Title or Pause menu.
- **OmniBuf + Protobuf Saves in 32KiB SRAM**: Save state is defined in `proto/bento/v1/save.proto` (linted and compiled via `buf`), encoded as a self-describing OmniBuf v1 packet (`Field #0` inline metadata), and stored inside `agb::save::SaveSlotManager` for crash-safe ghost-slot recovery and CRC protection. Auto-saves your high score, stats, selected music track, audio toggles, and mid-run board state.

## Controls

| Button | Action |
|---|---|
| `D-Pad` | Move active piece on the 8x8 board (with snappy DAS auto-repeat) |
| `A` | Drop piece / Confirm menu selection |
| `L` / `R` / `B` | Cycle between the 3 tray pieces |
| `SELECT` | Live-switch to the next BGM track (`SUNBEAM`, `MATCHA`, `MOONLIT`, `PEBBLE`) |
| `START` | Pause menu (Resume, BGM Track, SFX, Restart, Title) |

## Building & Running

Prerequisites: [`mise`](https://mise.jdx.dev/) (installs Rust `nightly-2026-07-25` with `rust-src`/`rustfmt`/`clippy`, `just`, `buf`, and `agb-gbafix` from `mise.toml`), Python 3, `omnibuf` (for save inspection), and `mGBA`.

```sh
# Install all pinned build tools via mise
mise install

# Lint proto/bento/v1/save.proto and rebuild proto/descriptor.pb with buf
just proto

# Run core game engine + OmniBuf wire conformance unit tests on host
just test

# Regenerate Cozy Pastel Retro graphics & 18157 Hz audio assets
just assets

# Build release GBA ROM (bento-block.gba)
just rom

# Launch in mGBA
just run

# Inspect any GBA .sav file as JSON via the omnibuf CLI
just inspect-save bento-block.sav
```

## Flashing to Real Hardware

`bento-block.gba` includes a valid Nintendo logo header, computed header checksum (`agb-gbafix`), and an embedded `SRAM_Vnnn` marker so flashcarts (EverDrive GBA Mini, EZ-Flash Omega DE) and emulators (mGBA, RetroArch, OpenEmu, Delta) automatically configure 32KiB SRAM saving.

## Project Layout

- `block_core/`: Zero-`alloc` `#![no_std]` game logic crate (pieces, board, pre-clear prediction, scoring/streaks, smart bag, save structs, and host unit tests).
- `block_gba/`: GBA runtime built on `agb 0.25` (tilemap/sprite renderer, 18157 Hz 4-track audio mixer, SRAM persistence, DAS input, and visual FX).
- `tools/gen_assets.py`: Dependency-free Python 3 generator for all pixel art PNGs and 4 lo-fi chiptune BGM + SFX WAVs.
