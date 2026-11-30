use creamy_libgen::{
    SymbolIterator,
    proxy::{
        EnrichedFieldSymbol, EnrichedFieldType, EnrichedStructSymbol, EnrichedStructViewSymbol,
    },
};
use genco::{lang::rust::Tokens, quote};

use super::field_entry;
use crate::{args::Args, derive::generate_derive, path_to_string, symbols::generate_view_fields};

pub fn generate_struct_view<'s, I>(args: &Args, symbol: EnrichedStructViewSymbol<'s, I>) -> Tokens
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let name = symbol.name;
    let fields = generate_view_fields(args, symbol.fields);
    quote! {
        #[repr(C)]
        pub struct $(name) {
            $fields
        }
    }
}

pub fn generate_struct<'s, I>(args: &Args, symbol: &EnrichedStructSymbol<'s, I>) -> Tokens
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let name = symbol.name;
    let derives = generate_derive(args, &[]);
    let fields = symbol
        .fields
        .clone()
        .map(|s| {
            let t = match s.kind {
                EnrichedFieldType::Type { name } => path_to_string(&name),
                EnrichedFieldType::StaticArray { kind, len } => {
                    format!("[{}; {len}]", path_to_string(&kind))
                }
                EnrichedFieldType::HeapArray { kind } => {
                    format!("&'a [{}]", path_to_string(&kind))
                }
                EnrichedFieldType::Special(_) => unreachable!(),
            };
            field_entry(&s.name, &t, s.metadata.padding)
        })
        .collect::<Vec<_>>();

    quote! {
        $derives
        #[repr(C)]
        pub struct $name$(if symbol.metadata.heap_ref {<'a>}) {
            $fields
        }
    }
}
