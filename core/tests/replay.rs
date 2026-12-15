use arithfold_core::studio::Studio;
use serde_json::json;
#[test]
fn gold28_replay_never_mutates_live_work() {
    let dir = std::env::temp_dir().join(format!("af-replay-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    let op = |name: &str| s.execute(json!({"op":name,"id":id})).unwrap();
    op("run");
    s.execute(json!({"op":"publish","id":id,"auto":false}))
        .unwrap();
    s.execute(
        json!({"op":"correct","id":id,"record":3,"amount":"600","reason":"later correction"}),
    )
    .unwrap();
    let path = dir.join(format!("{}.af", id.as_str().unwrap()));
    let before = std::fs::read(&path).unwrap();
    let q = json!({"op":"replay","id":id,"run":1,"version":2});
    let result = s.execute(q.clone()).unwrap();
    assert_eq!(result, s.execute(q.clone()).unwrap());
    assert_eq!(result["baseline"]["automatic"], 1);
    assert_eq!(result["candidate"]["automatic"], 0);
    assert_eq!(result["candidate"]["residuals"]["B USD"], "8500");
    assert_eq!(result["baseline"]["residuals"]["B USD"], "-1500");
    assert_eq!(result["changedRecords"], 2);
    assert_eq!(result["changes"][0]["before"]["posted"], "10000");
    assert_eq!(result["changes"][0]["after"]["posted"], "0");
    let same = s
        .execute(json!({"op":"replay","id":id,"run":1,"version":1}))
        .unwrap();
    assert_eq!(same["changedRecords"], 0);
    let checks = std::cell::Cell::new(0);
    assert!(s
        .execute_with(q, || {
            checks.set(checks.get() + 1);
            checks.get() > 3
        })
        .is_err());
    assert_eq!(before, std::fs::read(path).unwrap());
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn merged_groups_count_changed_legs_and_new_ambiguity() {
    let dir = std::env::temp_dir().join(format!("af-conflict-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id=s.execute(json!({"op":"create","name":"Replay","account":"Main","entity":"Z","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    for (side, body) in [
        ("B", "1,A,shop"),
        ("L", "1,A,deposit\n2026-01-02,USD,2,B,SHOP"),
    ] {
        s.execute(json!({"op":"import","id":id,"side":side,"name":"items.csv","namespace":"wire","sign":1,"data":format!("date,currency,amount,ref,note\n2026-01-02,USD,{body}")})).unwrap();
    }
    for (op, text) in [("publish", false), ("run", false), ("publish", true)] {
        s.execute(json!({"op":op,"id":id,"auto":true,"text":text}))
            .unwrap();
    }
    let result = s
        .execute(json!({"op":"replay","id":id,"run":1,"version":3}))
        .unwrap();
    assert_eq!(result["changedLegs"], 2);
    assert_eq!(result["changedRecords"], 3);
    assert_eq!(result["newAmbiguousRecords"], 3);
    assert_eq!(result["changedBaselineGroups"], 2);
    assert_eq!(result["changedCandidateGroups"], 1);
    assert_eq!(result["candidate"]["residuals"]["L USD"], "300");
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn reviewed_bank_labels_measure_only_expected_automatic_links() {
    let dir = std::env::temp_dir().join(format!("af-labels-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    s.execute(json!({"op":"run","id":id})).unwrap();
    s.execute(json!({"op":"publish","id":id,"auto":false}))
        .unwrap();
    let path = dir.join(format!("{}.af", id.as_str().unwrap()));
    let before = std::fs::read(&path).unwrap();
    let replay = |labels: &str| {
        s.execute(json!({"op":"replay","id":id,"run":1,"version":2,"labels":labels}))
    };
    let q = replay("1,4\n2,-").unwrap();
    assert_eq!(q["labels"]["count"], 2);
    assert_eq!(q["labels"]["baselineErrors"], 0);
    assert_eq!(q["labels"]["candidateErrors"], 1);
    assert_eq!(q["labels"]["newErrors"], 1);
    assert_eq!(
        q["labels"]["examples"][0],
        json!({"bank":1,"expected":4,"before":4,"after":null})
    );
    assert_eq!(q, replay("2,-\r\n1,4").unwrap());
    let wrong = replay("1,-").unwrap();
    assert_eq!(wrong["labels"]["baselineErrors"], 1);
    assert_eq!(wrong["labels"]["resolved"], 1);
    assert!(replay("").unwrap()["labels"].is_null());
    for bad in [
        "1,99", "4,1", "1,2", "1,-\n1,4", "1,4\n2,4", "1,4,5", "1,+4", "1,0", "1,",
    ] {
        assert!(replay(bad).is_err(), "{bad}");
    }
    assert_eq!(before, std::fs::read(path).unwrap());
    std::fs::remove_dir_all(dir).unwrap();
}
