use std::collections::{HashMap, HashSet};
mod weighted;
pub use weighted::{Score, Weights};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Workflow {
    Bank,
    Receivable,
    Payout,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Bank,
    Ledger,
    Invoice,
    Payment,
    Credit,
    Sale,
    Fee,
    Refund,
    Deposit,
}
pub const PAYOUT_SIDE_LIMIT: usize = 8;
impl Side {
    pub fn parse(value: &str) -> Result<Self, &'static str> {
        match value {
            "B" => Ok(Self::Bank),
            "L" => Ok(Self::Ledger),
            "I" => Ok(Self::Invoice),
            "P" => Ok(Self::Payment),
            "C" => Ok(Self::Credit),
            "S" => Ok(Self::Sale),
            "F" => Ok(Self::Fee),
            "R" => Ok(Self::Refund),
            "D" => Ok(Self::Deposit),
            _ => Err("Unsupported source role"),
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::Bank => "B",
            Self::Ledger => "L",
            Self::Invoice => "I",
            Self::Payment => "P",
            Self::Credit => "C",
            Self::Sale => "S",
            Self::Fee => "F",
            Self::Refund => "R",
            Self::Deposit => "D",
        }
    }
    pub fn workflow(self) -> Workflow {
        match self {
            Self::Bank | Self::Ledger => Workflow::Bank,
            Self::Invoice | Self::Credit | Self::Payment => Workflow::Receivable,
            _ => Workflow::Payout,
        }
    }
    pub fn left(self) -> bool {
        matches!(self, Self::Bank | Self::Invoice | Self::Sale)
    }
}
#[derive(Clone, Debug)]
pub struct Row {
    pub id: usize,
    pub side: Side,
    pub amount: i64,
    pub residual: i64,
    pub day: i32,
    pub currency: String,
    pub reference: String,
    pub namespace: String,
    pub note: String,
    pub party: Option<String>,
    pub review: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Fee {
    pub currency: [u8; 3],
    pub minor: i64,
}
impl Fee {
    pub fn status(self, observed: i128, variance: i128) -> &'static str {
        let expected = i128::from(self.minor);
        if observed == expected && variance == 0 {
            "supported by fee lines"
        } else if observed == 0 && variance == expected {
            "possible missing fee"
        } else {
            "fee conflict"
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Scope {
    pub currency: [u8; 3],
    pub minimum: u64,
}
impl Scope {
    fn includes(self, r: &Row) -> bool {
        self.currency == r.currency.as_bytes() && r.residual.unsigned_abs() >= self.minimum
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    pub scope: Option<Scope>,
    pub steps: Option<[&'static str; 3]>,
    pub fee: Option<Fee>,
    pub auto: bool,
    pub reference: bool,
    pub movement: bool,
    pub text: bool,
    pub unicode_note: bool,
    pub days: u32,
    pub tolerance: u64,
    pub weighted: Option<Weights>,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            auto: true,
            reference: true,
            movement: true,
            text: false,
            unicode_note: false,
            days: 0,
            tolerance: 0,
            weighted: None,
            fee: None,
            scope: None,
            steps: None,
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum State {
    Automatic,
    Review,
    Unmatched,
    Limited,
}
#[derive(Debug, PartialEq, Eq)]
pub struct RuleEvidence {
    pub version: i64,
    pub reason: &'static str,
    pub proposed: Option<i64>,
    pub score: Option<Score>,
    pub key: Option<&'static str>,
    pub days: u32,
    pub tolerance: u64,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Pair {
    pub rules: Vec<RuleEvidence>,
    pub matched_by: Option<&'static str>,
    pub score: Option<Score>,
    pub bank: usize,
    pub ledger: usize,
    pub delta: Option<i128>,
    pub proposed: Option<i64>,
    pub days: u32,
    pub reason: &'static str,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Component {
    pub applied: Vec<&'static str>,
    pub ids: Vec<usize>,
    pub pairs: Vec<Pair>,
    pub state: State,
    pub reason: &'static str,
    pub allocation: Option<i64>,
}
#[derive(Hash, PartialEq, Eq)]
enum Key<'a> {
    Reference(&'a str),
    Movement(&'a str, i32, i64),
    Note(&'a str, String),
}

fn evidence(b: &Row, l: &Row, p: Policy) -> Pair {
    let days = b.day.abs_diff(l.day);
    let delta = (b.currency == l.currency).then(|| i128::from(b.residual) - i128::from(l.residual));
    let reason = if delta.is_none() {
        "currency"
    } else if b.residual.signum() != l.residual.signum() {
        "direction"
    } else if p.weighted.is_some() {
        "weighted evidence · review only"
    } else if b.side == Side::Invoice
        && (days <= p.days || (!b.reference.is_empty() && b.reference == l.reference))
    {
        if b.residual == l.residual {
            "settlement review"
        } else {
            "partial settlement"
        }
    } else if days > p.days {
        "date"
    } else if b.residual != l.residual {
        if b.residual.abs_diff(l.residual) <= p.tolerance {
            "amount within tolerance"
        } else {
            "amount"
        }
    } else if days != 0 {
        "date within window"
    } else if b.reference.trim().is_empty()
        || b.reference != l.reference
        || b.namespace.trim().is_empty()
        || b.namespace != l.namespace
    {
        "reference"
    } else if b.review || l.review || b.residual != b.amount || l.residual != l.amount {
        "input"
    } else if p.days > 0 || p.tolerance > 0 {
        "manual window"
    } else {
        "strict exact"
    };
    // Each alternative is independent; do not consume residuals or post a variance.
    let proposed = if matches!(reason, "currency" | "date" | "direction") {
        None
    } else if b.residual.unsigned_abs() <= l.residual.unsigned_abs() {
        Some(b.residual)
    } else {
        Some(l.residual)
    };
    Pair {
        rules: vec![],
        matched_by: None,
        score: p.weighted.map(|w| w.score(b, l)),
        proposed,
        bank: b.id,
        ledger: l.id,
        delta,
        days,
        reason,
    }
}

/// Build all overlap components before allocating. Hash maps are used only for
/// lookups; traversal and alternative order follow the stable input order.
fn normalized_note(r: &Row, policy: Policy) -> String {
    if policy.unicode_note {
        return weighted::normalized(&r.note).collect();
    }
    r.note
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
pub fn reconcile(
    rows: &[Row],
    policy: Policy,
    cancel: impl Fn() -> bool,
) -> Result<Vec<Component>, &'static str> {
    reconcile_with(
        rows,
        policy,
        |r| policy.text.then(|| normalized_note(r, policy)),
        cancel,
    )
}
// Slide a date interval over each opposite-side index. Query both directions
// so even a record omitted by a saturated neighborhood gets its own check.
fn window_links(
    rows: &[Row],
    p: Policy,
    links: &mut [Vec<usize>],
    buckets: &mut Vec<Vec<usize>>,
    cancel: &impl Fn() -> bool,
) -> Result<Vec<bool>, &'static str> {
    use std::collections::BTreeSet;
    let mut limited = vec![false; rows.len()];
    if p.weighted.is_none() && (!p.movement || (p.days == 0 && p.tolerance == 0)) {
        return Ok(limited);
    }
    let mut order: Vec<_> = (0..rows.len())
        .filter(|&i| rows[i].residual != 0 && p.scope.is_none_or(|s| s.includes(&rows[i])))
        .collect();
    order.sort_unstable_by_key(|&i| (rows[i].day, i));
    let key = |i: usize| {
        let r = &rows[i];
        (r.currency.as_str(), r.residual.signum(), r.residual, i)
    };
    for left in [true, false] {
        let mut active = BTreeSet::new();
        let (mut start, mut end) = (0, 0);
        for &i in &order {
            if cancel() {
                return Err("Cancelled");
            }
            let r = &rows[i];
            if r.side.left() != left
                || p.weighted
                    .is_some_and(|w| r.currency.as_bytes() != w.currency)
            {
                continue;
            }
            while end < order.len() && rows[order[end]].day <= r.day.saturating_add_unsigned(p.days)
            {
                let j = order[end];
                if rows[j].side.left() != left {
                    active.insert(key(j));
                }
                end += 1;
            }
            while start < end && rows[order[start]].day < r.day.saturating_sub_unsigned(p.days) {
                active.remove(&key(order[start]));
                start += 1;
            }
            let (ccy, sign, n, _) = key(i);
            let lo = (ccy, sign, n.saturating_sub_unsigned(p.tolerance), 0);
            let hi = (
                ccy,
                sign,
                n.saturating_add_unsigned(p.tolerance),
                usize::MAX,
            );
            let mut neighbors: Vec<_> = active.range(lo..=hi).take(65).map(|x| x.3).collect();
            if neighbors.is_empty() {
                continue;
            }
            limited[i] = neighbors.len() > 64;
            if let Some(w) = p.weighted {
                // Only the left pass emits eligible links. The reverse pass still
                // detects saturated blocks; never silently truncate a search.
                if !limited[i] {
                    if !left {
                        continue;
                    }
                    let mut accepted = Vec::new();
                    for j in neighbors {
                        if cancel() {
                            return Err("Cancelled");
                        }
                        if w.score(r, &rows[j]).total >= u16::from(w.minimum) {
                            accepted.push(j)
                        }
                    }
                    if accepted.is_empty() {
                        continue;
                    }
                    neighbors = accepted;
                }
            }
            neighbors.push(i);
            for &j in &neighbors {
                links[j].push(buckets.len());
            }
            buckets.push(neighbors);
        }
    }
    Ok(limited)
}
/// Internal strategy v1. Strategy keys only add competing candidates, never authority.
pub fn reconcile_with(
    rows: &[Row],
    policy: Policy,
    strategy: impl Fn(&Row) -> Option<String>,
    cancel: impl Fn() -> bool,
) -> Result<Vec<Component>, &'static str> {
    if policy.weighted.is_some()
        && (policy.auto
            || policy.reference
            || policy.movement
            || policy.text
            || rows
                .first()
                .is_some_and(|r| r.side.workflow() == Workflow::Payout))
    {
        return Err("Weighted review requires a separate manual rule for bank or receivables");
    }
    if policy.fee.is_some()
        && rows
            .first()
            .is_some_and(|r| r.side.workflow() != Workflow::Payout)
    {
        return Err("Fee checks require payouts");
    }
    if policy.scope.is_some()
        && (policy.auto
            || rows
                .first()
                .is_some_and(|r| r.side.workflow() == Workflow::Payout))
    {
        return Err("Scoped rules require manual bank or receivable review");
    }
    let mut supplemental = HashSet::new();
    let mut keys = HashMap::new();
    let mut buckets: Vec<Vec<usize>> = Vec::new();
    let mut adjacency = Vec::with_capacity(rows.len());
    let mut identities = HashSet::new();
    for (i, r) in rows.iter().enumerate() {
        if cancel() {
            return Err("Cancelled");
        }
        if r.side.workflow() != rows[0].side.workflow()
            || (r.side.workflow() != Workflow::Bank && (r.amount <= 0 || r.residual < 0))
        {
            return Err("Invalid receivable or mixed workflows");
        }
        if !identities.insert(r.id)
            || r.residual.unsigned_abs() > r.amount.unsigned_abs()
            || (r.residual != 0 && r.amount.signum() != r.residual.signum())
        {
            return Err("Invalid record identity or residual");
        }
        if r.side.workflow() == Workflow::Payout {
            continue;
        }
        if policy.scope.is_some_and(|s| !s.includes(r)) {
            adjacency.push(vec![]);
            continue;
        }
        let mut links = Vec::with_capacity(3);
        let mut add = |key| {
            let k = *keys.entry(key).or_insert_with(|| {
                buckets.push(Vec::new());
                buckets.len() - 1
            });
            buckets[k].push(i);
            links.push(k);
        };
        if policy.reference && !r.reference.is_empty() {
            add(Key::Reference(&r.reference));
        }
        if r.residual != 0 {
            if policy.movement && policy.days == 0 && policy.tolerance == 0 {
                add(Key::Movement(&r.currency, r.day, r.residual));
            }
            if let Some(key) =
                strategy(r).filter(|s| policy.weighted.is_none() && !s.trim().is_empty())
            {
                if key.len() > 32767 {
                    return Err("Oversized strategy key");
                }
                supplemental.insert(i);
                add(Key::Note(&r.currency, key));
            }
        }
        adjacency.push(links);
    }
    if rows
        .first()
        .is_some_and(|r| r.side.workflow() == Workflow::Payout)
    {
        let mut batches = HashMap::new();
        let mut totals = Vec::new();
        let mut groups: Vec<Component> = vec![];
        for r in rows.iter().filter(|r| r.residual != 0) {
            if cancel() {
                return Err("Cancelled");
            }
            let missing = r.reference.is_empty();
            let k = *batches
                .entry((&r.reference, &r.currency, missing.then_some(r.id)))
                .or_insert_with(|| {
                    totals.push((
                        0usize,
                        0usize,
                        0i128,
                        0i128,
                        policy
                            .fee
                            .filter(|fee| fee.currency == r.currency.as_bytes()),
                    ));
                    groups.push(Component {
                        applied: vec![],
                        ids: vec![],
                        pairs: vec![],
                        allocation: None,
                        state: State::Review,
                        reason: if missing {
                            "missing payout reference"
                        } else {
                            "payout statement review"
                        },
                    });
                    groups.len() - 1
                });
            groups[k].ids.push(r.id);
            let (sales, deposits, variance, fees, _) = &mut totals[k];
            if r.side == Side::Fee {
                *fees += i128::from(r.residual)
            }
            if r.side == Side::Sale {
                *sales += 1;
                *variance += i128::from(r.residual)
            } else {
                *variance -= i128::from(r.residual);
                *deposits += usize::from(r.side == Side::Deposit)
            }
        }
        for (g, (sales, deposits, variance, fees, fee)) in groups.iter_mut().zip(totals) {
            if let Some(order) = policy.steps {
                if g.reason != "missing payout reference" {
                    g.applied.extend(
                        order
                            .into_iter()
                            .filter(|key| *key == "reference" || (*key == "fee" && fee.is_some())),
                    );
                }
            }
            if sales > PAYOUT_SIDE_LIMIT || g.ids.len() - sales > PAYOUT_SIDE_LIMIT {
                g.state = State::Limited;
                g.reason = "payout batch size limit"
            } else if g.reason != "missing payout reference" {
                g.reason = if sales == 0 || deposits == 0 {
                    "missing sale or deposit"
                } else if let Some(rule) = fee {
                    rule.status(fees, variance)
                } else if variance != 0 {
                    "payout variance"
                } else {
                    "payout statement review"
                }
            }
        }
        return Ok(groups);
    }
    let limited = window_links(rows, policy, &mut adjacency, &mut buckets, &cancel)?;
    // Place live ledger entries first. A bank-only block can then be
    // skipped in constant time per bank rather than scanned quadratically.
    let is_ledger = |i: usize| !rows[i].side.left() && rows[i].residual != 0;
    for bucket in &mut buckets {
        bucket.sort_unstable_by_key(|&i| !is_ledger(i));
    }
    let mut degree = vec![0u8; rows.len()];
    let mut seen = vec![false; rows.len()];
    let mut visited = vec![false; buckets.len()];
    let mut result = Vec::new();
    'components: for start in 0..rows.len() {
        if seen[start] {
            continue;
        }
        let mut members = vec![start];
        seen[start] = true;
        let mut pos = 0;
        while pos < members.len() {
            if cancel() {
                return Err("Cancelled");
            }
            for &key in &adjacency[members[pos]] {
                if std::mem::replace(&mut visited[key], true) {
                    continue;
                }
                for &i in &buckets[key] {
                    if !std::mem::replace(&mut seen[i], true) {
                        members.push(i);
                    }
                }
            }
            pos += 1;
        }
        members.sort_unstable();
        let live: Vec<_> = members
            .iter()
            .copied()
            .filter(|&i| rows[i].residual != 0)
            .collect();
        if live.is_empty() && members.iter().all(|&i| rows[i].amount != 0) {
            continue;
        }
        let mut group = Component {
            applied: vec![],
            ids: members.iter().map(|&i| rows[i].id).collect(),
            pairs: vec![],
            state: State::Review,
            reason: "ambiguous",
            allocation: None,
        };
        if policy.scope.is_some_and(|s| !s.includes(&rows[start])) {
            group.reason = "outside rule scope";
            group.state = State::Unmatched;
            result.push(group);
            continue;
        }
        if members.iter().any(|&i| limited[i]) {
            group.state = State::Limited;
            group.reason = "neighbor limit";
            result.push(group);
            continue;
        }
        let mut refs = HashSet::new();
        let duplicate = members.iter().any(|&i| {
            let r = &rows[i];
            !r.reference.is_empty() && !refs.insert((r.side, &r.reference))
        });
        for &i in &live {
            if !rows[i].side.left() {
                continue;
            }
            if cancel() {
                return Err("Cancelled");
            }
            let mut neighbors = std::collections::BTreeSet::new();
            for &k in &adjacency[i] {
                for &j in buckets[k].iter().take_while(|&&j| is_ledger(j)) {
                    if !neighbors.insert(j) {
                        continue;
                    }
                    degree[j] += 1;
                    if degree[j] > 64
                        || neighbors.len() > 64
                        || group.pairs.len() + neighbors.len() > 100_000
                    {
                        group.state = State::Limited;
                        group.reason = if degree[j] > 64 || neighbors.len() > 64 {
                            "neighbor limit"
                        } else {
                            "state limit"
                        };
                        group.pairs = vec![];
                        result.push(group);
                        continue 'components;
                    }
                }
            }
            for j in neighbors {
                let mut pair = evidence(&rows[i], &rows[j], policy);
                if let Some(order) = policy.steps {
                    let a = &rows[i];
                    let b = &rows[j];
                    for key in order {
                        if match key {
                            "reference" => !a.reference.is_empty() && a.reference == b.reference,
                            "money" => {
                                a.currency == b.currency
                                    && a.residual.signum() == b.residual.signum()
                                    && pair.days <= policy.days
                                    && a.residual.abs_diff(b.residual) <= policy.tolerance
                            }
                            "text" => {
                                a.currency == b.currency && {
                                    let key = normalized_note(a, policy);
                                    !key.is_empty() && key == normalized_note(b, policy)
                                }
                            }
                            "weighted" => pair.score.is_some(),
                            _ => false,
                        } {
                            pair.matched_by.get_or_insert(key);
                            if !group.applied.contains(&key) {
                                group.applied.push(key)
                            }
                        }
                    }
                }
                group.pairs.push(pair);
            }
        }
        if let Some(order) = policy.steps {
            group
                .applied
                .sort_by_key(|key| order.iter().position(|k| k == key));
            group.pairs.sort_by_key(|p| {
                order
                    .iter()
                    .position(|&k| Some(k) == p.matched_by)
                    .unwrap_or(order.len())
            });
        }
        if duplicate {
            group.reason = "duplicate"
        } else if live.is_empty() {
            group.reason = "zero amount"
        } else if group.pairs.is_empty() {
            group.state = State::Unmatched;
            group.reason = "missing counterpart"
        } else if members.len() == 2 {
            group.reason = group.pairs[0].reason;
            match group.reason {
                "currency" | "date" => group.state = State::Unmatched,
                "strict exact" if members.iter().any(|i| supplemental.contains(i)) => {
                    group.reason = "supplemental strategy"
                }
                "strict exact" if policy.auto && policy.reference && policy.movement => {
                    group.state = State::Automatic;
                    group.allocation = Some(rows[start].residual)
                }
                _ => {}
            }
        }
        result.push(group);
    }
    Ok(result)
}
