import time
from pathlib import Path
from threading import Event,Thread
from tempfile import TemporaryDirectory
from arithfold.project import Project
from arithfold.ingest import Mapping,parse


with TemporaryDirectory() as root:
    path=Path(root)/'run.af'
    db=Project.create(path,'Cancel','Z','Account','2026-01-01','2026-01-31')
    data = b'date,amount,ref,currency\n'+b''.join(f'2026-01-01,{i},{i},USD\n'.encode() for i in range(1,50001))
    for side in 'BL':
        db.commit(parse('fixture.csv',data if side=='B' else data.replace(b'USD',b'usd'),Mapping(side,1,'test')),True)
    db.publish(auto=True)
    start=Event()
    cancel=Event()
    stopped=Event()
    def work():
        handle=Project(path)
        def trace(sql):
            if sql.startswith('insert into allocations'):start.set()
        handle.db.set_trace_callback(trace)
        try:handle.match(cancel=cancel.is_set)
        except InterruptedError:stopped.set()
        finally:handle.close()
    worker=Thread(target=work)
    worker.start()
    assert start.wait(120)
    now=time.monotonic()
    cancel.set()
    worker.join(5)
    elapsed=time.monotonic()-now
    assert stopped.is_set() and not worker.is_alive() and elapsed<=5
    assert not db.query('select id from runs') and not db.query('select * from allocations limit 1')
    print('100k cancel during allocation: safe rollback seconds',elapsed)
    db.close()
