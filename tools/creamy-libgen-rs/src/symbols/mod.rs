mod r#enum;
mod flags;
mod message;
mod stream;
mod r#struct;

pub use r#enum::generate_enum;
pub use flags::generate_flags;
use genco::{lang::rust::Tokens, quote};
pub use message::generate_single_message;
pub use stream::generate_stream_module;
pub use r#struct::generate_struct;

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

fn generate_docs(docs: &[String]) -> Tokens {
    let lines = docs.iter().map(|s| format!("/// {s}")).collect::<Vec<_>>();
    quote!($lines)
}
