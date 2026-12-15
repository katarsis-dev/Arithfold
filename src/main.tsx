/// <reference types="vite/client" />
import { role, Roles } from "./Roles";
import symbol from "./assets/symbol-dark.svg";
import React, { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { Channel, invoke } from "@tauri-apps/api/core";
import "./style.css";
import { Statements, type Statement } from "./Statements";
import { Guide } from "./Guide";
import { About, type Status } from "./About";
import { Evidence } from "./Evidence";
import { Replay } from "./Replay";
import { GroupProposal, type Proposal } from "./GroupProposal";
import { Sequence, RuleProof, type RuleEvidence } from "./Sequence";
import { RuleOrder, orderDraft, type Scope } from "./RuleOrder";
import { RuleKeys, Breakdown, weightedDraft, type Weights, type Score } from "./Weighted";
import { Payout } from "./Payout";
import { Combinations, FxAllocation } from "./Combinations";
import { Queue } from "./Queue";
import { Reports, type Snapshot } from "./Reports";
import { ImportPanel } from "./ImportPanel";

type Project = {
  unavailable?: boolean;
  id: string;
  name: string;
  account: string;
  start: string;
  end: string;
};
type Line = {
  review: string | null;
  id: number;
  side: string;
  day: string;
  currency: string;
  ref: string;
  note: string;
  amount: string;
  residual: string;
  source: number;
  line: number;
  opening: boolean;
  historical: string | null;
  asOf: string | null;
};
type View = Project & {
  receivable: boolean | null;
  payout: boolean;
  savedRuns: { id: number; rule: number }[];
  balances: Statement[];
  openingTotals: View["totals"];
  totals: {
    side: string;
    currency: string;
    original: string;
    allocated: string;
    residual: string;
    count: number;
    open: number;
  }[];
  archived: boolean;
  count: number;
  open: number;
  issues: number;
  more: boolean;
  auto: boolean;
  policy: {
    sequence?: number[];
    weighted?: Weights;
    steps?: string[];
    conditions?: Scope;
    noteTransform?: string;
    fee?: { currency: string; minor: string };
    auto: boolean;
    text: boolean;
    reference?: boolean;
    movement?: boolean;
    days: number;
    tolerance: string | number;
  };
  versions: { id: number; config: View["policy"] }[];
  rows: Line[];
  run: number | null;
  closed: boolean;
  snapshots: Snapshot[];
  audit: { id: number; time: string; action: string; details: string }[];
};
type Plan = {
  draft?: boolean;
  conflicts: number;
  automatic: number;
  review: number;
  limited: number;
  unmatched: number;
  version: number;
  groups: {
    ids: number[];
    state: string;
    reason: string;
    members: number;
    pairCount: number;
    proposal?: Proposal;
    pairs: {
      rules?: number[];
      evidence?: RuleEvidence[];
      matchedBy?: string;
      score?: Score | null;
      bank: number;
      ledger: number;
      delta: string | null;
      proposed: string | null;
      days: number;
      reason: string;
    }[];
  }[];
};

type Input = Record<string, unknown>;

const form = (e: React.FormEvent<HTMLFormElement>) => {
  e.preventDefault();
  return Object.fromEntries(new FormData(e.currentTarget)) as Record<
    string,
    string
  >;
};
function money(value: string, code: string) {
  const places = code === "JPY" ? 0 : code === "KWD" ? 3 : 2;
  const raw = BigInt(value);
  const digits = (raw < 0n ? -raw : raw).toString().padStart(places + 1, "0");
  return (
    (raw < 0n ? "−" : "") +
    BigInt(digits.slice(0, digits.length - places)).toLocaleString("en-US") +
    (places ? "." + digits.slice(-places) : "")
  );
}
const proofTone = (items: Statement[]) =>
  items.some((s) => s.difference === null)
    ? "warn"
    : items.every((s) => s.difference === "0")
      ? "ok"
      : "diff";
const proofText = (items: Statement[]) =>
  items.some((s) => s.difference === null)
    ? "Statement incomplete. Enter the missing opening or closing balance for each currency."
    : items.every((s) => s.difference === "0")
      ? "Statement agrees. Opening balance plus net movements matches the closing balance."
      : "A difference remains. Recheck the statement balances against the imported bank movements.";
const ICONS: Record<string, React.ReactNode> = {
  overview: (
    <>
      <rect x="3" y="3" width="7" height="7" rx="1.5" />
      <rect x="14" y="3" width="7" height="7" rx="1.5" />
      <rect x="3" y="14" width="7" height="7" rx="1.5" />
      <rect x="14" y="14" width="7" height="7" rx="1.5" />
    </>
  ),
  records: (
    <>
      <path d="M6 3h8l5 5v13H6z" />
      <path d="M14 3v5h5" />
      <path d="M9 12h7M9 16h7" />
    </>
  ),
  transactions: (
    <>
      <path d="M8 6h12M8 12h12M8 18h12" />
      <path d="M4 6h.01M4 12h.01M4 18h.01" />
    </>
  ),
  balances: (
    <>
      <path d="M12 4v16M5 8h14M7 8l-3 6h6zM17 8l-3 6h6z" />
      <path d="M8 20h8" />
    </>
  ),
  reconciliation: (
    <>
      <path d="M10 13a4 4 0 0 0 5.7.4l2-2a4 4 0 0 0-5.7-5.7L11 7" />
      <path d="M14 11a4 4 0 0 0-5.7-.4l-2 2A4 4 0 0 0 12 18.3l1-1" />
    </>
  ),
  matching: (
    <>
      <path d="M4 7h5l5 10h6" />
      <path d="M4 17h5l3-6" />
      <path d="m17 14 3 3-3 3" />
    </>
  ),
  review: (
    <>
      <path d="M4 13l3-8h10l3 8v6H4z" />
      <path d="M4 13h5l1 2h4l1-2h5" />
    </>
  ),
  replay: (
    <>
      <path d="M4 5v5h5" />
      <path d="M4.7 14a8 8 0 1 0 1.8-8.3" />
      <path d="M12 8v4l3 2" />
    </>
  ),
  reports: (
    <>
      <path d="M6 3h8l5 5v13H6z" />
      <path d="M14 3v5h5" />
      <path d="M10 17v-4M13 17v-6M16 17v-2" />
    </>
  ),
  audit: (
    <>
      <circle cx="12" cy="12" r="8" />
      <path d="M12 8v4l3 2" />
    </>
  ),
  settings: (
    <>
      <circle cx="12" cy="12" r="3" />
      <path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6 7 7M17 17l1.4 1.4M18.4 5.6 17 7M7 17l-1.4 1.4" />
    </>
  ),
  help: (
    <>
      <circle cx="12" cy="12" r="8" />
      <path d="M9.5 9.5a2.6 2.6 0 1 1 4 2.2c-.9.6-1.5 1.1-1.5 2.1" />
      <path d="M12 17h.01" />
    </>
  ),
  chevron: <path d="m9 6 6 6-6 6" />,
  import: (
    <>
      <path d="M12 4v10" />
      <path d="m8 10 4 4 4-4" />
      <path d="M4 19h16" />
    </>
  ),
};
function Icon({ name }: { name: string }) {
  return (
    <svg
      className="nav-icon"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      {ICONS[name]}
    </svg>
  );
}
type Original = {
  record: number;
  name: string;
  hash: string;
  line: number;
  headers: string[];
  values: string[];
  corrections: { prior: string; value: string; reason: string }[];
};
const initial = {
  fromDate: "",
  toDate: "",
  currency: "",
  minimum: "",
  maximum: "",
  search: "",
  open: false,
  offset: 0,
  sort: "id",
  descending: false,
  side: "",
};
type Impact = {
  decisions: number[];
  checksum: string;
  records: {
    id: number;
    side: string;
    currency: string;
    before: string;
    after: string;
  }[];
};
function Reversal({
  preview,
  task,
  commit,
}: {
  preview: (decision: number) => Promise<Impact>;
  task: (fn: () => Promise<void>) => Promise<void>;
  commit: (data: Input) => Promise<void>;
}) {
  const [pending, set] = useState<{
    decision: number;
    reason: string;
    impact: Impact;
  }>();
  if (!pending)
    return (
      <form
        onSubmit={(e) => {
          const q = form(e);
          const decision = Number(q.decision);
          void task(async () =>
            set({
              decision,
              reason: q.reason,
              impact: await preview(decision),
            }),
          );
        }}
      >
        <label>
          Decision ID
          <input name="decision" required pattern="[1-9][0-9]*" />
        </label>
        <label>
          Reason
          <input name="reason" required maxLength={512} />
        </label>
        <button>Review reversal</button>
      </form>
    );
  const { impact, decision, reason } = pending;
  return (
    <article className="inspector">
      <h2>Reverse decisions {impact.decisions.join(", ")}</h2>
      <p>{reason}</p>
      <div className="grid">
        <table>
          <thead>
            <tr>
              <th>Record</th>
              <th>Current outstanding</th>
              <th>After reversal</th>
            </tr>
          </thead>
          <tbody>
            {impact.records.map((r) => (
              <tr key={r.id}>
                <td>
                  {r.side} {r.id} · {r.currency}
                </td>
                <td>{money(r.before, r.currency)}</td>
                <td>{money(r.after, r.currency)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div className="row">
        <button onClick={() => set(undefined)}>Cancel reversal</button>
        <button
          onClick={() =>
            void commit({ decision, reason, expected: impact.checksum })
          }
        >
          Record reversal
        </button>
      </div>
    </article>
  );
}
function AllocationForm({
  payout = false,
  ar,
  submit,
}: {
  ar: boolean | null;
  payout?: boolean;
  submit: (data: Input, reset: () => void) => void;
}) {
  const [links, resize] = useState(1);
  return (
    <form
      data-links={links}
      onSubmit={(e) => {
        e.preventDefault();
        const node = e.currentTarget;
        const q = new FormData(node);
        const left = q.getAll("left"),
          right = q.getAll("right");
        const edges = q.getAll("amount").map((amount, i) => ({
          amount,
          left: Number(left[i]),
          right: Number(right[i]),
        }));
        submit(
          { reason: q.get("reason"), ...(links === 1 ? edges[0] : { edges }) },
          () => {
            node.reset();
            resize(1);
          },
        );
      }}
    >
      {Array.from({ length: links }, (_, i) => (
        <div key={i} className="row allocation-link">
          <b>Link {i + 1}</b>
          <label>
            {payout ? "Sale ID" : ar ? "Invoice ID" : "Bank ID"}
            <input required name="left" pattern="[1-9][0-9]*" />
          </label>
          <label>
            {payout ? "Fee, refund or deposit ID" : ar ? "Payment or credit ID" : "Ledger ID"}
            <input required name="right" pattern="[1-9][0-9]*" />
          </label>
          <label>
            Signed minor units
            <input required name="amount" pattern="-?[0-9]+" />
          </label>
        </div>
      ))}
      <button type="button" onClick={() => resize(links + 1)}>
        Add link
      </button>
      {links > 1 && (
        <button type="button" onClick={() => resize(links - 1)}>
          Remove last link
        </button>
      )}
      <label>
        Evidence
        <input name="reason" required maxLength={512} />
      </label>
      <button className="primary">
        {links === 1 ? "Confirm allocation" : `Confirm ${links} links together`}
      </button>
      {links > 1 && (
        <small>
          Use one connected group with the same direction and currency.
          Reversing any link reverses the whole split.
        </small>
      )}
    </form>
  );
}
function App() {
  const columns = ["source", "date", "reference", "review"];
  const [hidden, setHidden] = useState(() =>
    columns.filter((k) => localStorage.getItem(`hide-${k}`) === "yes"),
  );
  const [projects, list] = useState<Project[]>([]),
    [info, setInfo] = useState<Status>(),
    [id, select] = useState(""),
    [v, show] = useState<View>(),
    [page, tab] = useState("Projects"),
    [message, status] = useState(""),
    [busy, lock] = useState(false),
    [progress, report] = useState(""),
    [cancelling, stopping] = useState(false),
    [error, fail] = useState(""),
    [plan, compare] = useState<Plan>(),
    [candidate, pick] = useState(0),
    [filter, apply] = useState(initial),
    [detail, inspect] = useState<Original>(),
    [recordsOpen, recordsExpand] = useState(true),
    [reconOpen, reconExpand] = useState(true),
    [projectMenu, projectOpen] = useState(false),
    [decisionDrawer, openDecision] = useState(false),
    [evidenceOpen, evidenceView] = useState(false),
    [wizard, openWizard] = useState(false),
    [ruleDrawer, openRules] = useState(false),
    [helpDrawer, openHelp] = useState(false),
    [createOpen, openCreate] = useState(false),
    [configProject, openConfig] = useState<Project>(),
    [reverseOpen, openReverse] = useState(false),
    [auditPick, openAudit] = useState<View["audit"][number]>(),
    [auditQuery, auditSearch] = useState(""),
    [auditAction, auditFilter] = useState(""),
    [dark, theme] = useState(() => localStorage.getItem("theme") === "dark");
  const request = async <T,>(op: string, params: Input = {}) => {
    const request = { ...params, op };
    if (
      ![
        "run",
        "preview",
        "import",
        "inspect",
        "replay",
        "combinations",
      ].includes(op)
    )
      return invoke<T>("execute", { request });
    const progress = new Channel<{ phase: string; count: number }>();
    progress.onmessage = ({ phase, count }) =>
      report(`${phase} · ${count.toLocaleString()}`);
    try {
      return await invoke<T>("observed", { request, progress });
    } finally {
      progress.onmessage = () => {};
      report("");
    }
  };
  async function task(fn: () => Promise<void>) {
    if (busy) return;
    stopping(false);
    lock(true);
    fail("");
    status("");
    try {
      await fn();
    } catch (e) {
      fail(String(e));
    } finally {
      lock(false);
    }
  }
  const refresh = async (key = id, q = filter) => {
    const data =
      q !== filter && key === id && v
        ? {
            ...v,
            ...(await request<Pick<View, "rows" | "more">>("page", {
              id: key,
              ...q,
            })),
          }
        : await request<View>("view", { id: key, ...q });
    show(data);
    apply(q);
  };
  const library = async () => {
    const [projects, status] = await Promise.all([
      request<Project[]>("list"),
      request<Status>("app_info"),
    ]);
    list(projects);
    setInfo(status);
  };
  useEffect(() => {
    void task(library);
  }, []);
  useEffect(() => {
    openReverse(false);
  }, [id, page, v?.audit[0]?.id]);
  useEffect(() => {
    openAudit(undefined);
    evidenceView(false);
    openDecision(false);
    openRules(false);
  }, [id, page]);
  function navigate(name: string) {
    inspect(undefined);
    if (name === "Transactions" || name === "Balances") recordsExpand(true);
    if (
      name === "Matching" ||
      name === "Review Queue" ||
      name === "Historical Replay"
    )
      reconExpand(true);
    tab(name);
    fail("");
    status("");
  }
  const chooseTheme = (toDark: boolean) => {
    localStorage.setItem("theme", toDark ? "dark" : "light");
    theme(toDark);
  };
  async function enter(key: string) {
    await refresh(key, initial);
    select(key);
    compare(undefined);
    navigate("Overview");
  }
  const commit = (op: string, data: Input = {}) =>
    task(async () => {
      await request(op, { ...data, id });
      inspect(undefined);
      await refresh();
      compare(undefined);
      status("Saved to project history.");
    });
  const download = (options: Input = { format: "csv" }) =>
    task(async () => {
      if (await request("save_report", { ...options, id })) {
        await refresh();
        status("Report saved. Its checksum is recorded in History.");
      }
    });
  const run = (save: boolean, draft?: Input) =>
    task(async () => {
      const result = await request<Plan>(save ? "run" : "preview", {
        id,
        draft,
      });
      result.draft = !!draft;
      pick(0);
      compare(result);
      if (save) await refresh();
      status(
        save
          ? "Run saved. Only strict exact pairs were eligible for automatic allocation."
          : "Preview only. No allocations changed.",
      );
    });
  const auditRows = (v?.audit ?? []).filter(
    (a) =>
      (!auditAction || a.action === auditAction) &&
      (!auditQuery.trim() ||
        `${a.id} ${a.action} ${a.details}`
          .toLowerCase()
          .includes(auditQuery.trim().toLowerCase())),
  );
  const setArchive = (p: Project, archived: boolean) =>
    task(async () => {
      await request("settings", {
        id: p.id,
        name: p.name,
        start: p.start,
        end: p.end,
        archived,
      });
      if (p.id === id) await refresh(p.id);
      await library();
      status(archived ? "Project archived." : "Project restored.");
    });
  type Next = { text: string; page: string; label: string };
  const next: Next | undefined = v
      ? v.archived
        ? {
            text: "This project is archived. Restore it in Settings, or open another project.",
            page: "Projects",
            label: "Open projects",
          }
        : v.closed
          ? {
              text: "This run is finalized. Reopen it in Reports to make more decisions.",
              page: "Reports",
              label: "Open Reports",
            }
                        : v.issues > 0
                ? {
                    text: `${v.issues} imported rows need attention before the close.`,
                    page: "Transactions",
                    label: "Open transactions",
                  }
              : !v.run
              ? {
                  text: "No run yet. Preview the matching rule, then save a run for this period.",
                  page: "Matching",
                  label: "Open matching",
                }
              : v.open > 0
                ? {
                    text: `${v.open} records are still outstanding. Decide each one before the close.`,
                    page: "Review Queue",
                    label: "Open review queue",
                  }
                : {
                    text: "Every record is settled. Finalize the period and save a snapshot.",
                    page: "Reports",
                    label: "Open Reports",
                  }
      : undefined;
  const navItem = (
    name: string,
    icon: string,
    options: { child?: boolean; badge?: number } = {},
  ) => (
    <button
      key={name}
      className={options.child ? "nav-item nav-child" : "nav-item"}
      disabled={busy || (!v && name !== "Settings")}
      aria-current={page === name ? "page" : undefined}
      onClick={() => navigate(name)}
    >
      <Icon name={icon} />
      <span>{name}</span>
      {!!options.badge && <span className="nav-count">{options.badge}</span>}
    </button>
  );
  const navGroup = (
    label: string,
    icon: string,
    expanded: boolean,
    toggle: (open: boolean) => void,
    children: [string, string][],
  ) => (
    <div
      className="nav-group"
      data-active={children.some(([name]) => name === page)}
    >
      <button
        className="nav-item nav-parent"
        disabled={busy || !v}
        aria-expanded={expanded}
        onClick={() => toggle(!expanded)}
      >
        <Icon name={icon} />
        <span>{label}</span>
        <Icon name="chevron" />
      </button>
      {expanded && (
        <div className="nav-children">
          {children.map(([name, childIcon]) =>
            navItem(name, childIcon, {
              child: true,
              badge:
                name === "Transactions" && v
                  ? v.issues
                  : name === "Review Queue" && v?.run
                    ? v.open
                    : 0,
            }),
          )}
        </div>
      )}
    </div>
  );
  return (
    <div className={dark ? "app dark" : "app"}>
      <aside className="sidebar">
        <button
          className="brand"
          aria-label="Arithfold"
          onClick={() => navigate(v ? "Overview" : "Projects")}
        >
          <img src={symbol} alt="" />
          <strong>Arithfold</strong>
        </button>
        <div className="project-menu">
          <button
            className="project-trigger"
            aria-haspopup="menu"
            aria-expanded={projectMenu}
            onClick={() => projectOpen(!projectMenu)}
          >
            <span className="project-mark" aria-hidden="true" />
            <span className="project-current">
              <b>{v ? v.name : "No project"}</b>
              <small>
                {v ? `${v.start} → ${v.end}` : "Choose a project"}
              </small>
            </span>
            <Icon name="chevron" />
          </button>
          {projectMenu && (
            <>
              <button
                className="menu-scrim"
                aria-label="Close project menu"
                onClick={() => projectOpen(false)}
              />
              <div className="side-menu" role="menu">
                <p className="menu-title">Projects</p>
                {projects
                  .filter((p) => !p.unavailable)
                  .map((p) => (
                    <button
                      key={p.id}
                      role="menuitem"
                      aria-current={p.id === id ? "true" : undefined}
                      onClick={() => {
                        projectOpen(false);
                        void task(() => enter(p.id));
                      }}
                    >
                      <span>{p.name}</span>
                      {p.id === id && <span className="menu-tag">Open</span>}
                    </button>
                  ))}
                {!projects.length && (
                  <p className="menu-empty">No projects on this device.</p>
                )}
                <div className="menu-sep" />
                <button
                  role="menuitem"
                  onClick={() => {
                    projectOpen(false);
                    navigate("Projects");
                    void task(library);
                  }}
                >
                  Manage projects
                </button>
                {v && (
                  <button
                    role="menuitem"
                    onClick={() => {
                      projectOpen(false);
                      navigate("Settings");
                    }}
                  >
                    Project settings
                  </button>
                )}
                <button
                  role="menuitem"
                  onClick={() => {
                    projectOpen(false);
                    openCreate(true);
                  }}
                >
                  New project
                </button>
              </div>
            </>
          )}
        </div>
        <button
          className="import-cta"
          disabled={!v || v.archived || busy}
          onClick={() => openWizard(true)}
        >
          <Icon name="import" />
          <span>Import records</span>
        </button>
        <nav className="side-nav" aria-label="Main">
          {navItem("Overview", "overview")}
          {navGroup("Records", "records", recordsOpen, recordsExpand, [
            ["Transactions", "transactions"],
            ["Balances", "balances"],
          ])}
          {navGroup(
            "Reconciliation",
            "reconciliation",
            reconOpen,
            reconExpand,
            [
              ["Matching", "matching"],
              ["Review Queue", "review"],
              ["Historical Replay", "replay"],
            ],
          )}
          {navItem("Reports", "reports")}
          {navItem("Audit History", "audit")}
        </nav>
        <div className="side-foot">
          <nav className="side-nav" aria-label="Support">
            {navItem("Settings", "settings")}
            <button
              className="nav-item"
              aria-expanded={helpDrawer}
              onClick={() => openHelp(!helpDrawer)}
            >
              <Icon name="help" />
              <span>Help</span>
            </button>
          </nav>
        </div>
      </aside>
      <div className="workspace">
        <header className="topbar">
          <h1 className="topbar-title">
            {page}
            {v?.archived && <span className="topbar-tag">Archived</span>}
            {v?.closed && <span className="topbar-tag">Finalized</span>}
          </h1>
          {v && (
            <p className="top-period">
              <span>Reporting period</span>
              <b>
                {v.start} → {v.end}
              </b>
            </p>
          )}
          <div className="topbar-right">
            {!busy && (
              <>
                {page === "Projects" && (
                  <button
                    className="primary"
                    onClick={() => openCreate(true)}
                  >
                    New project
                  </button>
                )}
                {v && page === "Transactions" && (
                  <button onClick={() => download()}>Export CSV</button>
                )}
                {v && page === "Matching" && (
                  <button onClick={() => openRules(true)}>
                    Matching rule
                  </button>
                )}
                {v && page === "Matching" && v.run && (
                  <button onClick={() => openDecision(true)}>
                    Decision by ID
                  </button>
                )}
                {v &&
                  page === "Audit History" &&
                  !v.archived &&
                  !v.closed && (
                    <button onClick={() => openReverse(true)}>
                      Reverse decision
                    </button>
                  )}
              </>
            )}
            {busy && (
              <button
                disabled={cancelling}
                onClick={() => {
                  stopping(true);
                  void invoke("cancel").catch((e) => {
                    fail(String(e));
                    stopping(false);
                  });
                }}
              >
                {cancelling ? "Stopping…" : "Cancel operation"}
              </button>
            )}
            <span className="badge-offline">Offline</span>
          </div>
        </header>
        <main>
        <section>

          <div className="notices">
            {error && <p role="alert">{error}</p>}
            <div role="status" aria-live="polite">
              {busy
                ? cancelling
                  ? "Cancellation requested…"
                  : progress || "Working locally…"
                : message}
            </div>
          </div>
          <fieldset disabled={busy}>
            {page === "Projects" ? (
              <>
                <div className="row section-row">
                  <div>
                    <h2>Your projects</h2>
                    <p className="row-sub">
                      Open a project to continue its close. Each project keeps
                      its own period, files and history.
                    </p>
                  </div>
                  <button
                    onClick={() =>
                      task(async () => {
                        const key = await request<string | null>("restore");
                        if (key) await enter(key);
                      })
                    }
                  >
                    Restore backup
                  </button>
                </div>
                {!projects.length && (
                  <div className="empty">
                    <b>No projects on this device yet.</b>
                    <p>
                      Create a local project, or open the practice demo below.
                    </p>
                  </div>
                )}
                {projects.map((p) =>
                  p.unavailable ? (
                    <p key={p.id}>
                      Cannot read project {p.id}. Keep the file and restore a
                      verified backup as a new project, or use a compatible
                      version.
                    </p>
                  ) : (
                    <div
                      className="project row"
                      key={p.id}
                      aria-current={p.id === id ? "true" : undefined}
                    >
                      <b>{p.name}</b>
                      <span className="project-meta">
                        {p.account} · {p.start} — {p.end}
                      </span>
                      <span className="row-actions">
                        <button onClick={() => task(() => enter(p.id))}>
                          Open
                        </button>
                        <button onClick={() => openConfig(p)}>Configure</button>
                        {p.id === id && v?.archived ? (
                          <button onClick={() => setArchive(p, false)}>
                            Restore
                          </button>
                        ) : (
                          <button onClick={() => setArchive(p, true)}>
                            Archive
                          </button>
                        )}
                      </span>
                    </div>
                  ),
                )}
                <div className="row section-row">
                  <div>
                    <h2>Demo projects</h2>
                    <p className="row-sub">
                      Synthetic files for practice. Nothing in them is real.
                    </p>
                  </div>
                </div>
                <div className="demo-row">
                  <div>
                    <b>Month-end close · January</b>
                    <p className="row-sub">
                      Six entries: a transfer, a duplicate and an outstanding
                      deposit.
                    </p>
                  </div>
                  <button
                    className="primary"
                    onClick={() =>
                      task(async () => enter(await request<string>("demo")))
                    }
                  >
                    Open fresh demo
                  </button>
                  <button
                    onClick={() =>
                      task(async () =>
                        enter(
                          await request<string>("demo", { workflow: "ar" }),
                        ),
                      )
                    }
                  >
                    Receivables demo
                  </button>
                  <button onClick={() => task(async () => enter(await request<string>("demo", { workflow: "payout" })))}>
                    Payout demo
                  </button>
                </div>
              </>
            ) : (
              v && (
                <>
                  {page === "Overview" && (
                    <>
                      <dl className="summary-grid">
                        <div>
                          <dt>Records this period</dt>
                          <dd>{v.count}</dd>
                        </div>
                        <div>
                          <dt>Outstanding</dt>
                          <dd>{v.open}</dd>
                        </div>
                        <div>
                          <dt>Import issues</dt>
                          <dd>{v.issues}</dd>
                        </div>
                        <div>
                          <dt>Matching run</dt>
                          <dd>{v.run ? `Run ${v.run}` : "Not run"}</dd>
                        </div>
                        <div>
                          <dt>Period</dt>
                          <dd>
                            {v.archived
                              ? "Archived"
                              : v.closed
                                ? "Finalized"
                                : "In review"}
                          </dd>
                        </div>
                        <div>
                          <dt>Snapshots</dt>
                          <dd>{v.snapshots.length}</dd>
                        </div>
                      </dl>
                      {next && (
                        <p className="overview-next">
                          {next.text}
                          <button onClick={() => navigate(next.page)}>
                            {next.label}
                          </button>
                        </p>
                      )}
                      <h2>Recent activity</h2>
                      {v.audit.length ? (
                        <div className="grid">
                          <table className="activity">
                            <thead>
                              <tr>
                                <th>Time</th>
                                <th>Action</th>
                                <th>Details</th>
                              </tr>
                            </thead>
                            <tbody>
                              {v.audit.slice(0, 5).map((a) => (
                                <tr key={a.id}>
                                  <td>{a.time}</td>
                                  <td>{a.action}</td>
                                  <td className="audit-detail">{a.details}</td>
                                </tr>
                              ))}
                            </tbody>
                          </table>
                        </div>
                      ) : (
                        <p>No events yet.</p>
                      )}
                    </>
                  )}
                  {page === "Balances" &&
                    (v.receivable || v.payout ? (
                      <p className="hint">
                        <b>Balances apply to bank projects.</b> This project
                        uses a settlement workflow, so there is no bank
                        statement to check. Signed totals are under
                        Transactions.
                      </p>
                    ) : (
                      <>
                      {!v.payout && !v.receivable && v.balances.length > 0 && (
                        <p className="proof" data-tone={proofTone(v.balances)}>
                          {proofText(v.balances)}
                        </p>
                      )}
                      {!v.payout && !v.receivable && (
                        <Statements items={v.balances} money={money} />
                      )}
                      {!v.payout && !v.receivable && !v.archived && !v.closed && (
                        <div className="panel">
                          <div className="panel-head">
                            <div>
                              <h2>Statement controls</h2>
                              <p>
                                Replace both balances for this period and
                                currency. Use a decimal point. Leave an unknown
                                balance blank.
                              </p>
                            </div>
                          </div>
                          <form
                            key={JSON.stringify(v.balances)}
                            onSubmit={(e) => {
                              const data = form(e);
                              void commit("statement", {
                                ...data,
                                currency: data.currency.toUpperCase(),
                              });
                            }}
                          >
                            <label>
                              Currency
                              <input
                                required
                                name="currency"
                                maxLength={3}
                                pattern="[A-Za-z]{3}"
                                placeholder="USD"
                              />
                            </label>
                            <label>
                              Opening balance
                              <input name="opening" inputMode="decimal" />
                            </label>
                            <label>
                              Closing balance
                              <input name="closing" inputMode="decimal" />
                            </label>
                            <label>
                              Evidence
                              <input name="reason" maxLength={512} required />
                            </label>
                            <button>Save statement</button>
                          </form>
                        </div>
                      )}
                      <h2>All records · signed amounts</h2>
                      <p>
                        Opening items are separate from movements. Each row
                        reconciles within one source and currency. Outstanding
                        counts include partial allocations.
                      </p>
                      <div className="grid">
                        <table>
                          <thead>
                            <tr>
                              {[
                                "Source",
                                "Currency",
                                "Open / total",
                                "Imported",
                                "Allocated",
                                "Outstanding",
                              ].map((h) => (
                                <th key={h}>{h}</th>
                              ))}
                            </tr>
                          </thead>
                          <tbody>
                            {[
                              ...v.totals.map((t) => ({
                                ...t,
                                kind: "Movement",
                              })),
                              ...v.openingTotals.map((t) => ({
                                ...t,
                                kind: "Opening",
                              })),
                            ].map((t) => (
                              <tr key={t.kind + t.side + t.currency}>
                                <td>
                                  {role(t.side)} · {t.kind}
                                </td>
                                <td>{t.currency}</td>
                                <td>
                                  {t.open} / {t.count}
                                </td>
                                <td>{money(t.original, t.currency)}</td>
                                <td>{money(t.allocated, t.currency)}</td>
                                <td>{money(t.residual, t.currency)}</td>
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      </div>
                      </>
                    ))}

                  {page === "Transactions" && (
                    <>
                      <form
                        className="explorer-tools"
                        key={JSON.stringify(filter)}
                        onSubmit={(e) => {
                          const q = form(e);
                          void task(() =>
                            refresh(id, {
                              search: q.search,
                              fromDate: q.fromDate,
                              toDate: q.toDate,
                              currency: q.currency.toUpperCase(),
                              minimum: q.minimum,
                              maximum: q.maximum,
                              open: !!q.open,
                              sort: q.sort,
                              side: q.side,
                              descending: !!q.descending,
                              offset: 0,
                            }),
                          );
                        }}
                      >
                        <label>
                          Search reference or note
                          <input
                            name="search"
                            placeholder="Reference or note"
                            defaultValue={filter.search}
                          />
                        </label>
                        <label>
                          <input
                            type="checkbox"
                            name="open"
                            defaultChecked={filter.open}
                          />{" "}
                          Outstanding only
                        </label>
                        <details>
                          <summary>
                            Filters, dates and columns
                            {filter.fromDate ||
                            filter.toDate ||
                            filter.currency ||
                            filter.side ||
                            filter.minimum ||
                            filter.maximum
                              ? " · active"
                              : ""}
                          </summary>
                          <div className="filter-range">
                            <label>
                              Source
                              <select name="side" defaultValue={filter.side}>
                                <option value="">All</option>
                                <Roles ar={v.receivable} payout={v.payout} />
                              </select>
                            </label>
                            <label>
                              Sort by
                              <select name="sort" defaultValue={filter.sort}>
                                {["id", "day", "amount", "residual", "ref"].map(
                                  (k) => (
                                    <option key={k} value={k}>
                                      {k}
                                    </option>
                                  ),
                                )}
                              </select>
                            </label>
                            <label>
                              <input
                                type="checkbox"
                                defaultChecked={filter.descending}
                                name="descending"
                              />{" "}
                              Descending
                            </label>
                          </div>
                          <div className="filter-range">
                            <label>
                              From
                              <input
                                type="date"
                                name="fromDate"
                                defaultValue={filter.fromDate}
                              />
                            </label>
                            <label>
                              Through
                              <input
                                type="date"
                                name="toDate"
                                defaultValue={filter.toDate}
                              />
                            </label>
                            <label>
                              Currency
                              <input
                                maxLength={3}
                                name="currency"
                                placeholder="USD"
                                defaultValue={filter.currency}
                              />
                            </label>
                            <label>
                              Minimum amount
                              <input
                                name="minimum"
                                placeholder="−10.00"
                                defaultValue={filter.minimum}
                              />
                            </label>
                            <label>
                              Maximum amount
                              <input
                                name="maximum"
                                defaultValue={filter.maximum}
                              />
                            </label>
                          </div>
                          <div className="filter-range">
                            Visible columns
                            {columns.map((k) => (
                              <label key={k}>
                                <input
                                  type="checkbox"
                                  data-column={k}
                                  checked={!hidden.includes(k)}
                                  onChange={(e) => {
                                    const show = e.target.checked;
                                    localStorage.setItem(
                                      `hide-${k}`,
                                      show ? "no" : "yes",
                                    );
                                    setHidden(
                                      show
                                        ? hidden.filter((x) => x !== k)
                                        : [...hidden, k],
                                    );
                                  }}
                                />
                                {k}
                              </label>
                            ))}
                          </div>
                        </details>
                        <div className="tools-actions">
                          <button>Filter</button>
                          <button
                            type="button"
                            onClick={(e) => {
                              e.currentTarget.form?.reset();
                              void task(() => refresh(id, { ...initial }));
                            }}
                          >
                            Clear filters
                          </button>
                        </div>
                      </form>
                      <p className="list-summary">
                        <span>
                          Showing{" "}
                          {v.rows.length
                            ? `${filter.offset + 1}–${filter.offset + v.rows.length}`
                            : "0"}{" "}
                          of {v.count} records
                        </span>
                        <span>{v.open} still outstanding</span>
                        {v.issues > 0 && <span>{v.issues} import issues</span>}
                        <span>
                          Open a record to see its original source row.
                        </span>
                      </p>
                      <div>
                        <div
                          className="grid records-grid"
                          data-hidden={hidden.join(" ")}
                          tabIndex={0}
                          aria-label="Records table"
                        >
                          <table>
                            <thead>
                              <tr>
                                {[
                                  "ID",
                                  "Source",
                                  "Date",
                                  "Reference / Note",
                                  "Review",
                                  "Amount",
                                  "Outstanding",
                                ].map((h) => (
                                  <th key={h}>{h}</th>
                                ))}
                              </tr>
                            </thead>
                            <tbody>
                              {v.rows.map((r) => (
                                <tr
                                  key={r.id}
                                  aria-selected={detail?.record === r.id}
                                >
                                  <td>
                                    <button
                                      className="inspect"
                                      aria-label={`Inspect record ${r.id}`}
                                      aria-pressed={detail?.record === r.id}
                                      onClick={() =>
                                        task(async () =>
                                          inspect(
                                            await request<Original>("record", {
                                              id,
                                              record: r.id,
                                            }),
                                          ),
                                        )
                                      }
                                    >
                                      {r.id}
                                    </button>
                                  </td>
                                  <td>
                                    {role(r.side)}
                                    {r.opening && (
                                      <small>
                                        {" "}
                                        · Opening {r.asOf} · historical original{" "}
                                        {r.historical === null
                                          ? "unknown"
                                          : money(r.historical, r.currency)}
                                      </small>
                                    )}
                                    <small>
                                      File {r.source} · Row {r.line}
                                    </small>
                                  </td>
                                  <td>{r.day}</td>
                                  <td>
                                    {r.ref || "—"}
                                    <small>{r.note}</small>
                                  </td>
                                  <td>
                                    <span
                                      className={
                                        r.residual === "0"
                                          ? "closed"
                                          : "pending"
                                      }
                                    >
                                      {{
                                        resolve: "Resolved",
                                        reopen: "Reopened",
                                        reject: "Rejected",
                                      }[r.review ?? ""] ??
                                        (r.residual === "0"
                                          ? "Settled"
                                          : "Open")}
                                    </span>
                                  </td>
                                  <td>
                                    {r.currency} {money(r.amount, r.currency)}
                                  </td>
                                  <td>{money(r.residual, r.currency)}</td>
                                </tr>
                              ))}
                            </tbody>
                          </table>
                        </div>
                        {detail && (
                          <aside
                            className="drawer"
                            role="dialog"
                            aria-label="Source record"
                            key={detail.record}
                          >
                            <div className="drawer-head">
                              <h2>
                                Source values · {detail.name} · Row{" "}
                                {detail.line}
                              </h2>
                              <button onClick={() => inspect(undefined)}>
                                Close inspector
                              </button>
                            </div>
                            <small>SHA-256 · {detail.hash}</small>
                            <dl>
                              {detail.headers.map((h, i) => (
                                <div key={i}>
                                  <dt>{h}</dt>
                                  <dd>{detail.values[i] || "—"}</dd>
                                </div>
                              ))}
                            </dl>
                            {detail.corrections.map((item, i) => (
                              <p key={i}>
                                {item.prior} → {item.value} minor units ·{" "}
                                {item.reason}
                              </p>
                            ))}
                            {!v.archived && !v.closed && (
                              <form
                                onSubmit={(e) =>
                                  void commit("correct", {
                                    ...form(e),
                                    record: detail.record,
                                  })
                                }
                              >
                                <label>
                                  New signed amount
                                  <input
                                    name="amount"
                                    required
                                    placeholder="e.g. -25.00"
                                  />
                                </label>
                                <label>
                                  Reason
                                  <input required name="reason" />
                                </label>
                                <button>Record correction</button>
                              </form>
                            )}
                          </aside>
                        )}
                      </div>
                      {!v.rows.length && (
                        <div className="empty">
                          <b>No records match these filters.</b>
                          <p>
                            Clear the filters to see every record in this
                            period, or import a new file.
                          </p>
                          <button
                            type="button"
                            onClick={() => void task(() => refresh(id, { ...initial }))}
                          >
                            Show all records
                          </button>
                        </div>
                      )}
                      <div className="row">
                        {[-100, 100].map((d) => (
                          <button
                            key={d}
                            disabled={d < 0 ? !filter.offset : !v.more}
                            onClick={() =>
                              task(() =>
                                refresh(id, {
                                  ...filter,
                                  offset: filter.offset + d,
                                }),
                              )
                            }
                          >
                            {d < 0 ? "Previous" : "Next"}
                          </button>
                        ))}
                      </div>
                    </>
                  )}
                  {page === "Matching" && (
                    <>
                      {v.run && decisionDrawer && (
                        <aside
                          className="drawer"
                          role="dialog"
                          aria-label="Decision by ID"
                        >
                          <div className="drawer-head">
                            <h2>Decision by ID · run {v.run}</h2>
                            <button
                              type="button"
                              onClick={() => openDecision(false)}
                            >
                              Close decision form
                            </button>
                          </div>
                          <p>
                            Use this form when you already know the record ID.
                            A decision records evidence and leaves the money
                            unchanged.
                          </p>
                          <p>
                            <button
                              type="button"
                              onClick={() => {
                                openDecision(false);
                                navigate("Review Queue");
                              }}
                            >
                              Open review queue
                            </button>
                          </p>
                          <form
                            onSubmit={(e) => {
                              const q = form(e);
                              void commit("review", {
                                ...q,
                                record: Number(q.record),
                                run: v.run,
                              });
                            }}
                          >
                            <label>
                              Record ID
                              <input
                                required
                                type="number"
                                name="record"
                                min="1"
                              />
                            </label>
                            <label>
                              Decision
                              <select name="action">
                                <option value="note">Add note</option>
                                <option value="reject">Reject</option>
                                <option value="resolve">Resolve</option>
                                <option value="reopen">Reopen</option>
                              </select>
                            </label>
                            <label>
                              Evidence
                              <input name="reason" maxLength={512} required />
                            </label>
                            <button>Save review</button>
                          </form>
                        </aside>
                      )}
                      <div className="panel">
                        <div className="panel-head">
                          <div>
                            <p>
                              {v.payout ? "Payouts are review-only. Automatic allocation: " : v.receivable
                                ? "Receivables are review-only. Automatic allocation: "
                                : "Strict exact automatic allocation: "}
                              {!v.payout && !v.receivable && v.auto ? "enabled" : "off"} ·
                              {v.payout ? "Batch reference and supplied settlement lines."
                                : v.policy.sequence ? `Review sequence v${v.policy.sequence.join(" → v")}`
                                : v.policy.weighted ? `Weighted ${v.policy.weighted.currency} · minimum ${v.policy.weighted.minimum}/100`
                                : "Same trusted ID, currency, amount, direction and day. Ambiguity requires review."}
                            </p>
                          </div>
                          <div className="form-actions">
                            {v.run && (
                              <button
                                type="button"
                                onClick={() => evidenceView(true)}
                              >
                                Evidence
                              </button>
                            )}
                            <button type="button" onClick={() => run(false)}>
                              Preview
                            </button>
                            <button
                              type="button"
                              className="primary"
                              onClick={() => run(true)}
                            >
                              Run reconciliation
                            </button>
                          </div>
                        </div>
                        <p className="hint">
                          <b>What each result means.</b> Automatic means the
                          rule allocated an exact pair. Review means a person
                          must decide. Unmatched means no candidate exists.
                          Limited means the search stopped at a limit, so more
                          pairs may exist.
                        </p>
                      </div>
                      {ruleDrawer && (
                        <aside
                          className="drawer"
                          role="dialog"
                          aria-label="Matching rule"
                        >
                          <div className="drawer-head">
                            <h2>Matching rule</h2>
                            <button
                              type="button"
                              onClick={() => openRules(false)}
                            >
                              Close rule settings
                            </button>
                          </div>
                        <p>
                          {v.payout ? "Check the total fee per batch in one currency. Leave both fields blank to remove the fee check. A rule never creates a missing fee or adjusts a deposit." : <>
                          Normalized text ignores case and repeated spaces.
                          Supplemental text is review-only. Automatic
                          confirmation requires both exact checks. Publishing
                          makes older runs historical. Any nonzero window
                          requires manual review for every pair. Differences
                          remain outstanding. Run reconciliation uses published
                          v{v.versions[0].id}, never an unpublished draft.</>}
                        </p>
                        {!v.payout && <Sequence key={v.versions[0].id} versions={v.versions} submit={(sequence, publish) => {
                          const draft = { auto: false, sequence };
                          if (publish) void commit("publish", draft);
                          else void run(false, draft);
                        }} />}
                        {v.policy.sequence && <h3>New individual rule</h3>}
                        <form
                          key={JSON.stringify(v.policy)}
                          onSubmit={(e) => {
                            const q = form(e);
                            const draft = v.payout ? {
                              auto: false,
                              fee: q.feeMinor || q.feeCurrency ? {
                                currency: q.feeCurrency.trim().toUpperCase(), minor: q.feeMinor,
                              } : undefined,
                            } : {
                              days: Number(q.days),
                              tolerance: q.tolerance,
                              reference: !!q.reference,
                              movement: !!q.movement,
                              text: !!q.text,
                              noteTransform: q.text && q.noteTransform || undefined,
                              auto: !!q.auto,
                              weighted: weightedDraft(q),
                              ...orderDraft(q),
                            };
                            if (
                              (
                                e.nativeEvent as SubmitEvent
                              ).submitter?.getAttribute("value") === "publish"
                            )
                              void commit("publish", draft);
                            else void run(false, draft);
                          }}
                        >
                          {v.payout ? <>
                            <label>Fee currency<input name="feeCurrency" pattern="[a-zA-Z]{3}" placeholder="USD" defaultValue={v.policy.fee?.currency} /></label>
                            <label>Expected fee · minor units<input name="feeMinor" pattern="[1-9][0-9]*" defaultValue={v.policy.fee?.minor} /></label>
                          </> : <>
                          <RuleKeys initial={v.policy.weighted} key={v.versions[0].id}>
                            <label>
                              <input
                                type="checkbox"
                                name="reference"
                                defaultChecked={v.policy.reference ?? true}
                              />
                              Reference
                            </label>
                            <label>
                              <input
                                type="checkbox"
                                name="movement"
                                defaultChecked={v.policy.movement ?? true}
                              />
                              Amount and date
                            </label>
                            <label>
                              <input
                                type="checkbox"
                                name="text"
                                defaultChecked={v.policy.text}
                              />
                              Normalized note
                            </label>
                            <label>Note transform when enabled
                              <select name="noteTransform" defaultValue={v.policy.noteTransform ?? ""}>
                                <option value="">Ignore case and repeated spaces</option>
                                <option value="unicode-alnum-v1">Unicode letters and numbers only · manual</option>
                              </select>
                            </label>
                            <label>
                              <input
                                type="checkbox"
                                name="auto"
                                disabled={v.payout || !!v.receivable}
                                defaultChecked={!v.payout && !v.receivable && v.auto}
                              />
                              Allow strict exact
                            </label>
                            <RuleOrder steps={v.policy.steps} conditions={v.policy.conditions} />
                          </RuleKeys>
                          <label>
                            Calendar days
                            <input
                              type="number"
                              required
                              min="0"
                              max="4294967295"
                              step="1"
                              name="days"
                              defaultValue={v.policy.days ?? 0}
                            />
                          </label>
                          <label>
                            Tolerance · minor units
                            <input
                              inputMode="numeric"
                              pattern="[0-9]+"
                              required
                              name="tolerance"
                              defaultValue={v.policy.tolerance ?? "0"}
                            />
                          </label>
                          </>}
                          <button>Test draft</button>
                          <button value="publish">Publish policy</button>
                        </form>
                        {v.versions.length > 1 && (
                          <form
                            key={v.versions[0].id}
                            onSubmit={(e) => {
                              const q = form(e);
                              void commit("revert", {
                                version: Number(q.version),
                              });
                            }}
                          >
                            <label>
                              Earlier policy
                              <select required name="version" defaultValue="">
                                <option value="">Select a version</option>
                                {v.versions
                                  .slice(1)
                                  .map(({ id, config: c }) => c.sequence ? <option key={id} value={id}>v{id} · review sequence v{c.sequence.join(" → v")}</option> : (
                                    <option key={id} value={id}>
                                      v{id} · {c.auto ? "strict" : "manual"} ·{" "}
                                      {c.days} days · {c.tolerance} minor ·{" "}
                                      {[
                                        c.reference !== false && "ref",
                                        c.movement !== false && "movement",
                                        c.text && (c.noteTransform ? "Unicode note" : "note"),
                                        c.steps?.join(" → "),
                                        c.conditions && `${c.conditions.currency} ≥ ${c.conditions.minimum_minor} minor`,
                                        c.fee && `fee ${c.fee.currency} ${c.fee.minor} minor`,
                                        c.weighted && `weighted ${c.weighted.currency} ≥ ${c.weighted.minimum}`,
                                      ]
                                        .filter(Boolean)
                                        .join(", ")}
                                    </option>
                                  ))}
                              </select>
                            </label>
                            <button>Restore as new version</button>
                          </form>
                        )}
                        </aside>
                      )}
                      {plan && (
                        <>
                          <h2>
                            {plan.draft ? "Draft" : `Rule v${plan.version}`} ·{" "}
                            {plan.automatic} automatic · {plan.review} review ·{" "}
                            {plan.unmatched} unmatched · {plan.limited} limited · {plan.conflicts} rule conflicts
                          </h2>
                          <p className="row-sub">
                            First 100 components.
                            {v.run && (
                              <button onClick={() => evidenceView(true)}>
                                Open evidence
                              </button>
                            )}
                          </p>
                          {plan.groups.length === 0 ? (
                            <p>No outstanding groups in scope.</p>
                          ) : (
                            <div className="candidate-split">
                              <div
                                className="candidate-list"
                                aria-label="Run components"
                              >
                                {plan.groups.map((g, i) => (
                                  <button
                                    key={g.ids[0]}
                                    aria-pressed={candidate === i}
                                    onClick={() => pick(i)}
                                  >
                                    {g.state} · IDs{" "}
                                    {g.ids.slice(0, 6).join(", ")}
                                    {g.members > 6
                                      ? ` … (${g.members} records)`
                                      : ""}
                                    <small>{g.reason}</small>
                                  </button>
                                ))}
                              </div>
                              <article className="inspector" aria-live="polite">
                                <h2>
                                  Component {candidate + 1} ·{" "}
                                  {plan.groups[candidate].reason}
                                </h2>
                                <GroupProposal proposal={plan.groups[candidate].proposal} money={money} />
                                {plan.groups[candidate].pairCount > 24 && (
                                  <p>
                                    First 24 of{" "}
                                    {plan.groups[candidate].pairCount} pairs.
                                    For saved runs use Evidence → Trace.
                                  </p>
                                )}
                                {plan.groups[candidate].pairs.length === 0 && (
                                  <p>
                                    No pair to confirm. Inspect source records
                                    in Evidence.
                                  </p>
                                )}
                                {plan.groups[candidate].pairs.map((p) => (
                                  <p key={`${p.bank}-${p.ledger}`}>
                                    {v.receivable ? "Invoice" : "Bank"} {p.bank}{" "}
                                    → {v.receivable ? "Settlement" : "Ledger"}{" "}
                                    {p.ledger} · {p.rules && `Rules v${p.rules.join(" → v")} · `}{p.matchedBy && `First key: ${p.matchedBy} · `}{p.days} days · {p.reason}
                                    {p.score && <Breakdown score={p.score} />}
                                    {p.evidence && <RuleProof items={p.evidence} />}
                                    <br />
                                    Difference:{" "}
                                    {p.delta === null
                                      ? "unavailable"
                                      : `${p.delta} minor units`}
                                    {p.proposed !== null && (
                                      <>
                                        <br />
                                        {plan.groups[candidate].state ===
                                        "Automatic"
                                          ? "Strict exact"
                                          : "Candidate only"}
                                        : {p.proposed} minor units
                                      </>
                                    )}
                                  </p>
                                ))}
                              </article>
                            </div>
                          )}
                        </>
                      )}
                      {v.run && (
                        <div className="panel">
                          <h2>Manual allocation · run {v.run}</h2>
                          {v.closed ? (
                            <p>Reopen the run in Reports before allocating.</p>
                          ) : v.payout ? (
                            <Payout
                              key={`${id}-${v.run}-${v.audit[0]?.id}`}
                              money={money}
                              task={task}
                              preview={(record) => request("payout_preview", { record, run: v.run, id })}
                              confirm={(data) => commit("payout_confirm", { ...data, run: v.run })}
                              links={(submit) => <AllocationForm ar={false} payout submit={submit} />}
                            />
                          ) : (
                            <>
                              <p className="hint">
                                <b>When to use this.</b> The rule left these
                                records apart. Confirm a link only after you
                                have seen its source rows. Each amount is an
                                exact signed value in minor units.
                              </p>
                              {v.receivable && !v.archived && (
                                <FxAllocation
                                  key={`${id}-${v.run}-${v.audit[0]?.id}`}
                                  task={task}
                                  money={money}
                                  preview={(data) => request("fx_preview", { ...data, id, run: v.run })}
                                  confirm={(data) => commit("fx_confirm", { ...data, run: v.run })}
                                />
                              )}
                              <Combinations
                                ar={v.receivable}
                                key={`${v.run}-${v.audit[0]?.id}-${v.open}`}
                                task={task}
                                money={money}
                                search={(record, by, offset) =>
                                  request("combinations", {
                                    id,
                                    run: v.run,
                                    record,
                                    by,
                                    offset,
                                  })
                                }
                              />
                              <AllocationForm
                                ar={v.receivable}
                                key={v.run}
                                submit={(data, reset) =>
                                  void task(async () => {
                                    await request("allocate", {
                                      ...data,
                                      run: v.run,
                                      id,
                                    });
                                    reset();
                                    compare(undefined);
                                    await refresh();
                                    status("Saved to project history.");
                                  })
                                }
                              />
                            </>
                          )}
                        </div>
                      )}
                    </>
                  )}
                  {page === "Reports" && (
                    <Reports
                      payout={v.payout}
                      ar={v.receivable}
                      id={id}
                      run={v.run}
                      archived={v.archived}
                      snapshots={v.snapshots}
                      closed={v.closed}
                      task={task}
                      money={money}
                      change={(op, reason) =>
                        commit(op, { run: v.run, reason })
                      }
                      download={download}
                    />
                  )}
                  {page === "Settings" && (
                    <>
                      <div className="panel">
                        <div className="panel-head">
                          <div>
                            <h2>Project and reporting period</h2>
                            <p>
                              Changing dates invalidates the active run.
                              Confirmed allocations and source files remain
                              intact.
                            </p>
                          </div>
                        </div>
                        <form
                          key={id}
                          onSubmit={(e) => {
                            const fields = form(e);
                            void commit("settings", {
                              ...fields,
                              archived: !!fields.archived,
                            });
                          }}
                        >
                          <div className="form-grid">
                            <label>
                              Name
                              <input
                                required
                                name="name"
                                defaultValue={v.name}
                              />
                            </label>
                            <label>
                              Start
                              <input
                                type="date"
                                required
                                name="start"
                                defaultValue={v.start}
                              />
                            </label>
                            <label>
                              End
                              <input
                                type="date"
                                required
                                name="end"
                                defaultValue={v.end}
                              />
                            </label>
                            <label>
                              <input
                                type="checkbox"
                                name="archived"
                                defaultChecked={v.archived}
                              />{" "}
                              Archive
                            </label>
                          </div>
                          <div className="form-actions">
                            <button>Save settings</button>
                          </div>
                        </form>
                      </div>
                      <div className="panel">
                        <div className="panel-head">
                          <div>
                            <h2>Backup and recovery</h2>
                            <p>
                              Includes complete original files. Keep the backup
                              private. Restore from Projects to create an
                              independent copy.
                            </p>
                          </div>
                          <div className="form-actions">
                            <button
                              onClick={() =>
                                task(async () => {
                                  if (await request("backup", { id }))
                                    status("Backup saved and verified.");
                                })
                              }
                            >
                              Save verified backup…
                            </button>
                          </div>
                        </div>
                      </div>
                      {v.archived && (
                        <details className="danger-zone">
                          <summary>Delete this archived project</summary>
                          <p>
                            This permanently removes this project and its
                            embedded sources. Type its full name to confirm.
                          </p>
                          <form
                            onSubmit={(e) => {
                              const fields = form(e);
                              void task(async () => {
                                await request("delete", {
                                  id,
                                  confirm: fields.confirm,
                                });
                                show(undefined);
                                select("");
                                navigate("Projects");
                                await library();
                              });
                            }}
                          >
                            <label>
                              {v.name}
                              <input
                                name="confirm"
                                autoComplete="off"
                                required
                              />
                            </label>
                            <button>Permanently delete</button>
                          </form>
                        </details>
                      )}
                    </>
                  )}
                  {page === "Review Queue" && v.run && (
                      <Queue
                        key={id + ":" + v.run}
                        id={id}
                        run={v.run}
                        locked={v.archived || v.closed}
                        money={money}
                        task={task}
                        refresh={refresh}
                        evidence={() => evidenceView(true)}
                      />
                    )}
                  {page === "Review Queue" && !v.run && (
                      <p className="hint">
                        <b>No saved run yet.</b> Preview the matching rule and
                        save a run in Matching. The queue then lists every
                        record that still needs a decision.
                      </p>
                    )}
                  {page === "Historical Replay" && (
                    <Replay
                      key={id}
                      bank={!v.payout && !v.receivable}
                      runs={v.savedRuns}
                      versions={v.versions}
                      task={task}
                      money={money}
                      compare={(run, version, offset, labels) =>
                        request("replay", { id, run, version, offset, labels })
                      }
                    />
                  )}
                  
                  {page === "Audit History" && (
                    <>
                      <form
                        className="toolbar"
                        onSubmit={(e) => e.preventDefault()}
                      >
                        <label>
                          Search
                          <input
                            value={auditQuery}
                            placeholder="Action, detail or event ID"
                            onChange={(e) => auditSearch(e.target.value)}
                          />
                        </label>
                        <label>
                          Action
                          <select
                            value={auditAction}
                            onChange={(e) => auditFilter(e.target.value)}
                          >
                            <option value="">All actions</option>
                            {[...new Set(v.audit.map((a) => a.action))].map(
                              (a) => (
                                <option key={a}>{a}</option>
                              ),
                            )}
                          </select>
                        </label>
                        <button
                          type="button"
                          onClick={() => {
                            auditSearch("");
                            auditFilter("");
                          }}
                        >
                          Clear filters
                        </button>
                        <span className="toolbar-count">
                          {auditRows.length} of {v.audit.length} events
                        </span>
                      </form>
                      <div className="grid">
                        <table>
                          <thead>
                            <tr>
                              {["Event", "Time", "Action", "Details"].map(
                                (h) => (
                                  <th key={h}>{h}</th>
                                ),
                              )}
                              <th />
                            </tr>
                          </thead>
                          <tbody>
                            {auditRows.map((a) => (
                              <tr key={a.id}>
                                <td>{a.id}</td>
                                <td>{a.time}</td>
                                <td>{a.action}</td>
                                <td className="audit-detail">{a.details}</td>
                                <td>
                                  <button onClick={() => openAudit(a)}>
                                    Open event {a.id}
                                  </button>
                                </td>
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      </div>
                      {!auditRows.length && (
                        <p>No events match these filters.</p>
                      )}
                      <small>Newest first · UTC · last 100 events</small>
                    </>
                  )}
                </>
              )
            )}
          {page === "Settings" && (
            <>
              <div className="panel">
                <div className="panel-head">
                  <div>
                    <h2>Appearance</h2>
                    <p>Theme for this device.</p>
                  </div>
                </div>
                <div className="segmented" role="group" aria-label="Theme">
                  <button
                    aria-pressed={!dark}
                    onClick={() => chooseTheme(false)}
                  >
                    Light
                  </button>
                  <button
                    aria-pressed={dark}
                    onClick={() => chooseTheme(true)}
                  >
                    Dark
                  </button>
                </div>
              </div>
              {info && (
                <div className="panel">
                  <div className="panel-head">
                    <div>
                      <h2>About and updates</h2>
                      <p>
                        Manual update verification and
                        diagnostics. No data leaves this device.
                      </p>
                    </div>
                  </div>
                  <About info={info} task={task} />
                </div>
              )}
            </>
          )}
          </fieldset>
          {wizard && v && (
            <div
              className="modal"
              role="dialog"
              aria-modal="true"
              aria-label="Import records"
            >
              <div className="modal-card">
                <div className="modal-head">
                  <h2>Import records</h2>
                  <button onClick={() => openWizard(false)}>
                    Close import
                  </button>
                </div>
                <ImportPanel
                  payout={v.payout}
                  ar={v.receivable}
                  request={request}
                  id={id}
                  task={task}
                  money={money}
                  done={async (last) => {
                    compare(undefined);
                    if (last) {
                      openWizard(false);
                      await enter(id);
                    } else await refresh();
                  }}
                />
              </div>
            </div>
          )}
          {configProject && (
            <div
              className="modal"
              role="dialog"
              aria-modal="true"
              aria-label="Project settings"
            >
              <div className="modal-card narrow">
                <div className="modal-head">
                  <h2>Project settings</h2>
                  <button onClick={() => openConfig(undefined)}>
                    Close project settings
                  </button>
                </div>
                <form
                  key={configProject.id}
                  onSubmit={(e) => {
                    const fields = form(e);
                    void task(async () => {
                      await request("settings", {
                        id: configProject.id,
                        ...fields,
                        archived: !!fields.archived,
                      });
                      if (configProject.id === id) await refresh(configProject.id);
                      await library();
                      openConfig(undefined);
                      status("Project settings saved.");
                    });
                  }}
                >
                  <div className="form-grid">
                    <label>
                      Name
                      <input
                        required
                        name="name"
                        defaultValue={configProject.name}
                      />
                    </label>
                    <label>
                      Start
                      <input
                        type="date"
                        required
                        name="start"
                        defaultValue={configProject.start}
                      />
                    </label>
                    <label>
                      End
                      <input
                        type="date"
                        required
                        name="end"
                        defaultValue={configProject.end}
                      />
                    </label>
                    <label>
                      <input
                        type="checkbox"
                        name="archived"
                        defaultChecked={
                          configProject.id === id && !!v?.archived
                        }
                      />{" "}
                      Archive
                    </label>
                  </div>
                  <div className="form-actions">
                    <button className="primary">Save project</button>
                  </div>
                </form>
              </div>
            </div>
          )}
          {createOpen && (
            <div
              className="modal"
              role="dialog"
              aria-modal="true"
              aria-label="Create local project"
            >
              <div className="modal-card narrow">
                <div className="modal-head">
                  <h2>Create local project</h2>
                  <button onClick={() => openCreate(false)}>
                    Close create project
                  </button>
                </div>
                <form
                  onSubmit={(e) => {
                    const values = form(e);
                    void task(async () => {
                      const key = await request<string>("create", values);
                      openCreate(false);
                      await library();
                      await enter(key);
                    });
                  }}
                >
                  <div className="form-grid">
                    {[
                      ["name", "Project name"],
                      ["entity", "Legal entity"],
                      ["account", "Bank account label"],
                      ["start", "Period start"],
                      ["end", "Period end"],
                    ].map(([k, label], i) => (
                      <label key={k}>
                        {label}
                        <input
                          required
                          type={i > 2 ? "date" : "text"}
                          name={k}
                        />
                      </label>
                    ))}
                  </div>
                  <div className="form-actions">
                    <button className="primary">Create project</button>
                  </div>
                </form>
              </div>
            </div>
          )}
          {evidenceOpen && v && (
            <aside
              className="drawer evidence"
              role="dialog"
              aria-label="Evidence"
            >
              <div className="drawer-head">
                <h2>Evidence</h2>
                <button onClick={() => evidenceView(false)}>
                  Close evidence
                </button>
              </div>
              <Evidence
                ar={v.receivable}
                id={id}
                run={v.run}
                task={task}
                money={money}
              />
            </aside>
          )}
          {helpDrawer && (
            <aside className="drawer wide" role="dialog" aria-label="Help">
              <div className="drawer-head">
                <h2>Help</h2>
                <button onClick={() => openHelp(false)}>Close help</button>
              </div>
              <p className="row-sub">
                Offline walkthrough of a month-end reconciliation.
              </p>
              <Guide />
            </aside>
          )}
          {auditPick && (
            <aside
              className="drawer"
              role="dialog"
              aria-label="Decision details"
            >
              <div className="drawer-head">
                <h2>
                  {auditPick.action} · event {auditPick.id}
                </h2>
                <button onClick={() => openAudit(undefined)}>
                  Close details
                </button>
              </div>
              <p className="row-sub">{auditPick.time} · UTC</p>
              <pre>
                {JSON.stringify(JSON.parse(auditPick.details), null, 2)}
              </pre>
              <button
                onClick={() => {
                  openAudit(undefined);
                  evidenceView(true);
                }}
              >
                Open evidence
              </button>
            </aside>
          )}
          {reverseOpen && v && (
            <aside
              className="drawer"
              role="dialog"
              aria-label="Reverse a decision"
            >
              <div className="drawer-head">
                <h2>Reverse a decision</h2>
                <button onClick={() => openReverse(false)}>
                  Close reversal
                </button>
              </div>
              <p className="row-sub">
                Reversing any decision in a split reverses every link in that
                split. Check decision IDs and scope in Evidence first.
              </p>
              <p className="hint">
                <b>Find the ID.</b> Open Evidence → Decisions and reversals.
                Each decision shows its ID, run and records. Reversals add a
                linked reversing entry; the original allocation stays on file.
              </p>
              {v.archived || v.closed ? (
                <p>Reopen this project and run to reverse a decision.</p>
              ) : (
                <Reversal
                  key={`${id}-${v.audit[0]?.id}`}
                  preview={(decision) =>
                    request("reversal_preview", { id, decision })
                  }
                  task={task}
                  commit={(data) => commit("reverse", data)}
                />
              )}
            </aside>
          )}
        </section>
      </main>
      </div>
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
