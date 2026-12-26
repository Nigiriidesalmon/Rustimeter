use std::{env, fs, path::PathBuf, process::Command};

fn rc() -> PathBuf {
    if let Some(path) = env::var_os("RC") {
        return path.into();
    }
    // Cargo may find the MSVC linker even outside a Developer Command Prompt.
    let mut kits = Vec::new();
    if let Some(base) = env::var_os("ProgramFiles(x86)") {
        let bin = PathBuf::from(base).join(r"Windows Kits\10\bin");
        if let Ok(entries) = fs::read_dir(bin) {
            for dir in entries.flatten() {
                let tool = dir.path().join("x64/rc.exe");
                if tool.is_file() {
                    kits.push(tool)
                }
            }
        }
    }
    kits.into_iter().max().unwrap_or_else(|| "rc.exe".into())
}

fn main() {
    for file in [
        "assets/rustimeter.rc",
        "assets/rustimeter.ico",
        "Cargo.toml",
    ] {
        println!("cargo:rerun-if-changed={file}");
    }
    println!("cargo:rerun-if-env-changed=RC");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let version = env!("CARGO_PKG_VERSION");
    let num = format!(
        "{},{},{},0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    let source = out.join("version.rc");
    fs::write(
        &source,
        format!(
            "#define APP_NUM {num}\n#define APP_VER \"{version}\"\n{}",
            include_str!("assets/rustimeter.rc")
        ),
    )
    .unwrap();
    let msvc = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let obj = out.join(if msvc { "icon.res" } else { "icon.o" });
    let mut cmd = if msvc {
        let mut c = Command::new(rc());
        c.args(["/nologo", "/fo"]).arg(&obj).arg(source);
        c
    } else {
        let mut c = Command::new(env::var_os("RC").unwrap_or_else(|| "windres".into()));
        c.args(["-O", "coff", "-i"]).arg(source).arg("-o").arg(&obj);
        c
    };
    assert!(
        cmd.current_dir("assets")
            .status()
            .expect("Install Windows SDK rc.exe or set RC")
            .success(),
        "resource compilation failed"
    );
    println!("cargo:rustc-link-arg={}", obj.display());
}
