# Forever Companion approved specifications

[Product vision](../vision.md) · [Project overview](../../README.md)

**FC01–FC10 approved December 15, 2026.** The [architecture decision](../architecture.md) records the stack, data flow and migration boundaries. See [Phase 3 verification](../foundation.md) for FC01–FC03 and [Phase 4 delivery](../delivery.md) for FC04–FC10 and remaining checks.

| Brief | Outcome |
|---|---|
| [FC01 · Architecture and shared addon support](FC01.md) | Keep the desktop app optional and give it an independent release cycle. |
| [FC02 · Cross-platform desktop interface](FC02.md) | Let players finish setup and see sync health without a terminal. |
| [FC03 · Automatic WoW installation detection](FC03.md) | Find and confirm the intended Forever installation before writing data. |
| [FC04 · Market data synchronization](FC04.md) | Download and export valid market data while preserving the last good snapshot. |
| [FC05 · Background operation and automatic startup](FC05.md) | Give players manual, background and opt-in start-at-sign-in modes. |
| [FC06 · System tray and menu bar](FC06.md) | Make status and controls available with the main window closed. |
| [FC07 · Desktop notifications and price alerts](FC07.md) | Send useful price alerts without repeated interruptions. |
| [FC08 · Companion dashboard](FC08.md) | Let players inspect prices and watchlists outside WoW. |
| [FC09 · Windows, Linux and macOS packaging](FC09.md) | Offer downloads that work without a separate Python installation. |
| [FC10 · Application updates and version compatibility](FC10.md) | Allow the companion and addons to update independently. |

## Approved decisions

- **[FC01](FC01.md)** Use Tauri 2, Svelte 5, TypeScript, Tailwind CSS, Rust and SQLite. Keep the desktop interface separate from Market Watch data handling. See the [architecture decision](../architecture.md) for migration and delivery.
- **[FC02](FC02.md)** Show the active market, last successful sync, data age, next check and Sync Now on the main screen. Put diagnostics in settings.
- **[FC03](FC03.md)** Confirm one active Forever folder and allow switching it in settings. Never guess between multiple installations.
- **[FC04](FC04.md)** Restore a valid cached export during cooldown and show the next allowed download time. Keep the prior valid file on failure.
- **[FC05](FC05.md)** Offer Sync once or Keep updated at setup. Start at sign-in requires opt-in. Avoid duplicate workers and preserve existing Linux setups.
- **[FC06](FC06.md)** In background mode, close to tray or menu bar with a one-time explanation. Without tray support, offer minimize or quit. Quit always stops the worker.
- **[FC07](FC07.md)** Start with opt-in watchlist threshold crossings and suppress repeat alerts. Keep existing webhook migration a separate decision.
- **[FC08](FC08.md)** Open the offline dashboard inside Companion from the main window or tray. Show history gaps and snapshot age.
- **[FC09](FC09.md)** Target a Windows installer, a GitHub Releases AppImage and Arch User Repository packages for beta. Offer a Mac build after native testing. Publish only verified OS and architecture combinations.
- **[FC10](FC10.md)** Offer a manual update check. Direct AUR users to their package manager and AppImage and Windows users to official releases. Preserve settings and the last compatible export. Defer automatic installation.
