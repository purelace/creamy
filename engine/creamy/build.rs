use std::{
    path::{Path, PathBuf},
    str::FromStr,
};

use creamy_libgen_rs::script::{
    ApiOutput::ApiScanner, Derives, GeneratorSettings, RootDirectory, Target, generate_code,
};

fn generate_test_code(
    outdir: &Path,
    file_name: &str,
    path: &str,
    module_name: &str,
) -> Result<(), Box<dyn core::error::Error>> {
    generate_code(
        GeneratorSettings {
            file_name: Some(file_name.to_string()),
            root_directory: RootDirectory::Custom {
                path: PathBuf::from_str(path)?,
            },
            module_name: Some(module_name.to_string()),
            target: Target::Plugin {
                output: ApiScanner {
                    engine_core_path: "creamy::core",
                },
            },
            sdk_path: "creamy::sdk",
            derive: Derives {
                eq: true,
                ord: true,
                hash: true,
            },
        },
        outdir,
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(outdir) = std::env::var_os("OUT_DIR") else {
        return Ok(());
    };
    generate_code(
        GeneratorSettings {
            file_name: None,
            root_directory: RootDirectory::Creamy,
            module_name: None,
            target: Target::Engine,
            sdk_path: "creamy_sdk",
            derive: Derives::default(),
        },
        &outdir,
    )?;

    generate_test_code(
        outdir.as_ref(),
        "math_plugin",
        "tests/load/plugin",
        "executor",
    )?;

    generate_test_code(
        outdir.as_ref(),
        "math_provider",
        "tests/load/provider",
        "calculator",
    )
}
