use arithfold_core::studio::Studio;
use serde_json::json;
#[test]
fn gold25_period_statement_is_not_a_matchable_row() {
    let dir = std::env::temp_dir().join(format!("af-statement-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id=s.execute(json!({"op":"create","name":"Example","entity":"Synthetic","account":"Main","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    let call = |op: &str| {
        s.execute(json!({"op":op,"id":id,"run":1,"snapshot":1,"reason":"month end"}))
            .unwrap()
    };
    for (side,opening,rows) in [("B",false,"2026-01-01,USD,100,A\n2026-01-31,USD,-40,B\n2025-12-31,USD,10,C\n2026-02-01,USD,10,D\n2026-01-02,JPY,10,E"),("L",false,"2026-01-01,USD,500,F"),("B",true,"2026-01-01,USD,300,G")] {s.execute(json!({"op":"import","id":id,"side":side,"sign":1,"opening":opening,"name":"data.csv","data":format!("date,currency,amount,ref\n{rows}")})).unwrap();}
    let check = |closing: &str| {
        s.execute(json!({"op":"statement","id":id,"currency":"USD","opening":"500","closing":closing,"reason":"Statement page 1"}))
    };
    let view = call("view");
    assert_eq!(view["balances"][1]["net"], "6000");
    assert!(view["balances"][1]["difference"].is_null());
    assert!(check("560.001").is_err());
    check("560").unwrap();
    let v = call("view");
    assert_eq!(v["count"], 7);
    assert_eq!(v["balances"][1]["difference"], "0");
    assert_eq!(v["balances"][0]["net"], "10");
    assert!(v["balances"][0]["difference"].is_null());
    call("run");
    call("finalize");
    assert!(check("559").is_err());
    call("reopen");
    check("559").unwrap();
    assert_eq!(call("view")["balances"][1]["difference"], "100");
    assert_eq!(call("snapshot")["meta"]["balances"][1]["difference"], "0");
    check("").unwrap();
    assert!(call("view")["balances"][1]["difference"].is_null());
    std::fs::remove_dir_all(dir).unwrap();
}
