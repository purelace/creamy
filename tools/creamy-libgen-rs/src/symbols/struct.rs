use creamy_libgen::{
    SymbolIterator,
    proxy::{EnrichedFieldSymbol, EnrichedFieldType, EnrichedStructSymbol},
};
use genco::{lang::rust::Tokens, quote};

use super::field_entry;
use crate::{args::Args, derive::generate_derive, path_to_string, symbols::generate_docs};

pub fn generate_struct<'s, I>(args: &Args, symbol: &EnrichedStructSymbol<'s, I>) -> Tokens
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let name = symbol.name;
    let docs = generate_docs(symbol.docs);
    let derives = generate_derive(
        args,
        &[
            args.binary_write_derive_path(),
            args.binary_read_derive_path(),
        ],
    );
    let array = args.array_path();
    let fields = symbol
        .fields
        .clone()
        .map(|f| {
            let t = match f.kind {
                EnrichedFieldType::Type { name } => path_to_string(&name),
                EnrichedFieldType::StaticArray { kind, len } => {
                    format!("[{}; {len}]", path_to_string(&kind))
                }
                EnrichedFieldType::HeapArray { kind } => {
                    format!("{array}<{}>", path_to_string(&kind))
                }
                EnrichedFieldType::Special(_) => unreachable!(),
            };
            field_entry(f.name, &t, f.metadata.padding, &f.docs)
        })
        .collect::<Vec<_>>();

    quote! {
        $docs
        $derives
        #[repr(C)]
        pub struct $name {
            $fields
        }
    }
}
