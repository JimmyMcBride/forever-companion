// Optional local market history. Keep it independent of watchlist requests.
use crate::market::{self, db_error, MARKET};
use crate::store::Result;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};

const FILE: &str = "MarketHistoryData.lua";
const HOUR: i64 = 3600;
const DAY: i64 = 86400;

fn archive(db: &mut Connection, path: &str, snapshot: &Value) -> Result<Value> {
    let stamp = snapshot["snapshot"]
        .as_i64()
        .ok_or("Missing snapshot time.")?;
    let items = snapshot["items"]
        .as_object()
        .ok_or("Missing market prices.")?;
    let tx = db.transaction().map_err(db_error)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS history_games(id INTEGER PRIMARY KEY, path TEXT UNIQUE);
        CREATE TABLE IF NOT EXISTS market_history(
        game INTEGER, period INTEGER, slot INTEGER, id INTEGER, stamp INTEGER, price REAL,
        PRIMARY KEY(game,period,slot,id)) WITHOUT ROWID",
    )
    .map_err(db_error)?;
    tx.execute(
        "INSERT OR IGNORE INTO history_games(path) VALUES(?1)",
        [path],
    )
    .map_err(db_error)?;
    let game: i64 = tx
        .query_row("SELECT id FROM history_games WHERE path=?1", [path], |r| {
            r.get(0)
        })
        .map_err(db_error)?;
    let mut export = json!({"market":MARKET,"formatVersion":1,"snapshot":stamp});
    for (key, period, limit) in [("hourly", HOUR, 168), ("daily", DAY, 90)] {
        let slot = stamp / period;
        tx.execute(
            "DELETE FROM market_history WHERE game=?1 AND period=?2 AND slot<=?3",
            params![game, period, slot - limit],
        )
        .map_err(db_error)?;
        let mut write = tx
            .prepare(
                "INSERT INTO market_history VALUES(?1,?2,?3,?4,?5,?6)
            ON CONFLICT DO UPDATE SET price=excluded.price,stamp=excluded.stamp
            WHERE excluded.stamp>market_history.stamp",
            )
            .map_err(db_error)?;
        for (id, row) in items {
            if let Some(price) = row["ask"].as_f64().filter(|p| *p > 0.0) {
                write
                    .execute(params![game, period, slot, id, stamp, price])
                    .map_err(db_error)?;
            }
        }
        // Sparse age:price strings avoid millions of Lua tables at login.
        let mut series = BTreeMap::<u32, String>::new();
        let mut query = tx
            .prepare(
                "SELECT id,slot,price FROM market_history
            WHERE game=?1 AND period=?2 AND slot<=?3 ORDER BY slot",
            )
            .map_err(db_error)?;
        let mut rows = query.query(params![game, period, slot]).map_err(db_error)?;
        while let Some(row) = rows.next().map_err(db_error)? {
            use std::fmt::Write;
            let id = row.get::<_, u32>(0).map_err(db_error)?;
            let age = slot - row.get::<_, i64>(1).map_err(db_error)?;
            let price = row.get::<_, f64>(2).map_err(db_error)?;
            write!(series.entry(id).or_default(), "{age}:{price},").unwrap();
        }
        export[key] = json!(series);
    }
    tx.commit().map_err(db_error)?;
    Ok(export)
}

fn publish(addon: &Path, export: &Value) -> Result<()> {
    let file = market::stage(addon, "FMWMarketHistory", export)?;
    market::verify_target(addon)?;
    file.persist(addon.join(FILE))
        .map_err(|_| "Cannot publish market history. Check permissions.")?;
    Ok(())
}

pub fn check(addon: &Path) -> Result<()> {
    market::verify_target(addon)?;
    if !std::fs::read_to_string(addon.join("ForeverMarketWatch.toc"))
        .is_ok_and(|toc| toc.lines().any(|line| line.trim() == FILE))
    {
        return Err(
            "Update Forever Market Watch to 0.6.8 or later for market-wide history.".into(),
        );
    }
    Ok(())
}

pub fn record(addon: &Path, dir: &Path, path: &str) -> Result<()> {
    check(addon)?;
    let data = market::data(addon)?;
    let mut db = market::db(dir)?;
    let export = archive(&mut db, path, &data)?;
    publish(addon, &export)
}

pub fn clear(addon: &Path, dir: &Path, path: &str) -> Result<()> {
    publish(addon, &json!({}))?;
    let db = market::db(dir)?;
    if db.table_exists(None, "market_history").map_err(db_error)? {
        db.execute(
            "DELETE FROM market_history WHERE game=(SELECT id FROM history_games WHERE path=?1)",
            [path],
        )
        .map_err(db_error)?;
        db.execute_batch("VACUUM").map_err(db_error)?;
    }
    Ok(())
}

#[test]
fn market_history_is_sparse_bounded_and_isolated() {
    let mut db = Connection::open_in_memory().unwrap();
    let t = 20000 * DAY;
    let sample =
        |time, price| json!({"snapshot":time,"items":{"123":{"ask":price},"456":{"ask":0}}});
    archive(&mut db, "one", &sample(t, 30)).unwrap();
    archive(&mut db, "one", &sample(t + 100, 40)).unwrap();
    archive(&mut db, "one", &sample(t, 80)).unwrap();
    let next = archive(&mut db, "one", &sample(t + 2 * HOUR, 50)).unwrap();
    assert_eq!(next["hourly"], json!({"123":"2:40,0:50,"}));
    assert_eq!(next["daily"]["123"], "0:50,");
    let other = archive(&mut db, "two", &sample(t + 2 * HOUR, 99)).unwrap();
    assert_eq!(other["hourly"]["123"], "0:99,");
    let week = archive(&mut db, "one", &sample(t + 7 * DAY, 60)).unwrap();
    assert_eq!(week["hourly"]["123"], "166:50,0:60,");
    assert_eq!(week["daily"]["123"], "7:50,0:60,");
    let last = archive(&mut db, "one", &sample(t + 90 * DAY, 70)).unwrap();
    assert_eq!(last["daily"]["123"], "83:60,0:70,");
}

#[test]
fn export_and_clear_leave_watch_history_intact() {
    let dir = tempfile::tempdir().unwrap();
    let addon = market::tests::target(dir.path());
    assert!(check(&addon).is_err());
    let toc = addon.join("ForeverMarketWatch.toc");
    std::fs::write(
        &toc,
        std::fs::read_to_string(&toc)
            .unwrap()
            .replace("0.6.0", "0.6.8")
            + "MarketHistoryData.lua\n",
    )
    .unwrap();
    let mut data = String::from("FMWData = ");
    market::encode(
        &json!({"snapshot":1700000000,"market":MARKET,"items":{"22":{"ask":123}}}),
        &mut data,
    );
    std::fs::write(addon.join("MarketData.lua"), data).unwrap();
    let read = || {
        market::decode(
            &std::fs::read_to_string(addon.join(FILE)).unwrap(),
            "FMWMarketHistory",
        )
        .unwrap()
    };
    record(&addon, dir.path(), "game").unwrap();
    assert_eq!(read()["hourly"]["22"], "0:123,");
    clear(&addon, dir.path(), "game").unwrap();
    assert_eq!(read(), json!({}));
    assert_eq!(
        std::fs::read_to_string(addon.join("PriceHistoryData.lua")).unwrap(),
        "-- preserve"
    );
    let count: i64 = market::db(dir.path())
        .unwrap()
        .query_row("SELECT count(*) FROM market_history", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 0);
}
