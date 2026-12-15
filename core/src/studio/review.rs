use super::*;
use std::collections::BTreeMap;

pub(super) fn record(db: &Connection, v: &Value) -> Result<Value> {
    let run = number(v, "run")?;
    let record = number(v, "record")?;
    let action = text(v, "action")?;
    let reason = text(v, "reason")?;
    if !matches!(action, "resolve" | "note" | "reject" | "reopen") {
        return Err("Unknown review action".into());
    }
    let valid:bool=db.query_row("select exists(select 1 from runs where id=? and id=(select max(id) from runs) and id not in (select run from stale)) and exists(select 1 from records where id=? and day<=(select end from project))",[run,record],|r|r.get(0))?;
    if !valid {
        return Err("Choose a record from the current run".into());
    }
    if action == "reject"
        && db.query_row("select residual=0 from ledger where id=?", [record], |r| {
            r.get::<_, bool>(0)
        })?
    {
        return Err("Reverse a confirmed allocation before rejecting".into());
    }
    db.execute(
        "insert into reviews(run,record,action,reason) values(?,?,?,?)",
        params![run, record, action, reason],
    )?;
    audit(
        db,
        action,
        json!({"run":run,"record":record,"reason":reason}),
    )?;
    Ok(Value::Null)
}
pub(super) fn annotate(db: &Connection, rows: &mut [Value]) -> Result<()> {
    let mut stmt = db.prepare(
        "select action from reviews where record=? and action!='note' order by id desc limit 1",
    )?;
    for row in rows {
        let status: Option<String> = stmt
            .query_row([number(row, "id")?], |r| r.get(0))
            .optional()?;
        row["review"] = json!(status);
    }
    Ok(())
}
#[derive(Default)]
struct Total {
    original: i128,
    residual: i128,
    count: u64,
    open: u64,
}
pub(super) fn totals(db: &Connection, opening: bool) -> Result<Vec<Value>> {
    let mut by_unit = BTreeMap::<(String, String), Total>::new();
    let mut stmt =
        db.prepare("select side,currency,amount,residual from ledger where opening=?")?;
    let mut rows = stmt.query([opening])?;
    while let Some(row) = rows.next()? {
        let t = by_unit.entry((row.get(0)?, row.get(1)?)).or_default();
        let left = row.get::<_, i64>(3)?;
        t.original += i128::from(row.get::<_, i64>(2)?);
        t.residual += i128::from(left);
        t.count += 1;
        t.open += u64::from(left != 0);
    }
    Ok(by_unit.into_iter().map(|((side,currency),t)|json!({"side":side,"currency":currency,"original":t.original.to_string(),"allocated":(t.original-t.residual).to_string(),"residual":t.residual.to_string(),"count":t.count,"open":t.open})).collect())
}
pub(super) fn correct(db: &Connection, v: &Value) -> Result<Value> {
    let id = number(v, "record")?;
    let reason = text(v, "reason")?;
    let (prior, currency): (i64, String) = db
        .query_row(
            "select amount,currency from ledger where id=? and amount=residual and not opening",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or("Reverse active allocations first; opening items cannot be corrected here")?;
    let value = money::minor(text(v, "amount")?, &currency, '.')?;
    if workflow(db)?.is_some_and(|w| w != Workflow::Bank) && value <= 0 {
        return Err("Use a positive settlement amount".into());
    }
    if prior == value {
        return Err("No change".into());
    }
    db.execute(
        "insert into corrections(record,prior,value,reason) values(?,?,?,?)",
        params![id, prior, value, reason],
    )?;
    db.execute("update records set amount=? where id=?", params![value, id])?;
    stale(db)?;
    audit(
        db,
        "correct amount",
        json!({"record":id,"prior":prior.to_string(),"value":value.to_string(),"reason":reason}),
    )?;
    Ok(Value::Null)
}
pub(super) fn inspect(db: &Connection, v: &Value) -> Result<Value> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let issue = v["op"] == "issue";
    let id = number(v, if issue { "issue" } else { "record" })?;
    let query = if issue {
        "select rowno,name,hash,config,data from issues r join sources s on s.id=r.source where r.rowid=?"
    } else {
        "select rowno,name,hash,config,data from records r join sources s on s.id=r.source where r.id=?"
    };
    let (line, name, hash, config, raw): (usize, String, String, String, Vec<u8>) =
        db.query_row(query, [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?;
    if digest(&raw) != hash {
        return Err("Source integrity failure".into());
    }
    let config: Value = serde_json::from_str(&config)?;
    let mut payload = config.clone();
    payload["name"] = json!(name);
    payload["base64"] = json!(STANDARD.encode(raw));
    let data = files::decode(&payload)?;
    let sep = if data.lines.is_empty() {
        config["delimiter"]
            .as_str()
            .and_then(|s| s.bytes().next())
            .ok_or("Unknown separator")?
    } else {
        b','
    };
    let index = |n: usize| -> Result<usize> {
        if data.lines.is_empty() {
            return n.checked_sub(1).ok_or_else(|| "Invalid address".into());
        }
        data.lines
            .iter()
            .position(|&x| x == n)
            .ok_or_else(|| "Missing row".into())
    };
    let header = index(config["header"].as_u64().unwrap_or(1) as usize)?;
    let row = index(line)?;
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(sep)
        .from_reader(data.data.as_bytes());
    let mut records = reader.records();
    let headers = records.nth(header).ok_or("Missing header")??;
    let values = records
        .nth(row.checked_sub(header + 1).ok_or("Invalid row")?)
        .ok_or("Missing source row")??;
    if issue {
        return Ok(
            json!({"issue":id,"name":name,"line":line,"hash":hash,"headers":headers.iter().collect::<Vec<_>>(),"values":values.iter().collect::<Vec<_>>()}),
        );
    }
    let mut stmt =
        db.prepare("select prior,value,reason from corrections where record=? order by id")?;
    let corrections=stmt.query_map([id],|r|Ok(json!({"prior":r.get::<_,i64>(0)?.to_string(),"value":r.get::<_,i64>(1)?.to_string(),"reason":r.get::<_,String>(2)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(
        json!({"record":id,"name":name,"line":line,"hash":hash,"config":config,"headers":headers.iter().collect::<Vec<_>>(),"values":values.iter().collect::<Vec<_>>(),"corrections":corrections}),
    )
}
// A queue item is a record, not a candidate edge. Never add the two sides together.
pub(super) fn queue(db: &Connection, v: &Value) -> Result<Value> {
    let run = number(v, "run")?;
    if !db.prepare("select 1 from runs where id=? and id=(select max(id) from runs) and id not in (select run from stale)")?.exists([run])?{return Err("Run reconciliation before reviewing current exceptions".into())}
    let selected = v["category"].as_str().unwrap_or_default();
    let status = v["status"].as_str().unwrap_or_default();
    let offset = v["offset"].as_u64().unwrap_or_default();
    let mut stmt=db.prepare("with members as (select i.value as record, json_extract(g.value,'$.reason') as why, json_extract(g.value,'$.state') as state from runs r,json_each(r.result) g,json_each(g.value,'$.ids') i where r.id=? )
 select l.id,l.side,l.currency,l.residual,l.ref,m.why,m.state,d.action,d.reason,n.reason,l.amount
 from members m join ledger l on l.id=m.record
 left join reviews d on d.id=(select max(id) from reviews where record=l.id and action!='note')
 left join reviews n on n.id=(select max(id) from reviews where record=l.id)
 where l.residual!=0 or l.amount=0 order by l.id")?;
    let mut rows = stmt.query([run])?;
    let mut items = vec![];
    let mut totals = BTreeMap::<(String, String), i128>::new();
    let mut count = 0u64;
    let mut last = None;
    while let Some(r) = rows.next()? {
        let id = r.get::<_, i64>(0)?;
        if last == Some(id) {
            return Err("Overlapping group membership".into());
        }
        last = Some(id);
        let action = r
            .get::<_, Option<String>>(7)?
            .unwrap_or_else(|| "pending".into());
        if !status.is_empty() && status != action && !(status == "pending" && action == "reopen") {
            continue;
        }
        let why: String = r.get(5)?;
        let state: String = r.get(6)?;
        let amount: i64 = r.get(3)?;
        let category = match (state.as_str(), why.as_str()) {
            ("Limited", _) => "limit",
            ("Automatic", _) => "reversed",
            (_, "duplicate") => "duplicate",
            (_, "fee conflict" | "possible missing fee") => "fee",
            (_, "missing counterpart") => "missing",
            (_, "date" | "date within window") => "date",
            (_, "currency") => "currency",
            (_, "direction") => "direction",
            (_, "amount" | "amount within tolerance" | "zero amount" | "payout variance") => {
                "amount"
            }
            (_, "ambiguous" | "rule conflict") => "conflict",
            (_, "input") => "input",
            _ if amount != r.get::<_, i64>(10)? => "partial",
            _ => "proposal",
        };
        if !selected.is_empty() && selected != category {
            continue;
        }
        let side: String = r.get(1)?;
        let currency: String = r.get(2)?;
        *totals.entry((side.clone(), currency.clone())).or_default() += i128::from(amount).abs();
        if count >= offset && items.len() < 100 {
            items.push(json!({"id":id,"side":side,"currency":currency,"residual":amount.to_string(),"ref":r.get::<_,String>(4)?,"category":category,"evidence":why,"status":action,"reason":r.get::<_,Option<String>>(8)?,"latest":r.get::<_,Option<String>>(9)?}));
        }
        count += 1;
    }
    let totals=totals.into_iter().map(|((side,currency),gross)|json!({"side":side,"currency":currency,"gross":gross.to_string()})).collect::<Vec<_>>();
    Ok(json!({"items":items,"totals":totals,"count":count,"more":count>offset.saturating_add(100)}))
}
