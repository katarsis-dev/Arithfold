use arithfold_core::studio::Studio;
use serde_json::json;
#[test]
fn immutable_close_and_carry_forward() {
    let dir = std::env::temp_dir().join(format!("af-close-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    let call = |op: &str| {
        s.execute(json!({"op":op,"id":id,"run":1,"reason":"Month end","snapshot":1,"decision":1}))
    };
    assert!(call("finalize").is_err());
    call("run").unwrap();
    let meta = call("finalize").unwrap();
    assert_eq!(meta["open"], 4);
    assert_eq!(meta["rule"], 1);
    assert!(call("finalize").is_err());
    assert!(call("reverse").is_err());
    assert!(call("correct").is_err());
    let frozen = call("snapshot").unwrap();
    assert_eq!(frozen["meta"], meta);
    assert_eq!(frozen["rows"][0]["allocated"], "10000");
    let csv = call("snapshot_csv").unwrap();
    assert!(csv.as_str().unwrap().contains("10000,10000,0"));
    assert!(s
        .execute(json!({"op":"reopen","run":1,"reason":"","id":id}))
        .is_err());
    call("reopen").unwrap();
    call("reverse").unwrap();
    assert_eq!(call("snapshot").unwrap(), frozen);
    assert_eq!(call("snapshot_csv").unwrap(), csv);
    let newer = call("finalize").unwrap();
    assert_eq!(newer["open"], 6);
    assert_eq!(call("run").unwrap()["automatic"], 0);
    assert!(call("finalize").is_err());
    assert_eq!(call("snapshot").unwrap(), frozen);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn duplicate_opening_rejected_before_approval() {
    let dir = std::env::temp_dir().join(format!("af-overlap-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    for op in ["inspect", "import"] {
        let result=s.execute(json!({"op":op,"id":id,"name":"opening.csv","side":"L","sign":1,"opening":true,"data":"date,currency,amount,ref\n2025-12-01,USD,10,OPEN1\n2025-12-01,USD,10,OPEN1"}));
        assert!(result.unwrap_err().to_string().contains("Opening overlap"));
    }
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn opening_exposure_is_not_period_movement() {
    let dir = std::env::temp_dir().join(format!("af-opening-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    let batch = json!({"op":"import","id":id,"name":"prior.csv","side":"B","sign":1,"opening":true,"asOf":"2025-12-31","data":"date,currency,amount,ref,original\n2025-12-01,USD,40,H1,100\n2025-12-02,USD,2,H2,"});
    s.execute(batch.clone()).unwrap();
    let call = |op: &str| {
        s.execute(json!({"op":op,"id":id,"snapshot":1,"run":1,"reason":"reviewed"}))
            .unwrap()
    };
    let v = call("view");
    assert_eq!(v["totals"][0]["original"], "8500");
    assert_eq!(v["openingTotals"][0]["residual"], "4200");
    assert_eq!(v["rows"][6]["historical"], "10000");
    assert!(v["rows"][7]["historical"].is_null());
    call("run");
    call("finalize");
    let snap = call("snapshot");
    assert_eq!(snap["rows"][6]["asOf"], "2025-12-31");
    assert_eq!(snap["rows"][6]["original"], "4000");
    assert_eq!(snap["rows"][6]["historical"], "10000");
    for op in ["export", "snapshot_csv"] {
        let report = call(op);
        let csv = report.as_str().unwrap();
        assert!(csv.contains("2025-12-31,10000"));
        assert!(csv.contains("2025-12-31,unknown"));
    }
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn altered_snapshot_cannot_be_exported_or_restored() {
    let dir = std::env::temp_dir().join(format!("af-frozen-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    let call =
        |op: &str| s.execute(json!({"op":op,"id":id,"run":1,"reason":"checked","snapshot":1}));
    call("run").unwrap();
    call("finalize").unwrap();
    call("reopen").unwrap();
    let backup = dir.join("saved.afbackup");
    s.backup(id.as_str().unwrap(), &backup, || false).unwrap();
    for file in [&backup, &dir.join(format!("{}.af", id.as_str().unwrap()))] {
        let db = rusqlite::Connection::open(file).unwrap();
        db.execute("update closures set snapshot=json_set(snapshot,'$.rows[0].allocated','500') where id=1",[]).unwrap();
    }
    assert!(call("snapshot_csv").is_err());
    assert!(call("snapshot").is_err());
    assert!(s.restore(&backup, || false).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}
