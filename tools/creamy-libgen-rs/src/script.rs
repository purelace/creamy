use std::{ffi::OsStr, path::PathBuf, process::Command};

use creamy_libgen::{Codegen, ProtocolLibrary};

use crate::{Args, RustGen};

pub fn generate_code(
    project_root: impl AsRef<std::path::Path>,
    file_name: Option<&str>,
    outdir: impl AsRef<std::path::Path>,
    args: Args,
) -> Result<(), Box<dyn std::error::Error>> {
    let directory = project_root.as_ref().join(".creamy");
    let protocols = directory.join("definitions");

    let working_dir = std::env::current_dir()?;
    let protocols: PathBuf = working_dir.join(protocols);

    let mut library =
        ProtocolLibrary::new(&std::fs::read_to_string(directory.join("manifest.toml"))?);
    library.load_all(&protocols)?;

    let mut outdir = outdir.as_ref().to_owned();
    outdir.push(file_name.unwrap_or_else(|| library.manifest().name()));
    outdir.set_extension("rs");

    let mut codegen = Codegen::new(library, args.target);
    let mut rs_gen = RustGen::new(args, std::fs::File::create(&outdir)?);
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
