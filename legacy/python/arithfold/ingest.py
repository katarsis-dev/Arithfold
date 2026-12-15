import csv
import io
import zipfile
import re

CONTROL = re.compile(r'[\x00-\x08\x0b\x0c\x0e-\x1f]')
import time
from dataclasses import dataclass, field
from datetime import datetime, date, timedelta
from pathlib import Path
from .domain import movement, minor, WORKFLOW


@dataclass(frozen=True)
class Mapping:
    side: str
    sign: int
    namespace: str = ''
    columns: dict[str, str] = field(default_factory=dict)
    point: str = '.'
    dates: str = '%Y-%m-%d'
    encoding: str = 'utf-8-sig'
    delimiter: str = ','
    header: int = 1
    sheet: str = ''
    opening: bool = False


@dataclass
class Batch:
    name: str
    data: bytes
    mapping: Mapping
    rows: list
    issues: list
    headers: list
    attributes: dict = field(default_factory=dict)


def workbook(data: bytes, sheet: str):
    from defusedxml.ElementTree import fromstring, iterparse
    from openpyxl.utils.cell import column_index_from_string
    from openpyxl.styles.numbers import is_date_format, BUILTIN_FORMATS
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        files = z.infolist()
        if len(files) > 512 or sum(f.file_size for f in files) > 96 << 20:
            raise ValueError('Workbook expansion limit')
        if len({f.filename.casefold() for f in files}) != len(files):
            raise ValueError('Unsafe duplicate workbook entries')
        for f in files:
            if f.filename.startswith('/') or '\\' in f.filename or ':' in f.filename:
                raise ValueError('Unsafe workbook path')
            if not f.filename.startswith('xl/worksheets/') and f.file_size > 12 << 20:
                raise ValueError('Workbook metadata too large')
            if f.flag_bits & 1 or '..' in f.filename.split('/') or f.filename.lower().endswith('.bin') or 'externalLinks' in f.filename:
                raise ValueError('Unsafe or linked workbook')
            if f.filename.endswith('.rels') and any(e.get('TargetMode') == 'External' for e in fromstring(z.read(f))):
                raise ValueError('External link')

        def xml(name): return fromstring(z.read('xl/'+name+'.xml'))
        book = xml('workbook')
        rels = {x.get('Id'): x.get('Target')
                for x in fromstring(z.read('xl/_rels/workbook.xml.rels'))}
        sheets = {e.get('name'): rels[e.get(
            '{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id')] for e in book.findall('.//{*}sheet')}
        if sheet not in sheets:
            raise ValueError('Select sheet: '+', '.join(sheets))
        target = sheets[sheet]
        target = target.lstrip('/') if target.startswith('/') else 'xl/'+target
        if not target.startswith('xl/worksheets/'):
            raise ValueError('Unsupported sheet')
        strings = []
        styles = []
        def text(e): return ''.join(t.text or '' for t in e.findall('.//{*}t'))
        if 'xl/sharedStrings.xml' in z.namelist():
            strings = [text(x) for x in xml('sharedStrings')]
        if 'xl/styles.xml' in z.namelist():
            style = xml('styles')
            formats = BUILTIN_FORMATS | {int(x.get('numFmtId')): x.get(
                'formatCode') for x in style.findall('.//{*}numFmt')}
            styles = [is_date_format(formats.get(int(x.get('numFmtId', '0')), ''))
                      for x in style.findall('{*}cellXfs/{*}xf')]
        mac = any(x.get('date1904') in ('1', 'true') for x in book.findall('{*}workbookPr'))
        with z.open(target) as source:
            for _, row in iterparse(source):
                if not row.tag.endswith('}row'):
                    continue
                values = []
                for cell in row.findall('{*}c'):
                    if cell.find('{*}f') is not None:
                        raise ValueError('Formula found; export values only')
                    col = column_index_from_string(cell.get('r').rstrip('0123456789'))
                    if col > 128 or col <= len(values):
                        raise ValueError('Invalid column or width limit')
                    val = cell.findtext('{*}v', '')
                    typ = cell.get('t', 'n')
                    if typ == 's':
                        val = strings[int(val)]
                    elif typ == 'inlineStr':
                        val = text(cell)
                    elif typ == 'n' and val and styles and styles[int(cell.get('s', '0'))]:
                        days = int(val)
                        if not mac and days <= 60:
                            raise ValueError('Ambiguous Excel epoch')
                        val = ((date(1904, 1, 1) if mac else date(1899, 12, 30)) +
                               timedelta(days=days)).isoformat()
                    elif typ not in ('n', 'str', 'd'):
                        raise ValueError('Unsupported workbook cell')
                    values.extend(['']*(col-len(values)-1))
                    values.append(val)
                yield int(row.get('r')), values
                row.clear()


def normalize(raw: dict, m: Mapping) -> tuple:
    def get(key): return raw.get(m.columns.get(key, key), '').strip()
    parsed = datetime.strptime(get('date'), m.dates).date()
    if parsed.strftime(m.dates) != get('date'):
        raise ValueError('Date must match the chosen format exactly')
    day = parsed.isoformat()
    cur = get('currency').upper()
    amount = movement(get('amount'), get('debit'), get('credit'), cur, m.point, m.sign)
    if WORKFLOW[m.side] != 'bank' and amount <= 0:
        raise ValueError('Obligations and settlements need positive role magnitudes')
    ref = get('ref')
    original = None
    if m.opening:
        if not ref:
            raise ValueError('Opening requires original identifier')
        if get('original'):
            original = m.sign*minor(get('original'), cur, m.point)
            if amount*original <= 0 or abs(amount) > abs(original):
                raise ValueError('Invalid opening residual')
    return day, amount, cur, ref, get('note'), original


