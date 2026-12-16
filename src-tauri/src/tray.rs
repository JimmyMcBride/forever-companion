use crate::{store::Result, State};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, Wry,
};
use tauri_plugin_dialog::DialogExt;

pub struct Controls {
    label: MenuItem<Wry>,
    pause: MenuItem<Wry>,
    sync: MenuItem<Wry>,
    dashboard: MenuItem<Wry>,
}

#[derive(Default)]
pub struct Mode {
    background: AtomicBool,
    paused: AtomicBool,
    informed: AtomicBool,
}

fn host() -> bool {
    #[cfg(target_os = "linux")]
    {
        // A successful indicator creation alone does not mean there is a tray host.
        std::process::Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.freedesktop.DBus",
                "--object-path",
                "/org/freedesktop/DBus",
                "--method",
                "org.freedesktop.DBus.NameHasOwner",
                "org.kde.StatusNotifierWatcher",
            ])
            .output()
            .is_ok_and(|output| output.status.success() && output.stdout.starts_with(b"(true,"))
    }
    #[cfg(not(target_os = "linux"))]
    {
        true
    }
}
pub fn open(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
fn action(app: &AppHandle, id: &str) {
    let app = app.clone();
    let id = id.to_owned();
    tauri::async_runtime::spawn(async move {
        let result: Result<()> = match id.as_str() {
            "quit" => {
                app.exit(0);
                return;
            }
            "open" => {
                open(&app);
                return;
            }
            "settings" => {
                open(&app);
                let _ = app.emit("companion-settings", ());
                return;
            }
            "dashboard" => {
                open(&app);
                let _ = app.emit("companion-dashboard", ());
                return;
            }
            "sync" => crate::sync_now(app.clone()).await.map(|_| ()),
            "pause" => crate::pause(
                app.clone(),
                !app.state::<Mode>().paused.load(Ordering::Relaxed),
            )
            .await
            .map(|_| ()),
            _ => return,
        };
        if let Err(message) = result {
            open(&app);
            app.dialog().message(message).show(|_| {});
        }
        let _ = app.emit("companion-refresh", ());
    });
}
pub fn install(app: &AppHandle) -> tauri::Result<()> {
    app.manage(Mode::default());
    if !host() {
        return Ok(());
    }
    let item = |id, title| MenuItem::with_id(app, id, title, true, None::<&str>);
    let label = item("status", "Forever Companion")?;
    label.set_enabled(false)?;
    let sync = item("sync", "Sync now")?;
    let dashboard = item("dashboard", "Open dashboard")?;
    let pause = item("pause", "Pause")?;
    let menu = Menu::with_items(
        app,
        &[
            &label,
            &item("open", "Open Companion")?,
            &dashboard,
            &sync,
            &pause,
            &item("settings", "Settings")?,
            &item("quit", "Quit")?,
        ],
    )?;
    let mut builder = TrayIconBuilder::with_id("companion")
        .menu(&menu)
        .tooltip("Forever Companion")
        .on_menu_event(|app, event| action(app, event.id.as_ref()));
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone())
    }
    builder.build(app)?;
    app.manage(Controls {
        label,
        sync,
        pause,
        dashboard,
    });
    Ok(())
}

pub fn refresh(app: &AppHandle, state: &State) {
    let mode = app.state::<Mode>();
    mode.background
        .store(state.background && state.enabled, Ordering::Relaxed);
    mode.paused.store(state.paused, Ordering::Relaxed);
    if let Some(c) = app.try_state::<Controls>() {
        let valid = state.enabled && state.target.as_ref().is_some_and(|t| t.valid);
        let label = if !valid {
            "Setup required"
        } else if state.paused {
            "Paused"
        } else if state.error.is_some() {
            "Sync issue"
        } else if state.legacy {
            "Existing watcher"
        } else if state.observed.is_some_and(|t| crate::now() - t > 7200) {
            "Stale data"
        } else if state.observed.is_some() {
            "Up to date"
        } else {
            "Ready to sync"
        };
        let _ = c.label.set_text(format!("Forever Companion · {label}"));
        let _ = c.pause.set_enabled(state.background && state.enabled);
        let _ = c
            .pause
            .set_text(if state.paused { "Resume" } else { "Pause" });
        let _ = c
            .sync
            .set_enabled(valid && !state.paused && !state.unsupported);
        let _ = c.dashboard.set_enabled(state.dashboard);
    }
}
pub fn close(window: &tauri::Window, event: &tauri::WindowEvent) {
    let tauri::WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let app = window.app_handle();
    let mode = app.state::<Mode>();
    if !mode.background.load(Ordering::Relaxed) {
        return;
    }
    api.prevent_close();
    let can_hide = app.try_state::<Controls>().is_some() && host();
    let window = window.clone();
    let minimize = move || {
        if !can_hide || window.hide().is_err() {
            let _ = window.minimize();
        }
    };
    if mode.informed.swap(true, Ordering::Relaxed) {
        minimize();
        return;
    }
    let message = if can_hide {
        "Companion will keep updating in the tray. Use Quit to stop it."
    } else {
        "No tray is available. Companion will minimize and keep updating. Use Quit to stop it."
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let shown = crate::run(app.clone(), move |desktop| {
            let key = if can_hide {
                "tray_explained"
            } else {
                "minimize_explained"
            };
            let shown: bool = desktop.store.load(key)?;
            if !shown {
                desktop.store.put(key, &true)?;
            }
            Ok(shown)
        })
        .await
        .unwrap_or(false);
        if shown {
            minimize();
        } else {
            app.dialog().message(message).show(move |_| minimize());
        }
    });
}
