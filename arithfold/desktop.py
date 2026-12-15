from .reports import summary, export
from .ingest import Mapping, parse
from .project import Project
from pathlib import Path
from threading import Thread, Event
from uuid import uuid4
import json
import gi
gi.require_version('Gtk', '4.0')
from gi.repository import Gtk, GLib  # noqa: E402


def box(vertical=False): return Gtk.Box(
    orientation=Gtk.Orientation.VERTICAL if vertical else Gtk.Orientation.HORIZONTAL, spacing=8)


def label(text): return Gtk.Label(label=text, xalign=0, wrap=True, selectable=True)


def entry(prompt, value=''):
    e = Gtk.Entry(placeholder_text=prompt, text=value,
                  tooltip_text=prompt, hexpand=True, width_chars=9)
    return e


def group(parent, *children):
    bar = box()
    parent.append(bar)
    for c in children:
        bar.append(label(c) if isinstance(c, str) else c)
    return bar


def output(parent, wrap=False):
    text = Gtk.TextView(editable=False, monospace=True, left_margin=12,
                        top_margin=10, wrap_mode=Gtk.WrapMode.WORD_CHAR if wrap else Gtk.WrapMode.NONE)
    parent.append(Gtk.ScrolledWindow(child=text, vexpand=True, hexpand=True))
    return lambda s: text.get_buffer().set_text(s)


