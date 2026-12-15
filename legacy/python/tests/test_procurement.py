import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from arithfold.ingest import parse,Mapping
from arithfold.project import Project


class Purchase(unittest.TestCase):
    def setUp(self):
        tmp=TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.db=Project.create(Path(tmp.name)/'po.af','Procure','Z','Inventory','2026-01-01','2026-01-31')
        self.addCleanup(self.db.close)
        self.db.publish(auto=True)

    def line(self,side,quantity,price,amount,unit='ea',line='01'):
        data=('date,amount,currency,ref,line,quantity,unit,price,note\n'+
              f'2026-01-15,{amount},USD,PO1,{line},{quantity},{unit},{price},{side}').encode()
        return parse('lines.csv',data,Mapping(side,1))

    def test_gold22(self):
        for role,q,amount in [('PO',100,1000),('GR',90,900),('AP',100,1000)]:
            self.db.commit(self.line(role,q,10,amount),True)
        item=self.db.match()[0]
        self.assertEqual(item['state'],'review')
        self.assertEqual(item['shortfall'],'10')
        self.assertEqual(item['exposure'],10000)
        self.assertEqual(item['reason'],'quantity variance')
        self.assertEqual(self.db.query('select * from allocations'),[])
        self.assertEqual(self.db.replay(1,1)['changed_records'],[])

    def test_missing_identity_and_units(self):
        self.assertTrue(self.line('AP',1,10,10,line='').issues)
        self.assertTrue(self.line('AP','1e5',10,10).issues)
        for role in ('PO','GR','AP'):
            self.db.commit(self.line(role,1,10,10,unit='box' if role=='GR' else 'ea'),True)
        self.assertEqual(self.db.match()[0]['reason'],'incompatible units')
