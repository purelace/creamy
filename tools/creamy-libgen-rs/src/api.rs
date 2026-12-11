use creamy_libgen::prelude::{LinkSectionEntry, LinkSections, ProtocolEntry};
use genco::{lang::rust::Tokens, quote, tokens::quoted};

use crate::{args::Args, script::ApiOutput};

fn bytes_to_token(hash: &[u8]) -> Tokens {
    quote! {
        [$(for b in hash join (, ) => $(format!("0x{b:02x}")))]
    }
}

fn generate_api_symbols(data: LinkSections) -> Tokens {
    let mut tokens = vec![];

    let section = data.protocol.link_section;

    if let Some(manifest_section) = data.manifest {
        let manifest = manifest_section.symbol_name;
        let bytes = bytes_to_token(&manifest_section.bytes);
        let len = manifest_section.bytes.len();
        tokens.push(quote! {
            #[used]
            #[unsafe(no_mangle)]
            #[unsafe(link_section = $(quoted(section)))]
            static $manifest: [u8; $len] = $bytes;
        });
    }

    for ProtocolEntry {
        name,
        contract,
        link_section,
    } in data.protocol.entries
    {
        let name_bytes = bytes_to_token(&name.bytes);
        let name_len = name.bytes.len();
        let name = name.symbol_name;

        let bytes = bytes_to_token(&contract.bytes);
        let contract_len = contract.bytes.len();
        let contract = &contract.symbol_name;
        tokens.push(quote! {
            #[used]
            #[unsafe(no_mangle)]
            #[unsafe(link_section = $(quoted(section)))]
            pub static $contract: [u8; $contract_len] = $bytes;

            #[used]
            #[unsafe(no_mangle)]
            #[unsafe(link_section = $(quoted(section)))]
            pub static $name: [u8; $name_len] = $name_bytes;
        });

        for LinkSectionEntry {
            symbol_name,
            api_name: _,
            hash,
        } in link_section
        {
            let symbol_name = &symbol_name;
            let hash = bytes_to_token(&hash);
            tokens.push(quote! {
                #[used]
                #[unsafe(no_mangle)]
                #[unsafe(link_section = $(quoted(section)))]
                pub static $symbol_name: [u8; 32] = $hash;
            });
        }
    }

    quote!($tokens)
}

fn generate_api_scanner(args: &Args, data: &LinkSections) -> Tokens {
    let trait_path = args.api_scanner_trait_path();
    let protocol_api_path = &args.protocol_api_path();
    let access_path = &args.access_path();

    let mut name_branches = vec![];
    let mut contract_branches = vec![];
    let mut stable_branches = vec![];

    for (
        index,
        ProtocolEntry {
            name,
            contract,
            link_section,
        },
    ) in data.protocol.entries.iter().enumerate()
    {
        let index = index + 2;
        let bytes = &name.bytes[4..];
        let name = String::from_utf8_lossy(bytes);
        let key = format!("__CREAMY_API_NAME{index}");
        name_branches.push(quote!($(quoted(key)) => Some($(quoted(name)).to_string()), ));

        let key = format!("__CREAMY_API_CONTRACT{index}");
        let [access, provide] = contract.bytes;
        contract_branches.push(quote!($(quoted(key)) => Some(($access_path::from_byte($access).unwrap(), $provide == 1u8)), ));

        let key = format!("__CREAMY_API_STABLE_HASH{index}");
        let LinkSectionEntry { hash, .. } = link_section[0];
        let hash = bytes_to_token(&hash);
        stable_branches.push(quote!($(quoted(key)) => Some($hash), ));
    }

    quote! {
        extern crate alloc;
        use alloc::string::String;

        fn get_name(symbol: &str) -> Option<String> {
            match symbol {
                $name_branches
                _ => None,
            }
        }

        fn get_contract(symbol: &str) -> Option<($access_path, bool)> {
            match symbol {
                $contract_branches
                _ => None,
            }
        }

        fn get_stable(symbol: &str) -> Option<[u8; 32]> {
            match symbol {
                $stable_branches
                _ => None,
            }
        }

        pub struct Scanner<P>(core::marker::PhantomData<P>);
        impl<P> Default for Scanner<P> {
            fn default() -> Self {
                Self(core::marker::PhantomData)
            }
        }

        impl<P> $trait_path for Scanner<P> {
            type Module = P;
            fn scan_manifest<'a>(&mut self, _: &'a mut Self::Module, _: &str) -> Option<&'a [u8]> {
                None
            }

            fn scan_api(
                &mut self,
                _: &mut Self::Module,
                name_symbol: &str,
                contract_symbol: &str,
                stable_symbol: &str,
                _extension_symbol: &str,
                _experimental_symbol: &str,
            ) -> $protocol_api_path {
                $protocol_api_path {
                    name: get_name(name_symbol),
                    contract: get_contract(contract_symbol),
                    stable: get_stable(stable_symbol),
                    extension: None,
                    experimental: None,
                }
            }
        }
    }
}

pub fn generate_api(args: &Args, output: &ApiOutput, data: LinkSections) -> Tokens {
    match output {
        ApiOutput::StaticSymbols => generate_api_symbols(data),
        ApiOutput::ApiScanner { .. } => generate_api_scanner(args, &data),
    }
}
