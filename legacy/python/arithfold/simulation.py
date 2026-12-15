from collections import Counter


def compare(records: list[dict], baseline: list[dict], candidate: list[dict], cancel) -> dict:
    """Run outputs only: later live manual approvals are not replayed."""
    def rollup(items):
        allocated = {}
        groups = {}
        counts = Counter()
        residuals = Counter()
        for item in items:
            if cancel():
                raise InterruptedError('Replay cancelled')
            counts[item['state']] += 1
            for key in item['members']:
                groups[key] = item
                if item['state']=='auto':
                    allocated[key] = item['allocation']
        for record in records:
            residuals[record['side']+' '+record['currency']] += (
                record['residual'] - allocated.get(record['id'],0))
        metrics = dict(automatic=counts['auto'],components=len(items),review=counts['review'],
                       unmatched=counts['unmatched'],limited=counts['LIMITED'],residuals=dict(residuals))
        return metrics,groups

    before,a = rollup(baseline)
    after,b = rollup(candidate)
    changed = []
    new_conflicts = []
    differences = []
    seen = set()
    for key in sorted(a.keys() | b.keys()):
        if cancel():
            raise InterruptedError('Replay cancelled')
        old,new = a.get(key),b.get(key)
        pair = (id(old),id(new))
        if pair not in seen:
            seen.add(pair)
            if old != new:
                differences.append(dict(before=old,after=new))
        if old != new:
            changed.append(key)
            if new and new['reason'] in ('ambiguous','duplicate identity'):
                new_conflicts.append(key)
    return dict(baseline=before,candidate=after,changed_records=changed,
                conflicts_after_change=new_conflicts,differences=differences)
