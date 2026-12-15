use arithfold_core::studio::Studio;
use serde_json::json;
#[test]
fn weighted_currency_window_and_normalized_evidence() {
    let dir = std::env::temp_dir().join(format!("af-weight-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id=s.execute(json!({"op":"create","name":"Scores","account":"Cash","entity":"Sample","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    for (side,body) in [("B","2026-01-01,USD,100,Ｓtraße-7,Acme\n2026-01-01,EUR,100,AB,Acme"),("L","2026-01-02,USD,100.01,STRASSE7,Acma\n2026-01-01,USD,100,Fake,Acma\n2026-01-03,USD,100,STRASSE7,Acme\n2026-01-01,USD,100.02,STRASSE7,Acme\n2026-01-01,EUR,100,AB,Acme")] {s.execute(json!({"op":"import","side":side,"id":id,"sign":1,"namespace":"wire","name":"test.csv","data":format!("date,currency,amount,ref,note\n{body}")})).unwrap();}
    let draft = json!({"auto":false,"reference":false,"movement":false,"text":false,"days":1,"tolerance":"1","weighted":{"identifier":40,"party":30,"date":10,"amount":20,"minimum":90,"currency":"USD"}});
    let call = |op: &str| s.execute(json!({"id":id,"op":op})).unwrap();
    let before = call("view");
    let preview = s
        .execute(json!({"op":"preview","id":id,"draft":draft}))
        .unwrap();
    assert_eq!(before, call("view"));
    assert_eq!(preview["review"], 1);
    assert_eq!(preview["automatic"], 0);
    let pair = &preview["groups"][0]["pairs"][0];
    assert_eq!(pair["ledger"], 3);
    assert_eq!(
        pair["score"],
        json!({"identifier":40,"party":20,"amount":20,"date":10,"total":90,"minimum":90})
    );
    let mut q = draft.clone();
    q["op"] = json!("publish");
    q["id"] = id.clone();
    for (k, bad) in [
        ("minimum", json!(0)),
        ("minimum", json!(101)),
        ("identifier", json!(41)),
        ("party", json!(-1)),
        ("currency", json!("ZZZ")),
        ("expression", json!("eval()")),
    ] {
        let mut invalid = q.clone();
        invalid["weighted"][k] = bad;
        assert!(s.execute(invalid).is_err());
    }
    let mut unsafe_rule = q.clone();
    unsafe_rule["auto"] = json!(true);
    unsafe_rule["reference"] = json!(true);
    unsafe_rule["movement"] = json!(true);
    assert!(s.execute(unsafe_rule).is_err());
    s.execute(q).unwrap();
    let run = call("run");
    assert_eq!(run["groups"], preview["groups"]);
    assert_eq!(call("view")["open"], 7);
    let replay = s
        .execute(json!({"op":"replay","id":id,"run":1,"version":2}))
        .unwrap();
    assert_eq!(replay["changedRecords"], 0);
    let mut strict = draft;
    strict["weighted"]["minimum"] = json!(91);
    assert_eq!(
        s.execute(json!({"op":"preview","id":id,"draft":strict}))
            .unwrap()["review"],
        0
    );
    let exact = call("view");
    assert_eq!(exact["policy"]["weighted"]["minimum"], 90);
    let demo = s.execute(json!({"op":"demo","workflow":"payout"})).unwrap();
    assert!(s.execute(json!({"op":"publish","id":demo,"reference":false,"movement":false,"auto":false,"weighted":strict["weighted"]})).is_err());
    let plain = s.execute(json!({"op":"demo"})).unwrap();
    let prior = s.execute(json!({"op":"run","id":plain})).unwrap();
    assert!(
        prior["groups"][0]["pairs"][0].get("score").is_none(),
        "preserve the original unscored pair shape for historical replay"
    );
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn mapped_counterparty_overrides_memo_even_if_blank() {
    let dir = std::env::temp_dir().join(format!("af-party-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id=s.execute(json!({"op":"create","name":"Party","account":"Bank","entity":"Example","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    for (side, body) in [
        ("B", "100,wire,Blue Ltd\n200,shared,"),
        ("L", "100,deposit,BLUE-LTD\n200,shared,Other"),
    ] {
        let data = body
            .lines()
            .map(|line| format!("2026-01-01,USD,{line}"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut q = json!({"op":"detect","id":id,"name":"party.csv","data":format!("date,currency,amount,note,Counterparty\n{data}"),"side":side,"sign":1});
        let columns = s.execute(q.clone()).unwrap()["columns"].clone();
        assert_eq!(columns["party"], "counterparty");
        q["columns"] = columns;
        q["op"] = json!("import");
        assert_eq!(
            s.execute(q).unwrap()["sample"][0]["party"],
            body.lines().next().unwrap().split(',').next_back().unwrap()
        );
    }
    s.execute(json!({"op":"publish","id":id,"auto":false,"reference":false,"movement":false,"weighted":{"currency":"USD","party":100,"date":0,"amount":0,"identifier":0,"minimum":100}})).unwrap();
    let run = s.execute(json!({"op":"run","id":id})).unwrap();
    assert_eq!(run["review"], 1);
    assert_eq!(run["groups"][0]["pairs"][0]["score"]["party"], 100);
    let evidence = s.execute(json!({"op":"groups","run":1,"id":id})).unwrap();
    assert_eq!(evidence["items"][0]["inputs"][0]["party"], "Blue Ltd");
    let replay = s
        .execute(json!({"op":"replay","run":1,"version":2,"id":id}))
        .unwrap();
    assert_eq!(replay["changedRecords"], 0);
    std::fs::remove_dir_all(dir).unwrap();
}
