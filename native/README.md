# Collie prototype

Collie is the Android-first Rust terminal on Whip’s `makepad-android` branch. It uses Whip’s `HostRuntime` for SSH and Herdr, Makepad for the UI, and `alacritty_terminal` for the grid. There is no local replay, Termux code, JavaScript bridge, or WebView in this path. See [the current Collie handoff](COLLIE-HANDOFF.md), [the v0.1 scope](COLLIE.md), and [the historical M2 checkpoint](HANDOFF.md).

Enter the host, port, username, password, and **verified SSH server public key** (the `ssh-ed25519 …` public-key line, not a fingerprint or private key). Get the key through an independent trusted channel such as the server console. Enable **SSH jump host** to enter a separate set of details and verified server key for the jump. Each hop rejects mismatched keys before authenticating to that hop. No credentials or pins are saved. The UI currently opens one connection at a time.

For key-only hosts, select **Use an SSH login key** and tap **Generate and copy public key**. Authorize the copied public key on the server for the selected username. Keep Collie running while you do this: the private key stays in the app’s memory and is lost when the process exits. The copied login public key is separate from the independently verified server key you paste into the form. Passwords still work for direct SSH and jump hosts.

**Import JSON** loads a Collie v1 profile copied to the clipboard. It fills the connection form without connecting. **Copy JSON** exports the current host settings, optional jump host and Herdr session, and a diagnostic report with the current public login key and last SSH result. Passwords, private keys, and passphrases are never included; importing a profile does not select or replace a login identity. The download page can open a JSON file for copying or save a pasted export as a `.json` file.

Enable **List Herdr sessions** to browse the connected PC’s workspace, pane, harness, and status inventory using **Sessions**. Leave the session name blank for the default socket. The list is read-only; **Terminal** returns to the independent SSH shell. If Herdr is unavailable, the SSH shell remains usable.

Tap the terminal to open the keyboard, drag to scroll, or use the on-screen arrows, Tab, Esc, and Ctrl+C. Changing the grid sends an SSH PTY resize. After disconnection, Connect starts a fresh shell.

## Build

From `native/`, with Rust via rustup and the Android tools provisioned under your own account:

```sh
cargo install --git https://github.com/makepad/makepad \
  --rev 15cf31c3a0f67f762acf7c382b8322554b6415d3 cargo-makepad
cargo makepad android --abi=aarch64 install-toolchain --full-ndk
./scripts/build-android.sh
```

If the SDK is installed separately, set `MAKEPAD_ANDROID_SDK` to its absolute path. The default output is `target/makepad-android-apk/whip_makepad/apk/collie.apk`, a debug-signed APK with application ID `org.collie.prototype`. For an explicitly selected test phone, use `adb -s SERIAL install <apk>` and open **Collie**. Do not use this prototype/signature for distribution.

On Linux, `cargo test --workspace --locked` runs terminal and IME tests plus loopback fixtures for direct SSH, an SSH jump host, Ed25519 login against a key-only SSH fixture, and a scripted Legacy Herdr server over authenticated SSH. `cargo run --locked -p whip-makepad` opens the app for local smoke testing, not as a Linux release target.

## Limits

The ARM64 recipe targets the Galaxy S26 baseline; Whip’s transitive half-precision math kernel requires an FP16-capable CPU. An APK build does not verify physical Android IME, background behavior, or performance. Herdr pane attachment, saved PC profiles, multiple sessions in the UI, importing and saving reusable keys, other proxy types, browser previews, and Android notifications/Bubbles are still pending. The previously served M1 APK is the old replay-only artifact, not a completed release.
