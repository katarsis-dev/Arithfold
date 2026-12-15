//! Offline verification only. Update signing secrets are never inputs to the desktop.
use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::{Signature, VerifyingKey};
use semver::Version;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};
type Result<T> = std::result::Result<T, &'static str>;
pub fn envelope(payload: &Value, signature: &[u8; 64]) -> String {
    json!({"payload":payload,"signature":STANDARD.encode(signature)}).to_string()
}
fn check(public: &[u8; 32], signature: &Value, message: &[u8]) -> Result<()> {
    let key = VerifyingKey::from_bytes(public).map_err(|_| "Invalid public key")?;
    let bytes = STANDARD
        .decode(signature.as_str().ok_or("Missing signature")?)
        .map_err(|_| "Invalid signature encoding")?;
    let sig = Signature::from_slice(&bytes).map_err(|_| "Invalid signature size")?;
    key.verify_strict(message, &sig)
        .map_err(|_| "Signature verification failed")
}
fn signed(doc: &str, key: &[u8; 32], kind: &str) -> Result<Value> {
    if doc.len() > 16384 {
        return Err("Oversized signed document");
    }
    let mut value: Value = serde_json::from_str(doc).map_err(|_| "Malformed signed document")?;
    value.sort_all_objects();
    let canonical = serde_json::to_vec(&value).map_err(|_| "Malformed signed document")?;
    if value.as_object().map(|m| m.len()) != Some(2)
        || canonical.as_slice() != doc.trim().as_bytes()
    {
        return Err("Expected canonical signed document");
    }
    let payload = value["payload"].take();
    check(key, &value["signature"], payload.to_string().as_bytes())?;
    if payload["product"] != "Arithfold" || payload["type"] != kind {
        return Err("Wrong product or signature purpose");
    }
    Ok(payload)
}
pub fn checksum(path: &Path) -> Result<String> {
    let mut file = File::open(path).map_err(|_| "Cannot read installer")?;
    let mut hash = Sha256::new();
    let mut block = [0u8; 65536];
    loop {
        let n = file.read(&mut block).map_err(|_| "Installer read failed")?;
        if n == 0 {
            break;
        }
        hash.update(&block[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}
pub fn artifact_message(hash: &str) -> String {
    format!("Arithfold installer SHA256:{hash}")
}
pub fn verify_update(
    doc: &str,
    key: &[u8; 32],
    current: &str,
    platform: &str,
    path: &Path,
) -> Result<Value> {
    let p = signed(doc, key, "update-v1")?;
    let next = Version::parse(p["version"].as_str().ok_or("Missing version")?)
        .map_err(|_| "Invalid update version")?;
    let installed = Version::parse(current).map_err(|_| "Invalid installed version")?;
    if next.cmp_precedence(&installed).is_le()
        || next.major > 1
        || !next.pre.is_empty()
        || p["schema"] != 2
        || p["platform"] != platform
    {
        return Err("Wrong platform, version or schema");
    }
    if path.file_name().and_then(|s| s.to_str()) != p["file"].as_str()
        || !path.is_file()
        || path.is_symlink()
    {
        return Err("Installer name or type mismatch");
    }
    let hash = checksum(path)?;
    if p["sha256"] != hash {
        return Err("Installer checksum mismatch");
    }
    check(
        key,
        &p["artifactSignature"],
        artifact_message(&hash).as_bytes(),
    )?;
    Ok(p)
}
