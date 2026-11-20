mod bitset;
mod r#enum;
mod flags;
mod message;
mod object;
mod stream;
mod r#struct;

pub use bitset::generate_bitset;
pub use r#enum::generate_enum;
pub use flags::generate_flags;
pub use message::generate_single_message;
pub use object::generate_object;
pub use stream::generate_stream_message;
pub use r#struct::generate_struct;

fn field_entry(name: &str, kind: &str, is_padding: bool) -> genco::lang::rust::Tokens {
    if is_padding {
        let t: genco::lang::rust::Tokens = genco::quote!($name: $kind);
        let x = format!("\n/* {} */\n", t.to_string().unwrap());
        genco::quote! {
            $(x)
        }
    } else {
        genco::quote! {
            pub $name: $kind,
        }
    }
}
