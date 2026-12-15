use super::*;
use std::collections::BTreeMap;

// Statement balances are period evidence. Never add them to the matchable ledger.
pub(super) fn record(db: &Connection, v: &Value) -> Result<Value> {
    let currency = text(v, "currency")?;
    money::precision(currency)?;
    let parse = |key: &str| -> Result<Option<String>> {
        let raw = v[key]
            .as_str()
            .ok_or("Enter a decimal or leave the balance blank")?
            .trim();
        if raw.is_empty() {
            return Ok(None);
        }
        Ok(Some(money::minor(raw, currency, '.')?.to_string()))
    };
    let (start, end): (String, String) =
        db.query_row("select start,end from project", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let evidence = json!({"start":start,"end":end,"currency":currency,"opening":parse("opening")?,"closing":parse("closing")?,"reason":text(v,"reason")?});
    audit(db, "bank statement", evidence)?;
    Ok(Value::Null)
}
#[derive(Default)]
struct Statement {
    changes: Vec<i64>,
    opening: Option<i64>,
    closing: Option<i64>,
    reason: Option<String>,
}
pub(super) fn summary(db: &Connection) -> Result<Vec<Value>> {
    let mut units = BTreeMap::<String, Statement>::new();
    let mut stmt=db.prepare("select currency,amount from records,project where side='B' and not opening and day between start and end")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        units
            .entry(row.get(0)?)
            .or_default()
            .changes
            .push(row.get(1)?);
    }
    let mut events=db.prepare("select details from audit,project where action='bank statement' and json_extract(details,'$.start')=start and json_extract(details,'$.end')=end order by audit.id")?;
    let mut rows = events.query([])?;
    while let Some(row) = rows.next()? {
        let e: Value = serde_json::from_str(&row.get::<_, String>(0)?)?;
        let unit = units.entry(text(&e, "currency")?.to_owned()).or_default();
        unit.opening = e["opening"].as_str().map(str::parse).transpose()?;
        unit.closing = e["closing"].as_str().map(str::parse).transpose()?;
        unit.reason = Some(text(&e, "reason")?.to_owned());
    }
    Ok(units.into_iter().map(|(currency,u)|{
 let net:i128=u.changes.iter().map(|n|i128::from(*n)).sum();
 json!({"currency":currency,"count":u.changes.len(),"net":net.to_string(),"opening":u.opening.map(|n|n.to_string()),"closing":u.closing.map(|n|n.to_string()),"difference":money::balance(u.opening,&u.changes,u.closing).map(|n|n.to_string()),"reason":u.reason})
 }).collect())
}
