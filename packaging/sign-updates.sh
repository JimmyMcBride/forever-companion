#!/usr/bin/env bash
# Run after all platform-specific signing, against the exact public files.
set -euo pipefail
version=$VERSION
tag="v$version"
if [[ "$GITHUB_EVENT_NAME" == push && "$GITHUB_REF" == refs/heads/main ]]; then
    version="$VERSION-$GITHUB_RUN_NUMBER.$GITHUB_RUN_ATTEMPT"
    tag="main-$GITHUB_RUN_NUMBER-$GITHUB_RUN_ATTEMPT-${GITHUB_SHA:0:8}"
fi
url="https://github.com/$GITHUB_REPOSITORY/releases/download/$tag"
cli=$(realpath "$(dirname "$0")/../node_modules/.bin/tauri")
cd candidates
image="forever-companion-$VERSION-x86_64.AppImage"
setup="forever-companion-$VERSION-x86_64-setup.exe"
for file in "$image" "$setup"; do
    "$cli" signer sign --app-version "$version" "$file" >/dev/null
    test -s "$file.sig"
done
jq -n --arg version "$version" --arg linux "$url/$image" --arg windows "$url/$setup" \
    --arg lsig "$(cat "$image.sig")" --arg wsig "$(cat "$setup.sig")" \
    '{version:$version,platforms:{"linux-x86_64":{url:$linux,signature:$lsig},"windows-x86_64":{url:$windows,signature:$wsig}}}' \
    >"update-$version.json"
