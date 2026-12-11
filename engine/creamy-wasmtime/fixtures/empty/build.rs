use creamy_libgen_rs::script::{
    ApiOutput, Derives, GeneratorSettings, RootDirectory, Target, generate_code,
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
            target: Target::Plugin {
                output: ApiOutput::StaticSymbols,
            },
            sdk_path: "creamy_sdk",
            derive: Derives::default(),
        },
        outdir,
    )
}
