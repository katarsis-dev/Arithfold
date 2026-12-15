import tempfile
import time
import resource
import json
from pathlib import Path
from arithfold.project import Project
from arithfold.ingest import parse, Mapping

for size in (1000, 10000, 100000):
    with tempfile.TemporaryDirectory() as d:
        db = Project.create(Path(d)/'test.af', 'Synthetic', 'Bench',
                            'Bank', '2026-01-01', '2026-01-31')
        count = size//2
        files = [('date,amount,currency,ref,note\n' +
                  ''.join(f'2026-01-01,{n},USD,R{n},{side}\n' for n in range(1, count+1))).encode() for side in 'BL']
        start = time.monotonic()
        for side, data in zip('BL', files):
            db.commit(parse('fixture.csv', data, Mapping(side, 1, 'trusted')), True)
        db.publish(auto=True)
        parsed = time.monotonic()
        result = db.match()
        matched = time.monotonic()
        assert db.page('R'+str(count))
        searched = time.monotonic()
        assert len(result) == count and all(r['state'] == 'auto' and r['members'] == [
            i, count+i] and r['allocation'] == 100*i for i, r in enumerate(result, 1))
        assert not db.query('select id from ledger where residual!=0 limit 1')
        print(json.dumps(dict(records=size, correct=count, eligible=count, neighbors=1, import_s=parsed-start, match_s=matched -
              parsed, filter_ms=1000*(searched-matched), rss_kib=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss)), flush=True)
        db.close()
