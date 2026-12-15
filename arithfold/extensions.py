"""Bank API v1: statically registered application code only."""
from collections.abc import Callable, Iterable, Mapping as ReadOnly
from dataclasses import replace
from types import MappingProxyType
from .ingest import Batch, Mapping, parse

Adapter = Callable[[tuple[str, ...]], dict[str, str]]
Strategy = Callable[[tuple[ReadOnly, ...]], Iterable[tuple[int, int, str]]]


def adapt(adapter: Adapter, name: str, data: bytes, mapping: Mapping) -> Batch:
    sample = parse(name, data, mapping)
    columns = adapter(tuple(sample.headers))
    if not set(columns.values()).issubset(sample.headers):
        raise ValueError('Adapter requires missing headers')
    return parse(name, data, replace(mapping, columns=columns, namespace=''))


def propose(strategy: Strategy, records: list[dict]) -> list[dict]:
    index = {row['id']: MappingProxyType(row.copy()) for row in records}
    proposals = []
    for bank, ledger, reason in strategy(tuple(index.values())):
        if len(proposals) >= 100000:
            raise ValueError('LIMITED: discard incomplete strategy output')
        left, right = index[bank], index[ledger]
        if (left['side'] != 'B' or right['side'] != 'L' or
                left['currency'] != right['currency'] or not reason.strip()):
            raise ValueError('Invalid proposal')
        proposals.append(dict(bank=bank, ledger=ledger, state='review', reason=reason,
                              delta=left['residual']-right['residual']))
    return proposals
