use super::*;
use bank::Component;
use std::collections::{HashMap, HashSet};

// Composition refers only to immutable, non-composite versions in this project.
// No child policy can post, even if it was previously published with authority.
pub(super) fn resolve(db: &Connection, config: &Value) -> Result<Vec<(i64, Policy)>> {
    if config.get("sequence").is_none() {
        return Ok(vec![(0, policy(config)?)]);
    }
    if config["auto"] != false
        || !matches!(workflow(db)?, Some(Workflow::Bank | Workflow::Receivable))
        || config.as_object().is_none_or(|o| {
            o.keys()
                .any(|k| !matches!(k.as_str(), "id" | "op" | "auto" | "sequence" | "engine"))
        })
    {
        return Err("Compose versions as a separate manual bank or receivables policy".into());
    }
    let ids = config["sequence"]
        .as_array()
        .filter(|a| (2..=4).contains(&a.len()))
        .ok_or("Choose two to four versions")?;
    let mut rules = Vec::new();
    let mut seen = HashSet::new();
    for id in ids {
        let id = id
            .as_i64()
            .filter(|n| *n > 0 && seen.insert(*n))
            .ok_or("Use distinct version numbers")?;
        let raw: String = db
            .query_row("select config from rules where id=?", [id], |r| r.get(0))
            .optional()?
            .ok_or("Unknown version")?;
        let child: Value = serde_json::from_str(&raw)?;
        if child.get("sequence").is_some() {
            return Err("Nested rule sequences are not supported".into());
        }
        let mut p = policy(&child)?;
        p.auto = false;
        rules.push((id, p));
    }
    Ok(rules)
}
pub(super) fn publish_config(db: &Connection, v: &Value) -> Result<()> {
    let rules = resolve(db, v)?;
    if rules.len() == 1 {
        return publish(db, rules[0].1);
    }
    store_policy(
        db,
        json!({"auto":false,"engine":"rust-sequence-1","sequence":v["sequence"]}),
    )
}
fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

// Union whole components before ranking: a later alternative or limit must
// propagate to every connected record, not disappear behind an earlier match.
pub(super) fn reconcile(
    rows: &[Row],
    rules: &[(i64, Policy)],
    cancel: &impl Fn() -> bool,
) -> Result<Vec<Component>> {
    if rules.len() == 1 {
        return Ok(bank::reconcile(rows, rules[0].1, cancel)?);
    }
    let index: HashMap<_, _> = rows.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
    let mut parent: Vec<_> = (0..rows.len()).collect();
    let mut parts = Vec::new();
    for &(version, p) in rules {
        for c in bank::reconcile(rows, p, cancel)? {
            if cancel() {
                return Err("Cancelled".into());
            }
            let mut first = root(&mut parent, index[&c.ids[0]]);
            for id in &c.ids[1..] {
                let other = root(&mut parent, index[id]);
                parent[first.max(other)] = first.min(other);
                first = first.min(other);
            }
            parts.push((version, p.days, p.tolerance, c));
        }
    }
    let mut groups = Vec::new();
    let mut slots = HashMap::new();
    for (i, r) in rows.iter().enumerate() {
        let key = root(&mut parent, i);
        let slot = *slots.entry(key).or_insert_with(|| {
            let j = groups.len();
            groups.push(Component {
                ids: vec![],
                state: State::Unmatched,
                reason: "outside rule scope",
                pairs: vec![],
                applied: vec![],
                allocation: None,
            });
            j
        });
        groups[slot].ids.push(r.id);
    }
    let mut edges = HashMap::new();
    let mut degree = HashMap::<usize, usize>::new();
    for (version, days, tolerance, c) in parts {
        if cancel() {
            return Err("Cancelled".into());
        }
        let g = &mut groups[slots[&root(&mut parent, index[&c.ids[0]])]];
        if g.state == State::Limited {
            continue;
        }
        if c.state == State::Limited {
            g.state = State::Limited;
            g.reason = c.reason;
            g.pairs.clear();
            continue;
        }
        if g.reason == "outside rule scope"
            || (g.state == State::Unmatched && c.state == State::Review)
        {
            g.reason = c.reason;
        }
        if c.state == State::Review {
            g.state = State::Review;
        }
        if c.reason == "duplicate" && g.reason != "rule conflict" {
            g.reason = "duplicate";
        }
        for mut pair in c.pairs {
            let key = (pair.bank, pair.ledger);

            let evidence = bank::RuleEvidence {
                version,
                reason: pair.reason,
                proposed: pair.proposed,
                score: pair.score.take(),
                key: pair.matched_by.take(),
                days,
                tolerance,
            };
            if let Some(&pos) = edges.get(&key) {
                let saved: &mut bank::Pair = &mut g.pairs[pos];
                saved.rules.push(evidence);
                if saved.proposed != pair.proposed {
                    saved.proposed = None;
                    saved.reason = "rule conflict";
                    g.reason = "rule conflict";
                    g.state = State::Review;
                }
                continue;
            }
            let mut max = 0;
            for id in [pair.bank, pair.ledger] {
                let n = degree.entry(id).or_default();
                *n += 1;
                max = max.max(*n);
            }
            if max > 64 || g.pairs.len() >= 100_000 {
                g.state = State::Limited;
                g.reason = if max > 64 {
                    "neighbor limit"
                } else {
                    "state limit"
                };
                g.pairs.clear();
                break;
            }
            edges.insert(key, g.pairs.len());
            pair.rules.push(evidence);
            g.pairs.push(pair);
        }
    }
    for g in &mut groups {
        if g.state == State::Limited {
            continue;
        }
        if g.pairs.len() > 1 {
            g.state = State::Review;
            let first = &g.pairs[0].rules;
            if g.reason == "rule conflict"
                || g.pairs.iter().any(|p| {
                    p.rules
                        .iter()
                        .map(|e| e.version)
                        .ne(first.iter().map(|e| e.version))
                })
            {
                g.reason = "rule conflict"
            } else if g.reason != "duplicate" {
                g.reason = "ambiguous"
            }
        } else if g.pairs.len() == 1 && g.reason != "rule conflict" && g.reason != "duplicate" {
            g.reason = g.pairs[0].reason;
        }
    }
    Ok(groups)
}
