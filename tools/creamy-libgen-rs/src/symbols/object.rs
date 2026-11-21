use creamy_libgen::{
    SymbolIterator,
    proxy::{EnrichedFieldSymbol, EnrichedFieldType, EnrichedObjectSymbol},
};
use genco::{lang::rust::Tokens, quote};

use super::field_entry;
use crate::{args::Args, derive::generate_derive, path_to_string};

fn generate_lightweight_object<'s, I>(args: &Args, symbol: &EnrichedObjectSymbol<'s, I>) -> Tokens
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let fields = symbol
        .fields
        .clone()
        .map(|f| {
            let name = f.name;
            let kind = match f.kind {
                EnrichedFieldType::Type { name } => path_to_string(&name),
                EnrichedFieldType::StaticArray { kind, len } => {
                    format!("[{kind}; {len}]")
                }
                EnrichedFieldType::HeapArray { .. } => args.array_path(),
                EnrichedFieldType::Special(_) => unreachable!(),
            };

            field_entry(&name, &kind, f.metadata.padding)
        })
        .collect::<Vec<_>>();

    let name = symbol.name;
    quote! {
        #[repr(C)]
        pub struct $(name)Lightweight {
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
                EnrichedFieldType::StaticArray { kind, len } => format!("[{kind}; {len}]"),
                EnrichedFieldType::HeapArray { kind } => {
                    format!("&'a [{kind}]")
                }
                EnrichedFieldType::Special(_) => unreachable!(),
            };
            field_entry(&s.name, &t, s.metadata.padding)
        })
        .collect::<Vec<_>>();

    let lightweight = generate_lightweight_object(args, symbol);

    quote! {
        $derives
        #[repr(C)]
        pub struct $name$(if symbol.metadata.heap_ref {<'a>}) {
            $fields
        }

        $lightweight
    }
}
