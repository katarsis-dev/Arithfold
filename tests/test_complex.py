from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from arithfold.project import Project
from arithfold.ingest import Mapping,parse


class Complex(unittest.TestCase):
    def setUp(self):
        temp=TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.db=Project.create(Path(temp.name)/'ar.af','Test','Z','AR','2026-01-01','2026-01-31')
        self.addCleanup(self.db.close)
        self.db.publish(auto=True)

    def add(self,side,amounts,currency='USD',opening=False,original=''):
        data='date,amount,currency,ref,note,original\n'+''.join(
            f'2026-01-01,{value},{currency},batch,{side}-{i},{original}\n' for i,value in enumerate(amounts))
        self.db.commit(parse('records.csv',data.encode(),Mapping(side,1,'wire',opening=opening)),True)

    def remaining(self):return [row['residual'] for row in self.db.page()]

    def test_gold14_partial(self):
        self.add('I',[100]);self.add('P',[40])
        result=self.db.match()
        self.assertEqual(result[0]['state'],'review')
        self.assertEqual(result[0]['groups'][0]['amounts'],[4000,4000])
        self.db.confirm(1,1,2,4000,'received')
        self.assertEqual(self.remaining(),[6000,0])

    def test_gold26_opening(self):
        self.add('I',[40],opening=True,original='100')
        with self.assertRaises(ValueError):self.add('I',[40],opening=True,original='100')
        self.add('P',[40]);self.db.match()
        self.db.confirm(1,1,2,4000,'settled')
        self.assertEqual(self.remaining(),[0,0])
        self.assertEqual(self.db.page()[0]['original'],10000)
        self.assertEqual(self.db.query('select value from allocations where record=1'),[{'value':4000}])

    def check_group(self,ids,amounts):
        result=self.db.match()[0]
        self.assertEqual(result['state'],'review')
        self.assertTrue(any(g['members']==ids and g['amounts']==amounts and not g['variance'] for g in result['groups']))

    def test_gold15(self):
        self.add('I',[100]);self.add('P',[60,40])
        self.check_group([1,2,3],[10000,6000,4000])
        self.db.allocate_edges(1,[(1,2,6000),(1,3,4000)],'two payments')
        self.assertEqual(self.remaining(),[0,0,0])

    def test_gold16_and_distractor(self):
        self.add('I',[20,30,50]);self.add('P',[50])
        self.check_group([1,2,4],[2000,3000,5000])
        self.db.allocate_edges(1,[(1,4,2000),(2,4,3000)],'remittance')
        self.assertEqual(self.remaining(),[0,0,5000,0])

    def test_gold17(self):
        self.add('I',[60,40]);self.add('P',[50,50])
        self.check_group([1,2,3,4],[6000,4000,5000,5000])
        self.db.allocate_edges(1,[(1,3,5000),(1,4,1000),(2,4,4000)],'allocation advice')
        self.assertEqual(self.remaining(),[0,0,0,0])

    def test_gold18_atomic(self):
        self.add('I',[100]);self.add('P',[80,30])
        self.db.match();self.db.confirm(1,1,2,8000,'first')
        with self.assertRaises(ValueError):self.db.allocate_edges(1,[(1,3,1000),(1,3,2000)],'excess')
        self.assertEqual(self.remaining(),[2000,0,3000])

    def test_limited(self):
        self.add('I',[1]*12);self.add('P',[1]*12)
        a=self.db.match(preview=True)[0]
        self.assertEqual(a['state'],'LIMITED')
        self.assertLessEqual(a['states'],100000)
        self.assertEqual(a,self.db.match(preview=True)[0])

    def test_gold13(self):
        self.add('I',[100],'EUR');self.add('P',[110],'USD')
        self.db.match()
        with self.assertRaises(ValueError):self.db.confirm(1,1,2,10000,'unsupported')
        fx=dict(base='EUR',quote='USD',rate='1.10',day='2026-01-01',evidence='fixture #1',policy='half-even-v1')
        proposal=self.db.fx(1,1,2,10000,fx)
        self.assertEqual(proposal['state'],'review')
        self.assertEqual(proposal['amounts'],[10000,11000])
        self.assertEqual(self.remaining(),[10000,11000])
        with self.assertRaises(ValueError):self.db.fx(1,1,2,10000,dict(fx,rate='0'),reason='reject')
        self.db.fx(1,1,2,10000,fx,reason='approved')
        self.assertEqual(self.remaining(),[0,0])
        self.db.reverse(1,'rate dispute')
        self.assertEqual(self.remaining(),[10000,11000])

    def test_gold19(self):
        for side,n in [('S',1000),('F',25),('R',50),('D',925)]:self.add(side,[n])
        self.check_group([1,2,3,4],[100000,2500,5000,92500])
        self.db.settle(1,[1,2,3,4],'statement')
        self.assertEqual(self.remaining(),[0,0,0,0])

    def test_gold20(self):
        for side,n in [('S',1000),('F',25),('R',50),('D',924)]:self.add(side,[n])
        item=self.db.match()[0]
        self.assertEqual(item['state'],'review')
        self.assertEqual(item['groups'][0]['variance'],100)
        with self.assertRaises(ValueError):self.db.settle(1,[1,2,3,4],'invalid')
        self.assertEqual(self.remaining(),[100000,2500,5000,92400])

    def test_fee_rule(self):
        self.add('S',[1000]);self.add('D',[975])
        version=self.db.publish(fee={'currency':'USD','minor':2500})
        proposal=self.db.match()[0]
        self.assertEqual(proposal['groups'][0]['variance'],2500)
        self.assertEqual(proposal['fee_evidence']['status'],'possible missing fee')
        self.assertEqual(self.remaining(),[100000,97500])
        with self.assertRaises(ValueError):self.db.settle(1,[1,2],'missing')
        with self.assertRaises(ValueError):self.db.publish(fee={'currency':'EUR','minor':-1})
        self.db.publish()
        self.assertEqual(self.db.replay(1,version)['changed_records'],[])

    def test_gold21(self):
        self.add('I',[100]);self.add('P',[100])
        self.db.match()
        key=self.db.confirm(1,1,2,10000,'receipt')
        reverse=self.db.reverse(key,'bank return')
        self.assertEqual(self.remaining(),[10000,10000])
        self.assertEqual(self.db.query('select undo from decisions where id=?',reverse),[{'undo':key}])
        self.assertEqual(self.db.query('select value from allocations where decision=? and record=2',key),[{'value':10000}])

    def test_distinct_invoice_ids_same_batch(self):
        for role,lines in [('I','INV1,20\nINV2,30'),('P','Wire,50')]:
            body='date,currency,batch,ref,amount\n'+''.join(f'2026-01-01,USD,P1,{line}\n' for line in lines.splitlines())
            self.db.commit(parse('lines.csv',body.encode(),Mapping(role,1)),True)
        self.check_group([1,2,3],[2000,3000,5000])
        with self.assertRaises(ValueError):self.db.correct(1,'-2','wrong sign')

    def test_configurable_order_and_scope(self):
        self.add('S',[100]);self.add('D',[98])
        self.db.publish(steps=['fee','reference'],conditions={'currency':'USD','minimum_minor':5000},fee={'currency':'USD','minor':200})
        item=self.db.match()[0]
        self.assertEqual(item['applied'],['fee','reference'])
        self.db.publish(steps=['reference'],conditions={'currency':'EUR','minimum_minor':0})
        self.assertEqual(self.db.match()[0]['reason'],'outside rule scope')
        with self.assertRaises(ValueError):self.db.publish(steps=['reference','reference'])
        with self.assertRaises(ValueError):self.db.publish(conditions={'eval':'expression'})




