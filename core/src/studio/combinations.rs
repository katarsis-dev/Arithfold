use super::*;
const MAX_SIDE: usize = 8;
const NEIGHBORS: usize = 64;
const STATES: usize = 100_000;

// Lexicographic combinations in increasing cardinality, without constructing
// the powerset. Advance only after the current pair has been counted.
fn advance(indices: &mut Vec<usize>, size: usize) -> bool {
    let k = indices.len();
    for i in (0..k).rev() {
        if indices[i] < size - k + i {
            indices[i] += 1;
            for j in i + 1..k {
                indices[j] = indices[j - 1] + 1;
            }
            return true;
        }
    }
    if k >= size.min(MAX_SIDE) {
        return false;
    }
    *indices = (0..=k).collect();
    true
}
fn sum(rows: &[(i64, i64)], indices: &[usize]) -> i128 {
    indices.iter().map(|&i| i128::from(rows[i].1)).sum()
}
fn ids(rows: &[(i64, i64)], indices: &[usize]) -> Vec<i64> {
    indices.iter().map(|&i| rows[i].0).collect()
}

pub(super) fn search(
    db: &Connection,
    v: &Value,
    cancel: &impl Fn() -> bool,
    progress: &impl Fn(&'static str, usize),
) -> Result<Value> {
    let run = number(v, "run")?;
    let record = number(v, "record")?;
    let offset = v["offset"].as_u64().unwrap_or(0);
    let key = match text(v, "by")? {
        "day" => "day",
        "ref" => "ref",
        _ => return Err("Choose date or reference".into()),
    };
    let (unit,identity,amount):(String,String,i64)=db.query_row(&format!("select currency,{key},residual from ledger where id=? and residual<>0 and day<=(select end from project) and ?=(select max(id) from runs where id not in (select run from stale))"),[record,run],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?.ok_or("Choose an outstanding record from the current run")?;
    if identity.is_empty() {
        return Err("No reference; search by date instead".into());
    }
    let mut stmt=db.prepare(&format!("select id,residual from ledger where instr(?1,side)>0 and currency=?2 and {key}=?3 and day<=(select end from project) and residual!=0 and (residual>0)=?4 order by id limit ?5"))?;
    let mut load = |role: &str| -> Result<Vec<(i64, i64)>> {
        Ok(stmt
            .query_map(
                params![role, unit, identity, amount > 0, NEIGHBORS + 1],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?
            .collect::<rusqlite::Result<_>>()?)
    };
    let ar = workflow(db)? == Some(Workflow::Receivable);
    let left = load(if ar { "I" } else { "B" })?;
    let right = load(if ar { "PC" } else { "L" })?;
    let mut states = 0;
    let mut count = 0u64;
    let mut items = vec![];
    let mut reason = None;
    if left.is_empty() || right.is_empty() {
        return Ok(
            json!({"status":"Unmatched","currency":unit,"reason":"missing counterpart","states":0,"count":0,"items":[]}),
        );
    }
    if left.len().max(right.len()) > NEIGHBORS {
        reason = Some("neighbor limit");
    } else {
        let mut a = vec![0];
        'outer: loop {
            let total = sum(&left, &a);
            let mut b = vec![0];
            loop {
                if states == STATES {
                    reason = Some("state limit");
                    break 'outer;
                }
                if states % 1024 == 0 {
                    progress("Checking group totals", states);
                    if cancel() {
                        return Err("Cancelled".into());
                    }
                }
                states += 1;
                if total == sum(&right, &b)
                    && (a.iter().any(|&i| left[i].0 == record)
                        || b.iter().any(|&i| right[i].0 == record))
                {
                    if count >= offset && items.len() < 25 {
                        items.push(json!({"left":ids(&left,&a),"right":ids(&right,&b),"total":total.to_string()}));
                    }
                    count += 1;
                }
                if !advance(&mut b, right.len()) {
                    break;
                }
            }
            if !advance(&mut a, left.len()) {
                break;
            }
        }
    }
    Ok(
        json!({"status":if reason.is_some(){"LIMITED"}else if count>0{"Review"}else{"Unmatched"},"reason":reason.unwrap_or(if count>0{"equal totals, links unassigned"}else{"no equal totals in scope"}),"states":states,"currency":unit,"count":count,"items":items}),
    )
}
// Per-member capacity is not an assignment of edges. Never split a shortfall
// between several records by guesswork, or use a payout variance as a fee.
pub(super) fn proposal(c: &bank::Component, rows: &[Row]) -> Option<Value> {
    if c.state != State::Review
        || c.reason == "rule conflict"
        || c.ids.len() > 2 * MAX_SIDE
        || rows.first()?.side.workflow() == Workflow::Bank
    {
        return None;
    }
    let members: Vec<_> = c
        .ids
        .iter()
        .map(|id| {
            rows.binary_search_by_key(id, |r| r.id)
                .ok()
                .map(|i| &rows[i])
        })
        .collect::<Option<_>>()?;
    let first = members.first()?;
    if first.reference.is_empty()
        || members.iter().any(|r| {
            r.residual <= 0 || r.currency != first.currency || r.reference != first.reference
        })
    {
        return None;
    }
    let mut totals = [0i128; 2];
    let mut counts = [0usize; 2];
    for r in &members {
        let i = usize::from(!r.side.left());
        totals[i] += i128::from(r.residual);
        counts[i] += 1;
    }
    if counts.iter().any(|&n| n == 0 || n > MAX_SIDE) {
        return None;
    }
    if first.side.workflow() == Workflow::Payout {
        if totals[0] != totals[1] || !members.iter().any(|r| r.side == Side::Deposit) {
            return None;
        }
    } else if c.pairs.len() != counts[0] * counts[1] || c.pairs.iter().any(|p| p.proposed.is_none())
    {
        return None;
    }
    let total = totals[0].min(totals[1]);
    let larger = usize::from(totals[1] > totals[0]);
    if totals[0] != totals[1] && counts[larger] != 1 {
        return None;
    }
    let legs: Vec<_> = members
        .iter()
        .map(|r| {
            let capacity = i128::from(r.residual);
            let amount = capacity.min(total);
            json!({"id":r.id,"amount":amount.to_string(),"remaining":(capacity-amount).to_string()})
        })
        .collect();
    Some(json!({"currency":first.currency,"total":total.to_string(),"legs":legs}))
}
