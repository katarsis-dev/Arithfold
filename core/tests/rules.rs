use arithfold_core::studio::Studio;
use serde_json::json;
#[test]
fn published_match_keys_never_expand_authority() {
    let root = std::env::temp_dir().join(format!("af-policy-{}", std::process::id()));
    let s = Studio::new(&root).unwrap();
    let id=s.execute(json!({"op":"create","name":"Policy","account":"Bank","entity":"Synthetic","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    for (side, body) in [
        ("B", "10,R1,Shop   North\n11,R2,\n12,R3,"),
        ("L", "20,X1,SHOP north\n11,X2,\n12,R3,"),
    ] {
        let data = format!(
            "amount,ref,note,date,currency\n{}",
            body.lines()
                .map(|l| format!("{l},2026-01-03,USD"))
                .collect::<Vec<_>>()
                .join("\n")
        );
        s.execute(json!({"op":"import","id":id,"name":"test.csv","side":side,"data":data,"sign":1,"namespace":"wire"})).unwrap();
    }
    let publish = |reference, movement, text, auto| {
        s.execute(json!({"op":"publish","id":id,"reference":reference,"movement":movement,"text":text,"auto":auto}))
    };
    assert!(publish(false, false, false, false).is_err());
    assert!(publish(false, true, false, true).is_err());
    let check = |r, m, t, a| {
        publish(r, m, t, a).unwrap();
        s.execute(json!({"op":"preview","id":id})).unwrap()
    };
    assert_eq!(check(false, false, true, false)["review"], 1);
    assert_eq!(check(true, false, false, false)["review"], 1);
    assert_eq!(check(false, true, false, false)["review"], 2);
    let both = check(true, true, true, true);
    assert_eq!(both["automatic"], 1);
    assert_eq!(both["review"], 2);
    let run = s.execute(json!({"op":"run","id":id})).unwrap();
    assert_eq!(run["groups"], both["groups"]);
    publish(true, true, false, false).unwrap();
    let history = s.execute(json!({"op":"groups","id":id,"run":1})).unwrap();
    assert_eq!(history["config"]["text"], true);
    assert_eq!(history["stale"], true);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn published_windows_find_unreferenced_movements_without_posting() {
    let root = std::env::temp_dir().join(format!("af-windows-{}", std::process::id()));
    let s = Studio::new(&root).unwrap();
    let id=s.execute(json!({"op":"create","name":"Windows","account":"Bank","entity":"Synthetic","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    for (side, body) in [
        (
            "B",
            "02,USD,100,A\n2026-01-02,USD,-50,\n2026-01-02,USD,12,X",
        ),
        (
            "L",
            "01,USD,100,A\n2026-01-03,USD,-49.99,\n2026-01-02,USD,12,X",
        ),
    ] {
        s.execute(json!({"op":"import","id":id,"side":side,"name":"data.csv","namespace":"wire","sign":1,"data":format!("date,currency,amount,ref\n2026-01-{body}")})).unwrap();
    }
    let publish = |days: i64, tolerance: &str| {
        s.execute(json!({"op":"publish","id":id,"auto":true,"days":days,"tolerance":tolerance}))
    };
    publish(1, "1").unwrap();
    let result = s.execute(json!({"op":"run","id":id})).unwrap();
    assert_eq!(result["automatic"], 0);
    assert_eq!(result["review"], 3);
    assert_eq!(result["groups"][0]["reason"], "date within window");
    let pair = &result["groups"][1]["pairs"][0];
    assert_eq!(pair["delta"], "-1");
    assert_eq!(pair["proposed"], "-4999");
    assert_eq!(s.execute(json!({"op":"view","id":id})).unwrap()["open"], 6);
    assert!(publish(-1, "1").is_err());
    assert!(publish(0, "1.5").is_err());
    assert!(publish(0, "-1").is_err());
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn draft_and_revert_preserve_history() {
    let root = std::env::temp_dir().join(format!("af-draft-{}", std::process::id()));
    let s = Studio::new(&root).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    let call = |op: &str| s.execute(json!({"id":id,"op":op})).unwrap();
    let before = call("view");
    let draft = s
        .execute(json!({"op":"preview","id":id,"draft":{"auto":false,"days":2}}))
        .unwrap();
    assert_eq!(draft["automatic"], 0);
    assert_eq!(call("view"), before);
    assert_eq!(call("preview")["automatic"], 1);
    assert!(s
        .execute(json!({"op":"run","id":id,"draft":{"auto":true}}))
        .is_err());
    s.execute(json!({"op":"publish","id":id,"auto":false,"days":2}))
        .unwrap();
    assert_eq!(call("run")["automatic"], 0);
    assert!(s
        .execute(json!({"op":"revert","id":id,"version":999}))
        .is_err());
    s.execute(json!({"op":"revert","id":id,"version":1}))
        .unwrap();
    let check = call("preview");
    assert_eq!(check["version"], 3);
    assert_eq!(check["automatic"], 1);
    assert_eq!(call("view")["versions"].as_array().unwrap().len(), 3);
    assert_eq!(call("view")["run"], serde_json::Value::Null);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn scoped_priority_retains_competing_links_and_frozen_evidence() {
    let dir = std::env::temp_dir().join(format!("af-order-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    let mut q = json!({"op":"publish","id":id,"auto":false,"reference":true,"movement":true,"text":false,"steps":["money","reference"],"conditions":{"currency":"USD","minimum_minor":"2500"}});
    let call = |op: &str| s.execute(json!({"op":op,"id":id})).unwrap();
    let before = call("view");
    let draft = s
        .execute(json!({"op":"preview","id":id,"draft":q}))
        .unwrap();
    assert_eq!(before, call("view"));
    assert_eq!(draft["automatic"], 0);
    assert_eq!(draft["groups"][0]["applied"], json!(["money", "reference"]));
    assert_eq!(draft["groups"][1]["pairs"].as_array().unwrap().len(), 2);
    assert_eq!(draft["groups"][2]["reason"], "outside rule scope");
    for (key, bad) in [
        ("steps", json!(["money", "money"])),
        ("steps", json!(["money"])),
        ("steps", json!(["money", "eval()"])),
        ("auto", json!(true)),
        ("conditions", json!({"currency":"USD","minimum_minor":1.1})),
        ("conditions", json!({"currency":"USD","script":"ignore"})),
        ("conditions", json!({"currency":"XYZ"})),
    ] {
        let mut invalid = q.clone();
        invalid[key] = bad;
        assert!(s.execute(invalid).is_err());
    }
    s.execute(q.clone()).unwrap();
    assert_eq!(call("run")["groups"], draft["groups"]);
    q["steps"] = json!(["reference", "money"]);
    s.execute(q).unwrap();
    assert_eq!(call("preview")["groups"][0]["applied"][0], "reference");
    let diff = s
        .execute(json!({"op":"replay","id":id,"version":3,"run":1}))
        .unwrap();
    assert_eq!(diff["changedLegs"], 0);
    assert!(diff["changedRecords"].as_u64().unwrap() > 0);
    s.execute(json!({"op":"revert","id":id,"version":2}))
        .unwrap();
    assert_eq!(call("preview")["groups"], draft["groups"]);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn priority_orders_candidates_instead_of_hiding_competitors() {
    let dir = std::env::temp_dir().join(format!("af-priority-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id=s.execute(json!({"op":"create","name":"Priority","account":"Bank","entity":"Sample","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    for (side, body) in [("B", "100,A"), ("L", "90,A\n2026-01-03,USD,100,B")] {
        s.execute(json!({"op":"import","side":side,"id":id,"sign":1,"name":"test.csv","namespace":"wire","data":format!("date,currency,amount,ref\n2026-01-03,USD,{body}")})).unwrap();
    }
    for (steps, first) in [(["money", "reference"], 3), (["reference", "money"], 2)] {
        let r = s
            .execute(json!({"id":id,"op":"preview","draft":{"auto":true,"steps":steps}}))
            .unwrap();
        assert_eq!(r["automatic"], 0);
        let pairs = r["groups"][0]["pairs"].as_array().unwrap();
        assert_eq!(pairs.len(), 2);
        assert_eq!(pairs[0]["ledger"], first);
        assert_eq!(pairs[0]["matchedBy"], steps[0]);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn note_transform_is_declarative_review_only_and_replayable() {
    let dir = std::env::temp_dir().join(format!("af-transform-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id=s.execute(json!({"op":"create","name":"Notes","account":"Main","entity":"Example","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    for (side, note) in [("B", "Straße ９"), ("L", "STRASSE-9")] {
        s.execute(json!({"op":"import","id":id,"name":"notes.csv","side":side,"sign":1,"data":format!("date,currency,amount,note\n2026-01-02,USD,12,{note}\n2026-01-02,USD,13,---")})).unwrap();
    }
    let mut draft = json!({"op":"publish","id":id,"reference":false,"movement":false,"auto":false,"text":true,"steps":["text"]});
    let preview = |d: &serde_json::Value| s.execute(json!({"op":"preview","id":id,"draft":d}));
    assert_eq!(preview(&draft).unwrap()["review"], 1);
    draft["noteTransform"] = json!("eval()");
    assert!(preview(&draft).is_err());
    draft["noteTransform"] = json!("unicode-alnum-v1");
    let p = preview(&draft).unwrap();
    assert_eq!(p["groups"][0]["ids"], json!([1, 3]));
    assert_eq!(p["review"], 1);
    assert_eq!(p["automatic"], 0);
    s.execute(draft).unwrap();
    let run = s.execute(json!({"op":"run","id":id})).unwrap();
    assert_eq!(p["groups"], run["groups"]);
    let replay = s
        .execute(json!({"op":"replay","id":id,"run":1,"version":2}))
        .unwrap();
    assert_eq!(replay["changedRecords"], 0);
    std::fs::remove_dir_all(dir).unwrap();
}
