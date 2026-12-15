import { Roles } from "./Roles";
import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";

type Detection = {
  sheets: string[];
  encoding: string;
  header?: number;
  columns?: Record<string, string>;
  delimiter?: string;
};
type Source = { id: string; name: string; base64: string; sheet: string };
type Preset = Omit<Detection, "sheets"> & {
  source: number;
  name: string;
  point: string;
  dates: string;
};
type Preview = {
  missing: string[];
  valid: number;
  issues: number;
  headers: string[];
  sample: {
    line: number;
    day: string;
    ref: string;
    party?: string | null;
    currency: string;
    amount: string;
    error?: string;
  }[];
};
type Props = {
  ar: boolean | null;
  payout: boolean;
  request: <T>(op: string, params: Record<string, unknown>) => Promise<T>;
  id: string;
  task: (work: () => Promise<void>) => Promise<void>;
  done: (last: boolean) => Promise<void>;
  money: (n: string, c: string) => string;
};
const fields = [
  "date",
  "currency",
  "amount",
  "debit",
  "credit",
  "ref",
  "note",
  "original",
  "party",
];
function encode(file: File) {
  return new Promise<string>((resolve, reject) => {
    const r = new FileReader();
    r.onerror = () => reject(r.error);
    r.onload = () => resolve(String(r.result).split(",")[1]);
    r.readAsDataURL(file);
  });
}
export function ImportPanel({
  ar,
  payout,
  id,
  task,
  done,
  money,
  request,
}: Props) {
  const [queue, setQueue] = useState<File[]>([]),
    [source, setSource] = useState<Source>(),
    [detect, suggest] = useState<Detection>(),
    [presets, options] = useState<Preset[]>([]),
    [chosen, choose] = useState<Preset>(),
    [ready, stage] = useState<{
      payload: Record<string, unknown>;
      preview: Preview;
    }>();
  async function load(files: File[], sheet = "") {
    stage(undefined);
    setSource(undefined);
    choose(undefined);
    suggest(undefined);
    setQueue(files);
    if (!files.length) return;
    const file = files[0];
    if (file.size > 33554432) throw Error("Maximum 32 MiB per file");
    const data = { id, name: file.name, base64: await encode(file), sheet };
    const hints = await invoke<Detection>("execute", {
      request: { ...data, op: "detect" },
    });
    data.sheet = sheet || hints.sheets[0] || "";
    const prior = await invoke<Preset[]>("execute", {
      request: { op: "presets", id },
    });
    options(
      prior.filter((p) => (p.encoding === "xlsx") === Boolean(data.sheet)),
    );
    setSource(data);
    suggest(hints);
  }
  return (
    <>
      <ol className="steps" aria-label="Import steps">
        <li data-state={source ? "done" : "active"}>Choose file</li>
        <li data-state={ready ? "done" : source ? "active" : "todo"}>
          Map columns
        </li>
        <li data-state={ready ? "active" : "todo"}>Preview and import</li>
      </ol>
      <div className="panel">
        <div className="panel-head">
          <div>
            <h2>
              {ar === null
                ? "Choose bank, receivables or payout sources"
                : payout
                  ? "Sales, fees, refunds and deposits"
                  : ar
                    ? "Invoices, payments and credit notes"
                    : "Bank statements and ledger entries"}
            </h2>
            {(ar === null || payout) && (
              <p>
                For payouts, map the batch ID to Reference on every source.
                Normalize all four roles to positive amounts.
              </p>
            )}
            {ar !== false && (
              <p>
                The first import sets the workflow for this project. For
                receivables, use positive amounts after sign conversion.
                Payments and credit notes reduce invoices; no automatic posting.
              </p>
            )}
          </div>
        </div>
        <label className="dropzone">
          <b>Queue CSV, TSV or XLSX</b>
          <span>
            Select one or more files. Maximum 32 MiB per file. Files stay on
            this device.
          </span>
          <input
            type="file"
            multiple
            accept=".csv,.tsv,.xlsx"
            onChange={(e) => {
              const files = Array.from(e.target.files ?? []);
              e.target.value = "";
              void task(() => load(files));
            }}
          />
        </label>
      </div>
      {queue.length > 0 && (
        <div className="row queue-head">
          <h2>
            {queue[0].name} · {queue.length} remaining
          </h2>
          <button onClick={() => task(() => load(queue.slice(1)))}>
            Skip file
          </button>
        </div>
      )}
      {source && detect && (
        <div className="panel">
          <div className="panel-head">
            <div>
              <h2>Column mapping</h2>
              <p>
                Check the detected fields, then preview the parsed rows before
                any record is written.
              </p>
            </div>
          </div>
          <div className="form-grid mapping-tools">
            {detect.sheets.length > 0 && (
              <label>
                Worksheet
                <select
                  value={source.sheet}
                  onChange={(e) => void task(() => load(queue, e.target.value))}
                >
                  {detect.sheets.map((n) => (
                    <option key={n}>{n}</option>
                  ))}
                </select>
              </label>
            )}
            <label>
              Reuse approved mapping
              <select
                name="preset"
                value={chosen?.source ?? ""}
                onChange={(e) => {
                  stage(undefined);
                  choose(
                    presets.find((p) => p.source === Number(e.target.value)),
                  );
                }}
              >
                <option value="">Detected headers</option>
                {presets.map((p) => (
                  <option value={p.source} key={p.source}>
                    File {p.source} · {p.name}
                  </option>
                ))}
              </select>
            </label>
          </div>
          {chosen && (
            <p className="note">
              Verify the suggested fields. Confirm source, sign, identifier
              trust and opening status separately. A saved preset never sets
              them for you.
            </p>
          )}
          <form
            className="mapping-form"
            key={source.name + source.sheet + (chosen?.source ?? "")}
            onChange={() => stage(undefined)}
            onSubmit={(e) => {
              e.preventDefault();
              const q = Object.fromEntries(
                new FormData(e.currentTarget),
              ) as Record<string, string>;
              const payload = {
                ...source,
                preset: chosen?.source,
                side: q.side,
                sign: Number(q.sign),
                namespace: q.namespace,
                opening: !!q.opening,
                asOf: q.opening ? q.asOf : undefined,
                dates: q.dates,
                point: q.point,
                delimiter: q.delimiter ?? ",",
                encoding: q.encoding ?? "xlsx",
                header: Number(q.header),
                columns: Object.fromEntries(
                  fields.map((k) => [k, q["col" + k]]),
                ),
              };
              void task(async () => {
                stage(undefined);
                const preview = await request<Preview>("inspect", payload);
                stage({ preview, payload });
              });
            }}
          >
            <fieldset className="form-section">
              <legend>Source</legend>
              <div className="form-grid">
                <label>
                  Source
                  <select name="side" required defaultValue="">
                    <option disabled value="">
                      Choose side
                    </option>
                    <Roles payout={payout} ar={ar} />
                  </select>
                </label>
                <label>
                  Perspective
                  <select name="sign" required defaultValue="">
                    <option value="" disabled>
                      Choose direction
                    </option>
                    <option value="1">Keep · debit positive</option>
                    <option value="-1">Invert · credit positive</option>
                  </select>
                </label>
                <label>
                  Header row
                  <input
                    required
                    name="header"
                    type="number"
                    min="1"
                    max="200001"
                    defaultValue={chosen?.header ?? detect.header ?? 1}
                  />
                </label>
                <label>
                  Date format
                  <select
                    required
                    name="dates"
                    defaultValue={chosen?.dates ?? ""}
                  >
                    <option value="" disabled>
                      Choose date format
                    </option>
                    <option value="ISO">YYYY-MM-DD</option>
                    <option value="DMY">DD/MM/YYYY</option>
                    <option value="MDY">MM/DD/YYYY</option>
                    <option value="Excel1900">Excel serial · 1900</option>
                  </select>
                </label>
                {!source.sheet && (
                  <>
                    <label>
                      Encoding
                      <select
                        name="encoding"
                        defaultValue={chosen?.encoding ?? detect.encoding}
                      >
                        <option value="utf-8">UTF-8</option>
                        <option value="windows-1252">Windows-1252</option>
                      </select>
                    </label>
                    <label>
                      Separator
                      <select
                        name="delimiter"
                        defaultValue={chosen?.delimiter ?? detect.delimiter}
                      >
                        <option>,</option>
                        <option>;</option>
                        <option>tab</option>
                      </select>
                    </label>
                  </>
                )}
                <label>
                  Decimal
                  <select name="point" defaultValue={chosen?.point ?? "."}>
                    <option>.</option>
                    <option>,</option>
                  </select>
                </label>
                <label>
                  Trusted ID namespace
                  <input name="namespace" placeholder="Blank = review only" />
                </label>
                <label>
                  <input type="checkbox" name="opening" />
                  Opening items
                </label>
                <label>
                  Opening as of (defaults to period start)
                  <input name="asOf" type="date" />
                </label>
              </div>
            </fieldset>
            <details open>
              <summary>Verify column mapping</summary>
              <div className="mapping-grid">
                {fields.map((k) => (
                  <label key={k}>
                    {k === "party" ? "Counterparty" : k}
                    <input
                      name={"col" + k}
                      required
                      defaultValue={(chosen ?? detect).columns?.[k] ?? k}
                    />
                  </label>
                ))}
              </div>
            </details>
            <div className="form-actions">
              <button className="primary">Preview file</button>
            </div>
          </form>
        </div>
      )}
      {ready && (
        <div className="panel">
          <div className="panel-head">
            <div>
              <h2>
                Preview · {ready.preview.valid} valid · {ready.preview.issues}{" "}
                quarantined
              </h2>
              <p>First 20 parsed rows. Nothing is imported yet.</p>
            </div>
          </div>
          <p className="note">Headers: {ready.preview.headers.join(" · ")}</p>
          {ready.preview.missing.length > 0 && (
            <p className="note">
              Optional fields not mapped: {ready.preview.missing.join(", ")}
            </p>
          )}
          <pre>
            {ready.preview.sample
              .map(
                (r) =>
                  `${r.line}  ${r.error || `${r.day}  ${r.ref}  ${r.party ?? ""}  ${r.currency} ${money(r.amount, r.currency)}`}`,
              )
              .join("\n")}
          </pre>
          <div className="form-actions">
            <button
              className="primary"
              disabled={!ready.preview.valid}
              onClick={() =>
                task(async () => {
                  await request("import", ready.payload);
                  stage(undefined);
                  await done(queue.length === 1);
                  if (queue.length > 1) await load(queue.slice(1));
                })
              }
            >
              Approve mapping and import
            </button>
          </div>
        </div>
      )}
    </>
  );
}
