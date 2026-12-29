#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "$0")/.."

# Pinned cargo-makepad supplies `-Z allow-features=` to stable rustc.
# Its generated wrapper workspace does not inherit Makepad's .cargo config.
export RUSTC_WRAPPER="$PWD/scripts/makepad-android-rustc.sh"
export CARGO_PROFILE_DEV_DEBUG="${CARGO_PROFILE_DEV_DEBUG:-0}"
export CARGO_PROFILE_RELEASE_OPT_LEVEL="${CARGO_PROFILE_RELEASE_OPT_LEVEL:-z}"
export CARGO_PROFILE_RELEASE_LTO="${CARGO_PROFILE_RELEASE_LTO:-fat}"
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

cargo makepad android "${sdk[@]}" --abi=aarch64 \
    build -p collie-app --locked "$@"

# Slim APK: deflate fonts (cargo-makepad stores them uncompressed) and drop
# unused makepad_widgets text fonts (Collie uses CaskaydiaMonoNerdFontMono),
# then zipalign and re-sign (v1+v2+v3) with the same debug keystore.
target_dir="${CARGO_TARGET_DIR:-target}"
apk_path=$(find "$target_dir" -name "collie.apk" -printf "%T@ %p\n" 2>/dev/null | sort -rn | head -n1 | cut -d' ' -f2- || true)
sdk_root="${sdk_dir#path=}"
zipalign="$sdk_root/build-tools/33.0.1/zipalign"
apksigner_jar="$sdk_root/build-tools/33.0.1/lib/apksigner.jar"
keystore=$(find "${CARGO_HOME:-$HOME/.cargo}/git/checkouts" -path "*/cargo_makepad/debug.keystore" 2>/dev/null | head -n1 || true)

if [[ -n "$apk_path" && -f "$apk_path" && -x "$zipalign" && -f "$apksigner_jar" && -f "$keystore" ]] && command -v python3 >/dev/null 2>&1 && command -v java >/dev/null 2>&1; then
    tmp_raw="${apk_path}.raw.zip"
    tmp_aligned="${apk_path}.aligned.apk"
    python3 - "$apk_path" "$tmp_raw" <<'PY'
import sys, zipfile
src, dst = sys.argv[1], sys.argv[2]
drop_prefix = "assets/makepad/makepad_widgets/resources/"
keep_widget_fonts = {"fa-solid-900.ttf"}
with zipfile.ZipFile(src, "r") as zin, zipfile.ZipFile(dst, "w") as zout:
    for info in zin.infolist():
        name = info.filename
        if name.startswith("META-INF/"):
            continue
        if name.startswith(drop_prefix) and name.endswith(".ttf"):
            base = name[len(drop_prefix):]
            if base not in keep_widget_fonts:
                continue
        data = zin.read(name)
        new_info = zipfile.ZipInfo(name, date_time=info.date_time)
        new_info.external_attr = info.external_attr
        if name.endswith(".ttf"):
            new_info.compress_type = zipfile.ZIP_DEFLATED
            zout.writestr(new_info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
        else:
            new_info.compress_type = info.compress_type
            zout.writestr(new_info, data)
PY
    "$zipalign" -f 4 "$tmp_raw" "$tmp_aligned"
    java -jar "$apksigner_jar" sign \
        --ks "$keystore" \
        --ks-key-alias androiddebugkey \
        --ks-pass pass:android \
        --key-pass pass:android \
        --v1-signing-enabled true \
        --v2-signing-enabled true \
        --v3-signing-enabled true \
        --out "$apk_path" \
        "$tmp_aligned"
    rm -f "$tmp_raw" "$tmp_aligned" "${apk_path}.idsig"
    java -jar "$apksigner_jar" verify "$apk_path"
    ls -lh "$apk_path"
fi
