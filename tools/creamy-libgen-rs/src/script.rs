use std::{ffi::OsStr, path::PathBuf, process::Command};

use creamy_libgen::{Codegen, ProtocolLibrary /*Target*/};

use crate::{RustGen, args::Args};

#[derive(Default)]
pub enum ApiOutput {
    #[default]
    StaticSymbols,
    ApiScanner {
        engine_core_path: &'static str,
    },
}

#[derive(Default)]
pub enum RootDirectory {
    #[default]
    Creamy,
    Custom {
        path: PathBuf,
    },
}

impl RootDirectory {
    fn get_directory(&self) -> PathBuf {
        match self {
            RootDirectory::Creamy => {
                PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join(".creamy")
            }
            RootDirectory::Custom { path } => path.clone(),
        }
    }
}

#[derive(Default)]
pub struct Derives {
    pub eq: bool,
    pub ord: bool,
    pub hash: bool,
}

pub enum Target {
    Plugin {
        output: ApiOutput,
    },
    #[doc(hidden)]
    Sdk,
    #[doc(hidden)]
    Engine,
}

fn to_lib_target(target: &Target) -> creamy_libgen::Target {
    match target {
        Target::Plugin { .. } => creamy_libgen::Target::Plugin,
        Target::Sdk => creamy_libgen::Target::Sdk,
        Target::Engine => creamy_libgen::Target::Engine,
    }
}

pub struct GeneratorSettings {
    pub file_name: Option<String>,
    pub module_name: Option<String>,
    pub root_directory: RootDirectory,

    pub target: Target,
    pub sdk_path: &'static str,
    pub derive: Derives,
}

pub fn generate_code(
    settings: GeneratorSettings,
    outdir: impl AsRef<std::path::Path>,
) -> Result<(), Box<dyn std::error::Error>> {
    let directory = settings.root_directory.get_directory().canonicalize()?;
    let protocols = directory.join("definitions");

    let mut library =
        ProtocolLibrary::new(&std::fs::read_to_string(directory.join("manifest.toml"))?);
    library.load_all(&protocols)?;

    let mut outdir = outdir.as_ref().to_owned();
    outdir.push(
        settings
            .file_name
            .unwrap_or_else(|| library.manifest().name().to_string()),
    );
    outdir.set_extension("rs");

    let mut codegen = Codegen::new(library, to_lib_target(&settings.target));
    let mut rs_gen = RustGen::new(
        Args {
            eq: settings.derive.eq,
            ord: settings.derive.ord,
            hash: settings.derive.hash,
            creamy_sdk_path: settings.sdk_path,
            engine_core_path: match settings.target {
                Target::Plugin {
                    output: ApiOutput::ApiScanner { engine_core_path },
                } => engine_core_path,
                Target::Plugin {
                    output: ApiOutput::StaticSymbols,
                }
                | Target::Sdk
                | Target::Engine => "",
            },
            module_name: settings
                .module_name
                .unwrap_or_else(|| String::from("generated")),
        },
        match settings.target {
            Target::Plugin { output } => output,
            Target::Sdk | Target::Engine => ApiOutput::StaticSymbols,
        },
        std::fs::File::create(&outdir)?,
    );
    codegen.run(&mut rs_gen)?;

    let _ = Command::new("rustfmt").arg(outdir).status();

    for entry in std::fs::read_dir(protocols)?.filter_map(|result| {
        if let Ok(entry) = result
            && entry.path().extension() == Some(OsStr::new("xml"))
        {
            return Some(entry);
        }

        None
    }) {
        println!("cargo:rerun-if-changed={}", entry.path().display());
    }

    Ok(())
}
