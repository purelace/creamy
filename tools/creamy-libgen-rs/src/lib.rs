#![allow(clippy::too_many_lines)]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::missing_errors_doc)]

pub mod libgen {
    pub use creamy_libgen::prelude::*;
}

mod api;
mod args;
mod derive;
mod dispatcher;
pub mod script;
mod symbols;

use std::{fmt::Display, io::Write as IoWrite};

use creamy_libgen::{
    prelude::*,
    proxy::{EnrichedMessageSymbol, EnrichedStructSymbol, Flag, MessageType},
};
use genco::{lang::rust::Tokens, quote};

use self::{args::Args, script::ApiOutput};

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
    output: ApiOutput,
}

impl<W: IoWrite> RustGen<W> {
    pub fn new(args: Args, api_output: ApiOutput, mut writer: W) -> Self {
        let _ = writer.write("#[allow(unused)]\n".as_bytes());
        let module = Module {
            access: Access::Crate,
            name: args.module_name.clone(),
            tokens: vec![],
        };
        Self {
            args,
            modules: vec![module],
            writer,
            output: api_output,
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
        self.push_tokens(api::generate_api(&self.args, &self.output, data));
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

fn path_to_string(module_name: &str, path: &Path) -> String {
    match path {
        Path::Global { name } => name.clone(),
        Path::Absolute { components } => {
            format!("crate::{module_name}::{}", components.join("::"))
        }
    }
}
