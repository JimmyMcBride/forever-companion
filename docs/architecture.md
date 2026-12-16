# Forever Companion architecture decision

**Accepted December 15, 2026 · FC01–FC10**  
[Product vision](vision.md) · [Approved specifications](specs/README.md)

## Decision

Build a single desktop product for the Forever addon family. Start with Market Watch. Keep the app optional, with its own repository, downloads and versioning. The desktop UI and platform integrations should be reusable when another addon gains a desktop feature.

| Component | Approved choice | Responsibility |
|---|---|---|
| Desktop app | Tauri 2 | Host the interface and integrate windows, startup, tray or menu bar, and notifications with the OS. |
| Interface | Svelte 5, TypeScript and Tailwind CSS | Guide setup, display sync health, show errors and expose controls. |
| Backend | Rust | Coordinate installation detection, scheduling, provider requests, validation, storage and exports. |
| Local data | SQLite | Preserve desktop history and sync state across restarts. Keep the game's SavedVariables under addon control. |
| Delivery | GitHub Actions and GitHub Releases | Check builds, create versioned platform packages and publish approved releases. |

A shared Svelte interface suits the existing frontend workflow. Tauri and Rust keep the desktop integrations and background work together. The main implementation risk is preserving trusted sync behavior across platforms while moving beyond the Linux-first utility.

## How data reaches a player

1. The player confirms a Forever installation. The app verifies the selected Market Watch target before writing files.
2. The desktop worker respects the hourly provider limit across retries, restarts and manual requests. It validates the market, format and source timestamp, retains the last good data and publishes complete files atomically.
3. Market Watch loads the files on login or UI reload. The app displays download status. The addon displays the observation time of the data it actually loaded. Neither side assumes the other is running.
4. Market Watch combines compatible observations with in-game scans and searches using MW03–MW05. A recent download cannot make an old observation newer. Local observations remain independent of the external US Normal Alliance feed.
5. The MW09 in-game API supplies consumers such as Grind. A change can refresh an unfinished farm under FG02. Closed reports retain their original valuations.

## Migration and acceptance

- Keep the existing Python watcher operational during development. Use its tested behavior and exports as the compatibility baseline. Evaluate reuse versus porting individual routines during implementation. The target backend is Rust and users must never need to install Python manually.
- Verify parity on known inputs, stale data, failed downloads, elapsed cooldowns and watched-item history. Preserve existing files and settings. Detect existing workers before enabling background polling and ask before replacing startup configuration.
- The app and tray open the same Svelte dashboard inside Companion. Rust returns structured market, history and saved watchlist data from the confirmed installation. Reload reminders use a per-installation timestamp in SQLite. Test independent addon and desktop upgrades, incompatible exports, removal and recovery before release. Do not force a reload or require the app to play.
- Target a Windows installer, Linux AppImage and AUR source and binary packages first. Validate macOS packaging, installation, startup and sync on Mac hardware before offering a Mac download. Publish verified platform and CPU combinations only.
- Announce compatible updates and link to official downloads. Automatic installation, webhook migration and additional addon integrations require separate decisions.

Approval sets the technical direction. Packaging, performance and compatibility still need verification with actual builds.
