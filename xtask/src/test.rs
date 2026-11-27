use std::path::{Path, PathBuf};

use anyhow::Context;
use cargo_metadata::MetadataCommand;
use xshell::{Shell, cmd};

struct Fixtures {
    root: PathBuf,
    output: PathBuf,
    inner: Vec<PathBuf>,
}

fn clean_output_directory(output: &Path) -> anyhow::Result<()> {
    if output.exists() {
        for entry in std::fs::read_dir(output)? {
            let path = entry?.path();
            if path.extension().is_some_and(|ext| ext == "cmy") {
                std::fs::remove_file(path)?;
            }
        }
    }

    Ok(())
}

fn rename_output_files(output: &Path) -> anyhow::Result<()> {
    for entry in std::fs::read_dir(output)? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "wasm") {
            std::fs::rename(&path, path.with_extension("cmy"))?;
        }
    }

    Ok(())
}

fn install_wasm32_target(sh: &Shell) -> anyhow::Result<()> {
    cmd!(sh, "rustup +nightly target add wasm32-unknown-unknown").run()?;
    Ok(())
}

struct Project {
    name: String,
    root: PathBuf,
    fixtures: Option<Fixtures>,
}

impl Project {
    fn build_fixtures(&self, sh: &Shell) -> anyhow::Result<()> {
        let Some(fixtures) = self.fixtures.as_ref() else {
            return Ok(());
        };

        install_wasm32_target(sh)?;

        let output = &fixtures.output;

        clean_output_directory(output)?;

        for fixture in &fixtures.inner {
            sh.change_dir(fixture);
            cmd!(
                sh,
                "cargo +nightly build --target wasm32-unknown-unknown --release --artifact-dir {output} -Z unstable-options"
            )
            .run()?;
        }

        rename_output_files(output)?;

        Ok(())
    }
}

struct Projects {
    inner: Vec<Project>,
}

fn collect_projects() -> anyhow::Result<Projects> {
    let metadata = MetadataCommand::new().exec()?;

    let mut inner = vec![];

    for package in metadata.workspace_packages() {
        let package_root = PathBuf::from(&package.manifest_path)
            .parent()
            .unwrap()
            .to_path_buf();

        let fixtures_dir = package_root.join("fixtures");
        if !fixtures_dir.is_dir() {
            inner.push(Project {
                name: package.name.to_string(),
                root: package_root,
                fixtures: None,
            });

            continue;
        }

        let mut fixtures = Fixtures {
            output: fixtures_dir.join("output"),
            root: fixtures_dir,
            inner: vec![],
        };

        if let Ok(entries) = std::fs::read_dir(&fixtures.root) {
            for entry in entries.flatten() {
                let path = entry.path();

                if path.is_dir() && path.join("Cargo.toml").exists() {
                    println!("* Found fixture: {}", path.display());
                    fixtures.inner.push(path);
                }
            }
        }

        inner.push(Project {
            name: package.name.to_string(),
            root: package_root,
            fixtures: Some(fixtures),
        });
    }

    Ok(Projects { inner })
}

pub fn run_all_tests() -> anyhow::Result<()> {
    let sh = Shell::new()?;
    let Projects { inner } = collect_projects()?;

    for project in inner {
        project.build_fixtures(&sh)?;
    }

    let sh = Shell::new()?;
    cmd!(
        sh,
        "cargo +nightly llvm-cov --all-features --doctests --html"
    )
    .run()?;

    Ok(())
}

pub fn run_project_tests(project_name: &str) -> anyhow::Result<()> {
    let Projects { inner, .. } = collect_projects()?;

    let project = inner
        .into_iter()
        .find(|p| p.name == project_name)
        .with_context(|| format!("Project '{project_name}' not found in workspace"))?;

    let sh = Shell::new()?;

    project.build_fixtures(&sh)?;

    sh.change_dir(project.root);
    cmd!(
        sh,
        "cargo +nightly llvm-cov --all-features --doctests --html"
    )
    .run()
    .with_context(|| format!("Project: {project_name}"))?;

    Ok(())
}
