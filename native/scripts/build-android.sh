#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")/.."

# Pinned cargo-makepad supplies `-Z allow-features=` to stable rustc.
# Its generated wrapper workspace does not inherit Makepad's .cargo config.
export RUSTC_WRAPPER="$PWD/scripts/makepad-android-rustc.sh"
export CARGO_PROFILE_DEV_DEBUG="${CARGO_PROFILE_DEV_DEBUG:-0}"
export CARGO_PROFILE_RELEASE_OPT_LEVEL="${CARGO_PROFILE_RELEASE_OPT_LEVEL:-z}"
export CARGO_PROFILE_RELEASE_LTO="${CARGO_PROFILE_RELEASE_LTO:-thin}"
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS="${CARGO_PROFILE_RELEASE_CODEGEN_UNITS:-1}"
export CARGO_PROFILE_RELEASE_STRIP="${CARGO_PROFILE_RELEASE_STRIP:-symbols}"
export CARGO_PROFILE_RELEASE_PANIC="${CARGO_PROFILE_RELEASE_PANIC:-abort}"
export MAKEPAD_REAL_CMAKE="${CMAKE:-cmake}"
export CMAKE="$PWD/scripts/makepad-android-cmake.sh"

sdk=()
if [[ -n ${MAKEPAD_ANDROID_SDK:-} ]]; then
    sdk+=("--sdk-path=$MAKEPAD_ANDROID_SDK")
fi

sdk_info=$(cargo makepad android "${sdk[@]}" --abi=aarch64 toolchain-path)
[[ $sdk_info == path=* ]] || { printf '%s\n' "$sdk_info" >&2; exit 1; }
sdk_dir=${sdk_info%%$'\n'*}
export ANDROID_NDK_HOME="${sdk_dir#path=}/ndk/28.2.13676358"
if [[ ! -f $ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake ]]; then
    printf '%s\n' 'Full Android NDK required. Run cargo makepad android --abi=aarch64 install-toolchain --full-ndk.' >&2
    exit 1
fi

exec cargo makepad android "${sdk[@]}" --abi=aarch64 \
    build -p collie-app --locked "$@"
