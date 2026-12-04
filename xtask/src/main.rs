mod candidate;
mod mac_dev;
mod mac_icon;
mod mac_release_configuration;
mod package;
mod portable_package;
mod web_package;

use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    fmt, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const WASM_TARGET: &str = "wasm32-unknown-unknown";
const PROJECT_SKILLS: [&str; 7] = [
    "matrix-plan-work",
    "matrix-issue-to-pr",
    "matrix-architecture",
    "matrix-ui",
    "matrix-verify",
    "matrix-follow-pr",
    "matrix-full-stop",
];

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("fast") => fast(),
        Some("ci") => ci(),
        Some("architecture") => architecture(),
        Some("skills") => skills(),
        Some("wasm") => wasm(),
        Some("mac-dev") => mac_dev::run(args),
        Some("package") => package::run(args),
        Some("portable-package") => portable_package::run(args),
        Some("web-package") => web_package::run(args),
        Some(command) => Err(format!("unknown xtask command: {command}\n\n{}", usage()).into()),
        None => Err(usage().into()),
    }
}

fn usage() -> &'static str {
    "usage: cargo xtask <fast|ci|architecture|skills|wasm|mac-dev|package|portable-package|web-package>"
}

fn fast() -> Result<(), Box<dyn Error>> {
    format()?;
    run_cargo(
        "workspace check",
        &["check", "--workspace", "--all-targets"],
    )?;
    architecture()?;
    skills()?;
    println!("fast repository checks passed");
    Ok(())
}

fn ci() -> Result<(), Box<dyn Error>> {
    format()?;
    run_cargo(
        "Clippy",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    run_cargo("tests", &["test", "--workspace", "--all-targets"])?;
    architecture()?;
    skills()?;
    wasm()?;
    println!("all repository checks passed");
    Ok(())
}

fn format() -> Result<(), Box<dyn Error>> {
    run_cargo("format", &["fmt", "--all", "--", "--check"])
}

fn skills() -> Result<(), Box<dyn Error>> {
    let root = repository_root()?;
    let skills_root = root.join(".agents/skills");
    let discovered = fs::read_dir(&skills_root)?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().join("SKILL.md").is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect::<BTreeSet<_>>();
    let expected = PROJECT_SKILLS
        .iter()
        .map(|name| (*name).to_owned())
        .collect::<BTreeSet<_>>();
    if discovered != expected {
        return Err(format!(
            "project skill directories differ from the router: expected {expected:?}, found {discovered:?}"
        )
        .into());
    }

    let router = fs::read_to_string(root.join("AGENTS.md"))?;
    let readme = fs::read_to_string(skills_root.join("README.md"))?;
    for name in PROJECT_SKILLS {
        let directory = skills_root.join(name);
        let instructions = fs::read_to_string(directory.join("SKILL.md"))?;
        let metadata = fs::read_to_string(directory.join("agents/openai.yaml"))?;
        let required_frontmatter = format!("---\nname: {name}\ndescription:");

        if !instructions.starts_with(&required_frontmatter) {
            return Err(format!("{name}/SKILL.md has invalid name/description frontmatter").into());
        }
        if instructions.contains("[TODO") {
            return Err(format!("{name}/SKILL.md still contains template TODOs").into());
        }
        if !metadata.contains("default_prompt:") || !metadata.contains(&format!("${name}")) {
            return Err(
                format!("{name}/agents/openai.yaml lacks a skill-aware default prompt").into(),
            );
        }
        if !router.contains(&format!("`{name}`")) || !readme.contains(&format!("`{name}`")) {
            return Err(format!("{name} is missing from AGENTS.md or the skills README").into());
        }
    }

    println!("project skill checks passed");
    Ok(())
}

fn repository_root() -> Result<PathBuf, Box<dyn Error>> {
    // The executable may be shared by Cargo builds in multiple worktrees.
    // Resolve the workspace that invoked it, including calls from subdirectories.
    env::current_dir()?
        .ancestors()
        .find(|path| path.join("Cargo.toml").is_file() && path.join("xtask/Cargo.toml").is_file())
        .map(Path::to_path_buf)
        .ok_or_else(|| "run xtask from a Matrix Workspace Client checkout".into())
}

fn wasm() -> Result<(), Box<dyn Error>> {
    let installed = Command::new("rustup")
        .args(["target", "list", "--installed"])
        .output()?;
    if !installed.status.success() {
        return Err(CheckError::new("query installed Rust targets", installed.status).into());
    }

    let targets = String::from_utf8(installed.stdout)?;
    if !targets.lines().any(|target| target == WASM_TARGET) {
        return Err(format!(
            "Rust target {WASM_TARGET} is missing; install it with `rustup target add {WASM_TARGET}`"
        )
        .into());
    }

    run_cargo(
        "stable WASM workspace library compilation",
        &["check", "--workspace", "--lib", "--target", WASM_TARGET],
    )?;
    run_cargo(
        "stable WASM browser entry compilation",
        &[
            "check",
            "--package",
            "matrix-workspace-shell",
            "--bin",
            "matrix-workspace-client",
            "--target",
            WASM_TARGET,
        ],
    )
}

fn architecture() -> Result<(), Box<dyn Error>> {
    let output = Command::new(cargo())
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .output()?;
    if !output.status.success() {
        return Err(CheckError::new("read Cargo metadata", output.status).into());
    }

    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let packages = metadata["packages"]
        .as_array()
        .ok_or("Cargo metadata did not contain a packages array")?;
    let mut dependencies = BTreeMap::<String, Vec<String>>::new();

    for package in packages {
        let name = package["name"]
            .as_str()
            .ok_or("Cargo package did not contain a name")?;
        let direct = package["dependencies"]
            .as_array()
            .ok_or("Cargo package did not contain dependencies")?
            .iter()
            .filter_map(|dependency| dependency["name"].as_str().map(str::to_owned))
            .collect();
        dependencies.insert(name.to_owned(), direct);
    }

    check_dependency_rules(&dependencies)?;
    println!("architecture dependency checks passed");
    Ok(())
}

fn check_dependency_rules(dependencies: &BTreeMap<String, Vec<String>>) -> Result<(), String> {
    let core = dependencies
        .get("matrix-workspace-core")
        .ok_or("missing matrix-workspace-core package")?;
    reject(
        "matrix-workspace-core",
        core,
        &[
            "gpui",
            "gpui-kit",
            "matrix-sdk",
            "matrix-workspace-matrix",
            "diesel",
            "sea-orm",
            "sqlx",
        ],
    )?;

    let app = dependencies
        .get("matrix-workspace-client")
        .ok_or("missing matrix-workspace-client package")?;
    reject(
        "matrix-workspace-client",
        app,
        &[
            "matrix-sdk",
            "matrix-workspace-matrix",
            "diesel",
            "sea-orm",
            "sqlx",
        ],
    )?;

    if !app
        .iter()
        .any(|dependency| dependency == "matrix-workspace-core")
    {
        return Err(
            "matrix-workspace-client must consume application-owned core models instead of owning protocol state"
                .to_owned(),
        );
    }

    let matrix = dependencies
        .get("matrix-workspace-matrix")
        .ok_or("missing matrix-workspace-matrix package")?;
    reject(
        "matrix-workspace-matrix",
        matrix,
        &["gpui", "gpui-kit", "diesel", "sea-orm", "sqlx"],
    )?;
    if !matrix.iter().any(|dependency| dependency == "matrix-sdk") {
        return Err(
            "matrix-workspace-matrix must own the concrete matrix-sdk integration".to_owned(),
        );
    }

    let shell = dependencies
        .get("matrix-workspace-shell")
        .ok_or("missing matrix-workspace-shell package")?;
    reject(
        "matrix-workspace-shell",
        shell,
        &["matrix-sdk", "diesel", "sea-orm", "sqlx"],
    )?;
    for required in ["matrix-workspace-client", "matrix-workspace-matrix"] {
        if !shell.iter().any(|dependency| dependency == required) {
            return Err(format!(
                "matrix-workspace-shell must compose the {required} package"
            ));
        }
    }

    Ok(())
}

fn reject(package: &str, dependencies: &[String], forbidden: &[&str]) -> Result<(), String> {
    let violations: Vec<_> = dependencies
        .iter()
        .filter(|dependency| forbidden.contains(&dependency.as_str()))
        .cloned()
        .collect();
    if violations.is_empty() {
        return Ok(());
    }

    Err(format!(
        "{package} violates its dependency boundary with: {}",
        violations.join(", ")
    ))
}

fn run_cargo(label: &str, args: &[&str]) -> Result<(), Box<dyn Error>> {
    println!("running {label}: cargo {}", args.join(" "));
    let status = Command::new(cargo())
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()?;
    if !status.success() {
        return Err(CheckError::new(label, status).into());
    }
    Ok(())
}

fn cargo() -> String {
    env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned())
}

