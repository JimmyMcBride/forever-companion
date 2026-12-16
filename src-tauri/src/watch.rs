//! Read only the versioned watchlist bridge, never the rest of the Lua program.
use serde::Serialize;
use std::{
    fs,
    io::{BufRead, BufReader, Read},
    path::Path,
};

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    pub items: Vec<(u32, String)>,
}

const INVALID: &str = "Invalid Market Watch watchlist. Save it with /reload and try again.";
const AMBIGUOUS: &str = "Multiple WoW accounts have different watchlists. No account was selected.";

fn name(hex: &str) -> Option<String> {
    if hex.is_empty() || hex.len() > 1024 || !hex.len().is_multiple_of(2) || !hex.is_ascii() {
        return None;
    }
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let value = String::from_utf8(bytes).ok()?;
    (!value.chars().any(char::is_control)).then_some(value)
}

fn decode(payload: &str) -> Option<Vec<Group>> {
    if !payload
        .bytes()
        .all(|b| b.is_ascii_hexdigit() || matches!(b, b'|' | b',' | b';'))
    {
        return None;
    }
    let (items, groups) = payload.strip_prefix("1|")?.split_once('|')?;
    let mut all = Group {
        name: "All Watched".into(),
        items: Vec::new(),
    };
    if !items.is_empty() {
        for entry in items.split(';') {
            let (id, hex) = entry.split_once(',')?;
            let id = id.parse::<u32>().ok().filter(|n| *n <= i32::MAX as u32)?;
            all.items.push((id, name(hex)?));
        }
    }
    let mut lists = vec![all];
    let mut remaining = 4 * 1024 * 1024usize;
    if !groups.is_empty() {
        for group in groups.split(';') {
            let mut parts = group.split(',');
            let mut list = Group {
                name: name(parts.next()?)?,
                items: Vec::new(),
            };
            for pos in parts {
                let index = pos.parse::<usize>().ok()?.checked_sub(1)?;
                let item = lists[0].items.get(index)?;
                remaining = remaining.checked_sub(item.1.len())?;
                list.items.push(item.clone());
            }
            lists.push(list);
        }
    }
    Some(lists)
}

fn payload(file: fs::File) -> Result<Option<String>, String> {
    // FMWPrices and FMWLocalHistory can make the entire save substantially
    // larger than the 256 KiB bridge limit. Scan lines with bounded memory.
    const MAX: u64 = 256 * 1024;
    let mut input = BufReader::new(file);
    let mut line = Vec::new();
    let mut found = None;
    loop {
        line.clear();
        let n = input
            .by_ref()
            .take(MAX + 1)
            .read_until(b'\n', &mut line)
            .map_err(|_| INVALID)?;
        if n == 0 {
            break;
        }
        let is_watch = line.trim_ascii_start().starts_with(b"FMWWatchlist");
        if n as u64 > MAX {
            if is_watch {
                return Err(INVALID.into());
            }
            if !line.ends_with(b"\n") {
                input.skip_until(b'\n').map_err(|_| INVALID)?;
            }
            continue;
        }
        if !is_watch {
            continue;
        }
        let text = std::str::from_utf8(&line).map_err(|_| INVALID)?;
        let Some((key, rhs)) = text.split_once('=') else {
            return Err(INVALID.into());
        };
        if key.trim() != "FMWWatchlist" {
            continue;
        }
        let value = rhs
            .trim()
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .ok_or(INVALID)?;
        if found.replace(value.to_owned()).is_some() {
            return Err(INVALID.into());
        }
    }
    Ok(found)
}

pub fn load(addon: &Path) -> Result<Vec<Group>, String> {
    let root = addon.ancestors().nth(3).ok_or(INVALID)?.join("WTF/Account");
    let accounts = match fs::read_dir(root) {
        Ok(it) => it,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err("Cannot read account saves. Check folder permissions.".into()),
    };
    let mut found = None;
    for entry in accounts {
        let entry = entry.map_err(|_| INVALID)?;
        if !entry.file_type().map_err(|_| INVALID)?.is_dir() {
            continue;
        }
        let saves = entry.path().join("SavedVariables");
        let path = saves.join("ForeverMarketWatch.lua");
        if saves.is_symlink() || path.is_symlink() {
            return Err("Cannot read linked account saves.".into());
        }
        let file = match fs::File::open(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err("Cannot read the Market Watch save. Check permissions.".into()),
        };
        if let Some(value) = payload(file)? {
            if found.as_ref().is_some_and(|prior| *prior != value) {
                return Err(AMBIGUOUS.into());
            }
            found = Some(value);
        }
    }
    match found {
        Some(value) => decode(&value).ok_or_else(|| INVALID.into()),
        None => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_bridge_after_large_price_history_and_refuses_ambiguous_saves() {
        let d = tempfile::tempdir().unwrap();
        let addon = d.path().join("Interface/AddOns/ForeverMarketWatch");
        assert!(load(&addon).unwrap().is_empty());
        let account = d.path().join("WTF/Account/one/SavedVariables");
        fs::create_dir_all(&account).unwrap();
        fs::write(
            account.join("ForeverMarketWatch.lua"),
            format!(
                "{}\nFMWWatchlist = \"1|5,4f7265;0,48c3a9|42,2,1\"\n",
                "x".repeat(300_000)
            ),
        )
        .unwrap();
        let lists = load(&addon).unwrap();
        assert_eq!(lists[0].items[0], (5, "Ore".into()));
        assert_eq!(lists[1].name, "B");
        assert_eq!(lists[1].items[0], (0, "Hé".into()));
        let other = d.path().join("WTF/Account/two/SavedVariables");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("ForeverMarketWatch.lua"), "FMWWatchlist=\"1||\"").unwrap();
        assert_eq!(load(&addon).unwrap_err(), AMBIGUOUS);
    }

    #[test]
    fn rejects_malformed_or_unknown_bridges() {
        assert_eq!(decode("1||").unwrap().len(), 1);
        for invalid in [
            "2||",
            "1|42,6|",
            "1|1,78|6a,0",
            "1|2,77|6b,2",
            "1|2147483648,78|",
            "1|4,ff|",
        ] {
            assert!(decode(invalid).is_none());
        }
    }
}
