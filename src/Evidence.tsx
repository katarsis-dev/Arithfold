import { Breakdown, type Score, type Weights } from "./Weighted";
import { useState } from "react";
import { GroupProposal, type Proposal } from "./GroupProposal";
import { RuleProof, type RuleEvidence } from "./Sequence";
import { Flow, type Trace } from "./Flow";
import { ConversionProof, type Conversion } from "./Combinations";
import { invoke } from "@tauri-apps/api/core";
type Member = {
  id: number;
  side: string;
  residual: string;
  original: string;
  currency: string;
  day: string;
  ref: string;
  namespace: string;
  party?: string | null;
  manual: boolean;
};
type Group = {
  component: number;
  members: number;
  memberOffset: number;
  pairCount: number;
  proposal?: Proposal;
  ids: number[];
  state: string;
  reason: string;
  inputs: Member[];
  pairs: {
    rules?: number[];
    evidence?: RuleEvidence[];
    matchedBy?: string;
    score?: Score | null;
    bank: number;
    ledger: number;
    days: number;
    delta: string | null;
    proposed?: string | null;
    reason: string;
  }[];
};
type Decision = {
  conversion?: Conversion | null;
  id: number;
  run: number;
  rule: number;
  undo: number | null;
  reason: string;
  action: string;
  legs: { record: number; side: string; currency: string; value: string }[];
};
type Issue = { id: number; name: string; line: number; reason: string };
type Page = { more: boolean } & (
  | {
      kind: "groups";
      run: number;
      rule: number;
      stale: boolean;
      config: Record<string, unknown> & {sequence?:number[];steps?:string[]; conditions?:{currency:string; minimum_minor:string}; weighted?: Weights; fee?: { currency: string; minor: string } };
      items: Group[];
    }
  | { kind: "decisions"; items: Decision[] }
  | { kind: "issues"; items: Issue[] }
);
type Source = {
  name: string;
  line: number;
  headers: string[];
  values: string[];
  hash: string;
};
type Props = {
  ar: boolean | null;
  id: string;
  run: number | null;
  task: (fn: () => Promise<void>) => Promise<void>;
  money: (n: string, c: string) => string;
};
export function Evidence({ ar, id, run, task, money }: Props) {
  const [kind, select] = useState<Page["kind"]>(run ? "groups" : "issues");
  const [data, set] = useState<Page>();
  const [source, show] = useState<Source>();
  const [trace, focus] = useState<Trace>();
  const openTrace = (record: number, state = "", offset = 0) =>
    task(async () => {
      const result = await invoke<Trace>("execute", {
        request: {
          op: "graph",
          id,
          run: Number(number),
          record,
          state,
          offset,
        },
      });
      focus({ ...result, filter: state });
      show(undefined);
      requestAnimationFrame(() => document.getElementById("flow")?.focus());
    });
  const [offset, move] = useState(0);
  const [number, choose] = useState(run?.toString() ?? "");
  const [state, filter] = useState("");
  function reset() {
    focus(undefined);
    set(undefined);
    move(0);
    show(undefined);
  }
  const load = (start: number) =>
    task(async () => {
      const page = await invoke<Page>("execute", {
        request: { id, op: kind, offset: start, run: Number(number), state },
      });
      focus(undefined);
      set(page);
      move(start);
      show(undefined);
    });
  const members = (g: Group, delta: number) =>
    task(async () => {
      if (data?.kind !== "groups") return;
      const page = await invoke<Page>("execute", {
        request: {
          id,
          op: "groups",
          run: data.run,
          component: g.component,
          memberOffset: g.memberOffset + delta,
        },
      });
      if (page.kind !== "groups" || !page.items[0])
        throw Error("Missing group");
      set({
        ...data,
        items: data.items.map((x) =>
          x.component === g.component ? page.items[0] : x,
        ),
      });
      focus(undefined);
      show(undefined);
    });
  const inspect = (key: number) =>
    task(async () => {
      show(
        await invoke<Source>("execute", {
          request: {
            id,
            op: kind === "issues" ? "issue" : "record",
            record: key,
            issue: key,
          },
        }),
      );
      requestAnimationFrame(() =>
        document.getElementById("source-evidence")?.focus(),
      );
    });
  return (
    <>
      <div className="panel">
        <div className="panel-head">
          <div>
            <h2>Evidence scope</h2>
            <p>
              Frozen run groups, decisions and quarantined rows. Evidence is
              read-only.
            </p>
          </div>
        </div>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void load(0);
          }}
        >
        <label>
          View
          <select
            value={kind}
            onChange={(e) => {
              select(e.target.value as Page["kind"]);
              reset();
            }}
          >
            <option value="groups">Run groups</option>
            <option value="decisions">Decisions and reversals</option>
            <option value="issues">Quarantined rows</option>
          </select>
        </label>
        {kind !== "issues" && (
          <label>
            Run ID
            <input
              type="number"
              min="1"
              required={kind === "groups"}
              placeholder="All runs"
              value={number}
              onChange={(e) => {
                choose(e.target.value);
                reset();
              }}
            />
          </label>
        )}
        {kind === "groups" && (
          <label>
            State
            <select
              value={state}
              onChange={(e) => {
                filter(e.target.value);
                reset();
              }}
            >
              <option value="">All</option>
              {["Automatic", "Review", "Unmatched", "Limited"].map((s) => (
                <option key={s}>{s}</option>
              ))}
            </select>
          </label>
        )}
          <button className="primary">Show evidence</button>
        </form>
      </div>
      {source && (
        <div className="inspector" tabIndex={-1} id="source-evidence">
          <h2>
            Original · {source.name} · row {source.line}
          </h2>
          <small>SHA-256 · {source.hash}</small>
          <dl>
            {source.values.map((value, i) => (
              <div key={i}>
                <dt>{source.headers[i] ?? `Column ${i + 1}`}</dt>
                <dd>{value}</dd>
              </div>
            ))}
          </dl>
          <button onClick={() => show(undefined)}>Close source</button>
        </div>
      )}
      {trace && (
        <Flow
          trace={trace}
          inspect={inspect}
          load={openTrace}
          close={() => focus(undefined)}
          money={money}
        />
      )}
      {data?.kind === "groups" && (
        <>
          <p>
            Run {data.run} · rule v{data.rule} ·{" "}
            {data.stale ? "Historical / stale" : "Current"} · input values
            before allocation
          </p>
          <p className="hint">
            <b>Reading a group.</b> A group is the set of records the rule
            linked together. Automatic groups were allocated. Review groups need
            a person. Trace shows every link and amount behind the group.
          </p>
          {data.items.map((g) => (
            <details key={g.component}>
              <summary>
                {g.state} · {g.reason} · {g.members} records
              </summary>
              <p>
                {data.config.sequence ? `Review sequence v${data.config.sequence.join(" → v")}` : <>Auto: {data.config.auto ? "enabled" : "disabled"} · days{" "}
                {String(data.config.days)} · tolerance{" "}
                {String(data.config.tolerance)} minor units · {data.config.conditions && `Scope ${data.config.conditions.currency} ≥ ${data.config.conditions.minimum_minor} minor · `}{data.config.steps && `Priority ${data.config.steps.join(" → ")} · `}Keys:{" "}
                {[
                  data.config.reference !== false && "reference",
                  data.config.movement !== false && "amount/date",
                  data.config.text === true && (data.config.noteTransform === "unicode-alnum-v1" ? "Unicode note" : "normalized note"),
                  data.config.fee && `fee ${data.config.fee.currency} ${data.config.fee.minor} minor`,
                  data.config.weighted && `weighted ${data.config.weighted.currency} · weights ${data.config.weighted.identifier} reference / ${data.config.weighted.party} counterparty / ${data.config.weighted.amount} amount / ${data.config.weighted.date} date`,
                ]
                  .filter(Boolean)
                  .join(", ")}</>}
              </p>
              {g.members > 24 && (
                <div className="row">
                  <button
                    disabled={!g.memberOffset}
                    onClick={() => members(g, -24)}
                  >
                    Previous records
                  </button>
                  Records {g.memberOffset + 1}–
                  {g.memberOffset + g.inputs.length} of {g.members}
                  <button
                    disabled={g.memberOffset + 24 >= g.members}
                    onClick={() => members(g, 24)}
                  >
                    Next records
                  </button>
                </div>
              )}
              <GroupProposal proposal={g.proposal} money={money} />
              {g.inputs.map((r) => (
                <div key={r.id} className="evidence-row">
                  <div className="evidence-actions">
                    <button onClick={() => openTrace(r.id)}>
                      Trace {r.id}
                    </button>{" "}
                    <button onClick={() => inspect(r.id)}>
                      View source {r.id}
                    </button>
                  </div>
                  <span>
                    {r.side} · {r.day} · {r.namespace || "Untrusted"} /{" "}
                    {r.ref || "No ID"} · {r.party != null && `Counterparty: ${r.party || "blank"} · `}{r.currency}{" "}
                    {money(r.residual, r.currency)} remaining of{" "}
                    {money(r.original, r.currency)}{" "}
                    {r.manual ? " · manual review required" : ""}
                  </span>
                </div>
              ))}
              {g.pairCount > g.pairs.length && (
                <p>
                  First {g.pairs.length} of {g.pairCount} original pairs. Trace
                  a record to inspect all its links.
                </p>
              )}
              <div className="pair-list">
                {g.pairs.map((p) => (
                  <p key={`${p.bank}-${p.ledger}`} className="pair-row">
                    {ar ? "Invoice" : "Bank"} {p.bank} →{" "}
                    {ar ? "Settlement" : "Ledger"} {p.ledger} · {p.reason} ·{" "}
                    {p.score && <Breakdown score={p.score} />}
                    {p.rules && `Rules v${p.rules.join(" → v")} · `}{p.matchedBy && `First key: ${p.matchedBy} · `}{p.days} days · difference{" "}
                    {p.delta === null ? "unavailable" : `${p.delta} minor units`}
                    {p.proposed != null &&
                      ` · ${g.state === "Automatic" ? "Allocated" : "Candidate only"}: ${p.proposed} minor units`}
                    {p.evidence && <RuleProof items={p.evidence} />}
                  </p>
                ))}
              </div>
            </details>
          ))}
        </>
      )}
      {data?.kind === "decisions" &&
        data.items.map((d) => (
          <details key={d.id}>
            <summary>
              Decision {d.id} · {d.action} {d.undo ? `of #${d.undo}` : ""} · run{" "}
              {d.run} · rule v{d.rule}
            </summary>
            <p>{d.reason}</p>
            {d.conversion && <ConversionProof proof={d.conversion} money={money} />}
            {d.legs.map((l) => (
              <div key={l.record} className="evidence-row">
                <div className="evidence-actions">
                  <button onClick={() => inspect(l.record)}>
                    View source {l.record}
                  </button>
                </div>
                <span>
                  {l.side} · {l.currency} {money(l.value, l.currency)}
                </span>
              </div>
            ))}
          </details>
        ))}
      {data?.kind === "issues" &&
        data.items.map((item) => (
          <div key={item.id} className="evidence-row">
            <div className="evidence-actions">
              <button onClick={() => inspect(item.id)}>
                View source {item.name} · row {item.line}
              </button>
            </div>
            <span>{item.reason}</span>
          </div>
        ))}
      {data && (
        <div className="row pager">
          <button disabled={!offset} onClick={() => load(offset - 100)}>
            Previous
          </button>
          <span>
            {data.items.length
              ? `${offset + 1}–${offset + data.items.length}`
              : "No matching entries"}
          </span>
          <button disabled={!data.more} onClick={() => load(offset + 100)}>
            Next
          </button>
        </div>
      )}
    </>
  );
}
