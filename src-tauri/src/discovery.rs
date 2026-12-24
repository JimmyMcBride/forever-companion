//! Read-only discovery. A candidate is a hint, never consent to write.
//! Call inspect again at confirmation and immediately before each export.
use serde::Serialize;
use std::{
    collections::BTreeSet,
    env, fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

const EDITION: &str = "_forever_";
const ADDON: &str = "Interface/AddOns/ForeverMarketWatch";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub path: String,
    pub version: Option<String>,
    pub problem: Option<String>,
    pub valid: bool,
}

pub fn addon_path(candidate: &Candidate) -> PathBuf {
    Path::new(&candidate.path).join(ADDON)
}

// Support browsing to the WoW parent, the edition or its addon directory.
fn edition(path: &Path) -> PathBuf {
    if let Some(root) = path.ancestors().find(|p| p.ends_with(EDITION)) {
        if ["", "Interface", "Interface/AddOns", ADDON]
            .iter()
            .any(|suffix| root.join(suffix) == path)
        {
            return root.to_owned();
        }
    }
    path.join(EDITION)
}

fn redirected(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Reject junctions and other reparse points as well as native symlinks.
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        meta.is_symlink()
    }
}

fn read_small(path: &Path) -> Option<String> {
    let meta = path.symlink_metadata().ok()?;
    if redirected(&meta) || !meta.is_file() || meta.len() > 65536 {
        return None;
    }
    let mut data = String::new();
    fs::File::open(path)
        .ok()?
        .take(65537)
        .read_to_string(&mut data)
        .ok()?;
    (data.len() <= 65536).then_some(data)
}

#[cfg(unix)]
fn writable_dir(path: &Path) -> bool {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let Ok(name) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: name owns a NUL-terminated buffer for the duration of access().
    unsafe { libc::access(name.as_ptr(), libc::W_OK | libc::X_OK) == 0 }
}

#[cfg(windows)]
fn writable_dir(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    // Ask Windows for create-child and delete-child access on the existing
    // directory. No probe file or change to the folder is needed.
    const FILE_ADD_FILE: u32 = 0x02;
    const FILE_DELETE_CHILD: u32 = 0x40;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x02000000;
    fs::OpenOptions::new()
        .read(true)
        .access_mode(FILE_ADD_FILE | FILE_DELETE_CHILD)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .is_ok()
}

