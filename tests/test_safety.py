import unittest
from arithfold.engine import reconcile


class Golden(unittest.TestCase):
    def pair(self, amount=10000, ref='A', day='2026-01-01', currency='USD', days=0, tolerance=0, neighbors=1, blocked=False):
        bank = dict(id=1, amount=10000, residual=10000, side='B', currency='USD',
                    namespace='wire', ref='A', day='2026-01-01', note='', opening=False)
        ledger = dict(bank, amount=amount, residual=amount,
                      side='L', ref=ref, day=day, currency=currency)
        return reconcile([bank]+[dict(ledger, id=i+2) for i in range(neighbors)], dict(text=False, auto=True, days=days, tolerance=tolerance), blocked)[0]

    def test_strict(self):
        self.assertEqual(self.pair()['allocation'], 10000)
        self.assertEqual(self.pair(ref='')['state'], 'review')
        self.assertEqual(self.pair(neighbors=2)['state'], 'review')
        self.assertEqual(self.pair(-10000)['reason'], 'direction')
        self.assertEqual(self.pair(9999)['pairs'][0]['delta'], 1)
        self.assertEqual(self.pair(9999, tolerance=1)['state'], 'review')
        self.assertEqual(self.pair(day='2026-01-02')['reason'], 'date')
        self.assertEqual(self.pair(day='2026-01-02', days=1)['state'], 'review')
        self.assertEqual(self.pair(currency='EUR')['state'], 'unmatched')
        self.assertEqual(self.pair(blocked=True)['state'], 'review')
        self.assertEqual(self.pair(neighbors=65)['state'], 'LIMITED')

    def test_tolerance_overlap(self):
        from arithfold.ingest import parse, Mapping
        from arithfold.project import Project
        from tempfile import TemporaryDirectory
        from pathlib import Path
        with TemporaryDirectory() as tmp:
            p = Project.create(Path(tmp)/'p', 'p', 'z', 'a', '2026-01-01', '2026-01-31')
            for side, rows in [('B', '100,A'), ('L', '100,A\n99.99,B')]:
                data = 'amount,ref,date,currency\n' + \
                    ''.join(row+',2026-01-01,USD\n' for row in rows.splitlines())
                p.commit(parse('a.csv', data.encode(), Mapping(side, 1, 'x')), True)
            p.publish(auto=True, tolerance=1)
            self.assertFalse(any(x['state'] == 'auto' for x in p.match()))
            p.close()
