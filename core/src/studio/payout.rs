use super::*;

// A statement reference is a review block, never an automatic allocation.
// With one sale the links to each deduction and deposit are unambiguous in
// amount. Multiple sales require explicit, capacity-checked links.
pub(super) fn apply(db: &Connection, v: &Value, cancel: &impl Fn() -> bool) -> Result<Value> {
    let run = number(v, "run")?;
    let record = number(v, "record")?;
    let (batch,currency):(String,String)=db.query_row("select ref,currency from ledger where id=? and side in ('S','F','R','D') and residual>0 and ref<>'' and day<=(select end from project) and ?=(select max(id) from runs) and not exists(select 1 from stale where run=?)",[record,run,run],|r|Ok((r.get(0)?,r.get(1)?))).optional()?.ok_or("Choose an outstanding payout row with a batch reference in the current run")?;
    let mut stmt=db.prepare("select id,side,residual,currency from ledger where ref=? and residual<>0 and day<=(select end from project) order by id")?;
    let mut rows = stmt.query([&batch])?;
    let Batch {
        mut proof,
        sale_ids,
        deductions,
        issue,
    } = summarize(&mut rows, &batch, &currency, fee_rule(db, run)?, cancel)?;
    let hash = digest(&serde_json::to_vec(&(run, &proof))?);
    if v["op"] == "payout_preview" {
        proof["checksum"] = json!(hash);
        return Ok(proof);
    }
    if let Some(message) = issue {
        return Err(message.into());
    }
    if text(v, "expected")? != hash {
        return Err("Payout changed. Review again.".into());
    }
    let reason = text(v, "reason")?;
    let mut payload = json!({"run":run,"reason":reason});
    if sale_ids.len() > 1 {
        let edges = v["edges"]
            .as_array()
            .filter(|a| a.len() <= 64)
            .ok_or("Supply each sale allocation explicitly")?;
        let mut remaining = std::collections::HashMap::new();
        for item in proof["members"]
            .as_array()
            .ok_or("Missing payout members")?
        {
            remaining.insert(number(item, "id")?, text(item, "amount")?.parse::<i64>()?);
        }
        for edge in edges {
            let amount = text(edge, "amount")?.parse::<i64>()?;
            for key in ["left", "right"] {
                let available = remaining
                    .get_mut(&number(edge, key)?)
                    .ok_or("Link outside payout batch")?;
                if amount <= 0 || amount > *available {
                    return Err("Invalid payout capacity".into());
                }
                *available -= amount;
            }
        }
        if remaining.values().any(|n| *n != 0) {
            return Err("Allocate the complete payout batch".into());
        }
        payload["edges"] = v["edges"].clone();
    } else if deductions.len() == 1 {
        payload["left"] = json!(sale_ids[0]);
        payload["right"] = json!(deductions[0].0);
        payload["amount"] = json!(deductions[0].1.to_string());
    } else {
        payload["edges"] = Value::Array(
            deductions
                .iter()
                .map(|(id, n)| json!({"left":sale_ids[0],"right":id,"amount":n.to_string()}))
                .collect(),
        );
    }
    let decisions = decide(db, "allocate", &payload)?;
    audit(
        db,
        "payout evidence",
        json!({"run":run,"decisions":decisions,"proof":proof}),
    )?;
    Ok(decisions)
}

