#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod alerts;
mod archive;
mod history;
mod startup;
mod tray;
mod updates;
mod watch;
mod worker;

mod dashboard;
mod discovery;
mod market;
mod store;

use discovery::{addon_path, discover, inspect, Candidate};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use store::{Result, Store};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct State {
    market_history: bool,
    background: bool,
    paused: bool,
    startup: bool,
    tray: bool,
    channel: String,
    app_version: String,
    auto_update: bool,
    watches: Vec<(u32, String)>,
    reload_notice: bool,
    alerts: alerts::Alerts,
    warning: Option<String>,
    last_download: Option<i64>,
    target: Option<Candidate>,
    enabled: bool,
    candidates: Vec<Candidate>,
    market: String,
    observed: Option<i64>,
    last_success: Option<i64>,
    next_check: Option<i64>,
    count: Option<usize>,
    error: Option<String>,
    legacy: bool,
    dashboard: bool,
    offline: bool,
    unsupported: bool,
}

struct Desktop {
    store: Store,
    dir: PathBuf,
}

fn validate(path: &str) -> Result<Candidate> {
    let target = inspect(Path::new(path));
    if !target.valid {
        return Err(target
            .problem
            .unwrap_or_else(|| "Select a valid Forever installation.".into()));
    }
    Ok(target)
}

impl Desktop {
    fn open(dir: PathBuf) -> Result<Self> {
        let db = dir.join("companion.sqlite3");
        let store = if db.try_exists().map_err(|e| e.to_string())? {
            Store::open(&db)?
        } else {
            Store::open(Path::new(":memory:"))?
        };
        Ok(Self { store, dir })
    }

    fn confirm(&mut self, path: &str) -> Result<()> {
        let target = validate(path)?;
        if self.store.selection()?.is_none() {
            std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
            self.store = Store::open(&self.dir.join("companion.sqlite3"))?;
        }
        self.store.confirm(&target.path)
    }

    fn confirmed(&self) -> Result<Candidate> {
        let (path, enabled) = self
            .store
            .selection()?
            .ok_or("Confirm a Forever installation first.")?;
        if !enabled {
            return Err("Enable Market Watch in Settings first.".into());
        }
        let candidate = validate(&path)?;
        if candidate.path != path {
            return Err("The installation moved. Confirm the new folder first.".into());
        }
        Ok(candidate)
    }

    fn status(&self) -> Result<State> {
        let selection = self.store.selection()?;
        let enabled = selection.as_ref().is_none_or(|(_, enabled)| *enabled);
        let target = selection.map(|(path, _)| {
            let mut target = inspect(Path::new(&path));
            if target.path != path {
                target.valid = false;
                target.problem = Some("The installation moved. Confirm the new folder.".into());
            }
            target
        });
        let mut state = State {
            market_history: match &target {
                Some(t) => self.store.load(&format!("market_history:{}", t.path))?,
                None => false,
            },
            background: self.store.load("background")?,
            paused: self.store.load("paused")?,
            startup: false,
            tray: false,
            channel: updates::channel(),
            app_version: updates::VERSION.into(),
            auto_update: self.store.load("auto_update")?,
            watches: vec![],
            reload_notice: false,
            alerts: alerts::Alerts::default(),
            warning: None,
            last_download: None,
            enabled,
            target,
            candidates: discover(),
            market: "US Normal Alliance".into(),
            observed: None,
            last_success: None,
            next_check: None,
            count: None,
            error: None,
            legacy: false,
            dashboard: false,
            offline: false,
            unsupported: false,
        };
        if let Some(target) = &state.target {
            if !target.valid || !enabled {
                return Ok(state);
            }
            state.last_download = market::last_download(&self.dir);
            let health = self.store.health(&target.path)?;
            state.reload_notice = self
                .store
                .load::<Option<i64>>(&format!("reload:{}", target.path))?
                .is_some();
            state.alerts = self.store.load(&format!("alerts:{}", target.path))?;
            state.warning = self.store.load(&format!("warning:{}", target.path))?;
            match watch::load(&addon_path(target)) {
                Ok(groups) => {
                    state.watches = groups
                        .into_iter()
                        .next()
                        .map(|g| g.items.into_iter().filter(|(id, _)| *id > 0).collect())
                        .unwrap_or_default()
                }
                Err(e) => state.warning = Some(e),
            }
            state.last_success = health.success;
            state.error = health.error;
            state.legacy = market::legacy_active();
            let next = self.store.eligible()?.max(market::legacy_next());
            state.next_check = (next > now()).then_some(next);
            match market::inspect(&addon_path(target)) {
                Ok(Some(snapshot)) => {
                    state.market = snapshot.market;
                    state.observed = Some(snapshot.observed);
                    state.count = Some(snapshot.count);
                    state.dashboard = true;
                }
                Ok(None) => {}
                Err(e) => state.error = Some(e),
            }
            if let Some(error) = &state.error {
                let msg = error.to_lowercase();
                state.offline = msg.contains("offline")
                    || msg.contains("connection")
                    || msg.contains("network");
                state.unsupported = msg.contains("unsupported market");
            }
        }
        Ok(state)
    }

