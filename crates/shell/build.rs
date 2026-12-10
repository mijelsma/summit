use std::{env, fs, path::PathBuf};

fn main() -> std::io::Result<()> {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return Ok(());
    }

    // macOS also checks for the usage description when launching the bare Cargo binary.
    let usage = include_str!("assets/macos/camera-usage.txt").trim();
    let plist = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo provides OUT_DIR"))
        .join("camera-permission.plist");
    fs::write(
        &plist,
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <plist version=\"1.0\"><dict>\
             <key>NSCameraUsageDescription</key><string>{usage}</string>\
             </dict></plist>\n"
        ),
    )?;
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/macos/camera-usage.txt");
    println!(
        "cargo:rustc-link-arg-bin=matrix-workspace-client=-Wl,-sectcreate,__TEXT,__info_plist,{}",
        plist.display()
    );
    Ok(())
}
