from pathlib import Path
import sqlite3
import json
import hashlib
import os
from datetime import date
from dataclasses import asdict
from .ingest import Batch

UPGRADE = """
create table corrections(id integer primary key,record integer,prior integer,value integer,reason);
create table reviews(id integer primary key,run integer,record integer,action,reason);
create index review_record on reviews(record);
create table closures(id integer primary key,run integer,action,snapshot);
create table stale(run integer primary key);
pragma user_version=2;
"""
SCHEMA = """
pragma user_version=1;
create table project(name,entity,account,start,end,archived default 0);
create table sources(id integer primary key,name,hash unique,config,data blob);
create table issues(source,rowno,reason);
create table records(id integer primary key,source,rowno,side,namespace,opening,day,amount integer,currency,ref,note,original);
create index by_ref on records(side,ref);
create table audit(id integer primary key,stamp default current_timestamp,action,details);
create table rules(id integer primary key,config);
create table runs(id integer primary key,rule,inputs,result);
create table decisions(id integer primary key,run,action,reason,undo integer unique references decisions(id));
create table allocations(decision references decisions(id),record references records(id),value integer,primary key(decision,record));
create index by_record on allocations(record);
create view ledger as select r.*,amount-coalesce((select sum(value) from allocations where record=+r.id),0) residual from records r;
"""


def digest(data: bytes) -> str: return hashlib.sha256(data).hexdigest()


def encode(obj) -> str: return json.dumps(obj, sort_keys=True,
                                          separators=(',', ':'), allow_nan=False)


