use super::*;
use rusqlite::backup::{Backup, StepResult};

fn nonce() -> Result<String> {
    Ok(Connection::open_in_memory()?
        .query_row("select lower(hex(randomblob(16)))", [], |r| r.get(0))?)
}
fn schema(db: &Connection) -> Result<Vec<String>> {
    let mut stmt =
        db.prepare("select sql from sqlite_schema where sql is not null order by type,name")?;
    let items = stmt
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(items)
}
fn schemas() -> (&'static str, &'static str) {
    include_str!("../schema.sql")
        .split_once("-- migration:2")
        .expect("migration marker")
}
fn version(db: &Connection) -> Result<i32> {
    Ok(db.query_row("pragma user_version", [], |r| r.get(0))?)
}
fn upgrade(db: &mut Connection, sql: &str) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if version(&tx)? != 1 {
        return Err("Project changed; reopen it".into());
    }
    tx.execute_batch(sql)?;
    if version(&tx)? != 2 {
        return Err("Incomplete schema migration".into());
    }
    audit(&tx, "schema migration", json!({"from":1,"to":2}))?;
    verify(&tx, &|| false)?;
    tx.commit()?;
    Ok(())
}
pub(super) fn ensure_current(db: &mut Connection, path: &Path) -> Result<()> {
    match version(db)? {
        2 => Ok(()),
        1 => {
            let dest = path.with_extension(format!("v1-{}.afbackup", nonce()?));
            copy(db, &dest, || false, false)?;
            upgrade(db, schemas().1)
        }
        _ => Err("Unsupported schema".into()),
    }
}
fn verify(db: &Connection, cancel: &impl Fn() -> bool) -> Result<()> {
    db.execute_batch("pragma trusted_schema=off; pragma foreign_keys=on;")?;
    let reference = Connection::open_in_memory()?;
    reference.execute_batch(match version(db)? {
        1 => schemas().0,
        2 => include_str!("../schema.sql"),
        _ => return Err("Unsupported schema".into()),
    })?;
    if schema(&reference)? != schema(db)? {
        return Err("Unknown or incompatible project structure".into());
    }
    if db.query_row("pragma integrity_check", [], |r| r.get::<_, String>(0))? != "ok"
        || db.prepare("pragma foreign_key_check")?.exists([])?
        || db.query_row("select count(*) from project", [], |r| r.get::<_, i64>(0))? != 1
    {
        return Err("Failed database integrity checks".into());
    }
    if db.prepare("select count(*) from sources having count(distinct case json_extract(config,'$.side') when 'B' then 1 when 'L' then 1 when 'I' then 2 when 'P' then 2 when 'C' then 2 else 3 end)>1")?.exists([])?{return Err("Mixed workflows".into())}
    verify_rules(db, cancel)?;
    verify_bank_history(db, cancel)?;
    replay_audit(db, cancel)?;
    verify_splits(db, cancel)?;
    fx::verify(db, cancel)?;
    payout::verify(db, cancel)?;
    if version(db)? == 2 {
        closing::verified_snapshots(db, None, cancel)?;
    }
    let mut stmt = db.prepare("select hash,data from sources")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        if cancel() {
            return Err("Cancelled".into());
        }
        if row.get::<_, String>(0)? != digest(row.get_ref(1)?.as_blob()?) {
            return Err("Source checksum mismatch".into());
        }
    }
    if db.prepare("select 1 from ledger where abs(residual)>abs(amount) or (amount>0 and residual<0) or (amount<0 and residual>0)")?.exists([])?{return Err("Allocation capacity violation".into())}
    Ok(())
}
// A plausible final residual is insufficient: a mismatched pair or partial undo
// can leave both balances within capacity and still falsify the history.
fn verify_rules(db: &Connection, cancel: &impl Fn() -> bool) -> Result<()> {
    let legacy = version(db)? == 1
        || db
            .prepare("select 1 from audit where action='schema migration'")?
            .exists([])?;
    let mut versions = db.prepare("select id,config from rules order by id")?;
    let mut publications =
        db.prepare("select details from audit where action='publish' order by id")?;
    let mut stored = versions.query([])?;
    let mut events = publications.query([])?;
    while let Some(row) = stored.next()? {
        if cancel() {
            return Err("Cancelled".into());
        }
        let version: i64 = row.get(0)?;
        let config: Value = serde_json::from_str(&row.get::<_, String>(1)?)?;
        // The v1 seed was not a publication; only its exact manual default is exempt.
        if legacy && version == 1 && config == json!({"auto":false}) {
            continue;
        }
        let event: Value = serde_json::from_str(
            &events
                .next()?
                .ok_or("Missing publication")?
                .get::<_, String>(0)?,
        )?;
        if event["version"] != version || event["config"] != config {
            return Err("Changed rule history".into());
        }
        if config.get("sequence").is_some()
            && composition::resolve(db, &config)?
                .iter()
                .any(|(id, _)| *id >= version)
        {
            return Err("Invalid rule dependency".into());
        }
    }
    if events.next()?.is_some() {
        return Err("Missing rule version".into());
    }
    Ok(())
}
fn verify_bank_history(db: &Connection, cancel: &impl Fn() -> bool) -> Result<()> {
    let checks = [
 ("select 1 from records r left join sources s on s.id=r.source
   where s.id is null or typeof(r.amount)!='integer' or r.amount=-9223372036854775808
   or r.side is null or r.side not in ('B','L','I','P','C','S','F','R','D') or (r.side not in ('B','L') and r.amount<=0) or r.side is not json_extract(s.config,'$.side')
   or r.opening is not json_extract(s.config,'$.opening')", "Invalid record or source lineage"),
 ("select 1 from runs r left join rules p on p.id=r.rule where p.id is null or not json_valid(r.inputs) or not json_valid(r.result)","Invalid run history"),
 ("select 1 from allocations where decision is null or record is null or typeof(value)!='integer' or value in (0,-9223372036854775808)","Invalid allocation amount"),
 ("select 1 from decisions d left join runs u on d.run=u.id
   left join allocations a on a.decision=d.id left join records r on r.id=a.record
   group by d.id having u.id is null or count(a.record)<>2 or sum(r.side in ('B','I','S'))<>1 or (sum(r.side='S')=1 and (count(distinct r.ref)<>1 or min(r.ref)='' or d.action not in ('confirm','split','reverse'))) or count(distinct (r.side in ('B','L')))<>1
   or (d.action not in ('fx','reverse') and (count(distinct r.currency)<>1 or min(a.value)<>max(a.value)))","Unbalanced bank decision"),
 ("select 1 from decisions d left join decisions prior on prior.id=d.undo
   join allocations a on a.decision=d.id left join allocations b on b.decision=d.undo and b.record=a.record
   where d.action is null or d.action not in ('automatic','confirm','split','fx','reverse')
   or (d.action='reverse')<>(d.undo is not null)
   or (d.undo is not null and (prior.id>=d.id or prior.undo is not null or prior.run is not d.run or b.value is not -a.value))", "Invalid reversal chain")];
    for (query, error) in checks {
        if cancel() {
            return Err("Cancelled".into());
        }
        if db.prepare(query)?.exists([])? {
            return Err(error.into());
        }
    }
    Ok(())
}
// Replay the event sequence backwards from the stored ledger. Corrections
// restore the former capacity only after every newer allocation is unwound.
fn replay_audit(db: &Connection, cancel: &impl Fn() -> bool) -> Result<()> {
    let mut ledger = std::collections::HashMap::new();
    let mut entries = db.prepare("select id,amount,residual from ledger")?;
    let mut records = entries.query([])?;
    while let Some(row) = records.next()? {
        if cancel() {
            return Err("Cancelled".into());
        }
        ledger.insert(
            row.get::<_, i64>(0)?,
            (row.get::<_, i64>(1)?, row.get::<_, i64>(2)?),
        );
    }
    let mut decisions=db.prepare("select d.id,d.run,d.action,d.reason,d.undo,a.record,a.value from decisions d join allocations a on a.decision=d.id order by d.id desc,a.record desc")?;
    let mut legs = decisions.query([])?;
    let mut corrections = db.prepare(if version(db)? == 1 {
        "select null,null,null,null where 0"
    } else {
        "select record,prior,value,reason from corrections order by id desc"
    })?;
    let mut edits = corrections.query([])?;
    let mut audit=db.prepare("select action,details from audit where action in ('confirm','split','fx','automatic','reverse','correct amount') order by id desc")?;
    let mut events = audit.query([])?;
    while let Some(row) = events.next()? {
        if cancel() {
            return Err("Cancelled".into());
        }
        let action: String = row.get(0)?;
        let event: Value = serde_json::from_str(&row.get::<_, String>(1)?)?;
        if action == "correct amount" {
            let edit = edits.next()?.ok_or("Missing correction")?;
            let (id, prior, value, reason): (i64, i64, i64, String) =
                (edit.get(0)?, edit.get(1)?, edit.get(2)?, edit.get(3)?);
            let state = ledger.get_mut(&id).ok_or("Missing corrected record")?;
            if *state != (value, value)
                || event
                    != json!({"record":id,"prior":prior.to_string(),"value":value.to_string(),"reason":reason})
            {
                return Err("Inconsistent correction history".into());
            }
            *state = (prior, prior);
            continue;
        }
        let mut expected: Vec<(i64, i64)> = serde_json::from_value(event["legs"].clone())?;
        if expected.len() != 2 {
            return Err("Invalid decision evidence".into());
        }
        expected.sort_unstable();
        for (id, value) in expected.into_iter().rev() {
            let leg = legs.next()?.ok_or("Missing allocation")?;
            if event["decision"] != leg.get::<_, i64>(0)?
                || event["run"] != leg.get::<_, i64>(1)?
                || action != leg.get::<_, String>(2)?
                || event["reason"] != leg.get::<_, String>(3)?
                || event["undo"] != json!(leg.get::<_, Option<i64>>(4)?)
                || (id, value) != (leg.get(5)?, leg.get(6)?)
            {
                return Err("Decision differs from audit evidence".into());
            }
            let (amount, left) = ledger.get_mut(&id).ok_or("Missing allocation record")?;
            *left = left
                .checked_add(value)
                .ok_or("Historical balance overflow")?;
            if left.unsigned_abs() > amount.unsigned_abs()
                || (*left != 0 && left.signum() != amount.signum())
                || (value.signum() == amount.signum()) == (action == "reverse")
            {
                return Err("Historical capacity violation".into());
            }
        }
    }
    if legs.next()?.is_some()
        || edits.next()?.is_some()
        || ledger.values().any(|(amount, left)| amount != left)
    {
        return Err("Incomplete financial history".into());
    }
    Ok(())
}
struct Partial(PathBuf);
impl Drop for Partial {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn copy(db: &Connection, dest: &Path, cancel: impl Fn() -> bool, restore: bool) -> Result<()> {
    if dest.exists() || cancel() {
        return Err("Cancelled or destination exists".into());
    }
    let path = dest.with_file_name(format!(".{}.partial", nonce()?));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    drop(options.open(&path)?);
    let tmp = Partial(path);
    let mut out = Connection::open(&tmp.0)?;
    {
        let job = Backup::new(db, &mut out)?;
        loop {
            if cancel() {
                return Err("Cancelled".into());
            }
            match job.step(128)? {
                StepResult::Done => break,
                StepResult::More => (),
                _ => return Err("Database busy; retry backup".into()),
            }
        }
    }
    verify(&out, &cancel)?;
    if restore {
        if version(&out)? == 1 {
            upgrade(&mut out, schemas().1)?;
        }
        audit(&out, "restored verified copy", Value::Null)?;
    }
    drop(out);
    if cancel() {
        return Err("Cancelled".into());
    }
    fs::hard_link(&tmp.0, dest)?;
    Ok(())
}
impl Studio {
    pub fn backup(&self, id: &str, dest: &Path, cancel: impl Fn() -> bool) -> Result<()> {
        copy(&self.open(id)?, dest, cancel, false)
    }
    pub fn restore(&self, path: &Path, cancel: impl Fn() -> bool) -> Result<String> {
        if !path.is_file() || path.is_symlink() {
            return Err("Select a regular backup file".into());
        }
        let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let id = nonce()?;
        copy(&db, &self.root.join(format!("{id}.af")), cancel, true)?;
        Ok(id)
    }
}
pub(super) fn publish_file(dest: &Path, bytes: &[u8], cancel: &impl Fn() -> bool) -> Result<()> {
    use std::io::Write;
    let path = dest.with_file_name(format!(".{}.partial", nonce()?));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&path)?;
    let tmp = Partial(path);
    for chunk in bytes.chunks(64 * 1024) {
        if cancel() {
            return Err("Cancelled".into());
        }
        file.write_all(chunk)?;
    }
    file.sync_all()?;
    drop(file);
    if cancel() {
        return Err("Cancelled".into());
    }
    fs::hard_link(&tmp.0, dest)?;
    Ok(())
}
#[cfg(test)]
#[test]
fn migration_failure_rolls_back_ddl_and_keeps_backup() {
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch(schemas().0).unwrap();
    db.execute_batch("insert into project values('old','test','bank','2026-01-01','2026-01-31',0)")
        .unwrap();
    let backup = std::env::temp_dir().join(format!("af-{}.afbackup", nonce().unwrap()));
    copy(&db, &backup, || false, false).unwrap();
    assert!(upgrade(
        &mut db,
        "create table unexpected(x); pragma user_version=2;"
    )
    .is_err());
    assert_eq!(version(&db).unwrap(), 1);
    verify(&db, &|| false).unwrap();
    let saved = Connection::open(&backup).unwrap();
    verify(&saved, &|| false).unwrap();
    assert_eq!(version(&saved).unwrap(), 1);
    drop(saved);
    fs::remove_file(backup).unwrap();
}
// The group boundary controls the scope of an undo. Require one audit group
// per split, and either a full linked undo or no undo, before trusting it.
pub(super) fn verify_splits(db: &Connection, cancel: &impl Fn() -> bool) -> Result<()> {
    use std::collections::HashMap;
    let mut legs = HashMap::new();
    let mut stmt=db.prepare("select d.id,d.run,d.reason,u.id from decisions d left join decisions u on u.undo=d.id where d.action='split'")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        legs.insert(
            r.get::<_, i64>(0)?,
            (
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<i64>>(3)?,
            ),
        );
    }
    let mut expected = HashMap::new();
    let mut query=db.prepare("select action,details from audit where action in ('split confirmation','split reversal') order by id")?;
    let mut events = query.query([])?;
    while let Some(row) = events.next()? {
        if cancel() {
            return Err("Cancelled".into());
        }
        let data: Value = serde_json::from_str(&row.get::<_, String>(1)?)?;
        let ids: Vec<i64> = serde_json::from_value(data["decisions"].clone())?;
        if ids.len() < 2 || ids.windows(2).any(|p| p[0].checked_add(1) != Some(p[1])) {
            return Err("Invalid split membership".into());
        }
        if row.get::<_, String>(0)? == "split reversal" {
            let originals: Vec<i64> = serde_json::from_value(data["original"].clone())?;
            if expected.remove(&originals) != Some(ids) {
                return Err("Split reversal mismatch".into());
            }
        } else {
            let mut undos = vec![];
            for id in &ids {
                let (run, reason, undo) = legs.remove(id).ok_or("Missing split decision")?;
                if data["run"] != run || data["reason"] != reason {
                    return Err("Split evidence mismatch".into());
                }
                if let Some(key) = undo {
                    undos.push(key)
                }
            }
            if !undos.is_empty() {
                if undos.len() != ids.len() {
                    return Err("Partial split reversal".into());
                }
                expected.insert(ids, undos);
            }
        }
    }
    if !legs.is_empty() || !expected.is_empty() {
        return Err("Incomplete split history".into());
    }
    Ok(())
}
