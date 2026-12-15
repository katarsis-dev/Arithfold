use arithfold_core::studio::Studio;
use serde_json::json;
#[test]
fn gold19_20_payout_batch_is_review_only_and_reversible() {
    let dir = std::env::temp_dir().join(format!("af-payout-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id=s.execute(json!({"op":"create","name":"Payout","account":"Store","entity":"Synthetic","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    let upload = |role: &str, a: &str, b: &str| {
        s.execute(json!({"id":id,"op":"import","name":format!("{role}.csv"),"side":role,"sign":1,"data":format!("date,currency,amount,ref,note\n2026-01-02,USD,{a},A,{role}\n2026-01-03,USD,{b},B,{role}")}))
    };
    for (role, a, b) in [
        ("S", "1000", "1000"),
        ("F", "25", "25"),
        ("R", "50", "50"),
        ("D", "925", "924"),
    ] {
        assert_eq!(upload(role, a, b).unwrap()["valid"], 2);
    }
    for other in ["B", "I"] {
        assert!(upload(other, "1", "2").is_err())
    }
    let call = |op: &str| {
        s.execute(json!({"op":op,"id":id,"run":1,"reason":"Verified receipt","snapshot":1}))
            .unwrap()
    };
    let run = call("run");
    assert_eq!(run["automatic"], 0);
    assert_eq!(run["review"], 2);
    assert_eq!(run["groups"][0]["proposal"]["total"], "100000");
    assert!(run["groups"][1].get("proposal").is_none());
    assert_eq!(call("view")["payout"], true);
    let preview = |record: i64| {
        s.execute(json!({"op":"payout_preview","id":id,"run":1,"record":record}))
            .unwrap()
    };
    let confirm = |record: i64, expected: &str| {
        s.execute(json!({"op":"payout_confirm","id":id,"run":1,"record":record,"expected":expected,"reason":"Settlement statement"}))
    };
    let bad = preview(8);
    assert_eq!(bad["variance"], "100");
    assert!(confirm(8, bad["checksum"].as_str().unwrap()).is_err());
    let good = preview(7);
    assert_eq!(good["variance"], "0");
    assert_eq!(good["fees"], "2500");
    assert_eq!(good["refunds"], "5000");
    assert_eq!(good["net"], "92500");
    assert!(confirm(7, "wrong").is_err());
    assert_eq!(call("view")["open"], 8);
    assert!(s.execute(json!({"op":"allocate","id":id,"run":1,"left":1,"right":7,"amount":"92500","reason":"bypass"})).is_err());
    let trace = |record| {
        s.execute(json!({"op":"graph","id":id,"record":record,"run":1}))
            .unwrap()
    };
    for record in [1, 3, 5, 7] {
        let g = trace(record);
        assert_eq!(g["proposal"], run["groups"][0]["proposal"]);
        assert_eq!(g["count"], 0);
        assert_eq!(g["focus"]["allocated"], "0");
    }
    assert!(trace(8)["proposal"].is_null());
    let hash = good["checksum"].as_str().unwrap();
    confirm(7, hash).unwrap();
    assert!(confirm(7, hash).is_err());
    assert_eq!(call("view")["open"], 4);
    let graph = s
        .execute(json!({"op":"graph","id":id,"run":1,"record":1}))
        .unwrap();
    assert_eq!(graph["focus"]["allocated"], "100000");
    assert_eq!(graph["edges"][0]["role"], "F");
    assert_eq!(graph["count"], 3);
    call("finalize");
    let snap = call("snapshot");
    for (id, n) in [(1, "100000"), (3, "2500"), (5, "5000"), (7, "92500")] {
        let g = trace(id);
        assert_eq!(g["focus"]["allocated"], n);
        assert_eq!(g["focus"]["residual"], "0");
        assert_eq!(snap["rows"][id - 1]["allocated"], g["focus"]["allocated"]);
    }
    assert_eq!(snap["rows"][0]["allocated"], graph["focus"]["allocated"]);
    call("reopen");
    s.execute(json!({"id":id,"op":"reverse","decision":2,"reason":"Dispute"}))
        .unwrap();
    assert_eq!(call("view")["open"], 8);
    let path = dir.join("payout.afbackup");
    s.backup(id.as_str().unwrap(), &path, || false).unwrap();
    s.restore(&path, || false).unwrap();
    for sql in ["delete from audit where action='payout evidence'", "update audit set details=json_set(details,'$.proof.fees','0') where action='payout evidence'", "update audit set details=json_set(details,'$.decisions[0]',2) where action='payout evidence'"] {
        let damaged=dir.join("altered.afbackup");std::fs::copy(&path,&damaged).unwrap();rusqlite::Connection::open(&damaged).unwrap().execute_batch(sql).unwrap();assert!(s.restore(&damaged,||false).is_err(),"accepted {sql}");
    }
    let demo = s.execute(json!({"op":"demo","workflow":"payout"})).unwrap();
    assert_eq!(
        s.execute(json!({"op":"view","id":demo})).unwrap()["payout"],
        true
    );
    s.execute(json!({"op":"import","id":id,"name":"sales.csv","side":"S","sign":1,"data":"date,currency,amount,ref\n2026-01-04,USD,600,C\n2026-01-04,USD,400,C"})).unwrap();
    s.execute(json!({"op":"import","id":id,"name":"gross.csv","side":"D","sign":1,"data":"date,currency,amount,ref\n2026-01-04,USD,1000,C"})).unwrap();
    call("run");
    let group = s
        .execute(json!({"op":"payout_preview","id":id,"run":2,"record":11}))
        .unwrap();
    let mut q = json!({"op":"payout_confirm","run":2,"id":id,"record":11,"expected":group["checksum"],"reason":"Evidence"});
    assert!(s.execute(q.clone()).is_err());
    q["edges"] =
        json!([{"left":9,"right":11,"amount":"60000"},{"left":10,"right":11,"amount":"39999"}]);
    assert!(s.execute(q.clone()).is_err());
    assert_eq!(call("view")["open"], 11);
    q["edges"][1]["amount"] = json!("40000");
    s.execute(q).unwrap();
    assert_eq!(call("view")["open"], 8);
    let many = "2026-01-05,USD,1,LARGE\n".repeat(9);
    s.execute(json!({"op":"import","id":id,"name":"large.csv","side":"S","sign":1,"data":format!("date,currency,amount,ref\n{many}")})).unwrap();
    s.execute(json!({"op":"import","id":id,"name":"bank.csv","side":"D","sign":1,"data":"date,currency,amount,ref\n2026-01-05,USD,9,LARGE"})).unwrap();
    let result = call("run");
    assert_eq!(result["limited"], 1);
    assert_eq!(result["automatic"], 0);
    let path = dir.join("multi.afbackup");
    s.backup(id.as_str().unwrap(), &path, || false).unwrap();
    s.restore(&path, || false).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}
