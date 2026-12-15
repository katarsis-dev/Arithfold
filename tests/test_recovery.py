import os
import subprocess
import sys
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from arithfold.project import Project
from arithfold.ingest import parse,Mapping


class Recovery(unittest.TestCase):
    def test_interrupted_writes(self):
        with TemporaryDirectory() as temp:
            path = Path(temp)/'data.af'
            db = Project.create(path,'Recovery','Z','Checking','2026-01-01','2026-01-31')
            for side in 'BL':
                data = f'date,amount,ref,currency,note\n2026-01-01,10,A,USD,{side}'.encode()
                db.commit(parse('input.csv',data,Mapping(side,1,'wire')),True)
            db.publish(auto=False)
            db.match()
            db.publish(auto=True)
            db.close()
            for action in ('import','run','backup'):
                proc = subprocess.run([sys.executable,__file__,str(path),action],
                    env=dict(os.environ,PYTHONPATH=os.pathsep.join(sys.path)), timeout=10)
                self.assertEqual(proc.returncode,77)
                self.assertFalse(path.with_suffix('.bak').exists())
                db = Project(path)
                db.verify()
                self.assertEqual([r['residual'] for r in db.page()],[1000,1000])
                self.assertEqual(db.query('select id from runs'),[{'id':1}])
                self.assertEqual(len(db.query('select id from sources')),2)
                db.close()


if __name__=='__main__':
    db=Project(Path(sys.argv[1]))
    def stop(query):
        if query.lower().startswith(('insert into records','insert into allocations')):
            os._exit(77)
    db.db.set_trace_callback(stop)
    if sys.argv[2]=='backup':
        db.backup(db.path.with_suffix('.bak'),progress=lambda *args:os._exit(77))
    elif sys.argv[2]=='run':
        db.match()
    else:
        db.commit(parse('extra.csv',b'date,amount,currency\n2026-01-01,10,USD',Mapping('B',1)),True)
