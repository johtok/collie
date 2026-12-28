# Handoff: Whip Native — SSH works in a fixture; Android and Herdr parity remain open

## Goal and release gate

Finish the Android-first Rust/Makepad rewrite of Whip. Reuse Whip's Rust transport, render with Makepad + `alacritty_terminal`, and use Termux only as an ergonomics reference. No React Native, Hermes, JavaScript bridge, or WebView in the terminal path. Do not ask the operator to retry another partial APK: finish and verify the agreed feature set before replacing the download. The broader requirements are in `/home/johtok/git/WHIP-MAKEPAD-HANDOFF.md`.

## Working tree and artifact

- Repo: `/home/johtok/git/whip-makepad`, branch `makepad-android`, base `f97fa3f093c1d24937aa3f51900b48e47a6bd22d`, `origin` points to upstream `kosumic/whip`. Work is **uncommitted**: `native/` and `.tickets/` are untracked; `packages/react-native-whip-ssh/rust/src/lib.rs` is modified. Preserve these files and do not push to upstream.
- Current internal ARM64 APK: `native/target/artifacts/whip-native-m2-ssh-arm64.apk` (126 MiB), SHA-256 `14dac9ab7403e6783b7121ec90c0bbb2342fa474e386a1ee0821a9089e348c68`. Debug-signed; package `org.whipnative.prototype`; minimum SDK 26, compiled against API 33. The build targets the Galaxy S26 baseline; an FP16-capable CPU is required by a transitive kernel in this build. Not a release or a device-tested APK.
- The old browser download was **M1, replay-only**. The M2 artifact was kept local. `whip-handoff-web.service` is inactive as of this handoff. Do not restart it to serve the old APK as the current build.

## What exists

- `native/app/src/main.rs`: Makepad login, status, disconnect, terminal widget, mobile key toolbar, grid sizing, and scrollback. No local replay in M2.
- `native/app/src/ssh.rs`: one password SSH session through `HostRuntime`. It requires an independently verified OpenSSH server public-key line, rejects a mismatch before authentication, and stores neither credential nor pin on disk. Uses Whip's existing Tokio runtime. Raw output is routed by runtime and terminal ID with at most 16 × 16 KiB queued in the app; the UI drains in bounded batches. SSH input and resize use the separate writer. A disconnect allows a **fresh** session; it does not restore the old shell automatically.
- `native/app/src/ime.rs`: Android full-state IME adapter; suppresses pre-edit and deduplicates committed snapshots. This is unit-tested, not verified on Samsung Keyboard or Gboard. `native/terminal/src/lib.rs` owns the Alacritty parser/grid, scrollback, cursor, bracketed paste, and terminal replies; it ignores remote clipboard requests.
- `packages/react-native-whip-ssh/rust/src/lib.rs`: small Rust-only seam exposing Whip's Tokio handle and existing host-key verifier. The app currently owns a process-global event sink and replaces the in-memory host-pin set; **make both multi-session-safe before adding tabs**. Don't duplicate the SSH backend or relax host-key checks to simplify login.

## Checks and reproducibility

Eight host tests passed: a loopback SSH protocol fixture covered wrong-pin rejection before authentication, accepted password authentication, interactive ANSI I/O, PTY resize, and opening a fresh session; the other tests covered key parsing, IME snapshots, and terminal behavior. The Linux login UI started in a GLES smoke check. The Android APK built and its signature, ARM64 ABI, package ID, and INTERNET-only manifest were verified. **No physical Android install or run, actual IME verification, stock Whip baseline, or performance measurement.** The previous raw logs in `/tmp/whip-makepad.55rXeA/` are no longer available; regenerate evidence as needed.

Build from `native/` using [README.md](README.md): `cargo test --workspace --locked` and `./scripts/build-android.sh`. The script needs the **full** NDK and carries narrow workarounds for the pinned Makepad CLI's generated Cargo wrapper, its `android-33-ext4` CMake value, and the FP16 kernel. Pins: Makepad `15cf31c3a0f67f762acf7c382b8322554b6415d3`, Alacritty `3eb15387addf2861e07fbc02c3aa628725199333`; use `native/Cargo.lock`. A local build cache still exists at `/home/johtok/.local/state/whip-makepad-build.I1VAEi/`; it is not required for reproducibility.

## Resume here

1. Claim `wm-o87h` and `wm-y6xg` as appropriate (`TICKETS_DIR="$PWD/.tickets"`, unique `TASK_ACTOR`, then `tk claim <full-id>`). Use the S26 and a controlled SSH host to verify shell I/O, vim/tmux, Samsung Keyboard/Gboard/hardware keys, rotation, scroll, burst output plus typing, disconnect/background, and recovery. Preserve the stock Whip install. Capture stock performance using its optimized native WebView path, not its legacy JS fallback.
2. `wm-574s` — Port Herdr workspace/pane and agent state plus **typed in-process** frame delivery. Inspect `herdr_terminal.rs`, `host_runtime/terminal.rs`, and `src/lib/terminalFrameSequence.ts`. Preserve sequence and generation fencing, resets, gap recovery, remote scrolling, and reconnect semantics. A full frame is a visible repaint, not scrollback. Verify graphics/replies, offline snapshots and queued submissions before enabling attachments.
3. `wm-jshn` — Add scoped session routing, multiple hosts/tabs, key auth, Android Keystore-backed credentials, SFTP/file sharing, previews, notifications, and the remaining agreed Whip workflows. Do not label the result feature-complete without device and workflow evidence. Keep release licensing, branding, signing, and performance claims separate from this debug APK.
