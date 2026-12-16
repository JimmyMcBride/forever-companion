use crate::{
    market,
    store::{Result, Store},
    watch,
};
use chrono::Timelike;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
};
use tauri_plugin_notification::{NotificationExt, PermissionState};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Alerts {
    pub enabled: bool,
    quiet_start: Option<u32>,
    quiet_end: Option<u32>,
    rules: Vec<Rule>,
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
struct Rule {
    id: u32,
    low: Option<u64>,
    high: Option<u64>,
}
#[derive(Default, Serialize, Deserialize)]
struct Baseline {
    observed: i64,
    price: Option<f64>,
    low: i64,
    high: i64,
}
type Baselines = BTreeMap<u32, Baseline>;

fn permitted(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err("Allow notifications for Forever Companion in system settings and try again.".into())
    }
}

impl Alerts {
    fn quiet(&self, h: u32) -> bool {
        match (self.quiet_start, self.quiet_end) {
            (Some(a), Some(b)) if a < b => h >= a && h < b,
            (Some(a), Some(b)) => h >= a || h < b,
            _ => false,
        }
    }

    fn validate(&self, items: &[(u32, String)]) -> Result<()> {
        if !matches!((self.quiet_start, self.quiet_end), (None, None))
            && !matches!((self.quiet_start,self.quiet_end),(Some(a),Some(b)) if a<24 && b<24 && a!=b)
        {
            return Err("Choose two different hours between 0 and 23.".into());
        }
        let mut seen = HashSet::new();
        for r in &self.rules {
            if r.id == 0
                || !seen.insert(r.id)
                || !items.iter().any(|i| i.0 == r.id)
                || (r.low.is_none() && r.high.is_none())
                || [r.low, r.high]
                    .into_iter()
                    .flatten()
                    .any(|n| n == 0 || n > 999_999_999_999)
                || matches!((r.low,r.high),(Some(a),Some(b)) if a>=b)
            {
                return Err("Check the watched item and its buy and sell thresholds.".into());
            }
        }
        Ok(())
    }

    fn evaluate(
        &self,
        previous: &mut Baselines,
        items: &[(u32, String)],
        data: &serde_json::Value,
        now: i64,
        hour: u32,
    ) -> Vec<String> {
        let mut messages = Vec::new();
        let stamp = data["snapshot"].as_i64().unwrap_or(0);
        if !self.enabled || !(0..=7200).contains(&(now - stamp)) {
            return messages;
        }
        for rule in &self.rules {
            let Some((_, name)) = items.iter().find(|i| i.0 == rule.id) else {
                previous.remove(&rule.id);
                continue;
            };
            let state = previous.entry(rule.id).or_default();
            if state.observed >= stamp {
                continue;
            }
            let price = data["items"][rule.id.to_string()]["ask"]
                .as_f64()
                .filter(|p| *p > 0.);
            let old = state.price;
            state.price = price;
            state.observed = stamp;
            let (Some(old), Some(price)) = (old, price) else {
                continue;
            };
            if self.quiet(hour) {
                continue;
            }
            let (direction, last) = if rule
                .low
                .is_some_and(|v| old > v as f64 && price <= v as f64)
            {
                ("Buy", &mut state.low)
            } else if rule
                .high
                .is_some_and(|v| old < v as f64 && price >= v as f64)
            {
                ("Sell", &mut state.high)
            } else {
                continue;
            };
            if *last > 0 && now - *last < 3600 {
                continue;
            }
            *last = now;
            let copper = price.round() as u64;
            messages.push(format!(
                "{direction} target · {name} at {}g {:02}s {:02}c",
                copper / 10000,
                copper / 100 % 100,
                copper % 100
            ));
        }
        messages
    }
}

pub fn save(
    app: &tauri::AppHandle,
    db: &Store,
    path: &str,
    addon: &Path,
    alerts: Alerts,
) -> Result<()> {
    let items = watch::load(addon)?
        .into_iter()
        .next()
        .map(|g| g.items)
        .unwrap_or_default();
    alerts.validate(&items)?;
    if alerts.enabled {
        request_permission(app)?;
    }
    let key = format!("alerts:{path}");
    let old: Alerts = db.load(&key)?;
    let baseline = format!("baseline:{path}");
    let mut states: Baselines = db.load(&baseline)?;
    states.retain(|id, _| {
        old.enabled
            && alerts.enabled
            && alerts
                .rules
                .iter()
                .any(|r| r.id == *id && old.rules.contains(r))
    });
    if let Ok(data) = market::data(addon) {
        alerts.evaluate(
            &mut states,
            &items,
            &data,
            crate::now(),
            chrono::Local::now().hour(),
        );
    }
    db.put(&baseline, &states)?;
    db.put(&key, &alerts)
}

