from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import zipfile


class Bundle(unittest.TestCase):
    def test_reproducible_development_app(self):
        from build_bank import build
        with tempfile.TemporaryDirectory() as temp:
            bundle = Path(temp)/'app.pyz'
            other = bundle.with_name('second.pyz')
            build(bundle)
            build(other)
            self.assertEqual(bundle.read_bytes(),other.read_bytes())
            with zipfile.ZipFile(bundle) as archive:
                self.assertIn('NOTICES.txt',archive.namelist())
                self.assertNotIn('issuer.py',archive.namelist())
                self.assertFalse(any(p.endswith(('.af','.key')) for p in archive.namelist()))
            result=subprocess.run([sys.executable,'-I',str(bundle),'--self-test'],cwd=temp,
                                  capture_output=True,text=True,timeout=20)
            self.assertEqual(result.returncode,0,result.stderr)
            self.assertIn('demo, reopen and export OK',result.stdout)
