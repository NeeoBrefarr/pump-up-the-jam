use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=src/platform/macos");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "macos" {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        _ => panic!("不支持的 Mac 架构"),
    };
    for unit in ["app", "player"] {
        let obj = out.join(format!("{unit}.o"));
        let ok = Command::new("xcrun")
            .args([
                "--sdk",
                "macosx",
                "clang",
                "-arch",
                arch,
                "-mmacosx-version-min=13.0",
                "-fobjc-arc",
                "-fblocks",
                "-Os",
                "-Wall",
                "-Werror=implicit-function-declaration",
                "-c",
            ])
            .arg(format!("src/platform/macos/{unit}.m"))
            .arg("-o")
            .arg(&obj)
            .status()
            .expect("需要 Xcode Command Line Tools");
        assert!(ok.success(), "无法编译 {unit}.m");
        println!("cargo:rustc-link-arg={}", obj.display());
    }
    for name in [
        "AppKit",
        "Foundation",
        "ServiceManagement",
        "AVFoundation",
        "QuartzCore",
        "CoreMedia",
    ] {
        println!("cargo:rustc-link-lib=framework={name}");
    }
    println!("cargo:rustc-link-lib=objc");
}
