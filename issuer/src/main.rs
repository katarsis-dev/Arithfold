//! Standalone offline update signer. Never bundle this executable with Arithfold.
use arithfold_core::trust::{artifact_message, checksum, envelope};
use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{json, Value};
use std::{fs, io::Write, path::Path};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn write_new(path: &str, data: &[u8]) -> Result<()> {
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(path)?;
    file.write_all(data)?;
    file.sync_all()?;
    Ok(())
}
fn load(path: &str) -> Result<SigningKey> {
    let bytes = fs::read(path)?;
    Ok(SigningKey::from_bytes(bytes.as_slice().try_into()?))
}
fn sign(key: &SigningKey, mut data: Value) -> String {
    data.sort_all_objects();
    envelope(&data, &key.sign(data.to_string().as_bytes()).to_bytes())
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["generate", private, public] => {
            let mut seed = [0; 32];
            getrandom::fill(&mut seed).map_err(|_| "OS randomness unavailable")?;
            let key = SigningKey::from_bytes(&seed);
            write_new(private, &seed)?;
            write_new(public, key.verifying_key().as_bytes())
        }
        ["update", private, version, platform, path, out] => {
            let key = load(private)?;
            let artifact = Path::new(path);
            let name = artifact
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or("Missing installer name")?;
            let hash = checksum(artifact)?;
            let signature = key.sign(artifact_message(&hash).as_bytes());
            let signed = sign(
                &key,
                json!({"type":"update-v1","product":"Arithfold","version":version,"platform":platform,"schema":2,"file":name,"sha256":hash,"artifactSignature":STANDARD.encode(signature.to_bytes())}),
            );
            write_new(out, signed.as_bytes())
        }
        _ => {
            Err("generate PRIVATE PUBLIC | update PRIVATE VERSION PLATFORM INSTALLER OUTPUT".into())
        }
    }
}
