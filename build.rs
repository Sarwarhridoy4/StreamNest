//! Embeds `assets/icon.ico` into the Windows executable.
//!
//! Windows takes the taskbar/Explorer/Start-Menu icon from the PE icon resource. eframe's
//! `ViewportBuilder::with_icon` only sets the window icon, so without this resource a GUI
//! subsystem binary shows a generic icon in the taskbar. `rc.exe` ships with the Windows SDK
//! (present on the MSVC GitHub runner); no extra crate or Cargo dependency is needed.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        println!("cargo:warning=StreamNest: icon embedding needs the MSVC toolchain (rc.exe)");
        return;
    }

    let Some(rc) = find_rc() else {
        println!("cargo:warning=StreamNest: rc.exe not found; building without an embedded icon resource");
        return;
    };
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR set by Cargo"));
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let icon = manifest.join("assets/icon.ico");
    if !icon.is_file() {
        println!("cargo:warning=StreamNest: assets/icon.ico is missing");
        return;
    }
    // rc.exe accepts forward slashes; backslashes inside a quoted string escape the quote.
    let icon_path = icon.to_string_lossy().replace('\\', "/");
    let rc_path = out.join("streamnest-icon.rc");
    let res_path = out.join("streamnest-icon.res");
    if std::fs::write(&rc_path, format!("1 ICON \"{icon_path}\"\n")).is_err() {
        println!("cargo:warning=StreamNest: could not write the icon resource script");
        return;
    }

    let status = std::process::Command::new(&rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_path)
        .arg(&rc_path)
        .status();
    match status {
        Ok(status) if status.success() && res_path.is_file() => {
            // `rustc-link-arg-bins` applies only to binary targets (the app), not test binaries.
            println!("cargo:rustc-link-arg-bins={}", res_path.display());
            println!(
                "cargo:warning=StreamNest: embedded Windows icon resource from assets/icon.ico"
            );
        }
        _ => println!(
            "cargo:warning=StreamNest: rc.exe failed; building without an embedded icon resource"
        ),
    }
}

/// `rc.exe` from PATH or any installed Windows 10/11 SDK.
fn find_rc() -> Option<PathBuf> {
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    for root in [
        "C:\\Program Files (x86)\\Windows Kits\\10\\bin",
        "C:\\Program Files\\Windows Kits\\10\\bin",
    ] {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            for arch in ["x64", "x86", "arm64"] {
                let candidate = entry.path().join(arch).join("rc.exe");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}
