# Forever Companion beta handoff

## Listing copy for GitHub and the optional integration sections on CurseForge and Wago

**Forever Companion** adds hourly US Normal Alliance market snapshots, a desktop dashboard, watchlist history and optional price alerts to Forever Market Watch. Pick a WoW Forever installation and sync on demand or keep it updated in the background. Reload WoW to load new exports. Startup at sign-in is optional.

Requires Forever Market Watch 0.6.x on the Forever client, interface 16001. Windows and Linux x86-64 are the first desktop targets. Live scans run in Market Watch. Both Market Watch and Forever Grind work without Companion. Download desktop builds from the official GitHub release linked in the installation guide. Install the app outside the AddOns folder.

## Maintainer approval checklist

The repository owner, Jimmy McBride, owns release approval, incident response and rollback. Record tester, date, exact commit, package hash, system and result per platform in the draft notes.

- [ ] Confirm repository ownership and public support links. Review MIT terms, third-party notices, bundled native libraries and permission to redistribute data. Review the original icon and actual app screenshots with private details removed. Coordinate real in-game screenshots with Market Watch.
- [ ] Inspect a clean build, extracted source, installer contents and signing status. Resolve any mismatches before sharing binaries. Verify both checksum lists after signing. Hold affected platforms until tested.
- [ ] Have a new user follow [the installation guide](support.md) with each downloaded package independently. Test setup, first import, reload, dashboard, upgrade, startup, offline operation, rollback and removal. Verify local scans with Companion absent and Python watcher coexistence. Record corrections and repeat failures.
- [ ] List tested client and addon versions, known limitations and remaining issues in the draft. Confirm direct downloads from a clean account after publication and before announcing. Coordinate links with both addon maintainers.

**Stop shipment** for wrong-target writes, lost settings, damaged exports, incompatible data accepted, privacy exposure, unexpected startup, an unusable package or a failed recovery. Missing signing, licensing or installation evidence keeps the candidate in draft. macOS, additional markets and automatic installation remain outside this beta.

**Rollback** by pausing announcements and package promotion. Withdraw the affected download, flag the affected version and disable its recommendation in release notes. Direct users to the last verified package and [recovery instructions](support.md#upgrade-remove-or-revert), or standalone Market Watch on a first release. Preserve hashes and reproduction steps. Cut a new patch version after regression and recovery tests. Never reuse an existing tag or replace a published binary silently.
