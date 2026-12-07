#![allow(clippy::too_many_lines)]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::missing_errors_doc)]

pub mod libgen {
    pub use creamy_libgen::prelude::*;
}

mod args;
mod derive;
mod dispatcher;
pub mod script;
mod symbols;

use std::{fmt::Display, io::Write as IoWrite};

pub use args::Args;
use creamy_libgen::{
    prelude::*,
    proxy::{EnrichedMessageSymbol, EnrichedStructSymbol, Flag, MessageType},
};
use genco::{lang::rust::Tokens, quote, tokens::quoted};
pub use libgen::Target;

enum Access {
    Pub,
    Crate,
}
impl Display for Access {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Access::Pub => write!(f, "pub"),
            Access::Crate => write!(f, "pub(crate)"),
        }
    }
}

struct Module {
    access: Access,
    name: String,
    tokens: Vec<Tokens>,
}

impl Module {
    fn into_tokens(self) -> Tokens {
        let a = self.access.to_string();
        let n = self.name;
        let t = self.tokens;
        quote! {
            $a mod $n {
                $t
            }
        }
    }
}

pub struct RustGen<W: IoWrite> {
    args: Args,
    modules: Vec<Module>,
    writer: W,
}

impl<W: IoWrite> RustGen<W> {
    pub fn new(args: Args, mut writer: W) -> Self {
        let _ = writer.write("#[allow(unused)]\n".as_bytes());
        Self {
            args,
            modules: vec![],
            writer,
        }
    }

    fn push_tokens(&mut self, tokens: Tokens) {
        self.modules.last_mut().unwrap().tokens.push(tokens);
    }
}

impl<'s, W: IoWrite> CodeGenerator<'s> for RustGen<W> {
    fn start_protocol(&mut self, protocol: &'s str, id: Option<u8>) {
        let access = if self.modules.is_empty() {
            Access::Crate
        } else {
            Access::Pub
        };

        let id = if let Some(id) = id {
            quote! {
                pub const ID: u8 = $id;
            }
        } else {
            quote! {}
        };

        self.modules.push(Module {
            access,
            name: protocol.to_string(),
            tokens: vec![id],
        });
    }

    fn generate_message<F>(&mut self, symbol: EnrichedMessageSymbol<'s, F>)
    where
        F: SymbolIterator<EnrichedFieldSymbol<'s>>,
    {
        let tokens = match &symbol.message_type {
            MessageType::Single => symbols::generate_single_message(&self.args, &symbol),
            MessageType::Stream { .. } => symbols::generate_stream_module(&self.args, symbol),
        };
        self.push_tokens(tokens);
    }

    fn generate_flags<I>(&mut self, symbol: EnrichedFlagsSymbol<'s, I>)
    where
        I: SymbolIterator<Flag<'s>>,
    {
        self.push_tokens(symbols::generate_flags(&self.args, symbol));
    }

    fn generate_enum<I>(&mut self, symbol: EnrichedEnumSymbol<'s, I>)
    where
        I: Iterator<Item = EnrichedVariantSymbol<'s>>,
    {
        self.push_tokens(symbols::generate_enum(&self.args, symbol));
    }

    fn generate_struct<I>(&mut self, symbol: EnrichedStructSymbol<'s, I>)
    where
        I: SymbolIterator<EnrichedFieldSymbol<'s>>,
    {
        self.push_tokens(symbols::generate_struct(&self.args, &symbol));
    }

    fn end_protocol(&mut self) {
        if self.modules.len() <= 1 {
            return;
        }

        let protocol = self.modules.pop().unwrap().into_tokens();
        self.modules.last_mut().unwrap().tokens.push(protocol);
    }

    fn generate_dispatcher<P, M>(&mut self, protocols: P, messages: M)
    where
        P: Iterator<Item = Path>,
        M: Iterator<Item = creamy_libgen::Message>,
    {
        let tokens = dispatcher::generate_dispatcher(&self.args, protocols, messages);
        self.push_tokens(tokens);
    }

    //FIX: hide symbols from the user
    fn generate_link_section(&mut self, data: LinkSections) {
        let section = data.protocol.link_section;

        if let Some(manifest_section) = data.manifest {
            let manifest = manifest_section.symbol_name;
            let bytes = bytes_to_token(&manifest_section.bytes);
            let len = manifest_section.bytes.len();
            self.push_tokens(quote! {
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
            self.push_tokens(quote! {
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
                self.push_tokens(quote! {
                    #[used]
                    #[unsafe(no_mangle)]
                    #[unsafe(link_section = $(quoted(section)))]
                    pub static $symbol_name: [u8; 32] = $hash;
                });
            }
        }
    }

    fn flush(&mut self) -> GenResult {
        assert_eq!(self.modules.len(), 1);
        if let Some(global_module) = self.modules.pop() {
            let content = global_module.into_tokens().to_string()?;
            self.writer.write_all(content.as_bytes())?;
            self.writer.flush()?;
            Ok(())
        } else {
            panic!("Missing protocol");
        }
    }
}

fn bytes_to_token(hash: &[u8]) -> Tokens {
    quote! {
        [$(for b in hash join (, ) => $(format!("0x{b:02x}")))]
    }
}

fn path_to_string(path: &Path) -> String {
    match path {
        Path::Global { name } => name.clone(),
        Path::Absolute { components } => {
            format!("crate::generated::{}", components.join("::"))
        }
    }
}
