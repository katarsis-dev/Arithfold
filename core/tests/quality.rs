//! Public synthetic labels from legacy/python/tests/quality.py. Not an independent holdout.
use arithfold_core::{money, studio::Studio};
use serde_json::json;
use std::{collections::BTreeMap, fmt::Write};
#[test]
fn noisy_bank_quality() {
    let dir = std::env::temp_dir().join(format!("af-noisy-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id=s.execute(json!({"op":"create","name":"Public noise","account":"Bank","entity":"Z","start":"2026-01-01","end":"2026-01-31"})).unwrap();
    let mut expected = BTreeMap::new();
    let mut residuals = BTreeMap::new();
    for n in 1..=500i64 {
        let amount = n * 100;
        let auto = n <= 300;
        expected.insert((n, n + 500), (auto, amount));
        residuals.insert(n, if auto { 0 } else { amount });
        residuals.insert(n + 500, if auto { 0 } else { amount + i64::from(n > 400) });
    }
    for side in ["B", "L"] {
        let mut raw = String::from("date,ref,currency,amount,note\n");
        for n in 1..=500 {
            let reference = if (301..=400).contains(&n) {
                String::new()
            } else {
                format!("W{n}")
            };
            let cents = if side == "L" && n > 400 { "01" } else { "00" };
            writeln!(
                raw,
                "2026-01-08,{reference},USD,{n}.{cents}, Shift  {side} / {} ",
                n % 11
            )
            .unwrap();
        }
        s.execute(json!({"op":"import","id":id,"name":"noise.csv","side":side,"namespace":"wire","sign":1,"data":raw})).unwrap();
    }
    s.execute(json!({"op":"publish","id":id,"auto":true}))
        .unwrap();
    let call = |op: &str| s.execute(json!({"op":op,"id":id})).unwrap();
    let preview = call("preview");
    assert_eq!(preview, call("preview"));
    let result = call("run");
    assert_eq!(preview, result);
    let db = rusqlite::Connection::open(dir.join(format!("{}.af", id.as_str().unwrap()))).unwrap();
    let mut observed = BTreeMap::new();
    let mut ambiguous = 0;
    for offset in (0..500).step_by(100) {
        let groups = s
            .execute(json!({"op":"groups","id":id,"run":1,"offset":offset}))
            .unwrap();
        for g in groups["items"].as_array().unwrap() {
            let pairs = g["pairs"].as_array().unwrap();
            ambiguous += usize::from(pairs.len() > 1);
            assert_eq!(pairs.len(), 1);
            let pair = &pairs[0];
            let key = (
                pair["bank"].as_i64().unwrap(),
                pair["ledger"].as_i64().unwrap(),
            );
            let amount = pair["proposed"]
                .as_str()
                .expect("Missing proposed allocation")
                .parse::<i64>()
                .unwrap();
            assert!(observed
                .insert(key, (g["state"] == "Automatic", amount))
                .is_none());
        }
    }
    assert_eq!(observed, expected);
    let mut errors = 0;
    let mut allocations = 0;
    let mut q = db
        .prepare("select id,residual,amount-residual from ledger")
        .unwrap();
    let mut rows = q.query([]).unwrap();
    while let Some(row) = rows.next().unwrap() {
        let id: i64 = row.get(0).unwrap();
        let left: i64 = row.get(1).unwrap();
        let used: i64 = row.get(2).unwrap();
        errors += usize::from(residuals.remove(&id) != Some(left));
        let n = (id - 1) % 500 + 1;
        assert_eq!(used, if n <= 300 { n * 100 } else { 0 });
        allocations += usize::from(used != 0);
    }
    assert!(residuals.is_empty());
    assert_eq!(errors, 0);
    assert_eq!(result["automatic"], 300);
    assert_eq!(result["review"], 200);
    assert_eq!(result["limited"], 0);
    assert_eq!(ambiguous, 0);
    println!(
        "{}",
        json!({"correct_groups":observed.len(),"auto":result["automatic"],"review":result["review"],"limited":result["limited"],"ambiguous":ambiguous,"allocated_legs":allocations,"residual_errors":errors})
    );
    drop(rows);
    drop(q);
    drop(db);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn signed_minor_and_half_even_properties() {
    for (currency, places) in [("JPY", 0), ("USD", 2), ("KWD", 3)] {
        let scale = 10_i64.pow(places);
        for n in -4096_i64..=4096 {
            let sign = if n < 0 { "-" } else { "" };
            let mut raw = format!("{sign}{}", n.abs() / scale);
            if places > 0 {
                write!(raw, ".{:0width$}", n.abs() % scale, width = places as usize).unwrap();
            }
            assert_eq!(money::minor(&raw, currency, '.').unwrap(), n);
        }
    }
    for den in 1..=64 {
        for n in -512..=512 {
            let (posted, diff) = money::post(n, den).unwrap();
            assert_eq!(i128::from(posted) * den - n, diff);
            assert!(diff.abs() * 2 <= den);
            if diff.abs() * 2 == den {
                assert_eq!(posted % 2, 0);
            }
        }
    }
}
