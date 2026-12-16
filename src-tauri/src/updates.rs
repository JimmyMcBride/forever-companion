//! Manual, notification-only release checks. No remote URL or package is executed.
use reqwest::{blocking::Client, redirect::Policy, StatusCode};
use semver::Version;
use serde::Deserialize;
use std::{env, io::Read, path::Path, time::Duration};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST: &str = "https://api.github.com/repos/JimmyMcBride/forever-companion/releases/latest";
const UNAVAILABLE: &str = "Could not reach GitHub Releases. Check the connection and retry later.";
const INVALID: &str = "Could not verify the official release. Keep the current installation.";
const ARCH_HELP: &str = "Update your installed Forever Companion package with your AUR helper. Avoid installing a second copy.";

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

fn message(release: Release, channel: &str) -> Result<String, String> {
    let tag = release.tag_name.strip_prefix('v').ok_or(INVALID)?;
    let version = Version::parse(tag).map_err(|_| INVALID)?;
    if release.draft || release.prerelease || !version.pre.is_empty() || !version.build.is_empty() {
        return Err(INVALID.into());
    }
    let current = Version::parse(VERSION).map_err(|_| INVALID)?;
    if !version.cmp_precedence(&current).is_gt() {
        return Ok(format!(
            "Forever Companion {VERSION} is current or newer than the latest stable release."
        ));
    }

    let (suffix, action) = match channel {
        "AppImage" => (
            ".AppImage",
            "Quit Companion and replace your current AppImage at the same path.",
        ),
        "Windows" => (
            "-setup.exe",
            "Quit Companion and run the installer over your current installation.",
        ),
        _ => {
            return Ok(format!(
            "Version {version} is available. Review compatibility in the official release notes."
        ))
        }
    };
    let filename = format!("forever-companion-{version}-x86_64{suffix}");
    if !cfg!(target_arch = "x86_64")
        || !release
            .assets
            .iter()
            .any(|a| a.name == filename && a.state == "uploaded")
    {
        return Ok(format!("Version {version} has no matching package for this platform. Keep your current version."));
    }
    Ok(format!("Version {version} is available from GitHub Releases. {action} Check the supported Market Watch versions first."))
}

pub fn check() -> Result<String, String> {
    let channel = channel();
    if channel == "AUR" {
        return Ok(ARCH_HELP.into());
    }
    let response = Client::builder()
        .timeout(Duration::from_secs(12))
        .redirect(Policy::none())
        .user_agent(concat!("Forever-Companion/", env!("CARGO_PKG_VERSION")))
        .build()
        .and_then(|client| {
            client
                .get(LATEST)
                .header("Accept", "application/vnd.github+json")
                .send()
        })
        .map_err(|_| UNAVAILABLE)?;
    match response.status() {
        StatusCode::NOT_FOUND => return Ok("No public stable release is available yet.".into()),
        StatusCode::OK => (),
        _ => return Err(UNAVAILABLE.into()),
    }
    let release = serde_json::from_reader(response.take(1024 * 1024)).map_err(|_| INVALID)?;
    message(release, &channel)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> Release {
        Release {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
            assets: vec![Asset {
                name: "forever-companion-99.0.0-x86_64.AppImage".into(),
                state: "uploaded".into(),
            }],
        }
    }

    #[test]
    fn no_downgrade_or_implicit_preview() {
        for tag in ["v0.0.0", &format!("v{VERSION}")] {
            assert!(message(release(tag), "Windows")
                .unwrap()
                .contains("current or newer"));
        }
        for tag in ["v99.0.0-beta.1", "v99.0.0+custom", "not-a-version", "v99.0"] {
            assert!(message(release(tag), "AppImage").is_err());
        }
        let mut draft = release("v99.0.0");
        draft.draft = true;
        assert!(message(draft, "AppImage").is_err());
    }

    #[test]
    #[cfg(target_arch = "x86_64")]
    fn update_requires_correct_channel_and_completed_asset() {
        let mut next = release("v99.0.0");
        assert!(message(release("v99.0.0"), "AppImage")
            .unwrap()
            .contains("same path"));
        assert!(message(release("v99.0.0"), "Windows")
            .unwrap()
            .contains("no matching package"));
        next.assets[0].state = "starter".into();
        assert!(message(next, "AppImage")
            .unwrap()
            .contains("no matching package"));
    }
}
