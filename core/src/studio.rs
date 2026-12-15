use crate::{
    bank::{self, Policy, Row, Side, State, Workflow},
    money,
};
use chrono::{Datelike, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

mod closing;
mod combinations;
mod composition;
mod evidence;
mod files;
mod fx;
mod payout;
mod recovery;
mod replay;
mod reports;
mod review;
mod statements;
pub struct Studio {
    root: PathBuf,
}
fn text<'a>(input: &'a Value, k: &str) -> Result<&'a str> {
    input[k]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 512)
        .ok_or_else(|| format!("Missing or invalid {k}").into())
}
fn number(v: &Value, k: &str) -> Result<i64> {
    v[k].as_i64()
        .filter(|n| *n > 0)
        .ok_or_else(|| format!("Invalid {k}").into())
}
fn date(s: &str) -> Result<NaiveDate> {
    let d = NaiveDate::parse_from_str(s, "%Y-%m-%d")?;
    if d.to_string() != s {
        return Err("Use YYYY-MM-DD".into());
    }
    Ok(d)
}
fn audit(db: &Connection, action: &str, data: Value) -> Result<()> {
    db.execute(
        "insert into audit(action,details) values(?,?)",
        params![action, data.to_string()],
    )?;
    Ok(())
}
fn stale(db: &Connection) -> Result<()> {
    db.execute(
        "insert or ignore into stale select id from runs order by id desc limit 1",
        [],
    )?;
    Ok(())
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn policy(v: &Value) -> Result<Policy> {
    let flag = |key: &str, default: bool| match v.get(key) {
        None => Ok(default),
        Some(x) => x.as_bool().ok_or("Expected a boolean rule flag"),
    };
    let weighted = match v.get("weighted") {
        None | Some(Value::Null) => None,
        Some(w) => {
            if w.as_object().map(|o| o.len()) != Some(6) {
                return Err("Choose four weights, a score threshold and a currency".into());
            }
            let point = |key: &str| {
                w[key]
                    .as_u64()
                    .filter(|n| *n <= 100)
                    .map(|n| n as u8)
                    .ok_or("Use whole points from 0 to 100")
            };
            let currency = text(w, "currency")?;
            money::precision(currency)?;
            let weights = bank::Weights {
                currency: currency.as_bytes().try_into()?,
                identifier: point("identifier")?,
                party: point("party")?,
                amount: point("amount")?,
                date: point("date")?,
                minimum: point("minimum")?,
            };
            if weights.minimum == 0
                || [
                    weights.identifier,
                    weights.party,
                    weights.date,
                    weights.amount,
                ]
                .into_iter()
                .map(u16::from)
                .sum::<u16>()
                    != 100
            {
                return Err("Weights must total 100 and minimum must be 1–100".into());
            }
            Some(weights)
        }
    };
    let fee = match v.get("fee") {
        None | Some(Value::Null) => None,
        Some(fee) => {
            if fee.as_object().map(|o| o.len()) != Some(2)
                || weighted.is_some()
                || v["auto"] != false
            {
                return Err("Use a review-only payout fee rule".into());
            }
            let currency = text(fee, "currency")?;
            money::precision(currency)?;
            let n = text(fee, "minor")?;
            let minor = n.parse::<i64>()?;
            if minor <= 0 || !n.bytes().all(|c| c.is_ascii_digit()) {
                return Err("Use positive fee minor units".into());
            }
            Some(bank::Fee {
                currency: currency.as_bytes().try_into()?,
                minor,
            })
        }
    };
    let scope = if let Some(c) = v.get("conditions") {
        let currency = text(c, "currency")?;
        money::precision(currency)?;
        if c.as_object().is_none_or(|obj| {
            obj.keys()
                .any(|k| !matches!(k.as_str(), "currency" | "minimum_minor"))
        }) || fee.is_some()
            || weighted.is_some_and(|w| w.currency != currency.as_bytes())
            || v["auto"] != false
        {
            return Err("Conditions require a manual rule with one currency".into());
        }
        let raw = if c.get("minimum_minor").is_some() {
            text(c, "minimum_minor")?
        } else {
            "0"
        };
        if !raw.bytes().all(|n| n.is_ascii_digit()) {
            return Err("Use a nonnegative minimum in minor units".into());
        }
        Some(bank::Scope {
            currency: currency.as_bytes().try_into()?,
            minimum: raw.parse::<i64>()? as u64,
        })
    } else {
        None
    };
    let mut p = Policy {
        scope,
        steps: None,
        fee,
        weighted,
        auto: v["auto"].as_bool().ok_or("Choose automatic policy")?,
        reference: flag("reference", true)?,
        movement: flag("movement", true)?,
        text: flag("text", false)?,
        unicode_note: match v.get("noteTransform") {
            None => false,
            Some(t)
                if t == "unicode-alnum-v1"
                    && v["text"] == true
                    && v["auto"] == false
                    && fee.is_none() =>
            {
                true
            }
            _ => return Err("Choose a supported note transform with manual note review".into()),
        },
        days: match v.get("days") {
            None => 0,
            Some(n) => n
                .as_u64()
                .and_then(|d| u32::try_from(d).ok())
                .ok_or("Use whole nonnegative calendar days")?,
        },
        tolerance: match v.get("tolerance") {
            None => 0,
            Some(n) if n.as_u64() == Some(0) => 0, // original bank policy
            Some(n) => n
                .as_str()
                .filter(|s| s.bytes().all(|c| c.is_ascii_digit()))
                .and_then(|s| s.parse::<u64>().ok())
                .ok_or("Use whole nonnegative minor units")?,
        },
    };
    if weighted.is_some() && (p.auto || p.reference || p.movement || p.text) {
        return Err(
            "Weighted review cannot be combined with automatic posting or exact keys".into(),
        );
    }
    if weighted.is_none() && !p.reference && !p.movement && !p.text {
        return Err("Choose at least one candidate key".into());
    }
    if p.auto && (!p.reference || !p.movement) {
        return Err(
            "Automatic confirmation requires reference and amount/date conflict checks".into(),
        );
    }
    if let Some(list) = v.get("steps") {
        let mut enabled = if p.fee.is_some() {
            vec!["reference", "fee"]
        } else if p.weighted.is_some() {
            vec!["weighted"]
        } else {
            [
                ("reference", p.reference),
                ("money", p.movement),
                ("text", p.text),
            ]
            .into_iter()
            .filter_map(|(k, on)| on.then_some(k))
            .collect()
        };
        let steps = list
            .as_array()
            .filter(|s| s.len() == enabled.len())
            .ok_or("Include each enabled step exactly once")?;
        let mut order = [""; 3];
        for (slot, key) in order.iter_mut().zip(steps) {
            let i = enabled
                .iter()
                .position(|s| key == s)
                .ok_or("Unknown or repeated rule step")?;
            *slot = enabled.remove(i);
        }
        p.steps = Some(order);
    }
    Ok(p)
}
fn publish(db: &Connection, p: Policy) -> Result<()> {
    if p.weighted.is_some() && !matches!(workflow(db)?, Some(Workflow::Bank | Workflow::Receivable))
    {
        return Err("Import bank or receivables records before publishing weighted review".into());
    }
    let mut v = json!({"auto":p.auto,"engine":"rust-bank-1","days":p.days,"tolerance":p.tolerance.to_string(),"text":p.text,"reference":p.reference,"movement":p.movement});
    if p.unicode_note {
        v["noteTransform"] = json!("unicode-alnum-v1");
    }
    if let Some(order) = p.steps {
        v["steps"] = json!(order
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>());
    }
    if let Some(scope) = p.scope {
        if !matches!(workflow(db)?, Some(Workflow::Bank | Workflow::Receivable)) {
            return Err("Import bank or receivables records before scoping a rule".into());
        }
        v["conditions"] = json!({"currency":std::str::from_utf8(&scope.currency)?,"minimum_minor":scope.minimum.to_string()});
    }
    if let Some(fee) = p.fee {
        if workflow(db)? != Some(Workflow::Payout) {
            return Err("Fee checks require a payout project".into());
        }
        v["fee"] =
            json!({"currency":std::str::from_utf8(&fee.currency)?,"minor":fee.minor.to_string()});
    }
    if let Some(w) = p.weighted {
        v["weighted"] = json!({"currency":std::str::from_utf8(&w.currency)?,"minimum":w.minimum,"amount":w.amount,"date":w.date,"party":w.party,"identifier":w.identifier});
    }
    store_policy(db, v)
}
fn store_policy(db: &Connection, v: Value) -> Result<()> {
    db.execute("insert into rules(config) values(?)", [v.to_string()])?;
    let id = db.last_insert_rowid();
    stale(db)?;
    audit(db, "publish", json!({"version":id,"config":v}))
}
impl Studio {
    pub fn new(root: &Path) -> Result<Self> {
        fs::create_dir_all(root)?;
        Ok(Self {
            root: root.canonicalize()?,
        })
    }
    fn open(&self, id: &str) -> Result<Connection> {
        if id.len() != 32 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("Invalid project ID".into());
        }
        let file = self.root.join(format!("{id}.af"));
        if file.is_symlink() {
            return Err("Links are not projects".into());
        }
        let mut db =
            Connection::open_with_flags(&file, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        db.execute_batch("pragma trusted_schema=off; pragma foreign_keys=on;")?;
        recovery::ensure_current(&mut db, &file)?;
        Ok(db)
    }
    fn create(&self, v: &Value, demo: bool) -> Result<Value> {
        let ar = demo && v["workflow"] == "ar";
        let payout = demo && v["workflow"] == "payout";
        let (name, entity, account, start, end) = if payout {
            (
                "Payouts · Synthetic",
                "Zerolab Demo",
                "Store",
                "2026-01-01",
                "2026-01-31",
            )
        } else if ar {
            (
                "Receivables · Synthetic",
                "Zerolab Demo",
                "Trade receivables",
                "2026-01-01",
                "2026-01-31",
            )
        } else if demo {
            (
                "January close · Synthetic",
                "Zerolab Demo",
                "Operating",
                "2026-01-01",
                "2026-01-31",
            )
        } else {
            (
                text(v, "name")?,
                text(v, "entity")?,
                text(v, "account")?,
                text(v, "start")?,
                text(v, "end")?,
            )
        };
        if date(start)? > date(end)? {
            return Err("Invalid period".into());
        }
        let id: String = Connection::open_in_memory()?.query_row(
            "select lower(hex(randomblob(16)))",
            [],
            |r| r.get(0),
        )?;
        let file = self.root.join(format!("{id}.af"));
        let mut opts = fs::OpenOptions::new();
        opts.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        drop(opts.open(&file)?);
        let mut db = Connection::open(file)?;
        let tx = db.transaction()?;
        tx.execute_batch(include_str!("schema.sql"))?;
        tx.execute(
            "insert into project(name,entity,account,start,end) values(?,?,?,?,?)",
            params![name, entity, account, start, end],
        )?;
        audit(&tx, "create", json!([name, entity, account, start, end]))?;
        publish(
            &tx,
            Policy {
                auto: demo && !ar && !payout,
                ..Policy::default()
            },
        )?;
        if demo {
            for (side, body) in if payout {
                vec![
                    ("S", "1000,A,Sales\n1000,B,Sales"),
                    ("F", "25,A,Fee\n25,B,Fee"),
                    ("R", "50,A,Refund\n50,B,Refund"),
                    ("D", "925,A,Deposit\n924,B,Deposit"),
                ]
            } else if ar {
                vec![
                    ("I", "100,INV-7,Invoice"),
                    ("P", "60,INV-7,First receipt\n40,INV-7,Final receipt"),
                ]
            } else {
                vec![
                    (
                        "B",
                        "100,A,Inbound transfer\n-25,B,Service fee\n10,C,Deposit",
                    ),
                    (
                        "L",
                        "100,A,Customer receipt\n-25,B,Charge one\n-25,B,Charge two",
                    ),
                ]
            } {
                let mut data = String::from("date,currency,amount,ref,note\n");
                for line in body.lines() {
                    data.push_str(&format!("2026-01-02,USD,{line}\n"));
                }
                ingest(
                    &tx,
                    &json!({"side":side,"name":format!("{side}.csv"),"data":data,"namespace":"demo","sign":1}),
                    true,
                    &|| false,
                    &|_, _| {},
                )?;
            }
        }
        tx.commit()?;
        Ok(json!(id))
    }
    pub fn execute(&self, v: Value) -> Result<Value> {
        self.execute_with(v, || false)
    }
    pub fn execute_with(&self, v: Value, cancel: impl Fn() -> bool) -> Result<Value> {
        self.execute_observed(v, cancel, |_, _| {})
    }
    pub fn execute_observed(
        &self,
        v: Value,
        cancel: impl Fn() -> bool,
        progress: impl Fn(&'static str, usize),
    ) -> Result<Value> {
        let op = text(&v, "op")?;
        match op {
            "list" => {
                let mut projects = vec![];
                for e in fs::read_dir(&self.root)? {
                    let path = e?.path();
                    if path.extension().and_then(|s| s.to_str()) != Some("af") {
                        continue;
                    }
                    let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
                        continue;
                    };
                    if id.len() != 32 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
                        continue;
                    }
                    let summary = (|| -> Result<Value> {
                        if path.is_symlink() || !path.is_file() {
                            return Err("Not a project file".into());
                        }
                        let db = Connection::open_with_flags(
                            &path,
                            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
                        )?;
                        db.execute_batch("pragma trusted_schema=off;")?;
                        if !matches!(
                            db.query_row("pragma user_version", [], |r| r.get::<_, i32>(0))?,
                            1 | 2
                        ) {
                            return Err("Unsupported schema".into());
                        }
                        Ok(db.query_row("select name,account,start,end from project",[],|r|Ok(json!({"id":id,"name":r.get::<_,String>(0)?,"account":r.get::<_,String>(1)?,"start":r.get::<_,String>(2)?,"end":r.get::<_,String>(3)?})))?)
                    })();
                    projects.push(summary.unwrap_or_else(
                        |_| json!({"id":id,"name":"Unavailable project","unavailable":true}),
                    ));
                }
                projects.sort_by_key(|v| v["name"].to_string());
                return Ok(json!(projects));
            }
            "create" | "demo" => return self.create(&v, op == "demo"),
            _ => (),
        }
        let mut db = self.open(text(&v, "id")?)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let archived: bool = tx.query_row("select archived from project", [], |r| r.get(0))?;
        if archived
            && !matches!(
                op,
                "view"
                    | "page"
                    | "export"
                    | "settings"
                    | "delete"
                    | "history"
                    | "record"
                    | "issue"
                    | "issues"
                    | "groups"
                    | "graph"
                    | "replay"
                    | "decisions"
                    | "queue"
                    | "snapshot"
                    | "snapshot_csv"
            )
        {
            return Err("Unarchive this project to make changes".into());
        }
        if matches!(
            op,
            "reverse"
                | "payout_confirm"
                | "fx_confirm"
                | "review"
                | "allocate"
                | "correct"
                | "statement"
        ) {
            let current: i64 = tx.query_row(
                "select coalesce(max(id),0) from runs where id not in (select run from stale)",
                [],
                |r| r.get(0),
            )?;
            if closing::closed(&tx, current)? {
                return Err("Reopen the finalized run or start a new run first".into());
            }
        }
        let result = match op {
            "finalize" | "reopen" => closing::change(&tx, &v, &cancel)?,
            "snapshot" | "snapshot_csv" => closing::report(&tx, &v)?,
            "delete" => {
                let name: String = tx.query_row("select name from project", [], |r| r.get(0))?;
                if !archived || text(&v, "confirm")? != name || cancel() {
                    return Err("Archive first, then confirm the exact project name".into());
                }
                tx.commit()?;
                drop(db);
                fs::remove_file(self.root.join(format!("{}.af", text(&v, "id")?)))?;
                return Ok(Value::Null);
            }
            "statement" if workflow(&tx)?.is_some_and(|w| w != Workflow::Bank) => {
                return Err("Statements require a bank project".into())
            }
            "statement" => statements::record(&tx, &v)?,
            "settings" => {
                let (name, start, end) = (text(&v, "name")?, text(&v, "start")?, text(&v, "end")?);
                let archive = v["archived"].as_bool().ok_or("Choose archive status")?;
                if date(start)? > date(end)? {
                    return Err("Invalid period".into());
                }
                let changed: bool = tx.query_row(
                    "select start<>? or end<>? from project",
                    [start, end],
                    |r| r.get(0),
                )?;
                if changed {
                    stale(&tx)?;
                }
                tx.execute(
                    "update project set name=?,start=?,end=?,archived=?",
                    params![name, start, end, archive],
                )?;
                audit(&tx, "settings", json!([name, start, end, archive]))?;
                Value::Null
            }
            "view" | "page" => view(&tx, &v)?,
            "detect" => files::detect(&v)?,
            "presets" => files::presets(&tx)?,
            "correct" => review::correct(&tx, &v)?,
            "record" | "issue" => review::inspect(&tx, &v)?,
            "combinations" if workflow(&tx)? == Some(Workflow::Payout) => {
                return Err("Review the complete payout batch".into())
            }
            "combinations" => combinations::search(&tx, &v, &cancel, &progress)?,
            "graph" => evidence::graph(&tx, &v, &cancel)?,
            "groups" | "issues" | "decisions" => evidence::page(&tx, &v)?,
            "review" => review::record(&tx, &v)?,
            "queue" => review::queue(&tx, &v)?,
            "preview" | "run" => run(&tx, op == "run", v.get("draft"), &cancel, &progress)?,
            "replay" => replay::compare(&tx, &v, &cancel, &progress)?,
            "revert" => {
                let prior = number(&v, "version")?;
                let config: String = tx.query_row(
                    "select config from rules where id=? and id<(select max(id) from rules)",
                    [prior],
                    |r| r.get(0),
                )?;
                composition::publish_config(&tx, &serde_json::from_str(&config)?)?;
                audit(&tx, "revert", json!({"fromVersion":prior}))?;
                Value::Null
            }
            "inspect" | "import" => ingest(&tx, &v, op == "import", &cancel, &progress)?,
            "publish" => {
                composition::publish_config(&tx, &v)?;
                Value::Null
            }
            "reversal_preview" => reversal_preview(&tx, &v)?,
            "fx_preview" | "fx_confirm" => fx::apply(&tx, &v)?,
            "payout_preview" | "payout_confirm" => payout::apply(&tx, &v, &cancel)?,
            "allocate" if workflow(&tx)? == Some(Workflow::Payout) => {
                return Err("Review the complete payout batch".into())
            }
            "allocate" | "reverse" => decide(&tx, op, &v)?,
            "export" => export(&tx)?,
            _ => return Err("Unknown operation".into()),
        };
        if cancel() {
            return Err("Cancelled; no changes saved".into());
        }
        tx.commit()?;
        Ok(result)
    }
}
fn ingest(
    db: &Connection,
    v: &Value,
    commit: bool,
    cancel: &impl Fn() -> bool,
    progress: &impl Fn(&'static str, usize),
) -> Result<Value> {
    progress("Reading source", 0);
    let input = files::decode_with(v, cancel)?;
    let header = v["header"].as_u64().unwrap_or(1) as usize;
    if !(1..=200001).contains(&header) {
        return Err("Invalid header".into());
    }
    let skip = if input.lines.is_empty() {
        header - 1
    } else {
        input
            .lines
            .iter()
            .position(|&n| n == header)
            .ok_or("Header row missing")?
    };
    let dates = v["dates"].as_str().unwrap_or("ISO");
    let side = text(v, "side")?;
    let role = Side::parse(side)?;
    if let Some(existing) = workflow(db)? {
        if existing != role.workflow() {
            return Err("Use a separate project for each workflow".into());
        }
    }
    let sign = v["sign"].as_i64().ok_or("Specify sign")?;
    let point = match v["point"].as_str().unwrap_or(".") {
        "." => '.',
        "," => ',',
        _ => return Err("Invalid decimal separator".into()),
    };
    let delimiter = match v["delimiter"].as_str().unwrap_or(",") {
        "," => b',',
        ";" => b';',
        "tab" => b'\t',
        _ => return Err("Invalid delimiter".into()),
    };
    let name = text(v, "name")?;
    let namespace = v["namespace"].as_str().unwrap_or("").trim();
    let opening = v["opening"].as_bool().unwrap_or(false);
    let as_of = if opening {
        let start: String = db.query_row("select start from project", [], |r| r.get(0))?;
        let day = date(
            v["asOf"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(&start),
        )?;
        if day > date(&start)? {
            return Err("Opening date must not follow the period start".into());
        }
        Some(day.to_string())
    } else {
        None
    };
    let hash = digest(&input.raw);
    if db.query_row("select count(*) from sources where hash=?", [&hash], |r| {
        r.get::<_, i64>(0)
    })? != 0
    {
        return Err("File already imported".into());
    }
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .delimiter(if input.sheets.is_empty() {
            delimiter
        } else {
            b','
        })
        .flexible(true)
        .from_reader(input.data.as_bytes());
    let mut records = reader.records().skip(skip);
    let headers: Vec<_> = records
        .next()
        .ok_or("Header not found")??
        .iter()
        .map(|s| s.trim().to_lowercase())
        .collect();
    if headers.len() > 128
        || headers.iter().any(String::is_empty)
        || headers
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len()
            != headers.len()
    {
        return Err("Require distinct column names".into());
    }
    let columns = [
        "date", "currency", "amount", "debit", "credit", "ref", "note", "original", "party",
    ]
    .map(|k| v["columns"][k].as_str().unwrap_or(k).trim().to_lowercase());
    if columns
        .iter()
        .collect::<std::collections::HashSet<_>>()
        .len()
        != columns.len()
        || (!namespace.is_empty()
            && matches!(
                columns[5].as_str(),
                "memo"
                    | "note"
                    | "description"
                    | "narrative"
                    | "counterparty"
                    | "party"
                    | "payee"
                    | "payer"
            ))
    {
        return Err("Use distinct fields and a dedicated identifier".into());
    }
    let indices = columns
        .each_ref()
        .map(|k| headers.iter().position(|h| h == k));
    if indices[0].is_none() || indices[1].is_none() || indices[2..5].iter().all(Option::is_none) {
        return Err("Map date, currency and either amount or debit/credit before importing".into());
    }
    let mut missing: Vec<_> = ["ref", "note", "original"]
        .into_iter()
        .zip(&indices[5..])
        .filter_map(|(key, index)| index.is_none().then_some(key))
        .collect();
    if indices[8].is_none() && v["columns"].get("party").is_some() {
        missing.push("party")
    }
    if !v["preset"].is_null()
        && !db
            .prepare("select 1 from sources where id=?")?
            .exists([number(v, "preset")?])?
    {
        return Err("Unknown mapping preset".into());
    }
    let config = json!({"side":side,"sign":sign,"namespace":namespace,"opening":opening,"asOf":as_of,"point":point,"delimiter":delimiter as char,"columns":v["columns"],"preset":v["preset"],"parser":"table-2","sheet":v["sheet"],"header":header,"encoding":input.encoding,"dates":dates});
    if commit {
        db.execute(
            "insert into sources(name,hash,config,data) values(?,?,?,?)",
            params![name, hash, config.to_string(), &input.raw],
        )?;
    }
    let source = db.last_insert_rowid();
    let mut errors = 0;
    let mut valid = 0;
    let mut preview = vec![];
    // Freeze overlap checks before insertion: preview and commit see identical history.
    let mut blocked = db
        .prepare("select distinct ref from records where side=? and ref<>'' and (opening or ?)")?
        .query_map(params![side, opening], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<std::collections::HashSet<_>>>()?;
    for (i, record) in records.enumerate() {
        if i % 1024 == 0 {
            progress("Validating rows", i)
        }
        if i % 128 == 0 && cancel() {
            return Err("Cancelled".into());
        }
        if i >= 200000 {
            return Err("Row budget exceeded".into());
        }
        let row = record?;
        let line = input
            .lines
            .get(skip + 1 + i)
            .copied()
            .unwrap_or(i + header + 1);
        let [day, cur, amt, d, c, reference, note, original, party] =
            indices.map(|idx| idx.and_then(|k| row.get(k)).unwrap_or("").trim());
        let cur = cur.to_uppercase();
        let parsed = (|| -> Result<(i64, Option<i64>, String)> {
            if row.len() != headers.len() || row.iter().any(|s| s.len() > 32767 || s.contains('\0'))
            {
                return Err("Invalid row width or length".into());
            }
            let normalized = match dates {
                "DMY" => NaiveDate::parse_from_str(day, "%d/%m/%Y")?,
                "MDY" => NaiveDate::parse_from_str(day, "%m/%d/%Y")?,
                "ISO" => date(day)?,
                "Excel1900" => {
                    let serial = day.parse::<u64>()?;
                    if serial == 0 || serial == 60 || serial > 2958465 {
                        return Err("Invalid Excel serial date".into());
                    }
                    date("1899-12-31")?
                        .checked_add_days(chrono::Days::new(if serial > 60 {
                            serial - 1
                        } else {
                            serial
                        }))
                        .ok_or("Invalid date")?
                }
                _ => return Err("Choose a date format".into()),
            }
            .to_string();
            let n = money::movement(amt, d, c, &cur, point, sign)?;
            if role.workflow() != Workflow::Bank && n <= 0 {
                return Err("Use positive normalized amounts for settlement records".into());
            }
            if opening && reference.is_empty() {
                return Err("Opening requires original ID".into());
            }
            let orig = if opening && !original.is_empty() {
                let value = sign * money::minor(original, &cur, point)?;
                if value.signum() != n.signum() || value.abs() < n.abs() {
                    return Err("Invalid opening residual".into());
                }
                Some(value)
            } else {
                None
            };
            Ok((n, orig, normalized))
        })();
        match parsed {
            Ok((amount, orig, day)) => {
                if !reference.is_empty()
                    && (blocked.contains(reference)
                        || (opening && !blocked.insert(reference.to_owned())))
                {
                    return Err(format!("Opening overlap on line {line}").into());
                }
                if commit {
                    db.execute(
                        "insert into records values(NULL,?,?,?,?,?,?,?,?,?,?,?)",
                        params![
                            source, line, side, namespace, opening, day, amount, cur, reference,
                            note, orig
                        ],
                    )?;
                    if indices[8].is_some() {
                        db.execute(
                            "insert into attributes(record,fields) values(?,?)",
                            params![db.last_insert_rowid(), json!({"party":party}).to_string()],
                        )?;
                    }
                }
                valid += 1;
                if preview.len() < 20 {
                    preview.push(json!({"line":line,"day":day,"currency":cur,"amount":amount.to_string(),"ref":reference,"party":indices[8].map(|_|party)}))
                }
            }
            Err(e) => {
                errors += 1;
                if commit {
                    db.execute(
                        "insert into issues values(?,?,?)",
                        params![source, line, e.to_string()],
                    )?;
                }
                if preview.len() < 20 {
                    preview.push(json!({"line":line,"error":e.to_string()}))
                }
            }
        }
    }
    if commit {
        if valid == 0 {
            return Err("No valid rows to commit".into());
        }
        stale(db)?;
        audit(db, "approved import", json!([source, hash, valid, errors]))?;
    }
    Ok(
        json!({"missing":missing,"headers":headers,"valid":valid,"issues":errors,"sample":preview,"hash":hash}),
    )
}
fn allocate(
    db: &Connection,
    run: i64,
    action: &str,
    reason: &str,
    undo: Option<i64>,
    legs: &[(i64, i64)],
) -> Result<i64> {
    db.execute(
        "insert into decisions(run,action,reason,undo) values(?,?,?,?)",
        params![run, action, reason, undo],
    )?;
    let key = db.last_insert_rowid();
    for (id, n) in legs {
        db.execute("insert into allocations values(?,?,?)", params![key, id, n])?;
    }
    audit(
        db,
        action,
        json!({"decision":key,"run":run,"reason":reason,"undo":undo,"legs":legs}),
    )?;
    Ok(key)
}
fn reversal_preview(db: &Connection, v: &Value) -> Result<Value> {
    let key = number(v, "decision")?;
    recovery::verify_splits(db, &|| false)?;
    let group:Option<String>=db.query_row("select details from audit where action='split confirmation' and exists(select 1 from json_each(details,'$.decisions') where value=?)",[key],|r|r.get(0)).optional()?;
    let ids: Vec<i64> = if let Some(details) = group {
        let group: Value = serde_json::from_str(&details)?;
        serde_json::from_value(group["decisions"].clone())?
    } else {
        vec![key]
    };
    let mut records = Vec::new();
    let mut stmt=db.prepare("select l.id,l.side,l.currency,l.residual,sum(a.value),count(*) from json_each(?1) ids join decisions d on d.id=ids.value join allocations a on a.decision=d.id join ledger l on l.id=a.record where d.undo is null and not exists(select 1 from decisions u where u.undo=d.id) group by l.id order by l.id")?;
    let mut rows = stmt.query([serde_json::to_string(&ids)?])?;
    let mut legs = 0usize;
    while let Some(row) = rows.next()? {
        let current: i64 = row.get(3)?;
        let delta: i64 = row.get(4)?;
        legs += row.get::<_, usize>(5)?;
        let after = current.checked_add(delta).ok_or("Reversal overflow")?;
        records.push(json!({"id":row.get::<_,i64>(0)?,"side":row.get::<_,String>(1)?,"currency":row.get::<_,String>(2)?,"before":current.to_string(),"after":after.to_string()}));
    }
    if legs != ids.len() * 2 {
        return Err("Not an active confirmation".into());
    }
    let mut impact = json!({"decisions":ids,"records":records});
    impact["checksum"] = json!(digest(&serde_json::to_vec(&impact)?));
    Ok(impact)
}
fn decide(db: &Connection, op: &str, v: &Value) -> Result<Value> {
    let reason = text(v, "reason")?;
    if op == "reverse" {
        let key = number(v, "decision")?;
        let impact = reversal_preview(db, v)?;
        if v.get("expected").is_some() && v["expected"] != impact["checksum"] {
            return Err("Balances changed. Review the reversal again.".into());
        }
        let ids: Vec<i64> = serde_json::from_value(impact["decisions"].clone())?;
        if ids.len() == 1 {
            return reverse_edge(db, key, reason);
        }
        let mut reversing = Vec::new();
        for id in ids {
            reversing.push(reverse_edge(db, id, reason)?);
        }
        audit(
            db,
            "split reversal",
            json!({"original":impact["decisions"],"decisions":reversing,"reason":reason}),
        )?;
        return Ok(Value::Array(reversing));
    }
    let run = number(v, "run")?;
    let Some(items) = v.get("edges") else {
        return confirm_edge(db, run, reason, v, false);
    };
    let edges = items
        .as_array()
        .filter(|e| e.len() >= 2)
        .ok_or("Provide at least two split edges")?;
    let mut keys = std::collections::HashSet::new();
    let mut neighbors = std::collections::HashMap::<i64, Vec<i64>>::new();
    let mut sign = None;
    for edge in edges {
        let pair = (number(edge, "left")?, number(edge, "right")?);
        let direction = text(edge, "amount")?.parse::<i64>()?.signum();
        if !keys.insert(pair) || sign.replace(direction).is_some_and(|s| s != direction) {
            return Err("Duplicate link or mixed direction".into());
        }
        neighbors.entry(pair.0).or_default().push(pair.1);
        neighbors.entry(pair.1).or_default().push(pair.0);
    }
    let mut pending = vec![number(&edges[0], "left")?];
    while let Some(id) = pending.pop() {
        if let Some(adjacent) = neighbors.remove(&id) {
            pending.extend(adjacent)
        }
    }
    if !neighbors.is_empty() {
        return Err("Separate unrelated groups".into());
    }
    // All edges share the caller's immediate transaction. Each capacity check
    // sees earlier legs, and any failure rolls the whole batch back.
    let mut decisions = Vec::new();
    for edge in edges {
        decisions.push(confirm_edge(db, run, reason, edge, true)?);
    }
    audit(
        db,
        "split confirmation",
        json!({"run":run,"decisions":decisions,"reason":reason}),
    )?;
    Ok(Value::Array(decisions))
}
fn reverse_edge(db: &Connection, key: i64, reason: &str) -> Result<Value> {
    let run:i64=db.query_row("select run from decisions where id=? and undo is null and not exists(select 1 from decisions where undo=?)",[key,key],|r|r.get(0)).optional()?.ok_or("Not an active confirmation")?;
    let mut stmt = db.prepare("select record,-value from allocations where decision=?")?;
    let legs = stmt
        .query_map([key], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    db.execute(
        "insert or ignore into stale select id from runs where id>?",
        [run],
    )?;
    Ok(json!(allocate(
        db,
        run,
        "reverse",
        reason,
        Some(key),
        &legs
    )?))
}
fn confirm_edge(db: &Connection, run: i64, reason: &str, v: &Value, split: bool) -> Result<Value> {
    let a = number(v, "left")?;
    let b = number(v, "right")?;
    let n = text(v, "amount")?.parse::<i64>()?;
    if n==0||n==i64::MIN||!db.query_row("select exists(select 1 from runs where id=? and id=(select max(id) from runs) and id not in (select run from stale))",[run],|r|r.get::<_,bool>(0))?{return Err("Invalid amount or stale run".into())}
    let leg = |id: i64, left_role: bool| -> Result<(String, Workflow)> {
        let (currency,left,role):(String,i64,String)=db.query_row("select currency,residual,side from ledger where id=? and day<=(select end from project)",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        let side = Side::parse(&role)?;
        if side.left() != left_role
            || left.signum() != n.signum()
            || left.unsigned_abs() < n.unsigned_abs()
        {
            return Err("Role, direction or capacity conflict".into());
        }
        Ok((currency, side.workflow()))
    };
    if leg(a, true)? != leg(b, false)? {
        return Err("Currency or workflow conflict".into());
    }
    Ok(json!(allocate(
        db,
        run,
        if split { "split" } else { "confirm" },
        reason,
        None,
        &[(a, n), (b, n)]
    )?))
}
fn workflow(db: &Connection) -> Result<Option<Workflow>> {
    let first: Option<String> = db
        .query_row(
            "select json_extract(config,'$.side') from sources order by id limit 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(code) = first {
        return Ok(Some(Side::parse(&code)?.workflow()));
    }
    if db
        .prepare("select 1 from audit where action='bank statement'")?
        .exists([])?
    {
        return Ok(Some(Workflow::Bank));
    }
    Ok(None)
}
fn view(db: &Connection, v: &Value) -> Result<Value> {
    let (name, account, start, end): (String, String, String, String) =
        db.query_row("select name,account,start,end from project", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?;
    let sort = match v["sort"].as_str().unwrap_or("id") {
        "id" => "id",
        "day" => "day",
        "amount" => "amount",
        "residual" => "residual",
        "ref" => "ref",
        _ => return Err("Invalid sort field".into()),
    };
    let order = if v["descending"] == true {
        "desc"
    } else {
        "asc"
    };
    let optional =
        |key: &str| -> Result<Option<&str>> {
            match v.get(key) {
                None => Ok(None),
                Some(val) => Ok(Some(val.as_str().ok_or("Expected filter text")?.trim())
                    .filter(|s| !s.is_empty())),
            }
        };
    let currency = optional("currency")?;
    if let Some(code) = currency {
        money::precision(code)?;
    }
    let bound = |key: &str| -> Result<Option<i64>> {
        optional(key)?
            .map(|s| {
                Ok(money::minor(
                    s,
                    currency.ok_or("Choose a currency for the amount range")?,
                    '.',
                )?)
            })
            .transpose()
    };
    let (minimum, maximum) = (bound("minimum")?, bound("maximum")?);
    let (from, to) = (optional("fromDate")?, optional("toDate")?);
    for day in [from, to].into_iter().flatten() {
        date(day)?;
    }
    if from.zip(to).is_some_and(|(a, b)| a > b) || minimum.zip(maximum).is_some_and(|(a, b)| a > b)
    {
        return Err("Range start must not exceed its end".into());
    }
    let mut stmt=db.prepare(&format!("select id,side,day,amount,currency,ref,note,residual,rowno,source,opening,original,case when opening then coalesce((select json_extract(config,'$.asOf') from sources where sources.id=ledger.source),'unknown') end from ledger where instr(lower(ref||' '||note),lower(?1))>0 and (?2=0 or residual!=0) and (?4='' or side=?4) and (?5 is null or currency=?5) and (?6 is null or day>=?6) and (?7 is null or day<=?7) and (?8 is null or amount>=?8) and (?9 is null or amount<=?9) order by {sort} {order},id limit 101 offset ?3"))?;
    let offset = v["offset"].as_u64().unwrap_or_default();
    let mut rows=stmt.query_map(params![v["search"].as_str().unwrap_or(""),v["open"].as_bool().unwrap_or(false),offset,v["side"].as_str().unwrap_or(""),currency,from,to,minimum,maximum],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"side":r.get::<_,String>(1)?,"day":r.get::<_,String>(2)?,"amount":r.get::<_,i64>(3)?.to_string(),"currency":r.get::<_,String>(4)?,"ref":r.get::<_,String>(5)?,"note":r.get::<_,String>(6)?,"residual":r.get::<_,i64>(7)?.to_string(),"line":r.get::<_,i64>(8)?,"source":r.get::<_,i64>(9)?,"opening":r.get::<_,bool>(10)?,"historical":r.get::<_,Option<i64>>(11)?.map(|n|n.to_string()),"asOf":r.get::<_,Option<String>>(12)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let archived: bool = db.query_row("select archived from project", [], |r| r.get(0))?;
    let more = rows.len() > 100;
    rows.truncate(100);
    review::annotate(db, &mut rows)?;
    if v["op"] == "page" {
        return Ok(json!({"rows":rows,"more":more}));
    }
    let totals = review::totals(db, false)?;
    let policy: Value = serde_json::from_str(&db.query_row(
        "select config from rules order by id desc limit 1",
        [],
        |r| r.get::<_, String>(0),
    )?)?;
    let mut stmt =
        db.prepare("select id,stamp,action,details from audit order by id desc limit 100")?;
    let audit=stmt.query_map([],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"time":r.get::<_,String>(1)?,"action":r.get::<_,String>(2)?,"details":r.get::<_,String>(3)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let saved_runs = db
        .prepare("select id,rule from runs order by id desc")?
        .query_map([], |r| {
            Ok(json!({"id":r.get::<_,i64>(0)?,"rule":r.get::<_,i64>(1)?}))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let versions = db
        .prepare("select id,config from rules order by id desc")?
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .map(|item| -> Result<Value> {
            let (id, config) = item?;
            Ok(json!({"id":id,"config":serde_json::from_str::<Value>(&config)?}))
        })
        .collect::<Result<Vec<_>>>()?;
    let (count,open,issues,run,auto):(i64,i64,i64,Option<i64>,bool)=db.query_row("select count(*),count(*) filter(where residual!=0),(select count(*) from issues),(select max(id) from runs where id not in (select run from stale)),(select json_extract(config,'$.auto') from rules order by id desc limit 1) from ledger",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
    Ok(
        json!({"name":name,"account":account,"start":start,"end":end,"archived":archived,"count":count,"open":open,"issues":issues,"rows":rows,"audit":audit,"more":more,"run":run,"auto":auto,"policy":policy,"versions":versions,"savedRuns":saved_runs,"receivable":workflow(db)?.map(|w|w==Workflow::Receivable),"payout":workflow(db)?==Some(Workflow::Payout),"totals":totals,"balances":statements::summary(db)?,"openingTotals":review::totals(db,true)?,"closed":closing::closed(db,run.unwrap_or(0))?,"snapshots":closing::list(db)?}),
    )
}
fn score_json(s: &bank::Score) -> Value {
    json!({"identifier":s.identifier,"party":s.party,"date":s.date,"amount":s.amount,"minimum":s.minimum,"total":s.total})
}
fn explain(
    rows: &[Row],
    components: &[bank::Component],
    cancel: &impl Fn() -> bool,
    progress: &impl Fn(&'static str, usize),
) -> Result<([usize; 4], Vec<Value>)> {
    let mut counts = [0usize; 4];
    let mut groups = vec![];
    for (i, c) in components.iter().enumerate() {
        if i % 1024 == 0 {
            progress("Explaining groups", i);
            if cancel() {
                return Err("Cancelled".into());
            }
        }
        let index = match c.state {
            State::Automatic => 0,
            State::Review => 1,
            State::Unmatched => 2,
            State::Limited => 3,
        };
        counts[index] += 1;
        let pairs:Vec<_>=c.pairs.iter().map(|p|{
            let mut pair=json!({"bank":p.bank,"ledger":p.ledger,"proposed":p.proposed.map(|n|n.to_string()),"delta":p.delta.map(|n|n.to_string()),"days":p.days,"reason":p.reason});
            if !p.rules.is_empty(){
                pair["rules"]=json!(p.rules.iter().map(|e|e.version).collect::<Vec<_>>());
                pair["evidence"]=Value::Array(p.rules.iter().map(|e|json!({"version":e.version,"reason":e.reason,"key":e.key,"days":e.days,"tolerance":e.tolerance.to_string(),"proposed":e.proposed.map(|n|n.to_string()),"score":e.score.as_ref().map(score_json)})).collect());
            }
            if let Some(key)=p.matched_by{pair["matchedBy"]=json!(key)}
            if let Some(s)=&p.score{pair["score"]=score_json(s);}
            pair
        }).collect();
        let mut group = json!({"ids":c.ids,"state":(["Automatic","Review","Unmatched","Limited"][index]),"reason":c.reason,"pairs":pairs});
        if !c.applied.is_empty() {
            group["applied"] = json!(c.applied)
        }
        if let Some(proposal) = combinations::proposal(c, rows) {
            group["proposal"] = proposal;
        }
        groups.push(group);
    }
    Ok((counts, groups))
}
fn run(
    db: &Connection,
    save: bool,
    draft: Option<&Value>,
    cancel: &impl Fn() -> bool,
    progress: &impl Fn(&'static str, usize),
) -> Result<Value> {
    let (version, config): (i64, String) = db.query_row(
        "select id,config from rules order by id desc limit 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if save && draft.is_some() {
        return Err("Publish the draft before running".into());
    }
    let rule: Value = serde_json::from_str(&config)?;
    let selected = composition::resolve(db, draft.unwrap_or(&rule))?;
    let blocked = db.query_row("select exists(select 1 from issues)", [], |r| {
        r.get::<_, bool>(0)
    })?;
    let mut stmt=db.prepare("select id,side,amount,residual,day,currency,ref,namespace,note,opening or day<(select start from project) or exists(select 1 from allocations where record=l.id) or exists(select 1 from corrections where record=l.id) or exists(select 1 from reviews where record=l.id and action='reject'),(select json_extract(fields,'$.party') from attributes where record=l.id) from ledger l where day<=(select end from project) order by id")?;
    let mut data = stmt.query([])?;
    let mut rows = Vec::new();
    let mut snapshot = vec![];
    while let Some(r) = data.next()? {
        if cancel() {
            return Err("Cancelled".into());
        }
        let side: String = r.get(1)?;
        let day: String = r.get(4)?;
        let row = Row {
            id: r.get(0)?,
            side: Side::parse(&side)?,
            amount: r.get(2)?,
            residual: r.get(3)?,
            day: date(&day)?.num_days_from_ce(),
            currency: r.get(5)?,
            reference: r.get(6)?,
            namespace: r.get(7)?,
            note: r.get(8)?,
            party: r.get(10)?,
            review: blocked || r.get(9)?,
        };
        if save {
            snapshot.push(json!([
                row.id,
                side,
                row.amount,
                row.residual,
                day,
                row.currency,
                row.reference,
                row.namespace,
                row.note,
                row.review,
                row.party
            ]))
        }
        rows.push(row);
        if rows.len() % 1024 == 0 {
            progress("Reading records", rows.len())
        }
    }
    progress("Matching records", rows.len());
    let components = composition::reconcile(&rows, &selected, cancel)?;
    let conflicts = components
        .iter()
        .filter(|c| c.reason == "rule conflict")
        .count();
    let (counts, mut groups) = explain(&rows, &components, cancel, progress)?;
    if save {
        stale(db)?;
        db.execute(
            "insert into runs(rule,inputs,result) values(?,?,?)",
            params![
                version,
                json!({"scope":closing::scope(db)?,"records":snapshot,"blocked":blocked})
                    .to_string(),
                serde_json::to_string(&groups)?
            ],
        )?;
        let id = db.last_insert_rowid();
        for (i, c) in components.iter().enumerate() {
            if i % 1024 == 0 {
                progress("Saving allocations", i)
            }
            if cancel() {
                return Err("Cancelled".into());
            }
            if let Some(n) = c.allocation {
                let p = &c.pairs[0];
                allocate(
                    db,
                    id,
                    "automatic",
                    c.reason,
                    None,
                    &[(p.bank as i64, n), (p.ledger as i64, n)],
                )?;
            }
        }
        audit(
            db,
            "run",
            json!({"run":id,"version":version,"counts":counts}),
        )?;
    }
    groups.truncate(100);
    for group in &mut groups {
        evidence::bound_group(group, 0)?;
    }
    Ok(
        json!({"automatic":counts[0],"conflicts":conflicts,"review":counts[1],"unmatched":counts[2],"limited":counts[3],"groups":groups,"version":version}),
    )
}
fn protect_cell(s: &mut String) {
    if s.trim_start().starts_with(['=', '+', '-', '@']) || s.starts_with(['\t', '\n', '\r']) {
        s.insert(0, '\'')
    }
}
fn opening_fields(as_of: Option<&str>, original: Option<String>) -> [String; 2] {
    match as_of {
        Some(day) => [day.to_owned(), original.unwrap_or_else(|| "unknown".into())],
        None => [String::new(), String::new()],
    }
}
fn export(db: &Connection) -> Result<Value> {
    let mut csv = csv::Writer::from_writer(Vec::new());
    csv.write_record([
        "id",
        "side",
        "date",
        "currency",
        "ref",
        "note",
        "original_minor",
        "allocated_minor",
        "residual_minor",
        "source",
        "line",
        "opening_as_of",
        "historical_original_minor",
    ])?;
    let mut stmt=db.prepare("select id,side,day,currency,ref,note,amount,amount-residual,residual,source,rowno,case when opening then coalesce((select json_extract(config,'$.asOf') from sources where sources.id=ledger.source),'unknown') end,original from ledger order by id")?;
    let mut data = stmt.query([])?;
    while let Some(row) = data.next()? {
        let mut fields = vec![];
        for i in 0..11 {
            if (1..6).contains(&i) {
                let mut s: String = row.get(i)?;
                protect_cell(&mut s);
                fields.push(s)
            } else {
                fields.push(row.get::<_, i64>(i)?.to_string())
            }
        }
        let as_of: Option<String> = row.get(11)?;
        fields.extend(opening_fields(
            as_of.as_deref(),
            row.get::<_, Option<i64>>(12)?.map(|n| n.to_string()),
        ));
        csv.write_record(fields)?;
    }
    let bytes = csv.into_inner()?;
    audit(
        db,
        "export generated",
        json!({"sha256":digest(&bytes),"scope":"all records"}),
    )?;
    Ok(Value::String(String::from_utf8(bytes)?))
}
