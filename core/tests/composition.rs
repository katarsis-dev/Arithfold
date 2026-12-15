use arithfold_core::studio::Studio;
use serde_json::json;
#[test]
fn conflicting_versions_form_one_manual_component() {
    let dir = std::env::temp_dir().join(format!("af-compose-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id=s.execute(json!({"op":"create","name":"Rules","account":"Bank","entity":"Sample","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    for (side, body) in [("B", "100,A\n30,C"), ("L", "90,A\n100,B\n30,C")] {
        let data = body
            .lines()
            .map(|l| format!("2026-01-01,USD,{l}"))
            .collect::<Vec<_>>()
            .join("\n");
        s.execute(json!({"op":"import","side":side,"id":id,"sign":1,"name":"bank.csv","namespace":"wire","data":format!("date,currency,amount,ref\n{data}")})).unwrap();
    }
    for reference in [true, false] {
        s.execute(json!({"op":"publish","id":id,"auto":false,"reference":reference,"movement":!reference})).unwrap();
    }
    let call = |op: &str| s.execute(json!({"op":op,"id":id})).unwrap();
    let before = call("view");
    let draft = json!({"auto":false,"sequence":[2,3]});
    let p = s
        .execute(json!({"id":id,"op":"preview","draft":draft}))
        .unwrap();
    assert_eq!(call("view"), before);
    assert_eq!(p["conflicts"], 1);
    assert_eq!(p["review"], 2);
    assert_eq!(p["groups"][0]["reason"], "rule conflict");
    assert_eq!(p["groups"][0]["ids"], json!([1, 3, 4]));
    assert_eq!(p["groups"][0]["pairs"][0]["ledger"], 3);
    assert_eq!(p["groups"][0]["pairs"][0]["rules"], json!([2]));
    assert_eq!(p["groups"][1]["pairs"][0]["rules"], json!([2, 3]));
    let publish =
        |seq: Vec<i64>| s.execute(json!({"op":"publish","id":id,"auto":false,"sequence":seq}));
    for bad in [vec![], vec![2], vec![2, 2], vec![2, 99]] {
        assert!(publish(bad).is_err())
    }
    assert!(s
        .execute(json!({"op":"publish","id":id,"auto":true,"sequence":[2,3]}))
        .is_err());
    assert_eq!(call("view"), before);
    publish(vec![2, 3]).unwrap();
    let run = call("run");
    assert_eq!(run["groups"], p["groups"]);
    let graph = s
        .execute(json!({"op":"graph","run":1,"id":id,"record":1,"state":"Conflict"}))
        .unwrap();
    assert_eq!(graph["count"], 2);
    assert_eq!(graph["edges"][0]["rules"], json!([2]));
    assert_eq!(call("view")["open"], 5);
    assert!(publish(vec![2, 4]).is_err());
    publish(vec![3, 2]).unwrap();
    assert_eq!(call("preview")["groups"][0]["pairs"][0]["ledger"], 4);
    let replay = |version: i64| {
        s.execute(json!({"op":"replay","id":id,"version":version,"run":1}))
            .unwrap()
    };
    assert_eq!(replay(4)["changedRecords"], 0);
    assert_eq!(replay(5)["changedLegs"], 0);
    assert_eq!(replay(4)["candidate"]["ruleConflicts"], 1);
    s.execute(json!({"op":"revert","id":id,"version":4}))
        .unwrap();
    assert_eq!(call("preview")["groups"], p["groups"]);
    let path = dir.join("workflow.afbackup");
    s.backup(id.as_str().unwrap(), &path, || false).unwrap();
    s.restore(&path, || false).unwrap();
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute(
        "update rules set config=json_set(config,'$.movement',1) where id=2",
        [],
    )
    .unwrap();
    drop(db);
    assert!(
        s.restore(&path, || false).is_err(),
        "a sequence must not replay with a different child policy"
    );
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn date_exclusion_cannot_be_hidden_by_earlier_weighted_evidence() {
    let dir = std::env::temp_dir().join(format!("af-compose-date-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id=s.execute(json!({"op":"create","name":"Exclusion","account":"Bank","entity":"Sample","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    for (day, side) in [(1, "B"), (2, "L")] {
        s.execute(json!({"op":"import","side":side,"id":id,"sign":1,"name":"wire.csv","namespace":"wire","data":format!("date,currency,amount,ref,note\n2026-01-0{day},USD,12,A,Shop")})).unwrap();
    }
    for minimum in [70, 95] {
        s.execute(json!({"op":"publish","id":id,"auto":false,"reference":false,"movement":false,"days":1,"weighted":{"currency":"USD","identifier":40,"party":30,"date":10,"amount":20,"minimum":minimum}})).unwrap();
    }
    for seq in [[2, 3, 1], [1, 2, 3]] {
        let p = s
            .execute(json!({"op":"preview","id":id,"draft":{"sequence":seq,"auto":false}}))
            .unwrap();
        assert_eq!(p["conflicts"], 1);
        let pair = &p["groups"][0]["pairs"][0];
        assert_eq!(pair["proposed"], serde_json::Value::Null);
        for (i, v) in seq.iter().enumerate() {
            let proof = &pair["evidence"][i];
            assert_eq!(proof["version"], *v);
            if *v == 1 {
                assert_eq!(proof["reason"], "date");
                assert!(proof["proposed"].is_null());
            } else {
                assert_eq!(proof["score"]["minimum"], if *v == 2 { 70 } else { 95 });
                assert_eq!(proof["proposed"], "1200");
            }
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn combined_neighborhood_limit_blocks_partial_results() {
    let dir = std::env::temp_dir().join(format!("af-compose-limit-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id=s.execute(json!({"op":"create","name":"Limits","account":"Bank","entity":"Sample","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    let data = (1..=65)
        .map(|i| {
            if i <= 32 {
                format!("2026-01-01,USD,{i},A")
            } else {
                format!("2026-01-01,USD,100,L{i}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    for (side, body) in [("B", "2026-01-01,USD,100,A"), ("L", data.as_str())] {
        s.execute(json!({"op":"import","id":id,"side":side,"sign":1,"name":"neighbors.csv","data":format!("date,currency,amount,ref\n{body}")})).unwrap();
    }
    for reference in [true, false] {
        s.execute(json!({"op":"publish","id":id,"auto":false,"reference":reference,"movement":!reference})).unwrap();
        assert_eq!(
            s.execute(json!({"op":"preview","id":id})).unwrap()["limited"],
            0
        );
    }
    s.execute(json!({"op":"publish","id":id,"auto":false,"sequence":[2,3]}))
        .unwrap();
    let run = s.execute(json!({"op":"run","id":id})).unwrap();
    assert_eq!(run["limited"], 1);
    assert_eq!(run["groups"][0]["members"], 66);
    assert_eq!(run["groups"][0]["pairCount"], 0);
    assert_eq!(s.execute(json!({"op":"view","id":id})).unwrap()["open"], 66);
    std::fs::remove_dir_all(dir).unwrap();
}
