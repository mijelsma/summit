use std::{
    error::Error,
    fs::{self, File},
    io::{BufRead, BufReader, ErrorKind},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use serde_json::Value;

use crate::{
    CheckError,
    candidate::{DISPLAY_NAME, EXECUTABLE, PACKAGE, package_version},
    cargo,
    package::{MacBundleSigning, assemble_mac_bundle},
    repository_root,
};

const USAGE: &str = "usage: cargo xtask mac-dev --sign <Apple signing identity>";

pub(super) fn run(args: impl Iterator<Item = String>) -> Result<(), Box<dyn Error>> {
    let identity = signing_identity(args)?;
    if !cfg!(target_os = "macos") {
        return Err("macOS development signing requires a macOS host".into());
    }

    let repository = repository_root()?;
    let destination = repository.join("target/macos-dev");
    fs::create_dir_all(&destination)?;
    let lock = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(destination.join(".build.lock"))?;
    lock.lock()?;

    let executable = build_executable(&repository)?;
    let stage = tempfile::tempdir_in(&destination)?;
    let bundle_name = format!("{DISPLAY_NAME}.app");
    let bundle = stage.path().join(&bundle_name);
    let executable_directory = bundle.join("Contents/MacOS");
    fs::create_dir_all(&executable_directory)?;
    fs::copy(executable, executable_directory.join(EXECUTABLE))?;
    assemble_mac_bundle(
        &repository,
        &bundle,
        &package_version(&repository)?,
        MacBundleSigning::Development(&identity),
    )?;

    let installed = destination.join(bundle_name);
    replace_bundle(&bundle, &installed, stage)?;
    println!("{}", installed.display());
    Ok(())
}

fn signing_identity(mut args: impl Iterator<Item = String>) -> Result<String, Box<dyn Error>> {
    match (args.next().as_deref(), args.next(), args.next()) {
        (Some("--sign"), Some(identity), None)
            if !identity.trim().is_empty() && identity.trim() != "-" =>
        {
            Ok(identity)
        }
        _ => Err(USAGE.into()),
    }
}

fn build_executable(repository: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let mut cargo = Command::new(cargo())
        .current_dir(repository)
        .args([
            "build",
            "--locked",
            "--package",
            PACKAGE,
            "--bin",
            EXECUTABLE,
            "--message-format=json-render-diagnostics",
        ])
        .stdout(Stdio::piped())
        .spawn()?;
    let stdout = cargo.stdout.take().ok_or("missing Cargo build output")?;
    let executable = read_executable(BufReader::new(stdout));
    let status = cargo.wait()?;
    if !status.success() {
        return Err(CheckError::new("build the development executable", status).into());
    }
    executable
}

fn read_executable(output: impl BufRead) -> Result<PathBuf, Box<dyn Error>> {
    let mut executable = None;
    for line in output.lines() {
        let line = line?;
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if message["reason"] == "compiler-artifact" && message["target"]["name"] == EXECUTABLE {
            executable = message["executable"].as_str().map(PathBuf::from);
        }
    }
    executable.ok_or_else(|| "Cargo did not report the Summit executable".into())
}

fn replace_bundle(
    bundle: &Path,
    installed: &Path,
    stage: tempfile::TempDir,
) -> Result<(), Box<dyn Error>> {
    let previous = stage.path().join("previous.app");
    let has_previous = match fs::symlink_metadata(installed) {
        Ok(metadata) if metadata.is_dir() => {
            fs::rename(installed, &previous)?;
            true
        }
        Ok(_) => return Err(format!("{} is not an app directory", installed.display()).into()),
        Err(error) if error.kind() == ErrorKind::NotFound => false,
        Err(error) => return Err(error.into()),
    };
    if let Err(error) = fs::rename(bundle, installed) {
        if has_previous && let Err(restore) = fs::rename(&previous, installed) {
            let recovery = stage.keep().join("previous.app");
            return Err(format!(
                "Could not install Summit ({error}) or restore the previous app ({restore}). The previous bundle is at {}.",
                recovery.display()
            )
            .into());
        }
        return Err(error.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_a_selected_non_ad_hoc_identity() {
        let args = |value: &str| ["--sign".to_owned(), value.to_owned()].into_iter();
        assert!(signing_identity(std::iter::empty()).is_err());
        assert!(signing_identity(args("-")).is_err());
        assert!(signing_identity(args(" ")).is_err());
        assert_eq!(
            signing_identity(args("Apple Development")).unwrap(),
            "Apple Development"
        );
    }

    #[test]
    fn reads_the_actual_cargo_output_path() {
        let lines = concat!(
            "{\"reason\":\"compiler-artifact\",\"target\":{\"name\":\"dependency\"},\"executable\":null}\n",
            "{\"reason\":\"compiler-artifact\",\"target\":{\"name\":\"matrix-workspace-client\"},\"executable\":\"/custom/debug/summit\"}\n"
        );
        assert_eq!(
            read_executable(lines.as_bytes()).unwrap(),
            Path::new("/custom/debug/summit")
        );
    }

    #[test]
    fn restores_previous_bundle_when_installation_fails() {
        let destination = tempfile::tempdir().unwrap();
        let bundle_name = format!("{DISPLAY_NAME}.app");
        let installed = destination.path().join(&bundle_name);
        fs::create_dir(&installed).unwrap();
        fs::write(installed.join("previous-build"), []).unwrap();
        let stage = tempfile::tempdir_in(destination.path()).unwrap();
        let missing = stage.path().join(bundle_name);
        assert!(replace_bundle(&missing, &installed, stage).is_err());
        assert!(installed.join("previous-build").is_file());
    }
}
