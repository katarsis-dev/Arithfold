import unittest,json
from tempfile import TemporaryDirectory
from pathlib import Path
from arithfold.project import Project
from arithfold.ingest import Mapping,parse
from arithfold.templates import starter,preview,portable,activate,mapping


class Templates(unittest.TestCase):
    def setUp(self):
        tmp=TemporaryDirectory();self.addCleanup(tmp.cleanup)
        def new(name):
            db=Project.create(Path(tmp.name)/name,name,'secret entity','private account','2026-01-01','2026-01-31')
            self.addCleanup(db.close);return db
        self.a=new('source');self.b=new('dest')

    def test_roundtrip(self):
        self.a.publish(auto=True,days=2,text=True)
        for side in 'BL':
            data=f'posted,value,currency,ref,note\n2026-01-02,100,USD,SECRET-{side},hidden'.encode()
            self.a.commit(parse('private.csv',data,Mapping(side,1,'private namespace',columns={'date':'posted','amount':'value'})),True)
        document=portable(self.a,'bank','xlsx')
        for token in ('SECRET','hidden','private','secret entity','source'):
            self.assertNotIn(token,document)
        config=preview(document)
        self.assertEqual(self.b.query('select * from rules'),[])
        activate(self.b,config)
        for side in 'BL':
            data=f'posted,value,currency,ref,note\n2026-01-02,100,USD,ABC,{side}'.encode()
            self.b.commit(parse('new.csv',data,mapping(self.b,side)),True)
        self.assertEqual(self.b.match()[0]['state'],'review')
        self.assertEqual(self.b.rule_config(1)['days'],2)
        self.assertEqual(portable(self.b,'bank','xlsx'),document)

    def test_starters(self):
        for name,roles in [('bank',['B','L']),('receivable',['I','P']),('expense',['E','K']),('payout',['S','D']),('purchase',['PO','GR','AP'])]:
            config=preview(starter(name))
            for role in roles:self.assertIn(role,config['mappings'])

    def test_reject(self):
        for change in [dict(version=99),dict(command='bad'),dict(workflow='/private'),dict(report='secret')]:
            with self.assertRaises(ValueError):preview(json.dumps(dict(json.loads(starter('bank')),**change)))
