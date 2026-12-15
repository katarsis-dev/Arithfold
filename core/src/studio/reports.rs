use super::*;
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};
use std::io::{Cursor, Write};

impl Studio {
    pub fn save_report(&self, v: &Value, path: &Path, cancel: impl Fn() -> bool) -> Result<()> {
        let format = text(v, "format")?;
        if path.exists() || cancel() {
            return Err("Cancelled or destination exists".into());
        }
        if path.extension().and_then(|ext| ext.to_str()) != Some(format) {
            return Err("Use the selected file extension".into());
        }
        let db = self.open(text(v, "id")?)?;
        let data = if v["snapshot"].is_null() && format == "csv" {
            export(&db)?
        } else {
            let mut q = v.clone();
            q["op"] = json!("render");
            closing::report(&db, &q)?
        };
        let csv = data.as_str().ok_or("No report data")?.as_bytes();
        if csv::Reader::from_reader(csv)
            .records()
            .next()
            .transpose()?
            .is_none()
        {
            return Err("No records match these filters".into());
        }
        let bytes = match format {
            "csv" => csv.to_vec(),
            "xlsx" => workbook(csv, &cancel)?,
            "pdf" => printable(csv, &cancel)?,
            _ => return Err("Invalid report format".into()),
        };
        recovery::publish_file(path, &bytes, &cancel)?;
        audit(
            &db,
            "report saved",
            json!({"snapshot":v["snapshot"],"format":format,"currency":v["currency"],"side":v["side"],"open":v["open"],"sha256":digest(&bytes)}),
        )
    }
}
// Inline strings keep identifiers and signed minor units exact even above 2^53.
fn workbook(csv: &[u8], cancel: &impl Fn() -> bool) -> Result<Vec<u8>> {
    use zip::{write::SimpleFileOptions, ZipWriter};
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    let opts = SimpleFileOptions::default();
    for (name, xml) in [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
        ),
        (
            "xl/workbook.xml",
            r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Reconciliation" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
        ),
        (
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
        ),
    ] {
        archive.start_file(name, opts)?;
        archive.write_all(xml.as_bytes())?;
    }
    archive.start_file("xl/worksheets/sheet1.xml", opts)?;
    archive.write_all(br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" state="frozen"/></sheetView></sheetViews><cols><col min="1" max="30" width="32" customWidth="1"/></cols><sheetData>"#)?;
    for (i, record) in csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(csv)
        .records()
        .enumerate()
    {
        if cancel() {
            return Err("Cancelled".into());
        }
        let row = i + 1;
        if row > 1048576 {
            return Err("Excel row limit exceeded; narrow filters".into());
        }
        write!(archive, r#"<row r="{row}">"#)?;
        for (col, s) in record?.iter().enumerate() {
            if s.encode_utf16().count() > 32767
                || s.chars().any(|c| {
                    matches!(c, '\u{fffe}' | '\u{ffff}')
                        || (c < ' ' && !matches!(c, '\n' | '\r' | '\t'))
                })
            {
                return Err("Unsupported spreadsheet text; use CSV".into());
            }
            let mut addr = String::new();
            let mut index = col + 1;
            while index > 0 {
                index -= 1;
                addr.insert(0, char::from(b'A' + (index % 26) as u8));
                index /= 26;
            }
            let val = s
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('\r', "&#13;");
            write!(
                archive,
                r#"<c r="{addr}{row}" t="inlineStr"><is><t xml:space="preserve">{val}</t></is></c>"#
            )?;
        }
        archive.write_all(b"</row>")?;
    }
    archive.write_all(b"</sheetData></worksheet>")?;
    Ok(archive.finish()?.into_inner())
}

fn printable(csv: &[u8], cancel: &impl Fn() -> bool) -> Result<Vec<u8>> {
    const PER_PAGE: usize = 29;
    let mut input = csv::Reader::from_reader(csv);
    let first = input.records().next().ok_or("Empty report")??;
    let count = first[23].parse::<usize>()?;
    let detail_pages = count.div_ceil(PER_PAGE);
    let mut controls = Vec::new();
    for row in csv::Reader::from_reader(csv).records() {
        if cancel() {
            return Err("Cancelled".into());
        }
        let row = row?;
        if !row[26].is_empty() {
            controls.push(format!(
                "{:<5} {:>28} {:>28} {:>28} {:>28}",
                &row[3], &row[26], &row[27], &row[28], &row[29]
            ));
        }
    }
    let pages = detail_pages + controls.len().div_ceil(PER_PAGE);
    let mut pdf = Pdf::new();
    let tree = Ref::new(2);
    let font = Ref::new(3);
    let face = Name(b"F1");
    pdf.catalog(Ref::new(1)).pages(tree);
    pdf.type1_font(font).base_font(Name(b"Courier"));
    let ids: Vec<_> = (0..pages).map(|i| Ref::new(4 + 2 * i as i32)).collect();
    pdf.pages(tree)
        .kids(ids.iter().copied())
        .count(pages as i32);
    let mut reader = csv::Reader::from_reader(csv);
    let mut records = reader.records();
    for (i, id) in ids.into_iter().enumerate() {
        if cancel() {
            return Err("Cancelled".into());
        }
        let stream = Ref::new(5 + 2 * i as i32);
        let mut page = pdf.page(id);
        page.media_box(Rect::new(0., 0., 842., 595.))
            .parent(tree)
            .contents(stream);
        page.resources().fonts().pair(face, font);
        page.finish();
        let mut content = Content::new();
        let mut line = |y: f32, size: f32, t: &str| {
            content
                .begin_text()
                .set_font(face, size)
                .next_line(28., y)
                .show(Str(t.as_bytes()))
                .end_text();
        };
        line(
            558.,
            15.,
            &format!(
                "Arithfold   /   Reconciliation   /   Snapshot {}     Run {}     Rule v{}",
                &first[12], &first[13], &first[14]
            ),
        );
        line(536.,10.,&format!("{} through {} incl. carry-forward   |   {} selected   |   currency: {}  source: {}  open only: {}",&first[15],&first[16],count,if first[20].is_empty(){"all"}else{&first[20]},if first[21].is_empty(){"all"}else{&first[21]},&first[22]));
        line(519.,10.,&format!("Snapshot totals: {} outstanding records, {} import issues, {} limited components. Amounts in signed minor units.",&first[17],&first[18],&first[19]));
        if i >= detail_pages {
            line(493.,11.,"Period bank controls / full period for selected currencies, independent of row filters");
            line(
                474.,
                9.,
                &format!(
                    "{:<5} {:>28} {:>28} {:>28} {:>28}",
                    "CCY", "Opening", "Net movements", "Closing", "Difference"
                ),
            );
            for (j, text) in controls
                .iter()
                .skip((i - detail_pages) * PER_PAGE)
                .take(PER_PAGE)
                .enumerate()
            {
                line(457. - j as f32 * 14., 9., text);
            }
        } else {
            let format_row = |f: [&str; 10]| {
                format!(
                    "{:>9}  {:<10}  {:<4} {:>9} {:>8}  {:<3} {:>21} {:>21} {:>21}  {:<9}",
                    f[0], f[1], f[2], f[3], f[4], f[5], f[6], f[7], f[8], f[9]
                )
            };
            line(
                492.,
                9.,
                &format_row([
                    "ID",
                    "Date",
                    "Side",
                    "Source",
                    "Row",
                    "CCY",
                    "Imported",
                    "Allocated",
                    "Outstanding",
                    "Review",
                ]),
            );
            for j in 0..PER_PAGE {
                let Some(record) = records.next() else { break };
                let row = record?;
                let side = format!("{}{}", &row[1], if row[24].is_empty() { "" } else { "*" });
                line(
                    474. - j as f32 * 15.,
                    9.,
                    &format_row([
                        &row[0], &row[2], &side, &row[9], &row[10], &row[3], &row[6], &row[7],
                        &row[8], &row[11],
                    ]),
                );
            }
        }
        line(23.,9.,&format!("Zerolab  /  B bank L ledger I invoice P payment C credit S sale F fee R refund D deposit * Opening    Page {} of {}",i+1,pages));
        pdf.stream(stream, &content.finish());
    }
    Ok(pdf.finish())
}