#[derive(Debug)]
struct CheckError {
    label: String,
    status: std::process::ExitStatus,
}

impl CheckError {
    fn new(label: impl Into<String>, status: std::process::ExitStatus) -> Self {
        Self {
            label: label.into(),
            status,
        }
    }
}

impl fmt::Display for CheckError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} failed with {}", self.label, self.status)
    }
}

impl Error for CheckError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_dependencies() -> BTreeMap<String, Vec<String>> {
        BTreeMap::from([
            ("matrix-workspace-core".to_owned(), Vec::new()),
            (
                "matrix-workspace-client".to_owned(),
                vec!["gpui-kit".to_owned(), "matrix-workspace-core".to_owned()],
            ),
            (
                "matrix-workspace-matrix".to_owned(),
                vec!["matrix-sdk".to_owned(), "matrix-workspace-core".to_owned()],
            ),
            (
                "matrix-workspace-shell".to_owned(),
                vec![
                    "gpui-kit".to_owned(),
                    "matrix-workspace-client".to_owned(),
                    "matrix-workspace-matrix".to_owned(),
                ],
            ),
        ])
    }

    #[test]
    fn accepts_the_current_dependency_direction() {
        assert_eq!(check_dependency_rules(&valid_dependencies()), Ok(()));
    }

    #[test]
    fn rejects_gpui_in_the_domain_crate() {
        let mut dependencies = valid_dependencies();
        dependencies
            .get_mut("matrix-workspace-core")
            .expect("fixture has the core package")
            .push("gpui".to_owned());

        assert!(
            check_dependency_rules(&dependencies)
                .expect_err("GPUI must be rejected")
                .contains("matrix-workspace-core")
        );
    }

    #[test]
    fn rejects_matrix_sdk_in_the_presentation_crate() {
        let mut dependencies = valid_dependencies();
        dependencies
            .get_mut("matrix-workspace-client")
            .expect("fixture has the app package")
            .push("matrix-sdk".to_owned());

        assert!(
            check_dependency_rules(&dependencies)
                .expect_err("Matrix SDK must be rejected")
                .contains("matrix-workspace-client")
        );
    }

    #[test]
    fn rejects_gpui_in_the_matrix_infrastructure_crate() {
        let mut dependencies = valid_dependencies();
        dependencies
            .get_mut("matrix-workspace-matrix")
            .expect("fixture has the Matrix package")
            .push("gpui".to_owned());

        assert!(
            check_dependency_rules(&dependencies)
                .expect_err("GPUI must be rejected")
                .contains("matrix-workspace-matrix")
        );
    }
}
