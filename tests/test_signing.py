import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from arithfold.signing import verify
from issuer import generate, sign


class Signing(unittest.TestCase):
    def test_offline(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            key = root/'synthetic'
            public = generate(key)
            artifact = root/'update'
            artifact.write_bytes(b'fixture')
            from hashlib import sha256
            payload = dict(kind='release', product='Arithfold', version='1.0.1',
                           schema=1, sha256=sha256(b'fixture').hexdigest())
            manifest = sign(key, payload)
            verify(manifest, public, artifact)
            artifact.write_bytes(b'bad')
            with self.assertRaises(ValueError):
                verify(manifest, public, artifact)

            with self.assertRaises(ValueError):verify(sign(key,dict(kind='release',product='Arithfold',version='2.0.0',schema=2)),public,root/'absent')

    def test_synthetic_update_flow(self):
        from arithfold.signing import RELEASE_PUBLIC
        directory=Path(__file__).parent
        artifact=directory/'synthetic-update.txt'
        manifest=(directory/'synthetic-update.json').read_text()
        result=verify(manifest,RELEASE_PUBLIC,artifact)
        self.assertEqual(result['schema'],2)
        self.assertEqual(result['version'],'1.0.1')
        with self.assertRaises(ValueError):verify(manifest,RELEASE_PUBLIC,directory/'synthetic-update.json')


