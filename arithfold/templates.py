"""Portable settings: bounded JSON, no project literals or trust grants."""
import json
from dataclasses import asdict
from .domain import WORKFLOW
from .ingest import Mapping, ALIASES
from .project import Project,encode

HEADERS = ALIASES | {k:(k,) for k in ('line','unit','quantity','price','original','party','batch','transaction','posting')}


def clean_mapping(m):
    result=asdict(m)
    for key in ('sheet','namespace','side'):
        del result[key]
    return result


def starter(workflow):
    roles={r:clean_mapping(Mapping(r,1)) for r,w in WORKFLOW.items() if w==workflow}
    if not roles:raise ValueError('Unsupported workflow')
    rule=Project.policy()
    del rule['engine']
    return encode(dict(version=1,workflow=workflow,mappings=roles,rule=rule,report='csv'))


def portable(project,workflow,report='csv'):
    data=json.loads(starter(workflow))
    data['report']=report
    current=project.db.execute('select config from rules order by id desc limit 1').fetchone()
    if current:
        rule=json.loads(current[0]);rule.pop('engine')
        rule.update(auto=False,fee=None)
        data['rule']=rule
    for row in project.db.execute('select config from sources order by id'):
        m=Mapping(**json.loads(row[0]))
        if WORKFLOW[m.side]!=workflow:raise ValueError('Wrong project workflow')
        data['mappings'][m.side]=clean_mapping(m)
    return encode(preview(encode(data)))


def preview(document):
    if len(document)>65536:raise ValueError('Oversized template')
    try:
        cfg=json.loads(document)
        base=json.loads(starter(cfg['workflow']))
        if set(cfg)!=set(base) or type(cfg['version'])!=int or cfg['version']!=1 or cfg['report'] not in ('csv','xlsx','pdf'):
            raise ValueError('Unsupported version or report format')
        rule=cfg['rule']
        if set(rule)!=set(base['rule']) or rule['auto'] is not False or rule['fee'] is not None:
            raise ValueError('Templates cannot grant trust or learned fee rules')
        Project.policy(**rule)
        if type(rule['minimum'])!=int or not 1<=rule['minimum']<=100:raise ValueError('Invalid threshold')
        if set(cfg['mappings'])!=set(base['mappings']):raise ValueError('Unexpected role')
        for role,fields in cfg['mappings'].items():
            if set(fields)!=set(base['mappings'][role]):raise ValueError('Unknown transform')
            m=Mapping(role,**fields)
            if (type(m.sign)!=int or m.sign not in (-1,1) or type(m.header)!=int or not 1<=m.header<=200001
                or type(m.opening)!=bool or m.delimiter not in (',',';','|','\t') or m.point not in ('.',',')
                or m.encoding not in ('utf-8-sig','cp1252') or m.dates not in ('%Y-%m-%d','%d/%m/%Y','%m/%d/%Y')):
                raise ValueError('Unsupported mapping')
            if not isinstance(m.columns,dict) or any(v not in HEADERS[k] for k,v in m.columns.items()):
                raise ValueError('Private or unsupported header literal: remap to standard headers first')
        return cfg
    except (KeyError,TypeError,RecursionError) as exc:
        raise ValueError('Malformed or unsafe template') from exc


def activate(project,cfg):
    cfg=preview(encode(cfg))
    with project.db:
        project.db.execute('begin immediate')
        project.writable()
        role=project.db.execute('select side from records limit 1').fetchone()
        if role and WORKFLOW[role[0]]!=cfg['workflow']:raise ValueError('Wrong project workflow')
        version=project.db.execute('insert into rules(config) values(?)',(encode(Project.policy(**cfg['rule'])),)).lastrowid
        project.invalidate()
        project.audit('activate template',dict(version=version,config=cfg))
        return version


def current(project):
    row=project.db.execute("select details from audit where action='activate template' order by id desc limit 1").fetchone()
    if not row:raise ValueError('Activate a template first')
    return json.loads(row[0])['config']


def mapping(project,role):
    cfg=current(project)
    if role not in cfg['mappings']:raise ValueError('Select a template role')
    return Mapping(role,**cfg['mappings'][role])
