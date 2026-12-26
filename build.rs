use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let msvc = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if env::var("PROFILE").as_deref() == Ok("debug") {
        // The debug renderer can exhaust the default Windows main-thread stack.
        let stack = if msvc {
            "/STACK:16777216"
        } else {
            "-Wl,--stack,16777216"
        };
        println!("cargo:rustc-link-arg-bin=typora-rune={stack}");
    }

    // The shell uses the PE resource before the editor opens its first window.
    println!("cargo:rerun-if-changed=assets/logo/app.ico");
    println!("cargo:rerun-if-env-changed=RC");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let rc = out.join("app.rc");
    let version = env!("CARGO_PKG_VERSION");
    let numbers = version.replace('.', ",");
    let contents = format!(
        r#"1 ICON "assets/logo/app.ico"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "Typora Rune"
      VALUE "ProductName", "Typora Rune"
      VALUE "OriginalFilename", "typora-rune.exe"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    std::fs::write(&rc, contents).expect("write Windows resource source");
    let resource = out.join(if msvc { "app.res" } else { "app.o" });
    let compiler = env::var_os("RC")
        .map(PathBuf::from)
        .unwrap_or_else(|| resource_compiler(msvc));
    let mut cmd = Command::new(compiler);
    if msvc {
        cmd.args(["/nologo", "/fo"]).arg(&resource).arg(&rc);
    } else {
        cmd.args(["-O", "coff", "-i"])
            .arg(&rc)
            .arg("-o")
            .arg(&resource);
    }
    let status = cmd
        .status()
        .expect("run Windows resource compiler (set RC to override)");
    assert!(status.success(), "failed to compile Windows resources");
    println!(
        "cargo:rustc-link-arg-bin=typora-rune={}",
        resource.display()
    );
}

fn resource_compiler(msvc: bool) -> PathBuf {
    if !msvc {
        return if cfg!(windows) {
            "windres".into()
        } else {
            format!(
                "{}-w64-mingw32-windres",
                env::var("CARGO_CFG_TARGET_ARCH").unwrap()
            )
            .into()
        };
    }
    // A regular PowerShell session may not have the SDK tools on PATH.
    let sdk = env::var_os("WindowsSdkDir").map(PathBuf::from).or_else(|| {
        env::var_os("ProgramFiles(x86)").map(|p| PathBuf::from(p).join("Windows Kits/10"))
    });
    sdk.and_then(|root| std::fs::read_dir(root.join("bin")).ok())
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path().join("x64/rc.exe"))
        .filter(|path| path.is_file())
        .max()
        .unwrap_or_else(|| "rc.exe".into())
}
