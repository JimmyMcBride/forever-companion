//! A history tick may start at most one request. Its clock is independent of
//! the hourly snapshot slot and survives sleep, errors and app restarts.
use crate::market::{self, db_error, MARKET};
use crate::watch;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

const DAY: i64 = 86_400;
const FILE: &str = "PriceHistoryData.lua";
const INVALID: &str = "Invalid item history. The previous chart data was kept.";

pub fn read(addon: &Path) -> Result<Value, String> {
    let path = addon.join(FILE);
    if path.is_symlink() {
        return Err("Cannot read linked price history.".into());
    }
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(json!({})),
        Err(_) => return Err("Cannot read PriceHistoryData.lua. Check permissions.".into()),
    };
    let mut data = market::decode(&market::read_small(file)?, "FMWPriceHistory").ok_or(INVALID)?;
    if data.get("formatVersion").is_some()
        && (data["formatVersion"] != 1 || data["market"] != MARKET)
        || data.get("market").is_some() && data["market"] != MARKET
    {
        return Err("Unsupported market or version in the history file.".into());
    }
    let rows = data.as_object_mut().ok_or(INVALID)?;
    rows.remove("formatVersion");
    rows.remove("market");
    for (id, row) in rows {
        if !market::valid_id(id) || !row.is_object() {
            return Err(INVALID.into());
        }
        // Lua spells both an empty map and an empty sequence as {}.
        for series in ["hourly", "daily"] {
            if row[series].is_null() || row[series] == json!({}) {
                row[series] = json!([]);
            }
            for point in row[series].as_array().ok_or(INVALID)? {
                if point[0].as_i64().is_none_or(|t| t <= 0)
                    || point[1].as_f64().is_none_or(|p| p <= 0.0)
                {
                    return Err(INVALID.into());
                }
            }
        }
    }
    Ok(data)
}

fn normalize(raw: &Value, id: u32, observed: i64) -> Result<Value, String> {
    if raw["house"]["key"] != "us-2-111"
        || !(raw["item"]["id"] == id
            || raw["item"]["id"]
                .as_str()
                .and_then(|v| v.parse::<u32>().ok())
                == Some(id))
    {
        return Err("Item history belongs to a different item or market.".into());
    }
    let series = &raw["series"];
    let stamps = series["t"].as_array().ok_or(INVALID)?;
    let asks = series["ask"].as_array().ok_or(INVALID)?;
    if stamps.len() != asks.len() {
        return Err(INVALID.into());
    }
    let point = |stamp: &Value, price: &Value, minimum: i64| {
        let t = stamp.as_i64()? / 1000;
        ((minimum..=observed).contains(&t) && price.as_f64().is_some_and(|n| n > 0.0))
            .then(|| json!([t, price]))
    };
    let hourly: Vec<_> = stamps
        .iter()
        .zip(asks)
        .filter_map(|(t, p)| point(t, p, observed - 7 * DAY))
        .collect();
    let mut daily = Vec::new();
    let closes = &raw["daily"];
    if !closes.is_null() {
        let fields = closes["f"].as_array().ok_or(INVALID)?;
        let date = fields.iter().position(|s| s == "d").ok_or(INVALID)?;
        let close = fields.iter().position(|s| s == "close").ok_or(INVALID)?;
        for row in closes["rows"].as_array().ok_or(INVALID)? {
            if let Some(value) = point(&row[date], &row[close], (observed / DAY - 89) * DAY) {
                daily.push(value);
            }
        }
    }
    Ok(json!({"hourly":hourly,"daily":daily}))
}

// Retain known points through sparse responses. Absent observations must not
// become zero quotes. Keep a maximum of one quote per provider time bucket.
fn merge(previous: &Value, update: &Value, observed: i64) -> Value {
    let mut result = json!({});
    for (key, interval, start) in [
        ("hourly", 3600, observed - 7 * DAY),
        ("daily", DAY, (observed / DAY - 89) * DAY),
    ] {
        let mut points = BTreeMap::new();
        for row in [previous, update] {
            for point in row[key].as_array().into_iter().flatten() {
                if let Some(t) = point[0].as_i64().filter(|t| (start..=observed).contains(t)) {
                    points.insert(t / interval, point);
                }
            }
        }
        result[key] = Value::Array(points.into_values().cloned().collect());
    }
    result
}

