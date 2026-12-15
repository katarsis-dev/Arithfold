use arithfold_core::studio::Studio;
use serde_json::json;
#[test]
fn correction_preserves_source_and_invalidates_run() {
    let dir = std::env::temp_dir().join(format!("af-corr-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    let op = |name: &str| s.execute(json!({"op":name,"id":id})).unwrap();
    op("run");
    let correct = |record: i64, amount: &str| {
        s.execute(json!({"op":"correct","id":id,"record":record,"amount":amount,"reason":"bank correction"}))
    };
    assert!(correct(1, "99.99").is_err());
    assert!(correct(3, "9.999").is_err());
    assert_eq!(op("view")["run"], 1);
    correct(3, "9.50").unwrap();
    let v = op("view");
    assert!(v["run"].is_null());
    assert_eq!(v["rows"][2]["residual"], "950");
    let inspect = s
        .execute(json!({"op":"record","record":3,"id":id}))
        .unwrap();
    assert_eq!(inspect["values"][2], "10");
    assert_eq!(inspect["corrections"][0]["prior"], "1000");
    let q = json!({"op":"view","id":id,"side":"L","sort":"amount","descending":true});
    let sorted = s.execute(q).unwrap();
    assert_eq!(sorted["rows"].as_array().unwrap().len(), 3);
    assert_eq!(sorted["rows"][0]["id"], 4);
    let page = s
        .execute(json!({"op":"page","id":id,"side":"L","sort":"amount","descending":true}))
        .unwrap();
    assert_eq!(page, json!({"rows":sorted["rows"],"more":sorted["more"]}));
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn exact_currency_amount_and_date_filters() {
    let dir = std::env::temp_dir().join(format!("af-filter-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id=s.execute(json!({"op":"create","name":"Explorer","entity":"Synthetic","account":"Main","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    s.execute(json!({"op":"import","id":id,"side":"B","name":"test.csv","sign":1,"data":"date,amount,currency\n2026-01-03,-9.50,USD\n2026-01-04,-9.50,USD\n2026-01-04,-9.51,USD\n2026-01-04,-9.50,EUR\n2026-01-04,-9.49,USD"})).unwrap();
    let mut q = json!({"op":"page","id":id,"currency":"USD","fromDate":"2026-01-04","toDate":"2026-01-04","minimum":"-9.50","maximum":"-9.50"});
    let out = s.execute(q.clone()).unwrap();
    assert_eq!(out["rows"].as_array().unwrap().len(), 1);
    assert_eq!(out["rows"][0]["id"], 2);
    for (key, value) in [
        ("currency", ""),
        ("currency", "JPY"),
        ("fromDate", "2026-01-05"),
        ("toDate", "2026-02-30"),
        ("maximum", "-10"),
        ("minimum", "-9.501"),
    ] {
        let mut bad = q.clone();
        bad[key] = json!(value);
        assert!(s.execute(bad).is_err());
    }
    q["op"] = json!("view");
    assert_eq!(s.execute(q).unwrap()["rows"], out["rows"]);
    std::fs::remove_dir_all(dir).unwrap();
}
