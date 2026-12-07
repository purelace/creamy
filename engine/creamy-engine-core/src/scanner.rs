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

pub trait ApiScanner {
    fn scan_manifest(&mut self, manifest_symbol: &str) -> Option<&[u8]>;
    fn scan_api(
        &mut self,
        name_symbol: &str,
        contract_symbol: &str,
        stable_symbol: &str,
        extension_symbol: &str,
        experimental_symbol: &str,
    ) -> ProtocolApi;
}

impl<T: ApiScanner> ApiScanner for alloc::boxed::Box<T> {
    fn scan_manifest(&mut self, manifest_symbol: &str) -> Option<&[u8]> {
        self.as_mut().scan_manifest(manifest_symbol)
    }

    fn scan_api(
        &mut self,
        name_symbol: &str,
        contract_symbol: &str,
        stable_symbol: &str,
        extension_symbol: &str,
        experimental_symbol: &str,
    ) -> ProtocolApi {
        self.as_mut().scan_api(
            name_symbol,
            contract_symbol,
            stable_symbol,
            extension_symbol,
            experimental_symbol,
        )
    }
}