fn reserve(db: &mut Connection, ids: &BTreeSet<u32>, now: i64) -> rusqlite::Result<Option<u32>> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS item_history(
        id INTEGER PRIMARY KEY, attempted INTEGER, fetched INTEGER, points TEXT)",
    )?;
    let last: Option<i64> =
        tx.query_row("SELECT MAX(attempted) FROM item_history", [], |r| r.get(0))?;
    let mut selected = None;
    if last.is_none_or(|t| now - t >= 10) {
        let mut stmt = tx.prepare("SELECT attempted,fetched FROM item_history WHERE id=?1")?;
        for &id in ids {
            let times: Option<(i64, Option<i64>)> = stmt
                .query_row([id], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            if times.is_none_or(|(attempt, fetched)| {
                now - attempt >= 3600 && fetched.is_none_or(|t| now - t >= DAY)
            }) {
                tx.execute(
                    "INSERT INTO item_history(id,attempted) VALUES(?1,?2)
                    ON CONFLICT(id) DO UPDATE SET attempted=excluded.attempted",
                    params![id, now],
                )?;
                selected = Some(id);
                break;
            }
        }
    }
    tx.commit()?;
    Ok(selected)
}

fn cache(db: &Connection, id: u32) -> Result<Value, String> {
    let text: Option<String> = db
        .query_row(
            "SELECT points FROM item_history WHERE id=?1 AND points IS NOT NULL",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?;
    text.map(|body| serde_json::from_str(&body).map_err(|_| INVALID.into()))
        .unwrap_or(Ok(Value::Null))
}

fn refresh(
    db: &mut Connection,
    addon: &Path,
    ids: &BTreeSet<u32>,
    now: i64,
    observed: i64,
    fetch: impl FnOnce(u32) -> Result<Option<Value>, String>,
) -> Result<(), String> {
    let prior = read(addon)?;
    if let Some(id) = reserve(db, ids, now).map_err(db_error)? {
        let data = fetch(id)?
            .map(|raw| normalize(&raw, id, observed))
            .transpose()?;
        // A 404 consumes the daily slot but does not invalidate known data.
        let known = merge(&prior[id.to_string()], &cache(db, id)?, observed);
        let next = merge(&known, &data.unwrap_or(Value::Null), observed);
        db.execute(
            "UPDATE item_history SET fetched=?2,points=?3 WHERE id=?1",
            params![id, now, next.to_string()],
        )
        .map_err(db_error)?;
    }
    let mut export = json!({});
    for &id in ids {
        let key = id.to_string();
        let entries = merge(&prior[&key], &cache(db, id)?, observed);
        if ["hourly", "daily"]
            .iter()
            .any(|k| entries[*k].as_array().is_some_and(|a| !a.is_empty()))
        {
            export[key] = entries;
        }
    }
    if export == prior {
        return Ok(());
    }
    export["market"] = json!(MARKET);
    export["formatVersion"] = json!(1);
    let file = market::stage(addon, "FMWPriceHistory", &export)?;
    if read(addon)? != prior {
        return Err("The history file changed during sync. Try again shortly.".into());
    }
    market::verify_target(addon)?;
    file.persist(addon.join(FILE))
        .map_err(|_| "Cannot publish price history. Check write permissions.")?;
    Ok(())
}

pub fn tick(addon: &Path, dir: &Path, now: i64, observed: i64) -> Result<(), String> {
    if observed <= 0 || observed > now || now - observed > 7200 || market::legacy_active() {
        return Ok(());
    }
    // Keep the inter-request gap during a handoff from the legacy worker.
    if market::legacy_dir()
        .and_then(|p| p.join("item_history.json").metadata().ok())
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age.as_secs() < 10)
    {
        return Ok(());
    }
    market::verify_target(addon)?;
    let groups = watch::load(addon)?;
    // A missing save is distinct from an explicitly empty list.
    let Some(all) = groups.first() else {
        return Ok(());
    };
    let ids = all
        .items
        .iter()
        .filter_map(|(id, _)| (*id > 0).then_some(*id))
        .collect();
    let mut db = market::db(dir)?;
    refresh(&mut db, addon, &ids, now, observed, |id| {
        let url = format!("{}/item/{id}?hours=168&v={observed}000", market::ENDPOINT);
        let response = market::request(&url, 10)?;
        if market::legacy_active() {
            return Err(
                "The previous Market Watch worker has resumed. History updates are on hold.".into(),
            );
        }
        Ok(response)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 100 * DAY;
    fn fixture(id: u32) -> Value {
        json!({"item":{"id":id},"house":{"key":"us-2-111"},
            "series":{"t":[(NOW-8*DAY)*1000,(NOW-3600)*1000,NOW*1000,(NOW+1)*1000],"ask":[99,100,110,180]},
            "daily":{"f":["close","d"],"rows":[[90,(NOW-5*DAY)*1000],[20,(NOW-90*DAY)*1000]]}})
    }

    #[test]
    fn filters_future_gaps_and_mismatches() {
        let mut series = fixture(42);
        let rows = normalize(&series, 42, NOW).unwrap();
        assert_eq!(rows["hourly"], json!([[NOW - 3600, 100], [NOW, 110]]));
        assert_eq!(rows["daily"], json!([[NOW - 5 * DAY, 90]]));
        assert!(normalize(&series, 41, NOW).is_err());
        series["series"]["ask"] = json!([42]);
        assert!(normalize(&series, 42, NOW).is_err());
        let mut other = fixture(42);
        other["house"]["key"] = json!("eu-2-111");
        assert!(normalize(&other, 42, NOW).is_err());
    }

    #[test]
    fn paced_history_survives_restart_offline_and_interrupted_publish() {
        let dir = tempfile::tempdir().unwrap();
        let addon = market::tests::target(dir.path());
        let path = addon.join(FILE);
        fs::write(&path, "FMWPriceHistory = {}").unwrap();
        let ids = BTreeSet::from([10, 20]);
        let mut db = market::db(dir.path()).unwrap();
        refresh(&mut db, &addon, &ids, NOW, NOW, |id| {
            assert_eq!(id, 10);
            Ok(Some(fixture(id)))
        })
        .unwrap();
        let good = fs::read(&path).unwrap();
        assert_eq!(read(&addon).unwrap()["10"]["hourly"][1][1], 110);
        drop(db);
        let mut db = market::db(dir.path()).unwrap();
        refresh(&mut db, &addon, &ids, NOW + 9, NOW, |_| panic!("too soon")).unwrap();
        assert!(refresh(&mut db, &addon, &ids, NOW + 10, NOW, |id| {
            assert_eq!(id, 20);
            Err("offline".into())
        })
        .is_err());
        assert_eq!(fs::read(&path).unwrap(), good);
        refresh(&mut db, &addon, &ids, NOW + 3609, NOW, |_| {
            panic!("retry too soon")
        })
        .unwrap();
        assert!(refresh(&mut db, &addon, &ids, NOW + 3610, NOW, |id| {
            assert_eq!(id, 20);
            fs::rename(addon.join("ForeverMarketWatch.toc"), addon.join("moved")).unwrap();
            Ok(Some(fixture(id)))
        })
        .is_err());
        assert_eq!(fs::read(&path).unwrap(), good);
        fs::rename(addon.join("moved"), addon.join("ForeverMarketWatch.toc")).unwrap();
        refresh(&mut db, &addon, &ids, NOW + 3611, NOW, |_| {
            panic!("cached response")
        })
        .unwrap();
        assert_eq!(read(&addon).unwrap()["20"]["daily"][0][1], 90);
        refresh(
            &mut db,
            &addon,
            &BTreeSet::from([10]),
            NOW + 3620,
            NOW,
            |_| panic!("fresh"),
        )
        .unwrap();
        assert!(read(&addon).unwrap().get("20").is_none());
        refresh(&mut db, &addon, &BTreeSet::new(), NOW + 3625, NOW, |_| {
            panic!("no watches")
        })
        .unwrap();
        assert_eq!(read(&addon).unwrap(), json!({}));
        refresh(&mut db, &addon, &ids, NOW + DAY, NOW + DAY, |id| {
            assert_eq!(id, 10);
            Ok(None)
        })
        .unwrap();
        assert!(read(&addon).unwrap()["10"]["daily"].is_array());
        refresh(&mut db, &addon, &ids, NOW + DAY + 10, NOW + DAY, |_| {
            panic!("404 cooldown")
        })
        .unwrap();
    }

    #[test]
    fn invalid_history_survives_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let addon = market::tests::target(dir.path());
        let path = addon.join(FILE);
        let mut db = Connection::open_in_memory().unwrap();
        for invalid in [
            "FMWPriceHistory = {market=\"Another\"}",
            "FMWPriceHistory = {formatVersion=2}",
            "FMWPriceHistory = run()",
        ] {
            fs::write(&path, invalid).unwrap();
            assert!(refresh(
                &mut db,
                &addon,
                &BTreeSet::from([10]),
                NOW,
                NOW,
                |_| panic!("invalid target")
            )
            .is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
        }
    }
}
