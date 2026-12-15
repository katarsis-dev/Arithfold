use arithfold_core::studio::Studio;
use serde_json::json;
use std::{fs, io::Read};
#[test]
fn scoped_exports() {
    let dir = std::env::temp_dir().join(format!("af-report-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let studio = Studio::new(&dir).unwrap();
    let id = studio.execute(json!({"op":"demo"})).unwrap();
    let mut raw = String::from("date,currency,amount,ref,note\n");
    for i in 0..75 {
        raw.push_str(&format!("2026-01-10,EUR,90071992547409.93,A{i},=2+2\n"))
    }
    studio
        .execute(json!({"op":"import","id":id,"name":"new.csv","side":"L","sign":1,"data":raw}))
        .unwrap();
    studio.execute(json!({"op":"statement","id":id,"currency":"EUR","opening":"100.01","closing":"100","reason":"External proof"})).unwrap();
    for op in ["run", "finalize"] {
        studio
            .execute(json!({"op":op,"id":id,"run":1,"reason":"checked"}))
            .unwrap();
    }
    let mut q =
        json!({"op":"snapshot","id":id,"snapshot":1,"currency":"EUR","side":"L","open":true});
    let preview = studio.execute(q.clone()).unwrap();
    assert_eq!(preview["rows"].as_array().unwrap().len(), 75);
    assert_eq!(preview["meta"]["selected"], 75);
    for fmt in ["csv", "xlsx", "pdf"] {
        q["format"] = json!(fmt);
        let path = dir.join(format!("report.{fmt}"));
        assert!(studio.save_report(&q, &path, || true).is_err());
        assert!(!path.exists());
        studio.save_report(&q, &path, || false).unwrap();
        assert!(studio.save_report(&q, &path, || false).is_err());
    }
    let csv = fs::read_to_string(dir.join("report.csv")).unwrap();
    assert_eq!(csv.lines().count(), 76);
    assert!(csv.contains("'=2+2"));
    assert!(!csv.contains("USD"));
    assert!(csv.contains("period_bank_difference_minor"));
    assert_eq!(csv.matches(",10001,0,10000,1").count(), 1);
    assert!(
        String::from_utf8_lossy(&fs::read(dir.join("report.pdf")).unwrap())
            .contains("Period bank controls")
    );
    let mut zip = zip::ZipArchive::new(fs::File::open(dir.join("report.xlsx")).unwrap()).unwrap();
    let mut sheet = String::new();
    zip.by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    let doc = roxmltree::Document::parse(&sheet).unwrap();
    assert_eq!(
        doc.descendants().filter(|n| n.has_tag_name("row")).count(),
        76
    );
    assert!(!doc.descendants().any(|n| n.has_tag_name("f")));
    assert!(sheet.contains("9007199254740993"));
    assert!(sheet.contains("AD2"));
    assert!(fs::read(dir.join("report.pdf"))
        .unwrap()
        .starts_with(b"%PDF"));
    if std::env::var_os("AF_KEEP_REPORT").is_some() {
        println!("{}", dir.display())
    } else {
        fs::remove_dir_all(dir).unwrap()
    }
}
