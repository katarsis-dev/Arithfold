from decimal import Decimal, localcontext
from collections import defaultdict
import re
from .domain import PRECISION, minor, posted


def line_fields(raw,m,record):
    def value(key):
        return raw.get(m.columns.get(key,key),'').strip()
    _,amount,cur,ref,_,_=record
    quantity=value('quantity')
    if not ref or not value('line') or not value('unit') or m.opening:
        raise ValueError('Require PO reference, line, unit and non-opening source')
    if not re.fullmatch(r'[0-9]{1,12}(?:'+re.escape(m.point)+r'[0-9]{1,6})?',quantity):
        raise ValueError('Invalid quantity')
    qty=Decimal(quantity.replace(m.point,'.'))
    price=minor(value('price'),cur,m.point)
    if qty<=0 or price<=0:
        raise ValueError('Require positive quantity and price')
    with localcontext() as ctx:
        ctx.prec=60
        raw_value=qty*Decimal(price).scaleb(-PRECISION[cur])
        expected,diff=posted(raw_value,cur)
    return dict(line=value('line'),unit=value('unit'),quantity=str(qty),price=price,
                extension_variance=amount-expected,pre_round=str(raw_value),
                rounding_difference=str(diff),policy='half-even-v1')


def compare_lines(records,cancel):
    blocks=defaultdict(list)
    for row in records:
        if cancel():raise InterruptedError('Cancelled')
        blocks[row['currency'],row['ref'],row['fields']['line']].append(row)
    output=[]
    for (cur,ref,line),rows in blocks.items():
        if cancel():raise InterruptedError('Cancelled')
        item=dict(state='review',members=[r['id'] for r in rows],pairs=[],currency=cur,ref=ref,line=line)
        output.append(item)
        roles=defaultdict(list)
        for row in rows:roles[row['side']].append(row['fields'])
        if set(roles)!={'PO','AP','GR'}:
            item['reason']='missing purchase evidence'
        elif len(roles['PO'])!=1 or len(roles['AP'])!=1:
            item['reason']='duplicate order or invoice line'
        elif len({r['fields']['unit'] for r in rows})!=1:
            item['reason']='incompatible units'
        else:
            order,invoice=roles['PO'][0],roles['AP'][0]
            ordered=Decimal(order['quantity'])
            billed=Decimal(invoice['quantity'])
            received=sum(Decimal(r['quantity']) for r in roles['GR'])
            shortage=max(Decimal(0),billed-received)
            with localcontext() as ctx:
                ctx.prec=60
                raw=shortage*Decimal(invoice['price']).scaleb(-PRECISION[cur])
                exposure,diff=posted(raw,cur)
            item.update(shortfall=str(shortage),exposure=exposure,unit=order['unit'],
                        ordered=str(ordered),received=str(received),billed=str(billed),
                        price_delta=invoice['price']-order['price'],pre_round=str(raw),
                        policy='half-even-v1',rounding_difference=str(diff))
            conflicts=[]
            if ordered!=received or billed!=received:conflicts.append('quantity variance')
            if any(r['fields']['price']!=order['price'] for r in rows):conflicts.append('price variance')
            if any(r['fields']['extension_variance'] for r in rows):conflicts.append('line extension variance')
            item['reason']=', '.join(conflicts) or 'three-way evidence · manual review'
    return output
