use arithfold_core::studio::Studio;
use serde_json::json;
#[test]
fn connected_split_is_atomic_and_reversible() {
    let dir = std::env::temp_dir().join(format!("af-split-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id=s.execute(json!({"op":"create","name":"Split","entity":"Synthetic","account":"Main","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    for (side, body) in [
        ("B", "60,A\n2026-01-01,USD,40,B"),
        ("L", "50,C\n2026-01-01,USD,50,D"),
    ] {
        s.execute(json!({"op":"import","id":id,"name":"items.csv","sign":1,"side":side,"data":format!("date,currency,amount,ref\n2026-01-01,USD,{body}")})).unwrap();
    }
    let op = |name: &str| s.execute(json!({"op":name,"id":id})).unwrap();
    op("run");
    let before = op("view");
    let edge = |left: i64, right: i64, n: &str| json!({"left":left,"right":right,"amount":n});
    let post = |edges: Vec<serde_json::Value>| {
        s.execute(
            json!({"op":"allocate","run":1,"id":id,"edges":edges,"reason":"verified remittance"}),
        )
    };
    for bad in [
        vec![edge(1, 3, "5000"), edge(1, 4, "1001")],
        vec![edge(1, 3, "1"), edge(2, 4, "2")],
        vec![edge(1, 3, "1"), edge(1, 3, "2")],
        vec![],
    ] {
        assert!(post(bad).is_err());
        assert_eq!(op("view"), before);
    }
    let keys = post(vec![
        edge(1, 3, "5000"),
        edge(1, 4, "1000"),
        edge(2, 4, "4000"),
    ])
    .unwrap();
    assert_eq!(keys, json!([1, 2, 3]));
    assert_eq!(op("view")["open"], 0);
    let preview = || s.execute(json!({"op":"reversal_preview","decision":2,"id":id}));
    let impact = preview().unwrap();
    assert_eq!(impact["decisions"], keys);
    assert_eq!(impact["records"][0]["after"], "6000");
    assert_eq!(impact["records"][3]["after"], "5000");
    assert_eq!(op("view")["open"], 0);
    assert!(s
        .execute(
            json!({"op":"reverse","decision":2,"id":id,"expected":"wrong","reason":"outdated"})
        )
        .is_err());
    let undo = |decision: i64| {
        s.execute(json!({"op":"reverse","id":id,"decision":decision,"reason":"full group dispute"}))
    };
    assert_eq!(undo(2).unwrap(), json!([4, 5, 6]));
    assert!(preview().is_err());
    assert!(undo(1).is_err());
    assert_eq!(op("view")["open"], 4);
    assert_eq!(op("decisions")["items"].as_array().unwrap().len(), 6);
    let backup = dir.join("split.afbackup");
    s.backup(id.as_str().unwrap(), &backup, || false).unwrap();
    s.restore(&backup, || false).unwrap();
    for sql in ["delete from audit where action='split confirmation'","update audit set details=json_set(details,'$.decisions[2]',2) where action='split confirmation'","delete from audit where action='split reversal'"]{
      let bad=dir.join("corrupt.afbackup");std::fs::copy(&backup,&bad).unwrap();rusqlite::Connection::open(&bad).unwrap().execute_batch(sql).unwrap();assert!(s.restore(&bad,||false).is_err(),"accepted {sql}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn bounded_group_search_reports_alternatives_and_limits() {
    let dir = std::env::temp_dir().join(format!("af-search-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id=s.execute(json!({"op":"create","name":"Search","entity":"Synthetic","account":"Main","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    for (side, body) in [
        ("B", "20,A\n2026-01-01,USD,30,A\n2026-01-01,USD,50,A"),
        ("L", "50,A"),
    ] {
        let raw = format!(
            "date,currency,amount,ref\n2026-01-01,USD,{body}\n{}{}",
            format!("2026-01-02,USD,-1,{side}\n").repeat(10),
            format!("2026-01-03,USD,1,{side}\n").repeat(if side == "B" { 65 } else { 1 })
        );
        s.execute(
            json!({"op":"import","id":id,"name":"items.csv","sign":1,"side":side,"data":raw}),
        )
        .unwrap();
    }
    s.execute(json!({"op":"run","id":id})).unwrap();
    let query = |record| json!({"op":"combinations","id":id,"run":1,"record":record,"by":"day"});
    let search = |r| s.execute(query(r)).unwrap();
    let before = s.execute(json!({"op":"view","id":id})).unwrap();
    let groups = search(79);
    assert_eq!(groups["states"], 7);
    assert_eq!(groups["count"], 2);
    assert_eq!(groups["items"][0]["left"], json!([3]));
    assert_eq!(groups["items"][1]["left"], json!([1, 2]));
    assert_eq!(groups["items"][1]["total"], "5000");
    let dense = search(4);
    assert_eq!(dense["states"], 100000);
    assert_eq!(dense["status"], "LIMITED");
    assert_eq!(dense, search(4));
    assert_eq!(dense["items"].as_array().unwrap().len(), 25);
    assert_eq!(search(14)["reason"], "neighbor limit");
    assert!(s.execute_with(query(4), || true).is_err());
    assert_eq!(s.execute(json!({"op":"view","id":id})).unwrap(), before);
    std::fs::remove_dir_all(dir).unwrap();
}
