from decimal import Decimal, ROUND_HALF_EVEN, localcontext
import re

PRECISION = {code: 2 for code in 'USD EUR IDR GBP AUD CAD SGD MYR CHF CNY INR'.split()} | {
    'JPY': 0, 'KWD': 3}


def minor(raw: str, currency: str, point: str = '.') -> int:
    if currency not in PRECISION:
        raise ValueError('Unsupported currency')
    if point not in ('.', ',') or not isinstance(raw, str) or len(raw) > 64:
        raise ValueError('Expected decimal text')
    sep = ',' if point == '.' else '.'
    text = raw.strip()
    if not re.fullmatch(rf'[+-]?(?:[0-9]+|[0-9]{{1,3}}(?:{re.escape(sep)}[0-9]{{3}})+)(?:{re.escape(point)}[0-9]+)?', text):
        raise ValueError('Invalid number or grouping')
    with localcontext() as ctx:
        ctx.prec = 80
        value = Decimal(text.replace(sep, '').replace(point, '.')).scaleb(PRECISION[currency])
        if value != value.to_integral_value():
            raise ValueError('Excess precision')
        if abs(value) >= 2**63:
            raise ValueError('Amount overflow')
        return int(value)


def posted(value: Decimal, currency: str) -> tuple[int, Decimal]:
    with localcontext() as ctx:
        ctx.prec = 100
        unit = Decimal(1).scaleb(-PRECISION[currency])
        result = value.quantize(unit, rounding=ROUND_HALF_EVEN)
        return minor(format(result, 'f'), currency), result-value


def movement(amount: str, debit: str, credit: str, currency: str, point: str, sign: int) -> int:
    if sign not in (-1, 1) or bool(amount) == bool(debit or credit):
        raise ValueError('Specify signed amount OR debit/credit and perspective')
    if amount:
        return sign*minor(amount, currency, point)
    d, c = [minor(x or '0', currency, point) for x in (debit, credit)]
    if min(d, c) < 0 or d*c:
        raise ValueError('Ambiguous debit/credit')
    return sign*(d-c)


def balance(opening: int | None, changes: list[int], closing: int | None) -> int | None:
    if opening is None or closing is None:
        return None
    return opening+sum(changes)-closing


WORKFLOW = {'B':'bank','L':'bank','I':'receivable','P':'receivable','C':'receivable',
            'S':'payout','F':'payout','R':'payout','D':'payout',
            'PO':'purchase','GR':'purchase','AP':'purchase','E':'expense','K':'expense'}


def conversion(amount: int, base: str, quote: str, fx: dict) -> dict:
    from datetime import date
    required = {'base','quote','day','evidence','rate','policy'}
    if set(fx)!=required or any(not isinstance(x,str) or not x.strip() for x in fx.values()):
        raise ValueError('Supply both currencies, quote per base, date, evidence and policy')
    if base==quote or fx['base']!=base or fx['quote']!=quote or fx['policy']!='half-even-v1':
        raise ValueError('Incompatible FX quotation or policy')
    if date.fromisoformat(fx['day']).isoformat()!=fx['day']:
        raise ValueError('Use ISO rate date')
    if not re.fullmatch(r'[0-9]{1,18}(?:\.[0-9]{1,18})?',fx['rate']) or Decimal(fx['rate'])<=0:
        raise ValueError('Invalid FX rate')
    with localcontext() as ctx:
        ctx.prec = 80
        pre = Decimal(amount).scaleb(-PRECISION[base])*Decimal(fx['rate'])
        result, difference = posted(pre,quote)
        return dict(fx=fx, pre_round=str(pre),rounding_difference=str(difference),
                    amounts=[amount,result],state='review')


