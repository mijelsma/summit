use std::{error::Error, fs, path::Path, process::Command};

use serde_json::json;

use super::{
    candidate::{
        DISPLAY_NAME, EXECUTABLE, build_release_executable, candidate_build_directory, checksum,
        committed_revision, copy_licenses, extract_source, host_target, package_version,
        run_command, write_archive,
    },
    mac_icon::{MAC_ICON_NAME, write_mac_icon},
    mac_release_configuration::MacReleaseConfiguration,
    repository_root,
};

const BUNDLE_ID: &str = "com.jelsmadevelopment.matrix-workspace-client";
const SPARKLE_SHA256: &str = "c2bf58aa8387266ac179357b1415d6f2635f044da8be41042af32425dae6da0c";
const PACKAGE_USAGE: &str = "usage: cargo xtask package [--release-config <file>]";

pub(super) enum MacBundleSigning<'a> {
    AdHoc,
    Development(&'a str),
    Release(&'a MacReleaseConfiguration),
}

pub(super) fn run(mut args: impl Iterator<Item = String>) -> Result<(), Box<dyn Error>> {
    let release = match (args.next().as_deref(), args.next(), args.next()) {
        (None, None, None) => None,
        (Some("--release-config"), Some(path), None) => {
            Some(MacReleaseConfiguration::read(Path::new(&path))?)
        }
        _ => return Err(PACKAGE_USAGE.into()),
    };
    if !cfg!(target_os = "macos") {
        return Err("local macOS packaging requires a macOS host".into());
    }
    let repository = repository_root()?;
    let revision = committed_revision(&repository)?;
    let source = tempfile::tempdir()?;
    extract_source(&repository, &revision, source.path())?;
    let target = host_target(source.path())?;
    let version = package_version(source.path())?;
    let candidate_root = repository.join("target/candidates");
    let name = format!("{EXECUTABLE}-{version}-{}-{}", &revision[..12], target);
    let build = candidate_build_directory(&repository);
    let staging = tempfile::tempdir()?;
    let payload = staging.path().join(&name);
    let bundle = payload.join(format!("{DISPLAY_NAME}.app"));
    build_release_executable(
        source.path(),
        &build,
        &target,
        EXECUTABLE,
        &bundle.join("Contents/MacOS"),
    )?;
    let signing = release
        .as_ref()
        .map_or(MacBundleSigning::AdHoc, MacBundleSigning::Release);
    assemble_mac_bundle(source.path(), &bundle, &version, signing)?;
    copy_licenses(source.path(), &payload)?;
    let metadata = json!({
        "name": DISPLAY_NAME,
        "version": version,
        "commit": revision,
        "target": target,
        "profile": "release",
        "signature": if release.is_some() { "developer-id" } else { "ad-hoc" },
        "channel": release.as_ref().map(MacReleaseConfiguration::channel),
        "build_number": release.as_ref().map(|config| config.build_number),
    });
    fs::write(
        payload.join("candidate.json"),
        serde_json::to_string_pretty(&metadata)? + "\n",
    )?;

    // Sparkle expects the updated app at the archive root.
    let (archive_directory, archive_entry) = if release.is_some() {
        (payload.as_path(), ".")
    } else {
        (staging.path(), name.as_str())
    };
    let archive = write_archive(&candidate_root, &name, archive_directory, archive_entry)?;
    println!("{}", archive.display());
    Ok(())
}

pub(super) fn assemble_mac_bundle(
    source: &Path,
    bundle: &Path,
    version: &str,
    signing: MacBundleSigning<'_>,
) -> Result<(), Box<dyn Error>> {
    let contents = bundle.join("Contents");
    write_mac_icon(&source.join("web/summit.svg"), &contents)?;
    let sounds = source.join("crates/shell/assets/notification-sounds");
    for sound in fs::read_dir(sounds)? {
        let sound = sound?;
        if sound.path().extension().is_some_and(|ext| ext == "wav") {
            fs::copy(
                sound.path(),
                contents.join("Resources").join(sound.file_name()),
            )?;
        }
    }
    let mut info = json!({
        "CFBundleExecutable": EXECUTABLE,
        "CFBundleIdentifier": BUNDLE_ID,
        "CFBundleName": DISPLAY_NAME,
        "CFBundleDisplayName": DISPLAY_NAME,
        "CFBundleIconFile": MAC_ICON_NAME,
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": version.split(['-', '+']).next().unwrap_or(version),
        "CFBundleVersion": version,
        "NSHighResolutionCapable": true,
        "NSCameraUsageDescription": include_str!("../../crates/shell/assets/macos/camera-usage.txt").trim(),
        "NSMicrophoneUsageDescription": "Summit uses the microphone when you check your input level.",
    });
    if let MacBundleSigning::Release(release) = &signing {
        info["CFBundleVersion"] = json!(release.build_number.to_string());
        info["SUFeedURL"] = json!(release.update_feed);
        info["SUPublicEDKey"] = json!(release.update_public_key);
        info["SURequireSignedFeed"] = json!(true);
        info["SUVerifyUpdateBeforeExtraction"] = json!(true);
        info["SUEnableAutomaticChecks"] = json!(true);
        info["SUAllowsAutomaticUpdates"] = json!(false);
        info["SUAutomaticallyUpdate"] = json!(false);
    }
    let plist = contents.join("Info.plist");
    fs::write(&plist, serde_json::to_vec(&info)?)?;
    run_command(
        "write the bundle property list",
        Command::new("plutil").args(["-convert", "xml1"]).arg(plist),
    )?;
    match signing {
        MacBundleSigning::Release(release) => {
            embed_sparkle(&contents, release)?;
            let entitlements = tempfile::tempdir()?;
            let permissions = entitlements.path().join("media-entitlements.plist");
            fs::write(
                &permissions,
                concat!(
                    r#"<?xml version="1.0" encoding="UTF-8"?>"#,
                    r#"<plist version="1.0"><dict>"#,
                    "<key>com.apple.security.device.camera</key><true/>",
                    "<key>com.apple.security.device.audio-input</key><true/>",
                    "</dict></plist>",
                ),
            )?;
            sign_for_distribution(bundle, &release.developer_id, Some(&permissions))?;
        }
        MacBundleSigning::Development(identity) => run_command(
            "sign macOS development bundle",
            Command::new("codesign")
                .args(["--force", "--timestamp=none", "--sign", identity])
                .arg(bundle),
        )?,
        MacBundleSigning::AdHoc => run_command(
            "sign local macOS bundle",
            Command::new("codesign")
                .args(["--force", "--sign", "-"])
                .arg(bundle),
        )?,
    }
    run_command(
        "verify macOS bundle and embedded code",
        Command::new("codesign")
            .args(["--verify", "--strict", "--deep"])
            .arg(bundle),
    )
}

fn embed_sparkle(contents: &Path, release: &MacReleaseConfiguration) -> Result<(), Box<dyn Error>> {
    if checksum(&release.sparkle_archive)? != SPARKLE_SHA256 {
        return Err("the Sparkle archive does not match the pinned 2.10.0 release".into());
    }
    let unpacked = tempfile::tempdir()?;
    run_command(
        "extract the verified Sparkle release",
        Command::new("tar")
            .arg("-xf")
            .arg(&release.sparkle_archive)
            .arg("-C")
            .arg(unpacked.path()),
    )?;
    let resources = contents.join("Resources");
    fs::copy(
        unpacked.path().join("LICENSE"),
        resources.join("LICENSE-SPARKLE"),
    )?;
    let frameworks = contents.join("Frameworks");
    fs::create_dir(&frameworks)?;
    let framework = frameworks.join("Sparkle.framework");
    run_command(
        "embed Sparkle.framework",
        Command::new("ditto")
            .arg(unpacked.path().join("Sparkle.framework"))
            .arg(&framework),
    )?;
    let version = framework.join("Versions/B");
    sign_for_distribution(&version.join("Autoupdate"), &release.developer_id, None)?;
    sign_for_distribution(&version.join("Updater.app"), &release.developer_id, None)?;
    let services = version.join("XPCServices");
    if services.is_dir() {
        for entry in fs::read_dir(services)? {
            let bundle = entry?.path();
            if bundle.extension().is_some_and(|ext| ext == "xpc") {
                sign_for_distribution(&bundle, &release.developer_id, None)?;
            }
        }
    }
    sign_for_distribution(&framework, &release.developer_id, None)
}

fn sign_for_distribution(
    path: &Path,
    identity: &str,
    entitlements: Option<&Path>,
) -> Result<(), Box<dyn Error>> {
    let mut command = Command::new("codesign");
    command.args([
        "--force",
        "--timestamp",
        "--options",
        "runtime",
        "--sign",
        identity,
    ]);
    if let Some(entitlements) = entitlements {
        command.arg("--entitlements").arg(entitlements);
    } else {
        command.arg("--preserve-metadata=entitlements");
    }
    run_command("sign macOS distribution code", command.arg(path))
}
