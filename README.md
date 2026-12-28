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
  <img src="https://img.shields.io/badge/APK-12%20MB%20ARM64-0e1014" alt="12 MB ARM64 APK">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0%2B-0e1014" alt="License: AGPL-3.0 or later"></a>
  <img src="https://img.shields.io/badge/Rust-Makepad-0e1014" alt="Built with Rust and Makepad">
  <img src="https://img.shields.io/badge/Android-ARM64-0e1014" alt="Android ARM64">
</p>

---

## Project Summary

**Collie** is a **12 MB**, native Android SSH &amp; Herdr terminal built in pure **Rust + Makepad** (no WebView, no JS bridge, zero Electron bloat) for supervising AI coding agents — **Pi**, **Claude Code**, **Codex CLI**, **OpenCode**, and **Antigravity CLI** — right from your phone. Designed with a **Swiss Hairline** OLED aesthetic, Collie keeps multiple hosts connected at once and puts every session one thumb-scrub away.

## Screenshots

| Home | Terminal (OLED Dark) | Terminal (Gruvbox Light) | Active Windows &amp; Spaces | Themes &amp; Settings |
| :---: | :---: | :---: | :---: | :---: |
| <img src="assets/screenshots/collie-home.png" alt="Collie Home screen" width="180"> | <img src="assets/screenshots/collie-terminal.png" alt="Collie Terminal OLED dark" width="180"> | <img src="assets/screenshots/collie-terminal-light.png" alt="Collie Terminal Gruvbox light" width="180"> | <img src="assets/screenshots/collie-active-windows.png" alt="Collie Active Windows sheet" width="180"> | <img src="assets/screenshots/collie-themes.png" alt="Collie Themes and Settings" width="180"> |

## Highlights

- **Tiny 12 MB standalone APK:** Pure Rust (`collie-ssh`, `collie-core`, `collie-terminal`, `collie-app`) with fat LTO, stripped symbols, and zero unused widget families.
- **Multi-host simultaneous connections:** Keep multiple SSH hosts connected at once, switch between them via the scrollable host bar on Home, and disconnect any host directly with `×`. Connecting stays on Home so you never get yanked into focus mode.
- **Unified right-edge Scrubber:** Shows pinned sessions from **all connected hosts together** with crisp **3-letter uppercase labels** (`REF`, `TRA`, `COL`) under colored status bulbs. Scrub across hosts in one motion, hold `1.0s` to drag-reorder, or pull left to unpin.
- **4-way cursor joystick &amp; drag-to-move cursor:** Pull the dock joystick in any direction with variable repeat speed, or swipe/hold directly on the terminal to steer the cursor.
- **Real TUI &amp; agent scrolling:** Sends SGR mouse-wheel events (or alt-screen arrow keys) so `pi`, `opencode`, `claude`, `vim`, and `tmux` scroll effortlessly with touch.
- **Image upload to chat:** Pick any photo/screenshot via Android's Storage Access Framework right from the quick bar; Collie uploads it over SSH to `/tmp/collie-upload-*.<ext>` and pastes the path into your agent prompt.
- **Persistent pins, rename &amp; Herdr sync:** Long-press any session row on Home to rename it; pin/unpin syncs to `herdr-core` labels and persists locally across disconnects and restarts. New harnesses launch as real persistent `herdr-core` sessions.
- **Per-session zoom &amp; calm ergonomics:** Pinch-to-zoom saved per session, compact icon-only quick-action bar, expandable extra-keys dock, Android IME rebase after Enter/arrows, and smart close (switches to the next session before returning Home).
- **Android Bubbles &amp; reliable reconnect:** Live drop detection for both Herdr and plain SSH hosts, automatic reconnect with clear `dropped` status, persistent `dataSync` foreground service, and a one-tap **Copy debug log** button in Settings.
- **SSH Security &amp; full-port tunneling:** Key Vault (Ed25519 / ECDSA / RSA generate &amp; import), jump hosts, TOFU host-key verification, atomic `0600` local storage, and full-origin localhost port forwarding.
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
