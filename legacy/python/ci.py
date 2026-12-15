"""Local bank-development CI; requires a GTK display and native dependencies."""
from pathlib import Path
import hashlib
import os
import subprocess
import sys


root = Path(__file__).resolve().parent
repo = root.parents[1]
os.chdir(root)
(repo/'.local/tmp').mkdir(parents=True, exist_ok=True)
os.environ['TMPDIR'] = str(repo/'.local/tmp')
os.environ['PYTHONPATH'] = os.pathsep.join(map(str, [repo/'.local/libs',root]))
expected = 'b60b098e7aba648479a203c558f7d368120bf970721f4f33692f807830b69955'
if hashlib.sha256((repo/'docs/prd/Arithfold_PRD_v1.2.md').read_bytes()).hexdigest() != expected:
    sys.exit('PRD changed: obtain owner verification of oracle before testing')


def run(*args):
    print(' '.join(args), flush=True)
    subprocess.run([sys.executable,*args], check=True, timeout=300)


run('-m','unittest','discover','-s','tests')
run('tests/quality.py')
run('tests/group_quality.py')
run('tests/render.py')
run('tests/cancellation.py')
run('tests/bench.py')
run('build_bank.py')
app = Path('dist/Arithfold-bank-1-dev.pyz')
if hashlib.sha256(app.read_bytes()).hexdigest() != app.with_suffix('.sha256').read_text().split()[0]:
    sys.exit('Bundle hash mismatch')
run('-I', str(app), '--self-test')
