---
id: wm-o87h
status: open
deps: []
links: []
created: 2026-12-12T01:41:23Z
type: task
priority: 2
owner: 
assignee: 
---
# Whip native: attach a real SSH session through HostRuntime

Use the existing Rust HostRuntime and raw SSH shell bytes with bounded in-process delivery, strict host-key verification, input/resize and reconnect. Verify against a controlled SSH host on Android before Herdr work.


## Notes

**2026-12-12T02:12:00Z**

Implemented one Makepad password SSH session through HostRuntime, explicit host-key pinning, bounded byte delivery, PTY resize, and Android full-state IME adapter. Private loopback fixture passed wrong-pin-before-auth, password auth, output, input, and resize. Galaxy S26 run, real keyboard coverage, and reconnect validation are still pending.

**2026-12-12T02:13:36Z**

Verified: 8 host tests passed, including a fresh SSH reconnect in the controlled fixture; ARM64 APK built and its debug signature, application ID, and INTERNET-only manifest were verified. Kept APK local under native/target/artifacts/whip-native-m2-ssh-arm64.apk as requested; not feature-complete. Physical S26 and IME behavior remain unverified.

**2026-12-12T02:13:36Z**

Released (whip-native-ssh): Host and APK checks complete; Galaxy S26 SSH validation and automatic recovery remain open.
