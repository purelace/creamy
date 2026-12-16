mod r#enum;
mod flags;
mod message;
mod stream;
mod r#struct;

use creamy_libgen::{
    prelude::is_builtin_type,
    proxy::{EnrichedFieldSymbol, EnrichedFieldType},
};
pub use r#enum::generate_enum;
pub use flags::generate_flags;
use genco::{lang::rust::Tokens, quote};
pub use message::generate_single_message;
pub use stream::generate_stream_module;
pub use r#struct::generate_struct;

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

fn generate_docs(docs: &[String]) -> Tokens {
    let lines = docs.iter().map(|s| format!("/// {s}")).collect::<Vec<_>>();
    quote!($lines)
}

fn build_sum(items: Vec<String>) -> String {
    let sum = items
        .into_iter()
        .reduce(|acc, next| format!("{acc}.and_then(|a| {next}.and_then(|b| a.checked_add(b)))"))
        .unwrap_or_else(|| "Some(0usize)".to_string());

    format!("{sum}.and_then(|v| u32::try_from(v).ok())")
}

fn format_fields<'a>(
    args: &Args,
    fields: impl Iterator<Item = EnrichedFieldSymbol<'a>>,
    include_paddings: bool,
) -> (String, Vec<Tokens>) {
    let array = args.array_path();
    let mut size = vec![];
    let fields = fields
        .filter_map(|f| {
            if f.metadata.padding {
                return None;
            }

            let t = match f.kind {
                EnrichedFieldType::Type { name, id } => {
                    let path = path_to_string(&args.module_name, &name);
                    size.push(if is_builtin_type(id) {
                        format!("Some(size_of::<{path}>())")
                    } else {
                        format!("{path}::size_in_bytes().map(|v| v as usize)")
                    });
                    path
                }
                EnrichedFieldType::StaticArray { kind, len, id } => {
                    let path = path_to_string(&args.module_name, &kind);
                    let array = format!("[{path}; {len}]");
                    size.push(if is_builtin_type(id) {
                        format!("Some(size_of::<{path}>())")
                    } else {
                        format!("{path}::size_in_bytes().map(|v| v as usize).and_then(|v| v.checked_mul({len}))")
                    });
                    array
                }
                EnrichedFieldType::HeapArray { kind, id: _ } => {
                    size.push(String::from("Some(size_of::<u32>())"));
                    size.push(format!(
                        "self.{}.size_in_bytes().map(|v| v as usize)",
                        f.name
                    ));
                    format!("{array}<{}>", path_to_string(&args.module_name, &kind))
                }
                EnrichedFieldType::Special(_) => unreachable!(),
            };
            Some(field_entry(f.name, &t, f.metadata.padding && !include_paddings, &f.docs))
        })
        .collect::<Vec<_>>();

    (build_sum(size), fields)
}