class Workspace(Gtk.ApplicationWindow):
    def __init__(self, app, home: Path):
        super().__init__(application=app, title='Arithfold by Zerolab', default_width=1120, default_height=680)
        self.home = home.resolve()
        home.mkdir(exist_ok=True, parents=True, mode=0o700)
        self.project = None
        self.batch = None
        self.stop = Event()
        self.offset = 0
        root = box(True)
        self.set_child(root)
        for side in ['top', 'bottom', 'start', 'end']:
            getattr(root, 'set_margin_'+side)(14)
        self.title = label('Local bank reconciliation')
        self.title.set_hexpand(True)
        brand = Gtk.Label(label='Arithfold  /  Zerolab')
        brand.add_css_class('title-2')
        dark = Gtk.CheckButton(label='Dark')
        dark.connect('toggled', lambda b: Gtk.Settings.get_default().set_property(
            'gtk-application-prefer-dark-theme', b.get_active()))
        group(root, brand, self.title, dark)
        self.tabs = Gtk.Notebook(vexpand=True, scrollable=True)
        root.append(self.tabs)
        self.status = label('Offline   ·   Create a project or open the synthetic demo.')
        self.status.set_hexpand(True)
        self.cancel = self.button('Cancel', self.request_cancel)
        self.cancel.set_sensitive(False)
        group(root, self.status, self.cancel)
        self.connect('close-request', self.closing)
        b = self.button
        p = self.tab('Projects')
        self.projects = Gtk.DropDown(hexpand=True, enable_search=True)
        self.list_projects()
        group(p, 'Local files', self.projects, b(
            'Open', self.open), b('New synthetic demo', self.demo))
        group(p, 'Synthetic workflows', b('Invoices and payment',lambda:self.demo_workflow('receivable')),
              b('Gross to net',lambda:self.demo_workflow('payout')),
              b('Expenses',lambda:self.demo_workflow('expense')), b('Purchase',lambda:self.demo_workflow('purchase')))
        self.name = entry('Name')
        self.entity = entry('Entity')
        self.account = entry('Asset account')
        self.start = entry('YYYY-MM-DD')
        self.end = entry('YYYY-MM-DD')
        group(p, 'New project', self.name, self.entity, self.account)
        self.new_project = b('Create', self.create)
        group(p, 'Period', self.start, 'through', self.end, self.new_project)
        group(p, b('Back up…', lambda: self.pick(self.backup, True)), b(
            'Restore to new project…', lambda: self.pick(self.restore)))
        p.append(label('Bank assets • Use one entity and account per project. Import both sides, approve the mapping, publish a rule and preview before running. All displayed amounts are signed integer minor units. Backups include original files; protect them like the originals.'))
        self.totals = label('')
        self.balance_currency = entry('Currency')
        self.balance_start = entry('Opening balance')
        self.balance_end = entry('Closing balance')
        group(p, 'Period balances', self.balance_currency, self.balance_start, self.balance_end,
              b('Save balances', self.save_balances), b('Check', self.show_balances))
        self.bank_summary = label('')
        p.append(self.bank_summary)
        p.append(Gtk.ScrolledWindow(child=self.totals, vexpand=True))
        p = self.tab('Import')
        self.file = entry('CSV, TSV or XLSX path')
        self.sheet = entry('Excel sheet')
        self.side = entry('B or L')
        self.sign = entry('1 or -1')
        self.namespace = entry('Leave blank unless trusted')
        group(p, self.file, b('Browse…', lambda: self.pick(
            lambda path: self.file.set_text(str(path)))), 'Sheet', self.sheet)
        group(p, 'Role (see Allocations)', self.side,
              'Positive amount or debit increases (+1) / decreases (-1)', self.sign)
        self.opening = Gtk.CheckButton(label='Opening outstanding')
        group(p, 'Trusted reference namespace', self.namespace, self.opening)
        self.sep = entry('auto, comma or semicolon', 'auto')
        self.point = entry('Point', '.')
        self.date = entry('Date format', '%Y-%m-%d')
        self.encoding = entry('Encoding', 'utf-8-sig')
        self.header = entry('Header', '1')
        group(p, 'Separator', self.sep, 'Decimal', self.point, 'Date',
              self.date, 'Encoding', self.encoding, 'Header', self.header)
        self.columns = entry('date=posted,amount=value,ref=transaction id')
        group(p, 'Map headers', self.columns, b('Preview', self.preview),
              b('Approve preview & import', self.commit))
        self.preset_id = entry('Prior source ID')
        self.queue = []
        self.queue_info = label('No queued files')
        group(p, b('Queue files…', self.queue_files), self.queue_info, b('Suggest headers', self.detect),
              self.preset_id, b('Reuse mapping', self.preset))
        self.show_import = output(p, True)
        for widget in (self.file,self.sheet,self.side,self.sign,self.namespace,self.columns,
                       self.point,self.date,self.encoding,self.sep,self.header):
            widget.connect('changed',self.invalidate_preview)
        self.opening.connect('toggled',self.invalidate_preview)
        self.show_import(
            'Default headers: date, amount (or debit and credit), currency, ref, note.\nOpening: date = as-of, amount = outstanding, original = known original (optional).')
        p = self.tab('Records')
        self.search = entry('Reference or note')
        self.sort = entry('Sort', 'id')
        self.source_id = entry('Source #')
        group(p, self.search, 'Sort', self.sort, b('Search', lambda: self.browse(0)), b(
            'Previous', lambda: self.browse(max(0, self.offset-100))), b('Next', lambda: self.browse(self.offset+100)))
        group(p, 'Original file', self.source_id, b(
            'Save copy…', lambda: self.pick(self.original, True)))
        self.record_id = entry('Record ID')
        group(p, self.record_id, b('Inspect original row and decisions', self.inspect_record))
        self.records = output(p)
        p = self.tab('Reconcile')
        self.auto = Gtk.CheckButton(label='Allow strict auto-confirm')
        self.text = Gtk.CheckButton(label='Compare normalized notes')
        group(p, self.auto, self.text, b('Publish exact rule', self.publish), b(
            'Preview', lambda: self.match(True)), b('Run', lambda: self.match(False)))
        self.filter_state = entry('Filter component state or reason')
        self.items = []
        self.cursor = 0
        group(p, self.filter_state, b('Filter', lambda: self.components(0)),
              b('Previous', lambda: self.components(max(0, self.cursor - 100))),
              b('Next', lambda: self.components(self.cursor + 100)))
        self.run_info = label('')
        p.append(self.run_info)
        split = Gtk.Paned(orientation=Gtk.Orientation.HORIZONTAL, vexpand=True, position=384)
        p.append(split)
        left = box(True)
        right = box(True)
        split.set_start_child(left)
        split.set_end_child(right)
        left.append(label('Source records · signed residuals'))
        self.sides = output(left)
        right.append(label('Components  /  evidence'))
        self.results = output(right, True)
        self.bank = entry('Bank ID')
        self.ledger = entry('Ledger ID')
        self.amount = entry('Signed minor units')
        self.reason = entry('Reason')
        self.decision = entry('Decision ID')
        group(p, self.bank, self.ledger, self.amount, self.reason, b(
            'Allocate', self.allocate), self.decision, b('Reverse', self.reverse))
        self.key = entry('Record ID')
        self.new_value = entry('Signed decimal')
        group(p, self.key, *[b(action.title(), lambda a=action: self.review(a)) for action in (
            'note', 'resolve', 'reject', 'reopen')], self.new_value, b('Correct amount', self.correct))
        group(p, 'Reason above applies to review and corrections.', b(
            'Finalize snapshot', self.finalize), b('Reopen run', self.reopen))
        p = self.tab('Allocations')
        p.append(label('B bank / L ledger   ·   I invoice / P payment / C credit   ·   S sale / F fee / R refund / D deposit. Each project has one workflow. Use positive magnitudes for non-bank roles.'))
        self.edges = entry('Invoice:payment:minor units, e.g. 1:3:2000,2:3:3000')
        self.group_ids = entry('Sale, fee, refund and deposit IDs')
        group(p,'Edges',self.edges,b('Confirm edges',self.apply_edges))
        group(p,'Payout',self.group_ids,b('Confirm payout',self.settle))
        self.allocation_reason = entry('Reason for confirmation')
        group(p,'Decision evidence',self.allocation_reason)
        self.fx_ids = entry('Invoice:payment:invoice minor units')
        self.fx_rate = entry('Quote per base')
        self.fx_day = entry('YYYY-MM-DD')
        self.fx_evidence = entry('Rate source')
        group(p,'FX',self.fx_ids,self.fx_rate,self.fx_day)
        group(p,self.fx_evidence,b('Preview FX',lambda:self.convert(False)),b('Confirm FX',lambda:self.convert(True)))
        self.fx_details = output(p,True)
        p = self.tab('Rules')
        self.fee_currency = entry('Currency')
        self.fee_minor = entry('Fixed fee minor units')
        group(p,'Payout fee evidence only',self.fee_currency,self.fee_minor)
        self.fuzzy = Gtk.CheckButton(label='Weighted proposals')
        self.weights = entry('Identifier, party note, amount, date','40,30,20,10')
        self.min_score = entry('Minimum','75')
        self.days = entry('Date window','0')
        self.tolerance = entry('Minor units','0')
        group(p,self.fuzzy,'Weights',self.weights,'Minimum',self.min_score)
        group(p,'Days',self.days,'Amount window',self.tolerance,b('Publish rule version',self.publish))
        p.append(label('Bank: strict exact first, then review proposals. Weights are identifier, note as party, amount, date. Score is evidence, not probability. Nonzero windows disable automation. Exact policy controls are under Reconcile. For invoices and payouts group by reference or same date without a reference; always manual.'))
        self.rule_list = output(p, True)
        p = self.tab('Graph')
        self.graph_id = entry('Focus record ID')
        self.zoom = Gtk.SpinButton.new_with_range(80,180,10)
        self.zoom.set_value(100)
        self.as_table = Gtk.CheckButton(label='Table')
        group(p,self.graph_id,'Zoom %',self.zoom,self.as_table,b('Show relationships',self.graph))
        self.diagram = box(True)
        p.append(Gtk.ScrolledWindow(child=self.diagram,hexpand=True,vexpand=True))
        p = self.tab('Replay')
        self.baseline = entry('Run ID')
        self.version = entry('Rule version')
        group(p,'Baseline',self.baseline,'Candidate',self.version,b('Simulate',self.simulate),
              b('Republish version',self.revert))
        self.comparison = output(p,True)
        p = self.tab('History & reports')
        self.currency = entry('All currencies')
        self.snapshot_id = entry('Snapshot ID or blank for live')
        group(p, 'Records', self.currency, self.snapshot_id, b(
            'Export CSV / XLSX / PDF…', lambda: self.pick(self.report, True)))
        self.audit_filter = entry('Action, UTC date or detail')
        self.quarantine = Gtk.CheckButton(label='Import issues')
        self.audit_offset = 0
        group(p,self.audit_filter,self.quarantine,b('Filter',lambda:self.history_page(0)),
              b('Previous',lambda:self.history_page(max(0,self.audit_offset-100))),
              b('Next',lambda:self.history_page(self.audit_offset+100)))
        self.history = output(p,True)
        p = self.tab('Documents')
        self.document_file = entry('PDF, JPEG or PNG')
        self.page_number = entry('Page','1')
        self.rotation = entry('Rotation','0')
        group(p,self.document_file,b('Select…',lambda:self.pick(lambda path:self.document_file.set_text(str(path)))),
              'Page',self.page_number,'Rotate',self.rotation,b('Read page',self.extract_document))
        split=Gtk.Paned(orientation=Gtk.Orientation.HORIZONTAL,vexpand=True,position=390)
        self.image=Gtk.Picture(can_shrink=True)
        details=box(True)
        split.set_start_child(self.image);split.set_end_child(details);p.append(split)
        self.document_text=output(details,True)
        self.document_values=[entry(text) for text in ('E or I','YYYY-MM-DD','Amount','Currency','Reference','Review note / unreadable fields')]
        group(p,*self.document_values[:5]);group(p,self.document_values[-1],b('Approve reviewed fields',self.save_document))
        for field in (self.document_file,self.page_number,self.rotation):field.connect('changed',self.clear_document)
        p=self.tab('Adaptive')
        self.learn_currency=entry('Currency','USD')
        group(p,'Fixed payout fees',self.learn_currency,b('Discover & validate',self.discover),
              *[b(a.title(),lambda action=a:self.adapt(action)) for a in ('approve','reject','disable')])
        self.learning=output(p,True)
        p=self.tab('Templates')
        self.template_kind=entry('Workflow','bank')
        self.report_type=entry('Format','csv')
        group(p,'bank / receivable / payout / expense / purchase',self.template_kind,b('Preview starter',self.load_starter))
        group(p,self.report_type,b('Preview export',self.preview_export),b('Save preview…',lambda:self.pick(self.write_template,True)),
              b('Load…',lambda:self.pick(self.load_template)),b('Activate preview',self.activate_template))
        group(p,'Set role in Import first',b('Apply mapping for role',self.use_template))
        self.template_text=output(p,True)
        p = self.tab('Settings & help')
        self.rename = entry('Name')
        self.begin = entry('Start')
        self.finish = entry('End')
        self.archive = Gtk.CheckButton(label='Archive')
        group(p, self.rename, self.begin, self.finish, self.archive,
              b('Apply to open project', self.settings))
        self.delete_name = entry('Type the exact archived project name')
        group(p, self.delete_name, b('Delete archived project…', self.request_delete))
        group(p, b('Verify update…', lambda: self.pick(
            self.update)), b('Save diagnostics…', lambda: self.pick(self.diagnostics, True)))
        p.append(label('Diagnostics preview: Arithfold bank-1 / schema 2 / OS family only. No paths or records.\nOffline. No encryption or secure deletion. AGPL-3.0-only. Support contact pending.\nBack up before any update. Never install an unverified artifact. Restore creates a new project.'))

    def tab(self, name):
        page = box(True)
        page.set_margin_top(12)
        self.tabs.append_page(page, Gtk.Label(label=name))
        return page

    def button(self, name, fn):
        b = Gtk.Button(label=name)
        b.connect('clicked', lambda _: self.guard(fn))
        return b

    def guard(self, fn):
        try:
            fn()
        except Exception as exc:
            self.status.set_text('Check input: '+str(exc)[:250])

    def closing(self, *args):
        if self.cancel.get_sensitive():
            self.stop.set()
            return True
        if self.project:
            self.project.close()
        return False

    def pick(self, callback, save=False):
        dialog = Gtk.FileDialog()

        def done(d, result):
            try:
                f = (d.save_finish if save else d.open_finish)(result)
            except GLib.Error:
                return
            self.guard(lambda: callback(Path(f.get_path())))
        (dialog.save if save else dialog.open)(self, None, done)

    def request_cancel(self):
        self.stop.set()
        self.status.set_text('Cancelling · waiting for a safe stop…')

    def job(self, fn, after=None):
        if not self.project:
            raise ValueError('Open a project first')
        if self.cancel.get_sensitive():
            raise ValueError('Operation already running')
        self.stop.clear()
        self.tabs.set_sensitive(False)
        self.cancel.set_sensitive(True)
        self.status.set_text('Working…')

        def finish(value, error):
            self.tabs.set_sensitive(True)
            self.cancel.set_sensitive(False)
            self.status.set_text(error or ('Completed before cancellation' if self.stop.is_set() else 'Done'))
            if not error:
                self.guard(lambda: after(value) if after else self.refresh())
            return False

        def worker():
            try:
                db = Project(self.project.path)
                try:
                    result = fn(db)
                finally:
                    db.close()
                GLib.idle_add(finish, result, None)
            except Exception as e:
                GLib.idle_add(finish, None, str(e)[:250])
        Thread(target=worker).start()

    def list_projects(self):
        self.paths = []
        names = []
        for path in sorted(self.home.glob('*.af')):
            if path.is_symlink():
                continue
            self.paths.append(path)
            try:
                project = Project(path)
                name = project.query('select name from project')[0]['name']
                project.close()
                names.append(name+' · '+path.stem[:8])
            except Exception:
                names.append('Unreadable · '+path.name)
        self.projects.set_model(Gtk.StringList.new(names))

    def new_path(self): return self.home/(uuid4().hex+'.af')

    def use(self, db):
        if self.project:
            self.project.close()
        self.project = db
        self.batch = None
        self.inspection = ''
        self.clear_graph()
        self.simulation = None
        self.comparison('Select a frozen run and published rule. Simulation never posts decisions.')
        for field in (self.baseline,self.version,self.graph_id,self.edges,self.group_ids,self.allocation_reason,self.fx_ids,self.fx_rate,self.fx_day,self.fx_evidence):
            field.set_text('')
        self.fx_details('Select invoice and settlement in different currencies. Only half-even-v1 supported.')
        self.record_id.set_text('')
        self.snapshot_id.set_text('')
        self.audit_filter.set_text('')
        self.quarantine.set_active(False)
        self.delete_name.set_text('')
        self.clear_document()
        self.document_file.set_text('')
        self.suggestion=self.template=None
        self.template_text('Preview a starter or import a data-free template.')
        self.learning('Requires approved payouts across multiple finalized periods.')
        self.queue.clear()
        self.queue_info.set_text('No queued files')
        self.show_import('Preview a source to begin')
        self.list_projects()
        self.projects.set_selected(self.paths.index(db.path))
        info = db.query('select * from project')[0]
        self.rename.set_text(info['name'])
        self.begin.set_text(info['start'])
        self.finish.set_text(info['end'])
        self.archive.set_active(bool(info['archived']))
        for field in (self.bank, self.ledger, self.reason, self.key, self.amount, self.new_value, self.decision, self.namespace, self.file, self.source_id):
            field.set_text('')
        self.auto.set_active(False)
        self.text.set_active(False)
        for field in (self.balance_currency, self.balance_start, self.balance_end, self.filter_state):
            field.set_text('')
        self.bank_summary.set_text('Balances unavailable until supplied')
        self.search.set_text('')
        self.sort.set_text('id')
        self.status.set_text('Project opened')
        self.refresh()

    def open(self): self.use(Project(self.paths[self.projects.get_selected()]))
    def restore(self, path): self.use(Project.restore(path, self.new_path()))

    def create(self): self.use(Project.create(self.new_path(), *(w.get_text()
                                                                 for w in (self.name, self.entity, self.account, self.start, self.end))))

    def demo(self):
        db = Project.create(self.new_path(), 'DEMO · synthetic', 'Demo Co',
                            'Checking', '2026-01-01', '2026-01-31')
        for side, rows in [('B', [(100, 'A'), (-25, 'B'), (10, 'C')]), ('L', [(100, 'A'), (-25, 'B'), (-25, 'B')])]:
            data = 'date,amount,ref,currency,note\n' + \
                ''.join(f'2026-01-02,{n},{ref},USD,Sample {side}\n' for n, ref in rows)
            db.commit(parse(side+'.csv', data.encode(), Mapping(side, 1, 'demo')), True)
        db.publish(auto=True)
        self.use(db)

    def preview(self):
        path = Path(self.file.get_text())
        sep = self.sep.get_text()
        if sep == 'tab':
            sep = '\t'
        if sep == 'auto':
            sep = '\t' if path.suffix.lower() == '.tsv' else ','
        cols = dict(x.strip().lower().split('=', 1)
                    for x in self.columns.get_text().split(',') if x.strip())
        m = Mapping(self.side.get_text(), int(self.sign.get_text()), self.namespace.get_text(), cols, self.point.get_text(
        ), self.date.get_text(), self.encoding.get_text(), sep, int(self.header.get_text()), self.sheet.get_text(), self.opening.get_active())
        self.batch = None

        def read(db):
            with path.open('rb') as f:
                return parse(path.name, f.read((32 << 20)+1), m, self.stop.is_set)

        def display(batch):
            self.batch = batch
            self.show_import(f'{batch.name} · {batch.headers}\n{m}\n{len(batch.rows)} valid · {len(batch.issues)} quarantined\n' +
                             '\n'.join(map(str, batch.issues[:100]+batch.rows[:100])))
        self.job(read, display)

    def commit(self):
        if not self.batch:
            raise ValueError('Preview first')
        batch = self.batch
        self.batch = None
        def imported(key):
            self.refresh()
            self.show_import(f'Committed source #{key}. Preview before approving another import.')
            if self.queue:
                self.next_file()
        self.job(lambda db: db.commit(batch, True, self.stop.is_set), imported)

    def original(self, path):
        data = self.project.source(int(self.source_id.get_text()))
        with path.open('xb') as f:
            f.write(data)

    def browse(self, offset):
        rows = self.project.page(self.search.get_text(), offset, order=self.sort.get_text())
        self.offset = offset
        self.records(f'Offset {offset}   ·   ID / source:row / side / date / currency / amount / residual / ref / note\n'+'\n'.join(
            f"{r['id']:6} {r['source']}:{r['rowno']:<8} {r['side']}  {r['day']}  {r['currency']} {r['amount']:>16} {r['residual']:>16}  {r['ref']}  {r['note']}" for r in rows))

    def publish(self):
        weights = None
        if self.fuzzy.get_active():
            names = ('identifier','party','amount','date')
            weights = dict(zip(names,map(int,self.weights.get_text().split(',')),strict=True))
        fee = None
        if self.fee_currency.get_text() or self.fee_minor.get_text():
            fee = dict(currency=self.fee_currency.get_text(),minor=int(self.fee_minor.get_text()))
        self.project.publish(auto=self.auto.get_active(),text=self.text.get_active(),fee=fee,
            weights=weights,minimum=int(self.min_score.get_text()),days=int(self.days.get_text()),
            tolerance=int(self.tolerance.get_text()))
        self.refresh()

    def match(self, preview):
        def display(rows):
            self.items = rows
            self.components(0, preview=True)
        self.job(lambda db: db.match(preview, self.stop.is_set), display if preview else None)

    def render(self, rows):
        sections = []
        for row in rows:
            lines = [f"{row['state'].upper()}  /  {row['reason']}"]
            if 'exposure' in row:
                lines.append(f"Line {row['line']} · ordered {row['ordered']} / received {row['received']} / billed {row['billed']} {row['unit']} · shortfall {row['shortfall']} · exposure {row['exposure']} {row['currency']} · price Δ {row['price_delta']}")
            if 'fee_evidence' in row:
                lines.append(str(row['fee_evidence']))
            if 'allocation' in row:
                lines.append(f"Allocated {row['allocation']} each")
            if not row['pairs']:
                lines.append('Records: '+', '.join(map(str,row['members'])))
            for group in row.get('groups',[])[:64]:
                legs = ', '.join(f'#{k}: {v}' for k,v in zip(group['members'],group['amounts']))
                lines.append(f"{group['kind']} · {legs} · variance {group['variance']}")
            if len(row.get('groups',[])) > 64:
                lines.append('First 64 groups shown; search incomplete if LIMITED')
            for pair in row['pairs']:
                if pair.get('weighted'):
                    lines.append(f"Evidence points: {pair['weighted']}")
                lines.append(f"B #{pair['bank']}  ↔  L #{pair['ledger']}  ·  {pair['days']}d")
                delta = pair['delta'] if pair['delta'] is not None else 'FX blocked'
                lines.append(f"Δ {delta}  ·  {', '.join(pair['evidence'])}")
                if pair['reason'] != row['reason']:
                    lines.append('Pair: '+pair['reason'])
            sections.append('\n'.join(lines))
        return '\n\n'.join(sections) or 'No matching components'

    def allocate(self): self.project.confirm(self.run, int(self.bank.get_text()), int(
        self.ledger.get_text()), int(self.amount.get_text()), self.reason.get_text()); self.refresh()

    def reverse(self): self.project.reverse(
        int(self.decision.get_text()), self.reason.get_text()); self.refresh()

    def report(self, path):
        currency = self.currency.get_text()
        snapshot = self.snapshot_id.get_text().strip()
        closure = int(snapshot) if snapshot else None
        self.job(lambda db: export(db, path, currency, self.stop.is_set, closure))

    def refresh(self):
        db = self.project
        info = db.query('select * from project')[0]
        self.title.set_text('  /  '.join(info[k]
                            for k in ('name', 'entity', 'account', 'start', 'end')))
        totals = summary(db)
        self.browse(0)
        self.sides('\n'.join(f"{r['side']} #{r['id']:<4} {r['day']} {r['currency']} {r['residual']:>9}  {r['ref']}" for r in db.page()))
        rule = db.db.execute('select * from rules order by id desc limit 1').fetchone()
        last = db.db.execute('select id,result from runs order by id desc limit 1').fetchone()
        self.run = last[0] if last else None
        config = json.loads(rule[1]) if rule else {}
        mode = 'strict auto' if config.get('auto') else 'manual only'
        state = 'closed' if db.closed(self.run) else 'review'
        if db.query('select run from stale where run=?', self.run):
            state = 'stale — run again'
        run_label = f'Run {self.run} · {state}' if last else 'Not yet run'
        policy = f'Rule v{rule[0]} · {mode}' if rule else 'Publish a rule to begin'
        self.run_info.set_text(f'{run_label}    /    {policy}    /    Signed minor units')
        fee = config.get('fee') or {}
        self.fee_currency.set_text(fee.get('currency',''))
        self.fee_minor.set_text(str(fee.get('minor','')))
        self.days.set_text(str(config.get('days',0)))
        self.tolerance.set_text(str(config.get('tolerance',0)))
        self.fuzzy.set_active(bool(config.get('weights')))
        self.min_score.set_text(str(config.get('minimum',75)))
        weights=config.get('weights')
        self.weights.set_text(','.join(str(weights[k]) for k in ('identifier','party','amount','date')) if weights else '40,30,20,10')
        self.rule_list('\n'.join(f"v{row['id']} · {row['config']}" for row in db.query('select * from rules order by id desc')))
        self.auto.set_active(config.get('auto', False))
        self.text.set_active(config.get('text', False))
        self.items = json.loads(last[1]) if last else []
        self.clear_graph()
        self.components(0)
        from collections import Counter
        counts = Counter(r['state'] for r in self.items)
        overview = [f"{run_label} · {len(self.items)} components · {counts['auto']} automatic · "
                    f"{counts['review']} review · {counts['unmatched']} unmatched · {counts['LIMITED']} limited",
                    'Live records · signed minor units · B bank / L ledger']
        for key, values in sorted(totals.items()):
            overview.append(f"{key}  ·  {values['open']} open of {values['count']}  ·  "
                            f"Total {values['original']}  ·  Allocated {values['allocated']}  ·  "
                            f"Residual {values['residual']}")
        issues = db.db.execute('select count(*) from issues').fetchone()[0]
        overview.append(f'Quarantined: {issues} · see History → Import issues')
        self.totals.set_text('\n'.join(overview))
        self.history_page(0)

    def history_page(self, offset):
        term = self.audit_filter.get_text().strip().lower()
        if self.quarantine.get_active():
            rows = self.project.query("""select source,rowno,reason from issues
                where instr(lower(reason),?) order by source,rowno limit 100 offset ?""",term,offset)
            lines = [f"Source {r['source']}  /  row {r['rowno']}  ·  {r['reason']}" for r in rows]
        else:
            rows = self.project.query("""select * from audit where instr(lower(action),?)
                or instr(stamp,?) or instr(lower(details),?) order by id desc limit 100 offset ?""",
                term,term,term,offset)
            lines = [f"{r['stamp']} UTC  ·  #{r['id']}  ·  {r['action']}\n{r['details']}" for r in rows]
        self.audit_offset = offset
        self.events = rows
        self.history(f'Offset {offset} · {len(rows)} entries shown\n\n'+'\n\n'.join(lines))

    def settings(self):
        self.project.settings(self.rename.get_text(), self.begin.get_text(),
                              self.finish.get_text(), self.archive.get_active())
        self.list_projects()
        self.refresh()

    def correct(self):
        self.project.correct(int(self.key.get_text()),
                             self.new_value.get_text(), self.reason.get_text())
        self.refresh()

    def review(self, action):
        self.project.review(self.run, int(self.key.get_text()), action, self.reason.get_text())
        self.refresh()

    def finalize(self):
        key = self.run
        self.job(lambda db: db.finalize(key))

    def reopen(self):
        self.project.reopen(self.run, self.reason.get_text())
        self.refresh()

    def update(self, path):
        from .signing import verify, RELEASE_PUBLIC
        with path.open() as f:
            manifest = f.read(16385)

        def check(artifact):
            result = verify(manifest, RELEASE_PUBLIC, artifact)
            self.status.set_text('Verified '+result['version']+' · back up before manual update')
        self.status.set_text('Choose the update artifact')
        self.pick(check)

    def diagnostics(self, path):
        import platform
        with path.open('x') as f:
            json.dump(dict(engine='bank-1', schema=2, os=platform.system()), f)

    def components(self, cursor, preview=False):
        term = self.filter_state.get_text().casefold().strip()
        self.filtered = [r for r in self.items if term in (r['state']+' '+r['reason']).casefold()]
        self.cursor = cursor if cursor < len(self.filtered) else 0
        header = 'PREVIEW ONLY' if preview else 'Snapshot'
        self.results(f'{header} · offset {self.cursor} of {len(self.filtered)}\n'+
                     self.render(self.filtered[self.cursor:self.cursor+100]))

    def save_balances(self):
        self.project.balances(self.balance_currency.get_text(), self.balance_start.get_text(),
                              self.balance_end.get_text())
        self.show_balances()

    def show_balances(self):
        values = self.project.balance_report(self.balance_currency.get_text())
        self.bank_summary.set_text('   '.join(f'{key}: {v if v is not None else "unavailable"}'
                                             for key,v in values.items()))

    def invalidate_preview(self, widget):
        if self.batch:
            self.batch = None
            self.show_import('Mapping changed. Preview again to continue.')

    def queue_files(self):
        def selected(dialog, result):
            try:
                files = dialog.open_multiple_finish(result)
            except GLib.Error:
                return
            self.queue = [file.get_path() for file in files if file.get_path()]
            if self.queue:
                self.next_file()
        Gtk.FileDialog().open_multiple(self, None, selected)

    def next_file(self):
        self.file.set_text(self.queue.pop(0))
        self.queue_info.set_text(f'{len(self.queue)} remaining')
        self.namespace.set_text('')
        self.side.set_text('')
        self.sign.set_text('')

    def apply_mapping(self, config):
        self.namespace.set_text('')
        self.header.set_text(str(config['header']))
        self.sep.set_text('tab' if config['delimiter']=='\t' else config['delimiter'])
        self.encoding.set_text(config['encoding'])
        self.columns.set_text(','.join(f'{k}={v}' for k,v in config['columns'].items()))
        self.show_import('Check suggested fields, date format, sign, decimal and reference trust before approving.')

    def detect(self):
        from .ingest import detect
        path = Path(self.file.get_text())
        sheet = self.sheet.get_text()
        def infer(db):
            with path.open('rb') as f:
                return detect(path.name, f.read((32<<20)+1), sheet)
        self.job(infer, self.apply_mapping)

    def preset(self):
        source = int(self.preset_id.get_text())
        row = self.project.db.execute('select config from sources where id=?',(source,)).fetchone()
        if not row:
            raise ValueError('Unknown mapping source')
        config = json.loads(row[0])
        self.side.set_text(config['side'])
        self.sign.set_text(str(config['sign']))
        self.date.set_text(config['dates'])
        self.point.set_text(config['point'])
        self.opening.set_active(config['opening'])
        self.apply_mapping(config)

    def inspect_record(self):
        key = int(self.record_id.get_text())
        def display(info):
            self.inspection = json.dumps(info, ensure_ascii=False, indent=2)
            self.records('Record details · Search to return to results\n'+self.inspection)
        self.job(lambda db: db.inspect_record(key, self.stop.is_set), display)

    def request_delete(self):
        db = self.project
        name = self.delete_name.get_text()
        if not db or not db.query('select name from project where archived=1 and name=?', name):
            raise ValueError('Archive first, then type the exact name')
        prompt = Gtk.AlertDialog(message='Permanently delete '+name+'?',
            detail='This removes this project, including its sources and history. Back up first.',
            buttons=['Cancel','Delete'], cancel_button=0, default_button=0, modal=True)
        def remove():
            if db is not self.project or self.cancel.get_sensitive():
                raise ValueError('Open project changed or busy')
            db.delete_archived(name)
            self.project = None
            Workspace(self.get_application(), self.home).present()
            self.destroy()
        def respond(dialog, result):
            if dialog.choose_finish(result) == 1:
                self.guard(remove)
        prompt.choose(self, None, respond)

    def backup(self, path):
        def progress(status, remaining, total):
            if self.stop.is_set():
                raise InterruptedError('Backup cancelled')
        self.job(lambda db: db.backup(path, progress))

    def clear_graph(self):
        self.nodes = []
        while self.diagram.get_first_child():
            self.diagram.remove(self.diagram.get_first_child())

    def drill(self, key):
        self.record_id.set_text(str(key))
        self.tabs.set_current_page(2)
        self.inspect_record()

    def graph(self):
        self.clear_graph()
        focus = int(self.graph_id.get_text())
        db = self.project
        decisions = db.query("""select distinct d.id,d.action from allocations a
            join decisions d on d.id=a.decision where a.record=? and d.undo is null
            and not exists(select 1 from decisions x where x.undo=d.id) order by d.id""",focus)
        hubs = []
        for d in decisions:
            rows = db.query('select record,value from allocations where decision=? order by record',d['id'])
            hubs.append((f"Confirmed · {d['action']} #{d['id']}",{r['record']:r['value'] for r in rows}))
        if not hubs:
            item = next((g for g in self.items if focus in g['members']),None)
            if not item or item['state']=='auto':
                hubs.append(('Outstanding',{focus:None}))
            else:
                hubs.append((item['state']+' · '+item['reason'],dict.fromkeys(item['members'])))
        for title, values in hubs:
            self.diagram.append(label(title))
            if len(values)>65:
                self.diagram.append(label('Limited component · focus only. See Records for all rows.'))
                values={focus:values[focus]}
            grid=Gtk.Grid(column_spacing=12,row_spacing=6)
            self.diagram.append(grid)
            for i,(key,value) in enumerate(values.items()):
                r=db.query('select * from ledger where id=?',key)[0]
                self.nodes.append(dict(r,value=value))
                side=r['side']
                left=side in ('B','I','S')
                direction='→' if left else '←'
                edge='unassigned' if value is None else str(value)
                text=f"{side} #{key} · {r['currency']} {r['amount']} · open {r['residual']}"
                if self.as_table.get_active():
                    grid.attach(self.button(f'{text} | {direction} {edge}',lambda k=key:self.drill(k)),0,i,1,1)
                else:
                    node=self.button(text,lambda k=key:self.drill(k))
                    node.set_size_request(int(self.zoom.get_value()*2.5),int(self.zoom.get_value()*0.48))
                    grid.attach(node,0,i,1,1)
                    grid.attach(label(f'{edge}  {direction}'),1,i,1,1)
            if not self.as_table.get_active():
                grid.attach(Gtk.Frame(child=label(title)),2,0,1,len(values))
        self.diagram.append(label('Select a record to inspect source and decisions. Arrows show role direction; values are signed minor units.'))

    def simulate(self):
        run,version = int(self.baseline.get_text()),int(self.version.get_text())
        def display(report):
            self.simulation=report
            self.comparison('Coverage, not precision. Before later manual approvals.\n'+json.dumps(report,indent=2,ensure_ascii=False))
        self.job(lambda db: db.replay(run,version,self.stop.is_set),display)

    def revert(self):
        version = self.project.revert(int(self.version.get_text()))
        self.refresh()
        self.status.set_text(f'Published v{version}. Rerun separately.')

    def demo_workflow(self,workflow):
        project = Project.create(self.new_path(),'DEMO · '+workflow,'Demo Co','Clearing','2026-01-01','2026-01-31')
        inputs = {'receivable':{'I':[20,30],'P':[50]},'expense':{'E':[25],'K':[25]},
                  'purchase':{'PO':[1000],'GR':[900],'AP':[1000]},
                  'payout':{'S':[1000],'F':[25],'R':[50],'D':[925]}}[workflow]
        for role,amounts in inputs.items():
            data='date,amount,currency,ref,note\n'+''.join(f'2026-01-02,{value},USD,Demo,{role} {i}\n' for i,value in enumerate(amounts))
            if workflow=='purchase':
                value=amounts[0]
                data=f'date,amount,currency,ref,note,line,quantity,price,unit\n2026-01-02,{value},USD,Demo,{role},01,{value//10},10,ea'
            project.commit(parse(role+'.csv',data.encode(),Mapping(role,1)),True)
        project.publish()
        self.use(project)

    def apply_edges(self):
        edges=[tuple(map(int,x.split(':'))) for x in self.edges.get_text().split(',')]
        self.project.allocate_edges(self.run,edges,self.allocation_reason.get_text() or self.reason.get_text())
        self.refresh()

    def settle(self):
        ids=list(map(int,self.group_ids.get_text().split(',')))
        self.project.settle(self.run,ids,self.allocation_reason.get_text() or self.reason.get_text())
        self.refresh()

    def convert(self,confirm):
        invoice,payment,amount=map(int,self.fx_ids.get_text().split(':'))
        base,quote=[self.project.query('select currency from records where id=?',i)[0]['currency'] for i in (invoice,payment)]
        fx=dict(base=base,quote=quote,rate=self.fx_rate.get_text(),day=self.fx_day.get_text(),
                evidence=self.fx_evidence.get_text(),policy='half-even-v1')
        proposal=self.project.fx(self.run,invoice,payment,amount,fx,
                                 self.allocation_reason.get_text() if confirm else None)
        self.fx_details(('Decision #' if confirm else 'Proposal · ')+json.dumps(proposal,indent=2))
        if confirm:
            self.refresh()

    def clear_document(self,*args):
        self.document_page=None
        self.document_data=None
        self.image.set_paintable(None)
        self.document_text('Review one selected page. Check every field against the image.')
        for value in self.document_values:value.set_text('')

    def extract_document(self):
        from .documents import extract
        from gi.repository import Gdk
        self.clear_document()
        path=Path(self.document_file.get_text())
        number=int(self.page_number.get_text())
        angle=int(self.rotation.get_text())
        def read(db):
            with path.open('rb') as stream:data=stream.read((32<<20)+1)
            return data,extract(data,number,rotation=angle,cancel=self.stop.is_set)
        def display(result):
            self.document_data,self.document_page=result
            self.image.set_paintable(Gdk.Texture.new_from_bytes(GLib.Bytes.new(self.document_page['preview'])))
            self.document_text(self.document_page['method']+' · review required\n'+self.document_page['text'])
        self.job(read,display)

    def save_document(self):
        from .documents import reviewed
        if not self.document_page:raise ValueError('Read a source page first')
        batch=reviewed(self.document_file.get_text(),self.document_data,self.document_page,
                       *(e.get_text() for e in self.document_values))
        self.job(lambda db:db.commit(batch,True,self.stop.is_set))

    def discover(self):
        currency=self.learn_currency.get_text()
        def display(data):
            self.suggestion=data[0]
            self.learning(json.dumps(dict(suggestion=data[0],monitor=data[1]),indent=2))
        self.job(lambda db:(db.suggest(currency),db.monitor()),display)

    def adapt(self,action):
        self.project.adapt(self.suggestion,action)
        self.refresh();self.discover()

    def preview_template(self,document):
        from .templates import preview
        self.template=None
        self.template_text('Checking template…')
        self.template=preview(document)
        self.template_text('Review header literals and transforms before sharing. Account, party, fee and trust settings are excluded.\n'+json.dumps(self.template,indent=2))

    def load_starter(self):
        from .templates import starter
        self.preview_template(starter(self.template_kind.get_text()))

    def preview_export(self):
        from .templates import portable
        self.preview_template(portable(self.project,self.template_kind.get_text(),self.report_type.get_text()))

    def load_template(self,path):
        with path.open(encoding='utf-8') as stream:self.preview_template(stream.read(65537))

    def write_template(self,path):
        if not self.template:raise ValueError('Preview first')
        with path.open('x',encoding='utf-8') as out:json.dump(self.template,out,indent=2)

    def activate_template(self):
        from .templates import activate
        if not self.template:raise ValueError('Preview first')
        version=activate(self.project,self.template)
        self.report_type.set_text(self.template['report'])
        self.refresh();self.status.set_text(f'Published rule v{version} · apply mapping per role')

    def use_template(self):
        from .templates import mapping
        from dataclasses import asdict
        m=mapping(self.project,self.side.get_text())
        self.apply_mapping(asdict(m))
        self.sign.set_text(str(m.sign));self.point.set_text(m.point)
        self.date.set_text(m.dates);self.opening.set_active(m.opening)
        self.tabs.set_current_page(1)








