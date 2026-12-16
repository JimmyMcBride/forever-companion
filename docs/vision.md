# Forever Companion product vision

[Project overview](../README.md) · [Approved specifications](specs/README.md)

## The promise

A player downloads one lightweight app, confirms their WoW Forever folder and gets richer market information. They can sync once and quit, leave the app running quietly, or choose automatic startup. No terminal, manual dependency installation, separate account or Battle.net credentials. Both addons remain useful when the app is absent.

## First session

1. Discover **Forever Companion** in the addon listing, Market Watch welcome panel or **Settings → Companion**. Show the benefits and current US Normal Alliance external feed coverage before download. Offer a copyable official download address when published.
2. Install the appropriate desktop package. Target Windows and Linux for launch. Plan macOS after installation, login behavior and sync are tested on Mac hardware.
3. Detect WoW Forever installations. Ask the player to confirm the target. Offer manual browsing for custom paths and Wine installations. Show a clear fix when Market Watch is missing.
4. Choose **Sync now** or enable background updates. Show last successful synchronization, market, source snapshot age, next eligible check and a meaningful error if needed.
5. Start WoW or use `/reload` to load the exported files. The game reports the data it actually loaded. The desktop app reports its own running state. An older snapshot cannot replace a newer valid local quote just because the player reloaded.

## Daily use

| Player choice | Expected behavior |
|---|---|
| Manual | Sync once, inspect the result and exit without leaving a worker. |
| Background | Keep one worker running until quit. Closing the window can minimize to the system tray or menu bar. |
| Start at sign-in | Opt in to background startup after login. Disabled by default. Turning it off must be easy. |

The desktop window should make sync health obvious and offer **Sync now**, **Open dashboard**, settings and quit. Tray controls should expose status, open, sync, pause, resume and quit. Offer Sync once and Keep updated during setup. In background mode, close to the tray where available and explain this once. Startup at sign-in and desktop alerts are opt-in. Quit stops the worker.

## Trust and data

- Honor the provider's hourly limit across manual clicks, restarts and sleep. Keep the last good export if a request fails. Show age and errors honestly.
- Use local files for exchange. Never launch the companion from Lua, automate gameplay, read game memory or force a reload.
- Keep local observations, transaction history, watchlists and settings intact during setup, upgrades and removal. Avoid duplicate polling with an existing watcher. Obtain consent before taking over startup or replacing an existing setup.
- The initial app serves Market Watch. Grind and other addons can benefit through the in-game pricing API. No direct desktop dependency for an addon.

## Longer-term possibilities

Farming analytics, exported farm reports, profession and crafting data, shared configuration backups and additional notifications are future ideas. Each needs its own review before expanding the first release.

## Decision record

December 15, 2026 — Approved the Forever Companion name, independent desktop project, shared ecosystem direction, Market Watch first release focus and a dedicated ten-topic review. All [ten specifications](specs/README.md) and the [architecture decision](architecture.md) were approved the same day. Implementation, testing and release remain separate milestones.