class Project:
    def __init__(self, path: Path, creating=False):
        self.path = Path(path).resolve()
        self.identity = self.path.stat()
        self.db = sqlite3.connect(self.path.as_uri()+'?mode=rw',
                                  uri=True, isolation_level='IMMEDIATE')
        self.db.row_factory = sqlite3.Row
        self.db.execute('pragma foreign_keys=on')
        self.db.execute('pragma trusted_schema=off')
        if not creating and self.db.execute('pragma user_version').fetchone()[0] != 2:
            self.close()
            raise ValueError('Unsupported schema; keep original backup')

    @classmethod
    def create(cls, path: Path, name: str, entity: str, account: str, start: str, end: str):
        if not all(s.strip() for s in (name, entity, account)) or date.fromisoformat(start) > date.fromisoformat(end):
            raise ValueError('Check project scope')
        os.close(os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600))
        obj = cls(path, True)
        with obj.db:
            obj.db.executescript(SCHEMA+UPGRADE)
            obj.db.execute('insert into project(name,entity,account,start,end) values(?,?,?,?,?)',
                           (name, entity, account, start, end))
            obj.audit('create', [name, entity, account, start, end])
        return obj

    def close(self): self.db.close()
    def query(self, sql, *args): return [dict(r) for r in self.db.execute(sql, args)]

    def audit(self, action, details): self.db.execute(
        'insert into audit(action,details) values(?,?)', (action, encode(details)))

    def page(self, search='', offset=0, side='', order='id'):
        if order not in ('id', 'amount', 'day', 'ref', 'currency', 'residual'):
            raise ValueError('Invalid sort')
        return self.query(f"select * from ledger where (?='' or side=?) and (instr(ref,?) or instr(note,?)) order by {order},id limit 100 offset ?", side, side, search, search, offset)

    def errors(self): return self.query('select * from issues')

    def source(self, key):
        row = self.db.execute('select data,hash from sources where id=?', (key,)).fetchone()
        if not row or digest(row[0]) != row[1]:
            raise ValueError('Source missing or corrupt')
        return row[0]

    def commit(self, b: Batch, approved=False, cancel=lambda: False):
        if not approved or not b.rows:
            raise ValueError('Approve mapping with valid rows first')
        m = b.mapping
        with self.db:
            self.db.execute('begin immediate')
            self.writable()
            from .domain import WORKFLOW
            role = self.db.execute('select side from records limit 1').fetchone()
            if role and WORKFLOW[role[0]] != WORKFLOW[m.side]:
                raise ValueError('Use a separate project per workflow')
            h = digest(b.data)
            if self.db.execute('select 1 from sources where hash=?', (h,)).fetchone():
                raise ValueError('File already imported')
            key = self.db.execute('insert into sources(name,hash,config,data) values(?,?,?,?)',
                                  (b.name, h, encode(asdict(m)), b.data)).lastrowid
            self.db.executemany('insert into issues values(?,?,?)', ((key, *err)
                                for err in b.issues))
            for line, day, amount, cur, ref, note, original in b.rows:
                if cancel():
                    raise InterruptedError('Rolled back')
                if ref and self.db.execute('select 1 from records where side=? and ref=? and (opening or ?)', (m.side, ref, m.opening)).fetchone():
                    raise ValueError('Opening overlap: '+ref)
                record = self.db.execute('insert into records values(NULL,?,?,?,?,?,?,?,?,?,?,?)', (key,
                                line, m.side, m.namespace, m.opening, day, amount, cur, ref, note, original))
                if line in b.attributes:
                    self.db.execute('create table if not exists attributes(record integer primary key references records(id),fields text)')
                    self.db.execute('insert into attributes values(?,?)',(record.lastrowid,encode(b.attributes[line])))
            self.invalidate()
            self.audit('approved import' , [key, h, len(b.rows), len(b.issues)])
            return key

    def verify(self):
        if self.db.execute('pragma integrity_check').fetchone()[0] != 'ok':
            raise ValueError('Database integrity failure')
        for row in self.db.execute('select id from sources'):
            self.source(row[0])

    def backup(self, path: Path, progress=None):
        from tempfile import mkstemp
        self.verify()
        if path.exists():
            raise FileExistsError('Choose a new backup filename')
        fd, name = mkstemp(prefix='.arithfold-', suffix='.partial', dir=path.parent)
        os.close(fd)
        try:
            dest = sqlite3.connect(name)
            try:
                self.db.backup(dest, pages=128, progress=progress)
            finally:
                dest.close()
            check = Project(Path(name))
            try:
                check.verify()
            finally:
                check.close()
            # Publish only complete verified files, never clobber an existing backup.
            os.link(name, path)
        finally:
            Path(name).unlink(missing_ok=True)

    @classmethod
    def restore(cls, backup: Path, path: Path):
        src = cls(backup)
        try:
            src.backup(path)
        finally:
            src.close()
        return cls(path)

    @staticmethod
    def policy( auto=False, days=0, tolerance=0, text=False, weights=None, minimum=75, fee=None, steps=None, conditions=None):
        if any(type(n) != int or n < 0 for n in (days, tolerance)) or type(auto) != bool or type(text) != bool:
            raise ValueError('Invalid policy')
        from .domain import PRECISION
        allowed=('reference','money','text','weighted','fee')
        if steps is None:steps=list(allowed)
        if conditions is None:conditions={}
        if (not isinstance(steps,list) or not steps or any(k not in allowed for k in steps)
            or len(set(steps))!=len(steps) or (auto and 'reference' not in steps)):
            raise ValueError('Choose unique evidence steps; auto requires reference')
        if (not isinstance(conditions,dict) or set(conditions)-{'currency','minimum_minor'}
            or ('currency' in conditions and conditions['currency'] not in PRECISION)
            or type(conditions.get('minimum_minor',0))!=int or conditions.get('minimum_minor',0)<0):
            raise ValueError('Invalid rule conditions')
        if fee is not None and (not isinstance(fee,dict) or set(fee)!={'currency','minor'} or
                fee['currency'] not in PRECISION or type(fee['minor'])!=int or not 0<fee['minor']<2**63):
            raise ValueError('Supply fee currency and positive minor units')
        if weights is not None:
            if (not isinstance(weights,dict) or set(weights)!={'identifier','party','amount','date'} or
                    any(type(n)!=int or n<0 for n in weights.values()) or sum(weights.values())!=100 or
                    type(minimum)!=int or not 1<=minimum<=100):
                raise ValueError('Use four nonnegative integer weights totaling 100 and minimum 1–100')
        rule = dict(engine='bank-1', auto=auto, days=days, tolerance=tolerance, text=text,
                    weights=weights,minimum=minimum,fee=fee,steps=steps,conditions=conditions)
        return rule

    def publish(self,auto=False,days=0,tolerance=0,text=False,weights=None,minimum=75,fee=None,steps=None,conditions=None):
        rule=self.policy(auto,days,tolerance,text,weights,minimum,fee,steps,conditions)
        with self.db:
            self.writable()
            version = self.db.execute('insert into rules(config) values(?)',
                                      (encode(rule),)).lastrowid
            self.invalidate()
            self.audit('publish', [version, rule])
            return version

    def match(self, preview=False, cancel=lambda: False):
        from .engine import reconcile
        with self.db:
            self.db.execute('begin immediate')
            for source in self.db.execute('select id from sources'):
                if cancel():
                    raise InterruptedError('Cancelled')
                self.source(source[0])
            rule = self.db.execute('select * from rules order by id desc limit 1').fetchone()
            if not rule:
                raise ValueError('Publish workflow first')
            scope = self.query('select * from project')[0]
            if scope['archived']:
                raise ValueError('Archived')
            rows = self.query('select * from ledger where day<=? order by id', scope['end'])
            if not rows:
                raise ValueError('No in-scope records')
            if self.db.execute("select 1 from sqlite_master where type='table' and name='attributes'").fetchone():
                fields=dict(self.db.execute('select record,fields from attributes'))
                for row in rows:
                    if row['id'] in fields:
                        row['fields']=json.loads(fields[row['id']])
            flagged = {r[0] for r in self.db.execute(
                "select record from allocations union select record from corrections union select record from reviews where action='reject'")}
            for r in rows:
                r['manual'] = r['id'] in flagged or r['day'] < scope['start']
            result = reconcile(rows, json.loads(rule['config']), bool(self.errors()), cancel)
            if preview:
                return result
            snapshot = dict(scope=scope, records=rows, blocked=bool(self.errors()), sources=self.query(
                'select id,hash,config from sources order by id'))
            key = self.db.execute('insert into runs(rule,inputs,result) values(?,?,?)',
                                  (rule['id'], encode(snapshot), encode(result))).lastrowid
            for item in result:
                if cancel():
                    raise InterruptedError('Cancelled')
                if item['state'] == 'auto':
                    self._allocate(key, 'auto', 'strict exact', {
                                   i: item['allocation'] for i in item['members']})
            self.audit('run', [key, rule['id']])
            return result

    def _allocate(self, run, action, reason, amounts, undo=None):
        key = self.db.execute(
            'insert into decisions(run,action,reason,undo) values(?,?,?,?)', (run, action, reason, undo)).lastrowid
        self.db.executemany('insert into allocations values(?,?,?)', ((key, i, v)
                            for i, v in amounts.items()))
        self.audit(action, [run, key, reason, amounts, undo])
        return key

    def confirm(self, run: int, bank: int, ledger: int, amount: int, reason: str):
        return self.allocate_edges(run, [(bank,ledger,amount)],reason)[0]

    def allocate_edges(self, run: int, edges: list[tuple[int,int,int]], reason: str):
        if not reason.strip() or not edges:
            raise ValueError('Enter reason and signed minor units')
        with self.db:
            self.db.execute('begin immediate')
            self.editable(run)
            scoped = {row['id'] for row in json.loads(self.db.execute(
                'select inputs from runs where id=?',(run,)).fetchone()[0])['records']}
            decisions = []
            for left,right,amount in edges:
                if type(amount)!=int or not amount or not {left,right} <= scoped:
                    raise ValueError('Invalid amount or record outside run')
                rows = self.query('select * from ledger where id in (?,?)',left,right)
                roles = {x['side'] for x in rows}
                if roles not in ({'B','L'},{'I','P'},{'I','C'},{'E','K'}) or rows[0]['currency']!=rows[1]['currency']:
                    raise ValueError('Incompatible sides or currency')
                if any(x['residual']*amount<=0 or abs(amount)>abs(x['residual']) for x in rows):
                    raise ValueError('Direction or capacity conflict')
                decisions.append(self._allocate(run,'confirm',reason,{left:amount,right:amount}))
            if len(decisions)>1:
                self.audit('manual group',dict(run=run,decisions=decisions,reason=reason))
            return decisions

    def reverse(self, key: int, reason: str):
        if not reason.strip():
            raise ValueError('Reason required')
        with self.db:
            self.db.execute('begin immediate')
            self.writable()
            row = self.db.execute(
                'select run from decisions where id=? and undo is null and not exists(select 1 from decisions where undo=?)', (key, key)).fetchone()
            if not row:
                raise ValueError('Not an active confirmation')
            if self.closed(row[0]):
                raise ValueError('Reopen closed run first')
            self.db.execute('insert or ignore into stale select id from runs where id>?', (row[0],))
            return self._allocate(row[0], 'reverse', reason, {i: -v for i, v in self.db.execute('select record,value from allocations where decision=?', (key,))}, key)

    def invalidate(self):
        self.db.execute('insert or ignore into stale select id from runs order by id desc limit 1')

    def closed(self, run):
        row = self.db.execute(
            'select action from closures where run=? order by id desc limit 1', (run,)).fetchone()
        return bool(row and row[0] == 'finalize')

    def editable(self, run):
        self.writable()
        if self.closed(run) or not self.db.execute('select 1 from runs where id=? and id=(select max(id) from runs) and id not in (select run from stale)', (run,)).fetchone():
            raise ValueError('Run closed, missing or stale; reopen or rerun')

    def member(self, run, key):
        if not self.db.execute("select 1 from runs,json_each(inputs,'$.records') e where runs.id=? and json_extract(e.value,'$.id')=? limit 1", (run, key)).fetchone():
            raise ValueError('Record outside run')

    def correct(self, key: int, amount: str, reason: str):
        from .domain import minor
        if not reason.strip():
            raise ValueError('Reason required')
        with self.db:
            self.db.execute('begin immediate')
            self.writable()
            row = self.db.execute(
                'select amount,currency,side from records where id=? and not opening and not exists(select 1 from allocations where record=?)', (key, key)).fetchone()
            if not row:
                raise ValueError('Select an unallocated movement without decision history')
            value = minor(amount, row[1])
            if row[2] not in ('B','L') and value<=0:
                raise ValueError('Non-bank roles require positive magnitudes')
            if row[2] in ('PO','GR','AP'):
                raise ValueError('A line total cannot be changed independently of quantity and unit price')
            self.db.execute('insert into corrections values(NULL,?,?,?,?)',
                            (key, row[0], value, reason))
            self.db.execute('update records set amount=? where id=?', (value, key))
            self.invalidate()
            self.audit('correct normalized amount', [key, row[0], value, reason])

    def review(self, run: int, key: int, action: str, reason: str):
        if action not in ('note', 'reject', 'resolve', 'reopen') or not reason.strip():
            raise ValueError('Review action and reason required')
        with self.db:
            self.db.execute('begin immediate')
            self.editable(run)
            self.member(run, key)
            self.db.execute('insert into reviews values(NULL,?,?,?,?)', (run, key, action, reason))
            self.audit(action, [run, key, reason])

    def finalize(self, run: int):
        with self.db:
            self.db.execute('begin immediate')
            self.editable(run)
            snapshot = {table: self.query('select * from '+table)
                        for table in ('ledger', 'allocations', 'reviews', 'issues')}
            closure = self.db.execute("insert into closures values(NULL,?,'finalize',?)",
                                      (run, encode(snapshot))).lastrowid
            self.audit('finalize', dict(run=run,snapshot=closure))
            return closure

    def reopen(self, run: int, reason: str):
        with self.db:
            self.db.execute('begin immediate')
            self.writable()
            if not self.closed(run) or not reason.strip():
                raise ValueError('Select closed run and give reason')
            self.db.execute("insert into closures values(NULL,?,'reopen',NULL)", (run,))
            self.audit('reopen', [run, reason])

    @classmethod
    def migrate(cls, path: Path):
        old = cls(path, creating=True)
        try:
            if old.db.execute('pragma user_version').fetchone()[0] != 1:
                raise ValueError('Expected schema 1')
            old.verify()
            backup = path.with_suffix(path.suffix+'.v1.bak')
            os.close(os.open(backup, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600))
            copy = sqlite3.connect(backup)
            try:
                old.db.backup(copy)
            finally:
                copy.close()
            check = cls(backup, creating=True)
            try:
                check.verify()
            finally:
                check.close()
            with old.db:
                old.db.executescript('begin immediate;'+UPGRADE)
                old.verify()
                old.audit('migration', [1, 2])
        finally:
            old.close()
        return cls(path)

    def settings(self, name: str, start: str, end: str, archived: bool):
        if not name.strip() or date.fromisoformat(start) > date.fromisoformat(end):
            raise ValueError('Invalid project period')
        values = [name, date.fromisoformat(start).isoformat(
        ), date.fromisoformat(end).isoformat(), archived]
        with self.db:
            self.db.execute('update project set name=?,start=?,end=?,archived=?', values)
            self.invalidate()
            self.audit('settings', values)

    def writable(self):
        if self.db.execute('select archived from project').fetchone()[0]:
            raise ValueError('Unarchive before editing')

    def balances(self, currency: str, opening: str, closing: str):
        from .domain import minor
        with self.db:
            self.db.execute('begin immediate')
            self.writable()
            start,end = self.db.execute('select start,end from project').fetchone()
            self.audit('bank balances',dict(currency=currency,start=start,end=end,
                opening=minor(opening,currency),closing=minor(closing,currency)))

    def balance_report(self, currency: str) -> dict:
        from .domain import balance
        start,end = self.db.execute('select start,end from project').fetchone()
        movements = [r[0] for r in self.db.execute(
            "select amount from records where side='B' and not opening and currency=? and day between ? and ?", (currency,start,end))]
        opening=closing=None
        for row in self.db.execute("select details from audit where action='bank balances' order by id desc"):
            item=json.loads(row[0])
            if (item['currency'],item['start'],item['end']) == (currency,start,end):
                opening,closing=item['opening'],item['closing']
                break
        return dict(opening=opening,closing=closing,net=sum(movements),difference=balance(opening,movements,closing))

    def delete_archived(self, typed_name: str):
        with self.db:
            self.db.execute('begin exclusive')
            row = self.db.execute('select name,archived from project').fetchone()
            if not row or not row['archived'] or typed_name != row['name']:
                raise ValueError('Archive first and type the exact project name')
        self.close()
        if self.path.is_symlink() or not os.path.samestat(self.identity,self.path.stat()):
            raise ValueError('Project file changed; deletion refused')
        self.path.unlink()

    def inspect_record(self, key: int, cancel=lambda:False) -> dict:
        from .ingest import Mapping, source_row
        rows = self.query('select * from ledger where id=?', key)
        if not rows:
            raise ValueError('Choose a record ID')
        current = rows[0]
        info = self.query('select name,hash,config from sources where id=?', current['source'])[0]
        data = self.source(current['source'])
        if self.db.execute("select 1 from sqlite_master where name='attributes'").fetchone():
            attr=self.db.execute('select fields from attributes where record=?',(key,)).fetchone()
            if attr:
                current['fields']=json.loads(attr[0])
        if 'fingerprint' in current.get('fields',{}):
            raw=current['fields']
        else:
            raw=source_row(info['name'],data,Mapping(**json.loads(info['config'])),current['rowno'],cancel)
        decisions = self.query("""select d.id,d.run,d.action,d.reason,d.undo,a.value,
                     b.record counterpart,r.rule,rules.config policy
                     from allocations a join decisions d on a.decision=d.id
                     join allocations b on b.decision=d.id and b.record<>a.record
                     join runs r on r.id=d.run join rules on rules.id=r.rule
                     where a.record=? order by d.id""",key)
        return dict(raw=raw, normalized=current, source=info, decisions=decisions,
                    corrections=self.query('select * from corrections where record=? order by id',key),
                    reviews=self.query('select * from reviews where record=? order by id',key))

    def rule_config(self, version: int) -> dict:
        row = self.db.execute('select config from rules where id=?',(version,)).fetchone()
        if not row:
            raise ValueError('Unknown published rule version')
        return json.loads(row[0])

    def revert(self, version: int) -> int:
        config = self.rule_config(version)
        if config.pop('engine') != 'bank-1':
            raise ValueError('Incompatible rule version')
        return self.publish(**config)

    def replay(self, run: int, version: int, cancel=lambda:False) -> dict:
        from .engine import reconcile
        from .simulation import compare
        row = self.db.execute('select inputs,result,rule from runs where id=?',(run,)).fetchone()
        if not row:
            raise ValueError('Unknown baseline')
        inputs = json.loads(row[0])
        if 'blocked' not in inputs:
            raise ValueError('Legacy run lacks extraction flags; cannot safely simulate')
        records = inputs['records']
        candidate = reconcile(records,self.rule_config(version),inputs['blocked'],cancel)
        return dict(run=run, original_rule=row[2], candidate_rule=version,
                    **compare(records,json.loads(row[1]),candidate,cancel))

    def settle(self, run:int, members:list[int], reason:str) -> int:
        from .grouped import payout
        if len(set(members))!=len(members) or not reason.strip():
            raise ValueError('Supply distinct members and a reason')
        with self.db:
            self.db.execute('begin immediate')
            self.editable(run)
            for key in members:
                self.member(run,key)
            rows=[self.query('select * from ledger where id=?',key)[0] for key in members]
            group=payout(rows)
            if group['variance']:
                raise ValueError('Unexplained variance: '+str(group['variance']))
            return self._allocate(run,'payout',reason,dict(zip(members,group['amounts'])))

    def fx(self,run:int,invoice:int,payment:int,amount:int,fx:dict,reason:str|None=None):
        from .domain import conversion
        with self.db:
            self.db.execute('begin immediate')
            self.editable(run)
            for key in (invoice,payment):
                self.member(run,key)
            left,right=[self.query('select * from ledger where id=?',i)[0] for i in (invoice,payment)]
            if left['side']!='I' or right['side']!='P' or type(amount)!=int or not 0<amount<=left['residual']:
                raise ValueError('Expected outstanding invoice and payment')
            proposal=conversion(amount,left['currency'],right['currency'],fx)
            converted=proposal['amounts'][1]
            if not 0<converted<=right['residual']:
                raise ValueError('Converted leg exceeds available payment or rounds to zero')
            proposal['members']=[invoice,payment]
            if reason is None:
                return proposal
            if not reason.strip():
                raise ValueError('Confirmation requires a reason')
            decision=self._allocate(run,'FX',reason,{invoice:amount,payment:converted})
            self.audit('FX evidence',dict(decision=decision,proposal=proposal))
            return decision

    def suggest(self,currency):
        from .adaptive import suggest
        return suggest(self,currency)

    def monitor(self):
        from .adaptive import monitor
        return monitor(self)

    def adapt(self,suggestion,action):
        if action not in ('approve','reject','disable'):
            raise ValueError('Unknown suggestion action')
        with self.db:
            self.db.execute('begin immediate')
            self.writable()
            prior=self.db.execute('select id,config from rules order by id desc limit 1').fetchone()
            if not prior:raise ValueError('Publish an initial workflow')
            if action!='disable' and (not suggestion or suggestion!=self.suggest(suggestion['currency'])):
                raise ValueError('Refresh stale evidence')
            if action=='approve' and not suggestion['validated']:
                raise ValueError('Insufficient consistent training or holdout evidence')
            version=prior[0]
            if action!='reject':
                rule=json.loads(prior[1])
                rule['fee']=suggestion['fee'] if action=='approve' else None
                version=self.db.execute('insert into rules(config) values(?)',(encode(rule),)).lastrowid
                self.invalidate()
            self.audit('adaptive '+action,dict(previous=prior[0],version=version,evidence=suggestion))
            return version








