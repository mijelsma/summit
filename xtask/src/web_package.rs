use std::{error::Error, fs, io::ErrorKind, process::Command};

use serde_json::json;

use super::{
    WASM_TARGET,
    candidate::{
        DISPLAY_NAME, EXECUTABLE, candidate_build_directory, committed_revision, copy_licenses,
        extract_source, output, package_version, prepare_candidate_build, run_command,
        write_archive,
    },
    repository_root,
};

const TRUNK_VERSION: &str = "0.22.2";
fn usage() -> String {
    format!(
        "usage: cargo xtask web-package [--base-path /prefix/]

Builds committed HEAD using the repository Rust toolchain and Trunk {TRUNK_VERSION}.
Install Trunk with `cargo install trunk --version {TRUNK_VERSION} --locked` and the
WASM target with `rustup target add wasm32-unknown-unknown`.
Extract the archive into a static HTTPS server directory at the chosen base
path; serve index.html and assets there, with application/wasm for WASM.
Revalidate index.html and candidate.json, and upload hashed assets before
switching those two files to the new build.
This command does not publish or deploy anything."
    )
}

pub(super) fn run(args: impl Iterator<Item = String>) -> Result<(), Box<dyn Error>> {
    let base_path = match base_path(args)? {
        Some(path) => path,
        None => {
            println!("{}", usage());
            return Ok(());
        }
    };

    check_trunk_version()?;
    let repository = repository_root()?;
    let revision = committed_revision(&repository)?;
    let source = tempfile::tempdir()?;
    extract_source(&repository, &revision, source.path())?;
    let version = package_version(source.path())?;
    let rustc = output(
        "read web candidate Rust version",
        Command::new("rustc")
            .arg("--version")
            .current_dir(source.path())
            .env_remove("RUSTUP_TOOLCHAIN"),
    )?;
    let staging = tempfile::tempdir()?;
    let dist = staging.path().join("dist");
    let build = candidate_build_directory(&repository);
    {
        let _package_lock = prepare_candidate_build(source.path(), &build)?;
        // Let Trunk resolve Cargo and Rust from rust-toolchain.toml in this
        // committed snapshot, not from the invoking xtask's build environment.
        run_command(
            "build locked web candidate",
            Command::new("trunk")
                .args(["build", "--release", "--locked", "--public-url", &base_path])
                .arg("--dist")
                .arg(&dist)
                .current_dir(source.path())
                .env_remove("CARGO")
                .env_remove("RUSTUP_TOOLCHAIN")
                .env("SUMMIT_WEB_COMMIT", &revision)
                .env("SUMMIT_WEB_BASE_PATH", &base_path)
                .env("CARGO_TARGET_DIR", &build),
        )?;
    }
    // Trunk keeps its build lock next to the assets. The private staging
    // directory has no concurrent builder and the lock is not served.
    match fs::remove_file(dist.join(".trunk-lock")) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    copy_licenses(source.path(), &dist)?;
    let metadata = json!({
        "name": DISPLAY_NAME,
        "version": version,
        "commit": revision,
        "target": WASM_TARGET,
        "profile": "release",
        "base_path": base_path,
        "toolchain": { "rustc": rustc.trim(), "trunk": TRUNK_VERSION },
    });
    fs::write(
        dist.join("candidate.json"),
        serde_json::to_string_pretty(&metadata)? + "\n",
    )?;
    let name = format!("{EXECUTABLE}-{version}-{}-web", &revision[..12]);
    let archive = write_archive(&repository.join("target/candidates"), &name, &dist, ".")?;
    println!("{}", archive.display());
    Ok(())
}

fn check_trunk_version() -> Result<(), Box<dyn Error>> {
    let detected = match output("read Trunk version", Command::new("trunk").arg("--version")) {
        Err(error)
            if error
                .downcast_ref::<std::io::Error>()
                .is_some_and(|error| error.kind() == ErrorKind::NotFound) =>
        {
            return Err(format!("Trunk was not found on PATH.\n\n{}", usage()).into());
        }
        result => result?,
    };
    if detected.trim() != format!("trunk {TRUNK_VERSION}") {
        return Err(format!(
            "Found {}; required Trunk {TRUNK_VERSION}.\n\n{}",
            detected.trim(),
            usage(),
        )
        .into());
    }
    Ok(())
}

fn base_path(mut args: impl Iterator<Item = String>) -> Result<Option<String>, Box<dyn Error>> {
    match (args.next().as_deref(), args.next(), args.next()) {
        (None, None, None) => Ok(Some("/".into())),
        (Some("-h" | "--help"), None, None) => Ok(None),
        (Some("--base-path"), Some(path), None) => {
            let valid = path == "/"
                || path
                    .strip_prefix('/')
                    .and_then(|path| path.strip_suffix('/'))
                    .is_some_and(|path| {
                        path.split('/').all(|segment| {
                            !matches!(segment, "" | "." | "..")
                                && segment.bytes().all(|byte| {
                                    byte.is_ascii_alphanumeric()
                                        || matches!(byte, b'-' | b'_' | b'.')
                                })
                        })
                    });
            if !valid {
                return Err("Web base path must be / or a local path like /team/summit/.".into());
            }
            Ok(Some(path))
        }
        _ => Err(usage().into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_root_and_unambiguous_path_prefixes_are_supported() {
        assert_eq!(base_path(std::iter::empty()).unwrap().as_deref(), Some("/"));
        for path in ["/", "/summit/", "/team_1/chat-v2.0/"] {
            assert_eq!(
                base_path(["--base-path", path].map(str::to_owned).into_iter())
                    .unwrap()
                    .as_deref(),
                Some(path),
            );
        }
    }

    #[test]
    fn paths_that_could_resolve_to_another_location_are_rejected() {
        for path in [
            "",
            "summit/",
            "/summit",
            "//summit/",
            "//",
            "/./",
            "/a/../",
            "/%2e/",
            "/a//b/",
            "/a\\b/",
            "/a?b/",
            "/a#b/",
            "/a b/",
            "https://example.test/",
        ] {
            assert!(
                base_path(["--base-path", path].map(str::to_owned).into_iter()).is_err(),
                "accepted invalid path: {path}",
            );
        }
    }
}
