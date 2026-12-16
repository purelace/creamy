use creamy_libgen::{
    SymbolIterator,
    proxy::{EnrichedFieldSymbol, EnrichedFieldType, EnrichedMessageSymbol},
};
use genco::{lang::rust::Tokens, quote};

use crate::{
    Args, path_to_string,
    symbols::{format_fields, generate_docs},
};

pub fn generate_stream_content<'s, I>(args: &Args, symbol: EnrichedMessageSymbol<'s, I>) -> Tokens
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let array = &args.array_path();
    let (sum, fields) = format_fields(args, symbol.fields.clone(), false);

    let mut params = Vec::new();
    let ctor_args = symbol
        .fields
        .filter_map(|f| {
            let name = f.name;

            if f.metadata.padding {
                return None;
            }

            let kind = match f.kind {
                EnrichedFieldType::Type { name, id: _ } => path_to_string(&args.module_name, &name),
                EnrichedFieldType::StaticArray { kind, len, id: _ } => {
                    format!("[{}; {len}]", path_to_string(&args.module_name, &kind))
                }
                EnrichedFieldType::HeapArray { kind, id: _ } => {
                    format!("{array}<{}>", path_to_string(&args.module_name, &kind))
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
                $sum
            }
        }
    }
}
