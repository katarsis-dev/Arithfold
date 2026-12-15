import unittest
from arithfold.ingest import Mapping,parse
from openpyxl import Workbook
from io import BytesIO


class Formats(unittest.TestCase):
    def test_locale(self):
        m = Mapping('B',-1,point=',',dates='%d/%m/%Y',encoding='cp1252',delimiter='\t')
        data='date\tdebit\tcredit\tcurrency\tnote\n31/01/2026\t1.000,75\t0\tEUR\tcafé'.encode('cp1252')
        batch = parse('asset.tsv',data,m)
        self.assertEqual(batch.rows,[(2,'2026-01-31',-100075,'EUR','','café',None)])

    def test_formula(self):
        wb=Workbook()
        wb.active.append(['amount','date','ref','currency'])
        wb.active.append(['=1+1','2026-01-01','a','USD'])
        data=BytesIO()
        wb.save(data)
        with self.assertRaisesRegex(ValueError,'Formula'):
            parse('linked.xlsx',data.getvalue(),Mapping('L',1,sheet='Sheet'))

    def test_delimiter_detection(self):
        from arithfold.ingest import detect
        suggestion=detect('asset.csv',b'export\nPosted;Value;Currency;Reference\n2026-01-01;1,23;EUR;AB')
        self.assertEqual(suggestion['delimiter'],';')
        self.assertEqual(suggestion['header'],2)
        self.assertEqual(suggestion['columns']['date'],'posted')
        self.assertNotIn('namespace',suggestion)
        self.assertNotIn('sign',suggestion)

    def test_invalid_dates_and_controls(self):
        sample=b'date,amount,currency,ref\n2026-1-1,10,USD,ABC\n2026-01-01,20,USD,abc\x0b'
        result=parse('x.csv',sample,Mapping('B',1))
        self.assertEqual(len(result.issues),2)

    def test_bad_archive_paths(self):
        from zipfile import ZipFile
        for name in ('/absolute','../file','xl/..\\evil'):
            data=BytesIO()
            with ZipFile(data,'w') as archive:
                archive.writestr(name,b'bad')
            with self.assertRaisesRegex(ValueError,'Unsafe'):
                parse('a.xlsx',data.getvalue(),Mapping('L',1,sheet='Checking'))

    def test_asset_perspective(self):
        for direction in (1,-1):
            for debit,credit,expected in [('100','',10000),('','100',-10000)]:
                sample=f'date,debit,credit,currency,ref\n2026-01-01,{debit},{credit},USD,X'
                parsed=parse('a.csv',sample.encode(),Mapping('L',direction,'test'))
                self.assertEqual(parsed.rows[0][2],direction*expected)

