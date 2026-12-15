use arithfold_core::studio::Studio;
use serde_json::json;
#[test]
fn bank_journey() {
    let dir = std::env::temp_dir().join(format!("af-test-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let studio = Studio::new(&dir).unwrap();
    let id = studio.execute(json!({"op":"demo"})).unwrap();
    let call = |op: &str| studio.execute(json!({"op":op,"id":id})).unwrap();
    let before = call("view");
    assert_eq!(before["count"], 6);
    assert_eq!(before["rows"][0]["residual"], "10000");
    let plan = call("preview");
    assert_eq!(plan["automatic"], 1);
    assert_eq!(plan["review"], 1);
    assert_eq!(plan["unmatched"], 1);
    assert_eq!(before, call("view"));
    assert_eq!(plan, call("run"));
    let after = call("view");
    assert_eq!(after["rows"][0]["residual"], "0");
    let cmd = |a, b, n: &str| {
        studio.execute(json!({"op":"allocate","id":id,"run":1,"left":a,"right":b,"amount":n,"reason":"receipt"}))
    };
    assert!(cmd(1, 4, "100").is_err());
    cmd(2, 5, "-2000").unwrap();
    assert!(cmd(2, 6, "-501").is_err());
    assert_eq!(call("view")["rows"][1]["residual"], "-500");
    let undo = json!({"op":"reverse","id":id,"decision":1,"reason":"dispute"});
    studio.execute(undo.clone()).unwrap();
    assert!(studio.execute(undo).is_err());
    assert_eq!(call("preview")["automatic"], 0);
    assert_eq!(
        Studio::new(&dir)
            .unwrap()
            .execute(json!({"op":"view","id":id}))
            .unwrap()["rows"][0]["residual"],
        "10000"
    );
    assert!(studio
        .execute(json!({"id":"../private","op":"view"}))
        .is_err());
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn observable_cancellation_before_commit() {
    let dir = std::env::temp_dir().join(format!("af-observe-{}", std::process::id()));
    let studio = Studio::new(&dir).unwrap();
    let id = studio.execute(json!({"op":"demo"})).unwrap();
    let before = studio.execute(json!({"op":"view","id":id})).unwrap();
    let phases = std::cell::RefCell::new(vec![]);
    let stop = std::cell::Cell::new(false);
    let result = studio.execute_observed(
        json!({"op":"run","id":id}),
        || stop.get(),
        |phase, done| {
            phases.borrow_mut().push((phase, done));
            if phase == "Saving allocations" {
                stop.set(true)
            }
        },
    );
    assert_eq!(result.unwrap_err().to_string(), "Cancelled");
    assert!(phases.borrow().contains(&("Matching records", 6)));
    assert_eq!(
        before,
        studio.execute(json!({"op":"view","id":id})).unwrap()
    );
    std::fs::remove_dir_all(dir).unwrap();
}
