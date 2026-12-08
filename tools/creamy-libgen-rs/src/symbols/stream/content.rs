use creamy_libgen::{
    SymbolIterator,
    proxy::{EnrichedFieldSymbol, EnrichedFieldType, EnrichedMessageSymbol},
};
use genco::{lang::rust::Tokens, quote};

use crate::{
    Args, path_to_string,
    symbols::{field_entry, generate_docs},
};

pub fn build_sum(items: Vec<String>) -> String {
    let sum = items
        .into_iter()
        .reduce(|acc, next| format!("{acc}.and_then(|a| {next}.and_then(|b| a.checked_add(b)))"))
        .unwrap_or_else(|| "Some(0usize)".to_string());

    format!("{sum}.and_then(|v| u32::try_from(v).ok())")
}

pub fn generate_stream_content<'s, I>(args: &Args, symbol: EnrichedMessageSymbol<'s, I>) -> Tokens
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let array = &args.array_path();
    let mut size = Vec::new();

    let fields = symbol
        .fields
        .clone()
        .filter_map(|f| {
            if f.metadata.padding {
                return None;
            }

            let name = &f.name;
            let kind = match f.kind {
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
                        | "u128" | "f32" | "f64" | "bool" => format!("Some(size_of::<{array}>())"),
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

            Some(field_entry(name, &kind, f.metadata.padding, &f.docs))
        })
        .collect::<Vec<_>>();

    let mut params = Vec::new();
    let ctor_args = symbol
        .fields
        .filter_map(|f| {
            let name = f.name;

            if f.metadata.padding {
                return None;
            }

            let kind = match f.kind {
                EnrichedFieldType::Type { name } => path_to_string(&name),
                EnrichedFieldType::StaticArray { kind, len } => {
                    format!("[{}; {len}]", path_to_string(&kind))
                }
                EnrichedFieldType::HeapArray { kind } => {
                    format!("{array}<{}>", path_to_string(&kind))
                }
                EnrichedFieldType::Special(_) => unreachable!(),
            };

            params.push(quote!($name,));
            Some(quote! {
                $name: $kind,
            })
        })
        .collect::<Vec<_>>();

    let name = symbol.name;
    let dispatch_value = symbol.dispatch_value;
    let protocol = symbol.protocol;
    let kind = symbol.kind;
    let docs = generate_docs(symbol.docs);
    let stream_message_trait = args.stream_message_trait_path();
    let protocol_id = &args.protocol_id_path();
    let reader = args.binary_read_derive_path();
    let writer = args.binary_write_derive_path();
    let size = build_sum(size);
    let stream = args.stream_impl_path();
    let message_trait = args.message_trait_path();
    quote! {
        $docs
        #[derive($reader, $writer)]
        #[repr(C)]
        pub struct $name {
            $fields
        }

        impl $name {
            #[doc(hidden)]
            pub const DISPATCH_VALUE: u32 = $dispatch_value;
            pub const fn new($ctor_args) -> Self {
                Self {
                    $params
                }
            }
        }

        impl $message_trait for $name {
            const PROTOCOL: $protocol_id = $protocol_id::new_u8($protocol).unwrap();
            const KIND: u8 = $kind;
            type Type = $stream;
        }

        impl $stream_message_trait for $name {
            #[inline(always)]
            fn size_in_bytes(&self) -> Option<u32> {
                $size
            }
        }
    }
}
