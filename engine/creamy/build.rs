use creamy_libgen_rs::script::{
    ApiOutput::ApiScanner, Derives, GeneratorSettings, RootDirectory, Target, generate_code,
};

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

    generate_code(
        GeneratorSettings {
            file_name: Some("math_plugin".into()),
            root_directory: RootDirectory::Custom {
                path: "tests/plugin".into(),
            },
            module_name: Some(String::from("executor")),
            target: Target::Plugin {
                output: ApiScanner {
                    engine_core_path: "creamy::core",
                },
            },
            sdk_path: "creamy::sdk",
            derive: Derives::default(),
        },
        &outdir,
    )?;

    generate_code(
        GeneratorSettings {
            file_name: Some("math_provider".into()),
            root_directory: RootDirectory::Custom {
                path: "tests/provider".into(),
            },
            module_name: Some(String::from("calculator")),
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
