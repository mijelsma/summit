use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::candidate::run_command;

pub(super) const MAC_ICON_NAME: &str = "Summit.icns";

/// Render the app mark from the same revision as the executable. The browser
/// uses the same SVG directly.
pub(super) fn write_mac_icon(source: &Path, contents: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let staging = tempfile::tempdir()?;
    let rendered = staging.path().join("summit-1024.png");
    let iconset = staging.path().join("Summit.iconset");
    let resources = contents.join("Resources");
    fs::create_dir(&iconset)?;
    fs::create_dir_all(&resources)?;
    run_command(
        "render Summit's icon source",
        Command::new("sips")
            .args(["-s", "format", "png"])
            .arg(source)
            .arg("--out")
            .arg(&rendered)
            .stdout(Stdio::null()),
    )?;
    for size in [16, 32, 128, 256, 512] {
        for scale in [1, 2] {
            let suffix = if scale == 2 { "@2x" } else { "" };
            let pixels = (size * scale).to_string();
            let variant = iconset.join(format!("icon_{size}x{size}{suffix}.png"));
            run_command(
                "render a macOS icon size",
                Command::new("sips")
                    .args(["-z", &pixels, &pixels])
                    .arg(&rendered)
                    .arg("--out")
                    .arg(variant)
                    .stdout(Stdio::null()),
            )?;
        }
    }
    let icon = resources.join(MAC_ICON_NAME);
    run_command(
        "assemble the Summit macOS icon",
        Command::new("iconutil")
            .args(["-c", "icns"])
            .arg(iconset)
            .arg("-o")
            .arg(&icon),
    )?;
    Ok(icon)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn exports_the_shared_svg_with_small_and_retina_macos_icons() {
        let stage = tempfile::tempdir().unwrap();
        let source = crate::repository_root().unwrap().join("web/summit.svg");
        let contents = stage.path().join("Contents");
        let icon = write_mac_icon(&source, &contents).unwrap();
        let export = stage.path().join("round-trip.iconset");
        run_command(
            "read back the generated macOS icon",
            Command::new("iconutil")
                .args(["-c", "iconset"])
                .arg(&icon)
                .arg("-o")
                .arg(&export),
        )
        .unwrap();
        assert!(export.join("icon_16x16.png").is_file());
        assert!(export.join("icon_512x512@2x.png").is_file());
    }
}
