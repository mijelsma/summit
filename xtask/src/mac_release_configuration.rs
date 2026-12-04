use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Deserialize;
use url::Url;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MacReleaseConfiguration {
    pub sparkle_archive: PathBuf,
    pub update_feed: String,
    pub update_public_key: String,
    pub developer_id: String,
    pub build_number: u32,
    channel: UpdateChannel,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum UpdateChannel {
    Stable,
    Preview,
}

impl MacReleaseConfiguration {
    pub(super) fn read(path: &Path) -> Result<Self, Box<dyn Error>> {
        let mut configuration: Self = serde_json::from_slice(&fs::read(path)?)?;
        let feed = Url::parse(&configuration.update_feed)?;
        if feed.scheme() != "https"
            || feed.host_str().is_none()
            || !feed.username().is_empty()
            || feed.password().is_some()
        {
            return Err("the update feed must be an HTTPS URL without embedded credentials".into());
        }
        if STANDARD.decode(&configuration.update_public_key)?.len() != 32 {
            return Err("a 32-byte Sparkle update public key is required".into());
        }
        if !configuration
            .developer_id
            .starts_with("Developer ID Application: ")
        {
            return Err("a Developer ID Application signing identity is required".into());
        }
        if configuration.build_number == 0 {
            return Err("a positive, increasing macOS build number is required".into());
        }
        if let Some(directory) = path.parent() {
            configuration.sparkle_archive = directory.join(configuration.sparkle_archive);
        }
        Ok(configuration)
    }

    pub(super) fn channel(&self) -> &'static str {
        match self.channel {
            UpdateChannel::Stable => "stable",
            UpdateChannel::Preview => "preview",
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn accepts_only_an_explicit_signed_https_configuration() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("release.json");
        let mut input = json!({
            "sparkle_archive":"Sparkle-2.10.0.tar.xz",
            "update_feed":"https://updates.example.org/preview/appcast.xml",
            "update_public_key":STANDARD.encode([1u8; 32]),
            "developer_id":"Developer ID Application: Release fixture",
            "build_number":101,
            "channel":"preview"
        });
        fs::write(&path, input.to_string()).unwrap();
        let release = MacReleaseConfiguration::read(&path).unwrap();
        assert_eq!(release.channel(), "preview");
        assert_eq!(
            release.sparkle_archive,
            directory.path().join("Sparkle-2.10.0.tar.xz")
        );

        for feed in [
            "http://updates.example.org/preview/appcast.xml",
            "https://token@updates.example.org/appcast.xml",
        ] {
            input["update_feed"] = json!(feed);
            fs::write(&path, input.to_string()).unwrap();
            assert!(MacReleaseConfiguration::read(&path).is_err());
        }
        input["update_feed"] = json!("https://updates.example.org/appcast.xml");
        input["developer_id"] = json!("-");
        fs::write(&path, input.to_string()).unwrap();
        assert!(MacReleaseConfiguration::read(&path).is_err());
    }
}
