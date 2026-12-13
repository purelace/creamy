use std::path::PathBuf;

use garde::Validate;
use serde::Deserialize;

use super::path::to_absolute_path;

#[allow(clippy::trivially_copy_pass_by_ref)]
fn check_path(path: &str, _: &()) -> garde::Result {
    match to_absolute_path(path) {
        Ok(_) => Ok(()),
        Err(e) => Err(garde::Error::new(e)),
    }
}

#[derive(Deserialize, Validate, Clone)]
pub struct LoaderConfig {
    #[garde(custom(check_path))]
    pub plugin_directory: String,
}

impl Default for LoaderConfig {
    fn default() -> Self {
        Self {
            plugin_directory: "plugins".into(),
        }
    }
}

impl LoaderConfig {
    /// Validates `Self`, returning an `Err` with an aggregate of all errors if
    /// the validation failed.
    ///
    /// # Errors
    ///
    /// This function will return an error if config is not valid.
    #[allow(clippy::missing_panics_doc)]
    pub fn into_valid(self) -> Result<ValidLoaderConfig, garde::Report> {
        self.validate()?;

        Ok(ValidLoaderConfig {
            plugin_directory: to_absolute_path(&self.plugin_directory)
                .expect("plugin_directory must be valid because self.validate() already passed"),
        })
    }
}

#[derive(Clone)]
pub struct ValidLoaderConfig {
    pub(crate) plugin_directory: PathBuf,
}
