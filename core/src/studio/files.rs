use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use roxmltree::Document;
use std::io::{Cursor, Read};
use zip::ZipArchive;

pub(super) struct Input {
    pub raw: Vec<u8>,
    pub data: String,
    pub lines: Vec<usize>,
    pub sheets: Vec<String>,
    pub encoding: String,
}
type Book<'a> = ZipArchive<Cursor<&'a [u8]>>;
fn xml(book: &mut Book, name: &str) -> Result<String> {
    let mut text = String::new();
    book.by_name(name)?
        .take((32 << 20) + 1)
        .read_to_string(&mut text)?;
    if text.len() > 32 << 20 {
        return Err("Worksheet exceeds 32 MiB".into());
    }
    Ok(text)
}
fn rich(n: roxmltree::Node) -> String {
    n.descendants()
        .filter(|e| e.has_tag_name("t"))
        .filter_map(|e| e.text())
        .collect()
}
fn workbook(input: &mut Input, v: &Value, cancel: &impl Fn() -> bool) -> Result<()> {
    let mut z = ZipArchive::new(Cursor::new(input.raw.as_slice()))?;
    if z.len() > 1024 {
        return Err("Too many workbook entries".into());
    }
    let mut total = 0u64;
    let mut has_shared_strings = false;
    for i in 0..z.len() {
        let entry = z.by_index(i)?;
        let name = entry.name()?;
        has_shared_strings |= name == "xl/sharedStrings.xml";
        let name = name.to_lowercase();
        total = total.saturating_add(entry.size());
        if total > 96 << 20
            || entry.enclosed_name().is_none()
            || entry.is_symlink()
            || name.ends_with(".bin")
            || name.contains("externallinks/")
            || entry.encrypted()
        {
            return Err("Unsafe, oversized, linked or encrypted workbook".into());
        }
    }
    let manifest = xml(&mut z, "xl/workbook.xml")?;
    let rels = xml(&mut z, "xl/_rels/workbook.xml.rels")?;
    let doc = Document::parse(&manifest)?;
    let relationships = Document::parse(&rels)?;
    let mut selected = None;
    for sheet in doc.descendants().filter(|e| e.has_tag_name("sheet")) {
        let name = sheet.attribute("name").ok_or("Missing sheet name")?;
        input.sheets.push(name.to_owned());
        if v["sheet"].as_str() == Some(name)
            || (v["op"] == "detect"
                && v["sheet"].as_str().unwrap_or("").is_empty()
                && selected.is_none())
        {
            let id = sheet
                .attributes()
                .find(|a| a.name() == "id")
                .ok_or("Missing relationship")?
                .value();
            let rel = relationships
                .descendants()
                .find(|e| e.attribute("Id") == Some(id))
                .ok_or("Unknown sheet")?;
            if rel.attribute("TargetMode") == Some("External") {
                return Err("External link not allowed".into());
            }
            let target = rel.attribute("Target").ok_or("Unknown worksheet path")?;
            selected = Some(if let Some(path) = target.strip_prefix('/') {
                path.to_owned()
            } else {
                format!("xl/{target}")
            });
        }
    }
    let path = selected.ok_or("Choose a worksheet")?;
    if !path.starts_with("xl/worksheets/") {
        return Err("Not a worksheet".into());
    }
    let mut strings = vec![];
    if has_shared_strings {
        let shared = xml(&mut z, "xl/sharedStrings.xml")?;
        strings = Document::parse(&shared)?
            .descendants()
            .filter(|e| e.has_tag_name("si"))
            .map(rich)
            .collect();
    }
    let sheet = xml(&mut z, &path)?;
    let doc = Document::parse_with_options(
        &sheet,
        roxmltree::ParsingOptions {
            nodes_limit: 2000000,
            ..Default::default()
        },
    )?;
    if doc.descendants().any(|e| e.has_tag_name("f")) {
        return Err("Formula detected; save a values-only copy".into());
    }
    let mut writer = csv::WriterBuilder::new().flexible(true).from_writer(vec![]);
    let mut width = 0;
    let mut size = 0;
    for row in doc.descendants().filter(|e| e.has_tag_name("row")) {
        if cancel() {
            return Err("Cancelled".into());
        }
        let line: usize = row.attribute("r").ok_or("Missing row address")?.parse()?;
        if line <= input.lines.last().copied().unwrap_or(0) || line > 200001 {
            return Err("Invalid row address".into());
        }
        let mut fields = vec![];
        for cell in row.children().filter(|e| e.has_tag_name("c")) {
            let address = cell.attribute("r").ok_or("Missing cell address")?;
            let mut col = 0usize;
            for b in address.bytes().take_while(u8::is_ascii_uppercase) {
                col = col * 26 + usize::from(b - b'A' + 1);
                if col > 128 {
                    return Err("Column limit exceeded".into());
                }
            }
            if col <= fields.len()
                || address.trim_start_matches(|c: char| c.is_ascii_uppercase()) != line.to_string()
            {
                return Err("Invalid cell address".into());
            }
            let raw = cell
                .children()
                .find(|e| e.has_tag_name("v"))
                .and_then(|e| e.text())
                .unwrap_or("");
            let value = match cell.attribute("t").unwrap_or("n") {
                "s" => strings
                    .get(raw.parse::<usize>()?)
                    .ok_or("Unknown shared string")?
                    .clone(),
                "inlineStr" => rich(cell),
                "str" | "n" | "d" => raw.to_string(),
                _ => return Err("Unsupported workbook cell; use values only".into()),
            };
            size += value.len() + col - fields.len();
            if size > 64 << 20 || value.len() > 32767 {
                return Err("Expanded cell budget exceeded".into());
            }
            fields.resize(col - 1, String::new());
            fields.push(value);
        }
        if fields.is_empty() {
            continue;
        }
        if line == v["header"].as_u64().unwrap_or(1) as usize {
            width = fields.len()
        }
        if fields.len() < width {
            fields.resize(width, String::new());
        }
        writer.write_record(fields)?;
        input.lines.push(line);
    }
    input.data = String::from_utf8(writer.into_inner()?)?;
    input.encoding = "xlsx".into();
    Ok(())
}
pub(super) fn decode(v: &Value) -> Result<Input> {
    decode_with(v, &|| false)
}
pub(super) fn decode_with(v: &Value, cancel: &impl Fn() -> bool) -> Result<Input> {
    let raw = if let Some(s) = v["base64"].as_str() {
        if s.len() > 45_000_000 {
            return Err("Oversized input".into());
        }
        STANDARD.decode(s)?
    } else {
        v["data"]
            .as_str()
            .ok_or("Missing file")?
            .as_bytes()
            .to_vec()
    };
    if raw.is_empty() || raw.len() > 32 << 20 {
        return Err("Choose 1 byte to 32 MiB".into());
    }
    let mut input = Input {
        raw,
        data: String::new(),
        lines: vec![],
        sheets: vec![],
        encoding: "utf-8".into(),
    };
    if text(v, "name")?.to_lowercase().ends_with(".xlsx") {
        workbook(&mut input, v, cancel)?;
    } else if v["encoding"] == "windows-1252"
        || (v["op"] == "detect" && std::str::from_utf8(&input.raw).is_err())
    {
        let (decoded, errors) = encoding_rs::WINDOWS_1252.decode_without_bom_handling(&input.raw);
        if errors {
            return Err("Invalid Windows-1252".into());
        }
        input.encoding = "windows-1252".into();
        input.data = decoded.into_owned();
    } else {
        input.data = std::str::from_utf8(&input.raw)?.to_owned()
    }
    Ok(input)
}
type HeaderAdapter = fn(&str) -> Option<&'static str>;
fn standard(h: &str) -> Option<&'static str> {
    Some(match h {
        "date" | "posted" | "tanggal" => "date",
        "currency" | "ccy" | "mata uang" => "currency",
        "value" | "amount" | "jumlah" => "amount",
        "reference" | "ref" | "id" => "ref",
        "note" | "description" | "memo" => "note",
        "debit" => "debit",
        "credit" => "credit",
        "original" => "original",
        "counterparty" | "party" | "payee" | "payer" => "party",
        _ => return None,
    })
}
fn settlement_headers(h: &str) -> Option<&'static str> {
    Some(match h {
        "booking date" => "date",
        "iso currency" => "currency",
        "net movement" => "amount",
        "payment code" => "ref",
        _ => return None,
    })
}
const ADAPTERS: &[HeaderAdapter] = &[standard, settlement_headers];
pub(super) fn detect(v: &Value) -> Result<Value> {
    let input = decode(v)?;
    let mut best = 0;
    let mut result = json!({"sheets":input.sheets,"encoding":input.encoding});
    for (sep, label) in [(b',', ","), (b';', ";"), (b'\t', "tab")] {
        if !input.sheets.is_empty() && sep != b',' {
            continue;
        }
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .delimiter(sep)
            .from_reader(input.data.as_bytes());
        for (i, row) in reader.records().take(25).enumerate() {
            let row = row?;
            let mut cols = serde_json::Map::new();
            for value in &row {
                let h = value.trim().to_lowercase();
                let Some(key) = ADAPTERS.iter().find_map(|adapt| adapt(&h)) else {
                    continue;
                };
                cols.insert(key.to_owned(), json!(h));
            }
            if cols.len() > best {
                best = cols.len();
                result["columns"] = Value::Object(cols);
                result["delimiter"] = json!(label);
                result["header"] = json!(input.lines.get(i).copied().unwrap_or(i + 1));
            }
        }
    }
    Ok(result)
}
pub(super) fn presets(db: &Connection) -> Result<Value> {
    let mut list = vec![];
    let mut stmt = db.prepare("select id,name,config from sources order by id desc")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let cfg: Value = serde_json::from_str(&row.get::<_, String>(2)?)?;
        let separator = if cfg["delimiter"] == "\t" {
            json!("tab")
        } else {
            cfg["delimiter"].clone()
        };
        list.push(json!({"source":row.get::<_,i64>(0)?,"name":row.get::<_,String>(1)?,"columns":cfg["columns"],"header":cfg["header"],"dates":cfg["dates"],"point":cfg["point"],"encoding":cfg["encoding"],"delimiter":separator}));
    }
    Ok(Value::Array(list))
}
