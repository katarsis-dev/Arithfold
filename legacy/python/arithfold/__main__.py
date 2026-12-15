from pathlib import Path
from .desktop import Gtk, Workspace

import sys

# Never register a synthetic self-test window on a running user's D-Bus instance.
app = Gtk.Application() if sys.argv[1:] == ['--self-test'] else Gtk.Application(application_id='com.zerolab.Arithfold')


def smoke_test():
    from tempfile import TemporaryDirectory
    from .project import Project
    from .reports import export
    from openpyxl import load_workbook
    app.register()
    with TemporaryDirectory(dir=Path.cwd()) as tmp:
        window = Workspace(app, Path(tmp))
        window.present()
        window.demo()
        db = window.project
        result = db.match()
        if [item['state'] for item in result] != ['auto', 'review', 'unmatched']:
            raise RuntimeError('Unexpected demo decisions')
        db.close()
        restored = Project(db.path)
        report = Path(tmp)/'demo.xlsx'
        export(restored, report)
        restored.close()
        workbook = load_workbook(report)
        if workbook.active.max_row != 7 or workbook.active['G2'].value != '0':
            raise RuntimeError('Export mismatch')
        workbook.close()
        window.destroy()
        print('demo, reopen and export OK')


if sys.argv[1:] == ['--self-test']:
    smoke_test()
else:
    app.connect('activate', lambda a: Workspace(a, Path.cwd()/'.local'/'projects').present())
    app.run()
