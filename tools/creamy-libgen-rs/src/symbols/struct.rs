use creamy_libgen::proxy::{EnrichedFieldSymbol, EnrichedFieldType, EnrichedStructSymbol};
use genco::{lang::rust::Tokens, quote};

use crate::{args::Args, derive::generate_derive, path_to_string, symbols::field_entry};

pub fn generate_struct<'s, I>(args: &Args, symbol: EnrichedStructSymbol<'s, I>) -> Tokens
where
    I: Iterator<Item = EnrichedFieldSymbol<'s>>,
{
    let name = symbol.name;
    let derives = generate_derive(args, &[]);
    let fields = symbol
        .fields
        .map(|s| {
            let n = s.name;
            let t = match s.kind {
                EnrichedFieldType::Type { name } => path_to_string(&name),
                EnrichedFieldType::StaticArray { kind, len } => {
                    format!("[{}; {len}]", path_to_string(&kind))
                }
                EnrichedFieldType::Special(_) | EnrichedFieldType::HeapArray { .. } => {
                    unreachable!()
                }
            };

            field_entry(&n, &t, s.metadata.padding)
        })
        .collect::<Vec<_>>();

    quote! {
        $derives
        #[repr(C)]
        pub struct $name {
            $fields
        }
    }
}
