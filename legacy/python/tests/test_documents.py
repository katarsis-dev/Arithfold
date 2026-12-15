from io import BytesIO
import unittest
import cairo
from PIL import Image
from arithfold.documents import extract, reviewed


def fixture(pdf):
    output=BytesIO()
    surface=cairo.PDFSurface(output,850,300) if pdf else cairo.ImageSurface(cairo.FORMAT_RGB24,850,300)
    c=cairo.Context(surface)
    c.set_source_rgb(1,1,1);c.paint();c.set_source_rgb(0,0,0)
    c.select_font_face('Sans');c.set_font_size(38)
    for i,s in enumerate(['Invoice 4832','2026-01-05','TOTAL USD 123.45']):
        c.move_to(35,65+70*i);c.show_text(s)
    if not pdf:surface.write_to_png(output)
    surface.finish()
    return output.getvalue()


class Documents(unittest.TestCase):
    def test_pdf(self):
        data=fixture(True)
        page=extract(data,1)
        self.assertIn('123.45',page['text'])
        self.assertEqual(page['method'],'text')
        with self.assertRaises(ValueError):extract(data,2)
        with self.assertRaises(ValueError):extract(b'%PDF-broken',1)

    def test_scanned_rotated(self):
        image=Image.open(BytesIO(fixture(False)))
        out=BytesIO();image.rotate(90,expand=True).save(out,'JPEG')
        page=extract(out.getvalue(),1,rotation=270)
        self.assertIn('123.45',page['text'])
        self.assertEqual(page['method'],'ocr')
        with self.assertRaises(ValueError):extract(fixture(False),1,language='unknown')

    def test_review(self):
        data=fixture(False)
        page=extract(data,1)
        batch=reviewed('sample.png',data,page,'E','2026-01-05','123.45','USD','4832','merchant unreadable')
        self.assertEqual(batch.rows[0][2],12345)
        self.assertEqual(batch.mapping.namespace,'')
        self.assertEqual(batch.data,data)
        self.assertIn('123.45',batch.attributes[1]['text'])

    def test_scanned_pdf_expense(self):
        from tempfile import TemporaryDirectory
        from pathlib import Path
        from arithfold.project import Project
        from arithfold.ingest import parse,Mapping
        image=Image.open(BytesIO(fixture(False)))
        out=BytesIO();image.save(out,'PDF')
        data=out.getvalue();page=extract(data,1)
        self.assertEqual(page['method'],'ocr')
        with TemporaryDirectory() as tmp:
            db=Project.create(Path(tmp)/'e.af','Test','Z','Card','2026-01-01','2026-01-31')
            self.addCleanup(db.close)
            for source,info,name in [(data,page,'a.pdf'),(fixture(False),extract(fixture(False),1),'b.png')]:
                db.commit(reviewed(name,source,info,'E','2026-01-05','123.45','USD','4832','vendor unreadable'),True)
            db.commit(parse('card.csv',b'date,amount,currency,ref\n2026-01-05,123.45,USD,4832',Mapping('K',1)),True)
            db.publish(auto=True)
            item=db.match()[0]
            self.assertEqual(item['state'],'review')
            self.assertIn('duplicate',item['reason'])
            self.assertEqual(db.inspect_record(1)['raw']['reviewed']['note'],'vendor unreadable')
            db.confirm(1,1,3,12345,'verified')
            self.assertEqual([r['residual'] for r in db.page()],[0,12345,0])

