use super::*;

// Rate is quote major units per one base major unit. Carry an exact rational
// in quote minor units until the single posting boundary.
fn proposal(fx: &Value, base: &str, quote: &str, amount: i64) -> Result<Value> {
    if amount <= 0
        || base == quote
        || text(fx, "base")? != base
        || text(fx, "quote")? != quote
        || text(fx, "policy")? != "half-even-v1"
        || fx.as_object().map(|m| m.len()) != Some(6)
    {
        return Err("Check FX direction and rounding policy".into());
    }
    date(text(fx, "day")?)?;
    text(fx, "evidence")?;
    let rate = text(fx, "rate")?;
    let (whole, fraction) = rate.split_once('.').unwrap_or((rate, ""));
    if !(1..=18).contains(&whole.len())
        || fraction.len() > 18
        || rate.ends_with('.')
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|c| c.is_ascii_digit())
    {
        return Err("Use a positive decimal rate".into());
    }
    let units = format!("{whole}{fraction}").parse::<i128>()?;
    let shift = (fraction.len() + money::precision(base)?) as i32 - money::precision(quote)? as i32;
    let den = 10i128.pow(shift.max(0) as u32);
    let pre = i128::from(amount)
        .checked_mul(units)
        .and_then(|n| n.checked_mul(10i128.pow((-shift).max(0) as u32)))
        .ok_or("FX calculation exceeds exact range")?;
    let (posted, diff) = money::post(pre, den)?;
    if posted <= 0 {
        return Err("Converted amount must be positive".into());
    }
    Ok(
        json!({"fx":fx,"amounts":[amount.to_string(),posted.to_string()],"preRound":pre.to_string(),"denominator":den.to_string(),"difference":diff.to_string()}),
    )
}
pub(super) fn apply(db: &Connection, v: &Value) -> Result<Value> {
    let run = number(v, "run")?;
    let a = number(v, "left")?;
    let b = number(v, "right")?;
    let leg = |id: i64, side: &str| -> Result<(String, i64)> {
        Ok(db.query_row("select currency,residual from ledger where id=? and side=? and day<=(select end from project) and ?=(select max(id) from runs where id not in (select run from stale))",params![id,side,run],|r|Ok((r.get(0)?,r.get(1)?))).optional()?.ok_or("Choose an invoice and a payment in the current run")?)
    };
    let (base, available) = leg(a, "I")?;
    let (quote, funds) = leg(b, "P")?;
    let amount = text(v, "amount")?.parse::<i64>()?;
    let mut result = proposal(&v["fx"], &base, &quote, amount)?;
    let posted = result["amounts"][1]
        .as_str()
        .ok_or("Missing quote")?
        .parse::<i64>()?;
    if amount > available || posted > funds {
        return Err("FX allocation exceeds available balance".into());
    }
    let checksum = digest(&serde_json::to_vec(&(
        run, a, b, available, funds, &result,
    ))?);
    if v["op"] == "fx_preview" {
        result["checksum"] = json!(checksum);
        result["remaining"] = json!([
            (available - amount).to_string(),
            (funds - posted).to_string()
        ]);
        return Ok(result);
    }
    if text(v, "expected")? != checksum {
        return Err("FX evidence or capacity changed. Preview again.".into());
    }
    let id = allocate(
        db,
        run,
        "fx",
        text(v, "reason")?,
        None,
        &[(a, amount), (b, posted)],
    )?;
    audit(db, "FX evidence", json!({"decision":id,"proposal":result}))?;
    Ok(json!(id))
}
/// Recompute both legs from the retained evidence, including reversed items.
pub(super) fn verify(db: &Connection, cancel: &impl Fn() -> bool) -> Result<()> {
    let mut proofs = std::collections::HashMap::new();
    let mut stmt = db.prepare("select details from audit where action='FX evidence'")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let mut event: Value = serde_json::from_str(&row.get::<_, String>(0)?)?;
        if proofs
            .insert(number(&event, "decision")?, event["proposal"].take())
            .is_some()
        {
            return Err("Duplicate FX evidence".into());
        }
    }
    let mut stmt=db.prepare("select d.id,i.currency,p.currency,a.value,b.value from decisions d join allocations a on d.id=a.decision join records i on i.id=a.record and i.side='I' join allocations b on d.id=b.decision join records p on p.id=b.record and p.side='P' where d.action='fx'")?;
    let mut rows = stmt.query([])?;
    let mut count = 0i64;
    while let Some(row) = rows.next()? {
        if cancel() {
            return Err("Cancelled".into());
        }
        let proof = proofs
            .remove(&row.get::<_, i64>(0)?)
            .ok_or("Missing FX evidence")?;
        let expected = proposal(
            &proof["fx"],
            &row.get::<_, String>(1)?,
            &row.get::<_, String>(2)?,
            row.get(3)?,
        )?;
        if expected != proof
            || expected["amounts"][1]
                .as_str()
                .and_then(|s| s.parse::<i64>().ok())
                != Some(row.get::<_, i64>(4)?)
        {
            return Err("FX allocation mismatch".into());
        }
        count += 1;
    }
    if !proofs.is_empty()
        || count
            != db.query_row(
                "select count(*) from decisions where action='fx'",
                [],
                |r| r.get::<_, i64>(0),
            )?
    {
        return Err("Invalid FX history".into());
    }
    Ok(())
}