fn validate(root: &Path, version: &mut Option<String>) -> Result<(), &'static str> {
    let missing = "Choose the _forever_ folder inside your World of Warcraft installation.";
    let linked = "Select a direct Forever installation without linked addon folders or files.";
    let wrong = "This folder is not verified as WoW Forever. Choose _forever_ or repair the game.";
    let install =
        "Install Forever Market Watch in this game's Interface/AddOns folder, then check again.";
    let repair = "Market Watch is incomplete or incompatible. Reinstall the Forever version and check again.";
    let denied =
        "Market Watch is read-only. Grant write access to its addon folder and data files.";

    if !root.is_absolute()
        || root.to_str().is_none()
        || root
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        return Err(missing);
    }
    // A junction above _forever_ must not redirect a previously confirmed path.
    #[cfg(windows)]
    for ancestor in root.ancestors().skip(1) {
        if ancestor.symlink_metadata().is_ok_and(|m| redirected(&m)) {
            return Err(linked);
        }
    }
    let mut dir = root.to_owned();
    for child in ["", "Interface", "AddOns", "ForeverMarketWatch"] {
        if !child.is_empty() {
            dir.push(child);
        }
        let absent = if child.is_empty() { missing } else { install };
        let meta = dir.symlink_metadata().map_err(|_| absent)?;
        if redirected(&meta) {
            return Err(linked);
        }
        if !meta.is_dir() {
            return Err(absent);
        }
        if child.is_empty() {
            let flavor = read_small(&dir.join(".flavor.info")).ok_or(wrong)?;
            if flavor.lines().nth(1).map(str::trim) != Some("wowf") {
                return Err(wrong);
            }
        }
    }

    let toc = read_small(&dir.join("ForeverMarketWatch.toc")).ok_or(repair)?;
    let toc = toc.trim_start_matches('\u{feff}');
    let field = |name: &str| {
        toc.lines().find_map(|line| {
            let (key, value) = line.trim().strip_prefix("##")?.split_once(':')?;
            (key.trim() == name).then(|| value.trim())
        })
    };
    let interface = field("Interface").and_then(|v| v.parse::<u32>().ok());
    let loads = |file: &str| toc.lines().any(|line| line.trim() == file);
    let core = dir
        .join("MarketWatch.lua")
        .symlink_metadata()
        .map_err(|_| repair)?;
    if field("Title") != Some("Forever Market Watch")
        || !matches!(interface, Some(16000..=16999))
        || !loads("MarketData.lua")
        || !loads("PriceHistoryData.lua")
        || !loads("MarketWatch.lua")
        || !core.is_file()
        || redirected(&core)
    {
        return Err(repair);
    }
    *version = Some(
        field("Version")
            .filter(|v| {
                v.strip_prefix("0.6.")
                    .is_some_and(|patch| patch.parse::<u32>().is_ok())
            })
            .ok_or("Install Forever Market Watch 0.6.x for this version of Forever Companion.")?
            .to_owned(),
    );

    if !writable_dir(&dir)
        || (cfg!(unix) && dir.metadata().map_err(|_| denied)?.permissions().readonly())
    {
        return Err(denied);
    }
    for export in [
        "MarketData.lua",
        "PriceHistoryData.lua",
        "MarketHistoryData.lua",
    ] {
        match dir.join(export).symlink_metadata() {
            Ok(meta) if redirected(&meta) || !meta.is_file() => return Err(linked),
            Ok(meta) if meta.permissions().readonly() => return Err(denied),
            Ok(_) => (),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(_) => return Err(denied),
        }
    }
    Ok(())
}

pub fn inspect(path: &Path) -> Candidate {
    let root = edition(path);
    // Wine and Steam often use aliases for prefix parents. Save the resolved
    // location so changing an alias cannot silently switch the selected game.
    #[cfg(unix)]
    let root = if root.is_absolute()
        && !root
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        root.parent()
            .and_then(|p| p.canonicalize().ok())
            .map(|p| p.join(EDITION))
            .unwrap_or(root)
    } else {
        root
    };
    let mut version = None;
    let problem = validate(&root, &mut version).err().map(String::from);
    Candidate {
        path: root.to_string_lossy().into_owned(),
        version,
        valid: problem.is_none(),
        problem,
    }
}

fn add_drive(roots: &mut Vec<PathBuf>, drive: &Path) {
    for folder in ["Program Files (x86)", "Program Files", "Games", ""] {
        roots.push(drive.join(folder).join("World of Warcraft"));
    }
}

fn prefixes(roots: &mut Vec<PathBuf>, parent: &Path) {
    // Search known launcher layouts only. Never walk a user's whole disk.
    for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        for sub in ["drive_c", "pfx/drive_c"] {
            let drive = entry.path().join(sub);
            if drive.is_dir() {
                add_drive(roots, &drive);
            }
        }
    }
}

