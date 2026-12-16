// On Linux an AppImage may move or live in a folder containing spaces. Use the
// original executable and an owned desktop entry, never its temporary mount.
#[cfg(target_os = "linux")]
mod platform {
    use crate::store::Result;
    use std::{
        fs,
        io::Write,
        path::{Path, PathBuf},
    };
    const OWNER: &str = "X-ForeverCompanion-Managed=true";

    fn file() -> Result<PathBuf> {
        Ok(dirs::config_dir()
            .ok_or("Cannot find desktop settings.")?
            .join("autostart/com.jimmymcbride.forevercompanion.desktop"))
    }
    fn entry(path: &Path) -> Result<String> {
        let path = path
            .to_str()
            .filter(|p| !p.chars().any(char::is_control))
            .ok_or("Move Companion to a path without control characters.")?;
        let escaped = path
            .replace('\\', r"\\\\")
            .replace('"', r#"\\""#)
            .replace('$', r"\\$")
            .replace(char::from(96), "\\\\\u{60}")
            .replace('%', "%%");
        Ok(format!("[Desktop Entry]\nType=Application\nName=Forever Companion\nExec=\"{escaped}\" --background\nTerminal=false\n{OWNER}\n"))
    }
    fn check(path: &Path) -> Result<Option<String>> {
        if path.is_symlink() {
            return Err("Startup entry is a link. Check your desktop settings.".into());
        }
        match fs::read_to_string(path) {
            Ok(text) if text.lines().any(|line| line == OWNER) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            _ => {
                Err("A different startup entry exists. Review it in your desktop settings.".into())
            }
        }
    }
    fn configure(path: &Path, content: Option<String>) -> Result<()> {
        let exists = check(path)?.is_some();
        if let Some(content) = content {
            let dir = path.parent().ok_or("Invalid startup folder.")?;
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            let mut file = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
            file.write_all(content.as_bytes())
                .map_err(|e| e.to_string())?;
            file.persist(path).map_err(|e| e.to_string())?;
        } else if exists {
            fs::remove_file(path).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    pub fn enabled(_: &tauri::AppHandle) -> Result<bool> {
        Ok(check(&file()?)?.is_some())
    }
    pub fn set(app: &tauri::AppHandle, on: bool) -> Result<()> {
        use tauri::Manager;
        let content = if on {
            let exe = app
                .env()
                .appimage
                .clone()
                .map(PathBuf::from)
                .unwrap_or(std::env::current_exe().map_err(|e| e.to_string())?);
            Some(entry(&exe)?)
        } else {
            None
        };
        configure(&file()?, content)
    }
    #[test]
    fn removes_only_own_entry() {
        let temp = tempfile::tempdir().unwrap();
        let p = temp.path().join("autostart/test.desktop");
        assert!(check(&p).unwrap().is_none());
        configure(
            &p,
            Some(entry(Path::new("/My Apps/Forever.AppImage")).unwrap()),
        )
        .unwrap();
        assert!(check(&p)
            .unwrap()
            .unwrap()
            .contains("Exec=\"/My Apps/Forever.AppImage\" --background"));
        configure(&p, None).unwrap();
        assert!(!p.exists());
        fs::write(&p, "another program").unwrap();
        assert!(configure(&p, None).is_err());
        assert_eq!(fs::read_to_string(p).unwrap(), "another program");
    }
}
#[cfg(not(target_os = "linux"))]
mod platform {
    use crate::store::Result;
    use tauri_plugin_autostart::ManagerExt;
    pub fn enabled(app: &tauri::AppHandle) -> Result<bool> {
        app.autolaunch().is_enabled().map_err(|e| e.to_string())
    }
    pub fn set(app: &tauri::AppHandle, on: bool) -> Result<()> {
        let startup = app.autolaunch();
        if on {
            startup.enable()
        } else {
            startup.disable()
        }
        .map_err(|e| e.to_string())
    }
}
pub use platform::{enabled, set};
