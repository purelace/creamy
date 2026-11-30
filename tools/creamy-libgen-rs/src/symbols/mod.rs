mod r#enum;
mod flags;
mod message;
mod stream;
mod r#struct;

use creamy_libgen::{
    SymbolIterator,
    prelude::SpecialType,
    proxy::{EnrichedFieldSymbol, EnrichedFieldType},
};
pub use r#enum::generate_enum;
pub use flags::generate_flags;
use genco::{lang::rust::Tokens, quote};
pub use message::generate_single_message;
pub use stream::generate_stream_module;
pub use r#struct::{generate_struct, generate_struct_view};

use crate::{Args, path_to_string};

fn field_entry(name: &str, kind: &str, is_padding: bool, docs: &[String]) -> Tokens {
    if is_padding {
        let t: Tokens = quote!($name: $kind);
        let x = format!("\n/* {} */\n", t.to_string().unwrap());
        quote! {
            $(x)
        }
    } else {
        let docs = generate_docs(docs);
        quote! {
            $docs
            pub $name: $kind,
        }
    }
}

fn generate_view_fields<'s, I: SymbolIterator<EnrichedFieldSymbol<'s>>>(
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

            field_entry(f.name, &kind, f.metadata.padding, &f.docs)
        })
        .collect::<Vec<_>>();

    quote! {
        $fields
    }
}

fn generate_docs(docs: &[String]) -> Tokens {
    let lines = docs.iter().map(|s| format!("/// {s}")).collect::<Vec<_>>();
    quote!($lines)
}
