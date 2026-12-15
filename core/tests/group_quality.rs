//! Public membership and per-record capacity oracle from legacy/python/tests/group_quality.py.
//! Not independent holdout evidence, and not a unique edge assignment.
use arithfold_core::studio::Studio;
use serde_json::{json, Value};
#[test]
fn public_group_recall() {
    let dir = std::env::temp_dir().join(format!("af-public-groups-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    for (family, legs) in [
        (
            "one-to-many",
            vec![("I", 100, 100), ("P", 40, 40), ("P", 60, 60)],
        ),
        (
            "many-to-one",
            vec![("I", 30, 30), ("I", 70, 70), ("P", 100, 100)],
        ),
        (
            "many-to-many",
            vec![("I", 20, 20), ("I", 80, 80), ("P", 45, 45), ("P", 55, 55)],
        ),
        ("partial", vec![("I", 100, 50), ("P", 50, 50)]),
        (
            "payout",
            vec![
                ("S", 1000, 1000),
                ("F", 25, 25),
                ("R", 50, 50),
                ("D", 925, 925),
            ],
        ),
    ] {
        let id=s.execute(json!({"op":"create","name":family,"account":"Main","entity":"Public","start":"2026-01-01","end":"2026-01-31"})).unwrap();
        for (side, n, _) in &legs {
            let data = (0..200)
                .map(|i| format!("2026-01-01,USD,{}.{:02},P{i}", n / 100, n % 100))
                .collect::<Vec<_>>()
                .join("\n");
            s.execute(json!({"op":"import","id":id,"name":"items.csv","sign":1,"side":side,"data":format!("date,currency,amount,ref\n{data}")})).unwrap();
        }
        s.execute(json!({"op":"publish","id":id,"auto":false,"reference":true,"movement":false}))
            .unwrap();
        let run = s.execute(json!({"op":"run","id":id})).unwrap();
        assert_eq!(run["automatic"], 0);
        assert_eq!(run["limited"], 0);
        assert_eq!(run["review"], 200);
        let db =
            rusqlite::Connection::open(dir.join(format!("{}.af", id.as_str().unwrap()))).unwrap();
        let groups: Vec<Value> = serde_json::from_str(
            &db.query_row("select result from runs where id=1", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap(),
        )
        .unwrap();
        assert_eq!(groups.len(), 200);
        let mut correct = 0;
        for (i, g) in groups.iter().enumerate() {
            let expected:Vec<_>=legs.iter().enumerate().map(|(k,(_,n,amount))|json!({"id":k*200+i+1,"amount":amount.to_string(),"remaining":(n-amount).to_string()})).collect();
            correct += usize::from(
                g["proposal"]["legs"] == json!(expected) && g["proposal"]["currency"] == "USD",
            );
        }
        println!("{family} membership + amounts: {correct}/200; automatic 0; limited 0");
        assert_eq!(correct, 200);
        assert_eq!(
            s.execute(json!({"op":"view","id":id})).unwrap()["open"],
            legs.len() * 200
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}
