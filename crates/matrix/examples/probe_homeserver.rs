use std::{env, process::ExitCode};

use matrix_workspace_matrix::probe_homeserver;

#[tokio::main]
async fn main() -> ExitCode {
    let Some(server) = env::args().nth(1) else {
        eprintln!(
            "usage: cargo run -p matrix-workspace-matrix --example probe_homeserver -- <server-name-or-url>"
        );
        return ExitCode::from(2);
    };

    match probe_homeserver(&server).await {
        Ok(result) => {
            println!("resolved homeserver: {}", result.resolved_homeserver());
            println!(
                "supported versions: {}",
                result.supported_versions().join(", ")
            );
            if let Some(capabilities) = result.sign_in_capabilities() {
                println!("password sign-in: {}", capabilities.password_supported());
                println!("browser SSO: {}", capabilities.sso_supported());
                if !capabilities.identity_providers().is_empty() {
                    println!(
                        "identity providers: {}",
                        capabilities
                            .identity_providers()
                            .iter()
                            .map(|provider| provider.name())
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                }
            } else {
                println!("sign-in methods: unavailable");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("homeserver probe failed: {error}");
            ExitCode::FAILURE
        }
    }
}
