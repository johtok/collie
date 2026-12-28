<p align="center">
  <img src="assets/collie-icon-1024.png" alt="Collie icon" width="128">
</p>

<h1 align="center">Collie</h1>

<p align="center">
  <strong>A calm, OLED-first Android SSH &amp; Herdr terminal built in Rust + Makepad.</strong><br>
  Supervise coding agents (Pi, Claude Code, Codex, OpenCode, and more) from your phone with zero clutter.
</p>

<p align="center">
  <a href="https://github.com/johtok/collie/releases"><img src="https://img.shields.io/github/v/release/johtok/collie?include_prereleases&amp;label=release&amp;color=0e1014" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0%2B-0e1014" alt="License: AGPL-3.0 or later"></a>
  <img src="https://img.shields.io/badge/Rust-Makepad-0e1014" alt="Built with Rust and Makepad">
  <img src="https://img.shields.io/badge/Android-ARM64-0e1014" alt="Android ARM64">
</p>

---

## Project Summary

**Collie** is a lightweight, native Android SSH client designed specifically for supervising remote terminal sessions and AI coding agents managed by **Herdr**. Built around a **Swiss Hairline** OLED aesthetic (pure black backgrounds, crisp 1px borders, monochrome chrome with color reserved solely for agent status), Collie stays calm and fast with one-handed ergonomics: a proportional right-edge scrubber, per-session pinch-to-zoom, swipe-to-close/pin with Undo, full-port SSH tunneling, and Android Bubbles backed by a persistent keep-alive foreground service.

## Screenshots

| Home | Terminal | Active Windows &amp; Spaces | Themes &amp; Settings |
| :---: | :---: | :---: | :---: |
| <img src="assets/screenshots/collie-home.png" alt="Collie Home screen" width="220"> | <img src="assets/screenshots/collie-terminal.png" alt="Collie Terminal view" width="220"> | <img src="assets/screenshots/collie-active-windows.png" alt="Collie Active Windows sheet" width="220"> | <img src="assets/screenshots/collie-themes.png" alt="Collie Themes and Settings" width="220"> |

## Highlights

- **Needs-You session sorting:** Blocked agents surface first, followed by Done, Working, and Idle — marked with crisp `3×22` semantic left edge bars.
- **Minimal, calm chrome:** Borderless `38×38` ghost pin icons on Home, pill filter chips (`pinned`, `all`, spaces), and a clean focused Terminal top bar (`collie` · status · title · `+`).
- **Right-edge Scrubber:** Scrub through pinned shells with one thumb, long-press (`420ms`) to drag-reorder live, or pull left to unpin.
- **Per-session zoom:** Pinch-to-zoom saves font size independently per terminal session (`session_font_sizes`).
- **Chunky Terminal controls:** `42×40` Nerd Font quick-action icon chips, a `36dp` 1-row extra-keys dock (expandable via `…`), and a floating `↓ bottom` scrollback pill that never resizes the PTY.
- **Android Bubbles &amp; Keep-Alive:** Open a session as a Bubble from **Terminal title → Bubble icon**, paired with a `dataSync` foreground service and monochrome `ic_stat_collie` notification icon.
- **SSH Security:** Built-in Key Vault (Ed25519 / ECDSA / RSA generate &amp; import), jump-host support, TOFU host-key verification with SHA-256 fingerprints, and atomic `0600` local persistence.
- **Full-port SSH tunneling:** Detects localhost URLs and forwards the full `host:port` origin on a stable local port for testing web apps in your browser.
- **Themes &amp; Appearance:** System / Dark / Light mode with paired Dark+Light palettes (Pi / Ink, Gruvbox, Catppuccin, Solarized, Tokyo Night) plus Amber CRT and Swiss.

## Install

Download the latest ARM64 APK from [**GitHub Releases**](https://github.com/johtok/collie/releases) and install it on your Android device.

## Project Structure

- `native/app` (`collie-app`) — Makepad UI, terminal canvas, edge scrubber, Android Bubbles &amp; foreground service
- `native/core` (`collie-core`) — Atomic store, profile validation, SSH/Herdr session wrapper, tunnel normalization
- `native/terminal` (`collie-terminal`) — `alacritty_terminal`-based VT parser, scrollback, alternate screen &amp; cursor state
- `native/mockups` — Interactive HTML design showcases (`v10`–`v27`) and Collie icon/mascot assets

## Test &amp; Build

```bash
cd native
cargo test --workspace --locked

# Capture offscreen Vulkan UI screenshots
COLLIE_CAPTURE_DIR=/tmp/collie-shots MAKEPAD_OFFSCREEN=1 cargo run --locked -p collie-app

# Build ARM64 release APK (requires Android SDK/NDK 28.2.13676358 + cargo-makepad)
./scripts/build-android.sh --offline --release
```

## Thanks To

Collie stands on the shoulders of great open-source projects:

- [**Whip**](https://github.com/kosumic/whip) — the original open-source mobile SSH/Herdr project and SSH/runtime foundation that Collie evolved from.
- [**herdr-android**](https://github.com/makefunstuff/herdr-android) — inspiration for mobile Herdr supervision ideas and workflows.
- [**Makepad**](https://github.com/makepad/makepad) — the fast Rust GPU UI framework powering Collie's native Android rendering.
- [**Alacritty Terminal**](https://github.com/alacritty/alacritty) — the terminal emulation engine inside `collie-terminal`.
- [**CaskaydiaMono Nerd Font**](https://www.nerdfonts.com/) — the bundled monospace font and icon set used across the app.

## License

Licensed under **AGPL-3.0-or-later**. See [LICENSE](LICENSE) for details.
