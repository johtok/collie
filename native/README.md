# Whip Native prototype

The `makepad-android` branch keeps Whip’s history and isolates the new Rust workspace in `native/`. The direct SSH screen connects through Whip’s `HostRuntime` and renders remote PTY output in Makepad via `alacritty_terminal`. There is no local replay, local PTY, Termux code, JavaScript, or WebView in this path.

Enter the host, port, username, password, and **verified SSH server public key** (the `ssh-ed25519 …` public-key line, not a fingerprint or private key). Obtain the key through a trusted channel, such as the server console or your administrator. The connection rejects unrecognized keys before sending the password. No credentials or host pins are saved; only one SSH session can be open at a time.

Once connected, tap the grid to open the keyboard, drag to scroll, or use the on-screen arrows, Tab, Esc, and Ctrl+C. Changing the grid size sends an SSH PTY resize. After disconnection you can start a fresh session; automatic restoration is not implemented.

## Build

From `native/`, with Rust via rustup and the Android tools provisioned under your own account:

```sh
cargo install --git https://github.com/makepad/makepad \
  --rev 15cf31c3a0f67f762acf7c382b8322554b6415d3 cargo-makepad
cargo makepad android --abi=aarch64 install-toolchain --full-ndk
./scripts/build-android.sh
```

If the SDK is installed separately, set `MAKEPAD_ANDROID_SDK` to its absolute path. The default output is `target/makepad-android-apk/whip_makepad/apk/whipnativeprototype.apk`, a debug-signed APK with application ID `org.whipnative.prototype`. For an explicitly selected test phone, use `adb -s SERIAL install <apk>` and open **Whip Native Prototype**. Do not use this prototype/signature for distribution.

On Linux, `cargo test --workspace --locked` runs the grid tests and a private loopback SSH fixture covering host-key rejection, password authentication, interactive ANSI bytes, and PTY resize. `cargo run --locked -p whip-makepad` opens the app for local smoke testing, not as a Linux release target.

## Verification and limits

Host-side tests passed against an actual loopback SSH protocol server, including pin rejection before password authentication, interactive ANSI output/input, and PTY resize. Separate unit tests exercise Android IME snapshot deduplication and pre-edit, not a physical keyboard run. The current ARM64 debug build targets the Galaxy S26 baseline; Whip’s transitive half-precision math kernel requires an FP16-capable CPU in this build. No physical Android run, stock Whip baseline, or performance claims yet. Herdr, multi-tab routing, key authentication, protected credential storage, and the remaining Whip workflows are not implemented. Device work and SSH follow-up are tracked in `.tickets/` at the repository root. The previously served M1 APK is still the old replay-only artifact, not a completed release.
