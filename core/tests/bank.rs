use arithfold_core::bank::*;
fn row(id: usize, side: Side, value: i64) -> Row {
    Row {
        id,
        side,
        amount: value,
        residual: value,
        day: 1,
        currency: "USD".into(),
        reference: "A".into(),
        namespace: "wire".into(),
        note: String::new(),
        party: None,
        review: false,
    }
}
fn check(rows: &[Row], policy: Policy) -> Vec<Component> {
    reconcile(rows, policy, || false).unwrap()
}
#[test]
fn golden_bank() {
    use Side::*;
    let policy = Policy::default();
    for value in [-10000, 10000] {
        let pair = [row(1, Bank, value), row(2, Ledger, value)];
        let group = &check(&pair, policy)[0];
        assert_eq!(group.state, State::Automatic);
        assert_eq!(group.allocation, Some(value));
        assert_eq!(group.ids, [1, 2]);
    }
    let b = row(1, Bank, 10000);
    let l = row(2, Ledger, 10000);
    for (variant, reason) in [
        (
            Row {
                namespace: String::new(),
                ..l.clone()
            },
            "reference",
        ),
        (row(2, Ledger, -10000), "direction"),
        (row(2, Ledger, 9999), "amount"),
        (
            Row {
                review: true,
                ..l.clone()
            },
            "input",
        ),
    ] {
        let result = check(&[b.clone(), variant], policy);
        assert_eq!(result[0].state, State::Review);
        assert_eq!(result[0].reason, reason);
        assert!(result[0].allocation.is_none());
    }
    let mut dated = l.clone();
    dated.day = 2;
    let g = check(&[b.clone(), dated.clone()], policy);
    assert_eq!(g[0].state, State::Unmatched);
    assert_eq!(g[0].reason, "date");
    assert_eq!(
        check(&[b.clone(), dated], Policy { days: 1, ..policy })[0].state,
        State::Review
    );
    let g = check(
        &[b.clone(), row(2, Ledger, 9999)],
        Policy {
            tolerance: 1,
            ..policy
        },
    );
    assert_eq!(g[0].pairs[0].delta, Some(1));
    assert_eq!(g[0].state, State::Review);
    let g = check(
        &[
            b.clone(),
            Row {
                currency: "EUR".into(),
                ..l.clone()
            },
        ],
        policy,
    );
    assert_eq!(g[0].state, State::Unmatched);
    assert_eq!(g[0].pairs[0].delta, None);
    let g = check(&[b.clone(), l.clone(), row(3, Ledger, 10000)], policy);
    assert_eq!(g[0].reason, "duplicate");
    assert_eq!(g[0].pairs.len(), 2);
    assert_eq!(g[0].state, State::Review);
    let mut rows = vec![b, l];
    rows.extend((3..=66).map(|i| row(i, Ledger, 10000)));
    assert_eq!(check(&rows, policy)[0].state, State::Limited);
    assert!(reconcile(&rows, policy, || true).is_err());
}
#[test]
fn alternative_blocks_automation() {
    let rows = [
        row(1, Side::Bank, 100),
        row(2, Side::Ledger, 100),
        Row {
            reference: "B".into(),
            ..row(3, Side::Ledger, 100)
        },
    ];
    let g = check(&rows, Policy::default());
    assert_eq!(g[0].state, State::Review);
    assert_eq!(g[0].ids, [1, 2, 3]);
}
#[test]
fn strategy_links_compete_before_any_automatic_decision() {
    fn batch(r: &Row) -> Option<String> {
        r.note.strip_prefix("batch:").map(str::to_owned)
    }
    let mut rows = [
        row(1, Side::Bank, 100),
        row(2, Side::Ledger, 100),
        row(3, Side::Ledger, 80),
    ];
    rows[2].reference = "B".into();
    rows[0].note = "batch:7".into();
    rows[2].note = "batch:7".into();
    let groups = reconcile_with(&rows, Policy::default(), batch, || false).unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].state, State::Review);
    assert!(groups[0].allocation.is_none());
    assert_eq!(groups[0].pairs.len(), 2);
    rows[1].note = "batch:7".into();
    let pair = reconcile_with(&rows[..2], Policy::default(), batch, || false).unwrap();
    assert_eq!(pair[0].state, State::Review);
}
#[test]
fn neighbor_limit_measures_distinct_opposite_rows() {
    let mut rows: Vec<_> = (1..=128)
        .map(|i| row(i, if i <= 64 { Side::Bank } else { Side::Ledger }, 100))
        .collect();
    let groups = check(&rows, Policy::default());
    assert_eq!(groups[0].state, State::Review);
    assert_eq!(groups[0].pairs.len(), 4096);
    rows.push(row(129, Side::Bank, 100));
    assert_eq!(check(&rows, Policy::default())[0].state, State::Limited);
    for r in &mut rows {
        r.side = Side::Ledger;
        r.reference.clear();
    }
    assert_eq!(check(&rows, Policy::default())[0].state, State::Unmatched);
}