fn candidates(roots: Vec<PathBuf>) -> Vec<Candidate> {
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();
    for path in roots {
        let root = edition(&path);
        if root
            .symlink_metadata()
            .is_ok_and(|meta| meta.is_dir() && !redirected(&meta))
            && seen.insert(root.canonicalize().unwrap_or_else(|_| root.clone()))
        {
            found.push(inspect(&root));
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

pub fn discover() -> Vec<Candidate> {
    let mut roots = vec![];
    for name in ["ProgramFiles(x86)", "ProgramFiles", "ProgramW6432"] {
        if let Some(path) = env::var_os(name) {
            roots.push(PathBuf::from(path).join("World of Warcraft"));
        }
    }
    #[cfg(windows)]
    add_drive(&mut roots, Path::new(r"C:\"));
    #[cfg(target_os = "macos")]
    roots.push(PathBuf::from("/Applications/World of Warcraft"));
    if let Some(home) = dirs::home_dir() {
        roots.push(home.join("Games/World of Warcraft"));
        roots.push(home.join("World of Warcraft"));
        add_drive(&mut roots, &home.join(".wine/drive_c"));
        for parent in [
            "Games",
            ".local/share/bottles/bottles",
            ".var/app/com.usebottles.bottles/data/bottles/bottles",
            ".local/share/Steam/steamapps/compatdata",
            ".steam/steam/steamapps/compatdata",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/compatdata",
        ] {
            prefixes(&mut roots, &home.join(parent));
        }
    }
    for name in ["WINEPREFIX", "STEAM_COMPAT_DATA_PATH"] {
        if let Some(prefix) = env::var_os(name) {
            let prefix = PathBuf::from(prefix);
            add_drive(&mut roots, &prefix.join("drive_c"));
            add_drive(&mut roots, &prefix.join("pfx/drive_c"));
        }
    }
    // The existing utility's setting is a hint only. It confers no approval.
    if let Some(state) = dirs::state_dir() {
        if let Some(data) = read_small(&state.join("forever-market-watch/settings.json")) {
            if let Ok(config) = serde_json::from_str::<serde_json::Value>(&data) {
                if let Some(path) = config["addons"].as_str() {
                    roots.push(PathBuf::from(path));
                }
            }
        }
    }
    candidates(roots)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOC: &str = "## Interface: 16001\r\n## Title: Forever Market Watch\r\n## Version: 0.6.0\r\nMarketData.lua\r\nPriceHistoryData.lua\r\nMarketWatch.lua\r\n";

    fn fixture(base: &Path) -> PathBuf {
        let root = base.join(EDITION);
        let addon = root.join(ADDON);
        fs::create_dir_all(&addon).unwrap();
        fs::write(
            root.join(".flavor.info"),
            "Product Flavor!STRING:0\r\nwowf\r\n",
        )
        .unwrap();
        fs::write(addon.join("ForeverMarketWatch.toc"), TOC).unwrap();
        fs::write(addon.join("MarketWatch.lua"), "-- test").unwrap();
        root
    }

    #[test]
    fn accepts_custom_browse_locations_without_changing_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = fixture(&temp.path().join("Custom games"));
        let addon = root.join(ADDON);
        let export = addon.join("MarketData.lua");
        fs::write(&export, "last valid data").unwrap();
        let before = addon.metadata().unwrap().modified().unwrap();
        for folder in [
            &root,
            &addon,
            addon.parent().unwrap(),
            root.parent().unwrap(),
        ] {
            let c = inspect(folder);
            assert!(c.valid, "{:?}", c.problem);
            assert_eq!(c.version.as_deref(), Some("0.6.0"));
            assert_eq!(
                addon_path(&c).canonicalize().unwrap(),
                addon.canonicalize().unwrap()
            );
        }
        assert_eq!(addon.metadata().unwrap().modified().unwrap(), before);
        assert_eq!(fs::read_to_string(export).unwrap(), "last valid data");
        assert_eq!(addon.read_dir().unwrap().count(), 3);
    }

    #[test]
    fn wine_and_proton_are_discovered_without_guessing_or_duplicates() {
        let temp = tempfile::tempdir().unwrap();
        let a = fixture(
            &temp
                .path()
                .join("battlenet/drive_c/Program Files (x86)/World of Warcraft"),
        );
        let b = fixture(
            &temp
                .path()
                .join("12345/pfx/drive_c/Games/World of Warcraft"),
        );
        let mut roots = vec![a.join("Interface/AddOns")];
        prefixes(&mut roots, temp.path());
        let list = candidates(roots);
        assert_eq!(list.len(), 2);
        for path in [a, b] {
            assert!(list.iter().any(|c| c.valid
                && Path::new(&c.path).canonicalize().unwrap() == path.canonicalize().unwrap()));
        }
    }

    #[test]
    fn moved_missing_and_wrong_game_require_reselection() {
        let temp = tempfile::tempdir().unwrap();
        let root = fixture(temp.path());
        let retail = temp.path().join("_retail_");
        fs::rename(&root, &retail).unwrap();
        assert!(!inspect(&root).valid);
        assert!(!inspect(&retail).valid);
        fs::rename(retail, &root).unwrap();
        fs::write(root.join(".flavor.info"), "Product Flavor!STRING:0\nwow").unwrap();
        assert!(!inspect(&root).valid);
        fs::remove_file(root.join(".flavor.info")).unwrap();
        assert!(!inspect(&root).valid);
        fixture(temp.path());
        fs::remove_dir_all(root.join(ADDON)).unwrap();
        assert!(inspect(&root)
            .problem
            .unwrap()
            .contains("Install Forever Market Watch"));
        assert!(!root.join(ADDON).exists());
    }

    #[test]
    fn incompatible_addons_are_rejected() {
        let temp = tempfile::tempdir().unwrap();
        let root = fixture(temp.path());
        let toc = root.join(ADDON).join("ForeverMarketWatch.toc");
        for broken in [
            TOC.replace("16001", "11501"),
            TOC.replace("Forever Market Watch", "Other"),
            TOC.replace("MarketData.lua", "Other.lua"),
            TOC.replace("0.6.0", "11.0.0"),
        ] {
            fs::write(&toc, broken).unwrap();
            assert!(!inspect(&root).valid);
        }
        fs::remove_file(toc).unwrap();
        assert!(!inspect(&root).valid);
    }

    #[test]
    fn respects_read_only_exports() {
        let temp = tempfile::tempdir().unwrap();
        let root = fixture(temp.path());
        let file = root.join(ADDON).join("MarketData.lua");
        fs::write(&file, "preserve").unwrap();
        let original = file.metadata().unwrap().permissions();
        let mut readonly = original.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&file, readonly).unwrap();
        assert!(inspect(&root).problem.unwrap().contains("read-only"));
        fs::set_permissions(&file, original).unwrap();
        assert!(inspect(&root).valid);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_read_only_folders_and_redirected_writes() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let temp = tempfile::tempdir().unwrap();
        let root = fixture(temp.path());
        let addon = root.join(ADDON);
        fs::set_permissions(&addon, fs::Permissions::from_mode(0o555)).unwrap();
        assert!(inspect(&root).problem.unwrap().contains("read-only"));
        fs::set_permissions(&addon, fs::Permissions::from_mode(0o755)).unwrap();
        symlink(
            temp.path().join("elsewhere"),
            addon.join("PriceHistoryData.lua"),
        )
        .unwrap();
        assert!(!inspect(&root).valid);
        fs::remove_file(addon.join("PriceHistoryData.lua")).unwrap();
        fs::rename(&addon, temp.path().join("outside")).unwrap();
        symlink(temp.path().join("outside"), &addon).unwrap();
        assert!(!inspect(&root).valid);
    }

    #[cfg(unix)]
    #[test]
    fn switching_a_prefix_alias_does_not_redirect_a_saved_target() {
        use std::os::unix::fs::symlink;
        let temp = tempfile::tempdir().unwrap();
        let initial = fixture(&temp.path().join("a"));
        let other = fixture(&temp.path().join("b"));
        let alias = temp.path().join("current");
        symlink(initial.parent().unwrap(), &alias).unwrap();
        let saved = inspect(&alias);
        assert!(saved.valid);
        fs::remove_file(&alias).unwrap();
        symlink(other.parent().unwrap(), &alias).unwrap();
        assert_eq!(Path::new(&saved.path), initial.canonicalize().unwrap());
        assert_ne!(saved.path, inspect(&alias).path);
    }

    #[test]
    #[ignore = "requires a local Forever installation with Market Watch"]
    fn discover_real_install_read_only() {
        let found = discover();
        assert!(found.iter().any(|c| c.valid), "{found:?}");
    }
}
