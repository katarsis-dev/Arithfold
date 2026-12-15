from collections import defaultdict
from datetime import date


def reconcile(records: list[dict], rule: dict, blocked: bool, cancel=lambda: False) -> list[dict]:
    steps = rule.get('steps',['reference','money','text','weighted','fee'])
    scope = rule.get('conditions',{})
    selected=[]
    excluded=[]
    if scope:
        for r in records:
            if (r['currency']!=scope.get('currency',r['currency']) or
                    abs(r['residual'])<scope.get('minimum_minor',0)):
                if r['residual']:
                    excluded.append(dict(state='unmatched',members=[r['id']],pairs=[],reason='outside rule scope'))
            else:selected.append(r)
        records=selected
    active=dict(rule,text=rule.get('text',False) and 'text' in steps,
                weights=rule.get('weights') if 'weighted' in steps else None,
                fee=rule.get('fee') if 'fee' in steps else None)
    results=_evaluate(records,active,blocked or bool(scope),cancel)
    for item in results:
        evidence={e for pair in item.get('pairs',[]) for e in pair['evidence']}
        if item.get('groups'):evidence.add('reference' if item['block'][0]=='ref' else 'money')
        if 'fee_evidence' in item:evidence.add('fee')
        if any(pair.get('weighted') for pair in item.get('pairs',[])):evidence.add('weighted')
        item['applied']=[step for step in steps if step in evidence]
        if item['applied']:
            item['primary']=item['applied'][0]
        elif item['state']=='review' and item.get('pairs'):
            item.update(state='unmatched',reason='no enabled evidence')
    return results+excluded


def _evaluate(records,rule,blocked,cancel):
    if records and records[0]['side'] in ('PO','GR','AP'):
        from .purchase import compare_lines
        return compare_lines(records,cancel)
    if records and records[0]['side'] not in ('B','L'):
        from .grouped import propose
        return propose(records,rule,cancel)
    # Index the complete scope before deciding anything, including historical identities.
    buckets = defaultdict(list)
    keys = {}
    by_id = {}
    for r in records:
        if cancel():
            raise InterruptedError('Cancelled')
        i = r['id']
        by_id[i] = r
        k = [('money', r['day'], r['currency'], r['residual'])] if r['residual'] else []
        if r['ref']:
            k.append(('reference', r['ref']))
        note = ' '.join(r['note'].casefold().split())
        if rule['text'] and note and r['residual']:
            k.append(('text', note, r['currency']))
        if rule.get('weights') and r['residual']:
            for label, field in [('identifier','ref'), ('party','note')]:
                norm = normalized(r.get('fields',{}).get(label,r[field]))
                if norm:
                    k.append((label,norm,r['currency']))
        keys[i] = k
        for key in k:
            buckets[key].append(i)
    output = []
    seen = set()
    for i, r in by_id.items():
        if i in seen:
            continue
        queue = [i]
        seen.add(i)
        visited = set()
        limited = False
        for j in queue:
            if cancel():
                raise InterruptedError('Cancelled')
            for key in keys[j]:
                if key in visited:
                    continue
                visited.add(key)
                members = buckets[key]
                if len(members) > 65:
                    limited = True
                for other in members:
                    if other not in seen:
                        queue.append(other)
                        seen.add(other)
        live = [by_id[j] for j in queue if by_id[j]['residual']]
        if not live:
            zero = [j for j in queue if not by_id[j]['amount']]
            if zero:
                output.append(dict(members=sorted(zero), state='review', reason='zero amount', pairs=[]))
            continue
        banks = [x for x in live if x['side'] == 'B']
        ledgers = [x for x in live if x['side'] == 'L']
        result = {'members': sorted(queue), 'state': 'review', 'reason': 'ambiguous', 'pairs': []}
        output.append(result)
        if limited or len(queue) > 65:
            result.update(state='LIMITED', reason='component exceeds complete review budget')
            continue
        duplicate = any(len({by_id[n]['side'] for n in buckets[key]}) < len(
            buckets[key]) for key in visited if key[0] == 'reference')
        if duplicate:
            result['reason'] = 'duplicate identity'
        if not banks or not ledgers:
            if not duplicate:
                result.update(state='unmatched', reason='missing counterpart')
            continue
        for b in banks:
            for l in ledgers:
                evidence = set(keys[b['id']]) & set(keys[l['id']])
                if not evidence:
                    continue
                days = abs((date.fromisoformat(b['day'])-date.fromisoformat(l['day'])).days)
                delta = b['residual']-l['residual']
                weighted = score(b,l,rule,days,delta) if rule.get('weights') else {}
                fuzzy_only = not any(key[0] in ('reference','money','text') for key in evidence)
                if fuzzy_only and (not weighted or sum(weighted.values()) < rule['minimum']):
                    continue
                if b['currency'] != l['currency']:
                    reason = 'currency'
                    delta = None
                elif b['residual']*l['residual'] < 0:
                    reason = 'direction'
                elif days > rule['days']:
                    reason = 'date'
                elif fuzzy_only:
                    reason='weighted evidence · review only'
                elif delta:
                    reason = 'amount within tolerance' if abs(
                        delta) <= rule['tolerance'] else 'amount'
                elif days:
                    reason = 'date within window'
                elif not (b['namespace'].strip() and b['namespace'] == l['namespace'] and b['ref'] and b['ref'] == l['ref']):
                    reason = 'untrusted or different reference'
                elif blocked or any(x.get('manual') or x['opening'] or x['residual'] != x['amount'] for x in (b, l)):
                    reason = 'input review required'
                elif rule['days'] or rule['tolerance']:
                    reason = 'nonzero windows require manual review'
                else:
                    reason = 'strict exact'
                result['pairs'].append(dict(bank=b['id'], ledger=l['id'], days=days,
                                       delta=delta, reason=reason, weighted=weighted, evidence=sorted(k[0] for k in evidence)))
                if len(queue) == 2:
                    result['reason'] = reason
                    if reason in ('date', 'currency'):
                        result['state'] = 'unmatched'
                    if reason == 'strict exact' and rule['auto']:
                        result.update(state='auto', allocation=b['amount'])
        if not result['pairs']:
            result.update(state='unmatched',reason='below threshold or outside window')
    return output


def normalized(text:str)->str:
    import unicodedata
    return ''.join(c for c in unicodedata.normalize('NFKC',text).casefold() if c.isalnum())


def score(left,right,rule,days,delta):
    if (left['currency']!=right['currency'] or left['residual']*right['residual']<=0
        or days>rule['days'] or abs(delta)>rule['tolerance']):
        return {}
    weights = rule['weights']
    parts = {'amount':weights['amount'],'date':weights['date']}
    for name,field in [('identifier','ref'),('party','note')]:
        a,b = (normalized(r.get('fields',{}).get(name,r[field])) for r in (left,right))
        if not a or not b:
            parts[name]=0
            continue
        x={a[i:i+2] for i in range(max(1,len(a)-1))}
        y={b[i:i+2] for i in range(max(1,len(b)-1))}
        parts[name]=weights[name]*2*len(x&y)//(len(x)+len(y))
    return parts

