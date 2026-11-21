mod bitset;
mod r#enum;
mod flags;
mod message;
mod object;
mod stream;
mod r#struct;

pub use bitset::generate_bitset;
use creamy_libgen::{
    SymbolIterator,
    prelude::SpecialType,
    proxy::{EnrichedFieldSymbol, EnrichedFieldType},
};
pub use r#enum::generate_enum;
pub use flags::generate_flags;
use genco::{lang::rust::Tokens, quote};
pub use message::generate_single_message;
pub use object::{generate_lightweight_object, generate_object};
pub use stream::generate_stream_message;
pub use r#struct::generate_struct;

use crate::{Args, path_to_string};

fn field_entry(name: &str, kind: &str, is_padding: bool) -> Tokens {
    if is_padding {
        let t: Tokens = quote!($name: $kind);
        let x = format!("\n/* {} */\n", t.to_string().unwrap());
        quote! {
            $(x)
        }
    } else {
        quote! {
            pub $name: $kind,
        }
    }
}

fn generate_lightweight_fields<'s, I: SymbolIterator<EnrichedFieldSymbol<'s>>>(
    args: &Args,
    iter: I,
) -> Tokens {
    let fields = iter
        .map(|f| {
            let kind = match f.kind {
                EnrichedFieldType::Type { name } => path_to_string(&name),
                EnrichedFieldType::StaticArray { kind, len } => {
                    format!("[{}; {len}]", path_to_string(&kind))
                }
                EnrichedFieldType::Special(SpecialType::Array) => args.array_path(),
                _ => unreachable!(),
            };

            field_entry(&f.name, &kind, f.metadata.padding)
        })
        .collect::<Vec<_>>();

    quote! {
        $fields
    }
}
