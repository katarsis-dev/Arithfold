fn main() {
    let name = "ARITHFOLD_UPDATE_PUBLIC";
    println!("cargo:rerun-if-env-changed={name}");
    let public = if let Some(file) = std::env::var_os(name) {
        let path = std::path::PathBuf::from(file);
        assert_eq!(
            path.extension().and_then(|s| s.to_str()),
            Some("pub"),
            "Only public .pub files accepted"
        );
        println!("cargo:rerun-if-changed={}", path.display());
        let data = std::fs::read(path).expect("read public verification key");
        assert_eq!(data.len(), 32, "Need raw 32-byte Ed25519 public key");
        data
    } else {
        Vec::new()
    };
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("UPDATE.pub"), public).unwrap();
    tauri_build::build()
}