    fn sync(&self) -> Result<State> {
        if self.store.load::<bool>("paused")? {
            return Err("Resume updates before syncing.".into());
        }
        let target = self.confirmed()?;
        let addon = addon_path(&target);
        // Never reserve the provider window just to inspect an existing worker's files.
        market::inspect(&addon)?;
        let start = now();
        let allowed = !market::legacy_active()
            && start >= market::legacy_next()
            && self.store.reserve(start)?;
        match market::sync(&addon, start, allowed, &self.dir) {
            Ok((_, true)) => self.store.record(&target.path, now(), None)?,
            // A check against fresh local files can clear a prior warning, but
            // must not advance the time of the last successful download.
            Ok((_, false)) => self.store.clear_error(&target.path)?,

            Err(message) => self.store.record(&target.path, now(), Some(&message))?,
        }
        self.status()
    }
}

async fn run<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&mut Desktop) -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(move || {
        let desktop = app.state::<Mutex<PathBuf>>();
        let guard = desktop
            .lock()
            .map_err(|_| "Restart Companion to recover.")?;
        work(&mut Desktop::open(guard.clone())?)
    })
    .await
    .map_err(|e| e.to_string())?
}
async fn change(
    app: AppHandle,
    work: impl FnOnce(&mut Desktop, &AppHandle) -> Result<State> + Send + 'static,
) -> Result<State> {
    let handle = app.clone();
    let mut state = run(app.clone(), move |d| work(d, &handle)).await?;
    state.tray = app.try_state::<tray::Controls>().is_some();
    match startup::enabled(&app) {
        Ok(value) => state.startup = value,
        Err(e) => state.warning = Some(e),
    }
    tray::refresh(&app, &state);
    Ok(state)
}

