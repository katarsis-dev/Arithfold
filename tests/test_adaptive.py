import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from arithfold.ingest import Mapping,parse
from arithfold.project import Project


class Adaptive(unittest.TestCase):
    def setUp(self):
        temp=TemporaryDirectory();self.addCleanup(temp.cleanup)
        self.db=Project.create(Path(temp.name)/'a.af','Test','Z',' payout','2026-01-01','2026-01-28')
        self.addCleanup(self.db.close);self.db.publish()

    def period(self,month,fees,approve=True):
        day=f'2026-{month:02d}-01'
        self.db.settings('Test',day,day[:-2]+'28',False)
        groups=[]
        for i,fee in enumerate(fees):
            ids=[]
            for role,value in [('S',100),('F',fee),('D',100-fee)]:
                data=f'date,amount,ref,currency,note\n{day},{value},M{month}-{i},USD,{role}'.encode()
                source=self.db.commit(parse('p.csv',data,Mapping(role,1)),True)
                ids.append(self.db.query('select id from records where source=?',source)[0]['id'])
            groups.append(ids)
        result=self.db.match()
        if approve:
            for ids in groups:self.db.settle(month,ids,'observed fee')
            self.db.finalize(month)
        return result

    def test_learning(self):
        self.period(1,[2,2,2]);self.period(2,[2,2])
        self.assertFalse(self.db.suggest('USD')['validated'])
        self.period(3,[2,2]);before=self.db.db.serialize()
        suggestion=self.db.suggest('USD')
        self.assertEqual(suggestion['training'],5)
        self.assertEqual(suggestion['holdout'],2)
        self.assertEqual(suggestion['fee']['minor'],200)
        self.assertTrue(suggestion['validated'])
        self.assertEqual(before,self.db.db.serialize())
        self.db.adapt(suggestion,'approve')
        result=self.period(4,[3],False)
        self.assertEqual(result[0]['fee_evidence']['status'],'fee conflict')
        self.assertEqual(result[0]['state'],'review')
        self.assertEqual(self.db.monitor()['conflicts'],1)
        self.db.adapt(None,'disable')
        self.assertNotIn('fee_evidence',self.db.match()[0])
        self.assertTrue(self.db.closed(1))

    def test_contradiction(self):
        self.period(1,[2,3,2]);self.period(2,[2,2]);self.period(3,[2])
        suggestion=self.db.suggest('USD')
        self.assertFalse(suggestion['validated'])
        with self.assertRaises(ValueError):self.db.adapt(suggestion,'approve')

    def test_rejected_history_not_positive(self):
        self.period(1,[2,2,2]);self.period(2,[2,2]);self.period(3,[2],False)
        self.db.review(3,16,'reject','wrong identity')
        self.db.finalize(3)
        result=self.db.suggest('USD')
        self.assertFalse(result['validated'])
        self.assertEqual(result['negative_examples'],[16])

    def test_holdout_and_rejection(self):
        self.period(1,[2,2,2]);self.period(2,[2,2]);self.period(3,[3])
        result=self.db.suggest('USD')
        self.assertEqual(result['errors'],[6])
        self.assertFalse(result['validated'])
        self.db.adapt(result,'reject')
        self.assertFalse(self.db.monitor()['active'])
        with self.assertRaises(ValueError):self.db.adapt(result,'approve')

