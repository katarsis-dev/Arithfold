"""Induce fixed fee evidence from closed, non-reversed payout decisions only."""
from collections import defaultdict
import json


def suggest(project, currency):
    examples = defaultdict(list)
    exclusions = []
    rows = project.query("""select d.id,d.run,r.ref,r.day,r.side,a.value,r.id record,
        json_extract(s.inputs,'$.scope.start') start,json_extract(s.inputs,'$.scope.end') end,
        exists(select 1 from reviews where record=r.id and action='reject') rejected
        from decisions d join runs s on s.id=d.run join allocations a on a.decision=d.id
        join records r on r.id=a.record where d.action='payout' and r.currency=?
        and not exists(select 1 from decisions where undo=d.id) order by d.id,r.id""",currency)
    decisions=defaultdict(list)
    for row in rows:
        decisions[row['id']].append(row)
    seen=set()
    for key,group in decisions.items():
        first=group[0]
        period=(first['start'],first['end'])
        refs={r['ref'] for r in group}
        if (not project.closed(first['run']) or len(refs)!=1 or not first['ref'] or
                any(r['rejected'] or not period[0]<=r['day']<=period[1] for r in group)):
            exclusions.append(key)
            continue
        if first['ref'] in seen:
            exclusions.append(key)
            continue
        seen.add(first['ref'])
        examples[period].append(dict(decision=key,run=first['run'],period=list(period),
            minor=sum(r['value'] for r in group if r['side']=='F')))
    negatives=project.query("""select distinct v.record, v.run from reviews v join records r on r.id=v.record
        where v.action='reject' and r.currency=? and r.side in ('S','F','R','D') order by v.record""",currency)
    rejected=[row['record'] for row in negatives if project.closed(row['run'])]
    periods=sorted(examples)
    holdout=examples[periods[-1]] if len(periods)>=3 else []
    earlier=periods[:-1] if holdout else periods
    train=[r for period in earlier for r in examples[period]]
    distinct={r['minor'] for r in train}
    fee=next(iter(distinct)) if len(distinct)==1 else 0
    errors=[x['decision'] for x in holdout if x['minor']!=fee]
    overlaps=any(a[1]>=b[0] for a,b in zip(periods,periods[1:]))
    valid=bool(not overlaps and len(train)>=5 and len(earlier)>=2 and fee>0 and holdout and not errors)
    negative_conflicts=[]
    for run in sorted({row['run'] for row in negatives}):
        snapshot=project.db.execute('select result from runs where id=?',(run,)).fetchone()
        for item in json.loads(snapshot[0]):
            hits=set(rejected).intersection(item['members'])
            if hits and any(g['variance']==fee for g in item.get('groups',[])):
                negative_conflicts.extend(sorted(hits))
    valid=valid and not negative_conflicts
    return dict(negative_examples=rejected,negative_conflicts=negative_conflicts,currency=currency,training=len(train),holdout=len(holdout),examples=train,
                later_examples=holdout,excluded=exclusions,errors=errors,overlapping_periods=overlaps,
                validated=valid,coverage=len(holdout)-len(errors),
                fee=dict(currency=currency,minor=fee) if fee and len(train)>=5 and len(earlier)>=2 else None)


def monitor(project):
    policy=project.db.execute('select id,config from rules order by id desc limit 1').fetchone()
    if not policy or not json.loads(policy[1]).get('fee'):
        return dict(active=False,uses=0,conflicts=0,overrides=0)
    uses=overrides=0
    drift=[]
    for run,results in project.db.execute('select id,result from runs where rule=?',(policy[0],)):
        reviewed={r[0] for r in project.db.execute("select record from reviews where action='reject' and run=?",(run,))}
        for item in json.loads(results):
            if 'fee_evidence' not in item:continue
            uses+=1
            if reviewed.intersection(item['members']):overrides+=1
            if item['fee_evidence']['status']!='supported by fee lines':
                drift.append(dict(run=run,members=item['members'],evidence=item['fee_evidence']))
    return dict(active=True,rule=policy[0],uses=uses,conflicts=len(drift),drift=drift,overrides=overrides)