#[tauri::command]
async fn status(app: AppHandle) -> Result<State> {
    change(app, |d, _| d.status()).await
}
#[tauri::command]
async fn confirm_target(app: AppHandle, path: String) -> Result<State> {
    change(app, move |d, _| {
        d.confirm(&path)?;
        d.status()
    })
    .await
}
#[tauri::command]
async fn set_enabled(app: AppHandle, enabled: bool) -> Result<State> {
    change(app, move |d, app| {
        if !enabled {
            stop_background(d, app)?;
        }
        d.store.enable(enabled)?;
        d.status()
    })
    .await
}
fn stop_background(d: &Desktop, app: &AppHandle) -> Result<()> {
    if startup::enabled(app).unwrap_or(false) {
        startup::set(app, false)?;
    }
    d.store.put("background", &false)?;
    d.store.put("paused", &false)
}
#[tauri::command]
async fn market_history(app: AppHandle, enabled: bool) -> Result<State> {
    change(app, move |d, _| {
        let target = d.confirmed()?;
        let addon = addon_path(&target);
        if enabled {
            archive::check(&addon)?;
            if market::inspect(&addon)?.is_some() {
                archive::record(&addon, &d.dir, &target.path)?;
            }
        } else {
            archive::clear(&addon, &d.dir, &target.path)?;
        }
        d.store
            .put(&format!("market_history:{}", target.path), &enabled)?;
        d.status()
    })
    .await
}
#[tauri::command]
async fn background(app: AppHandle, enabled: bool) -> Result<State> {
    change(app, move |d, app| {
        if enabled {
            d.confirmed()?;
            d.store.put("background", &true)?;
        } else {
            stop_background(d, app)?;
        }
        d.status()
    })
    .await
}
#[tauri::command]
async fn pause(app: AppHandle, paused: bool) -> Result<State> {
    change(app, move |d, _| {
        if paused && !d.store.load::<bool>("background")? {
            return Err("Enable background updates first.".into());
        }
        d.store.put("paused", &paused)?;
        d.status()
    })
    .await
}
#[tauri::command]
async fn startup(app: AppHandle, enabled: bool) -> Result<State> {
    change(app, move |d, app| {
        if enabled {
            d.confirmed()?;
            if !d.store.load::<bool>("background")? {
                return Err("Enable background updates first.".into());
            }
        }
        startup::set(app, enabled)?;
        d.status()
    })
    .await
}
#[tauri::command]
async fn save_alerts(app: AppHandle, alerts: alerts::Alerts) -> Result<State> {
    change(app, move |d, app| {
        let target = d.confirmed()?;
        alerts::save(app, &d.store, &target.path, &addon_path(&target), alerts)?;
        d.status()
    })
    .await
}
#[tauri::command]
async fn sync_now(app: AppHandle) -> Result<State> {
    change(app, |d, app| {
        let mut state = d.sync()?;
        if state.error.is_none() {
            if let (Some(target), Some(stamp)) = (&state.target, state.observed) {
                state.warning = worker::after_sync(d, app, target, stamp)?;
            }
        }
        Ok(state)
    })
    .await
}
#[tauri::command]
async fn auto_update(app: AppHandle, enabled: bool) -> Result<State> {
    change(app, move |d, _| {
        if !matches!(updates::channel().as_str(), "AppImage" | "Windows")
            || d.store.selection()?.is_none()
        {
            return Err("Complete setup with a supported package first.".into());
        }
        d.store.put("auto_update", &enabled)?;
        d.status()
    })
    .await
}
#[tauri::command]
fn open_releases(app: AppHandle) -> Result<()> {
    if updates::channel() == "AUR" {
        return Err("Use your AUR helper to update Companion.".into());
    }
    app.opener()
        .open_url(
            "https://github.com/JimmyMcBride/forever-companion/releases",
            None::<&str>,
        )
        .map_err(|e| e.to_string())
}
#[tauri::command]
async fn browse(app: AppHandle) -> Result<Option<Candidate>> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(folder) = app
            .dialog()
            .file()
            .set_title("Select World of Warcraft or _forever_")
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        let path = folder.into_path().map_err(|e| e.to_string())?;
        Ok(Some(inspect(&path)))
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn open_dashboard(app: AppHandle) -> Result<serde_json::Value> {
    run(app, |desktop| {
        dashboard::load(&addon_path(&desktop.confirmed()?))
    })
    .await
}

#[tauri::command]
async fn reload_notice(app: AppHandle, enabled: bool) -> Result<State> {
    change(app, move |d, app| {
        let target = d.confirmed()?;
        let baseline = if enabled {
            alerts::request_permission(app)?;
            Some(market::inspect(&addon_path(&target))?.map_or(0, |s| s.observed))
        } else {
            None
        };
        d.store.put(&format!("reload:{}", target.path), &baseline)?;
        d.status()
    })
    .await
}
#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            tray::open(app)
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name("Forever Companion")
                .arg("--background")
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .on_window_event(tray::close)
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            app.manage(Mutex::new(dir));
            if let Err(error) = tray::install(app.handle()) {
                eprintln!("Tray unavailable: {error}");
            }
            let app = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                if let Ok(state) = status(app.clone()).await {
                    if std::env::args().any(|v| v == "--background")
                        && state.background
                        && state.enabled
                        && state.startup
                        && state.target.is_some_and(|t| t.valid)
                    {
                        if let Some(window) = app.get_webview_window("main") {
                            if state.tray {
                                let _ = window.hide();
                            } else {
                                let _ = window.minimize();
                            }
                        }
                    }
                }
                worker::start(app);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            status,
            confirm_target,
            set_enabled,
            sync_now,
            browse,
            open_dashboard,
            reload_notice,
            market_history,
            background,
            pause,
            startup,
            save_alerts,
            updates::check_updates,
            updates::install_update,
            auto_update,
            open_releases,
            quit
        ])
        .run(tauri::generate_context!())
        .expect("Unable to launch Forever Companion")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cannot_sync_without_a_valid_enabled_confirmation() {
        let tmp = tempfile::tempdir().unwrap();
        let app = Desktop {
            store: Store::open(Path::new(":memory:")).unwrap(),
            dir: tmp.path().to_owned(),
        };
        assert!(app.sync().err().unwrap().contains("Confirm"));
        app.store.confirm(tmp.path().to_str().unwrap()).unwrap();
        assert!(app.sync().is_err());
        app.store.enable(false).unwrap();
        assert!(app.sync().err().unwrap().contains("Enable"));
        assert_eq!(app.store.eligible().unwrap(), 0);
        assert_eq!(tmp.path().read_dir().unwrap().count(), 0);
    }
}
