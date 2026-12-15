#!/usr/bin/env bash
set -euo pipefail

# Makepad forwards the SDK directory name (android-33-ext4) as the NDK API
# level. Opus forwards it to clang, which only accepts a numeric API level.
args=()
for arg in "$@"; do
    case $arg in
        -DANDROID_PLATFORM=android-33-ext4) args+=(-DANDROID_PLATFORM=android-26) ;;
        *) args+=("$arg") ;;
    esac
done
exec "${MAKEPAD_REAL_CMAKE:-cmake}" "${args[@]}"
