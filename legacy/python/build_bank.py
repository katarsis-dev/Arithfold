"""Build a local development archive. Not an installer or redistribution bundle."""
from pathlib import Path
import hashlib
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[1]
MODULES = ['__main__','desktop','domain','engine','extensions','ingest','project','reports','signing','simulation','grouped','purchase','documents','adaptive','templates']


def build(path: Path):
    entries = {'__main__.py': b'import arithfold.__main__\n', 'arithfold/__init__.py': b''}
    for module in MODULES:
        key = f'arithfold/{module}.py'
        entries[key] = (ROOT/key).read_bytes()
    libs = REPO/'.local/libs'
    for name in ('openpyxl','et_xmlfile','defusedxml'):
        if not (libs/name/'__init__.py').is_file():
            raise ValueError('Install requirements.txt into .local/libs first')
        for item in (libs/name).rglob('*.py'):
            if item.is_symlink():
                raise ValueError('Unexpected link')
            entries[item.relative_to(libs).as_posix()] = item.read_bytes()
    entries['NOTICES.txt'] = (REPO/'docs/NOTICES.txt').read_bytes()
    entries['GUIDE.md'] = (REPO/'docs/GUIDE.md').read_bytes()
    entries['requirements.txt'] = (ROOT/'requirements.txt').read_bytes()
    path.parent.mkdir(exist_ok=True, parents=True)
    with path.open('wb') as target:
        target.write(b'#!/usr/bin/python -I\n')
        with ZipFile(target, 'w') as archive:
            for name, data in sorted(entries.items()):
                archive.writestr(ZipInfo(name),data,compress_type=ZIP_DEFLATED)
    path.chmod(0o700)
    checksum = hashlib.sha256(path.read_bytes()).hexdigest()
    path.with_suffix('.sha256').write_text(f'{checksum}  {path.name}\n')
    return checksum


if __name__ == '__main__':
    print(build(ROOT/'dist/Arithfold-bank-1-dev.pyz'))
