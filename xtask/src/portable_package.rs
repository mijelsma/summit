use std::{error::Error, fs, path::Path};

use serde_json::json;

use super::{
    candidate::{
        DISPLAY_NAME, EXECUTABLE, build_release_executable, candidate_build_directory,
        committed_revision, copy_licenses, extract_source, host_target, package_version,
        write_archive,
    },
    repository_root,
};

const USAGE: &str = "usage: cargo xtask portable-package

Build an unsigned, extractable Summit candidate from committed HEAD on a native host:
  Linux:   x86_64-unknown-linux-gnu or aarch64-unknown-linux-gnu.
           Install the project Rust toolchain, C linker, pkg-config and GPUI development
           libraries (fontconfig, Vulkan loader, Wayland and X11/XKB).
  Windows: x86_64-pc-windows-msvc with the project Rust toolchain, MSVC build tools
           and Windows SDK.

The tar.gz, SHA256SUMS and platform instructions are produced locally. This command
does not install the candidate, publish a release or verify it on the target desktop.
Use cargo xtask package on macOS.";

const LINUX_INSTRUCTIONS: &str =
    "Start: run ./matrix-workspace-client from the extracted directory.
Use a compatible GNU/Linux desktop, with X11 or Wayland, a working graphics driver,
fontconfig and the system libraries used at build time. For saved sign-in, run a
Secret Service provider in the desktop D-Bus session. This archive does not bundle
system libraries or credentials. Verify the supported distro and libraries on a
representative desktop before distributing the candidate.";

const WINDOWS_INSTRUCTIONS: &str =
    "Start: run matrix-workspace-client.exe from the extracted directory.
Use an x64 Windows desktop with a working graphics driver and Credential Manager.
If the binary imports the MSVC runtime, install the matching official Visual C++
Redistributable. This candidate is unsigned and does not bundle system libraries or
credentials. Verify the supported Windows version on a representative desktop
before distributing the candidate.";

#[derive(Clone, Copy)]
enum PortablePlatform {
    Linux,
    Windows,
}

impl PortablePlatform {
    fn for_host(target: &str) -> Result<Self, Box<dyn Error>> {
        match target {
            "x86_64-unknown-linux-gnu" | "aarch64-unknown-linux-gnu" => Ok(Self::Linux),
            "x86_64-pc-windows-msvc" => Ok(Self::Windows),
            _ => Err(format!("unsupported portable package host: {target}\n\n{USAGE}").into()),
        }
    }

    fn executable(self) -> &'static str {
        match self {
            Self::Linux => EXECUTABLE,
            Self::Windows => "matrix-workspace-client.exe",
        }
    }

    fn instructions(self) -> &'static str {
        match self {
            Self::Linux => LINUX_INSTRUCTIONS,
            Self::Windows => WINDOWS_INSTRUCTIONS,
        }
    }
}

pub(super) fn run(mut args: impl Iterator<Item = String>) -> Result<(), Box<dyn Error>> {
    match (args.next().as_deref(), args.next()) {
        (Some("-h" | "--help"), None) => {
            println!("{USAGE}");
            return Ok(());
        }
        (None, None) => (),
        _ => return Err(USAGE.into()),
    }
    if !cfg!(any(target_os = "linux", target_os = "windows")) {
        return Err(
            format!("portable packaging requires a Linux or Windows host\n\n{USAGE}").into(),
        );
    }
    let repository = repository_root()?;
    let revision = committed_revision(&repository)?;
    let source = tempfile::tempdir()?;
    extract_source(&repository, &revision, source.path())?;
    let target = host_target(source.path())?;
    let platform = PortablePlatform::for_host(&target)?;
    let version = package_version(source.path())?;
    let name = format!("{EXECUTABLE}-{version}-{}-{target}", &revision[..12]);
    let staging = tempfile::tempdir()?;
    let payload = staging.path().join(&name);
    build_release_executable(
        source.path(),
        &candidate_build_directory(&repository),
        &target,
        platform.executable(),
        &payload,
    )?;
    add_package_information(
        source.path(),
        &payload,
        &version,
        &revision,
        &target,
        platform,
    )?;
    let archive = write_archive(
        &repository.join("target/candidates"),
        &name,
        staging.path(),
        &name,
    )?;
    println!("{}", archive.display());
    Ok(())
}

