# Forever Companion

**0.2.0 beta candidate · Awaiting release verification**

[Installation, help and recovery](docs/support.md) · [Beta checklist and listing](docs/beta.md) · [MIT license](LICENSE) · [Credits](CREDITS.md) · [Third-party notices](THIRD_PARTY_NOTICES.txt)

[Delivery and migration](docs/delivery.md) · [Build packages and verify releases](packaging/README.md)

Forever Companion brings optional desktop features to the Forever addon family. Its first job is to keep Forever Market Watch supplied with hourly market data, extended history, a desktop dashboard and optional alerts. Players can install and use Market Watch or Forever Grind independently.

[Product vision and first-run experience](docs/vision.md) · [Architecture decision](docs/architecture.md) · [Ten approved specifications](docs/specs/README.md)

## Development builds

Every push to main starts a [GitHub Actions build](https://github.com/JimmyMcBride/forever-companion/actions/workflows/desktop.yml?query=branch%3Amain). Sign in to GitHub, choose a successful run and download the artifact for your OS. Extract the ZIP and verify the SHA-256 checksum before using the AppImage or Windows setup file. Treat unsigned installers as test builds. Back up your settings and exports before testing. For reviewed releases, see [GitHub Releases](https://github.com/JimmyMcBride/forever-companion/releases).

## Try the app

1. Launch Forever Companion. Choose a detected World of Warcraft installation or browse to the folder containing `_forever_`. Wine and Proton users can browse inside their prefix.
2. Check the path and Market Watch version. **Confirm installation** saves one target. Setup leaves WoW files untouched. This build accepts the Forever edition with Market Watch 0.6.x.
3. Choose **Sync once** for manual use or **Keep updated** for background checks. **Sync now** checks for hourly US Normal Alliance data. An existing Python watcher keeps its job. When the watcher is present, Companion checks local files instead of starting another download. Without a watcher, manual downloads respect the hourly limit. A fresh matching export can be reused.
4. Start WoW or click **Reload UI** in the Market Watch footer and confirm after an export. Enable **Settings → Alerts → Reload reminders** for a desktop notification when newer prices arrive. Use `/fmw companion` in game to see the snapshot WoW loaded. **Open dashboard** shows your saved watch groups, prices and charts inside Companion. Use **Refresh dashboard** after saving watchlist edits in WoW.
5. **Settings** lets you change the target, recheck an installation, or turn off the integration. Start at sign-in and desktop alerts are optional and off by default. **Quit** stops Companion, including background checks.

Last success records a Companion download or cache restoration. Data age uses the original market observation time. An existing watcher can supply a fresh snapshot before Companion records its first success. Next check means the earliest eligible download. If an installation moved, confirm its new location. Repair an incomplete addon or restore write permissions before retrying.

## Development

Use Node 24, npm, Rust 1.92 or compatible, and the native Tauri build prerequisites for your OS. Keep both lockfiles. Linux development requires GTK 3 and WebKitGTK 4.1. The app itself has no Python dependency.

```sh
npm ci
npm run tauri dev
```

For a local executable with embedded frontend assets, run `npm run tauri build -- --debug --no-bundle`. The Linux binary is `src-tauri/target/debug/forever-companion`. Running `npm run dev` alone provides only the frontend.

```sh
npm run build
npx playwright install chromium
npm test
cd src-tauri
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

Browser tests use a simulated Tauri command bridge. Set `CHROMIUM_PATH` for an existing browser executable. The optional `cargo test discovery -- --include-ignored` also checks for a real compatible installation without making changes.

[Implementation and verification notes](docs/foundation.md)

## Project boundaries

- One shared desktop codebase with its own planned public GitHub repository, downloads, versioning and release cycle. Coordinate the beta with Forever Market Watch and Forever Grind.
- The desktop app handles installation discovery, external downloads and background work. Market Watch handles live AH scans, passive observations, local prices and the in-game UI. Grind chooses a pricing provider and owns farm reports.
- The existing Market Watch Python utility is the working reference for sync behavior. It continues to serve existing installations while the replacement is tested. The approved app uses Tauri 2, Svelte 5, TypeScript, Tailwind CSS, Rust and SQLite. GitHub Actions builds packages for GitHub Releases.
- FC01–FC10 record the agreed scope and acceptance checks. Changes to the product vision require explicit review.
