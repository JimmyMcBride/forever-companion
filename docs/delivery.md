# Phase 4 delivery · Forever Companion 0.2.0

[Specifications](specs/README.md) · [Packaging and release checks](../packaging/README.md) · [Foundation](foundation.md)

## Operation

- **FC04** Confirm one Forever installation with Market Watch 0.6.x. The US Normal Alliance snapshot uses format 1. Companion reserves the hourly request before downloading, validates the response and caches it locally before replacing MarketData.lua atomically. A fresh cache can restore a missing export during cooldown. The original observation time determines freshness. Use /reload or start WoW to consume a new export.
- **FC05–06** Sync once is the default manual mode. Keep updated enables background polling. Start at sign-in is a separate opt-in. Pause stops new work. Quit stops Companion. Closing in background mode hides to the tray or minimizes when no tray is detected. Launching another copy should bring back the existing window.
- **FC07** Save watchlist changes with /reload or logout. Choose desktop alerts and per-item thresholds in Settings. The first fresh observation establishes a baseline. Crossings have a one-hour cooldown per direction. Stale data over two hours old and quiet hours on the local clock suppress notifications. Reload reminders are separately opt-in under Settings → Alerts. They use the saved snapshot time, honor quiet hours, and skip repeated or stale snapshots. In WoW, choose Reload UI in the watchlist footer or Companion settings and confirm after combat and auction scans finish. In-game alerts operate separately. Existing webhooks stay with the Python utility.
- **FC08** Open dashboard displays local prices and watchlists in Companion. New snapshots refresh the view. Refresh dashboard reads the latest saved files without contacting the provider. It supports watch groups, search, all market items and charts through 90 days where available. A gap means a quote was unavailable. Estimated sales of zero and missing estimates are distinct. Background history requests are staggered across watched items. Conflicting saved lists across accounts require resolution before using watch-specific features.
- **FC09–10** Use one installation channel. Planned downloads include Windows NSIS and Linux x86-64 AppImage. Arch users can choose forever-companion-bin or build forever-companion from source. Use the package manager for Arch updates. From 0.4.0 onward, Windows and AppImage builds prompt for signed app updates and support opt-in automatic installation. Before replacing an AppImage, quit and keep the previous copy for rollback. Use a stable path or disable and re-enable startup after moving the file. Flatpak and Debian packaging are deferred. Mac distribution awaits hardware testing.

## Existing Linux installations

Leave the Python watcher running during evaluation. When detected it owns downloads and history. Companion can display its files. Pause and Quit only control Companion. For a deliberate migration, save the existing settings and files, stop the old watcher and disable its launch entry in the user service or desktop configuration that starts it. Enable Keep updated and verify data age and the next export before opting into sign-in startup. To return, disable Companion startup, quit and restore the previous launcher. Companion does not rewrite other launchers. Previously computed farm details can carry forward as partial data. Companion does not recompute the Python utility’s farm analysis.

## Verification and release gates

Run the [development checks](../README.md) and [package checks](../packaging/README.md). Use isolated app data and a disposable WoW tree for export tests. Compare a saved fixture with the addon's Lua importer. Test a second launch, paused restart, missing tray, denied notifications, offline cache restoration, incompatible versions and rollback.

Local builds are candidates. Before publishing, validate actual provider downloads, history, notification delivery, login startup and upgrades on target desktops. Verify the final public GitHub address and assets. Run MW10 on Windows from in-game help through installation, first sync and /reload. Confirm signing and licensing before distribution.
