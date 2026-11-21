use creamy_libgen::{
    SymbolIterator,
    proxy::{
        EnrichedFieldSymbol, EnrichedFieldType, EnrichedLightweightObjectSymbol,
        EnrichedObjectSymbol,
    },
};
use genco::{lang::rust::Tokens, quote};

use super::field_entry;
use crate::{
    args::Args, derive::generate_derive, path_to_string, symbols::generate_lightweight_fields,
};

pub fn generate_lightweight_object<'s, I>(
    args: &Args,
    symbol: EnrichedLightweightObjectSymbol<'s, I>,
) -> Tokens
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let name = symbol.name;
    let fields = generate_lightweight_fields(args, symbol.fields);
    quote! {
        #[repr(C)]
        pub struct $(name) {
            $fields
        }
    }
}

pub fn generate_object<'s, I>(args: &Args, symbol: &EnrichedObjectSymbol<'s, I>) -> Tokens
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
