use super::*;
use std::collections::{BTreeMap, HashMap};

// Compare the historical engine output, not a reconstruction using today's
// rules, corrections, or later manual decisions.
struct Index<'a> {
    groups: HashMap<usize, &'a Value>,
    summary: Value,
}
fn index<'a>(groups: &'a [Value], rows: &[Row], cancel: &impl Fn() -> bool) -> Result<Index<'a>> {
    let mut by_id = HashMap::new();
    let mut automatic = 0;
    let mut conflicts = 0;
    let mut ambiguous = 0;
    let mut limited = 0;
    for g in groups {
        if cancel() {
            return Err("Cancelled".into());
        }
        match text(g, "state")? {
            "Automatic" => automatic += 1,
            "Review" => conflicts += 1,
            "Limited" => limited += 1,
            "Unmatched" => (),
            _ => return Err("Invalid frozen state".into()),
        }
        ambiguous += usize::from(ambiguous_group(g));
        for id in g["ids"].as_array().ok_or("Invalid frozen group")? {
            let key = usize::try_from(id.as_u64().ok_or("Invalid record")?)?;
            if by_id.insert(key, g).is_some() {
                return Err("Overlapping groups".into());
            }
        }
    }
    let mut totals = BTreeMap::<String, i128>::new();
    let mut open = 0;
    let mut covered = 0;
    for r in rows.iter().filter(|r| r.residual != 0) {
        let g = by_id.get(&r.id).ok_or("Missing frozen record")?;
        open += 1;
        let side = r.side.code();
        let sum = totals.entry(format!("{side} {}", r.currency)).or_default();
        if g["state"] == "Automatic" {
            covered += 1
        } else {
            *sum += i128::from(r.residual);
        }
    }
    let residuals: BTreeMap<_, _> = totals
        .into_iter()
        .map(|(k, v)| (k, v.to_string()))
        .collect();
    Ok(Index {
        groups: by_id,
        summary: json!({"automatic":automatic,"review":conflicts,"ruleConflicts":groups.iter().filter(|g|g["reason"]=="rule conflict").count(),"ambiguous":ambiguous,"limited":limited,"openInputs":open,"covered":covered,"residuals":residuals}),
    })
}
fn ambiguous_group(g: &Value) -> bool {
    matches!(
        g["reason"].as_str(),
        Some("duplicate" | "ambiguous" | "rule conflict")
    )
}
fn describe(g: &Value, r: &Row) -> Value {
    let posted = if g["state"] == "Automatic" {
        r.residual
    } else {
        0
    };
    json!({"state":g["state"],"reason":g["reason"],"posted":posted.to_string(),"residual":(r.residual-posted).to_string(),"ids":g["ids"].as_array().map(|ids|&ids[..ids.len().min(64)]),"members":g["ids"].as_array().map(Vec::len)})
}
// Optional externally reviewed outcomes, scoped to frozen bank row IDs. A dash
// means no automatic link is expected, not that manual settlement is invalid.
fn reviewed(
    v: &Value,
    rows: &[Row],
    baseline: &Index,
    candidate: &Index,
    cancel: &impl Fn() -> bool,
) -> Result<Value> {
    let Some(raw) = v.get("labels") else {
        return Ok(Value::Null);
    };
    let raw = raw
        .as_str()
        .filter(|s| s.len() <= 4 * 1024 * 1024)
        .ok_or("Use at most 4 MiB of bank labels")?;
    if raw.trim().is_empty() {
        return Ok(Value::Null);
    }
    let open: HashMap<_, _> = rows
        .iter()
        .filter(|r| r.residual != 0)
        .map(|r| (r.id, r.side))
        .collect();
    let mut expected = BTreeMap::new();
    let mut taken = std::collections::HashSet::new();
    for (i, line) in raw.lines().enumerate() {
        if cancel() {
            return Err("Cancelled".into());
        }
        if line.trim().is_empty() {
            continue;
        }
        let invalid = || {
            format!(
                "Label line {}: use a unique open bank ID, then a unique open ledger ID or -",
                i + 1
            )
        };
        let id = |s: &str, side: Side| {
            s.trim()
                .parse::<usize>()
                .ok()
                .filter(|n| {
                    s.trim().bytes().all(|b| b.is_ascii_digit()) && open.get(n) == Some(&side)
                })
                .ok_or_else(invalid)
        };
        let (a, b) = line.split_once(',').ok_or_else(invalid)?;
        let bank = id(a, Side::Bank)?;
        let target = if b.trim() == "-" {
            None
        } else {
            let n = id(b, Side::Ledger)?;
            if !taken.insert(n) {
                return Err(invalid().into());
            }
            Some(n)
        };
        if expected.insert(bank, target).is_some() {
            return Err(invalid().into());
        }
    }
    let mut old = 0;
    let mut new = 0;
    let mut resolved = 0;
    let mut introduced = 0;
    let mut examples = vec![];
    for (&bank, &target) in &expected {
        if cancel() {
            return Err("Cancelled".into());
        }
        let actual = |index: &Index| -> Result<Option<usize>> {
            let g = index.groups.get(&bank).ok_or("Missing labeled record")?;
            if g["state"] != "Automatic" {
                return Ok(None);
            }
            let pair = &g["pairs"][0];
            if pair["bank"] != bank {
                return Err("Invalid automatic bank evidence".into());
            }
            Ok(Some(usize::try_from(
                pair["ledger"].as_u64().ok_or("Missing automatic ledger")?,
            )?))
        };
        let before = actual(baseline)?;
        let after = actual(candidate)?;
        old += usize::from(before != target);
        new += usize::from(after != target);
        resolved += usize::from(before != target && after == target);
        introduced += usize::from(before == target && after != target);
        if examples.len() < 25 && (before != target || after != target) {
            examples.push(json!({"bank":bank,"expected":target,"before":before,"after":after}));
        }
    }
    Ok(
        json!({"count":expected.len(),"baselineErrors":old,"candidateErrors":new,"resolved":resolved,"newErrors":introduced,"examples":examples,"hash":digest(&serde_json::to_vec(&expected)?)}),
    )
}
pub(super) fn compare(
    db: &Connection,
    v: &Value,
    cancel: &impl Fn() -> bool,
    progress: &impl Fn(&'static str, usize),
) -> Result<Value> {
    let run = number(v, "run")?;
    let version = number(v, "version")?;
    let (basis, inputs, output, config): (i64, String, String, String) = db.query_row(
        "select rule,inputs,result,config from runs join rules on rules.id=? where runs.id=?",
        params![version, run],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    let selected = composition::resolve(db, &serde_json::from_str(&config)?)?;
    let snapshot: Value = serde_json::from_str(&inputs)?;
    let mut rows = vec![];
    for fields in snapshot["records"]
        .as_array()
        .ok_or("Missing input snapshot")?
    {
        if cancel() {
            return Err("Cancelled".into());
        }
        if rows.len() % 1024 == 0 {
            progress("Reading frozen inputs", rows.len())
        }
        let mut legacy = fields.as_array().ok_or("Invalid frozen row")?.clone();
        let party: Option<String> = if legacy.len() == 11 {
            serde_json::from_value(legacy.remove(10))?
        } else {
            None
        };
        let (id, role, amount, residual, day, currency, reference, namespace, note, review): (
            usize,
            String,
            i64,
            i64,
            String,
            String,
            String,
            String,
            String,
            bool,
        ) = serde_json::from_value(Value::Array(legacy))?;
        let side = Side::parse(&role)?;
        rows.push(Row {
            id,
            side,
            amount,
            residual,
            day: date(&day)?.num_days_from_ce(),
            currency,
            reference,
            namespace,
            note,
            party,
            review,
        });
    }
    drop(snapshot);
    let original: Vec<Value> = serde_json::from_str(&output)?;
    let baseline = index(&original, &rows, cancel)?;
    let components = composition::reconcile(&rows, &selected, cancel)?;
    let (_, simulated) = explain(&rows, &components, cancel, progress)?;
    let candidate = index(&simulated, &rows, cancel)?;
    let labels = reviewed(v, &rows, &baseline, &candidate, cancel)?;
    let mut changes = vec![];
    let mut changed = 0;
    let mut newly_ambiguous = 0;
    let mut allocations = 0;
    let offset = v["offset"].as_u64().unwrap_or_default();
    let mut equal = HashMap::new();
    let mut previous = std::collections::HashSet::new();
    let mut next = std::collections::HashSet::new();
    for r in &rows {
        if cancel() {
            return Err("Cancelled".into());
        }
        let (Some(&a), Some(&b)) = (baseline.groups.get(&r.id), candidate.groups.get(&r.id)) else {
            continue;
        };
        let key = (a["ids"][0].as_u64(), b["ids"][0].as_u64());
        if *equal.entry(key).or_insert_with(|| a == b) {
            continue;
        }
        previous.insert(key.0);
        next.insert(key.1);
        newly_ambiguous += usize::from(!ambiguous_group(a) && ambiguous_group(b));
        allocations += usize::from(
            (a["state"] == "Automatic" || b["state"] == "Automatic")
                && (a["state"] != b["state"] || a["ids"] != b["ids"]),
        );
        if changed >= offset && changes.len() < 100 {
            changes.push(json!({"id":r.id,"currency":r.currency,"before":describe(a,r),"after":describe(b,r)}));
        }
        changed += 1;
    }
    Ok(
        json!({"run":run,"version":version,"basis":basis,"labels":labels,"inputHash":digest(inputs.as_bytes()),"baseline":baseline.summary,"candidate":candidate.summary,"changedRecords":changed,"changedBaselineGroups":previous.len(),"changedCandidateGroups":next.len(),"newAmbiguousRecords":newly_ambiguous,"changedLegs":allocations,"changes":changes}),
    )
}
