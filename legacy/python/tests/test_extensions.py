import unittest
from arithfold.extensions import adapt,propose
from arithfold.ingest import Mapping


class TestAdapters(unittest.TestCase):
    def test_sample(self):
        def provider(columns):
            return {'amount':'net','date':'posted','ref':'transfer'}
        source=b'posted,net,transfer,currency\n2026-01-03,100.50,K,USD'
        batch=adapt(provider,'statement.csv',source,Mapping('B',1))
        self.assertEqual(batch.rows[0][2],10050)
        self.assertEqual(batch.data,source)
        self.assertEqual(batch.mapping.namespace,'')

    def test_strategy_cannot_auto(self):
        def strategy(records):
            yield (1,2,'same branch')
        rows=[dict(id=1,side='B',currency='USD',residual=100),
              dict(id=2,side='L',currency='USD',residual=90)]
        self.assertEqual(propose(strategy,rows),[dict(bank=1,ledger=2,state='review',reason='same branch',delta=10)])
        rows[1]['currency']='EUR'
        with self.assertRaises(ValueError):propose(strategy,rows)
