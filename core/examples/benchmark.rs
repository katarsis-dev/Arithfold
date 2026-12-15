//! Public synthetic regression gate. Run with cargo run --release -p arithfold-core --example benchmark.
use arithfold_core::studio::Studio;
use serde_json::json;
use std::{fmt::Write, fs, time::Instant};
fn main() {
    let dir = std::env::temp_dir().join(format!("af-bench-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let s = Studio::new(&dir).unwrap();
    for (n, dense) in [(1000, false), (10000, false), (100000, false), (1000, true)] {
        let id=s.execute(json!({"op":"create","name":"Benchmark","entity":"Synthetic","account":"Control","start":"2026-01-01","end":"2026-01-31"})).unwrap();
        s.execute(json!({"op":"publish","auto":true,"id":id}))
            .unwrap();
        let start = Instant::now();
        for side in ["B", "L"] {
            let mut data = String::from("date,currency,amount,ref,note\n");
            for i in 1..=n / 2 {
                writeln!(
                    data,
                    "2026-01-01,USD,{},R{i},{side}",
                    if dense { 1 } else { i }
                )
                .unwrap()
            }
            let r=s.execute(json!({"op":"import","id":id,"data":data,"name":"sample.csv","namespace":"benchmark","side":side,"sign":1})).unwrap();
            assert_eq!(r["valid"], n / 2);
        }
        let import_ms = start.elapsed().as_millis();
        let start = Instant::now();
        let r = s.execute(json!({"op":"run","id":id})).unwrap();
        let match_ms = start.elapsed().as_millis();
        let start = Instant::now();
        let page = s
            .execute(json!({"op":"page","id":id,"search":"R20"}))
            .unwrap();
        let filter_ms = start.elapsed().as_millis();
        let view = s
            .execute(json!({"op":"view","id":id,"search":"R20"}))
            .unwrap();
        assert_eq!(page["rows"], view["rows"]);
        assert_eq!(view["count"], n);
        let db =
            rusqlite::Connection::open(dir.join(format!("{}.af", id.as_str().unwrap()))).unwrap();
        let correct:i64=db.query_row("select count(*) from allocations b join allocations l on l.decision=b.decision join records rb on rb.id=b.record join records rl on rl.id=l.record where rb.side='B' and rl.side='L' and rb.ref=rl.ref and rb.amount=b.value and rl.amount=l.value",[],|r|r.get(0)).unwrap();
        let expected = if dense { 0 } else { n / 2 };
        assert_eq!(correct, expected);
        assert_eq!(r["automatic"], expected);
        assert_eq!(r["limited"], if dense { 1 } else { 0 });
        assert_eq!(view["open"], if dense { n } else { 0 });
        let peak = fs::read_to_string("/proc/self/status").ok().and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .map(str::to_owned)
        });
        println!(
            "{}",
            json!({"records":n,"opposite_neighbors":if dense{n/2}else{1},"import_ms":import_ms,"match_ms":match_ms,"filter_ms":filter_ms,"peak_core":peak,"correct":correct,"automatic":r["automatic"],"review":r["review"],"limited":r["limited"],"open":view["open"]})
        );
    }
    fs::remove_dir_all(dir).unwrap();
}
