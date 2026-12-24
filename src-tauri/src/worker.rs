use crate::{addon_path, alerts, history, market, now, store::Result, Candidate, Desktop};
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter};

pub fn after_sync(
    d: &Desktop,
    app: &AppHandle,
    target: &Candidate,
    stamp: i64,
) -> Result<Option<String>> {
    let addon = addon_path(target);
    let reload = alerts::reload(app, &d.store, &target.path, stamp).err();
    let notice = alerts::check(app, &d.store, &target.path, &addon).err();
    let history = history::tick(&addon, &d.dir, now(), stamp).err();
    let archive = if d
        .store
        .load::<bool>(&format!("market_history:{}", target.path))?
    {
        crate::archive::record(&addon, &d.dir, &target.path).err()
    } else {
        None
    };
    let warning = archive.or(reload).or(notice).or(history);
    d.store.put(&format!("warning:{}", target.path), &warning)?;
    Ok(warning)
}

#[derive(Default)]
struct Worker {
    active: Option<String>,
    file: Option<SystemTime>,
    observed: Option<i64>,
    next_status: i64,
    legacy: bool,
}
fn running(background: bool, paused: bool, enabled: bool) -> bool {
    background && enabled && !paused
}
impl Worker {
    fn tick(&mut self, d: &Desktop, app: &AppHandle) -> Result<bool> {
        let Some((path, enabled)) = d.store.selection()? else {
            return Ok(false);
        };
        if !running(
            d.store.load("background")?,
            d.store.load("paused")?,
            enabled,
        ) {
            *self = Self::default();
            return Ok(false);
        }
        let current = now();
        let target = match d.confirmed() {
            Ok(t) => t,
            Err(_) => {
                let changed = self.active.take().is_some();
                return Ok(changed);
            }
        };
        let addon = addon_path(&target);
        let file = addon
            .join("MarketData.lua")
            .metadata()
            .and_then(|m| m.modified())
            .ok();
        let legacy = market::legacy_active();
        let due = !legacy && current >= d.store.eligible()?.max(market::legacy_next());
        let switched = self.active.as_ref() != Some(&path) || self.legacy != legacy;
        self.active = Some(path.clone());
        self.legacy = legacy;
        let refresh = current >= self.next_status;
        if refresh {
            self.next_status = current + 300;
        }
        if switched || due || self.file != file {
            self.observed = None;
            self.file = file;
            let state = if !legacy && (switched || due || file.is_none()) {
                d.sync()?
            } else {
                d.status()?
            };
            self.file = addon
                .join("MarketData.lua")
                .metadata()
                .and_then(|m| m.modified())
                .ok();
            self.observed = state.observed;
            if let Some(stamp) = state.observed.filter(|_| state.error.is_none()) {
                after_sync(d, app, &target, stamp)?;
            }
            return Ok(true);
        }
        if let Some(stamp) = self.observed.filter(|_| !legacy) {
            if let Err(e) = history::tick(&addon, &d.dir, current, stamp) {
                d.store.put(&format!("warning:{path}"), &Some(e))?;
            }
        }
        Ok(refresh)
    }
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mut worker = Worker::default();
        let mut next_update = now() + 6 * 3600;
        loop {
            // Recompute against wall time after sleep. Never catch up missed polls in a burst.
            if now() >= next_update {
                next_update = now() + 6 * 3600;
                let _ = app.emit("check-app-update", ());
            }
            let app_for_tick = app.clone();
            let result = tauri::async_runtime::block_on(crate::run(app.clone(), move |d| {
                let changed = worker.tick(d, &app_for_tick);
                Ok((worker, changed))
            }));
            match result {
                Ok((next, changed)) => {
                    worker = next;
                    if changed.unwrap_or(true) {
                        let _ = tauri::async_runtime::block_on(crate::status(app.clone()));
                        let _ = app.emit("companion-refresh", ());
                    }
                }
                Err(_) => worker = Worker::default(),
            }
            std::thread::sleep(Duration::from_secs(10));
        }
    });
}
#[test]
fn manual_pause_and_disable_block_background_work() {
    assert!(!running(false, false, true));
    assert!(!running(true, true, true));
    assert!(!running(true, false, false));
    assert!(running(true, false, true));
}
