use arithfold_core::studio::Studio;
use serde_json::json;
#[test]
fn archive_isolation_and_delete() {
    let dir = std::env::temp_dir().join(format!("af-lifecycle-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let s = Studio::new(&dir).unwrap();
    let a = s.execute(json!({"op":"demo"})).unwrap();
    let b = s.execute(json!({"op":"demo"})).unwrap();
    let delete = json!({"id":a,"op":"delete","confirm":"Retired"});
    assert!(s.execute(delete.clone()).is_err());
    let settings = json!({"id":a,"op":"settings","name":"Retired","start":"2026-01-01","end":"2026-02-28","archived":true});
    s.execute(settings).unwrap();
    let view = |id: &serde_json::Value| s.execute(json!({"op":"view","id":id})).unwrap();
    assert_eq!(view(&a)["archived"], true);
    assert_eq!(view(&b)["archived"], false);
    assert_eq!(view(&a)["end"], "2026-02-28");
    assert!(s.execute(json!({"id":a,"op":"run"})).is_err());
    assert!(s
        .execute(json!({"id":a,"op":"delete","confirm":"Wrong"}))
        .is_err());
    s.execute(delete).unwrap();
    assert_eq!(
        s.execute(json!({"op":"list"}))
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(view(&b)["count"], 6);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn verified_restore_new_profile() {
    let dir = std::env::temp_dir().join(format!("af-backups-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let a = Studio::new(&dir.join("a")).unwrap();
    let b = Studio::new(&dir.join("b")).unwrap();
    let key = a.execute(json!({"op":"demo"})).unwrap();
    let id = key.as_str().unwrap();
    let path = dir.join("one.afbackup");
    assert!(a.backup(id, &path, || true).is_err());
    assert!(!path.exists());
    a.backup(id, &path, || false).unwrap();
    assert!(a.backup(id, &path, || false).is_err());
    let restored = b.restore(&path, || false).unwrap();
    assert_ne!(id, restored);
    assert_eq!(
        b.execute(json!({"op":"run","id":restored})).unwrap()["automatic"],
        1
    );
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute("update sources set data=x'00'", []).unwrap();
    drop(db);
    assert!(b.restore(&path, || false).is_err());
    assert_eq!(
        b.execute(json!({"op":"list"}))
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn transactional_migration_preserves_verified_legacy_copy() {
    let root = std::env::temp_dir().join(format!("af-migration-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let studio = Studio::new(&root).unwrap();
    let id = "1234567890abcdef1234567890abcdef";
    let path = root.join(format!("{id}.af"));
    let db = rusqlite::Connection::open(&path).unwrap();
    let (legacy, _) = include_str!("../src/schema.sql")
        .split_once("create table corrections")
        .unwrap();
    db.execute_batch(legacy).unwrap();
    db.execute_batch(r#"insert into project values('Legacy','Demo','Main','2026-01-01','2026-01-31',0);insert into rules(config) values('{"auto":false}');"#).unwrap();
    drop(db);
    let q = json!({"op":"view","id":id});
    let view = studio.execute(q.clone()).unwrap();
    assert_eq!(view["name"], "Legacy");
    assert_eq!(view["audit"][0]["action"], "schema migration");
    let backup = std::fs::read_dir(&root)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().unwrap() == "afbackup")
        .unwrap();
    let version = |p: &std::path::Path| {
        rusqlite::Connection::open(p)
            .unwrap()
            .query_row("pragma user_version", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(version(&backup), 1);
    assert_eq!(version(&path), 2);
    let restored = studio.restore(&backup, || false).unwrap();
    assert_eq!(
        studio.execute(json!({"op":"view","id":restored})).unwrap()["name"],
        "Legacy"
    );
    assert_eq!(version(&backup), 1);
    assert_eq!(studio.execute(q).unwrap(), view);
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn damaged_neighbor_does_not_lock_other_projects() {
    let root = std::env::temp_dir().join(format!("af-damaged-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let s = Studio::new(&root).unwrap();
    let good = s.execute(json!({"op":"demo"})).unwrap();
    let bad = root.join("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.af");
    std::fs::write(&bad, b"not sqlite").unwrap();
    let list = s.execute(json!({"op":"list"})).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 2);
    assert!(list.as_array().unwrap().iter().any(|v| v["id"] == good));
    assert!(list
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v["unavailable"] == true));
    assert_eq!(std::fs::read(bad).unwrap(), b"not sqlite");
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn restores_require_balanced_decisions_and_exact_reversals() {
    let dir = std::env::temp_dir().join(format!("af-restore-invariants-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    s.execute(json!({"op":"run","id":id})).unwrap();
    s.execute(json!({"op":"reverse","id":id,"decision":1,"reason":"dispute"}))
        .unwrap();
    s.execute(json!({"op":"correct","id":id,"record":4,"amount":"2","reason":"after undo"}))
        .unwrap();
    let path = dir.join("clean.afbackup");
    s.backup(id.as_str().unwrap(), &path, || false).unwrap();
    let invalid = dir.join("invalid.afbackup");
    for sql in [
        "update allocations set value=-9999 where decision=2 and record=1",
        "update allocations set value=-9999 where decision=2",
        "update decisions set undo=null where id=2",
        "update records set currency='EUR' where id=1",
        "update records set source=123 where id=3",
        "update allocations set value=0",
        "update records set amount=1.5 where id=3",
        "update runs set rule=999",
        "update allocations set value=value*2",
        "update decisions set reason='altered' where id=1",
        "delete from audit where action='reverse'",
        "update records set amount=100 where id=1",
        "update audit set details='{}' where action='automatic'",
    ] {
        std::fs::copy(&path, &invalid).unwrap();
        rusqlite::Connection::open(&invalid)
            .unwrap()
            .execute_batch(sql)
            .unwrap();
        assert!(s.restore(&invalid, || false).is_err(), "accepted {sql}");
    }
    assert_eq!(
        s.execute(json!({"op":"list"}))
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    s.restore(&path, || false).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}