def parse(name: str, data: bytes, m: Mapping, cancel=lambda: False) -> Batch:
    if not data or len(data) > 32 << 20:
        raise ValueError('Expected 1 byte to 32 MiB')
    if m.side not in WORKFLOW or m.sign not in (1, -1) or m.header < 1:
        raise ValueError('Confirm side, sign and header')
    if m.encoding not in ('utf-8-sig', 'cp1252') or m.dates not in ('%Y-%m-%d', '%d/%m/%Y', '%m/%d/%Y'):
        raise ValueError('Select supported locale')
    fields = ('date','amount','debit','credit','currency','ref','note','original','line','quantity','price','unit','batch','party','transaction','posting')
    mapped = [m.columns.get(k,k) for k in fields]
    if set(m.columns).difference(fields) or len(set(mapped)) != len(fields):
        raise ValueError('Require distinct mapped columns and known field names')
    if m.namespace and m.columns.get('ref','ref') in ('memo','description','narrative'):
        raise ValueError('Do not trust descriptive fields as identifiers')
    start = time.monotonic()
    rows = source_rows(name, data, m)
    result = Batch(Path(name).name, data, m, [], [], [])
    count = 0
    previous = 0
    chars = 0
    for i, cells in rows:
        if i <= previous:
            raise ValueError('Invalid or duplicate source row number')
        previous = i
        chars += sum(map(len,cells))
        if chars > 96 << 20:
            raise ValueError('Expanded cell text limit exceeded')
        if cancel():
            raise InterruptedError('Import cancelled')
        count += len(cells)
        if i > 200001 or len(cells) > 128 or count > 2500000 or time.monotonic()-start > 120:
            raise ValueError('Import budget exceeded')
        if i < m.header:
            continue
        if i == m.header:
            result.headers = [s.strip().lower() for s in cells]
            if '' in result.headers or len(set(result.headers)) != len(cells):
                raise ValueError('Require unique named headers')
            continue
        try:
            if len(cells) > len(result.headers) or any(len(c) > 32767 or CONTROL.search(c) for c in cells):
                raise ValueError('Invalid cell or row width')
            raw = dict(zip(result.headers, cells))
            record = normalize(raw,m)
            if WORKFLOW[m.side]=='purchase':
                from .purchase import line_fields
                result.attributes[i]=line_fields(raw,m,record)
            attributes={}
            for field in ('batch','party','transaction','posting'):
                value=raw.get(m.columns.get(field,field),'').strip()
                if value:
                    if field in ('transaction','posting'):
                        value=datetime.strptime(value,m.dates).date().isoformat()
                    attributes[field]=value
            if attributes:result.attributes.setdefault(i,{}).update(attributes)
            result.rows.append((i,*record))
        except ValueError as e:
            result.issues.append((i, str(e)))
    if not result.headers:
        raise ValueError('Missing header')
    return result

ALIASES = {
    'date': ('date','posted','posting date','transaction date','tanggal'),
    'amount': ('amount','value','nominal','jumlah'),
    'currency': ('currency','ccy','mata uang'),
    'ref': ('ref','reference','transaction id','reference id'),
    'debit': ('debit','debet'), 'credit': ('credit','kredit'),
    'note': ('note','description','memo','keterangan'),
}


def detect(name: str, data: bytes, sheet: str='') -> dict:
    from itertools import islice
    if len(data)>32<<20:
        raise ValueError('Import exceeds 32 MiB')
    encoding='utf-8-sig'
    if name.lower().endswith('.xlsx'):
        samples=[(',',islice(workbook(data,sheet),25))]
    else:
        try:
            text=data.decode(encoding)
        except UnicodeDecodeError:
            encoding='cp1252'
            text=data.decode(encoding)
        samples=[(sep,enumerate(islice(csv.reader(io.StringIO(text[:65536]),delimiter=sep),25),1))
                 for sep in (',',';','\t','|')]
    best=0
    suggestion={}
    for sep, rows in samples:
        for index,row in rows:
            headers=[x.strip().lower() for x in row]
            cols={}
            for field,names in ALIASES.items():
                hits=[x for x in headers if x in names]
                if len(hits)==1:
                    cols[field]=hits[0]
            if len(cols)>best:
                best=len(cols)
                suggestion=dict(header=index,columns=cols,delimiter=sep,encoding=encoding)
    if best<2:
        raise ValueError('No reliable header suggestion; map manually')
    return suggestion


def source_rows(name:str, data:bytes, m:Mapping):
    ext = Path(name).suffix.lower()
    if ext == '.xlsx':
        if m.point != '.':
            raise ValueError('Use decimal point for numeric Excel cells')
        rows = workbook(data, m.sheet)
    elif ext in ('.csv', '.tsv'):
        rows = enumerate(csv.reader(io.StringIO(data.decode(m.encoding),
                         newline=''), delimiter=m.delimiter, strict=True), 1)
    else:
        raise ValueError('Choose CSV, TSV or XLSX')
    return rows


def source_row(name:str, data:bytes, m:Mapping, number:int, cancel) -> dict:
    headers = []
    for index, cells in source_rows(name,data,m):
        if cancel():
            raise InterruptedError('Inspection cancelled')
        if index == m.header:
            headers = cells
        if index == number:
            return dict(zip(headers,cells))
    raise ValueError('Source row missing')


