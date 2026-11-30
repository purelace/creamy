use creamy_libgen::{
    SymbolIterator,
    proxy::{EnrichedFieldSymbol, EnrichedFieldType, EnrichedSerializationLayout},
};
use genco::{lang::rust::Tokens, quote};

use crate::{
    Args, path_to_string,
    symbols::{
        field_entry, generate_docs,
        stream::writer::generate_binary_writer_trait_impl_with_partial_slices,
    },
};

pub fn generate_stream_content<'s, I>(
    args: &Args,
    name: &str,
    docs: &[String],
    layout: EnrichedSerializationLayout,
    fields_iter: I,
    dispatch_value: u32,
    protocol: u8,
    kind: u8,
) -> Tokens
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let mut additional_size_content = Vec::new();

    let fields = fields_iter
        .clone()
        .map(|f| {
            let name = &f.name;
            let kind = match f.kind {
                EnrichedFieldType::Type { name } => path_to_string(&name),
                EnrichedFieldType::StaticArray { kind, len } => {
                    format!("[{}; {len}]", path_to_string(&kind))
                }
                EnrichedFieldType::HeapArray { kind } => {
                    //TODO: сделать проверку на переполнение
                    additional_size_content.push(format!("self.{}.len() as u32", f.name));
                    format!("alloc::boxed::Box<[{}]>", path_to_string(&kind))
                }
                EnrichedFieldType::Special(_) => unreachable!(),
            };

            field_entry(name, &kind, f.metadata.padding, &f.docs)
        })
        .collect::<Vec<_>>();

    let writer_impl = generate_binary_writer_trait_impl_with_partial_slices(args, name, layout);

    let mut additional_data = additional_size_content.join("+").clone();
    if additional_data.is_empty() {
        additional_data = String::from("0");
    }

    let mut params = Vec::new();
    let ctor_args = fields_iter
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
                    format!("alloc::boxed::Box<[{}]>", path_to_string(&kind))
                }
                EnrichedFieldType::Special(_) => unreachable!(),
            };

            params.push(quote!($name,));
            Some(quote! {
                $name: $kind,
            })
        })
        .collect::<Vec<_>>();

    let docs = generate_docs(docs);
    let stream_message_trait = args.stream_message_trait_path();
    let protocol_id = &args.protocol_id_path();
    quote! {
        $docs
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

        $writer_impl

        impl $stream_message_trait for $name {
            const PROTOCOL: $protocol_id = $protocol_id::new_u8($protocol).unwrap();
            const KIND: u8 = $kind;
            type View = $(name)View;

            fn additional_data(&self) -> u32 {
                $additional_data
            }
        }
    }
}
