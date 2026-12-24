# Forever Companion delivery

The desktop workflow tests Linux and Windows. Pull requests run checks with read-only repository access. Every push or merge to main also builds the Linux AppImage and Windows NSIS installer and uploads per-platform Actions artifacts with SHA-256 checksums. Manual runs and release tags additionally exercise the Arch recipes. A matching version tag such as `v0.2.0` also stages a draft prerelease once both platforms pass. Alternatively, dispatch from main with **draft_beta** enabled to create a new tag for the checked commit and stage the draft. Only the release job has repository write permission. Protect main and version tags. A failed draft may leave a tag. Verify its commit and retry against that tag after reviewing any partial draft. Never move or recreate an existing tag.

The draft contains only the two Linux tarballs, AppImage, Windows installer and two verified checksum lists. Arch recipes remain in CI artifacts. Publication of versioned drafts and AUR submission are manual. Follow the [beta approval checklist](../docs/beta.md).

## Release checks

1. Run `node packaging/check.mjs` in a clean checkout with Node 24. It checks npm, Cargo and Tauri versions, tag, MIT metadata and notice inputs. Review all changes and the staged source allowlist. Verify both Arch packages include the notices. Ensure backups, private credentials and local application state stay outside distribution. Regenerate the dependency inventory with `python3 packaging/notices.py` after `npm ci` and inspect the diff. Resolve every `review upstream notice` line in `THIRD_PARTY_NOTICES.txt`. Inventory the final AppImage libraries and installer runtimes separately before publication.
2. Inspect dependencies, signatures, package contents and checksums. Windows builds use the current-user NSIS installer. Configure a protected Windows signing certificate and verify Authenticode on the final installer before claiming a signed release. Signing or changing any bytes requires fresh checksums. The unsigned workflow artifacts are for testing.
3. Test first install, multiple targets, consent, first sync, offline restart, disabled integration, upgrade, interrupted download, previous-version recovery and removal on each advertised platform. Verify the game, last compatible export, watchlist and player settings survive. Record tested OS and CPU combinations in the release notes alongside the supported Market Watch versions and format.
4. On approval, attach the tested artifacts, updater manifest and checksum lists to the corresponding [official release](https://github.com/JimmyMcBride/forever-companion/releases). Use the generated names. The release job signs the final binaries with the private GitHub Actions secret `COMPANION_UPDATER_KEY`. Keep a private backup of this Tauri key. Its public key ships in tauri.conf.json. The manifest is named update-VERSION.json. Main pushes append the numeric run and attempt as a prerelease suffix. Bump the base version after a stable release. A 404 is expected before the first public release. Checksum lists help detect corruption and do not authenticate an untrusted download.
5. Confirm that the signed update installs and restarts after consent, that a missing platform asset does not offer an upgrade and that Arch users receive package-manager guidance. Retain the previous compatible installer or image for rollback. Never overwrite a working app with a partial download.

## Linux x86-64

Build on the Ubuntu 22.04 baseline with Tauri prerequisites and both toolchains installed. See [Tauri AppImage guidance](https://v2.tauri.app/distribute/appimage/).

```sh
npm ci
export RUSTFLAGS="--remap-path-prefix=$HOME=/build/home --remap-path-prefix=$PWD=/build/forever-companion"
npm run tauri build -- --ci --bundles appimage -- --locked
bash packaging/linux.sh
```

`src-tauri/target/packages/<version>/` contains the required AppImage, a native binary archive, a source archive, SHA-256 checksums and both rendered PKGBUILDs. The script normalizes tar entry order, ownership and timestamps. Repeat runs over identical inputs should produce identical archive bytes. This does not guarantee reproducibility of the underlying compiler or AppImage output.

Use one installation method. Keep the AppImage at a stable executable location such as `~/.local/bin/forever-companion.AppImage`. Quit before replacing the image. To uninstall on Linux, disable sign-in launch in Settings, quit, then remove the image or remove the installed Arch package with pacman. Check the current user's `${XDG_CONFIG_HOME:-~/.config}/autostart/com.jimmymcbride.forevercompanion.desktop` only if the application was already removed. Remove it only if it contains `X-ForeverCompanion-Managed=true` and its Exec command belongs to the removed installation. System package scripts must leave user home directories alone.

### Arch release staging

On Arch with makepkg, Node and desktop-file-utils, verify the candidate files locally as an ordinary user. Both archives must be present in the output directory.

```sh
bash packaging/verify-aur.sh
BUILD_SOURCE=1 bash packaging/verify-aur.sh
```

The first invocation writes both `.SRCINFO` files, verifies checksums and tests the prebuilt package locally. The second builds both variants and needs the full Arch build dependencies and network access to populate npm and Cargo caches. Set `KEEP_PACKAGES=1` to retain local packages under `arch-testing/`. Staging defaults to `--nodeps` for hosts with toolchains managed outside pacman. CI uses `CHECK_DEPS=1` to enforce package dependencies in a clean Arch container. Before publishing, test dependency resolution with each recipe in a clean Arch chroot using the exact release assets. Ensure the AUR names are available, review and submit each generated PKGBUILD with its matching `.SRCINFO` only after the GitHub assets are live. The binary and source variants conflict intentionally. Both install the same executable, desktop entry, icon and package-channel marker. Each update goes through the installed package manager.

## Windows x86-64

Run `npm ci` and `npm run tauri build -- --ci --bundles nsis -- --locked` on Windows. The per-user installer uses the user's local application directory by default. Tauri handles WebView2 prerequisites. Test installation with a standard account, launch at sign-in and upgrades in paths with spaces. The [NSIS uninstall hook](https://v2.tauri.app/distribute/windows-installer/) checks the exact Companion command and skips update-mode removals. Test an unrelated startup value and a relocated installation before shipping. Remove via Installed apps. Preserve existing Companion data on rollback.

## macOS

No macOS workflow, DMG or public download is enabled. First validate native game discovery, file permissions, update and rollback behavior, sign-in registration and removal, notifications and menu-bar controls on actual hardware. Validate signing, notarization and Gatekeeper separately for each supported architecture.

## Main previews and Windows signing

Every successful main push that still matches the branch head publishes a separate prerelease with both verified desktop packages and SHA256SUMS-preview. The main tag records run number, attempt and abbreviated commit. Keep versioned releases separate. A failed build leaves earlier downloads intact.

Windows installers default to unsigned previews with an explicit warning. To enable [Microsoft Artifact Signing](https://github.com/Azure/artifact-signing-action/blob/v2.0.0/docs/OIDC.md), complete public trust identity validation and create a certificate profile. Grant the signing identity the Artifact Signing Certificate Profile Signer role only on that profile. Use GitHub OIDC with audience `api://AzureADTokenExchange` and subject `repo:JimmyMcBride/forever-companion:environment:windows-signing`. Restrict that GitHub environment to trusted main and protected version tags.

Set environment variables in GitHub Actions for `AZURE_CLIENT_ID`, `AZURE_TENANT_ID`, `AZURE_SUBSCRIPTION_ID`, `SIGNING_ENDPOINT`, `SIGNING_ACCOUNT` and `SIGNING_PROFILE`. Set the repository Actions variable `WINDOWS_SIGNING` to `enabled` last. Use a manual main build without draft creation to test. Confirm the timestamp, publisher and SHA-256 of the signed-windows artifact on a clean Windows machine. The job signs the NSIS installer only. Original build artifacts remain unsigned. Signing failures block publication. No certificate file or client secret belongs in the repository.
