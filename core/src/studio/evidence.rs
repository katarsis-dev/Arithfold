use super::*;
use std::collections::{HashMap, HashSet};

pub(super) fn page(db: &Connection, v: &Value) -> Result<Value> {
    let offset = v["offset"].as_u64().unwrap_or(0);
    let mut result = json!({});
    let mut items = Vec::new();
    match text(v, "op")? {
        "issues" => {
            let mut stmt=db.prepare("select i.rowid,i.source,s.name,i.rowno,i.reason from issues i join sources s on s.id=i.source order by i.rowid limit 101 offset ?")?;
            let mut rows = stmt.query([offset])?;
            while let Some(row) = rows.next()? {
                items.push(json!({"id":row.get::<_,i64>(0)?,"source":row.get::<_,i64>(1)?,"name":row.get::<_,String>(2)?,"line":row.get::<_,i64>(3)?,"reason":row.get::<_,String>(4)?}));
            }
        }
        "decisions" => {
            let mut stmt=db.prepare("select d.id,d.run,d.action,d.reason,d.undo,r.rule,case when d.action='fx' then (select json_extract(details,'$.proposal') from audit where action='FX evidence' and json_extract(details,'$.decision')=d.id) end from decisions d join runs r on d.run=r.id where (?1=0 or d.run=?1) order by d.id desc limit 101 offset ?2")?;
            let mut legs=db.prepare("select record,value,currency,side from allocations join records on record=records.id where decision=? order by record")?;
            let mut rows = stmt.query(params![v["run"].as_i64().unwrap_or(0), offset])?;
            while let Some(row) = rows.next()? {
                let id: i64 = row.get(0)?;
                let amounts=legs.query_map([id],|r|Ok(json!({"record":r.get::<_,i64>(0)?,"value":r.get::<_,i64>(1)?.to_string(),"currency":r.get::<_,String>(2)?,"side":r.get::<_,String>(3)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
                items.push(json!({"id":id,"run":row.get::<_,i64>(1)?,"action":row.get::<_,String>(2)?,"reason":row.get::<_,String>(3)?,"undo":row.get::<_,Option<i64>>(4)?,"rule":row.get::<_,i64>(5)?,"legs":amounts,"conversion":row.get::<_,Option<String>>(6)?.map(|s|serde_json::from_str::<Value>(&s)).transpose()?}));
            }
        }
        "groups" => {
            let run = number(v, "run")?;
            let (rule,config,stale):(i64,String,bool)=db.query_row("select rule,config,exists(select 1 from stale where run=runs.id) from runs join rules on rule=rules.id where runs.id=?",[run],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?.ok_or("Unknown run")?;
            result = json!({"run":run,"rule":rule,"config":serde_json::from_str::<Value>(&config)?,"stale":stale});
            let component = v["component"].as_u64();
            let member_offset = if component.is_some() {
                v["memberOffset"].as_u64().unwrap_or_default()
            } else {
                0
            };
            let mut stmt=db.prepare("select j.value,j.key from runs,json_each(result) j where runs.id=?1 and (?2='' or json_extract(j.value,'$.state')=?2) and (?4 is null or j.key=?4) order by j.key limit 101 offset ?3")?;
            let mut rows = stmt.query(params![
                run,
                v["state"].as_str().unwrap_or_default(),
                offset,
                component
            ])?;
            let mut wanted = HashSet::new();
            while let Some(row) = rows.next()? {
                let mut group: Value = serde_json::from_str(&row.get::<_, String>(0)?)?;
                group["component"] = json!(row.get::<_, i64>(1)?);
                bound_group(&mut group, member_offset)?;
                for id in group["ids"].as_array().ok_or("Invalid group")? {
                    wanted.insert(id.as_i64().ok_or("Invalid member")?);
                }
                items.push(group);
            }
            let mut stmt = db.prepare(
                "select j.value from runs,json_each(inputs,'$.records') j where runs.id=?",
            )?;
            let mut rows = stmt.query([run])?;
            let mut evidence = HashMap::new();
            while let Some(row) = rows.next()? {
                let fields: Value = serde_json::from_str(&row.get::<_, String>(0)?)?;
                let id = fields[0].as_i64().ok_or("Invalid record")?;
                if wanted.contains(&id) {
                    evidence.insert(id,json!({"id":id,"side":fields[1],"original":fields[2].to_string(),"residual":fields[3].to_string(),"day":fields[4],"currency":fields[5],"ref":fields[6],"namespace":fields[7],"manual":fields[9],"party":fields[10]}));
                }
            }
            for group in &mut items {
                let mut inputs = vec![];
                for id in group["ids"].as_array().ok_or("Invalid group")? {
                    inputs.push(
                        evidence
                            .remove(&id.as_i64().ok_or("Invalid member")?)
                            .ok_or("Snapshot incomplete")?,
                    )
                }
                group["inputs"] = Value::Array(inputs);
            }
        }
        _ => return Err("Unknown evidence view".into()),
    }
    result["kind"] = v["op"].clone();
    result["more"] = json!(items.len() > 100);
    items.truncate(100);
    result["items"] = Value::Array(items);
    Ok(result)
}
// One record's incident links, always measured from the frozen run input.
// Candidate amounts never contribute to the allocated total.
pub(super) fn graph(db: &Connection, v: &Value, cancel: &impl Fn() -> bool) -> Result<Value> {
    let run = number(v, "run")?;
    let record = number(v, "record")?;
    let offset = v["offset"].as_u64().unwrap_or(0);
    let filter = v["state"].as_str().unwrap_or("");
    let (side,ccy,input):(String,String,i64)=db.query_row("select j.value->>1,j.value->>5,j.value->>3 from runs,json_each(inputs,'$.records') j where runs.id=?1 and j.value->>0=?2",[run,record],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    let mut edges = Vec::new();
    let mut count = 0;
    let mut emit = |edge: Value| {
        if filter.is_empty() || edge["state"] == filter {
            if count >= offset && edges.len() < 12 {
                edges.push(edge)
            }
            count += 1;
        }
    };
    let mut posted = 0i64;
    let mut decisions=db.prepare("select d.id,d.reason,a.value,b.record,u.id,other.side,b.value,other.currency from allocations a join decisions d on d.id=a.decision join allocations b on b.decision=d.id and b.record<>a.record join records other on other.id=b.record left join decisions u on u.undo=d.id where a.record=? and d.run=? and d.undo is null order by d.id")?;
    let mut entries = decisions.query([record, run])?;
    while let Some(entry) = entries.next()? {
        if cancel() {
            return Err("Cancelled".into());
        }
        let other: i64 = entry.get(3)?;
        let undo: Option<i64> = entry.get(4)?;
        let amount: i64 = entry.get(2)?;
        let focus = json!({"currency":ccy,"amount":amount.to_string()});
        let counterpart = json!({"currency":entry.get::<_,String>(7)?,"amount":entry.get::<_,i64>(6)?.to_string()});
        let (bank, ledger, from, to) = if Side::parse(&side)?.left() {
            (record, other, focus, counterpart)
        } else {
            (other, record, counterpart, focus)
        };
        let state = if undo.is_some() {
            "Reversed"
        } else {
            posted = posted.checked_add(amount).ok_or("Allocation overflow")?;
            "Confirmed"
        };
        emit(
            json!({"bank":bank,"ledger":ledger,"from":from,"to":to,"role":if Side::parse(&side)?.left(){entry.get::<_,String>(5)?}else{side.clone()},"state":state,"decision":entry.get::<_,i64>(0)?,"undo":undo,"amount":amount.to_string(),"reason":entry.get::<_,String>(1)?}),
        );
    }
    let (state,reason,pairs,proposal):(String,String,String,Option<String>)=db.query_row("select g.value->>'state',g.value->>'reason',g.value->'pairs',g.value->'proposal' from runs,json_each(result) g where runs.id=?1 and exists(select 1 from json_each(g.value,'$.ids') where value=?2)",[run,record],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?;
    let proposal: Option<Value> = proposal.as_deref().map(serde_json::from_str).transpose()?;
    if state != "Automatic" {
        let mut pairs_stmt = db.prepare(
            "select value from json_each(?1) where value->>'bank'=?2 or value->>'ledger'=?2",
        )?;
        let mut links = pairs_stmt.query(params![pairs, record])?;
        while let Some(link) = links.next()? {
            if cancel() {
                return Err("Cancelled".into());
            }
            let mut pair: Value = serde_json::from_str(&link.get::<_, String>(0)?)?;
            pair["amount"] = pair["proposed"].clone();
            pair["state"] = json!(if reason == "rule conflict" || pair["amount"].is_null() {
                "Conflict"
            } else if matches!(reason.as_str(), "ambiguous" | "duplicate") {
                "Ambiguous"
            } else {
                "Proposed"
            });
            emit(pair);
        }
    }
    let left = input.checked_sub(posted).ok_or("Residual overflow")?;
    Ok(
        json!({"run":run,"proposal":proposal,"focus":{"id":record,"currency":ccy,"side":side,"input":input.to_string(),"allocated":posted.to_string(),"residual":left.to_string()},"reason":reason,"state":state,"count":count,"edges":edges,"offset":offset}),
    )
}
// Only trim the presentation copy, never the stored result or solver input.
pub(super) fn bound_group(group: &mut Value, offset: u64) -> Result<()> {
    const PAGE: usize = 24;
    let offset = usize::try_from(offset)?;
    let ids = group["ids"].as_array_mut().ok_or("Invalid group")?;
    let members = ids.len();
    if offset >= members {
        return Err("Invalid member offset".into());
    }
    *ids = ids.iter().skip(offset).take(PAGE).cloned().collect();
    let pairs = group["pairs"].as_array_mut().ok_or("Invalid pair list")?;
    let total = pairs.len();
    pairs.truncate(PAGE);
    group["members"] = json!(members);
    group["memberOffset"] = json!(offset);
    group["pairCount"] = json!(total);
    Ok(())
}
