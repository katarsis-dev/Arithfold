use arithfold_core::studio::Studio;
use serde_json::{json, Value};
struct Project {
    dir: std::path::PathBuf,
    s: Studio,
    id: Value,
}
impl Project {
    fn new(case: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("af-ar-{case}-{}", std::process::id()));
        let s = Studio::new(&dir).unwrap();
        let id=s.execute(json!({"op":"create","name":"Invoices","entity":"Synthetic","account":"AR","start":"2026-01-01","end":"2026-01-31"})).unwrap();
        Self { dir, s, id }
    }
    fn import(&self, side: &str, body: &str, opening: bool) -> Value {
        json!({"op":"import","id":self.id,"name":"ar.csv","side":side,"sign":1,"namespace":"orders","opening":opening,"data":format!("date,currency,amount,ref,original,note\n{body}")})
    }
    fn add(&self, role: &str, body: &str) {
        let r = self.s.execute(self.import(role, body, false)).unwrap();
        assert_eq!(r["issues"], 0);
    }
    fn call(&self, op: &str) -> Value {
        self.s
            .execute(json!({"id":self.id,"op":op,"run":1,"snapshot":1,"reason":"verified"}))
            .unwrap()
    }
    fn pay(&self, a: i64, b: i64, n: &str) -> Value {
        json!({"id":self.id,"op":"allocate","run":1,"left":a,"right":b,"amount":n,"reason":"remittance"})
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.dir).unwrap();
    }
}
#[test]
fn gold26_opening_invoice_never_creates_historical_allocation() {
    let p = Project::new("opening");
    let q = p.import("I", "2025-12-01,USD,40,A,100,opening", true);
    p.s.execute(q.clone()).unwrap();
    assert!(p.s.execute(q).is_err());
    assert!(p
        .s
        .execute(p.import("B", "2026-01-01,USD,40,A,,bank", false))
        .is_err());
    p.add("P", "2026-01-01,USD,40,A,,receipt");
    p.s.execute(json!({"op":"publish","id":p.id,"auto":true}))
        .unwrap();
    let result = p.call("run");
    assert_eq!(result["automatic"], 0);
    assert_eq!(result["review"], 1);
    assert_eq!(result["groups"][0]["pairs"][0]["proposed"], "4000");
    assert!(p.s.execute(p.pay(1, 2, "10000")).is_err());
    p.s.execute(p.pay(1, 2, "4000")).unwrap();
    assert_eq!(p.call("view")["open"], 0);
    p.call("finalize");
    let snap = p.call("snapshot");
    assert_eq!(snap["rows"][0]["historical"], "10000");
    assert_eq!(snap["rows"][0]["allocated"], "4000");
    assert_eq!(snap["rows"][0]["residual"], "0");
    let backup = p.dir.join("ar.afbackup");
    p.s.backup(p.id.as_str().unwrap(), &backup, || false)
        .unwrap();
    p.s.restore(&backup, || false).unwrap();
}
#[test]
fn gold14_18_21_partial_capacity_credit_and_reversal() {
    let p = Project::new("partial");
    p.add("I", "2026-01-02,USD,100,A,,invoice");
    p.add(
        "P",
        "2026-01-02,USD,40,A,,first\n2026-01-02,USD,40,A,,second",
    );
    p.add("C", "2026-01-02,USD,30,A,,credit");
    p.call("run");
    p.s.execute(p.pay(1, 2, "4000")).unwrap();
    assert_eq!(p.call("view")["rows"][0]["residual"], "6000");
    p.s.execute(p.pay(1, 3, "4000")).unwrap();
    assert!(p.s.execute(p.pay(1, 4, "3000")).is_err());
    assert_eq!(p.call("view")["rows"][0]["residual"], "2000");
    p.s.execute(p.pay(1, 4, "2000")).unwrap();
    for decision in 1..=3 {
        p.s.execute(json!({"op":"reverse","id":p.id,"decision":decision,"reason":"chargeback"}))
            .unwrap();
    }
    assert_eq!(p.call("view")["rows"][0]["residual"], "10000");
    assert_eq!(p.call("decisions")["items"].as_array().unwrap().len(), 6);
}
#[test]
fn gold15_16_17_review_and_explicit_edges() {
    let p = Project::new("groups");
    p.add(
        "I",
        "2026-01-01,USD,60,A,,first\n2026-01-01,USD,40,A,,second",
    );
    p.add("P", "2026-01-01,USD,50,A,,one\n2026-01-01,USD,50,A,,two");
    let run = p.call("run");
    assert_eq!(run["automatic"], 0);
    let groups =
        p.s.execute(json!({"op":"combinations","id":p.id,"run":1,"record":1,"by":"ref"}))
            .unwrap();
    assert_eq!(groups["items"][0]["total"], "10000");
    let mut q = p.pay(1, 3, "5000");
    q["edges"] = json!([
        p.pay(1, 3, "5000"),
        p.pay(1, 4, "1000"),
        p.pay(2, 4, "4000")
    ]);
    p.s.execute(q).unwrap();
    assert_eq!(p.call("view")["open"], 0);
    let g =
        p.s.execute(json!({"op":"graph","id":p.id,"run":1,"record":1}))
            .unwrap();
    assert_eq!(g["focus"]["allocated"], "6000");
    assert_eq!(g["edges"][0]["bank"], 1);
    let replay =
        p.s.execute(json!({"op":"replay","run":1,"version":1,"id":p.id}))
            .unwrap();
    assert_eq!(replay["candidate"]["residuals"]["I USD"], "10000");
}
#[test]
fn receivables_demo_and_invalid_inputs() {
    let p = Project::new("validation");
    p.add("I", "2026-01-01,USD,10,A,,invoice");
    let bad =
        p.s.execute(p.import(
            "P",
            "2026-01-01,USD,-10,A,,refund\n2026-01-01,USD,8,A,,valid",
            false,
        ))
        .unwrap();
    assert_eq!(bad["issues"], 1);
    assert!(p.s.execute(json!({"op":"statement","id":p.id,"currency":"USD","reason":"not bank","opening":"30","closing":"40"})).is_err());
    assert!(p
        .s
        .execute(json!({"op":"correct","id":p.id,"record":1,"amount":"-3","reason":"invalid"}))
        .is_err());
    p.s.execute(json!({"op":"correct","id":p.id,"record":1,"amount":"8","reason":"revised"}))
        .unwrap();
    let demo = p.s.execute(json!({"op":"demo","workflow":"ar"})).unwrap();
    let view = p.s.execute(json!({"op":"view","id":demo})).unwrap();
    assert_eq!(view["receivable"], true);
    assert_eq!(view["count"], 3);
    assert_eq!(view["auto"], false);
}
#[test]
fn gold13_documented_fx_only_with_exact_dual_legs() {
    let p = Project::new("fx");
    p.add("I", "2026-01-02,EUR,100,A,,invoice");
    p.add("P", "2026-01-02,USD,110,A,,payment");
    p.call("run");
    assert!(p.s.execute(p.pay(1, 2, "10000")).is_err());
    let mut q = json!({"id":p.id,"op":"fx_preview","run":1,"left":1,"right":2,"amount":"10000","fx":{"base":"EUR","quote":"USD","rate":"1.10","day":"2026-01-01","evidence":"fixture #1","policy":"half-even-v1"}});
    let before = p.call("view");
    let preview = p.s.execute(q.clone()).unwrap();
    assert_eq!(preview["amounts"], json!(["10000", "11000"]));
    assert_eq!(preview["difference"], "0");
    assert_eq!(before, p.call("view"));
    for (field, bad) in [
        ("rate", "0"),
        ("rate", "1e0"),
        ("rate", "1.11"),
        ("base", "USD"),
        ("quote", "EUR"),
        ("day", "2026-02-30"),
        ("evidence", ""),
        ("policy", "other"),
    ] {
        let mut v = q.clone();
        v["fx"][field] = json!(bad);
        assert!(p.s.execute(v).is_err());
    }
    q["op"] = json!("fx_confirm");
    q["reason"] = json!("approved");
    assert!(p.s.execute(q.clone()).is_err());
    q["expected"] = preview["checksum"].clone();
    p.s.execute(q).unwrap();
    let trace = |record: i64, state: &str| {
        p.s.execute(json!({"op":"graph","id":p.id,"run":1,"record":record,"state":state}))
            .unwrap()
    };
    for (record, n) in [(1, "10000"), (2, "11000")] {
        let g = trace(record, "Confirmed");
        assert_eq!(g["focus"]["allocated"], n);
        assert_eq!(
            g["edges"][0]["from"],
            json!({"currency":"EUR","amount":"10000"})
        );
        assert_eq!(
            g["edges"][0]["to"],
            json!({"currency":"USD","amount":"11000"})
        );
    }
    assert_eq!(p.call("view")["open"], 0);
    assert_eq!(
        p.call("decisions")["items"][0]["conversion"]["fx"]["rate"],
        "1.10"
    );
    p.s.execute(json!({"op":"reverse","id":p.id,"decision":1,"reason":"rate dispute"}))
        .unwrap();
    assert_eq!(p.call("view")["open"], 2);
    assert_eq!(trace(2, "Reversed")["edges"][0]["from"]["amount"], "10000");
    assert_eq!(trace(2, "Reversed")["focus"]["residual"], "11000");
    let path = p.dir.join("fx.afbackup");
    p.s.backup(p.id.as_str().unwrap(), &path, || false).unwrap();
    p.s.restore(&path, || false).unwrap();
    rusqlite::Connection::open(&path).unwrap().execute("update audit set details=json_set(details,'$.proposal.fx.rate','2') where action='FX evidence'",[]).unwrap();
    assert!(p.s.restore(&path, || false).is_err());
}
#[test]
fn currency_scale_and_even_ties() {
    let p = Project::new("ties");
    p.add("I", "2026-01-02,JPY,1,A,,invoice");
    p.add("P", "2026-01-02,USD,2,A,,receipt");
    p.call("run");
    for (rate, expected, diff) in [("1.005", "100", "-5"), ("1.015", "102", "5")] {
        let v=p.s.execute(json!({"op":"fx_preview","id":p.id,"run":1,"left":1,"right":2,"amount":"1","fx":{"base":"JPY","quote":"USD","rate":rate,"day":"2026-01-01","evidence":"fixture","policy":"half-even-v1"}})).unwrap();
        assert_eq!(v["amounts"][1], expected);
        assert_eq!(v["difference"], diff);
        assert_eq!(v["denominator"], "10");
    }
}
#[test]
fn no_inferred_split_for_equal_sum_distractor() {
    let p = Project::new("distractor");
    p.add(
        "I",
        "2026-01-01,USD,20,A,,first\n2026-01-01,USD,30,A,,second\n2026-01-01,USD,50,A,,third",
    );
    p.add("P", "2026-01-01,USD,50,A,,payment");
    let r = p.call("run");
    assert!(r["groups"][0].get("proposal").is_none());
    let options =
        p.s.execute(json!({"op":"combinations","id":p.id,"run":1,"record":4,"by":"ref"}))
            .unwrap();
    assert_eq!(options["count"], 2);
    assert_eq!(p.call("view")["open"], 4);
}
