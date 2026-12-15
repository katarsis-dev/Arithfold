from collections import defaultdict
from itertools import combinations


def propose(records: list[dict], rule: dict, cancel) -> list[dict]:
    blocks = defaultdict(list)
    for row in records:
        if cancel():
            raise InterruptedError('Cancelled')
        if row['residual']:
            identity = ('ref',row['ref']) if row['ref'] else ('day',row['day'])
            if row.get('fields',{}).get('batch'):
                identity=('batch',row['fields']['batch'])
            if row['side'] in ('E','K'):
                identity=('expense', row['day'],row['residual'])
            blocks[row['currency'],identity].append(row)
    output = []
    for (cur,identity), rows in blocks.items():
        invoices = [r for r in rows if r['side']=='I']
        payments = [r for r in rows if r['side'] in ('P','C')]
        item = dict(members=[r['id'] for r in rows],state='unmatched',reason='missing counterpart',
                    pairs=[],groups=[],currency=cur,block=list(identity),states=0)
        output.append(item)
        if rows[0]['side'] in ('E','K'):
            receipts=[r for r in rows if r['side']=='E']
            cards=[r for r in rows if r['side']=='K']
            if len(rows)>65:
                item.update(state='LIMITED',reason='expense neighbor limit')
            elif len(receipts)>1 or len(cards)>1 or (receipts and cards):
                item.update(state='review',reason='possible duplicate' if len(rows)>2 or not cards or not receipts else 'expense evidence')
                for e in receipts:
                    for k in cards:
                        item['groups'].append(dict(members=[e['id'],k['id']],amounts=[e['residual'],k['residual']],variance=0,kind='expense'))
            continue
        if rows[0]['side'] in ('S','F','R','D'):
            if len(rows)>16 or sum(row['side']=='S' for row in rows)>8 or sum(row['side']!='S' for row in rows)>8:
                item.update(state='LIMITED',reason='payout group size')
            elif {'S','D'} <= {row['side'] for row in rows}:
                group = payout(rows)
                fee = rule.get('fee')
                if fee and fee['currency']==cur:
                    observed = sum(r['residual'] for r in rows if r['side']=='F')
                    if observed == fee['minor'] and not group['variance']:
                        status = 'supported by fee lines'
                    elif not observed and group['variance']==fee['minor']:
                        status = 'possible missing fee'
                    else:
                        status = 'fee conflict'
                    item['fee_evidence'] = dict(status=status,expected=fee['minor'],observed=observed)
                item.update(state='review',groups=[group],states=1,
                            reason='unexplained payout variance' if group['variance'] else 'gross less fees and refunds')
            continue
        if not invoices or not payments:
            continue
        if len(rows)>65:
            item.update(state='LIMITED', reason='neighbor limit')
            continue
        for left in invoices:
            for right in payments:
                if cancel():
                    raise InterruptedError('Cancelled')
                amount=min(left['residual'],right['residual'])
                difference=left['residual']-right['residual']
                item['groups'].append(dict(members=[left['id'],right['id']],amounts=[amount,amount],
                    variance=difference,kind='partial' if difference else 'settlement'))
        item.update(state='review',reason='competing allocations' if len(item['groups'])>1 else item['groups'][0]['kind'])
        enumerate_balanced(item,invoices,payments,cancel)
    return output


def enumerate_balanced(item, invoices, payments, cancel):
    """Inspect signed residual magnitudes. Matching totals imply no particular edges."""
    def subsets(rows):
        for size in range(1,min(len(rows),8)+1):
            yield from combinations(rows,size)

    for left in subsets(invoices):
        target = sum(r['residual'] for r in left)
        for right in subsets(payments):
            if cancel():
                raise InterruptedError('Cancelled')
            if item['states'] >= 100000:
                item.update(state='LIMITED',reason='100000 explored states')
                return
            item['states'] += 1
            if len(left)==len(right)==1 or target != sum(r['residual'] for r in right):
                continue
            rows = left + right
            item['groups'].append(dict(members=[r['id'] for r in rows],
                 amounts=[r['residual'] for r in rows],variance=0,kind='balanced group · edges unassigned'))


def payout(rows: list[dict]) -> dict:
    if not {'S','D'} <= {r['side'] for r in rows} <= {'S','F','R','D'}:
        raise ValueError('Payout needs sales and deposits')
    if len({r['currency'] for r in rows})!=1 or any(r['residual']<=0 for r in rows):
        raise ValueError('Check currency and available payout amounts')
    variance = sum(r['residual'] if r['side']=='S' else -r['residual'] for r in rows)
    return dict(kind='sales − fees − refunds − deposits',variance=variance,
                members=[r['id'] for r in rows],amounts=[r['residual'] for r in rows])


