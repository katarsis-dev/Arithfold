use super::*;

pub(super) fn closed(db: &Connection, run: i64) -> Result<bool> {
    Ok(db.query_row("select coalesce((select action='finalize' from closures where run=? order by id desc limit 1),0)",[run],|r|r.get(0))?)
}
pub(super) fn scope(db: &Connection) -> Result<Value> {
    let mut stmt = db.prepare("select id,hash,config from sources order by id")?;
    let sources=stmt.query_map([],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"hash":r.get::<_,String>(1)?,"mapping":r.get::<_,String>(2)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(db.query_row("select name,entity,account,start,end from project",[],|r|Ok(json!({"name":r.get::<_,String>(0)?,"entity":r.get::<_,String>(1)?,"account":r.get::<_,String>(2)?,"start":r.get::<_,String>(3)?,"end":r.get::<_,String>(4)?,"sources":sources})))?)
}
pub(super) fn change(db: &Connection, v: &Value, cancel: &impl Fn() -> bool) -> Result<Value> {
    let run = number(v, "run")?;
    let action = text(v, "op")?;
    let reason = text(v, "reason")?;
    let (rule,config):(i64,String)=db.query_row("select rule,config from runs join rules on rules.id=runs.rule where runs.id=? and runs.id=(select max(id) from runs) and runs.id not in (select run from stale)",[run],|r|Ok((r.get(0)?,r.get(1)?))).optional()?.ok_or("Select the current completed run")?;
    let reopening = action == "reopen";
    if closed(db, run)? != reopening {
        return Err("Run status changed; refresh first".into());
    }
    let mut meta = json!({"run":run,"rule":rule,"reason":reason});
    let mut rows = vec![];
    if !reopening {
        let mut stmt=db.prepare("select id,side,currency,amount,residual,source,rowno,day,ref,note,case when opening then coalesce((select json_extract(config,'$.asOf') from sources where sources.id=ledger.source),'unknown') end,original from ledger where day<=(select end from project) order by id")?;
        let mut data = stmt.query([])?;
        let mut open = 0;
        while let Some(row) = data.next()? {
            if cancel() {
                return Err("Cancelled".into());
            }
            let amount: i64 = row.get(3)?;
            let residual: i64 = row.get(4)?;
            if residual != 0 {
                open += 1;
            }
            rows.push(json!({"id":row.get::<_,i64>(0)?,"side":row.get::<_,String>(1)?,"currency":row.get::<_,String>(2)?,"original":amount.to_string(),"allocated":(amount-residual).to_string(),"residual":residual.to_string(),"source":row.get::<_,i64>(5)?,"line":row.get::<_,i64>(6)?,"day":row.get::<_,String>(7)?,"ref":row.get::<_,String>(8)?,"note":row.get::<_,String>(9)?,"asOf":row.get::<_,Option<String>>(10)?,"historical":row.get::<_,Option<i64>>(11)?.map(|n|n.to_string())}));
        }
        review::annotate(db, &mut rows)?;
        let (issues,decision,review,limited):(i64,i64,i64,i64)=db.query_row("select (select count(*) from issues),coalesce((select max(id) from decisions),0),coalesce((select max(id) from reviews),0),(select count(*) from runs,json_each(runs.result) g where runs.id=? and json_extract(g.value,'$.state')='Limited')",[run],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
        meta = json!({"run":run,"rule":rule,"policy":serde_json::from_str::<Value>(&config)?,"scope":scope(db)?,"reason":reason,"count":rows.len(),"open":open,"issues":issues,"limited":limited,"decisionThrough":decision,"reviewThrough":review,"balances":statements::summary(db)?});
    }
    let snapshot = serde_json::to_string(&json!({"meta":meta,"rows":rows}))?;
    db.execute(
        "insert into closures(run,action,snapshot) values(?,?,?)",
        params![run, action, snapshot],
    )?;
    audit(
        db,
        action,
        json!({"run":run,"snapshot":db.last_insert_rowid(),"sha256":digest(snapshot.as_bytes()),"reason":reason}),
    )?;
    Ok(meta)
}
pub(super) fn list(db: &Connection) -> Result<Vec<Value>> {
    let mut stmt=db.prepare("select id,run,json_extract(snapshot,'$.meta.scope.end'),json_extract(snapshot,'$.meta.open'),json_extract(snapshot,'$.meta.count') from closures where action='finalize' order by id desc")?;
    let rows=stmt.query_map([],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"run":r.get::<_,i64>(1)?,"end":r.get::<_,String>(2)?,"open":r.get::<_,i64>(3)?,"count":r.get::<_,i64>(4)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}
// Detect accidental divergence, not a signature against a local administrator.
pub(super) fn verified_snapshots(
    db: &Connection,
    selected: Option<i64>,
    cancel: &impl Fn() -> bool,
) -> Result<Option<String>> {
    let mut hashes = std::collections::HashMap::new();
    let mut evidence =
        db.prepare("select action,details from audit where action in ('finalize','reopen')")?;
    let mut events = evidence.query([])?;
    while let Some(event) = events.next()? {
        if cancel() {
            return Err("Cancelled".into());
        }
        let details: Value = serde_json::from_str(&event.get::<_, String>(1)?)?;
        let id = number(&details, "snapshot")?;
        if selected.is_some_and(|n| n != id) {
            continue;
        }
        let proof = (
            event.get::<_, String>(0)?,
            number(&details, "run")?,
            text(&details, "sha256")?.to_owned(),
        );
        if hashes.insert(id, proof).is_some() {
            return Err("Duplicate snapshot evidence".into());
        }
    }
    let mut query =
        db.prepare("select id,run,action,snapshot from closures where ?1 is null or id=?1")?;
    let mut rows = query.query([selected])?;
    let mut result = None;
    while let Some(row) = rows.next()? {
        if cancel() {
            return Err("Cancelled".into());
        }
        let id: i64 = row.get(0)?;
        let action: String = row.get(2)?;
        let raw: String = row.get(3)?;
        if hashes.remove(&id) != Some((action.clone(), row.get(1)?, digest(raw.as_bytes()))) {
            return Err("Snapshot integrity check failed".into());
        }
        if selected.is_some() && action == "finalize" {
            result = Some(raw);
        }
    }
    if !hashes.is_empty() {
        return Err("Snapshot missing from history".into());
    }
    Ok(result)
}
pub(super) fn report(db: &Connection, v: &Value) -> Result<Value> {
    let id = number(v, "snapshot")?;
    let raw = verified_snapshots(db, Some(id), &|| false)?.ok_or("Missing finalized snapshot")?;
    let mut snap: Value = serde_json::from_str(&raw)?;
    let rows = snap["rows"].as_array_mut().ok_or("Invalid snapshot")?;
    let currency = v["currency"].as_str().unwrap_or("");
    let side = v["side"].as_str().unwrap_or("");
    let open = v["open"] == true;
    if !currency.is_empty() {
        money::precision(currency)?;
    }
    if !matches!(
        side,
        "" | "B" | "L" | "I" | "P" | "C" | "S" | "F" | "R" | "D"
    ) {
        return Err("Unknown source role".into());
    }
    rows.retain(|r| {
        (currency.is_empty() || r["currency"] == currency)
            && (side.is_empty() || r["side"] == side)
            && (!open || r["residual"] != "0")
    });
    let selected = rows.len();
    if v["op"] == "snapshot" {
        let offset = v["offset"].as_u64().unwrap_or(0) as usize;
        *rows = rows.iter().skip(offset).take(100).cloned().collect();
        if !currency.is_empty() || !side.is_empty() || open {
            snap["meta"]["selected"] = json!(selected);
        }
        return Ok(snap);
    }
    let meta = &snap["meta"];
    let scope = &meta["scope"];
    let mut csv = csv::Writer::from_writer(Vec::new());
    csv.write_record([
        "id",
        "side",
        "date",
        "currency",
        "ref",
        "note",
        "original_minor",
        "allocated_minor",
        "residual_minor",
        "source",
        "line",
        "review",
        "snapshot",
        "run",
        "rule",
        "from",
        "through",
        "outstanding_records",
        "import_issues",
        "limited_components",
        "currency_filter",
        "source_filter",
        "outstanding_only",
        "selected_records",
        "opening_as_of",
        "historical_original_minor",
        "period_bank_opening_minor",
        "period_bank_net_minor",
        "period_bank_closing_minor",
        "period_bank_difference_minor",
    ])?;
    // Period controls are not additive. Emit once per selected currency,
    // never recompute from a filtered subset or use current project values.
    let mut emitted = std::collections::HashSet::new();
    for r in snap["rows"].as_array().ok_or("Invalid rows")? {
        let mut fields = vec![];
        for key in [
            "id",
            "side",
            "day",
            "currency",
            "ref",
            "note",
            "original",
            "allocated",
            "residual",
            "source",
            "line",
            "review",
        ] {
            let value = &r[key];
            let mut s = match value {
                Value::Null => String::new(),
                Value::String(x) => x.clone(),
                _ => value.to_string(),
            };
            if matches!(key, "ref" | "note") {
                protect_cell(&mut s)
            }
            fields.push(s)
        }
        fields.extend([
            id.to_string(),
            meta["run"].to_string(),
            meta["rule"].to_string(),
            scope["start"].as_str().unwrap_or_default().into(),
            scope["end"].as_str().unwrap_or_default().into(),
            meta["open"].to_string(),
            meta["issues"].to_string(),
            meta["limited"].to_string(),
            currency.into(),
            side.into(),
            open.to_string(),
            selected.to_string(),
        ]);
        fields.extend(opening_fields(
            r["asOf"].as_str(),
            r["historical"].as_str().map(str::to_owned),
        ));
        if matches!(r["side"].as_str(), Some("B" | "L")) && emitted.insert(text(r, "currency")?) {
            let control = meta["balances"]
                .as_array()
                .and_then(|list| list.iter().find(|item| item["currency"] == r["currency"]));
            for name in ["opening", "net", "closing", "difference"] {
                fields.push(
                    control
                        .and_then(|item| item[name].as_str())
                        .unwrap_or("unavailable")
                        .to_owned(),
                );
            }
        } else {
            fields.extend([String::new(), String::new(), String::new(), String::new()]);
        }
        csv.write_record(fields)?;
    }
    let bytes = csv.into_inner()?;
    if v["op"] == "snapshot_csv" {
        audit(
            db,
            "snapshot export",
            json!({"snapshot":id,"sha256":digest(&bytes)}),
        )?;
    }
    Ok(Value::String(String::from_utf8(bytes)?))
}
