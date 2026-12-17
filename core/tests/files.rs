use arithfold_core::studio::Studio;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::json;
use std::io::{Cursor, Write};
fn workbook(formula: bool) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
    let mut file = |name: &str, data: &str| {
        z.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(data.as_bytes()).unwrap();
    };
    file(
        "xl/workbook.xml",
        r#"<workbook xmlns:r="urn:r"><sheets><sheet name="Notes" r:id="a"/><sheet name="Ledger" r:id="b"/></sheets></workbook>"#,
    );
    file(
        "xl/_rels/workbook.xml.rels",
        r#"<Relationships><Relationship Id="a" Target="worksheets/sheet1.xml"/><Relationship Id="b" Target="/xl/worksheets/sheet2.xml"/></Relationships>"#,
    );
    file(
        "xl/worksheets/sheet1.xml",
        "<worksheet><sheetData/></worksheet>",
    );
    file(
        "xl/sharedStrings.xml",
        "<sst><si><t>currency</t></si><si><t>USD</t></si></sst>",
    );
    file(
        "xl/worksheets/sheet2.xml",
        &format!(
            r#"<worksheet><sheetData><row r="2"><c r="A2" t="inlineStr"><is><t>date</t></is></c><c r="B2" t="s"><v>0</v></c><c r="C2" t="inlineStr"><is><t>amount</t></is></c></row><row r="5"><c r="A5" t="inlineStr"><is><t>2026-01-02</t></is></c><c r="B5" t="s"><v>1</v></c><c r="C5">{}<v>90071992547409.93</v></c></row></sheetData></worksheet>"#,
            if formula { "<f>2+2</f>" } else { "" }
        ),
    );
    z.finish().unwrap().into_inner()
}
#[test]
fn workbook_with_symlink_is_rejected_before_preview_or_import() {
    let dir = std::env::temp_dir().join(format!("af-linked-xlsx-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    let mut archive = zip::ZipWriter::new_append(Cursor::new(workbook(false))).unwrap();
    archive
        .add_symlink(
            "alias",
            "xl/workbook.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    let bytes = STANDARD.encode(archive.finish().unwrap().into_inner());
    let view = || s.execute(json!({"op":"view","id":id})).unwrap();
    let before = view();
    for op in ["detect", "inspect", "import"] {
        let error = s.execute(json!({"op":op,"name":"linked.xlsx","base64":bytes,"id":id,"sheet":"Ledger","side":"L","sign":1,"header":2})).unwrap_err();
        assert!(error.to_string().contains("linked"), "{op}: {error}");
    }
    assert_eq!(view(), before);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn exact_workbook_and_legacy_tsv() {
    let dir = std::env::temp_dir().join(format!("af-files-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    let mut input = json!({"op":"detect","name":"lines.xlsx","base64":STANDARD.encode(workbook(false)),"id":id,"sheet":"Ledger","side":"L","sign":1,"header":2});
    let d = s.execute(input.clone()).unwrap();
    assert_eq!(d["sheets"], json!(["Notes", "Ledger"]));
    assert_eq!(d["header"], 2);
    input["op"] = json!("import");
    let parsed = s.execute(input.clone()).unwrap();
    assert_eq!(parsed["sample"][0]["amount"], "9007199254740993");
    assert_eq!(parsed["sample"][0]["line"], 5);
    input["base64"] = json!(STANDARD.encode(workbook(true)));
    assert!(s
        .execute(input)
        .unwrap_err()
        .to_string()
        .contains("Formula"));
    let tsv = b"title\nPosted\tCurrency\tValue\tnote\n31/01/2026\tEUR\t1.000,75\tcaf\xe9";
    let mut q = json!({"op":"detect","name":"a.tsv","base64":STANDARD.encode(tsv),"id":id});
    let d = s.execute(q.clone()).unwrap();
    assert_eq!(d["delimiter"], "tab");
    assert_eq!(d["columns"]["date"], "posted");
    assert_eq!(d["encoding"], "windows-1252");
    q = json!({"op":"import","id":id,"name":"a.tsv","base64":STANDARD.encode(tsv),"header":2,"delimiter":"tab","point":",","encoding":d["encoding"],"columns":d["columns"],"dates":"DMY","side":"B","sign":-1});
    let r = s.execute(q).unwrap();
    assert_eq!(r["sample"][0]["amount"], "-100075");
    assert_eq!(r["sample"][0]["day"], "2026-01-31");
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn reuse_mapping_never_reuses_authority() {
    let dir = std::env::temp_dir().join(format!("af-presets-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    let mut q = json!({"op":"import","id":id,"name":"legacy.tsv","data":"posted\tvalue\tccy\tref\n30/01/2026\t2,50\tEUR\tOLD","columns":{"amount":"value","date":"posted","currency":"ccy"},"delimiter":"tab","point":",","dates":"DMY","sign":-1,"side":"L","namespace":"trusted","opening":true});
    s.execute(q.clone()).unwrap();
    let presets = s.execute(json!({"op":"presets","id":id})).unwrap();
    let config = &presets[0];
    assert_eq!(config["delimiter"], "tab");
    assert_eq!(config["columns"]["amount"], "value");
    for k in ["sign", "namespace", "opening", "data", "side"] {
        assert!(config.get(k).is_none());
    }
    q["op"] = json!("inspect");
    q["data"] = json!("posted\tvalue\tccy\tref\n31/01/2026\t2,50\tEUR\tNEW");
    q["preset"] = config["source"].clone();
    let result = s.execute(q.clone()).unwrap();
    assert_eq!(result["sample"][0]["amount"], "-250");
    assert_eq!(result["missing"], json!(["note", "original"]));
    q["columns"]["amount"] = json!("missing");
    assert!(s.execute(q).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn adapter_only_suggests_non_authoritative_columns() {
    let dir = std::env::temp_dir().join(format!("af-adapter-{}", std::process::id()));
    let s = Studio::new(&dir).unwrap();
    let id = s.execute(json!({"op":"demo"})).unwrap();
    let result=s.execute(json!({"op":"detect","id":id,"name":"provider.csv","data":"Booking date,ISO currency,Net movement,Payment code\n2026-01-01,USD,10,A"})).unwrap();
    assert_eq!(
        result["columns"],
        json!({"date":"booking date","currency":"iso currency","amount":"net movement","ref":"payment code"})
    );
    assert!(result.get("namespace").is_none());
    std::fs::remove_dir_all(dir).unwrap();
}
