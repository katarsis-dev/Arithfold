"""Public synthetic fixture, not a holdout. Generate labels before importing the matcher."""
import csv
import io
import json
from math import sqrt
from pathlib import Path
from tempfile import TemporaryDirectory


def fixture():
    raw = []
    truth = {}
    for side in 'BL':
        out = io.StringIO()
        writer = csv.writer(out)
        writer.writerow(['date','ref','currency','amount','note'])
        for n in range(1,501):
            # 300 auto, 100 untrusted, 100 with exact ID and discrepancies.
            ref = '' if 300 < n <= 400 else f'W{n}'
            amount = f'{n}.01' if side == 'L' and n > 400 else f'{n}.00'
            writer.writerow(['2026-01-08',ref,'USD',amount,f' Shift  {side} / {n%11} '])
            if side == 'B':
                truth[(n,n+500)] = (n*100, 0 if n<=300 else n*100,
                                     0 if n<=300 else n*100 + int(n>400))
        raw.append(out.getvalue().encode())
    return raw,truth


def evaluate():
    raw,truth = fixture()
    from arithfold.project import Project
    from arithfold.ingest import parse, Mapping
    with TemporaryDirectory() as d:
        db=Project.create(Path(d)/'noise.af','Public noise','Z','Bank','2026-01-01','2026-01-31')
        for side,data in zip('BL',raw):
            db.commit(parse('noise.csv',data,Mapping(side,1,'wire')),True)
        db.publish(auto=True)
        preview=db.match(preview=True)
        results=db.match()
        assert preview==results
        auto={tuple(r['members']):r['allocation'] for r in results if r['state']=='auto'}
        proposals={tuple(r['members']) for r in results if r['state']=='review' and len(r['pairs'])==1}
        remaining=dict(db.db.execute('select id,residual from ledger'))
        db.close()
    expected={pair:value[0] for pair,value in truth.items() if pair[0]<=300}
    correct=sum(expected.get(k)==v for k,v in auto.items())
    count=len(auto)
    errors=sum((remaining[a],remaining[b])!=(v[1],v[2]) for (a,b),v in truth.items())
    assert count>=200
    p=correct/count
    z=1.959963984540054
    mid=p+z*z/(2*count)
    margin=z*sqrt((p*(1-p)+z*z/(4*count))/count)
    ci=[max(0,(mid-margin)/(1+z*z/count)),min(1,(mid+margin)/(1+z*z/count))]
    print(json.dumps(dict(auto_correct=correct,auto=count,eligible=len(expected),
        wilson95=ci,residual_pair_errors=errors,proposal_only=len(proposals),
        review_groups=len(results)-count,limited=sum(r['state']=='LIMITED' for r in results))))
    assert auto==expected and not errors
    assert proposals==set(truth)-set(expected)


if __name__=='__main__':
    evaluate()
