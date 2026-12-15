use arithfold_core::studio::Studio;
use serde_json::json;
#[test]
fn fixed_fee_is_evidence_not_an_adjustment() {
    let root = std::env::temp_dir().join(format!("fee-rule-{}", std::process::id()));
    let s = Studio::new(&root).unwrap();
    let id = s.execute(json!({"op":"demo","workflow":"payout"})).unwrap();
    for (side, n) in [("S", 1000), ("D", 975)] {
        s.execute(json!({"op":"import","side":side,"id":id,"name":"extra.csv","sign":1,"data":format!("amount,currency,date,ref\n{n},USD,2026-01-05,X")})).unwrap();
    }
    let rule = |minor: &str| json!({"op":"publish","id":id,"auto":false,"fee":{"currency":"USD","minor":minor}});
    let call = |op: &str| s.execute(json!({"op":op,"id":id})).unwrap();
    let before = call("view");
    let draft = s
        .execute(json!({"op":"preview","id":id,"draft":rule("2500")}))
        .unwrap();
    assert_eq!(before, call("view"));
    assert_eq!(draft["groups"][0]["reason"], "supported by fee lines");
    assert_eq!(draft["groups"][2]["reason"], "possible missing fee");
    for bad in ["-1", "0", "2.5", "1e3"] {
        assert!(s.execute(rule(bad)).is_err())
    }
    s.execute(rule("2500")).unwrap();
    let r = call("run");
    assert_eq!(r["automatic"], 0);
    let proof = s
        .execute(json!({"op":"payout_preview","id":id,"run":1,"record":9}))
        .unwrap();
    assert_eq!(proof["variance"], "2500");
    assert_eq!(proof["fees"], "0");
    assert_eq!(proof["expectedFee"], "2500");
    assert!(s.execute(json!({"op":"payout_confirm","id":id,"run":1,"record":9,"expected":proof["checksum"],"reason":"inferred"})).is_err());
    assert_eq!(call("view")["open"], 10);
    let supported = s
        .execute(json!({"op":"payout_preview","id":id,"run":1,"record":7}))
        .unwrap();
    s.execute(json!({"op":"payout_confirm","id":id,"run":1,"record":7,"expected":supported["checksum"],"reason":"fee slip"})).unwrap();
    s.execute(rule("2400")).unwrap();
    let diff = s
        .execute(json!({"op":"replay","id":id,"run":1,"version":3}))
        .unwrap();
    assert!(diff["changedRecords"].as_u64().unwrap() > 0);
    let path = root.join("fee.afbackup");
    s.backup(id.as_str().unwrap(), &path, || false).unwrap();
    s.restore(&path, || false).unwrap();
    std::fs::remove_dir_all(root).unwrap();
}
