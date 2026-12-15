import csv
from pathlib import Path
from .project import Project


def summary(project: Project) -> dict:
    totals = {}
    for side, cur, value, left in project.db.execute('select side,currency,amount,residual from ledger'):
        row = totals.setdefault(side+' '+cur, dict(count=0, original=0,
                                allocated=0, residual=0, open=0))
        row['count'] += 1
        row['original'] += value
        row['allocated'] += value-left
        row['residual'] += left
        row['open'] += int(bool(left))
    return totals


def safe(value):
    if isinstance(value, str) and value.lstrip().startswith(('=', '+', '-', '@')):
        return "'"+value
    return value


def export(project: Project, path: Path, currency='', cancel=lambda: False, closure=None):
    ext = path.suffix.lower()
    if ext not in ('.csv', '.xlsx', '.pdf'):
        raise ValueError('Save as .csv, .xlsx or .pdf')
    import json
    from itertools import chain
    columns = ['id','side','day','currency','amount','allocated','residual','ref','note','source','rowno','opening']
    fields = columns + ['project','start','end','last_run','filter','scope','units','version',
                        'rule','status','source_hash','quarantined_rows']
    if closure is None:
        scope = 'live records'
        meta = project.query('select name,start,end from project')[0]
        latest = project.db.execute('select id,rule from runs order by id desc limit 1').fetchone()
        run, rule = latest if latest else (None,None)
        sources = dict(project.db.execute('select id,hash from sources'))
        issues = project.db.execute('select count(*) from issues').fetchone()[0]
        data = project.db.execute("""select id,side,day,currency,amount,amount-residual allocated,
            residual,ref,note,source,rowno,opening from ledger where ?='' or currency=? order by id""",
            (currency,currency))
    else:
        result = project.db.execute("""select c.run,c.snapshot,r.inputs,r.rule from closures c
            join runs r on r.id=c.run where c.id=? and c.action='finalize'""",(closure,)).fetchone()
        if not result:
            raise ValueError('Unknown finalized snapshot')
        run, snapshot, inputs, rule = result
        scope = f'snapshot {closure}'
        snapshot = json.loads(snapshot)
        inputs = json.loads(inputs)
        meta = {key: inputs['scope'][key] for key in ('name','start','end')}
        sources = {s['id']:s['hash'] for s in inputs['sources']}
        issues = len(snapshot['issues'])
        def frozen():
            for row in snapshot['ledger']:
                if row['day'] <= meta['end'] and (not currency or row['currency']==currency):
                    row['allocated'] = row['amount']-row['residual']
                    yield tuple(row[key] for key in columns)
        data = frozen()
    first = next(data,None)
    if first is None:
        raise ValueError('No records in selected scope')
    data = chain((first,),data)

    def lines():
        yield fields
        for row in data:
            if cancel():
                raise InterruptedError('Cancelled')
            status = 'open' if row[6] else ('allocated' if row[4] else 'zero review')
            yield [safe(x) for x in (*row, *meta.values(), run, currency or 'all', scope,
                                     'minor', 'bank-1',rule,status,sources[row[9]],issues)]
    with path.open('xb') as f:
        try:
            if ext == '.csv':
                import io
                with io.TextIOWrapper(f, encoding='utf-8-sig', newline='') as text:
                    csv.writer(text).writerows(lines())
            elif ext == '.xlsx':
                from openpyxl import Workbook
                w = Workbook(write_only=True)
                sheet = w.create_sheet('Reconciliation')
                for line in lines():
                    sheet.append([str(x) if isinstance(x, int) else x for x in line])
                w.save(f)
            else:
                import cairo
                with cairo.PDFSurface(f, 842, 595) as surface:
                    c = cairo.Context(surface)
                    c.select_font_face('monospace')
                    c.set_font_size(10)
                    for i, row in enumerate(data):
                        if cancel():
                            raise InterruptedError('Cancelled')
                        if i % 30 == 0:
                            if i:
                                c.show_page()
                            c.move_to(30, 30)
                            c.show_text(
                                f'Arithfold / {scope} · bank-1 · run {run} · rule {rule} · {meta["start"]} to {meta["end"]} · {currency or "All currencies"} · minor units · page {1+i//30}')
                            c.move_to(30, 56)
                            c.show_text(
                                'Record     Side   Date         CCY                 Amount             Allocated              Residual    Source:row')
                        c.move_to(30, 78+16*(i % 30))
                        c.show_text(
                            f'{row[0]:<11}{row[1]:<7}{row[2]:<13}{row[3]} {row[4]:>21} {row[5]:>21} {row[6]:>21}    {row[9]}:{row[10]}')
        except BaseException:
            f.close()
            path.unlink(missing_ok=True)
            raise