pub fn check(app: &tauri::AppHandle, db: &Store, path: &str, addon: &Path) -> Result<()> {
    let alerts: Alerts = db.load(&format!("alerts:{path}"))?;
    if !alerts.enabled || alerts.rules.is_empty() {
        return Ok(());
    }
    let items = watch::load(addon)?
        .into_iter()
        .next()
        .map(|g| g.items)
        .unwrap_or_default();
    let key = format!("baseline:{path}");
    let mut states: Baselines = db.load(&key)?;
    let messages = alerts.evaluate(
        &mut states,
        &items,
        &market::data(addon)?,
        crate::now(),
        chrono::Local::now().hour(),
    );
    db.put(&key, &states)?;
    if messages.is_empty() {
        return Ok(());
    }

    let mut body = messages
        .iter()
        .take(4)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    if messages.len() > 4 {
        body.push_str(&format!("\nAnd {} more", messages.len() - 4))
    }
    notify(app, &body)
}

fn notify(app: &tauri::AppHandle, body: &str) -> Result<()> {
    permitted(matches!(
        app.notification().permission_state(),
        Ok(PermissionState::Granted)
    ))?;
    #[cfg(target_os = "linux")]
    let ok = notify_rust::Notification::new()
        .summary("Forever Companion · Hourly market")
        .body(&body.replace('&', "&amp;").replace('<', "&lt;"))
        .show()
        .is_ok();
    #[cfg(not(target_os = "linux"))]
    let ok = app
        .notification()
        .builder()
        .title("Forever Companion · Hourly market")
        .body(body.to_owned())
        .show()
        .is_ok();
    permitted(ok)
}

#[test]
fn crossings_and_suppression() {
    assert!(permitted(false).is_err());
    let mut alerts = Alerts {
        enabled: true,
        quiet_start: Some(22),
        quiet_end: Some(7),
        rules: vec![Rule {
            id: 10,
            low: Some(100),
            high: Some(200),
        }],
    };
    let items = vec![(10, "Ore".into())];
    assert!(alerts.validate(&items).is_ok());
    let mut state = Baselines::new();
    for (stamp, price, hour, expected) in [
        (10000, 150, 10, 0),
        (11000, 100, 10, 1),
        (11000, 100, 10, 0),
        (11500, 110, 11, 0),
        (12000, 90, 11, 0),
        (16000, 240, 23, 0),
        (20000, 99, 12, 1),
        (24000, 200, 12, 1),
    ] {
        let value = serde_json::json!({"snapshot":stamp,"items":{"10":{"ask":price}}});
        assert_eq!(
            alerts
                .evaluate(&mut state, &items, &value, stamp, hour)
                .len(),
            expected
        );
    }
    let old = serde_json::json!({"snapshot":25000,"items":{"10":{"ask":70}}});
    assert!(alerts
        .evaluate(&mut state, &items, &old, 35000, 12)
        .is_empty());
    assert_eq!(state[&10].observed, 24000);
    alerts.enabled = false;
    assert!(alerts
        .evaluate(&mut state, &items, &old, 25000, 12)
        .is_empty());
}

pub fn request_permission(app: &tauri::AppHandle) -> Result<()> {
    permitted(matches!(
        app.notification().request_permission(),
        Ok(PermissionState::Granted)
    ))
}

// None means off. Enabling stores the currently installed timestamp, or zero
// before the first sync. Repeated checks and restarts share this watermark.
fn new_snapshot(db: &Store, path: &str, stamp: i64, now: i64, hour: u32) -> Result<bool> {
    let key = format!("reload:{path}");
    let Some(last) = db.load::<Option<i64>>(&key)? else {
        return Ok(false);
    };
    if stamp <= last || stamp > now {
        return Ok(false);
    }
    db.put(&key, &stamp)?;
    let settings: Alerts = db.load(&format!("alerts:{path}"))?;
    Ok(now - stamp <= 7200 && !settings.quiet(hour))
}

pub fn reload(app: &tauri::AppHandle, db: &Store, path: &str, stamp: i64) -> Result<()> {
    if new_snapshot(db, path, stamp, crate::now(), chrono::Local::now().hour())? {
        notify(app,"New market prices are ready. In WoW, choose Reload UI in Market Watch or type /reload.")?;
    }
    Ok(())
}

#[test]
fn reload_notices_are_opt_in_fresh_and_once_per_installation() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    let check = |t, now, h| new_snapshot(&db, "wow", t, now, h).unwrap();
    assert!(!check(100, 100, 12));
    db.put("reload:wow", &100).unwrap();
    assert!(!check(100, 101, 12));
    assert!(check(200, 201, 12));
    assert!(!check(200, 202, 12));
    assert!(!new_snapshot(&db, "other", 300, 300, 12).unwrap());
    assert!(!check(300, 9000, 12));
    db.put(
        "alerts:wow",
        &Alerts {
            quiet_start: Some(22),
            quiet_end: Some(7),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!check(10000, 10000, 23));
    assert!(!check(10000, 10001, 8));
    db.put("reload:wow", &None::<i64>).unwrap();
    assert!(!check(11000, 11000, 8));
}
