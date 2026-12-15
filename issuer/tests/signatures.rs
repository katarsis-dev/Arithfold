use arithfold_core::trust::verify_update;
#[test]
fn signed_update_and_signer_cli() {
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!("af-sign-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let tool = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_arithfold-update-signer"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap()
            .status
            .success()
    };
    assert!(tool(&["generate", "synthetic.afkey", "verification.pub"]));
    assert!(!tool(&["generate", "synthetic.afkey", "other.pub"]));
    let public: [u8; 32] = fs::read(dir.join("verification.pub"))
        .unwrap()
        .try_into()
        .unwrap();
    let artifact = dir.join("test.deb");
    fs::write(&artifact, b"synthetic installer").unwrap();
    assert!(tool(&[
        "update",
        "synthetic.afkey",
        "0.2.0",
        "linux-x86_64",
        "test.deb",
        "test.afmanifest"
    ]));
    let manifest = fs::read_to_string(dir.join("test.afmanifest")).unwrap();
    let check = |current, platform| verify_update(&manifest, &public, current, platform, &artifact);
    assert!(check("0.1.0", "linux-x86_64").is_ok());
    assert!(check("0.2.0", "linux-x86_64").is_err());
    assert!(check("0.1.0", "windows-x86_64").is_err());
    assert!(verify_update(
        &manifest.replace("0.2.0", "0.3.0"),
        &public,
        "0.1.0",
        "linux-x86_64",
        &artifact
    )
    .is_err());
    assert!(verify_update(&manifest, &[0; 32], "0.1.0", "linux-x86_64", &artifact).is_err());
    fs::write(&artifact, b"different").unwrap();
    assert!(check("0.1.0", "linux-x86_64").is_err());
    fs::remove_dir_all(dir).unwrap();
}
