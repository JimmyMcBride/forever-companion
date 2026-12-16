// Expose only the selected installation's validated data to the desktop view.
use crate::{history, market, store::Result, watch};
use serde_json::{json, Value};
use std::path::Path;

pub fn load(addon: &Path) -> Result<Value> {
    let mut data = market::data(addon)?;
    let mut warnings = vec![];
    let groups = watch::load(addon).unwrap_or_else(|e| {
        warnings.push(e);
        vec![]
    });
    let history = history::read(addon).unwrap_or_else(|e| {
        warnings.push(e);
        json!({})
    });
    let mut result = json!({"market":data["market"], "time":data["snapshot"],
        "groups":groups, "warning":warnings.join(" ")});
    result["items"] = data["items"].take();
    result["history"] = history;
    Ok(result)
}

#[test]
fn requires_an_export() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(load(tmp.path()).is_err());
    assert_eq!(tmp.path().read_dir().unwrap().count(), 0);
}
