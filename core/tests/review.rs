use arithfold_core::studio::Studio;
use serde_json::json;
#[test]
fn bank_review_and_currency_totals() {
    let dir = std::env::temp_dir().join(format!("af-review-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    let op = |name: &str| s.execute(json!({"op":name,"id":id})).unwrap();
    op("run");
    let action = |record: i64, action: &str, reason: &str| {
        s.execute(
            json!({"op":"review","id":id,"record":record,"run":1,"action":action,"reason":reason}),
        )
    };
    assert!(action(3, "resolve", "").is_err());
    assert!(action(999, "resolve", "invalid").is_err());
    action(3, "resolve", "timing item").unwrap();
    action(3, "note", "requested proof").unwrap();
    let view = op("view");
    assert_eq!(view["rows"][2]["review"], "resolve");
    assert_eq!(view["rows"][2]["residual"], "1000");
    assert_eq!(
        view["totals"][0],
        json!({"side":"B","currency":"USD","original":"8500","allocated":"10000","residual":"-1500","open":2,"count":3})
    );
    action(3, "reopen", "new evidence").unwrap();
    action(5, "reject", "duplicate").unwrap();
    assert_eq!(op("view")["rows"][4]["review"], "reject");
    let csv = op("export");
    assert!(csv.as_str().unwrap().contains("10000,10000,0"));
    op("run");
    assert!(action(3, "resolve", "stale").is_err());
    std::fs::remove_dir_all(dir).unwrap();
}
