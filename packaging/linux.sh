#!/usr/bin/env bash
# Build deterministic tarballs from an already-built Tauri x86-64 release.
set -euo pipefail
export LC_ALL=C
cd "$(dirname "$0")/.."
version=$(node -p 'require("./package.json").version')
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
[[ "$version" == "$(node -p 'require("./src-tauri/tauri.conf.json").version')" ]]
[[ "$version" == "$(sed -nE 's/^version[[:space:]]*=[[:space:]]*"([^"]+)".*/\1/p' src-tauri/Cargo.toml | head -1)" ]]
name="forever-companion-$version"
out=$(realpath -m "${1:-src-tauri/target/packages/$version}")
binary=src-tauri/target/release/forever-companion
file -b "$binary" | grep -q 'ELF 64-bit.*x86-64'
if grep -aFq "$HOME/" "$binary"; then
    echo "Build contains the local home path. Rebuild with --remap-path-prefix as documented." >&2
    exit 1
fi
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/$name" "$out"
archive() {
    tar --directory="$stage" --sort=name --owner=0 --group=0 --numeric-owner \
        --mode='u+rwX,go+rX,go-w' --mtime='@0' -cf - "$name" | gzip -n -9 > "$out/$name-$1.tar.gz"
}
install -m755 "$binary" "$stage/$name/"
install -m644 LICENSE CREDITS.md THIRD_PARTY_NOTICES.txt packaging/forever-companion.desktop src-tauri/icons/icon.png "$stage/$name/"
archive x86_64

# Only source inputs belong in the second archive. No local state, targets, or caches.
mv "$stage/$name" "$stage/bin"
mkdir "$stage/$name"
node packaging/check.mjs "$stage/$name"
archive source

for pkg in forever-companion forever-companion-bin; do
    suffix=source
    if [[ "$pkg" == *-bin ]]; then suffix=x86_64; fi
    hash=$(sha256sum "$out/$name-$suffix.tar.gz" | cut -d' ' -f1)
    mkdir -p "$out/aur/$pkg"
    sed -e "s/@VERSION@/$version/g" -e "s/@SHA256@/$hash/g" \
        "packaging/aur/$pkg/PKGBUILD.in" > "$out/aur/$pkg/PKGBUILD"
done

# AppImage must come from the same invocation of the Tauri release builder.
shopt -s nullglob
images=(src-tauri/target/release/bundle/appimage/*_"$version"_amd64.AppImage)
if (( ${#images[@]} != 1 )); then echo "Expected one $version AppImage" >&2; exit 1; fi
install -m755 "${images[0]}" "$out/$name-x86_64.AppImage"
(cd "$out" && sha256sum "$name-source.tar.gz" "$name-x86_64.tar.gz" "$name-x86_64.AppImage" > SHA256SUMS)
echo "Candidate artifacts in $out"
