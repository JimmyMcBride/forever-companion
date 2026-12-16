# Desktop foundation · 0.1.0

This development milestone implements [FC01](specs/FC01.md), [FC02](specs/FC02.md) and [FC03](specs/FC03.md). The [architecture decision](architecture.md) describes the full beta target. This page records what the current build does.

## Data path

```text
Setup → read-only discovery → player confirms one folder → desktop SQLite
                                                              │
Manual Sync now → revalidate target and integration ───────────┘
       │
       ├─ existing watcher or cooldown → check local export / legacy cache
       └─ eligible → reserve hourly request → Auction House TK (US Normal Alliance)
                             │
              validate input, edition and destination
                             │
                 atomic MarketData.lua replacement
                             │
               login or /reload → Market Watch → MW09 pricing API
```

- **Desktop shell** — Svelte and TypeScript send typed commands through `src/client.ts`. Rust handles native folder selection, dashboard opening and filesystem access. The renderer never supplies an arbitrary dashboard URL or export filename.
- **Storage** — `store.rs` saves one confirmed target, the integration switch, per-target health and a market-wide hourly reservation in `companion.sqlite3` in the application data directory. Before first confirmation the settings store is in memory. Disabling the integration blocks manual sync and dashboard access and leaves saved prices alone. Startup, notifications and account settings are untouched.
- **Discovery** — `discovery.rs` scans bounded standard, Wine, Bottles, Steam and Proton locations. An existing utility setting is a discovery hint. Browsing supports custom paths. Candidates must have the Forever flavor marker, expected addon title, supported interface, 0.6.x version and required manifest entries. Checks reject redirected addon files, wrong editions, missing addons and read-only destinations without creating a probe file.
- **Market Watch** — `market.rs` parses literal data without executing Lua. It checks compatibility, price values, market, observation time and freshness. A manual refresh can reuse the existing Python export, restore a valid legacy cache, or request a snapshot. A detected Linux watcher retains control over hourly downloads. The current build never starts, stops or replaces that watcher. It leaves `PriceHistoryData.lua`, SavedVariables, local history, transactions, watches and Grind reports to their owners.
- **Dashboard** — `dashboard.rs` opens the existing browser dashboard when its configured folder matches the active game. Otherwise it renders a local read-only price table with escaped item names.

## Verification on Linux

- 15 Rust checks passed including the opt-in read-only check for a real Wine installation. The installed Market Watch 0.6.0 export had 7,448 items. Rust formatting, Clippy, Svelte checks and the Tauri debug build passed.
- Eight Playwright checks covered keyboard confirmation, browsing, switching, cancellation, disabled integration, missing and moved targets, offline recovery, stale data, unsupported markets and scaled text. These use a simulated command bridge.
- The native GTK/WebKit window ran under Xvfb with an isolated home directory, a copy of the standalone addon, a one-item synthetic cache and an active cooldown. Keyboard confirmation created the settings database. Sync restored the export and the real Lua import test accepted it. The real game folder was never a test destination.
- Market Watch standalone startup and all 123 Grind checks passed independently.

## Remaining release checks

Exercise Windows discovery, permissions and native dialogs on Windows. Validate macOS on a Mac before offering downloads. Verify live provider behavior, elapsed cooldowns, offline retries, full watched-item history, comprehensive cache parity and actual in-game reload during FC04. The current manual export does not reproduce the Python utility's farm configuration or history backfill. Keep the existing watcher in service until migration is verified. FC05–FC10 cover recurring work, tray, notifications, dashboard enhancements, packaging and updates.
