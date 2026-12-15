import random
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from arithfold.ingest import parse,Mapping
from arithfold.project import Project
from arithfold.domain import minor


class Conservation(unittest.TestCase):
    def test_random_signed_roundtrip(self):
        rng=random.Random(712)
        for code,scale in [('JPY',0),('KWD',3),('USD',2)]:
            for _ in range(1000):
                n=rng.randrange(1,2**63)
                whole,fraction=divmod(n,10**scale)
                raw=str(whole)+(f'.{fraction:0{scale}d}' if scale else '')
                self.assertEqual(minor(raw,code),n)
                self.assertEqual(minor('-'+raw,code),-n)

    def test_partial_reversal_and_capacity(self):
        rng=random.Random(112)
        with TemporaryDirectory() as temp:
            db=Project.create(Path(temp)/'bank.af','Test','Z','a','2026-01-01','2026-01-31')
            amounts=[rng.randrange(2,50000)*rng.choice([-1,1]) for i in range(40)]
            for side in 'BL':
                body='date,amount,currency,note\n'+''.join(f'2026-01-01,{n},JPY,{side}\n' for n in amounts)
                db.commit(parse('data.csv',body.encode(),Mapping(side,1)),True)
            db.publish(auto=False)
            db.match()
            for i,n in enumerate(amounts,1):
                part=rng.randrange(1,abs(n))*(1 if n>0 else -1)
                key=db.confirm(1,i,i+40,part,'part')
                with self.assertRaises(ValueError):db.confirm(1,i,i+40,n,'reuse')
                self.assertEqual(db.page()[i-1]['residual'],n-part)
                db.reverse(key,'undo')
                self.assertEqual(db.page()[i-1]['residual'],n)
                db.confirm(1,i,i+40,n,'full')
            self.assertTrue(all(r['residual']==0 for r in db.page()))
            db.close()
