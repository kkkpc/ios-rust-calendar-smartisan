#!/usr/bin/env bash
set -euo pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
target=aarch64-linux-android
api=27

case "$(uname -s)" in
    Darwin) host_tags=(darwin-arm64 darwin-x86_64) ;;
    Linux) host_tags=(linux-x86_64 linux-aarch64) ;;
    *) printf '当前主机系统没有受支持的 Android NDK 工具链。\n' >&2; exit 1 ;;
esac

find_toolchain() {
    local ndk=$1 tag bin
    [[ -n "$ndk" ]] || return 1
    for tag in "${host_tags[@]}"; do
        bin="$ndk/toolchains/llvm/prebuilt/$tag/bin"
        if [[ -x "$bin/$target$api-clang" && -x "$bin/llvm-ar" && -x "$bin/llvm-ranlib" ]]; then
            toolchain=$(cd -- "$bin" && pwd -P)
            return 0
        fi
    done
    return 1
}

shopt -s nullglob
candidates=("${ANDROID_NDK_HOME:-}")
if [[ -n "${ANDROID_HOME:-}" ]]; then
    candidates+=("$ANDROID_HOME"/ndk/*)
fi
candidates+=("$HOME"/Library/Android/sdk/ndk/*)
if ndk_build=$(command -v ndk-build); then
    ndk_bin=$(dirname -- "$ndk_build")
    candidates+=("$ndk_bin" "$ndk_bin/../share/android-ndk")
fi

toolchain=
for ndk in "${candidates[@]}"; do
    if find_toolchain "$ndk"; then
        break
    fi
done
if [[ -z "$toolchain" ]]; then
    printf 'NDK 未找到。请在 Android Studio 的 SDK Manager 中安装 NDK (Side by side)，并将 ANDROID_NDK_HOME 指向该版本的 NDK 目录。\n' >&2
    exit 1
fi

export CC_aarch64_linux_android="$toolchain/$target$api-clang"
export AR_aarch64_linux_android="$toolchain/llvm-ar"
export RANLIB_aarch64_linux_android="$toolchain/llvm-ranlib"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
export CARGO_TARGET_DIR="$root/target"

cargo_bin=${CARGO:-cargo}
if ! command -v "$cargo_bin" >/dev/null && [[ -x "$HOME/.cargo/bin/cargo" ]]; then
    cargo_bin="$HOME/.cargo/bin/cargo"
fi

printf 'Android NDK 工具链 %s\n' "$toolchain"
cd -- "$root"
"$cargo_bin" build --release --target "$target" -p sml-jni

lib="$CARGO_TARGET_DIR/$target/release/libsml_jni.so"
destination="$root/sml-android/jniLibs/arm64-v8a"
description=$(LC_ALL=C file -b "$lib")
case "$description" in
    *ELF*shared\ object*ARM\ aarch64*|*ELF*ARM\ aarch64*shared\ object*)
        mkdir -p -- "$destination"
        cp -- "$lib" "$destination/libsml_jni.so"
        printf '已验证并复制 Android arm64-v8a 共享库 %s\n%s\n' \
            "$destination/libsml_jni.so" "$description"
        ;;
    *)
        printf '产物不是 AArch64 ELF shared object。file 输出为 %s\n' "$description" >&2
        exit 1
        ;;
esac
