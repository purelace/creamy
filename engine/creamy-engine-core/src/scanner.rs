use alloc::string::String;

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
    type Module;
    fn scan_manifest<'a>(
        &mut self,
        module: &'a mut Self::Module,
        manifest_symbol: &str,
    ) -> Option<&'a [u8]>;
    fn scan_api(
        &mut self,
        module: &mut Self::Module,
        name_symbol: &str,
        contract_symbol: &str,
        stable_symbol: &str,
        extension_symbol: &str,
        experimental_symbol: &str,
    ) -> ProtocolApi;
}

impl<T: ApiScanner> ApiScanner for alloc::boxed::Box<T> {
    type Module = T::Module;
    fn scan_manifest<'a>(
        &mut self,
        module: &'a mut Self::Module,
        manifest_symbol: &str,
    ) -> Option<&'a [u8]> {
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
    ) -> ProtocolApi {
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
