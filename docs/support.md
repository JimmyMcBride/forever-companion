# Install and recover Forever Companion

Companion is optional. Forever Market Watch can scan and record prices in game without a desktop app. Forever Grind can use another provider or vendor values. This build connects to **one WoW Forever installation with Market Watch 0.6.x**, interface 16001. Hourly imports cover **US Normal Alliance** only. The desktop app needs no game login.

## Main previews

Choose a published [main build](https://github.com/JimmyMcBride/forever-companion/releases) by build number and commit. Use the SHA256SUMS-preview file from the same build. Check both downloads together on Linux with `sha256sum -c SHA256SUMS-preview --ignore-missing` or compare the hash of your individual file. Windows setup files are unsigned unless the release explicitly confirms signing. Windows may display an unknown publisher warning. Wait for a signed release if unsure. Keep your previous build and a matching backup. Main previews are experimental. Starting with 0.4.0 they accept signed previews and stable releases.

## Install a beta

Use only a published [official release](https://github.com/JimmyMcBride/forever-companion/releases) that lists your system. If none exists, wait for the beta. Windows and Linux x86-64 are the initial targets. macOS has no package. Use one installation method.

1. Install the Forever Market Watch addon under `_forever_/Interface/AddOns`. Check that the addon loads in game. Exit WoW.
2. Download the matching package and checksum list. On Windows run `Get-FileHash -Algorithm SHA256 .\forever-companion-0.4.0-x86_64-setup.exe` in PowerShell and compare with `SHA256SUMS-Windows`. On Linux run `sha256sum forever-companion-0.4.0-x86_64.AppImage` and compare with `SHA256SUMS`. Stop on any mismatch. Checksums detect corruption. Verify the download source and Windows signature separately.
3. On Windows run the per-user installer. On Linux move the AppImage to a stable folder, grant execute permission in file properties and open it. Arch package users should use their existing package manager.
4. Confirm the installation path. Start with **Sync once**, then **Sync now**. Check **Data age** and the item count. Start WoW or use `/reload` after combat and pending scans finish. Open `/fmw companion` and compare the market and time.
5. To check hourly, enable **Keep updated**. Startup at sign-in, alerts and reminders are separate choices. **Quit** exits even when closing the window would leave it running.

## Troubleshooting and FAQ

- **No game found?** Browse to the directory containing `_forever_`, including inside Wine or Proton prefixes. Repair an incomplete addon, check write permissions, then choose **Check again** in Settings. Confirm the intended target after a move.
- **Old prices after a successful sync?** A restored cache retains its observation time. Check **Next check** before retrying. Confirm the selected target, resume paused checks and reload WoW. An existing Python watcher controls downloads while detected. [Migration steps](delivery.md#existing-linux-installations) cover switching back and forth.
- **Missing watchlists or alerts?** Save changes with logout or reload, then refresh the dashboard. Resolve conflicting account lists. Check OS notification permission and quiet hours. The first observation sets a baseline. Stale data and repeated threshold crossings can suppress alerts.
- **No matching update?** Use **Settings → Updates → Check for updates**. Stable builds follow stable releases. Windows and AppImage installations can enable **Automatic app updates** to install and restart without asking. This is independent of market sync. Never bypass a failed verification or install a second channel to work around it.

## Upgrade, remove or revert

Before changing versions, disable **Start at sign-in**, quit Companion and exit WoW. Retain the old installer or executable, generated files (`MarketData.lua`, `PriceHistoryData.lua` and `MarketHistoryData.lua` inside the addon), and a private backup of the entire Companion data folder, including SQLite sidecar files. On Windows look under `%LOCALAPPDATA%\com.jimmymcbride.forevercompanion`. Linux uses `$XDG_DATA_HOME/com.jimmymcbride.forevercompanion`, normally under `~/.local/share`. Back up WoW settings separately before changing addons.

Run the new Windows installer or replace the Linux image at the original path. On Arch use the package manager. Verify the target, data age, reload and watchlist before re-enabling startup.

To undo a failed upgrade, quit both programs. Preserve the failed state separately. Remove the Windows app through Installed apps and reinstall the previous trusted package, restore the previous AppImage, or restore the previous Arch package through its manager. Restore matching pre-upgrade data and exports if needed. Avoid opening newer databases with an older build. If no earlier build exists, leave Companion off and use in-game scans. To uninstall, stop after removing the app. Keep addon and player files.

## Safe support

Open [Issues](https://github.com/JimmyMcBride/forever-companion/issues/new/choose) once the repository is public. Use the problem or beta feedback template. Select and copy the **Support summary** under **Settings → Updates** for versions, channel and sync state. Report approximate age and sync state from **Market overview**. Remove names and paths from any error excerpts. Never attach raw logs, game files, SQLite data, credentials or webhooks. Report security-sensitive details privately to the maintainer.
