fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("TARGET").unwrap() == "x86_64-pc-windows-gnu" {
        let dir = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        let rc = dir.join("app.rc");
        let obj = dir.join("app.o");
        std::fs::write(&rc, "1 ICON \"assets/icon.ico\"\n").unwrap();
        let cmd = if cfg!(windows) {
            "windres"
        } else {
            "x86_64-w64-mingw32-windres"
        };
        assert!(
            std::process::Command::new(cmd)
                .arg(rc)
                .args(["-O", "coff", "-o"])
                .arg(&obj)
                .status()
                .unwrap()
                .success()
        );
        println!("cargo:rustc-link-arg-bin=CleanUp={}", obj.display());
    }
}
