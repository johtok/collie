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
# The transitive speech stack pulls xn's FP16 NEON kernels in even on the SSH screen.
# Limit the assembler workaround to that crate on the Galaxy S26 build.
if [[ " $* " == *' --crate-name xn_gemm_f16 '* && " $* " == *' --target aarch64-linux-android '* ]]; then
    exec "$@" -C target-feature=+fp16
fi
exec "$@"
