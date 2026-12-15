use arithfold_core::studio::Studio;
use serde_json::json;
#[test]
fn inspect_historical_groups_and_quarantine() {
    let dir = std::env::temp_dir().join(format!("af-evidence-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    let call = |op: &str| s.execute(json!({"op":op,"id":id,"run":1})).unwrap();
    call("run");
    s.execute(json!({"op":"reverse","id":id,"decision":1,"reason":"bank query"}))
        .unwrap();
    let d = call("decisions");
    assert_eq!(d["items"][0]["undo"], 1);
    assert_eq!(d["items"][0]["legs"][0]["value"], "-10000");
    assert_eq!(d["items"][1]["legs"][0]["value"], "10000");
    let mut data = String::from("date,currency,amount,ref\n");
    for i in 0..105 {
        data.push_str(&format!("2026-01-15,USD,1.005,R{i}\n"))
    }
    data.push_str("2026-01-15,USD,12,OK");
    s.execute(json!({"op":"import","id":id,"side":"B","name":"bank.csv","sign":1,"data":data}))
        .unwrap();
    call("run");
    let issues = call("issues");
    assert_eq!(issues["more"], true);
    let tail = s
        .execute(json!({"op":"issues","id":id,"offset":100}))
        .unwrap();
    assert_eq!(tail["items"].as_array().unwrap().len(), 5);
    let raw = s
        .execute(json!({"op":"issue","id":id,"issue":tail["items"][4]["id"]}))
        .unwrap();
    assert_eq!(raw["values"][3], "R104");
    let groups = s
        .execute(json!({"op":"groups","id":id,"run":1,"state":"Automatic"}))
        .unwrap();
    assert_eq!(groups["items"][0]["ids"], json!([1, 4]));
    assert_eq!(groups["items"][0]["inputs"][0]["residual"], "10000");
    assert_eq!(groups["stale"], true);
    assert_eq!(groups["rule"], 1);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn exception_queue_counts_each_record_once() {
    let dir = std::env::temp_dir().join(format!("af-queue-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    s.execute(json!({"op":"run","id":id})).unwrap();
    let queue = |category, status| {
        s.execute(json!({"op":"queue","id":id,"run":1,"category":category,"status":status}))
            .unwrap()
    };
    let all = queue("", "pending");
    assert_eq!(all["count"], 4);
    assert_eq!(all["totals"][0]["gross"], "3500");
    assert_eq!(all["totals"][1]["gross"], "5000");
    assert_eq!(queue("duplicate", "pending")["count"], 3);
    assert_eq!(queue("missing", "pending")["count"], 1);
    for (action, reason) in [("resolve", "timing"), ("note", "confirmed next month")] {
        s.execute(
            json!({"op":"review","id":id,"run":1,"record":3,"action":action,"reason":reason}),
        )
        .unwrap();
    }
    assert_eq!(queue("", "pending")["count"], 3);
    let resolved = queue("missing", "resolve");
    assert_eq!(resolved["items"][0]["residual"], "1000");
    assert_eq!(resolved["items"][0]["latest"], "confirmed next month");
    assert_eq!(resolved["items"][0]["reason"], "timing");
    s.execute(json!({"op":"allocate","id":id,"run":1,"left":2,"right":5,"amount":"-2000","reason":"receipt"})).unwrap();
    let partial = queue("duplicate", "pending");
    assert_eq!(partial["totals"][0]["gross"], "500");
    assert_eq!(partial["totals"][1]["gross"], "3000");
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn graph_splits_reversals_and_unresolved_items_agree_with_ledger() {
    let dir = std::env::temp_dir().join(format!("af-graph-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    s.execute(json!({"op":"run","id":id})).unwrap();
    let graph = |record: i64| {
        s.execute(json!({"op":"graph","id":id,"run":1,"record":record}))
            .unwrap()
    };
    let exact = graph(1);
    assert_eq!(exact["edges"].as_array().unwrap().len(), 1);
    assert_eq!(exact["edges"][0]["state"], "Confirmed");
    assert_eq!(exact["focus"]["residual"], "0");
    assert_eq!(graph(3)["edges"], json!([]));
    let g = graph(2);
    assert_eq!(g["edges"].as_array().unwrap().len(), 2);
    assert_eq!(g["edges"][0]["state"], "Ambiguous");
    for (other, n) in [(5, "-2000"), (6, "-500")] {
        s.execute(json!({"op":"allocate","id":id,"run":1,"left":2,"right":other,"amount":n,"reason":"receipts"})).unwrap();
    }
    assert_eq!(graph(2)["focus"]["residual"], "0");
    s.execute(json!({"op":"reverse","id":id,"decision":2,"reason":"withdrawn"}))
        .unwrap();
    let partial = graph(2);
    assert_eq!(partial["focus"]["allocated"], "-500");
    assert_eq!(partial["focus"]["residual"], "-2000");
    assert_eq!(partial["edges"][0]["state"], "Reversed");
    assert_eq!(partial["edges"][1]["amount"], "-500");
    assert_eq!(graph(6)["focus"]["residual"], "-2000");
    assert_eq!(graph(6)["edges"][0]["bank"], 2);
    let view = s.execute(json!({"op":"view","id":id})).unwrap();
    assert_eq!(partial["focus"]["residual"], view["rows"][1]["residual"]);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn dense_group_pages_do_not_hide_members_or_send_all_pairs() {
    let dir = std::env::temp_dir().join(format!("af-large-graph-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id=s.execute(json!({"op":"create","name":"Dense","entity":"Z","account":"Main","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    for side in ["B", "L"] {
        let raw = format!(
            "date,currency,amount,ref\n{}",
            format!("2026-01-02,USD,10,{side}\n").repeat(64)
        );
        s.execute(
            json!({"op":"import","id":id,"name":"dense.csv","side":side,"sign":1,"data":raw}),
        )
        .unwrap();
    }
    let result = s.execute(json!({"op":"run","id":id})).unwrap();
    assert_eq!(result["groups"][0]["pairCount"], 4096);
    assert_eq!(result["groups"][0]["pairs"].as_array().unwrap().len(), 24);
    let groups = |start| {
        s.execute(json!({"op":"groups","run":1,"id":id,"component":0,"memberOffset":start}))
            .unwrap()
    };
    assert_eq!(
        groups(0)["items"][0]["inputs"].as_array().unwrap().len(),
        24
    );
    let end = groups(120);
    assert_eq!(end["items"][0]["inputs"][7]["id"], 128);
    assert_eq!(end["items"][0]["members"], 128);
    let trace = s
        .execute(json!({"op":"graph","id":id,"record":128,"run":1,"offset":60,"state":"Ambiguous"}))
        .unwrap();
    assert_eq!(trace["count"], 64);
    assert_eq!(trace["edges"].as_array().unwrap().len(), 4);
    assert_eq!(trace["edges"][3]["bank"], 64);
    std::fs::remove_dir_all(dir).unwrap();
}