fn add_package_information(
    source: &Path,
    payload: &Path,
    version: &str,
    revision: &str,
    target: &str,
    platform: PortablePlatform,
) -> Result<(), Box<dyn Error>> {
    copy_licenses(source, payload)?;
    let metadata = json!({
        "name": DISPLAY_NAME,
        "version": version,
        "commit": revision,
        "target": target,
        "profile": "release",
        "signature": "unsigned",
        "executable": platform.executable(),
        "installation": "portable",
    });
    fs::write(
        payload.join("candidate.json"),
        serde_json::to_string_pretty(&metadata)? + "\n",
    )?;
    fs::write(
        payload.join("Start-here.txt"),
        format!(
            "{DISPLAY_NAME} {version} — {target}\nCommit: {revision}\n\n{}\n\n\
             Before extracting, compare the archive SHA-256 with SHA256SUMS. The checksum\n\
             detects a changed file; it does not authenticate the publisher.\n\n\
             To upgrade, quit Summit, extract the newer archive into a separate directory,\n\
             and launch that copy. Keep the prior app until the replacement works. Do not\n\
             delete or move Summit's app-data directory or OS credential entries.\n",
            platform.instructions(),
        ),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use serde_json::Value;

    use super::*;
    use crate::candidate::{checksum, output};

    #[test]
    fn ships_platform_specific_filenames_and_instructions_in_the_archive() {
        let source = repository_root().unwrap();
        let revision = "123456789abcfedcba9876543210fed123456789";
        for (target, binary, instruction) in [
            (
                "x86_64-pc-windows-msvc",
                "matrix-workspace-client.exe",
                "Credential Manager",
            ),
            (
                "aarch64-unknown-linux-gnu",
                "matrix-workspace-client",
                "Secret Service",
            ),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let payload = temp.path().join("fixture");
            fs::create_dir(&payload).unwrap();
            fs::write(payload.join(binary), b"fixture executable bytes").unwrap();
            let platform = PortablePlatform::for_host(target).unwrap();
            add_package_information(&source, &payload, "0.1.0", revision, target, platform)
                .unwrap();
            let archive =
                write_archive(&temp.path().join("out"), "fixture", temp.path(), "fixture").unwrap();
            let inspect = |file: &str| {
                output(
                    "read portable fixture",
                    Command::new("tar")
                        .arg("-xOzf")
                        .arg(&archive)
                        .arg(format!("fixture/{file}")),
                )
                .unwrap()
            };
            assert_eq!(inspect(binary), "fixture executable bytes");
            assert!(!inspect("LICENSE").is_empty());
            assert!(!inspect("LICENSE-NOTO-CJK").is_empty());
            let help = inspect("Start-here.txt");
            assert!(help.contains(instruction) && help.contains(binary));
            let info: Value = serde_json::from_str(&inspect("candidate.json")).unwrap();
            assert_eq!(info["target"], target);
            assert_eq!(info["commit"], revision);
            assert_eq!(info["executable"], binary);
            assert_eq!(info["signature"], "unsigned");
            assert_eq!(
                fs::read_to_string(archive.with_file_name("SHA256SUMS")).unwrap(),
                format!("{}  fixture.tar.gz\n", checksum(&archive).unwrap())
            );
        }
    }

    #[test]
    fn rejects_other_hosts_instead_of_guessing_the_right_runtime() {
        assert!(PortablePlatform::for_host("x86_64-unknown-linux-gnu").is_ok());
        for target in [
            "aarch64-apple-darwin",
            "x86_64-unknown-linux-musl",
            "x86_64-pc-windows-gnu",
            "wasm32-unknown-unknown",
        ] {
            assert!(PortablePlatform::for_host(target).is_err());
        }
    }
}
