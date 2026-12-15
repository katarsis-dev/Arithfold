use arithfold_core::trust;
use serde_json::{json, Value};
use std::io::Read;
const UPDATE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/UPDATE.pub"));
const VERSION: &str = env!("CARGO_PKG_VERSION");
fn key(data: &[u8]) -> Result<&[u8; 32], String> {
    data.try_into()
        .map_err(|_| "No owner verification key configured for this build".into())
}
fn read(path: &std::path::Path) -> Result<String, String> {
    let mut doc = String::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(16385).read_to_string(&mut doc))
        .map_err(|_| "Cannot read signed file")?;
    Ok(doc)
}
pub async fn handle(op: &str) -> Result<Value, String> {
    let platform = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
    if op == "verify_update" {
        let public = key(UPDATE)?;
        let Some(manifest) = rfd::AsyncFileDialog::new()
            .add_filter("Signed manifest", &["afmanifest"])
            .pick_file()
            .await
        else {
            return Ok(Value::Null);
        };
        let Some(artifact) = rfd::AsyncFileDialog::new()
            .add_filter("Arithfold installer", &["msi", "exe", "deb", "AppImage"])
            .pick_file()
            .await
        else {
            return Ok(Value::Null);
        };
        return tauri::async_runtime::spawn_blocking(move || {
            trust::verify_update(
                &read(manifest.path())?,
                public,
                VERSION,
                &platform,
                artifact.path(),
            )
            .map_err(str::to_owned)
        })
        .await
        .map_err(|e| e.to_string())?;
    }
    Ok(json!({"version":VERSION,"platform":platform,"updates":!UPDATE.is_empty()}))
}
