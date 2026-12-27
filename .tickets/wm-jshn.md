---
id: wm-jshn
status: open
deps: []
links: []
created: 2026-12-12T02:12:00Z
type: task
priority: 2
owner: 
assignee: 
---
# Whip native: multitab shell, protected credentials, and SFTP

Add per-session lifecycle and scoped subscribers, key authentication, Android Keystore-backed protected storage, file management and previews, notifications, and parity checks. Keep Termux as an ergonomics reference only.


## Notes

**2026-12-15T18:17:01Z**

Collie phase 1: independent runtime pins and shell callbacks, direct password SSH and one SSH jump in UI (multiple hops in core). Concurrent direct/jump loopback SSH, pin-before-auth and continued input after peer close pass. 10 host tests: /home/johtok/.local/state/collie-resume.J2BolP/host-verified.log. Internal signed ARM64 prototype: native/target/artifacts/collie-phase1-arm64.apk; metadata/signature: /home/johtok/.local/state/collie-resume.J2BolP/apk-verify.log. No device run.

**2026-12-15T18:17:01Z**

Released (pi-collie-resume): Phase 1 verified; saved PCs, multi-session UI, Keystore/key auth and SFTP remain.

**2026-12-15T19:00:40Z**

Added ephemeral on-device Ed25519 login identity and public-key-only clipboard export. Key-only SSH fixture verifies unauthorized key rejection, pin-before-offer, and interactive PTY; 11 host tests passed (/home/johtok/.local/state/collie-key.SOEuUk/host-verified.log). Matching-signature ARM64 update at native/target/artifacts/collie-ssh-key-arm64.apk, served on Wi-Fi. Physical port 22 test awaits the operator's generated public key; no changes made to sshd/UFW.

**2026-12-15T19:00:40Z**

Released (pi-collie-key-auth): Ephemeral key auth verified in fixture; device authorization, persistent storage, import and remaining milestones pending.

**2026-12-15T20:03:50Z**

Collie v1 JSON import/export via clipboard, browser local JSON file bridge and known-good Wi-Fi profile for port 22. Excludes credentials and exports last SSH result plus public identity; imported diagnostics are ignored. 13 host tests passed (/home/johtok/.local/state/collie-json.mPQDdp/host.log), APK signed/served/checksum verified (/home/johtok/.local/state/collie-json.mPQDdp/apk-verify.log, /home/johtok/.local/state/collie-json.mPQDdp/http-verified.log). Device JSON and SSH still await test; update requires newly generated login key.

**2026-12-15T20:03:50Z**

Released (pi-collie-json): JSON prototype served; waiting for S26 test public key and diagnostics. Persistent keys/profiles and remaining milestones pending.
