#!/usr/bin/env bash
# Verify generated templates against local archives as an unprivileged Arch user.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(node -p 'require("./package.json").version')
out=$(realpath "${1:-src-tauri/target/packages/$version}")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
(cd "$out" && sha256sum -c SHA256SUMS)
desktop-file-validate packaging/forever-companion.desktop
export SRCDEST="$out" PKGDEST="$work" BUILDDIR="$work" CARCH=x86_64
for name in forever-companion-bin forever-companion; do
    mkdir -p "$work/$name"
    cp "$out/aur/$name/PKGBUILD" "$work/$name/"
    (
        cd "$work/$name"
        metadata="$out/aur/$name/.SRCINFO"
        makepkg --printsrcinfo > "$metadata"
        for dependency in glib2 gtk3 webkit2gtk-4.1 libayatana-appindicator; do
            grep -Fxq $'\tdepends = '"$dependency" "$metadata"
        done
        if [[ "$name" == *-bin ]]; then
            grep -Fxq $'\tconflicts = forever-companion' "$metadata"
            grep -Fxq $'\tprovides = forever-companion='"$version" "$metadata"
        else
            grep -Fxq $'\tconflicts = forever-companion-bin' "$metadata"
        fi
        makepkg --verifysource --nodeps
        if [[ "$name" == *-bin || "${BUILD_SOURCE:-0}" == 1 ]]; then
            opts=(--noconfirm)
            if [[ "${CHECK_DEPS:-0}" != 1 ]]; then opts+=(--nodeps); fi
            makepkg "${opts[@]}"
            packages=("$work/$name-$version-1-x86_64.pkg.tar."*)
            file=${packages[0]}
            mkdir "$work/$name/root"
            bsdtar -xf "$file" -C "$work/$name/root"
            cd "$work/$name/root"
            test -x usr/bin/forever-companion
            test -f usr/share/forever-companion/aur
            for notice in LICENSE CREDITS.md THIRD_PARTY_NOTICES.txt; do
                test -s "usr/share/licenses/$name/$notice"
            done
            test -s usr/share/icons/hicolor/512x512/apps/forever-companion.png
            desktop-file-validate usr/share/applications/forever-companion.desktop
            if [[ "${KEEP_PACKAGES:-0}" == 1 ]]; then
                install -Dm644 "$file" "$out/arch-testing/${file##*/}"
            fi
        fi
    )
done
