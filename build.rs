fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/rune-island.ico");

    #[cfg(target_os = "windows")]
    embed_windows_icon();
}

#[cfg(target_os = "windows")]
fn embed_windows_icon() {
    use std::path::PathBuf;
    use std::process::Command;

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let res_path = out_dir.join("app.res");
    let rc_path = PathBuf::from("assets/app.rc");

    let mut rc_candidates = vec![PathBuf::from("rc.exe")];
    if let Ok(entries) = std::fs::read_dir(r"C:\Program Files (x86)\Windows Kits\10\bin") {
        for entry in entries.flatten() {
            let p = entry.path().join("arm64").join("rc.exe");
            if p.exists() {
                rc_candidates.push(p);
            }
            let p_x64 = entry.path().join("x64").join("rc.exe");
            if p_x64.exists() {
                rc_candidates.push(p_x64);
            }
        }
    }

    for rc in rc_candidates {
        let ok = Command::new(&rc)
            .args(["/nologo", "/fo"])
            .arg(&res_path)
            .arg(&rc_path)
            .status()
            .is_ok_and(|s| s.success());
        if ok && res_path.exists() {
            println!("cargo:rustc-link-arg-bins={}", res_path.display());
            return;
        }
    }
}
