use creamy_libgen::{
    SymbolIterator,
    proxy::{EnrichedFieldSymbol, EnrichedFieldType, EnrichedStructSymbol},
};
use genco::{lang::rust::Tokens, quote};

use super::field_entry;
use crate::{
    args::Args,
    derive::generate_derive,
    path_to_string,
    symbols::{generate_docs, stream::build_sum},
};

pub fn generate_struct<'s, I>(args: &Args, symbol: &EnrichedStructSymbol<'s, I>) -> Tokens
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let array = args.array_path();
    let name = symbol.name;
    let docs = generate_docs(symbol.docs);
    let derives = generate_derive(
        args,
        &[
            args.binary_write_derive_path(),
            args.binary_read_derive_path(),
        ],
    );
    let mut size = vec![];
    let fields = symbol
        .fields
        .clone()
        .filter_map(|f| {
            if f.metadata.padding {
                return None;
            }

            let t = match f.kind {
                EnrichedFieldType::Type { name } => {
                    let path = path_to_string(&name);
                    let value = match path.as_str() {
                        "i8" | "i16" | "i32" | "i64" | "i128" | "u8" | "u16" | "u32" | "u64"
                        | "u128" | "f32" | "f64" | "bool" => format!("Some(size_of::<{path}>())"),
                        _ => format!("{path}::size_in_bytes().map(|v| v as usize)"),
                    };
                    size.push(value);
                    path
                }
                EnrichedFieldType::StaticArray { kind, len } => {
                    let path = path_to_string(&kind);
                    let array = format!("[{path}; {len}]");
                    let value = match path.as_str() {
                        "i8" | "i16" | "i32" | "i64" | "i128" | "u8" | "u16" | "u32" | "u64"
                        | "u128" | "f32" | "f64" | "bool"=> format!("Some(size_of::<{array}>())"),
                        _ => format!("{path}::size_in_bytes().map(|v| v as usize).and_then(|v| v.checked_mul({len}))"),
                    };
                    size.push(value);
                    array
                }
                EnrichedFieldType::HeapArray { kind } => {
                    size.push(String::from("Some(size_of::<u32>())"));
                    size.push(format!(
                        "self.{}.size_in_bytes().map(|v| v as usize)",
                        f.name
                    ));
                    format!("{array}<{}>", path_to_string(&kind))
                }
                EnrichedFieldType::Special(_) => unreachable!(),
            };
            Some(field_entry(f.name, &t, f.metadata.padding, &f.docs))
        })
        .collect::<Vec<_>>();

    let sum = build_sum(size);
    quote! {
        $docs
        $derives
        #[repr(C)]
        pub struct $name {
            $fields
        }

        impl $name {
            #[inline(always)]
            fn size_in_bytes() -> Option<u32> {
                $sum
            }
        }
    }
}
