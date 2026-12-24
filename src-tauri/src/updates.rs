// Only native code chooses release and package URLs. The updater verifies
// both the bytes and the signed version before any installer runs.
use crate::store::Result;
use reqwest::{blocking::Client, redirect::Policy, StatusCode};
use semver::Version;
use serde::Deserialize;
use std::{env, io::Read, path::Path, time::Duration};
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

pub const VERSION: &str = match option_env!("COMPANION_PREVIEW_VERSION") {
    Some(s) => s,
    None => env!("CARGO_PKG_VERSION"),
};
const API: &str = "https://api.github.com/repos/JimmyMcBride/forever-companion/releases";
const DOWNLOADS: &str = "https://github.com/JimmyMcBride/forever-companion/releases/download";
const UNAVAILABLE: &str = "Could not reach GitHub Releases. Check the connection and retry later.";
const INVALID: &str = "Could not verify the official release. Keep the current installation.";

pub fn channel() -> String {
    if cfg!(target_os = "linux") {
        if env::var_os("APPIMAGE").is_some() && env::var_os("APPDIR").is_some() {
            return "AppImage".into();
        }
        if env::current_exe().is_ok_and(|p| p == Path::new("/usr/bin/forever-companion"))
            && Path::new("/usr/share/forever-companion/aur").is_file()
        {
            return "AUR".into();
        }
    }
    if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Development"
    }
    .into()
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
}
struct Candidate {
    version: Version,
    manifest: String,
    package: String,
}

fn candidate(r: Release, current: &Version, suffix: &str) -> Option<Candidate> {
    if r.draft || (r.prerelease && current.pre.is_empty()) {
        return None;
    }
    let uploaded = |name: &str| {
        r.assets
            .iter()
            .any(|a| a.name == name && a.state == "uploaded")
    };
    let asset = r.assets.iter().find(|a| {
        a.name.starts_with("update-") && a.name.ends_with(".json") && a.state == "uploaded"
    })?;
    let version =
        Version::parse(asset.name.strip_prefix("update-")?.strip_suffix(".json")?).ok()?;
    if !version.build.is_empty() || version <= *current {
        return None;
    }
    let base = format!("{}.{}.{}", version.major, version.minor, version.patch);
    if r.prerelease {
        let mut parts = r.tag_name.strip_prefix("main-")?.split('-');
        let run = parts.next()?.parse::<u64>().ok()?;
        let attempt = parts.next()?.parse::<u64>().ok()?;
        let sha = parts.next()?;
        if parts.next().is_some()
            || sha.len() != 8
            || !sha.bytes().all(|b| b.is_ascii_hexdigit())
            || version.pre.as_str() != format!("{run}.{attempt}")
        {
            return None;
        }
    } else if !version.pre.is_empty() || r.tag_name != format!("v{base}") {
        return None;
    }
    let file = format!("forever-companion-{base}-x86_64{suffix}");
    if !uploaded(&file) {
        return None;
    }
    let root = format!("{DOWNLOADS}/{}", r.tag_name);
    Some(Candidate {
        version,
        manifest: format!("{root}/{}", asset.name),
        package: format!("{root}/{file}"),
    })
}

fn latest() -> Result<Option<Candidate>> {
    let suffix = match channel().as_str() {
        "Windows" if cfg!(target_arch = "x86_64") => "-setup.exe",
        "AppImage" if cfg!(target_arch = "x86_64") => ".AppImage",
        _ => {
            return Err(
                "Use your package manager or official releases for this installation.".into(),
            )
        }
    };
    let current = Version::parse(VERSION).map_err(|_| INVALID)?;
    let stable = current.pre.is_empty();
    let endpoint = if stable {
        format!("{API}/latest")
    } else {
        format!("{API}?per_page=50")
    };
    let response = Client::builder()
        .timeout(Duration::from_secs(15))
        .redirect(Policy::none())
        .user_agent(concat!("Forever-Companion/", env!("CARGO_PKG_VERSION")))
        .build()
        .and_then(|client| client.get(endpoint).send())
        .map_err(|_| UNAVAILABLE)?;
    match response.status() {
        StatusCode::NOT_FOUND if stable => return Ok(None),
        StatusCode::OK => (),
        _ => return Err(UNAVAILABLE.into()),
    }
    let reader = response.take(4 * 1024 * 1024);
    let releases: Vec<Release> = if stable {
        vec![serde_json::from_reader(reader).map_err(|_| INVALID)?]
    } else {
        serde_json::from_reader(reader).map_err(|_| INVALID)?
    };
    Ok(releases
        .into_iter()
        .filter_map(|r| candidate(r, &current, suffix))
        .max_by(|a, b| a.version.cmp(&b.version)))
}

