#!/usr/bin/env bash
# Each parallel job owns its temporary directory and publishes one standalone
# executable for ordinary users. Documentation and development fixtures are
# deliberately excluded from the Release assets.
set -euo pipefail
cd "$(dirname "$0")/.."

platform="${1:?expected linux or windows}"
target="${CARGO_TARGET_DIR:-target}"
label=$(sed -n 's/^pub const BUILD_LABEL: &str = "\(v[0-9][0-9]*\)";$/\1/p' src/main.rs)
[[ "$label" =~ ^v[0-9]+$ ]] || { echo "Invalid BUILD_LABEL" >&2; exit 1; }
out="$PWD/dist/ci"
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
mkdir -p "$out" "$stage"

case "$platform" in
    linux)
        name="Typora-Rune-$label-Linux-x64"
        binary="$stage/$name"
        install -m 755 "$target/release/typora-rune" "$binary"
        version=$("$binary" --version)
        echo "Built version: $version"
        test "$version" = "Typora Rune $label"
        "$binary" --export-html "$PWD/fixtures/welcome.md" "$stage/smoke.html"
        test -s "$stage/smoke.html"
        rm -f "$stage/smoke.html"
        install -m 755 "$binary" "$out/$name"
        ;;
    windows)
        name="Typora-Rune-$label-Windows-x64.exe"
        pe="$stage/$name"
        install -m 755 "$target/x86_64-pc-windows-gnu/release/typora-rune.exe" "$pe"
        x86_64-w64-mingw32-strip "$pe"
        x86_64-w64-mingw32-objdump -p "$pe" > "$stage/pe.txt"
        grep -F 'file format pei-x86-64' "$stage/pe.txt"
        grep -E 'Subsystem.*Windows GUI' "$stage/pe.txt"
        if grep -Ei 'DLL Name: (libgcc|libstdc\+\+|libwinpthread)' "$stage/pe.txt"; then
            echo 'Windows build requires an unbundled MinGW runtime' >&2
            exit 1
        fi
        install -m 755 "$pe" "$out/$name"
        ;;
    *)
        echo "Unknown target: $platform" >&2
        exit 2
        ;;
esac
test -s "$out/$name"
