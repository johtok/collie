#!/usr/bin/env bash
set -euo pipefail

# Enable only the empty allow-features flag Makepad injects. That flag
# still prevents opting into unstable Rust language/library features.
for arg in "$@"; do
    if [[ $arg == allow-features= || $arg == -Zallow-features= ]]; then
        export RUSTC_BOOTSTRAP=1
        break
    fi
done
exec "$@"