async fn find() -> Result<Option<Candidate>> {
    tauri::async_runtime::spawn_blocking(latest)
        .await
        .map_err(|_| UNAVAILABLE)?
}

#[tauri::command]
pub async fn check_updates() -> Result<Option<String>> {
    Ok(find().await?.map(|c| c.version.to_string()))
}

#[tauri::command]
pub async fn install_update(app: AppHandle, version: String, automatic: bool) -> Result<()> {
    let candidate = find()
        .await?
        .filter(|c| c.version.to_string() == version)
        .ok_or("Release changed. Check for updates again.")?;
    let expected = candidate.version;
    let mut update = app
        .updater_builder()
        .endpoints(vec![candidate.manifest.parse().map_err(|_| INVALID)?])
        .map_err(|_| INVALID)?
        .timeout(Duration::from_secs(20))
        .version_comparator(move |_, remote| remote.version == expected)
        .build()
        .map_err(|_| INVALID)?
        .check()
        .await
        .map_err(|_| UNAVAILABLE)?
        .filter(|u| u.download_url.as_str() == candidate.package && u.version == version)
        .ok_or(INVALID)?;
    update.timeout = Some(Duration::from_secs(300));
    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|_| "Update download or signature check failed. Please retry.")?;
    // Finish any in-flight export and recheck consent before restarting.
    let handle = app.clone();
    crate::run(app, move |d| {
        if automatic && !d.store.load::<bool>("auto_update")? {
            return Err("Automatic updates are off.".into());
        }
        update
            .install(bytes)
            .map_err(|_| "Could not install the update. Check disk space and permissions.")?;
        handle.request_restart();
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    fn accepts(current: &str, tag: &str, version: &str, draft: bool, package: &str) -> bool {
        let assets = [
            format!("update-{version}.json"),
            format!("forever-companion-1.0.0-x86_64{package}"),
        ]
        .into_iter()
        .map(|name| Asset {
            name,
            state: "uploaded".into(),
        })
        .collect();
        candidate(
            Release {
                tag_name: tag.into(),
                draft,
                prerelease: tag.starts_with("main"),
                assets,
            },
            &Version::parse(current).unwrap(),
            ".AppImage",
        )
        .is_some()
    }
    #[test]
    fn release_channels_and_versions() {
        let next = "main-10-1-abcdef00";
        for current in ["1.0.0-10.1", "1.0.0", "0.9.0", "1.0.0-11.1"] {
            assert!(!accepts(current, next, "1.0.0-10.1", false, ".AppImage"));
        }
        assert!(accepts("1.0.0-9.1", next, "1.0.0-10.1", false, ".AppImage"));
        assert!(accepts("1.0.0-10.1", "v1.0.0", "1.0.0", false, ".AppImage"));
        assert!(accepts("0.9.0", "v1.0.0", "1.0.0", false, ".AppImage"));
        assert!(!accepts("0.9.0", "v1.0.0", "1.0.0", true, ".AppImage"));
        assert!(!accepts("0.9.0", "v1.0.0", "1.0.0", false, "-setup.exe"));
        assert!(!accepts(
            "0.9.0-1.1",
            next,
            "1.0.0-10.2",
            false,
            ".AppImage"
        ));
    }
}