fn fee_rule(db: &Connection, run: i64) -> Result<Option<bank::Fee>> {
    let config: String = db.query_row(
        "select config from rules join runs on rules.id=runs.rule where runs.id=?",
        [run],
        |r| r.get(0),
    )?;
    Ok(policy(&serde_json::from_str(&config)?)?.fee)
}
struct Batch {
    proof: Value,
    sale_ids: Vec<i64>,
    deductions: Vec<(i64, i64)>,
    issue: Option<&'static str>,
}
fn summarize(
    rows: &mut rusqlite::Rows<'_>,
    batch: &str,
    currency: &str,
    fee: Option<bank::Fee>,
    cancel: &impl Fn() -> bool,
) -> Result<Batch> {
    let mut sale_ids = vec![];
    let mut deductions = vec![];
    let mut members = vec![];
    let (mut gross, mut fees, mut refunds, mut deposits) = (0i128, 0i128, 0i128, 0i128);
    while let Some(row) = rows.next()? {
        if cancel() {
            return Err("Cancelled".into());
        }
        let id: i64 = row.get(0)?;
        let role: String = row.get(1)?;
        let amount: i64 = row.get(2)?;
        if amount <= 0 || row.get::<_, String>(3)? != currency {
            return Err("Check payout currencies and directions".into());
        }
        let value = i128::from(amount);
        match Side::parse(&role)? {
            Side::Sale => {
                sale_ids.push(id);
                gross += value
            }
            Side::Fee => fees += value,
            Side::Refund => refunds += value,
            Side::Deposit => deposits += value,
            _ => return Err("Unexpected payout role".into()),
        }
        if role != "S" {
            deductions.push((id, amount))
        }
        if members.len() < 100 {
            members.push(json!({"id":id,"role":role,"amount":amount.to_string()}))
        }
    }
    let net = gross - fees - refunds;
    let variance = net - deposits;
    let limited =
        sale_ids.len() > bank::PAYOUT_SIDE_LIMIT || deductions.len() > bank::PAYOUT_SIDE_LIMIT;
    let issue = if limited {
        Some("LIMITED: more than eight records on one side")
    } else if deposits == 0 || gross == 0 {
        Some("Missing sale or deposit")
    } else if variance != 0 {
        Some("Unexplained variance. Check fees, refunds and deposits.")
    } else {
        None
    };
    let mut proof = json!({"batch":batch,"currency":currency,"members":members,"multiple":sale_ids.len()>1,"count":sale_ids.len()+deductions.len(),"gross":gross.to_string(),"fees":fees.to_string(),"refunds":refunds.to_string(),"net":net.to_string(),"deposits":deposits.to_string(),"variance":variance.to_string(),"issue":issue});
    if let Some(rule) = fee.filter(|f| f.currency == currency.as_bytes()) {
        proof["expectedFee"] = json!(rule.minor.to_string());
        proof["feeStatus"] = json!(rule.status(fees, variance));
    }
    Ok(Batch {
        proof,
        sale_ids,
        deductions,
        issue,
    })
}

// Reconstruct the complete statement from historical legs, not today's residuals.
pub(super) fn verify(db: &Connection, cancel: &impl Fn() -> bool) -> Result<()> {
    let mut pending = std::collections::HashSet::new();
    let mut originals=db.prepare("select distinct d.id from decisions d join allocations a on d.id=a.decision join records r on r.id=a.record where d.undo is null and r.side='S'")?;
    for id in originals.query_map([], |r| r.get::<_, i64>(0))? {
        pending.insert(id?);
    }
    let mut events = db.prepare("select details from audit where action='payout evidence'")?;
    let mut source = events.query([])?;
    let mut statement=db.prepare("select r.id,r.side,sum(a.value),r.currency from json_each(?1) ids join decisions d on d.id=ids.value join allocations a on a.decision=d.id join records r on r.id=a.record where d.run=?2 and r.ref=?3 group by r.id order by r.id")?;
    while let Some(row) = source.next()? {
        let event: Value = serde_json::from_str(&row.get::<_, String>(0)?)?;
        let proof = &event["proof"];
        let batch = text(proof, "batch")?;
        let currency = text(proof, "currency")?;
        let run = number(&event, "run")?;
        let ids = &event["decisions"];
        let keys = ids
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(std::slice::from_ref(ids));
        if keys.is_empty() || keys.len() > 64 {
            return Err("Invalid payout decision count".into());
        }
        for key in keys {
            if !pending.remove(&key.as_i64().ok_or("Bad payout ID")?) {
                return Err("Unknown or repeated payout decision".into());
            }
        }
        let mut rows = statement.query(params![ids.to_string(), run, batch])?;
        let actual = summarize(&mut rows, batch, currency, fee_rule(db, run)?, cancel)?;
        if actual.issue.is_some() || actual.proof != *proof {
            return Err("Payout evidence mismatch".into());
        }
    }
    if !pending.is_empty() {
        return Err("Missing payout evidence".into());
    }
    Ok(())
}
