use alloc::string::String;

use creamy_manifest::Package;

#[derive(Debug, PartialEq, Eq, Hash)]
pub enum Access {
    /// Single provider - many consumers
    Public = 0,

    /// Single provider - single consumer
    Private = 1,
}

impl Access {
    #[must_use]
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::Public),
            1 => Some(Self::Private),
            _ => None,
        }
    }
}

pub struct ProtocolApi {
    pub name: Option<String>,
    pub contract: Option<(Access, bool)>,
    pub stable: Option<[u8; 32]>,
    pub extension: Option<[u8; 32]>,
    pub experimental: Option<[u8; 32]>,
}

pub trait ApiScanner: Default {
    type Error: core::error::Error + Send + Sync + 'static;

    /// The underlying module representation inspected by this scanner
    type Module;

    /// Scans the given module for a package manifest associated with `manifest_symbol`.
    ///
    /// # Errors
    ///
    /// Implementors should return `Err(Self::Error)` if the manifest cannot be located,
    /// read, or parsed into a valid [`Package`].
    ///
    /// When an error is returned, the engine logs the failure, aborts the scanning process,
    /// and halts initialization.
    fn scan_manifest(
        &mut self,
        module: &mut Self::Module,
        manifest_symbol: &str,
    ) -> Result<Package, Self::Error>;

    /// Scans the given module and extracts protocol API definitions using the provided symbol names.
    ///
    /// # Errors
    ///
    /// Implementors should return `Err(Self::Error)` if the fatal error occurs.
    ///
    /// When an error is returned, the engine logs the failure, aborts the scanning process,
    /// and halts initialization.
    fn scan_api(
        &mut self,
        module: &mut Self::Module,
        name_symbol: &str,
        contract_symbol: &str,
        stable_symbol: &str,
        extension_symbol: &str,
        experimental_symbol: &str,
    ) -> Result<ProtocolApi, Self::Error>;
}

impl<T: ApiScanner> ApiScanner for alloc::boxed::Box<T> {
    type Error = T::Error;
    type Module = T::Module;

    fn scan_manifest(
        &mut self,
        module: &mut Self::Module,
        manifest_symbol: &str,
    ) -> Result<Package, Self::Error> {
        self.as_mut().scan_manifest(module, manifest_symbol)
    }

    fn scan_api(
        &mut self,
        module: &mut Self::Module,
        name_symbol: &str,
        contract_symbol: &str,
        stable_symbol: &str,
        extension_symbol: &str,
        experimental_symbol: &str,
    ) -> Result<ProtocolApi, Self::Error> {
        self.as_mut().scan_api(
            module,
            name_symbol,
            contract_symbol,
            stable_symbol,
            extension_symbol,
            experimental_symbol,
        )
    }
}
