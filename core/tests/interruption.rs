use arithfold_core::studio::Studio;
use serde_json::json;
use std::{cell::Cell, fs, process::Command};
fn import(id: &str) -> serde_json::Value {
    json!({"op":"import","id":id,"name":"pending.csv","side":"B","sign":1,"data":format!("date,currency,amount,ref\n{}","2026-01-01,USD,1,REPEATED\n".repeat(10000))})
}
#[test]
fn crash_worker() {
    let Ok(root) = std::env::var("AF_CRASH_FIXTURE") else {
        return;
    };
    let root = std::path::PathBuf::from(root);
    let s = Studio::new(&root).unwrap();
    let id = std::env::var("AF_SYNTHETIC_ID").unwrap();
    let op = std::env::var("AF_TEST_OP").unwrap();
    let checks = Cell::new(0);
    let crash = || {
        let started = matches!(op.as_str(), "backup" | "replay")
            || root.join(format!("{id}.af-journal")).exists();
        if started {
            checks.set(checks.get() + 1);
            if checks.get() == 2 {
                std::process::exit(77)
            }
        }
        false
    };
    if op == "backup" {
        s.backup(&id, &root.join("pending.afbackup"), crash)
            .unwrap()
    } else {
        s.execute_with(
            if op == "import" {
                import(&id)
            } else if op == "replay" {
                json!({"op":"replay","id":id,"run":1,"version":1})
            } else {
                json!({"op":"run","id":id})
            },
            crash,
        )
        .unwrap();
    }
    panic!("did not interrupt {op}")
}
#[test]
fn rollback_and_crash_recovery() {
    let dir = std::env::temp_dir().join(format!("af-crash-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    let call = |op: &str| {
        s.execute(json!({"op":op,"id":id,"run":1,"snapshot":1,"decision":1,"reason":"test"}))
            .unwrap()
    };
    call("run");
    call("finalize");
    call("reopen");
    call("reverse");
    let view = call("view");
    let saved = call("snapshot");
    let id = id.as_str().unwrap();
    let checks = Cell::new(0);
    let outcome = s.execute_with(import(id), || {
        checks.set(checks.get() + 1);
        checks.get() == 3
    });
    assert_eq!(outcome.unwrap_err().to_string(), "Cancelled");
    assert_eq!(call("view"), view);
    for op in ["import", "run", "backup", "replay"] {
        let result = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "crash_worker"])
            .env("AF_CRASH_FIXTURE", &dir)
            .env("AF_SYNTHETIC_ID", id)
            .env("AF_TEST_OP", op)
            .status()
            .unwrap();
        assert_eq!(result.code(), Some(77), "{op}");
        assert_eq!(call("view"), view);
        assert_eq!(call("snapshot"), saved);
        assert!(!dir.join("pending.afbackup").exists());
    }
    s.backup(id, &dir.join("verified.afbackup"), || false)
        .unwrap();
    fs::remove_dir_all(dir).unwrap();
}
