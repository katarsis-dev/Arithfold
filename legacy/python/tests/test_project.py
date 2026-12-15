import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from arithfold.project import Project
from arithfold.ingest import Mapping, parse


class Journey(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name)/'bank.af'
        self.db = Project.create(self.path, 'Test', 'Z', 'Checking', '2026-01-01', '2026-01-31')
        self.addCleanup(self.db.close)

    def load(self, side, rows, **kwargs):
        data = ('date,amount,ref,currency,note\n'+rows).encode('utf-8-sig')
        m = Mapping(side, 1, 'wire', **kwargs)
        return self.db.commit(parse('input.csv', data, m), approved=True)

    def test_import(self):
        rows = '2026-01-01,100,A,USD,"test\nnotes"\n2026-01-02,1.005,X,USD,invalid'
        self.load('B', rows)
        self.assertEqual(self.db.page()[0]['amount'], 10000)
        self.assertIn('precision', self.db.errors()[0]['reason'])
        with self.assertRaises(ValueError):
            self.load('B', rows)
        backup = self.path.with_suffix('.bak')
        self.db.backup(backup)
        restored = Project.restore(backup, self.path.with_suffix('.copy'))
        self.addCleanup(restored.close)
        self.assertTrue(restored.source(1).endswith(rows.encode()))
        self.assertEqual(restored.page(), self.db.page())

    def test_run_and_reverse(self):
        self.load('B', '2026-01-01,-100,A,USD,b\n2026-01-01,40,B,USD,b')
        self.load('L', '2026-01-01,-100,A,USD,l\n2026-01-01,40,B,USD,l\n2026-01-01,40,B,USD,l')
        self.db.publish(auto=True)
        preview = self.db.match(preview=True)
        self.assertEqual([r['residual'] for r in self.db.page()],
                         [-10000, 4000, -10000, 4000, 4000])
        self.assertEqual(self.db.match(), preview)
        self.assertEqual([r['residual'] for r in self.db.page()], [0, 4000, 0, 4000, 4000])
        with self.assertRaises(ValueError):
            self.db.confirm(1, 1, 3, -1, 'reuse')
        self.db.reverse(1, 'source disputed')
        self.assertEqual(self.db.page()[0]['residual'], -10000)
        self.assertEqual(len(self.db.query('select * from allocations')), 4)
        with self.assertRaises(ValueError):
            self.db.reverse(1, 'again')
        self.db.confirm(1, 2, 4, 3000, 'partial')
        with self.assertRaises(ValueError):
            self.db.confirm(1, 2, 5, 2000, 'overlap')
        self.assertEqual(self.db.page()[1]['residual'], 1000)

    def test_xlsx_reports(self):
        from openpyxl import Workbook, load_workbook
        from io import BytesIO
        import csv
        w = Workbook()
        s = w.create_sheet('Checking')
        s.append(['date', 'amount', 'ref', 'currency'])
        s.append(['2026-01-01', '100.00', 'A', 'USD'])
        out = BytesIO()
        w.save(out)
        self.db.commit(parse('ledger.xlsx', out.getvalue(),
                       Mapping('L', 1, 'wire', sheet='Checking')), True)
        self.load('B', '2026-01-01,100,A,USD,=1+2\n2026-01-02,10,D,USD,open')
        self.db.publish(auto=True)
        self.db.match()
        from arithfold.reports import export, summary
        self.assertEqual(summary(self.db)['B USD'], dict(
            count=2, original=11000, allocated=10000, residual=1000, open=1))
        for ext in ['.xlsx', '.csv', '.pdf']:
            export(self.db, self.path.with_suffix(ext))
        with self.path.with_suffix('.csv').open(encoding='utf-8-sig') as f:
            rows = list(csv.DictReader(f))
        self.assertEqual(rows[1]['note'], "'=1+2")
        self.assertEqual(rows[2]['residual'], '1000')
        self.assertEqual(load_workbook(self.path.with_suffix('.xlsx')).active.max_row, 4)
        self.assertTrue(self.path.with_suffix('.pdf').read_bytes().startswith(b'%PDF'))

    def test_reopen_requires_review(self):
        self.load('B', '2026-01-01,100,A,USD,b')
        self.load('L', '2026-01-01,100,A,USD,l')
        self.db.publish(auto=True)
        self.db.match()
        self.db.reverse(1, 'wrong party')
        self.assertEqual(self.db.match()[0]['state'], 'review')

    def test_correct_stale_and_finalize(self):
        self.load('B', '2026-01-01,100,A,USD,b')
        self.load('L', '2026-01-01,101,A,USD,l')
        self.db.publish()
        self.db.match()
        self.db.correct(2, '100', 'transcription')
        self.assertIn(b'101', self.db.source(2))
        with self.assertRaises(ValueError):
            self.db.confirm(1, 1, 2, 10000, 'stale')
        self.db.match()
        self.db.review(2, 1, 'note', 'manual evidence')
        self.db.confirm(2, 1, 2, 10000, 'verified')
        self.db.finalize(2)
        with self.assertRaises(ValueError):
            self.db.reverse(1, 'closed')
        self.db.reopen(2, 'check')
        self.db.reverse(1, 'check')
        self.assertEqual(self.db.page()[0]['residual'], 10000)

    def test_migrate(self):
        import sqlite3
        from arithfold.project import SCHEMA
        path = self.path.with_suffix('.old')
        db = sqlite3.connect(path)
        db.executescript(SCHEMA)
        db.close()
        migrated = Project.migrate(path)
        self.addCleanup(migrated.close)
        self.assertEqual(migrated.db.execute('pragma user_version').fetchone()[0], 2)
        self.assertTrue(path.with_suffix('.old.v1.bak').exists())

    def test_archive(self):
        self.db.settings('Renamed', '2026-01-01', '2026-01-31', True)
        self.assertEqual(self.db.query('select name from project')[0]['name'], 'Renamed')
        with self.assertRaises(ValueError):
            self.load('B', '2026-01-01,100,A,USD,b')

    def test_period_balance(self):
        self.load('B','2026-01-01,100,A,USD,b\n2026-01-02,-40,B,USD,b\n2026-02-01,50,F,USD,b')
        self.load('B','2025-12-31,200,C,USD,opening',opening=True)
        self.assertIsNone(self.db.balance_report('USD')['difference'])
        self.db.balances('USD','500','560')
        self.assertEqual(self.db.balance_report('USD')['difference'],0)
        self.assertEqual(self.db.balance_report('USD')['net'],6000)
        with self.assertRaises(ValueError):self.load('B','2025-12-31,200,C,USD,reimport',opening=True)

    def test_cancel_rolls_back(self):
        batch=parse('b.csv',b'date,amount,ref,currency\n2026-01-01,40,B,USD\n2026-01-02,50,C,USD',Mapping('B',1))
        steps=iter([False,True])
        with self.assertRaises(InterruptedError):self.db.commit(batch,True,lambda:next(steps))
        self.assertEqual(self.db.page(),[])
        self.assertEqual(self.db.query('select id from sources'),[])

    def test_trust_requires_distinct_reference(self):
        with self.assertRaises(ValueError):self.load('B','2026-01-01,100,A,USD,b',columns={'ref':'note'})

    def test_tampered_source_blocks_run(self):
        self.load('B','2026-01-01,100,A,USD,b')
        self.load('L','2026-01-01,100,A,USD,l')
        self.db.publish(auto=True)
        with self.db.db:
            self.db.db.execute("update sources set data=x'00' where id=1")
        with self.assertRaises(ValueError):self.db.match()
        self.assertEqual(self.db.query('select * from allocations'),[])

    def test_zero_is_visible(self):
        self.load('B','2026-01-01,0,A,USD,b')
        self.db.publish(auto=True)
        self.assertEqual(self.db.match()[0]['reason'],'zero amount')

    def test_editing_period_cannot_reuse_other_run(self):
        self.load('B','2026-02-01,100,A,USD,b')
        self.load('L','2026-01-01,100,A,USD,l')
        self.db.publish(auto=True)
        self.db.match()
        with self.assertRaises(ValueError):self.db.confirm(1,1,2,10000,'future')

    def test_carry_is_not_a_new_period_movement(self):
        self.load('B','2025-12-31,100,A,USD,b')
        self.load('L','2025-12-31,100,A,USD,l')
        self.db.publish(auto=True)
        self.assertEqual(self.db.match()[0]['state'],'review')

    def test_evidence_links(self):
        self.load('B','2026-01-01,100,A,USD,b')
        self.load('L','2026-01-01,100,A,USD,l')
        self.db.publish(auto=True)
        self.db.match()
        evidence=self.db.inspect_record(1)
        self.assertEqual(evidence['raw']['note'],'b')
        self.assertEqual(evidence['decisions'][0]['value'],10000)
        self.assertEqual(evidence['decisions'][0]['rule'],1)
        self.assertEqual(evidence['decisions'][0]['counterpart'],2)
        self.db.reverse(1,'override')
        self.db.review(1,1,'resolve','local evidence')
        self.assertEqual(self.db.inspect_record(1)['reviews'][0]['reason'],'local evidence')

    def test_delete_requires_archived_name(self):
        with self.assertRaises(ValueError):self.db.delete_archived('Test')
        self.db.settings('Test','2026-01-01','2026-01-31',True)
        with self.assertRaises(ValueError):self.db.delete_archived('Other')
        self.assertTrue(self.path.exists())
        self.db.delete_archived('Test')
        self.assertFalse(self.path.exists())

    def test_closed_report_preserves_allocations(self):
        from arithfold.reports import export
        import csv
        self.load('B','2026-01-01,100,A,USD,b')
        self.load('L','2026-01-01,100,A,USD,l')
        self.db.publish(auto=True)
        self.db.match()
        self.db.finalize(1)
        self.db.reopen(1,'review')
        self.db.reverse(1,'hold')
        report=self.path.with_suffix('.csv')
        export(self.db,report,closure=1)
        with report.open(encoding='utf-8-sig') as stream:
            rows=list(csv.DictReader(stream))
        self.assertEqual(rows[0]['allocated'],'10000')
        self.assertEqual(rows[0]['scope'],'snapshot 1')
        self.assertEqual(rows[0]['rule'],'1')
        self.assertEqual(rows[0]['status'],'allocated')
        self.assertEqual(rows[0]['source_hash'],self.db.query('select hash from sources where id=1')[0]['hash'])

    def test_report_no_silent_empty_pdf(self):
        from arithfold.reports import export
        path=self.path.with_suffix('.pdf')
        with self.assertRaises(ValueError):export(self.db,path,'EUR')
        self.assertFalse(path.exists())

    def test_multipage_readback(self):
        from arithfold.reports import export
        import subprocess
        self.load('B','\n'.join(f'2026-01-01,{i},B{i},USD,bank' for i in range(1,66)))
        path=self.path.with_suffix('.pdf')
        export(self.db,path)
        text=subprocess.check_output(['pdftotext','-layout',str(path),'-'],text=True)
        self.assertEqual(text.count('Arithfold'),3)
        self.assertEqual(text.count('USD'),65)
        self.assertIn('6500',text)
        self.assertIn('1:66',text)

    def test_bank_acceptance_journey(self):
        from io import BytesIO
        from openpyxl import Workbook
        from arithfold.reports import export,summary
        import csv
        self.load('B','2026-01-01,100,A,USD,b\n2026-01-02,-50,B,USD,b\n2026-01-03,30,C,USD,b')
        wb=Workbook()
        s=wb.create_sheet('Ledger')
        s.append(['date','debit','credit','ref','currency'])
        s.append(['2026-01-01',100,0,'A','USD'])
        for i in range(2):s.append(['2026-01-02',0,50,'B','USD'])
        file=BytesIO()
        wb.save(file)
        self.db.commit(parse('book.xlsx', file.getvalue(), Mapping('L',1,'wire',sheet='Ledger')), True)
        self.db.publish(auto=True)
        result=self.db.match()
        self.assertEqual([r['state'] for r in result],['auto','review','unmatched'])
        self.assertEqual(result[0]['members'],[1,4])
        self.assertEqual(result[1]['members'],[2,5,6])
        self.assertEqual(result[2]['members'],[3])
        self.assertEqual(summary(self.db)['B USD']['residual'],-2000)
        self.assertEqual(summary(self.db)['L USD']['residual'],-10000)
        closure=self.db.finalize(1)
        out=self.path.with_suffix('.csv')
        export(self.db,out,closure=closure)
        with out.open(encoding='utf-8-sig') as report:
            self.assertEqual([int(row['residual']) for row in csv.DictReader(report)], [0,-5000,3000,0,-5000,-5000])
        backup=self.path.with_suffix('.backup')
        self.db.backup(backup)
        restored=Project.restore(backup,self.path.with_suffix('.restored'))
        self.addCleanup(restored.close)
        self.assertEqual(restored.source(2),file.getvalue())
        self.assertEqual(restored.page(),self.db.page())
        self.assertTrue(restored.closed(1))

    def test_golden28_replay(self):
        self.load('B','2026-01-01,100,A,USD,b')
        self.load('L','2026-01-01,100,A,USD,l')
        self.db.publish(auto=True)
        self.db.match()
        self.db.finalize(1)
        manual=self.db.publish(auto=False)
        before=self.db.db.serialize()
        report=self.db.replay(1,manual)
        self.assertEqual(report['baseline']['automatic'],1)
        self.assertEqual(report['candidate']['automatic'],0)
        self.assertEqual(report['candidate']['residuals'],{'B USD':10000,'L USD':10000})
        self.assertEqual(report['changed_records'],[1,2])
        self.assertEqual(report,self.db.replay(1,manual))
        with self.assertRaises(InterruptedError):self.db.replay(1,manual,cancel=lambda:True)
        self.assertEqual(self.db.db.serialize(),before)
        self.assertEqual(self.db.revert(1),3)
        self.assertEqual(self.db.replay(1,3)['changed_records'],[])

    def test_fuzzy_review_only(self):
        self.load('B','2026-01-01,100,TX-01,USD,North Traders')
        self.load('L','2026-01-02,99.99,TX01,USD,North Trader')
        weights={'identifier':40,'party':30,'amount':20,'date':10}
        self.db.publish(auto=True,days=1,tolerance=1,weights=weights,minimum=75)
        item=self.db.match()[0]
        self.assertEqual(item['state'],'review')
        self.assertEqual(item['pairs'][0]['delta'],1)
        evidence=item['pairs'][0]['weighted']
        self.assertEqual(evidence['identifier'],40)
        self.assertGreaterEqual(sum(evidence.values()),75)
        self.assertEqual(self.db.page()[0]['residual'],10000)
        with self.assertRaises(ValueError):self.db.publish(weights={'eval':100})












